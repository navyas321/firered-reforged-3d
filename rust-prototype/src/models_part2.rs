//! A part of `models.rs` moved out of it whole (tools/split_hot_files.py): nothing here changed but visibility.
use super::*;

impl Heights {
    /// A height map from its parts (tests).
    #[cfg(test)]
    pub fn new(res: usize, width: usize, height: usize, grid: Vec<f32>) -> Self {
        Self { res: res as f32, width, height, grid, trees: vec![], holes: vec![], cover: vec![], edge_tints: HashMap::new(), floor_tint: None, ground_tint: None, water: None, neighbour: Default::default(), buildings: vec![], fills: None, grass_missing: None, ponds: vec![], walked_ground: false }
    }
    /// The map-local point the height map's ramp turns about: the middle of the map.
    pub fn centre(&self) -> (f32, f32) {
        (self.width as f32 / 2. - 0.5, self.height as f32 / 2. - 0.5)
    }
    /// Adds a ramp (rise per tile along x and z, about `centre`) to every sample.
    pub fn tilt(&mut self, slope: [f32; 2]) {
        let (cx, cz) = self.centre();
        let row = (self.width as f32 * self.res) as usize;
        for (k, g) in self.grid.iter_mut().enumerate() {
            let (i, j) = ((k % row) as f32, (k / row) as f32);
            *g += slope[0] * ((i + 0.5) / self.res - 0.5 - cx) + slope[1] * ((j + 0.5) / self.res - 0.5 - cz);
        }
    }
    /// The lowest ground of the height map.
    pub fn lowest(&self) -> f32 {
        self.grid.iter().copied().fold(f32::MAX, f32::min)
    }
    /// Samples along x (the grid's row length).
    pub fn columns(&self) -> usize {
        (self.width as f32 * self.res) as usize
    }
    /// How much of cell (x, z) the area's models cover (0 when the import does not say).
    pub fn covered(&self, x: i32, z: i32) -> f32 {
        if x < 0 || z < 0 || x as usize >= self.width || z as usize >= self.height {
            return 0.;
        }
        self.cover.get(z as usize * self.width + x as usize).copied().unwrap_or(0.)
    }
    /// Samples per tile.
    pub fn res(&self) -> f32 {
        self.res
    }
    pub fn at(&self, x: f32, z: f32) -> f32 {
        let (w, h) = (self.width as f32 * self.res, self.height as f32 * self.res);
        let gx = ((x + 0.5) * self.res - 0.5).clamp(0., w - 1.);
        let gz = ((z + 0.5) * self.res - 0.5).clamp(0., h - 1.);
        let (x0, z0) = (gx.floor() as usize, gz.floor() as usize);
        let (x1, z1) = ((x0 + 1).min(w as usize - 1), (z0 + 1).min(h as usize - 1));
        let (fx, fz) = (gx - x0 as f32, gz - z0 as f32);
        let row = w as usize;
        let g = |i: usize, j: usize| self.grid[j * row + i];
        let top = g(x0, z0) * (1. - fx) + g(x1, z0) * fx;
        let bottom = g(x0, z1) * (1. - fx) + g(x1, z1) * fx;
        top * (1. - fz) + bottom * fz
    }
}
impl Scenery {
    /// Ground height under a map-local position (0 when the map has no Let's Go terrain or it is off).
    pub fn ground(&self, enabled: bool, map: &str, x: f32, z: f32) -> f32 {
        if !enabled { return 0. }
        let stand = self.stands.get(map).and_then(|v| v.iter().find(|(r, _)| x >= r[0] && x <= r[2] && z >= r[1] && z <= r[3])).map_or(0., |s| s.1);
        stand + self.level(map) + self.heights.get(map).map_or(0., |h| h.at(x, z))
    }
    /// How far a map stands above the world's lowest ground (BL-3258): its flat height, or the lift of its height map.
    pub fn level(&self, map: &str) -> f32 {
        self.bases.get(map).copied().unwrap_or(0.)
    }
    /// Where a Let's Go scene of `map` stands, given where the map's origin is: lifted by its level and turned by its ramp (about the map's
    /// centre) so the model's ground is the height grid's ground.
    pub fn scene_transform(&self, map: &str, origin: Vec3) -> Transform {
        let lift = origin + Vec3::Y * self.level(map);
        match (self.slopes.get(map), self.heights.get(map)) {
            (Some(s), Some(h)) => {
                let (cx, cz) = h.centre();
                let rot = Quat::from_rotation_z(s[0].atan()) * Quat::from_rotation_x(-s[1].atan());
                let c = Vec3::new(cx, 0., cz);
                Transform { translation: lift + c - rot * c, rotation: rot, scale: Vec3::ONE }
            }
            _ => Transform::from_translation(lift),
        }
    }
}

/// The rooms built to FireRed's plan and dressed in Let's Go's things (design 0.9.0 C-1, RC-2, RC-3): per FireRed
/// map (pret's name), the Let's Go room's floor and wall and the piece of each kind, from
/// assets/letsgo/rooms/rooms.json (tools/letsgo/import_letsgo_rooms.py, Setup's rooms recipe). Empty without it.
#[derive(Resource, Default)]
pub(crate) struct RoomArt {
    pub rooms: HashMap<String, RoomLook>,
    /// A room drawn as one whole Let's Go scene (the S.S. Anne's deck), by the map's source name, with where the scene's origin
    /// stands in cells from the map's own origin and its turn about that origin in degrees. It takes the place of the room builder and the stand-in's blocks.
    pub scenes: HashMap<String, (Handle<Scene>, Vec3, f32)>,
}
pub(crate) struct RoomLook {
    /// A material and how many cells one repeat of its picture covers.
    pub floor: (Handle<StandardMaterial>, f32),
    pub wall: (Handle<StandardMaterial>, f32),
    /// The wall's second picture (a cabin's wood frame), when the room import found one.
    pub trim: Option<RoomTrim>,
    pub pieces: HashMap<String, RoomPiece>,
    /// Let's Go's own panel pictures for FireRed's spin and stop tiles, by kind ("spin arrow", "stop pad").
    pub panels: HashMap<String, Handle<StandardMaterial>>,
    /// 0.17.2: blocking cells whose piece leaves them open (the room import's measure, tools/letsgo/room_cover.py), each with the kind
    /// of the piece that blocks it: the game stands that kind's own Let's Go piece over the cell (a counter's run lengthened with its own
    /// mesh and material, a desk, plant or machine as the room's piece of that kind): a cell that blocks the player is never drawn as open floor.
    pub fill: Vec<(firered_native_prototype::Cell, f32, String)>,
}
/// The wall's second picture: laid over the wall's sides in the `band` (cells above the wall's foot), as a strip `post` cells
/// wide at each end of a side and, when the band does not reach the wall's height, along the whole side.
pub(crate) struct RoomTrim {
    pub material: Handle<StandardMaterial>,
    pub cells: f32,
    pub band: (f32, f32),
    pub post: f32,
}
pub(crate) struct RoomPiece {
    /// None for a kind drawn as one piece with another (RC-13: the desk under the PC).
    pub scene: Option<Handle<Scene>>,
    /// RC-13: the kind whose cells this piece also covers, its mirror image, and where the part that reacts lies
    /// across the piece (-1 left, +1 right, facing it).
    pub joins: Option<String>,
    pub mirror: Option<Handle<Scene>>,
    pub react: f32,
    /// RC-11k: one piece over a group's bounding box, with its squeeze (width, depth; height kept).
    pub whole: Option<(f32, f32)>,
    /// Width, height, depth in cells, made facing south.
    pub size: Vec3,
    /// FA-8: the height one stands at on it.
    pub stand: Option<f32>,
    /// RC-17: how far the lowest third of the piece (what touches the floor) lies in front of the box's back, in cells.
    pub base_back: f32,
    /// RC-18: the height of the piece's lowest point (a thing hung on a wall).
    pub bottom: f32,
    /// RC-19: the piece was scaled as a whole because none of its kind fits within the squeeze bound: its room is not drawn.
    pub unbound: bool,
    /// RC-19 (i): laid as N whole pieces side by side over its cells.
    pub repeat: bool,
    /// BL-3269, BL-3277: the level most of the piece's top lies at, in metres (what a thing lying on it rests on), and its top over its
    /// box: the importer's measure of the piece's own surface. None for an import from before: the box's top.
    pub rest: Option<f32>,
    pub tops: Option<firered_native_prototype::rooms::Tops>,
    /// 0.12.0: a part the import cut out of the piece to move by itself (the Sea Cottage machine's door), made on the
    /// piece's own origin so it lies where it was cut from.
    pub door: Option<RoomDoor>,
    /// 0.12.0: the box of the lamp the import left out of the piece (the machine's dome), in the piece's own frame, in cells: the game
    /// draws it lit in the scene's colour.
    pub lamp: Option<(Vec3, Vec3)>,
    /// 0.17.2: a straight bar of this piece's own mesh and material (the import cuts it from its straight part), for a run of blocking cells the piece's curved or large shape leaves open: its made size.
    pub run: Option<(Handle<Scene>, Vec3)>,
}
/// A door cut from its piece: its scene, and its box in the piece's own frame (made facing south, floor at y=0,
/// centred on x and z), in cells.
#[derive(Clone)]
pub(crate) struct RoomDoor {
    pub scene: Handle<Scene>,
    pub lo: Vec3,
    pub hi: Vec3,
}
impl Scenery {
    /// Whether map `map`'s own scenery draws the S.S. ANNE at her berth (a scene that is gone with her object).
    pub fn berths_ship(&self, map: &str) -> bool {
        self.gone_with.keys().any(|(m, _)| m == map)
    }
}
impl RoomArt {
    /// The look of a map, when it is a room the builder makes (rooms.json, every fixture named) and the import has
    /// its floor, its wall and a piece for every kind its plan holds; otherwise None, and the room keeps today's
    /// look (RC-9).
    /// The whole scene that draws this map, when the room import wrote one for it.
    pub fn scene(&self, map: &firered_native_prototype::Map) -> Option<&(Handle<Scene>, Vec3, f32)> {
        self.scenes.get(&map.source).filter(|_| map.indoor)
    }
    /// The kinds of the room's plan that are not drawn as a piece: no piece in the import, or one below the squeeze bound (RC-19).
    pub fn missing(&self, map: &firered_native_prototype::Map) -> Vec<String> {
        let Some(look) = self.rooms.get(&map.source) else { return Vec::new() };
        let mut kinds: Vec<String> = firered_native_prototype::rooms::plan(map).pieces.iter().filter(|p| !look.pieces.contains_key(&p.kind)).map(|p| p.kind.clone()).collect();
        kinds.sort();
        kinds.dedup();
        kinds
    }
    pub fn look(&self, map: &firered_native_prototype::Map) -> Option<(&RoomLook, firered_native_prototype::rooms::Plan)> {
        use firered_native_prototype::rooms;
        let look = self.rooms.get(&map.source)?;
        if !map.indoor || rooms::room(map).is_none() {
            return None;
        }
        let plan = rooms::plan(map);
        // One missing or unbound piece never drops the room to blocks: the rest is drawn and `missing` names the pieces left out (the caller logs them).
        plan.complete().then_some((look, plan))
    }
}
/// A box written by the room import: `lo` and `hi`, in cells, in the piece's own frame.
pub(crate) fn box_of(v: &serde_json::Value) -> Option<(Vec3, Vec3)> {
    let v3 = |k: &str| {
        let a = v[k].as_array().filter(|a| a.len() == 3)?;
        Some(Vec3::new(a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32))
    };
    Some((v3("lo")?, v3("hi")?))
}
pub(crate) fn load_rooms(server: &AssetServer, materials: &mut Assets<StandardMaterial>) -> RoomArt {
    let base = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets")));
    let path = base.filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into()).join("letsgo/rooms/rooms.json");
    let Some(v) = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else {
        return RoomArt::default();
    };
    let repeat = |s: &mut bevy::image::ImageLoaderSettings| {
        s.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
            address_mode_u: bevy::image::ImageAddressMode::Repeat,
            address_mode_v: bevy::image::ImageAddressMode::Repeat,
            ..bevy::image::ImageSamplerDescriptor::linear()
        })
    };
    let mut out = RoomArt::default();
    for (map, r) in v["rooms"].as_object().into_iter().flatten() {
        // A whole scene: one model for the room, no floor, wall or pieces.
        if let (Some(f), Some(at)) = (r["scene"]["path"].as_str(), r["scene"]["at"].as_array().filter(|a| a.len() == 3)) {
            let at = Vec3::new(at[0].as_f64().unwrap_or(0.) as f32, at[1].as_f64().unwrap_or(0.) as f32, at[2].as_f64().unwrap_or(0.) as f32);
            out.scenes.insert(map.clone(), (server.load(GltfAssetLabel::Scene(0).from_asset(f.to_owned())), at, r["scene"]["turn"].as_f64().unwrap_or(0.) as f32));
            continue;
        }
        let mut surface = |key: &str| {
            let t = r[key]["texture"].as_str()?;
            let cells = r[key]["cells"].as_f64().filter(|c| *c > 0.05).unwrap_or(1.) as f32;
            // The colour Let's Go multiplies the picture by (its vertex colours), when it is not white.
            let tint = r[key]["tint"].as_array().filter(|a| a.len() == 3).map(|a| Color::srgb(a[0].as_f64().unwrap_or(1.) as f32, a[1].as_f64().unwrap_or(1.) as f32, a[2].as_f64().unwrap_or(1.) as f32)).unwrap_or(Color::WHITE);
            Some((materials.add(StandardMaterial {
                base_color: tint,
                base_color_texture: Some(server.load_with_settings(t.to_owned(), repeat)),
                perceptual_roughness: 1.,
                reflectance: 0.,
                ..default()
            }), cells))
        };
        let (Some(floor), Some(wall)) = (surface("floor"), surface("wall")) else { continue };
        // A piece below the squeeze bound (RC-19) is left out, not drawn scaled whole: the room is still built (`RoomArt::missing` names it) and its cells show blocks. A released room keeps its own.
        let released = firered_native_prototype::rooms::rooms().rooms.iter().any(|x| x.map == *map && x.released);
        let pieces = r["pieces"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(kind, p)| {
                let scene_of = |f: &str| server.load(GltfAssetLabel::Scene(0).from_asset(f.to_owned()));
                let scene = |k: &str| p[k].as_str().map(scene_of);
                if p["unbound"].is_number() && !released {
                    return None;
                }
                if p["joined_into"].is_string() {
                    return Some((kind.clone(), RoomPiece { scene: None, joins: None, mirror: None, react: 0., whole: None, size: Vec3::ONE, stand: None, base_back: 0., bottom: 0., unbound: false, repeat: false, rest: None, tops: None, door: None, lamp: None, run: None }));
                }
                let size = p["size"].as_array()?;
                let f = |i: usize| size.get(i).and_then(|v| v.as_f64()).unwrap_or(1.).max(0.01) as f32;
                Some((kind.clone(), RoomPiece {
                    scene: Some(scene("path")?),
                    joins: p["joins"].as_str().map(String::from),
                    mirror: scene("mirror"),
                    react: p["react"].as_f64().unwrap_or(0.) as f32,
                    whole: p["whole"].as_bool().filter(|w| *w).and_then(|_| Some((p["squeeze"][0].as_f64()? as f32, p["squeeze"][1].as_f64()? as f32))),
                    size: Vec3::new(f(0), f(1), f(2)),
                    stand: p["stand"].as_f64().map(|s| s as f32),
                    base_back: p["base_back"].as_f64().unwrap_or(0.) as f32,
                    bottom: p["y"][0].as_f64().unwrap_or(0.) as f32,
                    unbound: p["unbound"].is_number(),
                    repeat: p["repeat"].as_bool().unwrap_or(false),
                    rest: p["rest"].as_f64().map(|r| r as f32),
                    tops: firered_native_prototype::rooms::Tops::from_json(&p["tops"]),
                    door: p["door"]["path"].as_str().and_then(|f| {
                        let a = box_of(&p["door"])?;
                        Some(RoomDoor { scene: server.load(GltfAssetLabel::Scene(0).from_asset(f.to_owned())), lo: a.0, hi: a.1 })
                    }),
                    lamp: box_of(&p["lamp"]),
                    run: p["run"]["path"].as_str().map(|f| (scene_of(f), Vec3::new(p["run"]["size"][0].as_f64().unwrap_or(1.) as f32, p["run"]["size"][1].as_f64().unwrap_or(1.) as f32, p["run"]["size"][2].as_f64().unwrap_or(1.) as f32))),
                }))
            })
            .collect();
        let panels = r["panels"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(kind, p)| {
                let t = p.as_str()?.to_owned();
                Some((kind.clone(), materials.add(StandardMaterial { base_color_texture: Some(server.load(t)), perceptual_roughness: 1., reflectance: 0., ..default() })))
            })
            .collect();
        let trim = r["wall"]["trim"]["texture"].as_str().map(|t| {
            let f = |k: &str, d: f64| r["wall"]["trim"][k].as_f64().unwrap_or(d) as f32;
            let band = &r["wall"]["trim"]["band"];
            RoomTrim {
                material: materials.add(StandardMaterial {
                    base_color_texture: Some(server.load_with_settings(t.to_owned(), repeat)),
                    perceptual_roughness: 1.,
                    reflectance: 0.,
                    ..default()
                }),
                cells: f("cells", 1.).max(0.05),
                band: (band[0].as_f64().unwrap_or(0.) as f32, band[1].as_f64().unwrap_or(0.) as f32),
                post: f("post", 0.25),
            }
        });
        let fill = r["fill"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| Some((firered_native_prototype::Cell(f["at"][0].as_i64()? as i32, f["at"][1].as_i64()? as i32), f["h"].as_f64()? as f32, f["kind"].as_str()?.to_string())))
            .collect();
        out.rooms.insert(map.clone(), RoomLook { floor, wall, trim, pieces, panels, fill });
    }
    out
}

/// How steep a map's ramp may be (0.17.1): rise per tile, about 2.3 degrees. The ring's misfit (below) is spread over the maps that may
/// carry a ramp; the fit never asks one for more than this (a test checks it over the real-shaped world).
pub(crate) const MAX_RAMP: f32 = 0.04;
/// The weight of a ramp's slope against the borders' steps in the fit: a ramp is used only where a step would be worse.
pub(crate) const RAMP_WEIGHT: f64 = 50.;

/// Where each outdoor map stands (S2a, BL-3258, 0.17.1): its level above the world's ground and, for a map that may carry one, a ramp.
pub(crate) struct Fit {
    /// How far each outdoor map stands above the others (`Scenery::level`): flat for a map without a height map, lifted for a map with one.
    pub levels: HashMap<String, f32>,
    /// The ramp of a map that carries one: its rise per tile along x and along z, about the map's centre (`Heights::centre`).
    pub slopes: HashMap<String, [f32; 2]>,
}

/// The levels and ramps of every outdoor map, so that at every border the walkable ground of the two maps meets at one height, every
/// border of the connection graph, the ones that close a ring included. BL-3258 levelled a spanning tree of the borders (a map's level
/// from the map it is reached through); 0.17.0's maps (Fuchsia, Routes 7 to 18, the Sevii-side routes) closed rings of maps (Pallet Town,
/// Route 21, Cinnabar, Route 19, Fuchsia, the roads round to Pewter City, Route 2, Viridian City, Route 1, Pallet Town), and the border where
/// the two ends of a tree met kept the whole ring's misfit: Route 3 met Pewter City with a step of about 6. Now one least-squares fit over
/// all borders decides every level at once: a border's cells (those open on both sides; the whole edge when none is, WR-7) each ask the
/// two maps' ground to be equal there. A map that may carry a ramp (`tiltable`: it has a Let's Go height map and nothing built on it)
/// takes a gentle slope too, so a ring's misfit is spread over the long stretches of road instead of sitting on one border; the sea routes
/// and the towns stay flat, and the slope is held down by `RAMP_WEIGHT`.
pub(crate) fn fit_levels(world: &firered_native_prototype::World, heights: &HashMap<String, Heights>, tiltable: &dyn Fn(&str) -> bool) -> Fit {
    let ids: Vec<&String> = world.maps.iter().filter(|m| !m.indoor).map(|m| &m.id).collect();
    let mut at: HashMap<&str, usize> = HashMap::new();
    for id in &ids {
        at.insert(id.as_str(), at.len());
    }
    let mut ramp_of: HashMap<&str, usize> = HashMap::new();
    for id in &ids {
        if heights.contains_key(id.as_str()) && tiltable(id) {
            ramp_of.insert(id.as_str(), ids.len() + 2 * ramp_of.len());
        }
    }
    let n = ids.len() + 2 * ramp_of.len();
    let mut ata = vec![0f64; n * n];
    let mut atb = vec![0f64; n];
    // One equation: sum of coefficients times the unknowns = rhs, with a weight.
    let mut add = |terms: &[(usize, f64)], rhs: f64, weight: f64| {
        for (i, a) in terms {
            atb[*i] += weight * weight * a * rhs;
            for (j, b) in terms {
                ata[i * n + j] += weight * weight * a * b;
            }
        }
    };
    // A map's ground at a map-local point is its level + its ramp + its height map; the point's share of the unknowns, and the known part.
    let ground = |id: &str, p: (f32, f32), sign: f64, terms: &mut Vec<(usize, f64)>| -> f64 {
        terms.push((at[id], sign));
        let Some(h) = heights.get(id) else { return 0. };
        if let Some(r) = ramp_of.get(id) {
            let (cx, cz) = h.centre();
            terms.push((*r, sign * (p.0 - cx) as f64));
            terms.push((*r + 1, sign * (p.1 - cz) as f64));
        }
        sign * h.at(p.0, p.1) as f64
    };
    let mut done: std::collections::HashSet<(&str, &str)> = std::collections::HashSet::new();
    for m in world.maps.iter().filter(|m| !m.indoor) {
        for c in &m.connections {
            let nb = world.map(&c.map);
            if nb.indoor || !done.insert((m.id.as_str(), nb.id.as_str())) {
                continue;
            }
            done.insert((nb.id.as_str(), m.id.as_str()));
            let pairs = shared_edge(m, nb, c);
            let open: Vec<_> = pairs.iter().filter(|e| e.2).collect();
            let used: Vec<_> = if open.is_empty() { pairs.iter().collect() } else { open };
            // Every border weighs the same, whatever its length.
            let w = 10. / (used.len().max(1) as f64).sqrt();
            for (p, q, _) in used {
                let mut terms = Vec::new();
                let known = ground(&m.id, *p, 1., &mut terms) + ground(&nb.id, *q, -1., &mut terms);
                add(&terms, -known, w);
            }
        }
    }
    for r in ramp_of.values() {
        add(&[(*r, 1.)], 0., RAMP_WEIGHT);
        add(&[(*r + 1, 1.)], 0., RAMP_WEIGHT);
    }
    // A map's level is only known against its neighbours: a faint pull to 0 fixes where a joined group of maps stands.
    for i in 0..ids.len() {
        add(&[(i, 1.)], 0., 1e-3);
    }
    let x = solve(&mut ata, &mut atb, n);
    let levels = ids.iter().map(|id| (id.to_string(), x[at[id.as_str()]] as f32)).collect();
    let slopes = ramp_of.iter().map(|(id, r)| (id.to_string(), [x[*r] as f32, x[*r + 1] as f32])).collect();
    Fit { levels, slopes }
}

/// Solves the symmetric positive definite system `a x = b` (n by n, row by row) by Cholesky's decomposition.
pub(crate) fn solve(a: &mut [f64], b: &mut [f64], n: usize) -> Vec<f64> {
    for j in 0..n {
        let mut d = a[j * n + j];
        for k in 0..j {
            d -= a[j * n + k] * a[j * n + k];
        }
        let d = d.max(1e-12).sqrt();
        a[j * n + j] = d;
        for i in j + 1..n {
            let mut v = a[i * n + j];
            for k in 0..j {
                v -= a[i * n + k] * a[j * n + k];
            }
            a[i * n + j] = v / d;
        }
    }
    for i in 0..n {
        let mut v = b[i];
        for k in 0..i {
            v -= a[i * n + k] * b[k];
        }
        b[i] = v / a[i * n + i];
    }
    for i in (0..n).rev() {
        let mut v = b[i];
        for k in i + 1..n {
            v -= a[k * n + i] * b[k];
        }
        b[i] = v / a[i * n + i];
    }
    b.to_vec()
}

/// The cells map `m` shares with `nb` through connection `c`, one per shared cell: the point just outside `m`'s edge cell
/// (in `m`'s own frame), the point just outside `nb`'s edge cell it meets (in `nb`'s frame), and whether the cell on both
/// sides is open (not blocked, not water).
pub(crate) fn shared_edge(m: &firered_native_prototype::Map, nb: &firered_native_prototype::Map, c: &firered_native_prototype::Connection) -> Vec<((f32, f32), (f32, f32), bool)> {
    let (w, d) = (m.width() as i32, m.height() as i32);
    let (nw, nd) = (nb.width() as i32, nb.height() as i32);
    let open = |map: &firered_native_prototype::Map, x: i32, z: i32| {
        !matches!(map.tiles[z as usize].as_bytes().get(x as usize), Some(b'X') | Some(b'W') | None)
    };
    const IN: f32 = 0.49;
    let mut out = Vec::new();
    match c.direction.as_str() {
        "up" | "down" => {
            let (z, nz, edge, back) = if c.direction == "up" { (0, nd - 1, -IN, nd as f32 - 1. + IN) } else { (d - 1, 0, (d - 1) as f32 + IN, -IN) };
            for x in 0..w {
                let nx = x - c.offset;
                if (0..nw).contains(&nx) {
                    out.push(((x as f32, edge), (nx as f32, back), open(m, x, z) && open(nb, nx, nz)));
                }
            }
        }
        _ => {
            let (x, nx, edge, back) = if c.direction == "left" { (0, nw - 1, -IN, nw as f32 - 1. + IN) } else { (w - 1, 0, (w - 1) as f32 + IN, -IN) };
            for z in 0..d {
                let nz = z - c.offset;
                if (0..nd).contains(&nz) {
                    out.push(((edge, z as f32), (back, nz as f32), open(m, x, z) && open(nb, nx, nz)));
                }
            }
        }
    }
    out
}

/// 0.17.1: a map FireRed marks indoor that the import drew outdoor scenery on stops being treated as a room (every gate that hides outdoor
/// scenery on an indoor map reads this one flag): the manifest's own entry decides (`Scenery::draws_outdoors`), never a map's name.
///
/// Run every frame before the field (a New Game, a Continue or a reset puts back a world made earlier): the flag is FireRed's (the map type
/// INDOOR) unless the game draws Let's Go's scenery and the manifest drew this map outdoors. Writes only on a difference.
pub(crate) fn follow_scenery_flag(mut s: ResMut<super::super::Simulation>, scenery: Res<Scenery>, preferences: Res<super::super::Preferences>) {
    let wanted = indoor_flags_to_set(&s.world, &scenery, preferences.letsgo_scenery);
    if wanted.is_empty() {
        return;
    }
    for (i, indoor) in wanted {
        s.world.maps[i].indoor = indoor;
    }
    s.dirty = true;
}
/// The maps (by index) whose indoor flag differs from what it should be, with the flag it should have.
pub(crate) fn indoor_flags_to_set(world: &firered_native_prototype::World, scenery: &Scenery, scenery_on: bool) -> Vec<(usize, bool)> {
    world.maps.iter().enumerate()
        .filter(|(_, m)| m.map_type == "MAP_TYPE_INDOOR")
        .map(|(i, m)| (i, !(scenery_on && scenery.draws_outdoors(&m.id))))
        .filter(|(i, indoor)| world.maps[*i].indoor != *indoor)
        .collect()
}
/// Fills the base heights once the world is there (S2a).
pub(crate) fn fill_bases(s: Res<super::super::Simulation>, mut scenery: ResMut<Scenery>, rooms: Res<RoomArt>) {
    if scenery.bases_done {
        return;
    }
    let fit = {
        let caves = &scenery.caves;
        let heights = &scenery.heights;
        // A map carries a ramp only where nothing is built on it (no building footprint, no cave); the towns and the gates stay flat.
        fit_levels(&s.world, heights, &|id| heights[id].buildings.is_empty() && !caves.contains(id))
    };
    scenery.bases = fit.levels;
    for (id, slope) in &fit.slopes {
        if let Some(h) = scenery.heights.get_mut(id) {
            h.tilt(*slope);
        }
    }
    scenery.slopes = fit.slopes;
    // FA-8: the pieces one stands on in the built rooms.
    let mut built = 0;
    for m in s.world.maps.iter().filter(|m| m.indoor) {
        let Some((look, plan)) = rooms.look(m) else { continue };
        built += 1;
        let stands: Vec<([f32; 4], f32)> = plan
            .pieces
            .iter()
            .filter(|p| p.stand)
            .filter_map(|p| Some(([p.rect.lo[0], p.rect.lo[1], p.rect.hi[0], p.rect.hi[1]], look.pieces.get(&p.kind)?.stand?)))
            .collect();
        if !stands.is_empty() {
            scenery.stands.insert(m.id.clone(), stands);
        }
    }
    let indoor = s.world.maps.iter().filter(|m| m.indoor).count();
    eprintln!("rooms: {built} of {indoor} indoor maps built to FireRed's plan with Let's Go's pieces; the rest keep today's look");
    scenery.bases_done = true;
}
/// Let's Go kit pieces (tree, grass, flowers, ground textures) present in assets/letsgo/kit.
#[derive(Resource, Default)]
pub(crate) struct Kit {
    pub ready: bool,
}
/// How many ring maps (the ones beyond what is drawn) may be loading at once (BL-3287). A map's decode holds its meshes
/// and textures before upload, so the maps in flight bound the commit peak. Measured on this game over nine teleports,
/// hidden, on this PC: every map at once peaked at 18.6 GiB of commit, first picture 22 s, longest wait between pictures
/// 9 s; one at a time at 8.6 GiB but first picture 43 s and a 58 s wait; three at once at 8.3 GiB, first picture 14.3 s,
/// longest wait 6.4 s.
pub(crate) const RING_LOADS_IN_FLIGHT: usize = 3;
/// How near a map's edge (tiles) the player has to be for the maps beyond it to be loaded ahead of the crossing
/// (`SceneResidency::preload`, rule: `presentation::preload_near`), and how far he has to be again for them to be let go. One
/// rule for every edge of every map. A crossing used to ask for the files of the maps newly in its ring only when it was made, and
/// their meshes and textures went to the GPU (`RENDER_ASSET_BYTES_PER_FRAME`) in the frames after it.
pub(crate) const PRELOAD_TILES: i32 = 20;
pub(crate) const PRELOAD_DROP_TILES: i32 = 28;
/// Seconds the loads ahead rest after a map's files have landed before the next map's are asked for: the files' meshes and
/// textures go to the GPU 4 MiB a frame, so the next map's would queue behind them. (Seconds, not frames: the same at any frame rate.)
pub(crate) const PRELOAD_SETTLE_SECS: f64 = 0.5;
/// Seconds after which a map loaded ahead that has not finished no longer holds up the next (a file that never lands).
pub(crate) const PRELOAD_GIVE_UP_SECS: f64 = 30.;
/// Seconds the loads ahead wait for the ring's own loads (held scenes still loading, or queued) before they go on regardless, with a
/// line in the log: a ring file that hangs (neither lands nor fails) must not switch the loads ahead off for good, and not silently.
pub(crate) const PRELOAD_RING_WAIT_SECS: f64 = 60.;
/// Whether a scene's load is over, one way or the other: it has loaded with everything it needs, or it (or something it
/// needs) failed. Nothing waits for a file that is not coming.
pub(crate) fn load_over(server: &AssetServer, h: &Handle<Scene>) -> bool {
    use bevy::asset::{LoadState, RecursiveDependencyLoadState};
    server.is_loaded_with_dependencies(h)
        || matches!(server.load_state(h), LoadState::Failed(_))
        || matches!(server.recursive_dependency_load_state(h), RecursiveDependencyLoadState::Failed(_))
}
/// The Let's Go scenes held loaded now, by map (BL-3287): the maps in view and the ring beyond them, so a map is
/// loaded before its edge is reached and a map left behind is dropped, with its meshes and textures. Before this every
/// map's scenes were loaded at startup and held for the whole run.
#[derive(Resource, Default)]
pub(crate) struct SceneResidency {
    pub handles: HashMap<String, Vec<Handle<Scene>>>,
    /// The maps drawn: loaded first, all at once.
    pub now: Vec<String>,
    /// The map the held scenes were last chosen for (set by `presentation::keep_scenes`).
    pub for_map: String,
    /// The ring maps still to load, nearest first: once every drawn map has loaded, at most `RING_LOADS_IN_FLIGHT` at a
    /// time (BL-3287: the peak was every map's decode at once).
    pub queue: Vec<String>,
    /// The maps held only because `preload` asked for them ahead of a border, with the frame each was asked for. Their
    /// scenes are in `handles` like the ring's; `keep` takes them over (the crossing finds them loaded, and asks for no read).
    pub ahead: Vec<(String, f64)>,
    /// The time (seconds) `preload` was last called, the time since which nothing has been loading (None while something is), the time
    /// since which the ring has been loading, and whether the wait for it has been logged.
    pub clock: f64,
    pub quiet_since: Option<f64>,
    pub ring_busy_since: Option<f64>,
    pub hang_logged: bool,
}
impl SceneResidency {
    /// Holds exactly the `now` maps' scenes and the `ring` maps' (those that have any) and lets go of the rest. The `now`
    /// maps (drawn) are loaded at once; the ring maps wait in the queue for `step`.
    pub fn keep(&mut self, now: &[String], ring: &[String], ahead: &[String], paths: &HashMap<String, Vec<String>>, load: &dyn Fn(&str) -> Handle<Scene>) {
        // The maps wanted ahead of the new map's borders (`ahead`) that are held stay held, marked as loaded ahead (a crossing does not
        // let go of what the next border needs and ask for it again a moment later); a drawn or ring map is kept as one.
        self.handles.retain(|id, _| now.contains(id) || ring.contains(id) || ahead.contains(id));
        let clock = self.clock;
        self.ahead = ahead.iter().filter(|id| self.handles.contains_key(*id) && !now.contains(id) && !ring.contains(id)).map(|id| (id.clone(), clock)).collect();
        self.now = now.to_vec();
        for id in now {
            if let (false, Some(files)) = (self.handles.contains_key(id), paths.get(id)) {
                self.handles.insert(id.clone(), files.iter().map(|f| load(f)).collect());
            }
        }
        self.queue = ring.iter().filter(|id| !self.handles.contains_key(*id) && paths.contains_key(*id)).cloned().collect();
    }
    /// Queues maps (the exits of the building the player is in) behind what is queued, unless held or queued already or
    /// without Let's Go scenery. Nothing held is let go.
    pub fn also(&mut self, extra: &[String], paths: &HashMap<String, Vec<String>>) {
        for id in extra {
            if paths.contains_key(id) && !self.handles.contains_key(id) && !self.queue.contains(id) {
                self.queue.push(id.clone());
            }
        }
    }
    /// How many of the drawn maps still have a scene loading (the fade waits for them after a way through): all of
    /// them when the held scenes are not yet chosen for `map`.
    pub fn pending(&self, map: &str, loaded: &dyn Fn(&Handle<Scene>) -> bool) -> usize {
        if self.for_map != map {
            return 1;
        }
        self.now.iter().filter(|id| self.handles.get(*id).is_some_and(|hs| !hs.iter().all(|h| loaded(h)))).count()
    }
    /// Loads queued ring maps, nearest first, while fewer than `limit` maps are still loading (`loaded` says whether a
    /// scene has) and every drawn map has loaded. Returns how many were started.
    pub fn step(&mut self, limit: usize, paths: &HashMap<String, Vec<String>>, load: &dyn Fn(&str) -> Handle<Scene>, loaded: &dyn Fn(&Handle<Scene>) -> bool) -> usize {
        let done = |hs: &Vec<Handle<Scene>>| hs.iter().all(|h| loaded(h));
        if self.queue.is_empty() || !self.now.iter().all(|id| self.handles.get(id).is_none_or(&done)) {
            return 0;
        }
        let mut flying = self.handles.values().filter(|hs| !done(*hs)).count();
        let mut started = 0;
        while flying < limit && !self.queue.is_empty() {
            let id = self.queue.remove(0);
            if let Some(files) = paths.get(&id) {
                self.handles.insert(id, files.iter().map(|f| load(f)).collect());
                flying += 1;
                started += 1;
            }
        }
        started
    }
    /// Loads ahead of a border: the maps in `wanted` (nearest border first) that are not held, one map at a time, only while
    /// nothing else is loading and the ring has nothing queued, and `PRELOAD_SETTLE_SECS` after the last map's files landed.
    /// A map loaded ahead that is no longer wanted is let go (its handles dropped, so its meshes and textures go). Nothing is
    /// spawned: the crossing's `keep` finds the scenes held and loaded. `over` says whether a scene's load is over (loaded or
    /// failed); a map still loading after `PRELOAD_GIVE_UP_SECS` no longer holds up the next, and the ring's loads are waited for at
    /// most `PRELOAD_RING_WAIT_SECS` (logged). `now` is the time in seconds. Returns how many maps were started.
    pub fn preload(&mut self, wanted: &[String], paths: &HashMap<String, Vec<String>>, load: &dyn Fn(&str) -> Handle<Scene>, over: &dyn Fn(&Handle<Scene>) -> bool, now: f64) -> usize {
        self.clock = now;
        let handles = &mut self.handles;
        self.ahead.retain(|(id, _)| {
            let keep = wanted.contains(id);
            if !keep {
                handles.remove(id);
            }
            keep
        });
        if wanted.is_empty() && self.ahead.is_empty() {
            self.quiet_since = None;
            self.ring_busy_since = None;
            return 0;
        }
        let loading = |hs: &Vec<Handle<Scene>>| !hs.iter().all(|h| over(h));
        let ahead_flying = self.ahead.iter().any(|(id, at)| now - at < PRELOAD_GIVE_UP_SECS && self.handles.get(id).is_some_and(|hs| loading(hs)));
        let ring_busy = !self.queue.is_empty() || self.handles.iter().any(|(id, hs)| !self.ahead.iter().any(|(a, _)| a == id) && loading(hs));
        if ring_busy {
            let since = *self.ring_busy_since.get_or_insert(now);
            if now - since < PRELOAD_RING_WAIT_SECS {
                self.quiet_since = None;
                return 0;
            }
            if !self.hang_logged {
                self.hang_logged = true;
                eprintln!("[preload] t={now:.1} the ring has been loading for {PRELOAD_RING_WAIT_SECS} s: loads ahead go on regardless");
            }
        } else {
            self.ring_busy_since = None;
            self.hang_logged = false;
        }
        if ahead_flying {
            self.quiet_since = None;
            return 0;
        }
        let since = *self.quiet_since.get_or_insert(now);
        if now - since < PRELOAD_SETTLE_SECS {
            return 0;
        }
        let Some(id) = wanted.iter().find(|id| !self.handles.contains_key(*id) && paths.get(*id).is_some_and(|f| !f.is_empty())) else {
            return 0;
        };
        let id = id.clone();
        self.handles.insert(id.clone(), paths[&id].iter().map(|f| load(f)).collect());
        self.ahead.push((id, now));
        self.quiet_since = None;
        1
    }
}
