//! A part of `models.rs` moved out of it whole (tools/split_hot_files.py): nothing here changed but visibility.
use super::*;


#[derive(Clone, Copy)]
pub(crate) enum Role {
    Player,
    /// The Pokemon of a field move's scene (field_move.rs): out of its ball beside RED, its attack towards the target, back.
    FieldMove,
    Npc(u16),
    Battle(usize),
    /// A wild Pokémon roaming the grass (roaming.rs).
    Wild(u32),
    /// A person standing behind its Pokemon on the 3D battle stage: 0 the player's RED, 1 the person the battle is with, 2 a double
    /// battle's second foe person.
    Trainer(usize),
    /// Drawn alone for the look report (`--model-sheet`), on its own render layer.
    Sheet,
    /// The same, idling with the idle it roams with (the look report's field picture, D-37).
    SheetField,
    /// Drawn once off screen so its first appearance costs nothing (D-34), on its own render layer.
    Warm,
    /// Drawn in the main view where it was put (the load probe's first real appearance, D-35).
    Shown,
    /// A team member drawn once into a card portrait (portraits.rs), on its own render layer.
    Portrait(usize),
    /// The Pokemon the player rides (R6): follows the player's model (ride_mount), drawn at the native size its rider motions
    /// were made for.
    Mount,
    /// The Pokemon the player chose to walk behind him (follower.rs, follow_field.rs): put where the trail of his way has it.
    Follower,
}
/// Size factor for a battle model (D-31): one that was not ready when the stage appeared grows in over
/// 0.3 s instead of popping in; one that was ready at once is full size. (The W2 battle director will
/// also hold the opening line for it; this stays as the fallback.)
pub(crate) fn grow(root: &mut Character, now: f32) -> f32 {
    let seen = *root.first_seen.get_or_insert(now);
    if !root.ready {
        return 0.01;
    }
    let from = *root.grown_from.get_or_insert(if now - seen > 0.15 { now } else { f32::NEG_INFINITY });
    let t = ((now - from) / 0.3).clamp(0., 1.);
    (t * t * (3. - 2. * t)).max(0.01)
}
/// Where a model is: its picture is not drawn until it is `Ready`; a person's stand-in block is drawn only if the model
/// is `Failed` (or there is none), never while it is `Pending`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Load {
    Pending,
    Ready,
    Failed,
}
/// Marks a model whose scene or any file under it failed to load (the asset server says so), so nothing waits for it.
pub(crate) fn watch_loads(server: Res<AssetServer>, mut roots: Query<(&mut Character, &SceneRoot)>) {
    for (mut root, scene) in &mut roots {
        if !root.ready && !root.failed && matches!(server.recursive_dependency_load_state(scene.0.id()), bevy::asset::RecursiveDependencyLoadState::Failed(_)) {
            eprintln!("[slice-model] FAILED to load {}", root.key);
            root.failed = true;
        }
    }
}
#[derive(Component)]
pub(crate) struct Character {
    pub key: String,
    pub ready: bool,
    /// Its scene (or a file it needs) failed to load: it will never be ready (`watch_loads`).
    pub failed: bool,
    pub(crate) role: Role,
    pub(crate) previous: Option<Vec3>,
    /// The clip a movement plays and its rate, chosen once for the movement (gait.rs); `motion` is the clip asked for.
    pub(crate) mover: firered_native_prototype::gait::Mover,
    pub(crate) motion: usize,
    pub(crate) rate: f32,
    /// The one-shot clip playing (an attack, a hurt, a faint) and when it is given up on.
    pub(crate) action: Option<(usize, f32)>,
    /// The director asked for a clip and it has not ended yet (the director's beat waits for it).
    pub(crate) acting: bool,
    /// When the update loop first saw it, and when it started growing in (D-31).
    pub(crate) first_seen: Option<f32>,
    pub(crate) grown_from: Option<f32>,
    /// Its animation player has its clips (see attach_clips).
    pub(crate) animated: bool,
    /// Idle held still at this many seconds (the look report's measured pictures), else None.
    pub(crate) hold: Option<f32>,
    /// A trainer: the director's send-out count last seen (its Throw clip plays once for each), and its defeat was shown.
    pub(crate) throw_seen: u32,
    pub(crate) beaten_shown: bool,
    /// A field move's Pokemon has played its attack.
    pub(crate) attacked: bool,
    /// A person: the bows its script movement has made it take that were played (the Bow clip, once each).
    pub(crate) bows_seen: u32,
    /// When the hit that blinks this Pokemon began (the game's seconds), for the 32 frames of FireRed's blink.
    pub(crate) hit_at: Option<f32>,
    /// The ride sheet's motion (R5): a `Ride...` clip of the model by name, held at a moment (seconds) or playing, in place of
    /// the usual clips while it is set.
    pub(crate) ride: Option<(String, Option<f32>)>,
    /// How fast the ride motion plays (1 at the pace it was made for), set with `ride` by the field while riding.
    pub(crate) ride_rate: f32,
    /// How high the rider's origin stands above the player's cell (the mount's raise), metres: 0 when not riding.
    pub(crate) rider_lift: f32,
}
pub(crate) struct Model {
    /// The .glb under assets/. Loaded the first time something needs it (151 Pokémon would be a
    /// few hundred MB in memory if all were loaded at start), and dropped when nothing shows it.
    pub(crate) path: String,
    /// Drawn height in tiles (metres), from the importer.
    pub(crate) height: f32,
    /// "walk", "hop" (no walking clip: it gets around on its idle animation) or "static".
    pub(crate) moves: String,
    /// Pokédex number (0 for people).
    pub(crate) dex: u16,
    /// A Mega Evolution or a regional form (the manifest's `mega_of` or `form_of`): it carries its base kind's number, so a
    /// lookup of a model by number never takes it for the kind itself (`Catalog::kind_of_dex`, `land_mount_in`).
    pub(crate) form: bool,
    /// Tiles per second when roaming, from the kind's base Speed (D-17); 1.5 for older imports.
    pub(crate) roam_speed: f32,
    /// Tiles per second the ground must pass under the model for its feet to stand still in the Idle/Walk/Run clip at 1x
    /// (0 = unknown), used to pick the clip and the playback rate (gait.rs). The importer measures it from the made
    /// clips (`stride_speed`, BL-3183); a clip it could not measure (a flier or a crawler has no planted foot) and an
    /// import from before it keep the recorded Origin travel (`clip_speed`).
    pub(crate) stride: [f32; 3],
    /// The moment (seconds) of the Walk and Run clips at which a foot has just been planted: where a walk starts.
    pub(crate) plant: [f32; 3],
    /// The Walk and Run clips that slide as they are, with the curve they are played through (gait::Warp; the importer's `clip_warp`).
    pub(crate) warp: [Option<firered_native_prototype::gait::Warp>; 3],
    /// Length of the Idle clip in seconds, from the importer (1.4 for older imports).
    pub(crate) idle_s: f32,
    /// How high it usually floats above the ground in metres (0 on the ground), from the importer.
    pub(crate) float_m: f32,
    /// Roaming, it idles with Let's Go's field idle (else with the battle idle), from the importer (D-36).
    pub(crate) field_idle: bool,
    /// How high it usually floats in the field idle, metres.
    pub(crate) field_low_m: f32,
    /// A factor of the model file's own size (the people table's size, PM-9: the smashable rock is the kit's
    /// boulder, smaller); 1 for every other entry.
    pub(crate) scale: f32,
    /// FT-8: the moment of the Idle clip (seconds) a portrait holds, where the face is most level, from the importer
    /// (0, the first frame, for an import from before it and for a model without it).
    pub(crate) portrait_s: f32,
    /// FT-9: the cylinder the model stays inside while it turns and plays its idle on the POKeDEX page, from the importer:
    /// distance from its turn axis, lowest and highest point, metres (None for an import from before it).
    pub(crate) turn: Option<(f32, f32, f32)>,
    /// A person with a Throw clip: the moment of it (seconds) at which the hand lets the ball go, from the importer.
    pub(crate) throw_release: Option<f32>,
    /// Seconds into the physical and the special attack clip (the `Attack` and `Special` clips: the first of each kind the import holds)
    /// at which the attacker lets its move go (Let's Go's own mark: ButuriStart or EffectStart); 0 where the import has no mark.
    pub(crate) attack_release: [f32; 2],
    /// RD-1: the importer found the kind rideable: its made model carries RideIdle and RideWalk and the player's made model its
    /// rider's motions (tools/letsgo/ride_rule.py). False for an import from before riding, and for everything that is not a kind.
    pub(crate) rideable: bool,
    /// RD-7: this model is Let's Go's bicycle, which RED rides when he has no Pokemon to ride (the importer's `bicycle`).
    pub(crate) bicycle: bool,
    /// RD-6: the kind's drawn size over the size it was made at (1 where the import says none; a ridden mount is drawn at the inverse
    /// of it, the rider at 1), and the length in seconds of its RideIdle and RideWalk.
    pub(crate) ride_scale: f32,
    pub(crate) ride_s: [f32; 2],
    /// RD-1: the files make the kind a water rider (the importer's `ride_medium`): not ridden on land. And the ride-walk speed,
    /// metres a second at the size drawn.
    pub(crate) ride_water: bool,
    pub(crate) ride_speed: f32,
    /// The highest point of the ride pose at the size drawn, metres (the importer's `ride_top_m`; 0 when it says none).
    pub(crate) ride_top: f32,
    /// How high the importer raised the model to stand it on the floor, metres (0 where it says none).
    pub(crate) lift_m: f32,
    /// The model's longest side in metres at its own size, from the importer for a thing (0 when unknown): what a close view
    /// scales it by (exhibit.rs).
    pub(crate) extent: f32,
    /// The thing's own width, height and depth in metres, from the importer (zero when unknown).
    pub(crate) size: Vec3,
}
#[derive(Resource)]
pub(crate) struct Catalog(pub(crate) HashMap<String, Model>, pub(crate) AssetServer);
/// The model key of a Pokemon in the PC (`pokemon_key`'s forms, for a box slot).
pub(crate) fn box_pokemon_key(data: &firered_native_prototype::core::Data, b: &firered_native_prototype::core::BoxPokemon) -> String {
    worn_key(firered_native_prototype::fr_forms::box_pokemon_key(data, b, species_form_key(data, b.species, b.form)), b.is_shiny())
}
impl Catalog {
    /// A catalog that holds no model (a test with no assets: nobody is drawn).
    #[cfg(test)]
    pub(crate) fn empty(server: AssetServer) -> Self {
        Catalog(HashMap::new(), server)
    }
}
/// A model file that is never there (a kind the catalog does not hold, or --break-model).
pub(crate) const MISSING: &str = "models/missing/missing.glb";

/// The assets folder beside the exe (else ./assets).
pub(crate) fn asset_root() -> std::path::PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets"))).filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into())
}

/// Asks for a glTF file or one of its parts, and logs, with the caller, every request that makes the asset server read
/// the file (BL-3287). Bevy 0.17 answers a request for a part nothing holds any more by reading and parsing the whole file
/// again (`load_internal` loads the base file for every new label), one read per part asked for; a part still held, or
/// already loading, is answered with no read.
#[track_caller]
pub(crate) fn load_glb<A: Asset>(server: &AssetServer, path: bevy::asset::AssetPath<'static>) -> Handle<A> {
    use bevy::asset::LoadState;
    let reads = server.get_path_id(path.clone()).is_none_or(|id| matches!(server.get_load_state(id), None | Some(LoadState::NotLoaded | LoadState::Failed(_))));
    if reads {
        eprintln!("[glb] t={:.3} read {path} for {}", super::super::stutter_smoke::seconds(), std::panic::Location::caller());
    }
    server.load(path)
}

/// A kind's model key: its FireRed name by the one key rule (battle::kind_key_of: nidoran_f, mr_mime), whatever the
/// player named it.
pub(crate) fn species_key(data: &firered_native_prototype::core::Data, species: u16) -> String {
    data.ids
        .iter()
        .find(|(k, v)| **v == species && k.starts_with("SPECIES_"))
        .map_or_else(|| format!("#{species}"), |(k, _)| firered_native_prototype::battle::kind_key_of(k.trim_start_matches("SPECIES_")))
}
/// FV-10: the model key of a kind's form: the kind's key and `_alola` for an Alolan form (`forms::Row::key`).
pub(crate) fn species_form_key(data: &firered_native_prototype::core::Data, species: u16, form: u8) -> String {
    let key = species_key(data, species);
    if form == firered_native_prototype::forms::ALOLAN { format!("{key}_alola") } else { key }
}
/// SH-3: the key of the model that draws a Pokemon of the kind-or-form key `key`, wearing the kind's shiny colours when `shiny` and the
/// catalog holds the shiny model (an install made before `letsgo_pokemon` recipe 12 holds none: the kind's own is drawn).
pub(crate) fn worn_key(key: String, shiny: bool) -> String {
    if shiny { drawn_key(&format!("{key}{SHINY}"), &key) } else { key }
}
/// The model key of a Pokemon: its kind's, its regional form's, FireRed's own forms (an UNOWN's letter, DEOXYS's ATTACK Forme: `fr_forms`),
/// each in its shiny colours when its ids say it is shiny (`core::is_shiny`, SH-1).
pub(crate) fn pokemon_key(data: &firered_native_prototype::core::Data, m: &firered_native_prototype::core::Pokemon) -> String {
    worn_key(firered_native_prototype::fr_forms::pokemon_key(data, m, species_form_key(data, m.species, m.form)), m.is_shiny())
}
/// `species_form_key` of one of the player's Pokemon, shiny as its ids say (`core::is_shiny`, SH-1).
pub(crate) fn mon_key(data: &firered_native_prototype::core::Data, m: &firered_native_prototype::core::Pokemon) -> String {
    pokemon_key(data, m)
}
impl Catalog {
    /// A model's entry: the key's own, else (a form whose model is not imported yet: `rattata_alola`, `unown_b`, `castform_rainy`,
    /// `deoxys_attack`; a shiny model that was not made: `pikachu_shiny`) its kind's, so it is drawn as the kind until its own model is there.
    pub(crate) fn entry(&self, key: &str) -> Option<&Model> {
        self.0.get(key).or_else(|| {
            let kind = key.strip_suffix("_alola").or_else(|| key.strip_suffix(SHINY)).or_else(|| firered_native_prototype::fr_forms::base_key(key))?;
            self.entry(kind)
        })
    }
    /// Every imported Pokémon, in Pokédex order (the look report's list).
    pub(crate) fn pokemon_keys(&self) -> Vec<String> {
        let mut keys: Vec<(u16, String)> = self.0.iter().filter(|(_, m)| m.dex > 0).map(|(k, m)| (m.dex, k.clone())).collect();
        keys.sort();
        keys.into_iter().map(|(_, k)| k).collect()
    }
    /// The model's Idle, Walk and Run stride speeds (0 = none), for the follower's mount rule.
    pub(crate) fn stride(&self, key: &str) -> [f32; 3] {
        self.entry(key).map_or([0.; 3], |m| m.stride)
    }
    /// Drawn height in metres (1 when unknown).
    pub(crate) fn height(&self, key: &str) -> f32 {
        self.entry(key).map_or(1., |m| m.height)
    }
    /// Length of the kind's Idle clip in seconds.
    pub(crate) fn idle_seconds(&self, key: &str) -> f32 {
        self.entry(key).map_or(1.4, |m| m.idle_s)
    }
    /// How high the kind usually floats, in metres (0 on the ground).
    pub(crate) fn float_height(&self, key: &str) -> f32 {
        self.entry(key).map_or(0., |m| m.float_m)
    }
    /// FT-9: the kind's turning envelope (radius, lowest, highest; metres, at the size it is drawn), when the import wrote it.
    pub(crate) fn turn_envelope(&self, key: &str) -> Option<(f32, f32, f32)> {
        self.entry(key).and_then(|m| m.turn.map(|(r, lo, hi)| (r * m.scale, lo * m.scale, hi * m.scale)))
    }
    /// FT-8: the moment of the kind's Idle clip a portrait holds, in seconds (0 when the import did not say).
    pub(crate) fn portrait_s(&self, key: &str) -> f32 {
        self.entry(key).map_or(0., |m| m.portrait_s)
    }
    /// Roaming, it idles with Let's Go's field idle (not the battle one), and how high it floats in it.
    pub(crate) fn field_idle(&self, key: &str) -> Option<f32> {
        self.entry(key).filter(|m| m.field_idle).map(|m| m.field_low_m)
    }
    /// A thing's longest side in metres at its own size (0 when the import did not say).
    pub(crate) fn extent(&self, key: &str) -> f32 {
        self.entry(key).map_or(0., |m| m.extent)
    }
    /// A thing's own width, height and depth in metres (zero when the import did not say).
    pub(crate) fn size(&self, key: &str) -> Vec3 {
        self.entry(key).map_or(Vec3::ZERO, |m| m.size)
    }
    pub(crate) fn scene(&self, key: &str) -> Handle<Scene> {
        load_glb(&self.1, GltfAssetLabel::Scene(0).from_asset(self.path(key)))
    }
    /// The model file's asset path. Every caller checks `has` first or takes the key from the catalog; a
    /// kind it does not hold gets a file that is not there, so it is not drawn (the game goes on).
    pub(crate) fn path(&self, key: &str) -> String {
        match self.entry(key) {
            Some(m) => m.path.clone(),
            None => {
                warn!("no model for {key}");
                MISSING.into()
            }
        }
    }
    pub(crate) fn gltf(&self, key: &str) -> Handle<bevy::gltf::Gltf> {
        load_glb(&self.1, self.path(key).into())
    }
    /// How a roaming Pokémon with this model gets around (BL-2866), at its base-Speed pace (D-17).
    pub(crate) fn movement(&self, key: &str) -> Option<firered_native_prototype::roam::Movement> {
        use firered_native_prototype::roam::Movement;
        let m = self.entry(key)?;
        let speed = m.roam_speed.clamp(1.2, 2.2);
        Some(match m.moves.as_str() {
            "hop" => Movement::Hop(speed),
            "static" => Movement::Static,
            _ => Movement::Walk(speed),
        })
    }
    /// Local fix: NPC spawns must skip models that are not in the manifest (no Let's Go dump present).
    pub(crate) fn has(&self, key: &str) -> bool {
        self.entry(key).is_some()
    }
    /// Where the model's Throw clip lets the ball go (seconds into it); None for a model with no Throw clip.
    pub(crate) fn throw_release(&self, key: &str) -> Option<f32> {
        self.entry(key).and_then(|m| m.throw_release)
    }
    /// Every kind's attack release (physical, special) in seconds, for the director: only the kinds that have a mark.
    pub(crate) fn attack_releases(&self) -> HashMap<String, [f32; 2]> {
        self.0.iter().filter(|(_, m)| m.attack_release != [0.; 2]).map(|(k, m)| (k.clone(), m.attack_release)).collect()
    }
    /// Pokédex number (0 for people).
    pub(crate) fn dex(&self, key: &str) -> u16 {
        self.entry(key).map_or(0, |m| m.dex)
    }
    /// The kind (never a form of it) whose Pokédex number is `dex`: the one place a model is looked up by number.
    pub(crate) fn kind_of_dex(&self, dex: u16) -> Option<String> {
        kind_of_dex_in(&self.0, dex)
    }
    /// RD-1: the kind can be ridden (the importer read it from the made files; nothing is listed here).
    pub(crate) fn rideable(&self, key: &str) -> bool {
        self.entry(key).is_some_and(|m| m.rideable)
    }
    /// RD-1: the Pokemon of Pokedex number `dex` as a mount for the land, if its made model carries the riding motions and the
    /// files do not make it a water rider (the manifest's `rideable` and `ride_medium`): the model's key, the Mount (its speed from the
    /// ride-walk clip at native size, riding.json's line), the factor the mount is drawn at, how high the rider's origin goes and the
    /// ride-walk speed in metres a second at that size.
    pub(crate) fn land_mount(&self, dex: u16) -> Option<LandMount> {
        mount_with_file(&self.0, dex, false, &|path| asset_root().join(path).is_file())
    }
    /// RD-8: the same for the water: the kind whose made files make it a water rider (the importer's `ride_medium`), as he rides it
    /// when he surfs. The one lookup of land_mount, asked for the other medium.
    pub(crate) fn water_mount(&self, dex: u16) -> Option<LandMount> {
        mount_with_file(&self.0, dex, true, &|path| asset_root().join(path).is_file())
    }
    /// The Pokemon he is on now and how it is drawn: the surfer under him on the water (RD-8), else the one he rides on land.
    pub(crate) fn carrier(&self, game: &firered_native_prototype::Game) -> Option<(u16, LandMount)> {
        match game.surf {
            Some(s) => self.water_mount(s.species).map(|r| (s.species, r)),
            None => game.mount.and_then(|m| self.land_mount(m.species).map(|r| (m.species, r))),
        }
    }
    /// The lengths in seconds of the kind's RideIdle and RideWalk clips (0 where it has none).
    pub(crate) fn ride_seconds(&self, key: &str) -> [f32; 2] {
        self.entry(key).map_or([0.; 2], |m| m.ride_s)
    }
    /// RD-6 (amended): the rider is never scaled; the MOUNT is drawn at the size its rider motions were made for, its own native
    /// size (the importer's `ride_scale` is drawn over native, so the factor is its inverse). Returns that factor for the mount and
    /// how high the rider's origin goes: the mount's raise at that factor, less his own raise, so the motions (made in the mount's
    /// root space) put him where Let's Go does.
    pub(crate) fn rider_place(&self, kind: &str, rider: &str) -> Option<(f32, f32)> {
        let (k, r) = (self.entry(kind)?, self.entry(rider)?);
        let mount = 1. / k.ride_scale;
        Some((mount, mount * k.lift_m - r.lift_m))
    }
}
/// Models kept loaded beyond the ones on screen (decision D-14).
pub(crate) const CACHE_SIZE: usize = 32;

/// Which models stay loaded (D-14): load when the game first knows a model will be needed, never when
/// it must already be on screen. The catalogue lists every model at start but loads none. The
/// player's team is always loaded; every kind in the current map's wild table is warmed on entering
/// the map, one per frame so their first upload never lands in one frame; anything shown is touched;
/// and up to CACHE_SIZE models are kept, the least recently used dropped first, never the team or a
/// model on screen. Spawning a model that is not held still works (Catalog::scene loads it): that is
/// the last tier. One cache for every source.
#[derive(Resource, Default)]
pub(crate) struct ModelCache {
    pub(crate) held: HashMap<String, Handle<bevy::gltf::Gltf>>,
    pub(crate) lru: Lru,
    /// Waiting to be warmed, one per frame.
    pub(crate) queue: VecDeque<String>,
    /// The map whose wild kinds were last queued.
    pub(crate) map: String,
    /// Model key per species id, from the core data.
    pub(crate) species: HashMap<u16, String>,
    /// The current map's wild kinds, in table order without repeats.
    pub(crate) wild: Vec<String>,
    /// What the game expects to show soon: the team, then the current map's wild kinds (the warmer's list).
    pub(crate) wanted: Vec<String>,
}

/// Use order with a budget: most recently used first; trimming drops the least recently used key that
/// is not pinned (the team, anything on screen) until the budget is met, or nothing unpinned is left.
#[derive(Default)]
pub(crate) struct Lru {
    pub(crate) order: VecDeque<String>,
    pub pinned: HashSet<String>,
}

impl Lru {
    pub(crate) fn touch(&mut self, key: &str) {
        self.order.retain(|k| k != key);
        self.order.push_front(key.to_owned());
    }
    pub(crate) fn first(&self) -> Option<&String> {
        self.order.front()
    }
    /// The keys dropped to meet `budget`.
    pub(crate) fn trim(&mut self, budget: usize) -> Vec<String> {
        let mut dropped = Vec::new();
        while self.order.len() > budget {
            let Some(pos) = self.order.iter().rposition(|k| !self.pinned.contains(k)) else { break };
            dropped.extend(self.order.remove(pos));
        }
        dropped
    }
}

impl ModelCache {
    pub(crate) fn touch(&mut self, catalog: &Catalog, key: &str) {
        if !catalog.has(key) {
            return;
        }
        if !self.held.contains_key(key) {
            self.held.insert(key.to_owned(), catalog.gltf(key));
        }
        self.lru.touch(key);
    }
    pub(crate) fn trim(&mut self) {
        for key in self.lru.trim(CACHE_SIZE) {
            self.held.remove(&key);
        }
    }
    /// Models held right now (for the load probe and tests).
    pub(crate) fn held(&self) -> usize {
        self.held.len()
    }
    pub(crate) fn is_held(&self, key: &str) -> bool {
        self.held.contains_key(key)
    }
}

pub(crate) fn cache(
    mut cache: ResMut<ModelCache>,
    catalog: Res<Catalog>,
    session: Res<persistence::Session>,
    s: Res<Simulation>,
    field: Res<field_screen::Field>,
    roots: Query<&Character>,
) {
    let cache = &mut *cache;
    if cache.species.is_empty() {
        for (name, id) in &session.data.ids {
            if let Some(kind) = name.strip_prefix("SPECIES_") {
                cache.species.entry(*id).or_insert_with(|| firered_native_prototype::battle::kind_key_of(kind));
            }
        }
    }
    // Team: always.
    let team: Vec<String> = session.state.party.iter().filter_map(|m| cache.species.get(&m.species).cloned()).collect();
    // On entering a map: every kind in its wild table, warmed one per frame.
    if cache.map != s.game.map {
        cache.map = s.game.map.clone();
        cache.wild.clear();
        if let Some(land) = field.encounter_data.encounters.get(&firered_native_prototype::fishing::table_key(&s.world, &s.game.map)).and_then(|m| m.land.as_ref()) {
            for slot in &land.slots {
                // PX-1: a slot's LeafGreen kind can be met here too, so it is warmed with the rest.
                if let Some(lg) = &slot.lg {
                    let key = firered_native_prototype::battle::kind_key_of(&lg.species);
                    if !cache.queue.contains(&key) {
                        cache.queue.push_back(key.clone());
                    }
                    if !cache.wild.contains(&key) {
                        cache.wild.push(key);
                    }
                }
                let key = firered_native_prototype::battle::kind_key_of(&slot.species);
                if !cache.queue.contains(&key) {
                    cache.queue.push_back(key.clone());
                }
                if !cache.wild.contains(&key) {
                    cache.wild.push(key);
                }
            }
        }
    }
    let wanted: Vec<String> = team.iter().chain(&cache.wild).cloned().collect();
    cache.wanted = wanted;
    if let Some(key) = cache.queue.pop_front() {
        cache.touch(&catalog, &key);
    }
    let shown: Vec<String> = roots.iter().map(|r| r.key.clone()).collect();
    cache.lru.pinned = team.iter().chain(&shown).cloned().collect();
    for key in team.iter().chain(&shown) {
        if !cache.held.contains_key(key) || cache.lru.first() != Some(key) {
            cache.touch(&catalog, key);
        }
    }
    cache.trim();
}

/// A warming draw's size: the model at 2%, about a centimetre, for the one frame it is drawn.
pub(crate) const WARM_SCALE: f32 = 0.02;

/// Where a warming draw goes (D-35): a metre under the ground below `at` (the player, or the battle
/// stage), in the scene camera's view but behind the ground, so the scene camera itself prepares
/// everything its first real appearance needs (its own pipeline variants and shadow pass included).
pub(crate) fn spawn_warm(c: &mut Commands, catalog: &Catalog, key: &str, at: Vec3) -> Entity {
    let spot = at - Vec3::Y;
    let e = spawn(c, catalog, key, Role::Warm, spot);
    c.entity(e).insert(Transform::from_translation(spot).with_scale(Vec3::splat(WARM_SCALE)));
    e
}

/// Model warming (decisions D-34, D-35). The first time a kind is drawn costs 13-54 ms (its materials are
/// made, its textures set up, its animation graph built): a stutter if it lands while the player walks.
/// So each kind the game expects to show soon (the team, then the current map's wild kinds) is drawn
/// once first where it can't be seen: by the scene camera, at about a centimetre, a metre under the
/// ground (spawn_warm; a separate off-screen camera still left a 14 ms 95th percentile, D-35), then
/// removed. In a moment a hitch cannot be seen (the first 3 s, the 0.6 s after a cut
/// to a new map, a menu or text box) one kind per frame; outdoors while walking at most one every half
/// second. In a battle only while nothing is animating (D-35): not during the stage's intro sweep or a
/// hit shake, an attack, hurt or faint clip, or a model growing in; a dropped frame shows there. A kind
/// already shown some other way counts as drawn. Off for the look report, the load probe
/// and `--no-warm` (the felt-hitch comparison).
#[derive(Resource)]
pub(crate) struct Warmer {
    pub(crate) enabled: bool,
    pub(crate) warm: HashSet<String>,
    pub(crate) current: Option<(String, Entity, f32)>,
    pub(crate) cooldown: f32,
    pub(crate) since_cut: f32,
    pub(crate) map: String,
    pub(crate) started: f32,
    /// Warming draws made (smoke reports).
    pub(crate) drawn: u32,
    /// Of those, made while walking outdoors (each one a possible felt hitch).
    pub(crate) drawn_outdoors: u32,
}

impl Warmer {
    pub(crate) fn new(enabled: bool) -> Self {
        Self { enabled, warm: HashSet::new(), current: None, cooldown: 0., since_cut: 0., map: String::new(), started: 0., drawn: 0, drawn_outdoors: 0 }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn warm(
    mut c: Commands,
    mut warmer: ResMut<Warmer>,
    catalog: Res<Catalog>,
    cache: Res<ModelCache>,
    server: Res<AssetServer>,
    time: Res<Time>,
    s: Res<Simulation>,
    p: Res<Preferences>,
    session: Res<persistence::Session>,
    field: Res<field_screen::Field>,
    battle: Res<battle_screen::Screen>,
    stage: Res<battle_stage::StageState>,
    director: Res<super::super::battle_director::Director>,
    roots: Query<(Entity, &Character, &GlobalTransform)>,
    mut faints: Local<HashMap<Entity, f32>>,
) {
    let w = &mut *warmer;
    if !w.enabled || !p.pokemon_models {
        return;
    }
    let dt = time.delta_secs();
    w.started += dt;
    w.cooldown -= dt;
    w.since_cut += dt;
    if w.map != s.game.map {
        w.map = s.game.map.clone();
        w.since_cut = 0.;
    }
    let now = time.elapsed_secs();
    // In a world battle the calm moments are the buttons and a line of text (D-35); not a flash, a fade
    // or the return.
    let directed_calm = !director.directing() || director.choosing() || director.player.showing_line();
    let mut animating = battle.active && (stage.animating(now) || !directed_calm);
    let mut player = None;
    for (e, r, at) in &roots {
        if matches!(r.role, Role::Player) {
            player = Some(at.translation());
        }
        if r.ready && !matches!(r.role, Role::Sheet | Role::Warm | Role::Shown) {
            w.warm.insert(r.key.clone());
        }
        if matches!(r.role, Role::Battle(_)) {
            let playing = match r.action {
                Some((3 | 4, until)) => until > now,
                // A faint holds its last pose for ever: count its first two seconds.
                Some((5, _)) => now - *faints.entry(e).or_insert(now) < 2.,
                _ => false,
            };
            if !matches!(r.action, Some((5, _))) {
                faints.remove(&e);
            }
            animating |= playing || r.grown_from.is_some_and(|g| now - g < 0.35);
        }
    }

    // The kind being drawn: two frames once its scene is ready, then it goes (or after 10 s, if never).
    if let Some((key, e, age)) = &mut w.current {
        *age += dt;
        let ready = roots.get(*e).is_ok_and(|(_, r, _)| r.ready);
        if !ready && *age < 10. {
        } else if ready && *age < 10. && !w.warm.contains(key.as_str()) {
            // First frame drawn: mark it, keep it one more frame.
            w.warm.insert(key.clone());
        } else {
            c.entity(*e).despawn();
            w.warm.insert(key.clone());
            w.current = None;
        }
    }
    if w.current.is_none() && !animating {
        // In a battle only its calm moments count; there the half-second walking rule never applies.
        let hidden = if battle.active { true } else { w.started < 3. || w.since_cut < 0.6 || !super::super::field_free(&p, &s, &session, &field) };
        if hidden || w.cooldown <= 0. {
            let next = cache.wanted.iter().find(|k| {
                !w.warm.contains(k.as_str()) && catalog.has(k) && cache.is_held(k) && server.is_loaded_with_dependencies(&catalog.gltf(k))
            });
            if let Some(key) = next.cloned() {
                let at = if battle.active { battle_stage::spot(1) } else { player.unwrap_or(Vec3::ZERO) };
                let e = spawn_warm(&mut c, &catalog, &key, at);
                w.current = Some((key, e, 0.));
                w.drawn += 1;
                if !hidden {
                    w.drawn_outdoors += 1;
                    w.cooldown = 0.5;
                }
            }
        }
    }
}

/// Let's Go field scenery per slice map id, imported locally by tools/letsgo/import_letsgo_field.py.
/// Absent manifest = no scenery; the FireRed block scenery is used instead.
#[derive(Resource, Default)]
pub(crate) struct Scenery {
    /// Each map's scene files (asset paths). Having a key is what "this map has Let's Go scenery" means; the loaded
    /// handles are held by `SceneResidency`, only for the maps near the player.
    pub scenes: HashMap<String, Vec<String>>,
    /// Maps whose FireRed layout differs: kit pieces dress FireRed features on Let's Go terrain.
    pub overlay: std::collections::HashSet<String>,
    pub heights: HashMap<String, Heights>,
    /// Maps whose ground is FireRed's own (D-184, LS-3b): the import dropped the model's ground, and the game
    /// draws one from the height map, which follows FireRed's ledge rows.
    pub own_ground: std::collections::HashSet<String>,
    /// The level of each outdoor map (S2a, SW-15, BL-3258; `spread_bases`): a map without a Let's Go height map stands flat
    /// at it, a map with one is lifted by it, so every border is level (Viridian City stands where Route 1's north edge is,
    /// and Route 22 is lifted to stand level with Viridian City). Filled once the world is loaded.
    pub bases: HashMap<String, f32>,
    /// The ramps of the maps that carry one (`fit_levels`): rise per tile along x and z about the height map's centre. The ramp is part of
    /// the map's height grid (`Heights::tilt`, so the game's ground and everything stood on it follow); the Let's Go scenes are turned by it.
    pub slopes: HashMap<String, [f32; 2]>,
    pub(crate) bases_done: bool,
    /// SF-10: maps the import marks as caves (a map nothing joins whose model has no tree): no sky over them.
    pub caves: std::collections::HashSet<String>,
    /// SF-4: the FireRed entry cells each map's Let's Go buildings stand on (the import's `fit.buildings`); the
    /// kit draws no door of its own there.
    pub doors: HashMap<String, Vec<firered_native_prototype::Cell>>,
    /// BL-3264: the FireRed sign cells each map's Let's Go signs were moved onto (the import's `fit.signs`); the game
    /// stands its signpost on every other signpost.
    pub signs: HashMap<String, Vec<firered_native_prototype::Cell>>,
    /// FA-8: where one stands on a piece in a built room (a bed), by map id: the piece's floor rectangle (x0, z0,
    /// x1, z1) and the height one stands at. Filled with the bases.
    pub stands: HashMap<String, Vec<([f32; 4], f32)>>,
    /// V-1: a scene that is drawn only while a person of FireRed's is there: by map id and scene number, the map and picture of the
    /// object (Vermilion's S.S. ANNE is the object `OBJ_EVENT_GFX_SS_ANNE` of `ssanne_exterior`, gone when its hide flag is set).
    pub gone_with: HashMap<(String, usize), (String, String)>,
    /// V-1: the edges of a map ("up", "down", "left", "right") past which the import draws the sea and a pier: no grass is laid there.
    pub sea_edges: HashMap<String, Vec<String>>,
    /// V-1: the asset paths of the ship made for the leaving scene (ss_anne_screen.rs), by file: the ship's middle on its own origin,
    /// its bow to the west, as long as FireRed's picture of it.
    pub leaving_ships: std::collections::HashSet<String>,
}
impl Scenery {
    /// 0.17.1: a map the import drew outdoor scenery on (a Let's Go scene of its own that is not a cave's) is outdoors, whatever FireRed's map type
    /// says: the S.S. ANNE's dock is `MAP_TYPE_INDOOR` in FireRed and is the pier, the sea and the ship. The manifest's own entry decides, never a name.
    pub fn draws_outdoors(&self, id: &str) -> bool {
        self.scenes.get(id).is_some_and(|s| !s.is_empty()) && !self.caves.contains(id)
    }
}
/// Let's Go ground height (tiles) sampled on a FireRed tile grid, plus kept Let's Go tree trunks.
pub(crate) struct Heights {
    pub(crate) res: f32,
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) grid: Vec<f32>,
    pub trees: Vec<Vec2>,
    /// The samples (as `grid`) where the area's own model has no ground and the game draws it (BL-3103); empty
    /// when the import gave none (a map whose ground the game draws whole, or an older import).
    pub holes: Vec<bool>,
    /// How much of each FireRed cell (row by row) the area's models cover with things more than a quarter of a
    /// tile high (WR-2); empty for an older import.
    pub cover: Vec<f32>,
    /// WR-8: how the area's own ground looks along each of the map's edges against the kit grass (by FireRed
    /// direction: "up", "down", "left", "right"; linear colour factors), for a map drawn by its own model.
    pub edge_tints: HashMap<String, [f32; 3]>,
    /// A cave's own floor colour against the kit's soil (D-505): the tint of the soil the game fills a ladder's opening with.
    pub floor_tint: Option<[f32; 3]>,
    /// 0.17.1: the colour of the Let's Go area's ground against the kit grass, for a map whose ground is FireRed's own (the grass is tinted by it).
    pub ground_tint: Option<[f32; 3]>,
    /// The sea's surface level where the import measured it (a harbour map): a water cell the model's ground leaves bare is drawn as sea at this level, never as a hole.
    pub water: Option<f32>,
    /// The cells a neighbouring area's model draws on this map (the import lists them): the game draws no ground of its own there.
    pub neighbour: std::collections::HashSet<(i32, i32)>,
    /// M1: the ground footprints (x0, x1, z0, z1) of the buildings the area's models draw, overhangs included.
    pub buildings: Vec<[f32; 4]>,
    /// SF-6: the blocking cells the area's models leave bare that the import fills with the area's own Let's Go
    /// things (drawn in the map's last scene, `<map>_fills.glb`). None for an older import (the kit fills them).
    pub fills: Option<Vec<(i32, i32)>>,
    /// SF-8: the tall-grass cells the area's models draw no grass on (the game's grass goes there). None for an
    /// older import (the kit's grass on every tall-grass cell of a dressed map).
    pub grass_missing: Option<Vec<(i32, i32)>>,
    /// S-17: FireRed's water cells the game draws itself, one entry per pond: its water level and its cells.
    pub ponds: Vec<(f32, Vec<(i32, i32)>)>,
    /// S-16: the importer that made this file lays the ground picture on every walkable quad (field `walked_ground`); a file
    /// made before it (the released maps) is drawn by the old rules.
    pub walked_ground: bool,
}
