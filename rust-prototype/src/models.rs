//! Imported scene hierarchies keep skin joints, materials and authored clips intact.
use super::*;
use super::battle_director;
use firered_native_prototype::battle_sea;
use firered_native_prototype::made_move;
use firered_native_prototype::show::AttackClass;
use fr3d_import_lines::entry_left_out;
use bevy::camera::{RenderTarget, visibility::RenderLayers};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::render::render_resource::TextureFormat;
use bevy::scene::SceneInstanceReady;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Duration;

/// Whether a model stands still because a battle runs: everything of the field does, except what the battle's own picture plays (its Pokemon and
/// people) and the wild Pokemon that roam on beside it, which keep their idle and walk clips as in the field (`roam::RoamCtx::battle`).
pub(super) fn held_by_battle(role: Role, battle_active: bool) -> bool {
    battle_active && !matches!(role, Role::Battle(_) | Role::Trainer(_) | Role::Onlooker(_) | Role::Wild(_))
}

/// Asks the follower's model for the mood motion it plays when talked to.
pub(super) fn follower_mood(roots: &mut Query<&mut Character>, asked: &'static [&'static str]) {
    for mut root in roots.iter_mut().filter(|r| matches!(r.role, Role::Follower)) {
        root.mood = Some(asked);
    }
}

#[derive(Clone, Copy)]
pub(super) enum Role {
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
    /// A person of the map who stands round an arena battle and watches (their local id, `battle_onlookers`).
    Onlooker(u16),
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
    /// One in a gym's stands (world_layer::Seat), by its place in the map's list: sits where the layer has it, and nothing else.
    Seated(usize),
}

/// The key that draws a seat's model: its own, else the first look of the same number (`tr0027_02_..` as `tr0027_00_..`), Let's Go's
/// Pikachu as the game's. None: nobody is drawn there.
fn seat_key<'a>(model: &str, keys: impl Iterator<Item = &'a str> + Clone) -> Option<&'a str> {
    let own = keys.clone().find(|k| *k == model);
    if own.is_some() || model.ends_with("_pikachu") {
        return own.or_else(|| keys.clone().find(|k| *k == "pikachu"));
    }
    let first = format!("{}_00_", model.split('_').next()?);
    keys.filter(|k| k.starts_with(&first) && !k.contains(['-', '@'])).min()
}
/// Size factor for a battle model (D-31): one that was not ready when the stage appeared grows in over
/// 0.3 s instead of popping in; one that was ready at once is full size. (The W2 battle director will
/// also hold the opening line for it; this stays as the fallback.)
fn grow(root: &mut Character, now: f32) -> f32 {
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
pub(super) enum Load {
    Pending,
    Ready,
    Failed,
}
/// Marks a model whose scene or any file under it failed to load (the asset server says so), so nothing waits for it.
pub(super) fn watch_loads(server: Res<AssetServer>, mut roots: Query<(&mut Character, &SceneRoot)>) {
    for (mut root, scene) in &mut roots {
        if !root.ready && !root.failed && matches!(server.recursive_dependency_load_state(scene.0.id()), bevy::asset::RecursiveDependencyLoadState::Failed(_)) {
            eprintln!("[slice-model] FAILED to load {}", root.key);
            root.failed = true;
        }
    }
}
#[derive(Component)]
pub(super) struct Character {
    pub key: String,
    pub ready: bool,
    /// Its clips run this many times as fast: a move played as its game made it sets it (made_play.rs), else 1.
    pub pace: f32,
    /// Radians it leans about its own x axis, and whether it is kept out of sight (a trainer): a made move's, like `pace`.
    pub lean: f32,
    pub veiled: bool,
    /// Its scene (or a file it needs) failed to load: it will never be ready (`watch_loads`).
    pub failed: bool,
    role: Role,
    previous: Option<Vec3>,
    /// The clip a movement plays and its rate, chosen once for the movement (gait.rs); `motion` is the clip asked for.
    mover: firered_native_prototype::gait::Mover,
    motion: usize,
    rate: f32,
    /// The one-shot clip playing (an attack, a hurt, a faint) and when it is given up on.
    action: Option<(usize, f32)>,
    /// The director asked for a clip and it has not ended yet (the director's beat waits for it).
    acting: bool,
    /// The attack clip a move asks by name, played in the class clip's place (`asked_motion`).
    asked_clip: Option<String>,
    /// When the update loop first saw it, and when it started growing in (D-31).
    first_seen: Option<f32>,
    grown_from: Option<f32>,
    /// Its animation player has its clips (see attach_clips).
    animated: bool,
    /// Idle held still at this many seconds (the look report's measured pictures), else None.
    hold: Option<f32>,
    /// A trainer: the director's send-out count last seen (its Throw clip plays once for each), and its defeat was shown.
    throw_seen: u32,
    beaten_shown: bool,
    /// A field move's Pokemon has played its attack.
    attacked: bool,
    /// A person: the bows its script movement has made it take that were played (the Bow clip, once each).
    bows_seen: u32,
    /// The last clip asking of a made move that was taken up (`Player::made_clip`).
    clip_seen: u32,
    /// The last run of a made move that was taken up (`Player::made_run`).
    run_seen: u32,
    /// Whether this send-out's landing was taken up (`Player::landing`).
    landed: bool,
    /// The ride sheet's motion (R5): a `Ride...` clip of the model by name, held at a moment (seconds) or playing, in place of
    /// the usual clips while it is set.
    ride: Option<(String, Option<f32>)>,
    /// The follower's mood motion asked for when it is talked to (follower::mood_clips), until it has played or it walks.
    mood: Option<&'static [&'static str]>,
    /// How fast the ride motion plays (1 at the pace it was made for), set with `ride` by the field while riding.
    ride_rate: f32,
    /// A swimmer or tuber treading on a water cell this frame (swim::treads): rings spread from him, on the water at `water_y`.
    swimming: bool,
    water_y: f32,
    /// A treading swimmer on his way to another cell: he leans into it (swim::LEAN) and rings are born twice as often.
    gliding: bool,
    /// The treading sway his rotation carries this frame (radians), taken off before the next turn is blended.
    sway: f32,
    /// How far a treading person is from his standing stance (0) to the place of his treading clip (1).
    floating: f32,
    /// A tuber on water this frame: his swim ring's colour (swim::tube_of).
    tube: Option<[f32; 3]>,
    /// How high the rider's origin stands above the player's cell (the mount's raise), metres: 0 when not riding.
    rider_lift: f32,
    /// Its hop, and how high that has it now (gait::Hopping: a hop cut short comes down, never in one frame).
    hop: firered_native_prototype::gait::Hopping,
    /// A battler whose status, as the director shows it, is sleep: its eyes are shut, it rests (its sleep motion or a slowed idle) and a Z rises over it.
    pub(super) asleep: bool,
    /// A battler partway into its ball, or in the ball's light: no blink, as at a faint.
    pub(super) in_light: bool,
    /// A person on a chair or a stool this frame: drawn with his feet on the floor, playing his chair loop.
    seated: bool,
}
pub(super) struct Model {
    /// The .glb under assets/. Loaded the first time something needs it (151 Pokémon would be a
    /// few hundred MB in memory if all were loaded at start), and dropped when nothing shows it.
    path: String,
    /// Drawn height in tiles (metres), from the importer.
    height: f32,
    /// What a move sizes by this Pokemon's body (the importer's `battle_m`, from Let's Go's own files; none without them).
    battle_m: Option<f32>,
    /// How tall Let's Go's battle draws this Pokemon (the importer's `battle_drawn_m`; none without it).
    battle_drawn_m: Option<f32>,
    /// "walk", "hop" (no walking clip: it gets around on its idle animation) or "static".
    moves: String,
    /// Pokédex number (0 for people).
    dex: u16,
    /// A Mega Evolution or a regional form (the manifest's `mega_of` or `form_of`): it carries its base kind's number, so a
    /// lookup of a model by number never takes it for the kind itself (`Catalog::kind_of_dex`, `land_mount_in`).
    form: bool,
    /// Tiles per second when roaming, from the kind's base Speed (D-17); 1.5 for older imports.
    roam_speed: f32,
    /// Tiles per second the ground must pass under the model for its feet to stand still in the Idle/Walk/Run clip at 1x
    /// (0 = unknown), used to pick the clip and the playback rate (gait.rs). The importer measures it from the made
    /// clips (`stride_speed`, BL-3183); a clip it could not measure (a flier or a crawler has no planted foot) and an
    /// import from before it keep the recorded Origin travel (`clip_speed`).
    stride: [f32; 3],
    /// The moment (seconds) of the Walk and Run clips at which a foot has just been planted: where a walk starts.
    plant: [f32; 3],
    /// The Walk and Run clips that slide as they are, with the curve they are played through (gait::Warp; the importer's `clip_warp`).
    warp: [Option<firered_native_prototype::gait::Warp>; 3],
    /// What the plan of its walk reads (`gait::plan`): the stride above, `clip_rate`, `hop_over`, each clip's length (`clip_s`), which strides are
    /// measured planted feet, and the stretches in the air (`clip_air`, carried into the walk's phase by the clip's curve).
    legs: firered_native_prototype::gait::Legs,
    /// Length of the Idle clip in seconds, from the importer (1.4 for older imports).
    idle_s: f32,
    /// How high it usually floats above the ground in metres (0 on the ground), from the importer.
    float_m: f32,
    /// Roaming, it idles with Let's Go's field idle (else with the battle idle), from the importer (D-36).
    field_idle: bool,
    /// How high it usually floats in the field idle, metres.
    field_low_m: f32,
    /// A factor of the model file's own size (the people table's size, PM-9: the smashable rock is the kit's
    /// boulder, smaller); 1 for every other entry.
    scale: f32,
    /// FT-8: the moment of the Idle clip (seconds) a portrait holds, where the face is most level, from the importer
    /// (0, the first frame, for an import from before it and for a model without it).
    portrait_s: f32,
    /// FT-9: the cylinder the model stays inside while it turns and plays its idle on the POKeDEX page, from the importer:
    /// distance from its turn axis, lowest and highest point, metres (None for an import from before it).
    turn: Option<(f32, f32, f32)>,
    /// A person with a Throw clip: the moment of it (seconds) at which the hand lets the ball go, from the importer.
    throw_release: Option<f32>,
    /// Seconds into the physical and the special attack clip (the `Attack` and `Special` clips: the first of each kind the import holds)
    /// at which the attacker lets its move go (Let's Go's own mark: ButuriStart or EffectStart); 0 where the import has no mark.
    attack_release: [f32; 2],
    /// Every attack clip of the import by its own name, with its own mark's seconds (0 without one).
    attack_marks: Vec<(String, f32)>,
    /// RD-1: the importer found the kind rideable: its made model carries RideIdle and RideWalk and the player's made model its
    /// rider's motions (tools/letsgo/ride_rule.py). False for an import from before riding, and for everything that is not a kind.
    rideable: bool,
    /// RD-7: this model is Let's Go's bicycle, which RED rides when he has no Pokemon to ride (the importer's `bicycle`).
    bicycle: bool,
    /// RD-6: the kind's drawn size over the size it was made at (1 where the import says none; a ridden mount is drawn at the inverse
    /// of it, the rider at 1), and the length in seconds of its RideIdle and RideWalk.
    ride_scale: f32,
    ride_s: [f32; 2],
    /// RD-1: the files make the kind a water rider (the importer's `ride_medium`): not ridden on land. And the ride-walk speed,
    /// metres a second at the size drawn.
    ride_water: bool,
    ride_speed: f32,
    /// The highest point of the ride pose at the size drawn, metres (the importer's `ride_top_m`; 0 when it says none).
    ride_top: f32,
    /// How high the importer raised the model to stand it on the floor, metres (0 where it says none).
    lift_m: f32,
    /// The mean height of the waist in the model's treading clip `Float`, metres (the importer's `float_waist_m`; 0 without it).
    float_waist_m: f32,
    /// The mean height of the waist in the model's chair loop `Sit`, metres (the importer's `sit_waist_m`; 0 without it).
    sit_waist_m: f32,
    /// Where that loop holds the waist off the model's own axis, metres (x, and z forward): `sit_waist_aside_m`, written only where it
    /// stands well off it.
    sit_waist_aside_m: [f32; 2],
    /// The clip this Pokemon plays for each attack motion number from 30 (the importer's `motions`, its row of Let's Go's table; empty
    /// without one).
    motions: Vec<String>,
    /// The model's longest side in metres at its own size, from the importer for a thing (0 when unknown): what a close view
    /// scales it by (exhibit.rs).
    extent: f32,
    /// The thing's own width, height and depth in metres, from the importer (zero when unknown).
    size: Vec3,
    /// How high the walk carries it, metres; None where the importer measured nothing (a model that is not Let's Go's).
    walk_low_m: Option<f32>,
}
#[derive(Resource)]
pub(super) struct Catalog(HashMap<String, Model>, AssetServer);
/// The model key of a Pokemon in the PC (`pokemon_key`'s forms, for a box slot).
pub(super) fn box_pokemon_key(data: &firered_native_prototype::core::Data, b: &firered_native_prototype::core::BoxPokemon) -> String {
    worn_key(firered_native_prototype::fr_forms::box_pokemon_key(data, b, species_form_key(data, b.species, b.form)), b.is_shiny())
}
impl Catalog {
    /// A catalog that holds no model (a test with no assets: nobody is drawn).
    #[cfg(test)]
    pub(super) fn empty(server: AssetServer) -> Self {
        Catalog(HashMap::new(), server)
    }
}
/// A model file that is never there (a kind the catalog does not hold, or --break-model).
const MISSING: &str = "models/missing/missing.glb";

/// The assets folder beside the exe (else ./assets).
pub(super) fn asset_root() -> std::path::PathBuf {
    // BUG-24511ded: asked once. Each call asked the file system whether the folder is there, and `hold_textures` called it every frame: 240 and 427 ms in
    // frames with nothing new, on a busy disk. The folder stays where the program is.
    static ROOT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    ROOT.get_or_init(find_asset_root).clone()
}
fn find_asset_root() -> std::path::PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets"))).filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into())
}

/// Asks for a glTF file or one of its parts, and logs, with the caller, every request that makes the asset server read
/// the file (BL-3287). Bevy 0.17 answers a request for a part nothing holds any more by reading and parsing the whole file
/// again (`load_internal` loads the base file for every new label), one read per part asked for; a part still held, or
/// already loading, is answered with no read.
#[track_caller]
pub(super) fn load_glb<A: Asset>(server: &AssetServer, path: bevy::asset::AssetPath<'static>) -> Handle<A> {
    use bevy::asset::LoadState;
    let reads = server.get_path_id(path.clone()).is_none_or(|id| matches!(server.get_load_state(id), None | Some(LoadState::NotLoaded | LoadState::Failed(_))));
    if reads {
        super::title_gate::asked(&path.path().to_string_lossy());
        eprintln!("[glb] t={:.3} read {path} for {}", super::stutter_smoke::seconds(), std::panic::Location::caller());
    }
    server.load(path)
}

/// Whether the asset server already holds the plain `path` of a glTF file as loading or loaded (`load_glb` then reads nothing).
pub(super) fn plain_path_known(server: &AssetServer, path: &str) -> bool {
    use bevy::asset::LoadState;
    server.get_path_id(bevy::asset::AssetPath::from(path.to_owned())).is_some_and(|id| !matches!(server.get_load_state(id), None | Some(LoadState::NotLoaded | LoadState::Failed(_))))
}

/// A kind's model key: its FireRed name by the one key rule (battle::kind_key_of: nidoran_f, mr_mime), whatever the
/// player named it.
pub(super) fn species_key(data: &firered_native_prototype::core::Data, species: u16) -> String {
    data.ids
        .iter()
        .find(|(k, v)| **v == species && k.starts_with("SPECIES_"))
        .map_or_else(|| format!("#{species}"), |(k, _)| firered_native_prototype::battle::kind_key_of(k.trim_start_matches("SPECIES_")))
}
/// FV-10: the model key of a kind's form: the kind's key and `_alola` for an Alolan form (`forms::Row::key`).
pub(super) fn species_form_key(data: &firered_native_prototype::core::Data, species: u16, form: u8) -> String {
    let key = species_key(data, species);
    if form == firered_native_prototype::forms::ALOLAN { format!("{key}{}", firered_native_prototype::forms::ALOLAN_SUFFIX) } else { key }
}
/// SH-3: the key of the model that draws a Pokemon of the kind-or-form key `key`, wearing the kind's shiny colours when `shiny` and the
/// catalog holds the shiny model (an install made before `letsgo_pokemon` recipe 12 holds none: the kind's own is drawn).
pub(super) fn worn_key(key: String, shiny: bool) -> String {
    worn_key_in(HELD_KEYS.get(), key, shiny)
}
/// `worn_key` against the catalog's held keys (None: no catalog read yet). A kind with no model at all (kinds 152+ without the
/// Brilliant Diamond import, UNOWN's letters, DEOXYS) keeps its shiny key: its picture is FireRed's front, and FireRed has it in
/// the shiny colours too (`portraits::pick`). A kind drawn by a model wears the shiny model, else its own (SH-3).
pub(super) fn worn_key_in(held: Option<&std::collections::HashSet<String>>, key: String, shiny: bool) -> String {
    if !shiny {
        return key;
    }
    let wanted = format!("{key}{SHINY}");
    let Some(held) = held else { return wanted };
    if held.contains(&wanted) {
        wanted
    } else if held.contains(&key) {
        key
    } else {
        wanted
    }
}
/// The model key of a Pokemon: its kind's, its regional form's, FireRed's own forms (an UNOWN's letter, DEOXYS's ATTACK Forme: `fr_forms`),
/// each in its shiny colours when its ids say it is shiny (`core::is_shiny`, SH-1).
pub(super) fn pokemon_key(data: &firered_native_prototype::core::Data, m: &firered_native_prototype::core::Pokemon) -> String {
    worn_key(firered_native_prototype::fr_forms::pokemon_key(data, m, species_form_key(data, m.species, m.form)), m.is_shiny())
}
/// `species_form_key` of one of the player's Pokemon, shiny as its ids say (`core::is_shiny`, SH-1).
pub(super) fn mon_key(data: &firered_native_prototype::core::Data, m: &firered_native_prototype::core::Pokemon) -> String {
    pokemon_key(data, m)
}
impl Catalog {
    /// A model's entry: the key's own, else (a form whose model is not imported yet: `rattata_alola`, `unown_b`, `castform_rainy`,
    /// `deoxys_attack`; a shiny model that was not made: `pikachu_shiny`) its kind's, so it is drawn as the kind until its own model is there.
    fn entry(&self, key: &str) -> Option<&Model> {
        self.0.get(key).or_else(|| {
            let kind = key.strip_suffix(firered_native_prototype::forms::ALOLAN_SUFFIX).or_else(|| key.strip_suffix(SHINY)).or_else(|| firered_native_prototype::fr_forms::base_key(key))?;
            self.entry(kind)
        })
    }
    /// Every imported Pokémon, in Pokédex order (the look report's list).
    pub(super) fn pokemon_keys(&self) -> Vec<String> {
        let mut keys: Vec<(u16, String)> = self.0.iter().filter(|(_, m)| m.dex > 0).map(|(k, m)| (m.dex, k.clone())).collect();
        keys.sort();
        keys.into_iter().map(|(_, k)| k).collect()
    }
    /// The model's Idle, Walk and Run stride speeds (0 = none), for the follower's mount rule.
    pub(super) fn stride(&self, key: &str) -> [f32; 3] {
        self.entry(key).map_or([0.; 3], |m| m.stride)
    }
    /// `second_special` for the kind's own row.
    pub(super) fn asks_second_special(&self, key: &str, number: Option<u32>) -> bool {
        self.entry(key).is_some_and(|m| second_special(number, &m.motions))
    }
    /// Drawn height in metres (1 when unknown).
    pub(super) fn height(&self, key: &str) -> f32 {
        self.entry(key).map_or(1., |m| m.height)
    }
    /// The kind's battle size in metres, where the import read one from Let's Go's files.
    pub(super) fn battle_size(&self, key: &str) -> Option<f32> {
        self.entry(key).and_then(|m| m.battle_m)
    }
    pub(super) fn battle_drawn(&self, key: &str) -> Option<f32> {
        self.entry(key).and_then(|m| m.battle_drawn_m)
    }
    /// Length of the kind's Idle clip in seconds.
    pub(super) fn idle_seconds(&self, key: &str) -> f32 {
        self.entry(key).map_or(1.4, |m| m.idle_s)
    }
    /// How high the kind usually floats, in metres (0 on the ground).
    pub(super) fn walk_low(&self, key: &str) -> Option<f32> {
        self.entry(key).and_then(|m| m.walk_low_m)
    }
    pub(super) fn float_height(&self, key: &str) -> f32 {
        self.entry(key).map_or(0., |m| m.float_m)
    }
    /// FT-9: the kind's turning envelope (radius, lowest, highest; metres, at the size it is drawn), when the import wrote it.
    pub(super) fn turn_envelope(&self, key: &str) -> Option<(f32, f32, f32)> {
        self.entry(key).and_then(|m| m.turn.map(|(r, lo, hi)| (r * m.scale, lo * m.scale, hi * m.scale)))
    }
    /// FT-8: the moment of the kind's Idle clip a portrait holds, in seconds (0 when the import did not say).
    pub(super) fn portrait_s(&self, key: &str) -> f32 {
        self.entry(key).map_or(0., |m| m.portrait_s)
    }
    /// Roaming, it idles with Let's Go's field idle (not the battle one), and how high it floats in it.
    pub(super) fn field_idle(&self, key: &str) -> Option<f32> {
        self.entry(key).filter(|m| m.field_idle).map(|m| m.field_low_m)
    }
    /// A thing's longest side in metres at its own size (0 when the import did not say).
    pub(super) fn extent(&self, key: &str) -> f32 {
        self.entry(key).map_or(0., |m| m.extent)
    }
    /// A thing's own width, height and depth in metres (zero when the import did not say).
    pub(super) fn size(&self, key: &str) -> Vec3 {
        self.entry(key).map_or(Vec3::ZERO, |m| m.size)
    }
    pub(super) fn scene(&self, key: &str) -> Handle<Scene> {
        load_glb(&self.1, GltfAssetLabel::Scene(0).from_asset(self.path(key)))
    }
    /// The model file's asset path. Every caller checks `has` first or takes the key from the catalog; a
    /// kind it does not hold gets a file that is not there, so it is not drawn (the game goes on).
    pub(super) fn path(&self, key: &str) -> String {
        match self.entry(key) {
            Some(m) => m.path.clone(),
            None => {
                warn!("no model for {key}");
                MISSING.into()
            }
        }
    }
    pub(super) fn gltf(&self, key: &str) -> Handle<bevy::gltf::Gltf> {
        load_glb(&self.1, self.path(key).into())
    }
    /// How a roaming Pokémon with this model gets around (BL-2866), at its base-Speed pace (D-17).
    pub(super) fn movement(&self, key: &str) -> Option<firered_native_prototype::roam::Movement> {
        use firered_native_prototype::roam::Movement;
        let m = self.entry(key)?;
        let speed = m.roam_speed.clamp(1.2, 2.2);
        Some(match m.moves.as_str() {
            "hop" => Movement::Hop(speed),
            "static" => Movement::Static,
            _ => Movement::Walk(speed),
        })
    }
    /// The tiles one hop covers where this kind's follower hops on its standing clip at `pace` (`gait::plan`: its `hop_over`, or a gait no
    /// faster than CYCLES_MAX cannot keep); None where it plays a clip.
    pub(super) fn hop_tiles_at(&self, key: &str, pace: Option<f32>) -> Option<u32> {
        let m = self.entry(key)?;
        let pace = pace.filter(|p| p.is_finite() && *p > 0.)?;
        match firered_native_prototype::gait::plan(&m.legs, pace, None) {
            firered_native_prototype::gait::Plan::Hop { tiles } => Some(tiles),
            _ => None,
        }
    }
    /// Local fix: NPC spawns must skip models that are not in the manifest (no Let's Go dump present).
    pub(super) fn has(&self, key: &str) -> bool {
        self.entry(key).is_some()
    }
    /// Where the model's Throw clip lets the ball go (seconds into it); None for a model with no Throw clip.
    pub(super) fn throw_release(&self, key: &str) -> Option<f32> {
        self.entry(key).and_then(|m| m.throw_release)
    }
    /// Every kind's attack release (physical, special) in seconds, for the director: only the kinds that have a mark.
    pub(super) fn attack_releases(&self) -> HashMap<String, [f32; 2]> {
        self.0.iter().filter(|(_, m)| m.attack_release != [0.; 2]).map(|(k, m)| (k.clone(), m.attack_release)).collect()
    }
    /// Every kind's mark for the clip it plays at each attack number from 30 (`numbered_marks`), for the director.
    pub(super) fn attack_marks(&self) -> HashMap<String, [f32; 13]> {
        self.0.iter().filter(|(_, m)| m.attack_release != [0.; 2] || m.attack_marks.iter().any(|(_, s)| *s > 0.)).map(|(k, m)| (k.clone(), numbered_marks(m))).collect()
    }
    /// Pokédex number (0 for people).
    pub(super) fn dex(&self, key: &str) -> u16 {
        self.entry(key).map_or(0, |m| m.dex)
    }
    /// The kind (never a form of it) whose Pokédex number is `dex`: the one place a model is looked up by number.
    pub(super) fn kind_of_dex(&self, dex: u16) -> Option<String> {
        kind_of_dex_in(&self.0, dex)
    }
    /// RD-1: the kind can be ridden (the importer read it from the made files; nothing is listed here).
    pub(super) fn rideable(&self, key: &str) -> bool {
        self.entry(key).is_some_and(|m| m.rideable)
    }
    /// RD-1: the Pokemon of Pokedex number `dex` as a mount for the land, if its made model carries the riding motions and the
    /// files do not make it a water rider (the manifest's `rideable` and `ride_medium`): the model's key, the Mount (its speed from the
    /// ride-walk clip at native size, riding.json's line), the factor the mount is drawn at, how high the rider's origin goes and the
    /// ride-walk speed in metres a second at that size.
    pub(super) fn land_mount(&self, dex: u16) -> Option<LandMount> {
        mount_with_file(&self.0, dex, false, &mount_file_there)
    }
    /// RD-8: the same for the water: the kind whose made files make it a water rider (the importer's `ride_medium`), as he rides it
    /// when he surfs. The one lookup of land_mount, asked for the other medium.
    pub(super) fn water_mount(&self, dex: u16) -> Option<LandMount> {
        mount_with_file(&self.0, dex, true, &mount_file_there)
    }
    /// The Pokemon he is on now and how it is drawn: the surfer under him on the water (RD-8), else the one he rides on land.
    pub(super) fn carrier(&self, game: &firered_native_prototype::Game) -> Option<(u16, LandMount)> {
        match game.surf {
            Some(s) => self.water_mount(s.species).map(|r| (s.species, r)),
            None => game.mount.and_then(|m| self.land_mount(m.species).map(|r| (m.species, r))),
        }
    }
    /// A mount's `lift` is made with RED's own raise (mount_in): the one who rides sits by their own.
    pub(super) fn lift_of(&self, lift: f32, rider: &str) -> f32 {
        match (self.entry(PLAYER), self.entry(rider)) {
            (Some(red), Some(own)) => lift + red.lift_m - own.lift_m,
            _ => lift,
        }
    }
    /// The lengths in seconds of the kind's RideIdle and RideWalk clips (0 where it has none).
    pub(super) fn ride_seconds(&self, key: &str) -> [f32; 2] {
        self.entry(key).map_or([0.; 2], |m| m.ride_s)
    }
    /// RD-6 (amended): the rider is never scaled; the MOUNT is drawn at the size its rider motions were made for, its own native
    /// size (the importer's `ride_scale` is drawn over native, so the factor is its inverse). Returns that factor for the mount and
    /// how high the rider's origin goes: the mount's raise at that factor, less his own raise, so the motions (made in the mount's
    /// root space) put him where Let's Go does.
    pub(super) fn rider_place(&self, kind: &str, rider: &str) -> Option<(f32, f32)> {
        let (k, r) = (self.entry(kind)?, self.entry(rider)?);
        let mount = 1. / k.ride_scale;
        Some((mount, mount * k.lift_m - r.lift_m))
    }
}
/// Models kept loaded beyond the ones on screen (decision D-14).
pub(super) const CACHE_SIZE: usize = 32;

/// Which models stay loaded (D-14): load when the game first knows a model will be needed, never when
/// it must already be on screen. The catalogue lists every model at start but loads none. The
/// player's team is always loaded; every kind in the current map's wild table is warmed on entering
/// the map, one per frame so their first upload never lands in one frame; anything shown is touched;
/// and up to CACHE_SIZE models are kept, the least recently used dropped first, never the team or a
/// model on screen. Spawning a model that is not held still works (Catalog::scene loads it): that is
/// the last tier. One cache for every source.
#[derive(Resource, Default)]
pub(super) struct ModelCache {
    held: HashMap<String, Handle<bevy::gltf::Gltf>>,
    lru: Lru,
    /// Waiting to be warmed, one per frame.
    queue: VecDeque<String>,
    /// The maps whose wild kinds were last queued (`maps_to_warm`).
    near: Vec<String>,
    /// Model key per species id, from the core data.
    species: HashMap<u16, String>,
    /// The current map's wild kinds, in table order without repeats.
    wild: Vec<String>,
    /// What the game expects to show soon: the team, then the current map's wild kinds (the warmer's list).
    pub(super) wanted: Vec<String>,
}

/// Use order with a budget: most recently used first; trimming drops the least recently used key that
/// is not pinned (the team, anything on screen) until the budget is met, or nothing unpinned is left.
#[derive(Default)]
pub(super) struct Lru {
    order: VecDeque<String>,
    pub pinned: HashSet<String>,
}

impl Lru {
    pub(super) fn touch(&mut self, key: &str) {
        self.order.retain(|k| k != key);
        self.order.push_front(key.to_owned());
    }
    pub(super) fn first(&self) -> Option<&String> {
        self.order.front()
    }
    /// The keys dropped to meet `budget`.
    pub(super) fn trim(&mut self, budget: usize) -> Vec<String> {
        let mut dropped = Vec::new();
        while self.order.len() > budget {
            let Some(pos) = self.order.iter().rposition(|k| !self.pinned.contains(k)) else { break };
            dropped.extend(self.order.remove(pos));
        }
        dropped
    }
}

impl ModelCache {
    fn touch(&mut self, catalog: &Catalog, key: &str) {
        if !catalog.has(key) {
            return;
        }
        if !self.held.contains_key(key) {
            self.held.insert(key.to_owned(), catalog.gltf(key));
        }
        self.lru.touch(key);
    }
    fn trim(&mut self) {
        for key in self.lru.trim(CACHE_SIZE) {
            self.held.remove(&key);
        }
    }
    /// Models held right now (for the load probe and tests).
    pub(super) fn held(&self) -> usize {
        self.held.len()
    }
    pub(super) fn is_held(&self, key: &str) -> bool {
        self.held.contains_key(key)
    }
}

/// The maps whose wild kinds are warmed from `map` with the player at `at`: the map, and across each border within `AHEAD_FAR` tiles the map walked into there, so
/// its kinds are read and drawn once before the crossing (BUG-24511ded).
fn maps_to_warm(world: &firered_native_prototype::World, map: &str, at: (i32, i32)) -> Vec<String> {
    let mut out = vec![map.to_string()];
    if !world.map(map).indoor {
        out.extend(super::presentation::borders_near(world, map, at, super::presentation::AHEAD_FAR));
    }
    out
}

/// Whether the change of map from `from` to `to` cuts to a new picture: no when the player walked over a border into a connected map outdoors. A cut is a moment a
/// hitch cannot be seen; a walk is not (BUG-24511ded).
fn map_cut(world: &firered_native_prototype::World, from: &str, to: &str, went_through: bool) -> bool {
    if from == to {
        return false;
    }
    if from.is_empty() || went_through {
        return true;
    }
    let a = world.map(from);
    a.indoor || world.map(to).indoor || !a.connections.iter().any(|c| c.map == to)
}

pub(super) fn cache(
    mut cache: ResMut<ModelCache>,
    catalog: Res<Catalog>,
    session: Res<persistence::Session>,
    s: Res<Simulation>,
    field: Res<field_screen::Field>,
    battle: Res<battle_screen::Screen>,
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
    // Team: always. In a battle the other side's whole team with it, from its start.
    let mut team: Vec<String> = session.state.party.iter().filter_map(|m| cache.species.get(&m.species).cloned()).collect();
    team.extend(field.foe_kinds(&battle));
    // On entering a map: every kind in its wild table, warmed one per frame.
    let near = maps_to_warm(&s.world, &s.game.map, (s.game.position.0, s.game.position.1));
    if cache.near != near {
        cache.near = near.clone();
        cache.wild.clear();
        for map in &near {
            if let Some(land) = field.encounter_data.encounters.get(&firered_native_prototype::fishing::table_key(&s.world, map)).and_then(|m| m.land.as_ref()) {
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
const WARM_SCALE: f32 = 0.02;

/// Where a warming draw goes (D-35): a metre under the ground below `at` (the player, or the battle
/// stage), in the scene camera's view but behind the ground, so the scene camera itself prepares
/// everything its first real appearance needs (its own pipeline variants and shadow pass included).
pub(super) fn spawn_warm(c: &mut Commands, catalog: &Catalog, key: &str, at: Vec3) -> Entity {
    let spot = at - Vec3::Y;
    let e = spawn(c, catalog, key, Role::Warm, spot);
    c.entity(e).try_insert(Transform::from_translation(spot).with_scale(Vec3::splat(WARM_SCALE)));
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
pub(super) struct Warmer {
    pub(super) enabled: bool,
    warm: HashSet<String>,
    current: Option<(String, Entity, f32)>,
    cooldown: f32,
    since_cut: f32,
    map: String,
    started: f32,
    /// Warming draws made (smoke reports).
    pub(super) drawn: u32,
    /// Of those, made while walking outdoors (each one a possible felt hitch).
    pub(super) drawn_outdoors: u32,
}

impl Warmer {
    pub(super) fn new(enabled: bool) -> Self {
        Self { enabled, warm: HashSet::new(), current: None, cooldown: 0., since_cut: 0., map: String::new(), started: 0., drawn: 0, drawn_outdoors: 0 }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn warm(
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
    director: Res<super::battle_director::Director>,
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
        if map_cut(&s.world, &w.map, &s.game.map, s.went_through) {
            w.since_cut = 0.;
        }
        w.map = s.game.map.clone();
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
        let hidden = if battle.active { true } else { w.started < 3. || w.since_cut < 0.6 || !super::field_free(&p, &s, &session, &field) };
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

/// The weight of a scene file held loaded is its size on disk times this. It is a measure of file sizes, not of bytes in memory: pictures (KTX2,
/// zlib-packed) unpack to about eight times their size and meshes to about their size, so the real figure differs by map. The cap on what is held
/// ahead (`presentation::scene_cap`) multiplies both sides of one comparison by it, so the factor cancels: the rule is that the file sizes on disk of
/// the drawn set plus the maps held ahead never pass the largest drawn set's. It is not a gigabyte figure and not an exact bound on memory.
pub(super) const LOADED_FACTOR: u64 = 8;

/// Let's Go field scenery per slice map id, imported locally by tools/letsgo/import_letsgo_field.py.
/// Absent manifest = no scenery; the FireRed block scenery is used instead.
#[derive(Resource, Default)]
pub(super) struct Scenery {
    /// Each map's scene files (asset paths). Having a key is what "this map has Let's Go scenery" means; the loaded
    /// handles are held by `SceneResidency`, only for the maps near the player.
    pub scenes: HashMap<String, Vec<String>>,
    /// The made world's zones by id, for the floor's height (world_zone.rs); empty with the zones off.
    pub zones: HashMap<String, firered_native_prototype::Map>,
    /// What moves each made zone's cells into the frame its joined zones share (`zone_scene::sea_frames`): where the made sea's picture is read.
    pub sea_frame: HashMap<String, [i32; 2]>,
    /// What each map's scene files weigh: their sizes on disk times `LOADED_FACTOR`, read once when the manifest is (crossing-ahead). The cap on
    /// what is held ahead is worked out from it, as the largest sum over any drawn set; the factor cancels, so it is a count of file sizes on disk,
    /// not of loaded bytes. Nothing is read from disk again while the game runs.
    pub loaded_bytes: HashMap<String, u64>,
    /// Maps the manifest lists that the install cannot draw (a scene file is not there, or a map whose ground the game draws has no height file): they
    /// are left out of `scenes`, so the game draws FireRed's blocks there. It says which, for the line that tells the player Setup needs to run.
    pub left_out: Vec<String>,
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
    bases_done: bool,
    /// SF-10: maps the import marks as caves (a map nothing joins whose model has no tree): no sky over them.
    pub caves: std::collections::HashSet<String>,
    /// SF-4: the FireRed entry cells each map's Let's Go buildings stand on (the import's `fit.buildings`); the
    /// kit draws no door of its own there.
    pub doors: HashMap<String, Vec<firered_native_prototype::Cell>>,
    /// BL-3283: the entries each map's import found no Let's Go building for (`fit.no_building`, the entry's middle): the kit draws FireRed's
    /// building behind their doors, on a map drawn from Let's Go scenery too (world_fill::doorless_rows).
    pub no_building: HashMap<String, Vec<[f32; 2]>>,
    /// BL-3264: the FireRed sign cells each map's Let's Go signs were moved onto (the import's `fit.signs`); the game
    /// stands its signpost on every other signpost.
    pub signs: HashMap<String, Vec<firered_native_prototype::Cell>>,
    /// D-1020: the cells a solid Let's Go prop (a fountain) covers that FireRed lets one walk (the import's <map>_blocks.json, a file of its own
    /// beside <map>_walls.json): the game refuses a step onto them while it draws the scenery (`follow_scenery_blocks`).
    pub blocks: HashMap<String, Vec<firered_native_prototype::Cell>>,
    /// FA-8: where one stands on a piece in a built room (a bed), by map id: the piece's floor rectangle (x0, z0,
    /// x1, z1) and the height one stands at. Filled with the bases.
    pub stands: HashMap<String, Vec<([f32; 4], f32)>>,
    /// The made zones' folder, and the top of the seat under each sitter asked about so far (`seat_top`; by map and local id).
    zone_folder: Option<std::path::PathBuf>,
    seat_tops: std::sync::Mutex<HashMap<(String, u16), Option<Seat>>>,
    /// V-1: a scene that is drawn only while a person of FireRed's is there: by map id and scene number, the map and picture of the
    /// object (Vermilion's S.S. ANNE is the object `OBJ_EVENT_GFX_SS_ANNE` of `ssanne_exterior`, gone when its hide flag is set).
    pub gone_with: HashMap<(String, usize), (String, String)>,
    /// SV-10: a scene the import made for one layout of its map (FireRed's `setmaplayoutindex`: the Dunsparce Tunnel's dug-out tunnel), by
    /// map id and scene number: the layout's name ("first" for the first one). It is drawn only while the map shows that layout (`off_layout`).
    pub layouts: HashMap<(String, usize), String>,
    /// S9 (SSANNE-whole-fix): the ship drawn at FireRed's berth by a map's scenery, which is the one that sails: by map id, its scene number,
    /// the cell the hull's middle and north side lie on, and its length, depth and top in cells (S11's solid box).
    pub berths: HashMap<String, Berth>,
    /// The importer's record of each door panel of a map (scenery.json fit.door_panels.doors) and which scene of the map holds the panels: what
    /// the door sequence and the panels' opening are made from. A map the manifest has no records for is not in here (and its doors do not open).
    pub door_panels: HashMap<String, DoorPanels>,
    /// Set each frame by ss_anne_screen: the berth's ship is not drawn (her hide flag is set after she sails, or the scenery is off), so
    /// her hull stops the camera's boom no more (presentation::clear_boom_up_to).
    pub hull_gone: std::sync::atomic::AtomicBool,
    /// D-1146 (BUG-5f1eae2c): the Let's Go building the player last came out of by a door (its map and its number in `Heights::buildings`): no
    /// wall for the camera's boom, and the fade clears its pieces near the eye while the eye is inside it. Set on arrival at a warp cell in or
    /// touching a box (`presentation::came_out_of`), ended when the boom at his pitch no longer meets it or at the next warp.
    pub came_out: std::sync::Mutex<Option<(String, usize)>>,
    /// The scenes of a map that sail with her (the dock's made door: the manifest's `rides_ship`), by map id and scene number.
    pub rides_ship: HashMap<String, Vec<usize>>,
    /// The scenes drawn only while a cell has its metatile (the manifest's `while_shut`: a door a script opens), by map id and scene number.
    pub while_shut: HashMap<(String, usize), (firered_native_prototype::Cell, u16)>,
    /// V-1: the edges of a map ("up", "down", "left", "right") past which the import draws the sea and a pier: no grass is laid there.
    pub sea_edges: HashMap<String, Vec<String>>,
    /// sea-edge-overlap: the cells past an edge that the map's own sea sheet covers (the manifest's `sea_reach`: side, first and last cell along the edge, tiles of reach),
    /// by map id. The border fill leaves them to the sheet (`Scenery::sea_covers`).
    pub sea_reach: HashMap<String, Vec<(char, i32, i32, i32)>>,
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
pub(super) struct Heights {
    res: f32,
    width: usize,
    height: usize,
    grid: Vec<f32>,
    pub trees: Vec<Vec2>,
    /// The samples (as `grid`) where the area's own model has no ground and the game draws it (BL-3103); empty
    /// when the import gave none (a map whose ground the game draws whole, or an older import).
    pub holes: Vec<bool>,
    /// hole-picture: for each sample (as `grid`) the soil weight 0 to 9 that the model's own ground had at a hole sample, 255 where it had none (or the sample is no hole);
    /// empty when the import gave none. The game draws a hole's picture from it, so the hole wears what the model's ground showed there (presentation.rs `hole_soil_weights`).
    pub hole_soil: Vec<u8>,
    /// pits: for each sample (as `grid`) how far over the walked height the drawn ground of a hole sample stands, in hundredths of a tile (a hole's rim meets the model's own
    /// edge and eases down, ground_cut.hole_rim_rows), 255 where the sample is drawn at the walked height; empty when the import gave none. Drawn height only.
    pub hole_rim: Vec<u8>,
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
    /// BUG-1a1549b5: the lowest water the map's own files draw, where the import measured it under the grid's lowest ground (`floor_level`).
    pub water_floor: Option<f32>,
    /// The cells a neighbouring area's model draws on this map (the import lists them): the game draws no ground of its own there.
    pub neighbour: std::collections::HashSet<(i32, i32)>,
    /// M1: the ground footprints (x0, x1, z0, z1) of the buildings the area's models draw, overhangs included.
    pub buildings: Vec<[f32; 4]>,
    /// D-862 (#828): the roof of each building above (same order): the highest point of its triangles, in the height grid's frame (add the
    /// scene's level, `Scenery::building_top`). The camera's boom takes the building as solid up to it.
    pub tops: Vec<f32>,
    /// SF-6: the blocking cells the area's models leave bare that the import fills with the area's own Let's Go
    /// things (drawn in the map's last scene, `<map>_fills.glb`). None for an older import (the kit fills them).
    pub fills: Option<Vec<(i32, i32)>>,
    /// SF-8: the tall-grass cells the area's models draw no grass on (the game's grass goes there). None for an
    /// older import (the kit's grass on every tall-grass cell of a dressed map).
    pub grass_missing: Option<Vec<(i32, i32)>>,
    /// fences-one-rule: the import planned every fence cell of this map (the height file's `fence`): the game moves and copies no fence of the model's.
    pub fences_planned: bool,
    /// BUG-247379e8: the ledge cells a Let's Go cliff piece lies over (the importer's `ledge_covered`): the game draws no cliff face of its own there.
    pub ledge_covered: std::collections::HashSet<(i32, i32)>,
    /// BUG-445face1: the ledge cells in FireRed's paving (the importer's `ledge_paved`): the game draws no grass lip on them.
    pub ledge_paved: std::collections::HashSet<(i32, i32)>,
    /// BUG-2561de2a: the cells a Sevii island's made cliff stands on (the importer's `made_rock`). The camera boom stops at them: their cover would let it pass as a
    /// thing that fades, and the made cliff is no such thing. Empty on every other map.
    pub made_rock: std::collections::HashSet<(i32, i32)>,
    /// BUG-7ea60fd9 (F3, F4 of one far ground; the import's `far_reach`): the lawn the map's model wears (its asset label, how often it runs in a tile), and how
    /// far the model's land goes past each edge ('w', 'e', 'n', 's': for each row or column, tiles and the height there in the file's frame). None, empty: none.
    pub far_lawn: Option<(String, f32)>,
    pub land_reach: Vec<(char, Vec<(f32, f32)>)>,
    /// S-17: FireRed's water cells the game draws itself, one entry per pond: its water level and its cells.
    pub ponds: Vec<(f32, Vec<(i32, i32)>)>,
    /// BUG-6d255100: the top of the water the map's own files draw on each of FireRed's water cells (the import's `water_top`, wet_rules.record_tops),
    /// in the files' frame: what a surfer and a swimmer float on (`Scenery::afloat`). Empty for an older import and a map that draws none.
    pub water_top: HashMap<(i32, i32), f32>,
    /// one-sea: the import's `sea` (one_sea_files.sea_of): the only thing that says where the game's one sheet of sea lies. None for a map without sea and
    /// for an older import, whose files draw their own water.
    pub sea: Option<SeaKey>,
    /// S-16: the importer that made this file lays the ground picture on every walkable quad (field `walked_ground`); a file
    /// made before it (the released maps) is drawn by the old rules.
    pub walked_ground: bool,
    /// C32 (map-seam-lines): the map's level, held in `grid` (`Scenery::fit_edges`) for a map whose ground the game draws, so the grid is the
    /// ground the player stands on and two maps' edge samples are the same numbers; 0 for every other map (its level lifts its origin).
    pub lift: f32,
    /// C32: how far the harmonic correction (`Scenery::fit_edges`) moved each sample of `grid` (the grid after it less the grid before it);
    /// empty for a map it did not correct. The map's Let's Go scene stood on the grid before it and is moved with it, vertex by vertex
    /// (`presentation::settle_scene`): the same field, so what stands on the ground stays on it.
    pub moved: Vec<f32>,
}
/// The `sea` of a height file: the cells of the map the sheet lies on, at `level` in the map's files; `open`: past the map's edges lies the sea.
pub(super) struct SeaKey {
    pub level: f32,
    pub open: bool,
    pub cells: std::collections::HashSet<(i32, i32)>,
}
impl Heights {
    /// A height map from its parts (tests).
    #[cfg(test)]
    pub fn new(res: usize, width: usize, height: usize, grid: Vec<f32>) -> Self {
        Self { res: res as f32, width, height, grid, trees: vec![], holes: vec![], hole_soil: vec![], hole_rim: vec![], cover: vec![], far_lawn: None, land_reach: vec![], edge_tints: HashMap::new(), floor_tint: None, ground_tint: None, water: None, water_floor: None, neighbour: Default::default(), buildings: vec![], fills: None, grass_missing: None, ledge_covered: Default::default(), ledge_paved: Default::default(), made_rock: Default::default(), ponds: vec![], water_top: HashMap::new(), sea: None, walked_ground: false, lift: 0., moved: vec![], tops: vec![], fences_planned: false }
    }
    /// Samples along z (the grid's rows).
    pub fn rows(&self) -> usize {
        (self.height as f32 * self.res) as usize
    }
    /// The map-local point sample (i, j) stands for, its centre: `at` there is the sample itself.
    pub fn sample_point(&self, i: usize, j: usize) -> (f32, f32) {
        ((i as f32 + 0.5) / self.res - 0.5, (j as f32 + 0.5) / self.res - 0.5)
    }
    /// D-741: the harmonic correction of the edges (`Scenery::fit_edges`). `targets` gives, by edge (up: row 0, down: the last row, left:
    /// column 0, right: the last column) and sample along it, the ground that sample is to be, or None. The correction c (how far each sample
    /// moves) solves Laplace's equation over the grid's samples (each free sample's c is the mean of its four neighbours', a sample on an edge
    /// or a corner averaging the neighbours it has: an edge given no target is free, its slope across it nothing), with c = target - sample on
    /// every given sample. A wave of the correction along an edge fades within about its own length from it; the mean spreads over the map;
    /// nothing is chosen (no width, no weight). `ties`: pairs of samples FireRed holds one step apart (a ledge's lip and its foot,
    /// `step_ties`); a tied pair moves by the same c, so the step keeps its height. A tie that would join a given sample is left out (the
    /// border's own ground first). Solved by conjugate gradients on the tied samples (one unknown per tied group), to the fixed point: the
    /// solve stops when a step changes no sample's correction as an f32. A given sample is its target itself, bit for bit. Returns the
    /// correction each free sample took, as the f32 added to it (a tied group's one number; 0 for a given sample, which is set, not moved).
    pub fn harmonic(&mut self, targets: &[Vec<Option<f32>>; 4], ties: &[(usize, usize)]) -> Vec<f32> {
        let (nx, nz) = (self.columns(), self.rows());
        let n = nx * nz;
        assert!(nx >= 2 && nz >= 2, "harmonic on a {nx}x{nz} height grid: a map's grid has at least two samples each way");
        let place = |e: usize, k: usize| match e { 0 => (k, 0), 1 => (k, nz - 1), 2 => (0, k), _ => (nx - 1, k) };
        // The given samples (a corner both of its edges give takes the up or down edge's: they come first).
        let mut given: Vec<Option<f32>> = vec![None; n];
        for (e, along) in targets.iter().enumerate() {
            for (k, t) in along.iter().enumerate() {
                let (i, j) = place(e, k);
                if let (Some(t), None) = (t, given[j * nx + i]) {
                    given[j * nx + i] = Some(*t);
                }
            }
        }
        if given.iter().all(Option::is_none) {
            return vec![0.; n];
        }
        // The groups the ties make (union by the lower index), given samples never joined.
        let mut parent: Vec<usize> = (0..n).collect();
        fn root(p: &mut [usize], mut a: usize) -> usize {
            while p[a] != a {
                p[a] = p[p[a]];
                a = p[a];
            }
            a
        }
        for &(a, b) in ties {
            assert!(a < n && b < n, "tie ({a}, {b}) past the {n} samples of the grid it was made from (step_ties)");
            if given[a].is_some() || given[b].is_some() {
                continue;
            }
            let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
            if ra != rb {
                parent[ra.max(rb)] = ra.min(rb);
            }
        }
        // One unknown per group of free samples.
        let mut unknown = vec![usize::MAX; n];
        let mut m = 0;
        for s in 0..n {
            if given[s].is_none() {
                let r = root(&mut parent, s);
                if unknown[r] == usize::MAX {
                    unknown[r] = m;
                    m += 1;
                }
                unknown[s] = unknown[r];
            }
        }
        // The graph Laplacian over the unknowns: each link between two side-by-side samples of different groups adds 1 to both diagonals and
        // -1 between them; a link to a given sample adds 1 to the diagonal and its correction to the right-hand side.
        let fixed = |s: usize| given[s].map(|t| t as f64 - self.grid[s] as f64);
        let mut diag = vec![0f64; m];
        let mut rhs = vec![0f64; m];
        let mut links: Vec<(usize, usize)> = Vec::new();
        for j in 0..nz {
            for i in 0..nx {
                let a = j * nx + i;
                for b in [if i + 1 < nx { Some(a + 1) } else { None }, if j + 1 < nz { Some(a + nx) } else { None }].into_iter().flatten() {
                    match (fixed(a), fixed(b)) {
                        (Some(_), Some(_)) => {}
                        (Some(ca), None) => {
                            diag[unknown[b]] += 1.;
                            rhs[unknown[b]] += ca;
                        }
                        (None, Some(cb)) => {
                            diag[unknown[a]] += 1.;
                            rhs[unknown[a]] += cb;
                        }
                        (None, None) if unknown[a] != unknown[b] => {
                            diag[unknown[a]] += 1.;
                            diag[unknown[b]] += 1.;
                            links.push((unknown[a], unknown[b]));
                        }
                        (None, None) => {}
                    }
                }
            }
        }
        let apply = |x: &[f64], y: &mut [f64]| {
            for (k, v) in y.iter_mut().enumerate() {
                *v = diag[k] * x[k];
            }
            for &(a, b) in &links {
                y[a] -= x[b];
                y[b] -= x[a];
            }
        };
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(p, q)| p * q).sum::<f64>();
        // Conjugate gradients, the diagonal as the preconditioner. Every group reaches a given sample through the grid's links (the grid is
        // one piece and some sample is given), so the matrix is positive definite.
        let mut x = vec![0f64; m];
        let mut r = rhs.clone();
        let mut z: Vec<f64> = r.iter().zip(&diag).map(|(a, d)| a / d).collect();
        let mut p = z.clone();
        let mut rz = dot(&r, &z);
        let mut ap = vec![0f64; m];
        while rz > 0. {
            apply(&p, &mut ap);
            let pap = dot(&p, &ap);
            assert!(pap >= 0., "conjugate gradient: p.Ap = {pap} < 0 on a positive semi-definite Laplacian");
            if pap == 0. {
                break;
            }
            let alpha = rz / pap;
            let mut moved = false;
            for k in 0..m {
                let before = x[k] as f32;
                x[k] += alpha * p[k];
                moved |= x[k] as f32 != before;
                r[k] -= alpha * ap[k];
            }
            if !moved {
                break;
            }
            for k in 0..m {
                z[k] = r[k] / diag[k];
            }
            let rz_next = dot(&r, &z);
            let beta = rz_next / rz;
            rz = rz_next;
            for k in 0..m {
                p[k] = z[k] + beta * p[k];
            }
        }
        let mut took = vec![0f32; n];
        for s in 0..n {
            self.grid[s] = match given[s] {
                Some(t) => t,
                None => {
                    took[s] = x[unknown[s]] as f32;
                    self.grid[s] + took[s]
                }
            };
        }
        took
    }
    /// D-741: the sample pairs FireRed holds one step apart on map `m` (`harmonic`'s ties): in each ledge cell (`world_fill::ledge_drop`, the
    /// cell's behaviour), every sample with the next one toward the drop, so a column of the cell, from its upper side over the lip to the first
    /// sample of the foot beyond the jump edge, moves as one.
    pub fn step_ties(&self, m: &firered_native_prototype::Map) -> Vec<(usize, usize)> {
        let (nx, nz) = (self.columns(), self.rows());
        let mut out = Vec::new();
        for j in 0..nz {
            for i in 0..nx {
                let (x, z) = self.sample_point(i, j);
                let Some(d) = super::world_fill::ledge_drop(m, x.round() as i32, z.round() as i32) else { continue };
                let (bi, bj) = (i as i64 + d.0 as i64, j as i64 + d.1 as i64);
                if bi >= 0 && bj >= 0 && (bi as usize) < nx && (bj as usize) < nz {
                    out.push((j * nx + i, bj as usize * nx + bi as usize));
                }
            }
        }
        out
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
    /// The lowest thing the map draws over its own cells (WR-9's floor lies under it): its lowest ground, or its lowest water where the import
    /// measured that lower (BUG-1a1549b5: Cerulean's sea, a sea_00 donor at -0.5 under a town at about 9; the floor, under the ground alone,
    /// lay over the river). A height file of an older import has no `water_floor`: its ground's lowest, as before.
    pub fn floor_level(&self) -> f32 {
        self.water_floor.map_or(self.lowest(), |w| w.min(self.lowest()))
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
        self.read(&self.grid, x, z)
    }
    /// How far the harmonic correction moved the ground at a map-local point (`moved`, read as `at` reads the grid); 0 for a map it did not correct.
    pub fn moved_at(&self, x: f32, z: f32) -> f32 {
        if self.moved.is_empty() { 0. } else { self.read(&self.moved, x, z) }
    }
    fn read(&self, grid: &[f32], x: f32, z: f32) -> f32 {
        let (w, h) = (self.width as f32 * self.res, self.height as f32 * self.res);
        let gx = ((x + 0.5) * self.res - 0.5).clamp(0., w - 1.);
        let gz = ((z + 0.5) * self.res - 0.5).clamp(0., h - 1.);
        let (x0, z0) = (gx.floor() as usize, gz.floor() as usize);
        let (x1, z1) = ((x0 + 1).min(w as usize - 1), (z0 + 1).min(h as usize - 1));
        let (fx, fz) = (gx - x0 as f32, gz - z0 as f32);
        let row = w as usize;
        let g = |i: usize, j: usize| grid[j * row + i];
        let top = g(x0, z0) * (1. - fx) + g(x1, z0) * fx;
        let bottom = g(x0, z1) * (1. - fx) + g(x1, z1) * fx;
        top * (1. - fz) + bottom * fz
    }
}
impl Scenery {
    /// The water's surface at a map-local position (C36: where a swimmer's water line is): in a made zone the height of the water cell itself
    /// (what one surfs on, where its sheet lies); else the water the map draws there (`afloat`), else the pool of a room, which lies below its
    /// walkways.
    pub fn surface(&self, enabled: bool, map: &str, x: f32, z: f32) -> f32 {
        if let Some(level) = self.zones.get(map).and_then(|m| firered_native_prototype::world_zone::height_at(m, x.round(), z.round())) {
            return level;
        }
        self.afloat(enabled, map, x, z).unwrap_or_else(|| self.ground(enabled, map, x, z) - firered_native_prototype::swim::POOL_DEPTH)
    }
    /// BUG-6d255100: the surface of the water the map draws at a map-local position, on the level its scene stands at: its pond's (S-17, the
    /// game's own sheet on that cell); else the higher of the top of the water its own files draw on the cell (`Heights::water_top`, moved as
    /// the scene is, C32) and its harbour's sea (`Heights::water`, the sea the game draws where the model's ground leaves a water cell bare).
    /// None where it draws no water it knows of, or the Let's Go scenery is off: what stands there stands on the ground.
    pub fn afloat(&self, enabled: bool, map: &str, x: f32, z: f32) -> Option<f32> {
        if !enabled {
            return None;
        }
        let h = self.heights.get(map)?;
        let cell = (x.round() as i32, z.round() as i32);
        let level = match h.ponds.iter().find(|(_, cells)| cells.contains(&cell)) {
            Some((pond, _)) => *pond,
            // one-sea (BUG-18d92d0a): on a cell the one sheet lies on, its level and no other: a swimmer and the player's SURF are on it.
            None => match h.sea.as_ref().filter(|s| s.cells.contains(&cell)) {
                Some(sea) => sea.level,
                None => [h.water_top.get(&cell).map(|top| top + h.moved_at(x, z)), h.water].into_iter().flatten().reduce(f32::max)?,
            },
        };
        Some(level + self.scene_level(map))
    }
    /// The level of a map's sea, on the level its scene stands at: the height most of the water its own files draw stands at (`Heights::water_top`),
    /// else its harbour's sea (`Heights::water`); None where the map draws no water it knows of, or the Let's Go scenery is off. The border fill's
    /// sea (`presentation::fill_kind`) lies at it.
    /// The map's `sea` key, with the Let's Go scenery on.
    pub fn sea(&self, enabled: bool, map: &str) -> Option<&SeaKey> {
        if !enabled {
            return None;
        }
        self.heights.get(map)?.sea.as_ref()
    }
    pub fn sea_level(&self, enabled: bool, map: &str) -> Option<f32> {
        if !enabled {
            return None;
        }
        let h = self.heights.get(map)?;
        let mut counts: Vec<(u32, usize)> = Vec::new();
        for top in h.water_top.values() {
            let key = (top * 100.).round() as i32 as u32;
            match counts.iter_mut().find(|(k, _)| *k == key) {
                Some(c) => c.1 += 1,
                None => counts.push((key, 1)),
            }
        }
        let common = counts.iter().max_by_key(|(k, n)| (*n, *k)).map(|(k, _)| *k as i32 as f32 / 100.);
        common.or(h.water).map(|level| level + self.scene_level(map))
    }
    /// BUG-6d255100: what the player stands on (and a cast rod's bobber floats on) at a map-local position of `map`: on a water cell of
    /// FireRed's (he surfs there), the surface of the water the map draws (`afloat`): he, his carrier and the camera stand on it, as FireRed
    /// draws the surfer on the water. Let's Go
    /// makes its water riders' ride motions with the waterline at their root (Lapras's RideIdle: its flippers paddle under it to 0.35 m, its
    /// shell's rim is at it; Gyarados's coils go 0.91 m under it; a land rider's feet are on it), so the root stands on the surface, no
    /// draught under it. Anywhere else, and on a water cell the map draws no water on, the ground (`ground`).
    pub fn stand(&self, enabled: bool, map: &firered_native_prototype::Map, x: f32, z: f32) -> f32 {
        self.afloat_on(enabled, map, x, z).unwrap_or_else(|| self.ground(enabled, &map.id, x, z))
    }
    /// The water's surface a player stands on at a map-local position (`stand`): `afloat` on a water cell of FireRed's, else None.
    pub fn afloat_on(&self, enabled: bool, map: &firered_native_prototype::Map, x: f32, z: f32) -> Option<f32> {
        map.water(firered_native_prototype::Cell(x.round() as i32, z.round() as i32)).then(|| self.afloat(enabled, &map.id, x, z)).flatten()
    }
    /// Ground height under a map-local position (0 when the map has no Let's Go terrain or it is off).
    /// sea-edge-overlap: whether the border fill's cell at map-local (`lx`, `lz`) past the edge of a `w` x `h` map lies under the map's own sea sheet (`sea_reach`).
    pub fn sea_covers(&self, map: &str, (lx, lz): (i32, i32), (w, h): (i32, i32)) -> bool {
        let Some(runs) = self.sea_reach.get(map) else { return false };
        // past a corner (outside on both axes) the sheet is taken as the rectangle it is
        let (out_x, out_z) = (lx < 0 || lx >= w, lz < 0 || lz >= h);
        if out_x && out_z {
            let most = |c: char| runs.iter().filter(|r| r.0 == c).map(|r| r.3).max().unwrap_or(0);
            return (if lx < 0 { -lx <= most('l') } else { lx - w < most('r') }) && (if lz < 0 { -lz <= most('u') } else { lz - h < most('d') });
        }
        runs.iter().any(|&(side, a, b, r)| match side {
            'r' => lx >= w && lx - w < r && (a..=b).contains(&lz),
            'l' => lx < 0 && -lx <= r && (a..=b).contains(&lz),
            'd' => lz >= h && lz - h < r && (a..=b).contains(&lx),
            _ => lz < 0 && -lz <= r && (a..=b).contains(&lx),
        })
    }
    /// How many tiles past the edge `side` ("left", "right", "up", "down") of `map` its own sea sheet covers at the cell `cell` along that edge (`sea_reach`; 0 where it does not).
    /// Past the map's corners (`cell` outside the side's own cells) the sheet is taken as the rectangle it is: its widest reach, as far out as it reaches on the side across.
    pub fn sea_sheet_reach(&self, map: &str, side: &str, cell: i32, (w, h): (i32, i32)) -> f32 {
        let c = side.chars().next().unwrap_or(' ');
        let most = |c: char| self.sea_reach.get(map).into_iter().flatten().filter(|r| r.0 == c).map(|r| r.3).max().unwrap_or(0);
        let (before, after, len) = if c == 'l' || c == 'r' { (most('u'), most('d'), h) } else { (most('l'), most('r'), w) };
        if cell < 0 || cell >= len {
            return if cell >= -before && cell < len + after { most(c) as f32 } else { 0. };
        }
        self.sea_reach.get(map).into_iter().flatten().filter(|&&(s, a, b, _)| s == c && (a..=b).contains(&cell)).map(|r| r.3).max().unwrap_or(0) as f32
    }
    /// The lawn a map's far ground wears, where its height file names one.
    pub fn far_lawn(&self, enabled: bool, map: &str) -> Option<&(String, f32)> {
        self.heights.get(map).filter(|_| enabled).and_then(|h| h.far_lawn.as_ref())
    }
    /// How far the map's model has land of its own past each edge (`Heights::land_reach`), and the lift of its heights.
    pub fn land_reach(&self, enabled: bool, map: &str) -> (&[(char, Vec<(f32, f32)>)], f32) {
        (self.heights.get(map).filter(|_| enabled).map_or(&[][..], |h| &h.land_reach), self.level(map))
    }

    fn stood_at(&self, map: &str, x: f32, z: f32) -> f32 {
        self.stands.get(map).and_then(|v| v.iter().find(|(r, _)| x >= r[0] && x <= r[2] && z >= r[1] && z <= r[3])).map_or(0., |s| s.1)
    }
    /// The seat of the sitter `id` of `map` at (x, z), read once from the made models of the zone that draws his cell (`made`, and the
    /// cell there: a place laid in one of Let's Go's zones has no file under its own name, and its sitters found no seat, BUG-5e1a7c80).
    fn seat_of(&self, map: &str, id: u16, x: f32, z: f32, made: (&str, firered_native_prototype::Cell)) -> Option<Seat> {
        let folder = self.zone_folder.as_deref()?;
        let mut kept = self.seat_tops.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        *kept.entry((map.to_string(), id)).or_insert_with(|| {
            let faces = firered_native_prototype::world_zone::solid_triangles(folder, &[(made.0.to_string(), Default::default())]);
            let floor = self.ground(true, map, x, z);
            seat_at(&faces, made.1.0 as f32, made.1.1 as f32, floor)
        })
    }
    pub fn ground(&self, enabled: bool, map: &str, x: f32, z: f32) -> f32 {
        // A made zone's floor is its own, whatever the scenery setting says.
        if let Some(h) = self.zones.get(map).and_then(|m| firered_native_prototype::world_zone::height_at(m, x, z)) {
            return h;
        }
        if !enabled { return 0. }
        self.stood_at(map, x, z) + self.level(map) + self.heights.get(map).map_or(0., |h| h.at(x, z))
    }
    /// The import's per-map drawing is of world.json's maps. In a made world (one with a zone) what it has for a map that is not there, or
    /// that is a zone now, is dropped: a zone is drawn from its own files (zone_scene.rs) and stands on its own heights.
    fn keep_to(&mut self, world: &firered_native_prototype::World) {
        if world.maps.iter().all(|m| m.heights.is_empty()) {
            return;
        }
        let firered: std::collections::HashSet<&str> = world.maps.iter().filter(|m| m.heights.is_empty()).map(|m| m.id.as_str()).collect();
        let kept = |id: &str| firered.contains(id);
        self.scenes.retain(|id, _| kept(id));
        self.heights.retain(|id, _| kept(id));
        self.own_ground.retain(|id| kept(id));
        self.overlay.retain(|id| kept(id));
        self.caves.retain(|id| kept(id));
        self.doors.retain(|id, _| kept(id));
        self.no_building.retain(|id, _| kept(id));
        self.signs.retain(|id, _| kept(id));
        self.blocks.retain(|id, _| kept(id));
        self.sea_edges.retain(|id, _| kept(id));
        self.sea_reach.retain(|id, _| kept(id));
        self.door_panels.retain(|id, _| kept(id));
        self.berths.retain(|id, _| kept(id));
        // These name a scene by its number: a zone's scene of the same number is another thing.
        self.gone_with.retain(|k, _| kept(&k.0));
        self.layouts.retain(|k, _| kept(&k.0));
        self.while_shut.retain(|k, _| kept(&k.0));
        self.rides_ship.retain(|id, _| kept(id));
        self.leaving_ships.retain(|id| kept(id));
    }
    /// C32 (map-seam-lines): the ground of a map the game draws (`own_ground`) meets every neighbour's ground at their shared edge, sample for
    /// sample, and the drawn grid and the ground stood on are one grid. Once the levels and ramps are in, each such map takes its level into its
    /// grid (`Heights::lift`) and is corrected by the harmonic correction of its edges (D-741, `Heights::harmonic`): an edge sample a neighbour
    /// gives becomes the neighbour's ground at that point of the shared edge, exactly (`edge_targets`); the rest of the map moves by the solution
    /// of Laplace's equation with those corrections, its ledges tied across their lips (`Heights::step_ties`). A map drawn by its Let's Go model
    /// gives its ground (the route side takes the town's edge); of two drawn maps the one whose id sorts first gives, and the maps are done in id
    /// order, so a giver is final before its neighbour reads it.
    pub fn fit_edges(&mut self, world: &firered_native_prototype::World) {
        let mut ids: Vec<String> = self.own_ground.iter().filter(|id| self.heights.contains_key(*id)).cloned().collect();
        ids.sort();
        for id in &ids {
            // fit_levels gives every outdoor map its level; a drawn map without one is a fault of the caller, said by name.
            let level = *self.bases.get(id.as_str()).unwrap_or_else(|| panic!("fit_edges: the drawn map {id} has no level in bases (fit_levels gives every outdoor map one)"));
            let h = self.heights.get_mut(id).expect("listed above");
            if h.lift == 0. {
                h.grid.iter_mut().for_each(|g| *g += level);
                h.lift = level;
            }
        }
        for id in &ids {
            let targets = self.edge_targets(world, id);
            let ties = self.heights[id].step_ties(world.map(id));
            let h = self.heights.get_mut(id).expect("listed above");
            let before = h.grid.clone();
            h.harmonic(&targets, &ties);
            // Kept over a second fit (which moves nothing more): the scene is moved by all the correction the grid took.
            if h.grid != before {
                let step = h.grid.iter().zip(&before).map(|(a, b)| a - b);
                h.moved = if h.moved.is_empty() { step.collect() } else { h.moved.iter().zip(step).map(|(m, d)| m + d).collect() };
            }
        }
    }
    /// Whether `nb` gives its ground to `id` at their border (`fit_edges`): a map drawn by its model always does; of two drawn maps, the one whose id
    /// sorts first.
    pub fn gives_to(&self, nb: &str, id: &str) -> bool {
        !(self.own_ground.contains(nb) && self.heights.contains_key(nb)) || nb < id
    }
    /// The ground each edge sample of the drawn map `id` is to take: by edge (up, down, left, right) and sample along it, the giving neighbour's
    /// ground at that point of the shared edge (the sample's own place along it, on the neighbour's edge line), or None where none borders it.
    /// D-741: a neighbour drawn by its Let's Go model gives its ground only where FireRed lets one walk across (both cells walkable): where it
    /// does not, that model's edge can be a cliff's top over this map's foot, a step FireRed keeps, so the sample is left to the solve. Between
    /// two maps whose ground is FireRed's own there is no cliff, and every bordered sample is given.
    pub fn edge_targets(&self, world: &firered_native_prototype::World, id: &str) -> [Vec<Option<f32>>; 4] {
        let h = &self.heights[id];
        let (nx, nz) = (h.columns(), h.rows());
        let mut out = [vec![None; nx], vec![None; nx], vec![None; nz], vec![None; nz]];
        for c in &world.map(id).connections {
            let b = world.map(&c.map);
            if b.indoor || !self.gives_to(&b.id, id) {
                continue;
            }
            let (wb, hb, o) = (b.width() as f32, b.height() as f32, c.offset as f32);
            let edge = match c.direction.as_str() { "up" => 0, "down" => 1, "left" => 2, "right" => 3, other => panic!("connection direction {other:?} is not up, down, left or right (World::validate refuses any other)") };
            let drawn = self.own_ground.contains(&b.id) && self.heights.contains_key(&b.id);
            let (a, w0, h0) = (world.map(id), world.map(id).width() as i32, world.map(id).height() as i32);
            for (k, slot) in out[edge].iter_mut().enumerate() {
                let (x, z) = if edge < 2 { h.sample_point(k, 0) } else { h.sample_point(0, k) };
                let along = (if edge < 2 { x } else { z }) - o;
                let len = if edge < 2 { wb } else { hb };
                if along <= -0.5 || along >= len - 0.5 {
                    continue;
                }
                let (bx, bz) = match edge { 0 => (along, hb - 0.5), 1 => (along, -0.5), 2 => (wb - 0.5, along), _ => (-0.5, along) };
                if !drawn {
                    let (own, k) = (if edge < 2 { x } else { z }.round() as i32, along.round() as i32);
                    use firered_native_prototype::Cell;
                    let (mine, theirs) = match edge {
                        0 => (Cell(own, 0), Cell(k, hb as i32 - 1)),
                        1 => (Cell(own, h0 - 1), Cell(k, 0)),
                        2 => (Cell(0, own), Cell(wb as i32 - 1, k)),
                        _ => (Cell(w0 - 1, own), Cell(0, k)),
                    };
                    if !(a.shipped_walkable(mine) && b.shipped_walkable(theirs)) {
                        continue;
                    }
                }
                *slot = Some(self.ground(true, &b.id, bx, bz));
            }
        }
        out
    }
    /// How far a map's origin stands above the world's lowest ground (BL-3258): its flat height, or the lift of its height map; 0 for a map whose
    /// grid holds its level (`Heights::lift`).
    pub fn level(&self, map: &str) -> f32 {
        self.scene_level(map) - self.heights.get(map).map_or(0., |h| h.lift)
    }
    /// The level the map's Let's Go scenes and the import's own heights (a pond's water) stand at: the fitted level, held in the grid or not.
    pub fn scene_level(&self, map: &str) -> f32 {
        self.bases.get(map).copied().unwrap_or(0.)
    }
    /// D-862 (#828): the roof of building `i` of `map` (its number in `Heights::buildings`) as the game draws it over the map-local point
    /// (x, z): the import's roof height, in the model's frame, on the level its scene stands at and moved as the scene is (C32).
    pub fn building_top(&self, map: &str, i: usize, x: f32, z: f32) -> f32 {
        let h = &self.heights[map];
        self.scene_level(map) + h.tops[i] + h.moved_at(x, z)
    }
    /// Where a Let's Go scene of `map` stands, given where the map's origin is: lifted by its level and turned by its ramp (about the map's
    /// centre) so the model's ground is the height grid's ground.
    pub fn scene_transform(&self, map: &str, origin: Vec3) -> Transform {
        let lift = origin + Vec3::Y * self.scene_level(map);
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

/// The `bed` picture a `water` record may name.
pub fn water_bed(w: &serde_json::Value) -> Option<String> {
    w["bed"].as_str().map(str::to_owned)
}
/// A room's `water` record: (body colour, net colour), both linear RGB as the importer reads them from the water material. A colour the record
/// lacks is an error by name, never white.
pub fn water_record(w: &serde_json::Value) -> Result<(Color, Color, String, f32), String> {
    let colour = |key: &str| -> Result<Color, String> {
        let a = w[key].as_array().filter(|a| a.len() == 3).ok_or_else(|| format!("the water record has no `{key}` (three numbers): run Setup again"))?;
        let n = |i: usize| a[i].as_f64().map(|v| v as f32).ok_or_else(|| format!("the water record's `{key}` holds a non-number"));
        Ok(Color::linear_rgb(n(0)?, n(1)?, n(2)?))
    };
    let texture = w["texture"].as_str().ok_or("the water record has no `texture`: run Setup again")?.to_owned();
    let cells = w["cells"].as_f64().ok_or("the water record has no `cells` (a number): run Setup again")? as f32;
    Ok((colour("color")?, colour("net_color")?, texture, cells))
}
/// furn-never-left-out: whether the game leaves a piece of a room's manifest out. Never (the owner's rule of 12-21: no furniture is left undrawn): a piece scaled whole below the bound
/// (`unbound`, still listed in the manifest as a fault) is drawn like any other, released room or not.
pub(super) fn leaves_out(p: &serde_json::Value, released: bool) -> bool {
    let _ = (p, released);
    false
}
/// The bar of a piece of a room's manifest that the game leaves out (RC-19: `unbound`, the room not released) and that the import cut a
/// straight bar for (`run`, tools/letsgo/import_letsgo_rooms.py counter_bars): the bar's file and size. The gatehouse counters: the Route
/// 12 gate's counter, below the squeeze bound, showed its cells as blocks of the wall's picture; they are drawn with its bar. None for a piece
/// the game draws, or one with no bar.
pub(super) fn left_out_bar(p: &serde_json::Value, released: bool) -> Option<(String, [f32; 3])> {
    if !leaves_out(p, released) {
        return None;
    }
    let path = p["run"]["path"].as_str()?;
    let n = |i: usize| p["run"]["size"][i].as_f64().unwrap_or(1.) as f32;
    Some((path.to_owned(), [n(0), n(1), n(2)]))
}
/// One door panel as the importer wrote it (import_letsgo_field.py door_panel_entry): the cells of its entry at which FireRed animates the door
/// (a gate's two cells side by side are one panel: every cell, none averaged), the step out of it, whether it slides, the panel's place among
/// its scene's top nodes (`root`) and its box on the map (`lo`, `hi`: x, height, z in cells).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct DoorRecord {
    pub cells: Vec<(i32, i32)>,
    pub facing: (i32, i32),
    pub sliding: bool,
    pub root: usize,
    #[serde(rename = "box")]
    pub box_: DoorBox,
    /// The door's own motion, where the player's Let's Go files have one for its model (door_panels.py `motion`): one entry per leaf, each a node of
    /// the panel called `node`, with the keys of its turn and shift. Empty: the panel moves as one piece, as before.
    #[serde(default)]
    pub leaves: Vec<DoorLeaf>,
    /// The motion's last frame: an amount of 1.0 (the door open).
    #[serde(default)]
    pub length: f32,
}
/// One leaf of a door panel: the name of its node under the panel's `fill` node and its keys (frame, turn about y in radians, shift in the
/// glb's units), the file's own.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct DoorLeaf {
    pub node: String,
    #[serde(default)]
    pub keys: Vec<(f32, f32, [f32; 3])>,
}
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct DoorBox {
    pub lo: [f32; 3],
    pub hi: [f32; 3],
}
/// A map's door records and the number of the scene (as `LetsGoScene` counts them) that holds its door panels.
#[derive(Clone, Debug, PartialEq)]
pub struct DoorPanels {
    pub scene: usize,
    pub records: Vec<DoorRecord>,
}
impl DoorRecord {
    /// The panel's box on the map as door_anim wants it: its middle and half size along x and z.
    pub fn panel_box(&self) -> firered_native_prototype::door_anim::PanelBox {
        let (lo, hi) = (self.box_.lo, self.box_.hi);
        firered_native_prototype::door_anim::PanelBox { centre: ((lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0), half: ((hi[0] - lo[0]) / 2.0, (hi[2] - lo[2]) / 2.0) }
    }
}
impl Scenery {
    /// The doors that open before the step into them, by map (`Game::door_cells`): one per cell of each record, with the sound its door table row gives.
    pub fn door_cells(&self) -> HashMap<String, Vec<(firered_native_prototype::Cell, firered_native_prototype::door_anim::DoorSound)>> {
        self.door_panels
            .iter()
            .map(|(m, d)| {
                let cells = d.records.iter().flat_map(|r| {
                    let sound = if r.sliding { firered_native_prototype::door_anim::DoorSound::Sliding } else { firered_native_prototype::door_anim::DoorSound::Normal };
                    r.cells.iter().map(move |c| (firered_native_prototype::Cell(c.0, c.1), sound))
                });
                (m.clone(), cells.collect())
            })
            .collect()
    }
}

/// The ship of a map's scenery at its berth (the manifest's `berth`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Berth {
    pub scene: usize,
    /// The hull's middle (x) and its north side (z), in the map's cells.
    pub at: [f32; 2],
    pub length: f32,
    pub depth: f32,
    pub top: f32,
}
impl Berth {
    /// The hull's box (x0, z0, x1, z1) in the map's cells.
    pub fn footprint(&self) -> [f32; 4] {
        [self.at[0] - self.length / 2., self.at[1], self.at[0] + self.length / 2., self.at[1] + self.depth]
    }
}
impl Scenery {
    /// S9: whether map `map`'s scenery holds the ship that sails (an install from before has the berthed ship and the small one of the leaving).
    pub fn sails(&self, map: &str) -> bool {
        self.berths.contains_key(map)
    }
    /// Whether map `map`'s own scenery draws the S.S. ANNE at her berth (a scene that is gone with her object).
    pub fn berths_ship(&self, map: &str) -> bool {
        self.gone_with.keys().any(|(m, _)| m == map)
    }
    /// Whether scene `i` of map `id` stands for a thing a script has since opened: `while_shut` names a cell and the metatile it has while shut.
    pub fn opened(&self, id: &str, i: usize, map: &firered_native_prototype::Map) -> bool {
        self.while_shut.get(&(id.to_string(), i)).is_some_and(|&(at, metatile)| map.cell(at) & 0x3ff != metatile)
    }
    /// SV-10: whether scene `i` of map `id` is made for another layout than the one the map shows now (`showing`: Map::layout_showing, None
    /// while it shows its first): such a scene is not drawn. A scene made for no layout in particular is drawn in every one.
    pub fn off_layout(&self, id: &str, i: usize, showing: Option<&str>) -> bool {
        self.layouts.get(&(id.to_string(), i)).is_some_and(|l| l != showing.unwrap_or(FIRST_LAYOUT))
    }
}
/// SV-10: the name the import gives a map's first layout (tools/letsgo/stand_in.py FIRST_LAYOUT).
const FIRST_LAYOUT: &str = "first";
/// The kinds of a room record's pieces with the height one stands at on each, for a room `load_rooms` builds from that record (no
/// whole scene; a floor picture, a wall picture, a water record that reads).
fn room_kinds(r: &serde_json::Value) -> Option<HashMap<String, Option<f32>>> {
    let whole = r["scene"]["path"].is_string() && r["scene"]["at"].as_array().is_some_and(|a| a.len() == 3);
    if whole || r["floor"]["texture"].as_str().is_none() || r["wall"]["texture"].as_str().is_none() || r.get("water").is_some_and(|w| water_record(w).is_err()) {
        return None;
    }
    Some(r["pieces"].as_object().into_iter().flatten()
        .filter(|(_, p)| p["joined_into"].is_string() || (p["size"].is_array() && p["path"].is_string()))
        .map(|(kind, p)| (kind.clone(), p["stand"].as_f64().map(|s| s as f32)))
        .collect())
}
/// A box written by the room import: `lo` and `hi`, in cells, in the piece's own frame.
fn box_of(v: &serde_json::Value) -> Option<(Vec3, Vec3)> {
    let v3 = |k: &str| {
        let a = v[k].as_array().filter(|a| a.len() == 3)?;
        Some(Vec3::new(a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32))
    };
    Some((v3("lo")?, v3("hi")?))
}

/// The level faces of a glb primitive: (height, area, the UVs of the three corners), read from the file's binary chunk.
fn level_faces(json: &serde_json::Value, bin: &[u8], p: &serde_json::Value) -> Option<Vec<(f32, f32, [[f32; 2]; 3])>> {
    let span = |i: u64| {
        let a = &json["accessors"][i as usize];
        let v = &json["bufferViews"][a["bufferView"].as_u64()? as usize];
        let at = (v["byteOffset"].as_u64().unwrap_or(0) + a["byteOffset"].as_u64().unwrap_or(0)) as usize;
        Some((at, v["byteStride"].as_u64().unwrap_or(0) as usize, a["count"].as_u64()? as usize, a["componentType"].as_u64()?))
    };
    let floats = |i: u64, n: usize, k: usize| -> Option<Vec<f32>> {
        let (at, stride, _, _) = span(i)?;
        let from = at + k * if stride > 0 { stride } else { 4 * n };
        (0..n).map(|c| Some(f32::from_le_bytes(bin.get(from + 4 * c..from + 4 * c + 4)?.try_into().ok()?))).collect()
    };
    let (place, uv) = (p["attributes"]["POSITION"].as_u64()?, p["attributes"]["TEXCOORD_0"].as_u64()?);
    let index: Vec<usize> = match p["indices"].as_u64() {
        None => (0..span(place)?.2).collect(),
        Some(i) => {
            let (at, _, count, kind) = span(i)?;
            let size = match kind { 5121 => 1, 5123 => 2, _ => 4 };
            (0..count).map(|k| bin.get(at + size * k..at + size * (k + 1)).map(|b| b.iter().rev().fold(0usize, |n, x| n << 8 | *x as usize))).collect::<Option<_>>()?
        }
    };
    let mut out = Vec::new();
    for t in index.chunks_exact(3) {
        let [a, b, c] = [floats(place, 3, t[0])?, floats(place, 3, t[1])?, floats(place, 3, t[2])?];
        if (a[1] - b[1]).abs() > 1e-3 || (a[1] - c[1]).abs() > 1e-3 {
            continue;
        }
        let area = ((b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2])).abs() / 2.;
        let uvs = [floats(uv, 2, t[0])?, floats(uv, 2, t[1])?, floats(uv, 2, t[2])?];
        out.push((a[1], area, uvs.map(|u| [u[0], u[1]])));
    }
    Some(out)
}

/// The strip of the picture a flight's first step wears: the box of the UVs of the lowest level faces that are a tread (at least half as large as
/// the flight's largest level height).
fn first_tread(faces: &[(f32, f32, [[f32; 2]; 3])]) -> Option<[[f32; 2]; 2]> {
    let mut by: std::collections::BTreeMap<i32, f32> = Default::default();
    for f in faces {
        *by.entry((f.0 * 1000.).round() as i32).or_default() += f.1;
    }
    let most = by.values().copied().fold(0., f32::max);
    let at = *by.iter().find(|(_, area)| **area >= most / 2.)?.0;
    let uv = faces.iter().filter(|f| (f.0 * 1000.).round() as i32 == at).flat_map(|f| f.2);
    Some(uv.fold([[f32::MAX; 2], [f32::MIN; 2]], |[lo, hi], u| [[lo[0].min(u[0]), lo[1].min(u[1])], [hi[0].max(u[0]), hi[1].max(u[1])]]))
}

/// The material of a piece file's widest level face (its treads, of a stairs): what the step before a flight wears. None for a file with none.
fn tread_material(glb: &[u8]) -> Option<(usize, Option<[[f32; 2]; 2]>)> {
    let json: serde_json::Value = (glb.get(..4)? == b"glTF").then_some(())
        .and_then(|_| glb.get(12..16))
        .and_then(|n| glb.get(20..20 + u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize))
        .and_then(|j| serde_json::from_slice(j).ok())?;
    let level = |p: &serde_json::Value| -> Option<(f64, usize)> {
        let at = &json["accessors"][p["attributes"]["POSITION"].as_u64()? as usize];
        let span = |i: usize| Some(at["max"][i].as_f64()? - at["min"][i].as_f64()?);
        Some((span(0)? * span(2)?, p["material"].as_u64()? as usize))
    };
    let parts = json["meshes"].as_array()?.iter().flat_map(|m| m["primitives"].as_array().into_iter().flatten()).filter_map(level);
    let material = parts.max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, material)| material)?;
    // (the chunk after the JSON one: its length, "BIN\0", the bytes)
    let bin = glb.get(20 + u32::from_le_bytes(glb.get(12..16)?.try_into().ok()?) as usize + 8..).unwrap_or(&[]);
    let faces: Vec<_> = json["meshes"].as_array()?.iter().flat_map(|m| m["primitives"].as_array().into_iter().flatten())
        .filter(|p| p["material"].as_u64() == Some(material as u64)).filter_map(|p| level_faces(&json, bin, p)).flatten().collect();
    Some((material, first_tread(&faces)))
}

/// How steep a map's ramp may be (0.17.1): rise per tile, about 2.3 degrees. The ring's misfit (below) is spread over the maps that may
/// carry a ramp; the fit never asks one for more than this (a test checks it over the real-shaped world).
pub(super) const MAX_RAMP: f32 = 0.04;
/// The weight of a ramp's slope against the borders' steps in the fit: a ramp is used only where a step would be worse.
const RAMP_WEIGHT: f64 = 50.;
/// How hard the sea holds at a border pair that is water on both sides, against a land pair's weight of 1 (a border's pairs share 10 / sqrt(n)): the sea is
/// one plane, so the two maps' planes (level and ramp) meet there to well under a hundredth of a metre, while the land is still free to take what is left.
const SEA_MEETS: f64 = 1000.;

/// Where each outdoor map stands (S2a, BL-3258, 0.17.1): its level above the world's ground and, for a map that may carry one, a ramp.
pub(super) struct Fit {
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
pub(super) fn fit_levels(world: &firered_native_prototype::World, heights: &HashMap<String, Heights>, tiltable: &dyn Fn(&str) -> bool) -> Fit {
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
    // The same map's PLANE at a point (level + ramp, no height map): what the sea of two joined maps must share.
    let plane = |id: &str, p: (f32, f32), sign: f64, terms: &mut Vec<(usize, f64)>| {
        terms.push((at[id], sign));
        if let (Some(h), Some(r)) = (heights.get(id), ramp_of.get(id)) {
            let (cx, cz) = h.centre();
            terms.push((*r, sign * (p.0 - cx) as f64));
            terms.push((*r + 1, sign * (p.1 - cz) as f64));
        }
    };
    let mut done: std::collections::HashSet<(&str, &str)> = std::collections::HashSet::new();
    for m in world.maps.iter().filter(|m| !m.indoor) {
        for c in &m.connections {
            let nb = world.map(&c.map);
            if nb.indoor || !done.insert((m.id.as_str(), nb.id.as_str())) {
                continue;
            }
            done.insert((nb.id.as_str(), m.id.as_str()));
            // A water cell's bed is not ground: a border asks for equal ground only where both sides are land, the open pairs, else the
            // blocked land pairs; its water pairs are the sea's (one level, above) and a pair with water on one side asks nothing.
            let pairs = edge_cells(m, nb, c);
            let open: Vec<_> = pairs.iter().filter(|e| e.4 == EdgePair::Open).collect();
            let used: Vec<_> = if open.is_empty() { pairs.iter().filter(|e| e.4 == EdgePair::Blocked).collect() } else { open };
            // The sea meets itself: at every pair that is water on both sides the two maps' planes stand at ONE height (not the bed's: the sea's).
            let wet: Vec<_> = pairs.iter().filter(|e| e.4 == EdgePair::Water).collect();
            let ws = SEA_MEETS * 10. / (wet.len().max(1) as f64).sqrt();
            for (p, q, ..) in wet {
                let mut terms = Vec::new();
                plane(&m.id, *p, 1., &mut terms);
                plane(&nb.id, *q, -1., &mut terms);
                add(&terms, 0., ws);
            }
            if used.is_empty() {
                continue;
            }
            // Every border weighs the same, whatever its length.
            let w = 10. / (used.len().max(1) as f64).sqrt();
            for (p, q, ..) in used {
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
fn solve(a: &mut [f64], b: &mut [f64], n: usize) -> Vec<f64> {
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
pub(super) fn shared_edge(m: &firered_native_prototype::Map, nb: &firered_native_prototype::Map, c: &firered_native_prototype::Connection) -> Vec<((f32, f32), (f32, f32), bool)> {
    edge_cells(m, nb, c).into_iter().map(|e| (e.0, e.1, e.4 == EdgePair::Open)).collect()
}

/// What a pair of cells across a border is: open land on both sides, land with a blocked side (never water), water on both sides, or water on one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum EdgePair {
    Open,
    Blocked,
    Water,
    Mixed,
}

/// `shared_edge`'s pairs with their cells and what each pair is: (point in `m`, point in `nb`, cell in `m`, cell in `nb`, kind).
pub(super) fn edge_cells(m: &firered_native_prototype::Map, nb: &firered_native_prototype::Map, c: &firered_native_prototype::Connection) -> Vec<((f32, f32), (f32, f32), (i32, i32), (i32, i32), EdgePair)> {
    let (w, d) = (m.width() as i32, m.height() as i32);
    let (nw, nd) = (nb.width() as i32, nb.height() as i32);
    let tile = |map: &firered_native_prototype::Map, x: i32, z: i32| map.tiles[z as usize].as_bytes().get(x as usize).copied();
    let kind = |a: Option<u8>, b: Option<u8>| match (a, b) {
        (Some(b'W'), Some(b'W')) => EdgePair::Water,
        (Some(b'W'), _) | (_, Some(b'W')) => EdgePair::Mixed,
        (Some(b'X'), _) | (_, Some(b'X')) | (None, _) | (_, None) => EdgePair::Blocked,
        _ => EdgePair::Open,
    };
    const IN: f32 = 0.49;
    let mut out = Vec::new();
    match c.direction.as_str() {
        "up" | "down" => {
            let (z, nz, edge, back) = if c.direction == "up" { (0, nd - 1, -IN, nd as f32 - 1. + IN) } else { (d - 1, 0, (d - 1) as f32 + IN, -IN) };
            for x in 0..w {
                let nx = x - c.offset;
                if (0..nw).contains(&nx) {
                    out.push(((x as f32, edge), (nx as f32, back), (x, z), (nx, nz), kind(tile(m, x, z), tile(nb, nx, nz))));
                }
            }
        }
        _ => {
            let (x, nx, edge, back) = if c.direction == "left" { (0, nw - 1, -IN, nw as f32 - 1. + IN) } else { (w - 1, 0, (w - 1) as f32 + IN, -IN) };
            for z in 0..d {
                let nz = z - c.offset;
                if (0..nd).contains(&nz) {
                    out.push(((edge, z as f32), (back, nz as f32), (x, z), (nx, nz), kind(tile(m, x, z), tile(nb, nx, nz))));
                }
            }
        }
    }
    out
}


/// D-1020: the cells of a map's <map>_blocks.json (`{"cells": [[x, z], ...]}`); none when the map has no such file. A file that is there and is
/// not that (not JSON, no `cells`, a cell that is not two whole numbers) stops the game with its name: the import made it.
fn blocks_from(path: &std::path::Path) -> Vec<firered_native_prototype::Cell> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(e) => panic!("{}: cannot be read: {e}", path.display()),
    };
    let file: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: not JSON: {e}", path.display()));
    let cells = file["cells"].as_array().unwrap_or_else(|| panic!("{}: no `cells` list", path.display()));
    cells.iter().map(|c| match (c[0].as_i64(), c[1].as_i64()) {
        (Some(x), Some(z)) => firered_native_prototype::Cell(x as i32, z as i32),
        _ => panic!("{}: a cell that is not [x, z]: {c}", path.display()),
    }).collect()
}
/// The cells (map index, cell, blocked) whose collision differs from what it should be: while the game draws Let's Go's scenery on a map that
/// has a blocks file every listed cell is blocked; otherwise it is FireRed's own (the import lists only cells FireRed lets one walk, so a cell
/// put back is walkable). A listed cell outside its map stops with its name.
pub(super) fn blocks_to_set(world: &firered_native_prototype::World, scenery: &Scenery, scenery_on: bool) -> Vec<(usize, firered_native_prototype::Cell, bool)> {
    let mut out = Vec::new();
    for (i, m) in world.maps.iter().enumerate() {
        for &c in scenery.blocks.get(&m.id).into_iter().flatten() {
            assert!(m.in_bounds(c), "{}: the blocks file lists ({}, {}), outside the map", m.id, c.0, c.1);
            let wanted = scenery_on && scenery.scenes.contains_key(&m.id);
            if m.terrain_walkable(c) == wanted {
                out.push((i, c, wanted));
            }
        }
    }
    out
}
/// Run every frame before the field, as `follow_scenery_flag` does: writes only on a difference.
pub(super) fn follow_scenery_blocks(mut s: ResMut<super::Simulation>, scenery: Res<Scenery>, preferences: Res<super::Preferences>) {
    let wanted = blocks_to_set(&s.world, &scenery, preferences.letsgo_scenery);
    if wanted.is_empty() {
        return;
    }
    for (i, c, blocked) in wanted {
        s.world.maps[i].set_prop_block(c, blocked);
    }
    s.dirty = true;
}
/// 0.17.1: a map FireRed marks indoor that the import drew outdoor scenery on stops being treated as a room (every gate that hides outdoor
/// scenery on an indoor map reads this one flag): the manifest's own entry decides (`Scenery::draws_outdoors`), never a map's name.
///
/// Run every frame before the field (a New Game, a Continue or a reset puts back a world made earlier): the flag is FireRed's (the map type
/// INDOOR) unless the game draws Let's Go's scenery and the manifest drew this map outdoors. Writes only on a difference.
pub(super) fn follow_scenery_flag(mut s: ResMut<super::Simulation>, scenery: Res<Scenery>, preferences: Res<super::Preferences>) {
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
pub(super) fn indoor_flags_to_set(world: &firered_native_prototype::World, scenery: &Scenery, scenery_on: bool) -> Vec<(usize, bool)> {
    world.maps.iter().enumerate()
        .filter(|(_, m)| m.map_type == "MAP_TYPE_INDOOR")
        .map(|(i, m)| (i, !(scenery_on && scenery.draws_outdoors(&m.id))))
        .filter(|(i, indoor)| world.maps[*i].indoor != *indoor)
        .collect()
}
/// The levels, ramps and edges of the drawn scenery, fitted to the world once it is there.
fn fit_scenery(scenery: &mut Scenery, world: &firered_native_prototype::World) {
    scenery.keep_to(world);
    let fit = {
        let caves = &scenery.caves;
        let heights = &scenery.heights;
        // A map carries a ramp only where nothing is built on it (no building footprint, no cave); the towns and the gates stay flat.
        fit_levels(world, heights, &|id| heights[id].buildings.is_empty() && !caves.contains(id))
    };
    scenery.bases = fit.levels;
    for (id, slope) in &fit.slopes {
        if let Some(h) = scenery.heights.get_mut(id) {
            h.tilt(*slope);
        }
    }
    scenery.slopes = fit.slopes;
    scenery.fit_edges(world);
}
const HARBOUR: &str = "ssanne_exterior";
/// The berth of the ship the made harbour's own zone stands (`world_zone::ship`): no scene of the import's (`scene` names none).
fn zone_berth(world: &firered_native_prototype::World, folder: &std::path::Path) -> Option<Berth> {
    let ship = world.laid.as_ref()?.drawn(HARBOUR, Default::default()).into_iter().find_map(|(zone, offset)| firered_native_prototype::world_zone::ship(folder, &zone, offset))?;
    let (at, lo, hi) = (ship.at, ship.lo, ship.hi);
    Some(Berth { scene: usize::MAX, at: [at[0] + (lo[0] + hi[0]) / 2., at[2] + lo[2]], length: hi[0] - lo[0], depth: hi[2] - lo[2], top: at[1] + hi[1] })
}
/// Fills the base heights once the world is there (S2a).
pub(super) fn fill_bases(s: Res<super::Simulation>, mut scenery: ResMut<Scenery>, zones: Option<Res<super::zone_scene::ZoneScenes>>) {
    if scenery.bases_done {
        return;
    }
    fit_scenery(&mut scenery, &s.world);
    scenery.zone_folder = zones.as_ref().and_then(|z| z.0.as_ref()).map(|(folder, _)| folder.clone());
    if let Some(berth) = zones.and_then(|z| z.0.as_ref().and_then(|(folder, _)| zone_berth(&s.world, folder))) {
        scenery.berths.insert(HARBOUR.to_string(), berth);
    }
    scenery.bases_done = true;
}
/// Let's Go kit pieces (tree, grass, flowers, ground textures) present in assets/letsgo/kit.
#[derive(Resource, Default)]
pub(super) struct Kit {
    pub ready: bool,
}
/// Whether a scene's load is over, one way or the other: it has loaded with everything it needs, or it (or something it
/// needs) failed. Nothing waits for a file that is not coming.
pub(super) fn load_over(server: &AssetServer, h: &Handle<Scene>) -> bool {
    server.is_loaded_with_dependencies(h) || load_failed(server, h)
}
/// Whether a scene (or something it needs) failed to load: a file that is not coming.
pub(super) fn load_failed(server: &AssetServer, h: &Handle<Scene>) -> bool {
    use bevy::asset::{LoadState, RecursiveDependencyLoadState};
    matches!(server.load_state(h), LoadState::Failed(_)) || matches!(server.recursive_dependency_load_state(h), RecursiveDependencyLoadState::Failed(_))
}
/// The Let's Go scenes held loaded now, by map (BL-3287, held-map-set): the maps drawn, FireRed's set (the player's map and its
/// connections, `presentation::in_view`), asked for all at once the frame the map changes; a map that leaves the set is let go the
/// same frame (its handles dropped: its meshes and pictures go with the last entity of its scenes, which `rebuild` despawns that
/// frame). Before BL-3287 every map's scenes were loaded at startup; before held-map-set the ring two and three connections out, the
/// warps' maps and the maps beyond a near border were held too (16 to 24 maps, the 12-08 out-of-memory runs).
#[derive(Resource, Default)]
pub(super) struct SceneResidency {
    pub handles: HashMap<String, Vec<Handle<Scene>>>,
    /// The maps drawn.
    pub now: Vec<String>,
    /// Maps held but not drawn: inside a building, the outdoor maps drawn when it was entered (held-map-set-door-lift), so that going
    /// back out reads nothing and the fade lifts as soon as the place is built. A building's room is small next to them; the peak is
    /// the outdoor set's either way.
    pub kept: Vec<String>,
    /// The map the held scenes were last chosen for (set by `presentation::keep_scenes`).
    pub for_map: String,
    /// The scene files of the maps a crossing from the player's map will bring into view, asked for while he walks toward the border
    /// (`ask_ahead`, crossing-ahead): held apart from `handles`, so `keep` finds them loaded at the crossing and asks for nothing,
    /// and so a map that is not drawn is never counted as held (`kept`, `awaits_pieces`, `failed`, `pending` read `handles` only).
    pub ahead: HashMap<String, Vec<Handle<Scene>>>,
    /// The neighbour across the border the maps in `ahead` are held for: that border alone has the let-go line (`AHEAD_FAR_DROP`), every
    /// other the asking line (`AHEAD_FAR`).
    pub ahead_via: Option<String>,
}
impl SceneResidency {
    /// Holds ahead exactly the scene files of `maps` (those that have any and are not held already) and lets go of the other maps held
    /// ahead. Asks for a map once however many frames it is called: a map already held ahead, or already drawn, is not asked for
    /// again. Returns the maps asked for by this call, in the order of `maps`.
    pub fn ask_ahead(&mut self, via: Option<&str>, maps: &[String], paths: &HashMap<String, Vec<String>>, load: &dyn Fn(&str) -> Handle<Scene>) -> Vec<String> {
        self.ahead.retain(|id, _| maps.contains(id));
        self.ahead_via = via.filter(|_| !maps.is_empty()).map(String::from);
        let mut asked = Vec::new();
        for id in maps {
            if self.handles.contains_key(id) || self.ahead.contains_key(id) {
                continue;
            }
            if let Some(files) = paths.get(id).filter(|f| !f.is_empty()) {
                self.ahead.insert(id.clone(), files.iter().map(|f| load(f)).collect());
                asked.push(id.clone());
            }
        }
        asked
    }
    /// Lets go of the maps held ahead that `maps` does not name, and asks for nothing: what the place's plan keeps while the drawn set is still
    /// loading (a fly, a warp, a whiteout or a walk over a border that was not the held one leaves old ahead files that would sit on top of the
    /// new drawn set). `via` is kept as the held border only while some map is still held ahead.
    pub fn keep_ahead_only(&mut self, via: Option<&str>, maps: &[String]) {
        self.ahead.retain(|id, _| maps.contains(id));
        self.ahead_via = via.filter(|_| !self.ahead.is_empty()).map(String::from);
    }
    /// Holds exactly the `now` maps' scenes (those that have any) and those of the `also` maps already held, and lets go of the rest. A map
    /// already held is not asked for again; an `also` map not held is not asked for.
    pub fn keep(&mut self, now: &[String], also: &[String], paths: &HashMap<String, Vec<String>>, load: &dyn Fn(&str) -> Handle<Scene>) {
        self.handles.retain(|id, _| now.contains(id) || also.contains(id));
        self.now = now.to_vec();
        self.kept = also.iter().filter(|id| !now.contains(id) && self.handles.contains_key(*id)).cloned().collect();
        for id in now {
            if self.handles.contains_key(id) {
                continue;
            }
            if let Some(held) = self.ahead.remove(id) {
                self.ahead_via = None;
                // asked ahead while the player walked toward the border: the crossing takes them over and asks for nothing
                self.handles.insert(id.clone(), held);
            } else if let Some(files) = paths.get(id) {
                self.handles.insert(id.clone(), files.iter().map(|f| load(f)).collect());
            }
        }
    }
    /// Whether `map` has scene files (`paths`) that `keep` has not asked for yet: a rebuild of the map now would draw it without them, so it waits
    /// (it stays dirty) and builds on the frame they are asked for. A map with no scene files never waits.
    pub fn awaits_pieces(&self, map: &str, paths: &HashMap<String, Vec<String>>) -> bool {
        paths.get(map).is_some_and(|files| self.handles.get(map).map_or(0, Vec::len) < files.len())
    }
    /// The scenes of the drawn maps that will never load (`failed` says it of a scene: its file, or a file it needs, failed), by map and path.
    pub fn failed(&self, failed: &dyn Fn(&Handle<Scene>) -> bool) -> Vec<String> {
        let mut out: Vec<String> = self
            .now
            .iter()
            .filter_map(|id| self.handles.get(id).map(|hs| (id, hs)))
            .flat_map(|(id, hs)| hs.iter().filter(|h| failed(h)).map(move |h| format!("{id}: {}", h.path().map_or_else(|| format!("{:?}", h.id()), |p| p.to_string()))))
            .collect();
        out.sort();
        out
    }
    /// How many of the drawn maps still have a scene loading (the fade waits for them after a way through): all of
    /// them when the held scenes are not yet chosen for `map`.
    pub fn pending(&self, map: &str, loaded: &dyn Fn(&Handle<Scene>) -> bool) -> usize {
        if self.for_map != map {
            return 1;
        }
        self.now.iter().filter(|id| self.handles.get(*id).is_some_and(|hs| !hs.iter().all(|h| loaded(h)))).count()
    }
}
/// The meshes of the maps' Let's Go scene files, loaded but not yet given to the render world (held-map-set; the 12-09 stutter run).
/// Bevy 0.17 writes EVERY mesh the render world takes in during one frame (`allocate_and_free_meshes`, bevy_render mesh/allocator.rs:
/// 362-381, before `prepare_assets::<RenderMesh>`); unlike the pictures it does not keep to `RenderAssetBytesPerFrame`. A map's files
/// (its `_fills` file alone 93 to 262 MB) landing together made one frame of 260 to 395 ms at a crossing. So the scene files load their
/// meshes for the main world only (`load_scenery_glb`), and `collect_meshes` / `give_meshes` give them to the render world within the same budget a
/// frame as the pictures: the player's own map at once, then the other maps drawn in the order `SceneResidency::now` holds them (the
/// map's connections first, the maps further out last).
#[derive(Resource, Default)]
pub(super) struct MeshHandover {
    /// (mesh, the map whose file holds it, its bytes), in the order they landed.
    pub waiting: Vec<(AssetId<Mesh>, String, usize)>,
    /// The extract number (`GpuUploads::extracts`) of the frame the last meshes were handed over: a way through's darkness lifts only once
    /// they are on the GPU (`GpuUploads::done_since`), so a map's files that land in the dark are not drawn in the first light frames.
    pub given_at: Option<u64>,
}

impl MeshHandover {
    /// Meshes the darkness still waits for: some of the drawn maps' are held back (`GpuUploads::held_back`, `give_meshes`), or the last
    /// ones handed over are not on the GPU yet.
    pub fn on_the_way(&self, uploads: &super::gpu_uploads::GpuUploads) -> bool {
        uploads.held_back > 0 || self.given_at.is_some_and(|at| !uploads.lifts_since(at))
    }
}

/// A Let's Go scene file of a map, its meshes loaded for the main world only (`MeshHandover`).
#[track_caller]
pub(super) fn load_scenery_glb(server: &AssetServer, file: &str) -> Handle<Scene> {
    use bevy::asset::{LoadState, RenderAssetUsages};
    let path = bevy::gltf::GltfAssetLabel::Scene(0).from_asset(file.to_owned());
    if server.get_path_id(path.clone()).is_none_or(|id| matches!(server.get_load_state(id), None | Some(LoadState::NotLoaded | LoadState::Failed(_)))) {
        super::title_gate::asked(file);
        eprintln!("[glb] t={:.3} read {path} for {}", super::stutter_smoke::seconds(), std::panic::Location::caller());
    }
    server.load_with_settings(path, |s: &mut bevy::gltf::GltfLoaderSettings| s.load_meshes = RenderAssetUsages::MAIN_WORLD)
}

/// Which of `waiting` (map, bytes) go to the render world this frame, by index: every one of `own` (the player's map), then the others
/// in the order of `order` (a map not in it is let go: none of its meshes), as long as `budget` bytes are not used up, and at least one a
/// frame; `None`: no budget (the cover is up or a way through's darkness hides the place), every one.
/// `ahead` (PAUSE-LEFT-1221 cut 1): the maps held for the border he is walking to, nearest first. Their meshes take only what is LEFT of the same
/// budget, and only once every drawn map's mesh is picked this frame: never in the dark (`None`), never while a drawn map still waits, never a
/// forced one a frame, and nothing for a map that is not held (in neither list).
pub(super) fn handover_pick(waiting: &[(&str, usize)], own: &str, order: &[String], ahead: &[String], budget: Option<usize>) -> Vec<usize> {
    let rank = |m: &str| order.iter().position(|o| o == m);
    let mut out: Vec<usize> = (0..waiting.len()).filter(|&i| waiting[i].0 == own || (budget.is_none() && rank(waiting[i].0).is_some())).collect();
    let Some(budget) = budget else { return out };
    let mut rest: Vec<usize> = (0..waiting.len()).filter(|&i| waiting[i].0 != own && rank(waiting[i].0).is_some()).collect();
    rest.sort_by_key(|&i| (rank(waiting[i].0), i));
    let mut used: usize = out.iter().map(|&i| waiting[i].1).sum();
    for i in rest {
        if used >= budget && !out.is_empty() {
            break;
        }
        used += waiting[i].1;
        out.push(i);
    }
    let drawn: Vec<usize> = (0..waiting.len()).filter(|&i| waiting[i].0 == own || rank(waiting[i].0).is_some()).collect();
    if drawn.iter().any(|i| !out.contains(i)) || used >= budget {
        return out;
    }
    let mut early: Vec<usize> = (0..waiting.len()).filter(|&i| !drawn.contains(&i) && ahead.iter().any(|a| a == waiting[i].0)).collect();
    early.sort_by_key(|&i| (ahead.iter().position(|a| a == waiting[i].0), i));
    for i in early {
        if used >= budget {
            break;
        }
        used += waiting[i].1;
        out.push(i);
    }
    out
}

/// Notes each mesh a scene file loads for the main world only (`load_scenery_glb`) with its map, for `give_meshes`. A main-world-only mesh
/// with no scene file of a map behind it is a fault (only `load_scenery_glb` loads meshes so): it is named on stderr and given to the
/// render world at once, so it is drawn.
pub(super) fn collect_meshes(
    mut events: MessageReader<AssetEvent<Mesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    server: Res<AssetServer>,
    scenery: Res<Scenery>,
    mut hand: ResMut<MeshHandover>,
    mut owner: Local<HashMap<String, String>>,
) {
    use bevy::asset::RenderAssetUsages;
    for e in events.read() {
        // SEA-LOST-1221 change 1: a `Modified` too. A file read again puts a main-world-only copy over a mesh that was handed over: `Assets::insert` over bytes that
        // are still there is a `Modified`, the extract frees the card's copy of every modified id and extracts none without `RENDER_WORLD`, and the mesh never came
        // back. It waits for the hand-over like a new one (once: a mesh already waiting is not listed twice).
        let (AssetEvent::Added { id } | AssetEvent::Modified { id }) = e else { continue };
        let Some(mesh) = meshes.get(*id) else { continue };
        // (only a `Modified` can be listed already; the list is walked for that one only, never for the thousands of `Added` of a crossing)
        if mesh.asset_usage != RenderAssetUsages::MAIN_WORLD || (matches!(e, AssetEvent::Modified { .. }) && hand.waiting.iter().any(|(w, _, _)| w == id)) {
            continue;
        }
        let file = server.get_path(*id).map(|p| p.path().to_string_lossy().replace('\\', "/"));
        if owner.is_empty() {
            // Each scene file's map (the files do not change while the game runs).
            *owner = scenery.scenes.iter().flat_map(|(m, files)| files.iter().map(move |f| (f.replace('\\', "/"), m.clone()))).collect();
        }
        match file.as_ref().and_then(|f| owner.get(f)) {
            Some(map) => {
                let bytes = mesh.get_vertex_buffer_size() + mesh.get_index_buffer_bytes().map_or(0, <[u8]>::len);
                hand.waiting.push((*id, map.clone(), bytes));
            }
            None => {
                eprintln!("[handover] ERROR: mesh {id:?} ({}) is for the main world only and is no map's scene file: given to the render world now",
                    file.as_deref().unwrap_or("no path"));
                if let Some(mesh) = meshes.get_mut(*id) {
                    mesh.asset_usage = RenderAssetUsages::default();
                }
            }
        }
    }
}

/// Gives the waiting meshes to the render world a budget a frame (`MeshHandover`, `handover_pick`): the player's map (`SceneResidency::
/// for_map`) whole, then the other drawn maps in `SceneResidency::now`'s order; all of the drawn maps' at once while a way through's
/// darkness is full. A mesh of a map not drawn now waits (its map may be drawn again while the mesh is still loaded: no second `Added`
/// comes for it); one whose asset is gone leaves the list. `GpuUploads::held_back` counts the drawn maps' meshes still waiting. The maps held ahead
/// (`SceneResidency::ahead`) get theirs early from what is left of the budget (`handover_pick`), by this same path: a mesh given leaves `waiting`.
pub(super) fn give_meshes(
    mut meshes: ResMut<Assets<Mesh>>,
    held: Res<SceneResidency>,
    limit: Res<bevy::render::render_asset::RenderAssetBytesPerFrame>,
    fade: Option<Res<super::fade::Fade>>,
    mut hand: ResMut<MeshHandover>,
    mut uploads: ResMut<super::gpu_uploads::GpuUploads>,
) {
    use bevy::asset::RenderAssetUsages;
    hand.waiting.retain(|(id, _, _)| meshes.contains(*id));
    if !hand.waiting.is_empty() {
        let dark = fade.as_ref().is_some_and(|f| f.alpha() >= 1.);
        let budget = if dark { None } else { limit.max_bytes };
        let list: Vec<(&str, usize)> = hand.waiting.iter().map(|(_, m, b)| (m.as_str(), *b)).collect();
        // The maps held for the border he walks to (the nearest border's neighbour first): their meshes go early, from what the drawn maps leave of the budget.
        let mut ahead: Vec<String> = held.ahead.keys().cloned().collect();
        ahead.sort_by_key(|m| (held.ahead_via.as_deref() != Some(m.as_str()), m.clone()));
        let picked: HashSet<usize> = handover_pick(&list, &held.for_map, &held.now, &ahead, budget).into_iter().collect();
        let mut n = 0;
        hand.waiting.retain(|(id, _, _)| {
            let go = picked.contains(&n);
            n += 1;
            if go {
                if let Some(mesh) = meshes.get_mut(*id) {
                    mesh.asset_usage = RenderAssetUsages::default();
                }
            }
            !go
        });
        if n > hand.waiting.len() {
            hand.given_at = Some(uploads.extracts);
        }
    }
    uploads.held_back = hand.waiting.iter().filter(|(_, m, _)| held.now.contains(m)).count();
}

/// `Game::door_cells` of the install in the assets folder (its scenery manifest's door records).
pub(super) fn door_cells_of_install(world: &firered_native_prototype::World) -> HashMap<String, Vec<(firered_native_prototype::Cell, firered_native_prototype::door_anim::DoorSound)>> {
    door_cells_on(load_scenery(), world)
}
fn door_cells_on(mut scenery: Scenery, world: &firered_native_prototype::World) -> HashMap<String, Vec<(firered_native_prototype::Cell, firered_native_prototype::door_anim::DoorSound)>> {
    // The import's records hold FireRed's cells: a zone of the made world has cells of its own, as the drawing does (`keep_to`).
    scenery.keep_to(world);
    scenery.door_cells()
}
fn load_scenery() -> Scenery {
    let base = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets")));
    let path = base.filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into()).join("letsgo/scenery.json");
    scenery_from(&path)
}
/// One map's height file (and its walls file beside it) read and parsed: the part of `scenery_from` that `parse_heights` runs on worker threads.
pub(crate) fn heights_of(map: &str, root: &std::path::Path, entry: &serde_json::Value) -> Option<Heights> {
    let heights = entry["heights"].as_str().and_then(|p| std::fs::read_to_string(root.join(p)).ok())
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    if let Some(h) = heights {
        let num = |k: &str| h[k].as_u64().unwrap_or(0) as usize;
        let grid: Vec<f32> = h["grid"].as_array().into_iter().flatten()
            .flat_map(|row| row.as_array().cloned().unwrap_or_default())
            .map(|v| v.as_f64().unwrap_or(0.) as f32).collect();
        let trees = h["trees"].as_array().into_iter().flatten()
            .filter_map(|t| Some(Vec2::new(t[0].as_f64()? as f32, t[1].as_f64()? as f32))).collect();
        let res = num("res").max(1);
        let holes: Vec<bool> = h["holes"].as_array().into_iter().flatten()
            .flat_map(|row| row.as_str().unwrap_or("").bytes().map(|b| b == b'1').collect::<Vec<_>>()).collect();
        let hole_soil: Vec<u8> = h["hole_soil"].as_array().into_iter().flatten()
            .flat_map(|row| row.as_str().unwrap_or("").bytes().map(|b| if b.is_ascii_digit() { b - b'0' } else { 255 }).collect::<Vec<_>>()).collect();
        let hole_rim: Vec<u8> = h["hole_rim"].as_array().into_iter().flatten()
            .flat_map(|row| row.as_str().unwrap_or("").bytes().map(|b| if b >= b'0' { b - b'0' } else { 255 }).collect::<Vec<_>>()).collect();
        let mut cover: Vec<f32> = h["cover"].as_array().into_iter().flatten()
            .flat_map(|row| row.as_array().cloned().unwrap_or_default())
            .map(|v| v.as_f64().unwrap_or(0.) as f32).collect();
        // D-260: the blocked cells with a side one meets them from that nothing drawn covers (the import's <map>_walls.json, a file of
        // its own): their cover is none, so the game's own filler stands on them (world_fill::fillers) as on any cell the models leave bare.
        let walls = entry["heights"].as_str().map(|p| root.join(p.replace("_height.json", "_walls.json")))
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
        let width = num("width");
        for c in walls.iter().flat_map(|w| w["cells"].as_array().into_iter().flatten()) {
            if let (Some(x), Some(z)) = (c[0].as_u64(), c[1].as_u64()) {
                if let Some(v) = cover.get_mut(z as usize * width + x as usize).filter(|_| (x as usize) < width) {
                    *v = 0.;
                }
            }
        }
        let edge_tints = h["edge_tints"].as_object().into_iter().flatten()
            .filter_map(|(k, v)| Some((k.clone(), [v[0].as_f64()? as f32, v[1].as_f64()? as f32, v[2].as_f64()? as f32])))
            .collect();
        let floor_tint = h["floor_tint"].as_array().and_then(|v| Some([v.first()?.as_f64()? as f32, v.get(1)?.as_f64()? as f32, v.get(2)?.as_f64()? as f32]));
        let water = h["water"].as_f64().map(|v| v as f32);
        let water_floor = h["water_floor"].as_f64().map(|v| v as f32);
        let neighbour = h["neighbour"].as_array().into_iter().flatten().filter_map(|c| Some((c[0].as_i64()? as i32, c[1].as_i64()? as i32))).collect();
        let ground_tint = h["ground_tint"].as_array().and_then(|v| Some([v.first()?.as_f64()? as f32, v.get(1)?.as_f64()? as f32, v.get(2)?.as_f64()? as f32]));
        let fills = h["fill"].as_array().map(|list| list.iter()
            .filter(|f| f["drawn"].as_bool() == Some(true))
            .filter_map(|f| Some((f["cell"][0].as_i64()? as i32, f["cell"][1].as_i64()? as i32)))
            .collect());
        let grass_missing = h["grass_missing"].as_array().map(|list| list.iter()
            .filter_map(|c| Some((c[0].as_i64()? as i32, c[1].as_i64()? as i32))).collect());
        let ponds = h["ponds"].as_array().into_iter().flatten()
            .filter_map(|p| Some((p["level"].as_f64()? as f32, p["cells"].as_array()?.iter()
                .filter_map(|c| Some((c[0].as_i64()? as i32, c[1].as_i64()? as i32))).collect::<Vec<_>>())))
            .collect();
        let water_top = h["water_top"].as_array().into_iter().flatten()
            .filter_map(|r| Some(((r[0].as_i64()? as i32, r[1].as_i64()? as i32), r[2].as_f64()? as f32)))
            .collect();
        let sea = h["sea"]["level"].as_f64().map(|level| SeaKey {
            level: level as f32,
            open: h["sea"]["open"].as_bool() == Some(true),
            cells: h["sea"]["cells"].as_array().into_iter().flatten().filter_map(|c| Some((c[0].as_i64()? as i32, c[1].as_i64()? as i32))).collect(),
        });
        let boxes: Vec<[f32; 5]> = h["buildings"].as_array().into_iter().flatten()
            .map(|b| {
                let v = |i: usize| b[i].as_f64().map(|v| v as f32);
                match (v(0), v(1), v(2), v(3), v(4)) {
                    (Some(x0), Some(x1), Some(z0), Some(z1), Some(top)) => [x0, x1, z0, z1, top],
                    // D-862: the boom takes a building as solid up to its roof; an import older than the recipe row
                    // `building-tops-and-foliage` has no roof height, and the game stops rather than guess one.
                    _ => panic!("{map}: a building box of its height file has no roof height (box {b}); run the import with the recipe row building-tops-and-foliage"),
                }
            })
            .collect();
        let buildings: Vec<[f32; 4]> = boxes.iter().map(|b| [b[0], b[1], b[2], b[3]]).collect();
        let tops: Vec<f32> = boxes.iter().map(|b| b[4]).collect();
        if grid.len() == num("width") * num("height") * res * res && !grid.is_empty() {
            let n = grid.len();
            let cells = num("width") * num("height");
            return Some(Heights {
                res: res as f32, width: num("width"), height: num("height"), grid, trees,
                holes: if holes.len() == n { holes } else { vec![] },
                hole_soil: if hole_soil.len() == n { hole_soil } else { vec![] },
                hole_rim: if hole_rim.len() == n { hole_rim } else { vec![] },
                cover: if cover.len() == cells { cover } else { vec![] },
                edge_tints,
                floor_tint,
                ground_tint,
                water,
                water_floor,
                neighbour,
                buildings,
                tops,
                fills,
                grass_missing,
                fences_planned: h["fence"].is_array(),
                made_rock: h["made_rock"].as_array().map(|a| a.iter().filter_map(|c| Some((c[0].as_i64()? as i32, c[1].as_i64()? as i32))).collect()).unwrap_or_default(),
                far_lawn: h["lawn"]["file"].as_str().zip(h["lawn"]["index"].as_u64()).map(|(file, i)| (format!("letsgo/{file}#Material{i}"), h["lawn"]["rate"].as_f64().unwrap_or(1.0) as f32)),
                land_reach: [('w', "west"), ('e', "east"), ('n', "north"), ('s', "south")]
                    .into_iter()
                    .filter_map(|(side, key)| Some((side, h["land_reach"][key].as_array()?.iter().map(|r| (r[0].as_f64().unwrap_or(0.0) as f32, r[1].as_f64().unwrap_or(0.0) as f32)).collect())))
                    .collect(),
                ledge_covered: h["ledge_covered"].as_array().map(|a| a.iter().filter_map(|c| Some((c[0].as_i64()? as i32, c[1].as_i64()? as i32))).collect()).unwrap_or_default(),
                ledge_paved: h["ledge_paved"].as_array().map(|a| a.iter().filter_map(|c| Some((c[0].as_i64()? as i32, c[1].as_i64()? as i32))).collect()).unwrap_or_default(),
                ponds,
                water_top,
                sea,
                walked_ground: h["walked_ground"].as_bool() == Some(true),
                lift: 0.,
                moved: vec![],
            });
        }
    }
    None
}
/// Every height file of the manifest read and parsed on worker threads (BUG-09b8d42a: the game's thread read the 156 files, 59 MB, one after
/// another while the window stood blank). Only the maps `scenery_from` keeps are read. A fault that stops the game in a height file still
/// stops it, by its own message: a worker's panic is carried to the caller.
fn parse_heights(root: &std::path::Path, manifest: &serde_json::Value) -> HashMap<String, Heights> {
    let jobs: Vec<(&String, &serde_json::Value)> = manifest.as_object().into_iter().flatten()
        .filter(|(_, e)| e["heights"].is_string() && !entry_left_out(e, root))
        .collect();
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8).min(jobs.len().max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers).map(|_| scope.spawn(|| {
            let mut got = Vec::new();
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((map, entry)) = jobs.get(i) else { break };
                if let Some(h) = heights_of(map, root, entry) {
                    got.push(((*map).clone(), h));
                }
            }
            got
        })).collect();
        handles.into_iter().flat_map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
}
/// The scenery manifest at `path` and the height files beside it, as the game reads them.
fn scenery_from(path: &std::path::Path) -> Scenery {
    let Ok(text) = std::fs::read_to_string(path) else { return Scenery::default() };
    let manifest: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => { eprintln!("Let's Go scenery manifest error: {e}"); return Scenery::default() }
    };
    let root = path.parent().and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_default();
    let mut out = Scenery::default();
    let mut heights = parse_heights(&root, &manifest);
    for (map, entry) in manifest.as_object().into_iter().flatten() {
        // The cause of a flat world: a map listed here whose files the install does not have (assets of an older recipe, a Setup that did not finish) was
        // still "a map with Let's Go scenery", so its blocks were never drawn and nothing took their place. A map is dressed in Let's Go's scenery only
        // if every scene file is there, and (when the game draws its ground from the height map) the height file too; any other map is FireRed's blocks.
        if entry_left_out(entry, &root) {
            out.left_out.push(map.clone());
            continue;
        }
        let scenes: Vec<String> = entry["scenes"].as_array().into_iter().flatten()
            .filter_map(|e| e["path"].as_str().map(|p| (e, p)))
            .enumerate()
            .map(|(i, (e, p))| {
                if let (Some(m), Some(g)) = (e["gone_with"]["map"].as_str(), e["gone_with"]["graphics"].as_str()) {
                    out.gone_with.insert((map.clone(), i), (m.to_string(), g.to_string()));
                }
                if let Some(l) = e["layout"].as_str() {
                    out.layouts.insert((map.clone(), i), l.to_string());
                }
                if let (Some(x), Some(z), Some(metatile)) = (e["while_shut"]["at"][0].as_i64(), e["while_shut"]["at"][1].as_i64(), e["while_shut"]["metatile"].as_u64()) {
                    out.while_shut.insert((map.clone(), i), (firered_native_prototype::Cell(x as i32, z as i32), metatile as u16));
                }
                if e["rides_ship"].as_bool() == Some(true) {
                    out.rides_ship.entry(map.clone()).or_default().push(i);
                }
                if let (Some(x), Some(z), Some(length), Some(depth)) = (e["berth"]["at"][0].as_f64(), e["berth"]["at"][1].as_f64(), e["berth"]["length"].as_f64(), e["berth"]["depth"].as_f64()) {
                    out.berths.insert(map.clone(), Berth { scene: i, at: [x as f32, z as f32], length: length as f32, depth: depth as f32, top: e["berth"]["top"].as_f64().unwrap_or(0.) as f32 });
                }
                p.to_owned()
            })
            .collect();
        let weight: u64 = scenes.iter().map(|f: &String| std::fs::metadata(root.join(f)).map_or(0, |m| m.len())).sum::<u64>() * LOADED_FACTOR;
        out.loaded_bytes.insert(map.clone(), weight);
        out.scenes.insert(map.clone(), scenes);
        // The door panels' records (the importer, fit.door_panels.doors): a map with none keeps its doors as they were. The scene that holds
        // the panels is the one the manifest marks `doors`, counted as the scenes with a path are (LetsGoScene's number).
        let doors = &entry["fit"]["door_panels"]["doors"];
        if !doors.is_null() && !doors.is_array() {
            panic!("Let's Go scenery manifest: the door records of {map} (fit.door_panels.doors) are not a list: {doors}");
        }
        if let Some(records) = doors.as_array().filter(|r| !r.is_empty()) {
            let scene = entry["scenes"].as_array().into_iter().flatten().filter(|e| e["path"].as_str().is_some()).position(|e| e["doors"].as_bool() == Some(true));
            let parsed: Result<Vec<DoorRecord>, _> = records.iter().cloned().map(serde_json::from_value).collect();
            match (scene, parsed) {
                (Some(_), Ok(records)) if records.iter().any(|r| r.cells.is_empty()) => {
                    panic!("Let's Go scenery manifest: a door record of {map} has no cells")
                }
                (Some(scene), Ok(records)) => {
                    out.door_panels.insert(map.clone(), DoorPanels { scene, records });
                }
                (None, _) => panic!("Let's Go scenery manifest: {map} has door records but no scene of door panels"),
                (_, Err(e)) => panic!("Let's Go scenery manifest: a door record of {map} is wrong: {e}"),
            }
        }
        for e in entry["scenes"].as_array().into_iter().flatten() {
            if let Some(p) = e["leaving"]["path"].as_str() {
                out.leaving_ships.insert(p.to_owned());
            }
        }
        let sea: Vec<String> = entry["sea_edges"].as_array().into_iter().flatten().filter_map(|d| d.as_str().map(String::from)).collect();
        if !sea.is_empty() {
            out.sea_edges.insert(map.clone(), sea);
        }
        let mut reach: Vec<(char, i32, i32, i32)> = Vec::new();
        for (side, c) in [("up", 'u'), ("down", 'd'), ("left", 'l'), ("right", 'r')] {
            for run in entry["sea_reach"][side].as_array().into_iter().flatten() {
                if let (Some(a), Some(b), Some(r)) = (run[0].as_i64(), run[1].as_i64(), run[2].as_i64()) {
                    reach.push((c, a as i32, b as i32, r as i32));
                }
            }
        }
        if !reach.is_empty() {
            out.sea_reach.insert(map.clone(), reach);
        }
        if entry["overlay"].as_bool() == Some(true) {
            out.overlay.insert(map.clone());
        }
        if entry["ground"].as_str() == Some("firered") {
            out.own_ground.insert(map.clone());
        }
        if entry["cave"].as_bool() == Some(true) {
            out.caves.insert(map.clone());
        }
        let doors: Vec<firered_native_prototype::Cell> = entry["fit"]["buildings"].as_array().into_iter().flatten()
            .filter_map(|b| Some(firered_native_prototype::Cell(b["tile"][0].as_f64()?.floor() as i32, b["tile"][1].as_f64()? as i32)))
            .collect();
        if !doors.is_empty() {
            out.doors.insert(map.clone(), doors);
        }
        let doorless: Vec<[f32; 2]> = entry["fit"]["no_building"].as_array().into_iter().flatten()
            .filter_map(|e| Some([e[0].as_f64()? as f32, e[1].as_f64()? as f32]))
            .collect();
        if !doorless.is_empty() {
            out.no_building.insert(map.clone(), doorless);
        }
        let signs = entry["fit"]["signs"].as_array().into_iter().flatten()
            .filter_map(|s| Some(firered_native_prototype::Cell(s["cell"][0].as_i64()? as i32, s["cell"][1].as_i64()? as i32)))
            .collect();
        out.signs.insert(map.clone(), signs);
        let blocks = entry["heights"].as_str().map(|p| blocks_from(&root.join(p.replace("_height.json", "_blocks.json")))).unwrap_or_default();
        if !blocks.is_empty() {
            out.blocks.insert(map.clone(), blocks);
        }
        if let Some(h) = heights.remove(map) {
            out.heights.insert(map.clone(), h);
        }
    }
    out
}
#[derive(Resource)]
pub(super) struct Previews {
    pub images: [Handle<Image>; 2],
}
#[derive(Component)]
pub(super) struct Playback {
    owner: Entity,
    /// Idle, Walk, Run, then Attack (the physical clip), Hurt, Faint and Special (the special clip), and a person's
    /// Throw, LoseStart and Lose. A pack that lacks one uses the other attack clip, then its Idle (W-1, WS-3). A
    /// trainer's Idle is its BattleIdle where the model has it.
    clips: [AnimationNodeIndex; 17],
    /// The model's own physical and special clips: `clips` holds another in their place while a move asks one by name.
    home: [AnimationNodeIndex; 2],
    current: usize,
    /// The model's riding motions by name (every clip called `Ride...`), and the one playing now (Character::ride).
    named: Vec<(String, AnimationNodeIndex)>,
    riding: Option<String>,
    /// Where a warped Walk or Run is in its cycle (gait::Warp).
    phase: f32,
}
/// What a follower's mood does this frame.
#[derive(Debug, PartialEq)]
enum Mood { Start(String, AnimationNodeIndex), Play, Over }

/// `asked` against the model's named clips; `riding` the named clip playing now and `done` that it has played to its end;
/// `free`: it stands, outside a battle and the menus, with animation on.
fn mood_step(asked: &[&str], named: &[(String, AnimationNodeIndex)], riding: Option<&str>, done: bool, free: bool) -> Mood {
    let found = asked.iter().find_map(|want| named.iter().find(|(name, _)| name == want));
    match found {
        Some((name, node)) if free => match riding {
            Some(playing) if playing == name => if done { Mood::Over } else { Mood::Play },
            _ => Mood::Start(name.clone(), *node),
        },
        _ => Mood::Over,
    }
}
/// How far RED leans into what he pushes (radians, about his feet).
const PUSH_LEAN: f32 = 0.2;
const MOTIONS: [&str; 17] = ["Idle", "Walk", "Run", "Attack", "Hurt", "Faint", "Special", "Throw", "LoseStart", "Lose", "BattlePose", "Talk", "Bow", "Sleep", "Sit", "Float", "Land"];
/// A sleeping battler's own motion (Let's Go's kw21_sleepA, 19 kinds). A pack without one has its Idle in that place and the battler idles
/// slowly instead (`sleep_motion`). (kw20_drowseA is not used: its pose has the eyes open, picture-checked.)
const SLEEP: usize = 13;
/// A person's bow (Let's Go's ev9999_bow01, 25 frames), played once for each bow a script's movement makes them take
/// (MOVEMENT_ACTION_NURSE_JOY_BOW_DOWN); a pack without one stands.
const BOW: usize = 12;
/// The bow's clip (Let's Go's ev9999_bow01) is 70 frames: down to its deepest pose (the waist bends 18.5 degrees, the thighs 21) by
/// frame 30, about there until frame 39, up again by frame 70. FireRed's bow is 8 frames down, 32 held, 8 up (sAnim_NurseBow:
/// frames 0, 9, 0 of 8, 32, 8): the clip is played down in 8 frames, its deepest pose held 32, and up in 8, not stretched evenly.
const BOW_CLIP_FRAMES: f32 = 70.;
const BOW_DEEPEST: f32 = 30.;
const BOW_UP_FROM: f32 = 39.;
const BOW_DOWN_FRAMES: f32 = 8.;
const BOW_HOLD_FRAMES: f32 = 32.;
/// Which frame of the bow's clip is shown `f` frames into FireRed's 48-frame bow.
pub(super) fn bow_clip_frame(f: f32) -> f32 {
    let f = f.max(0.);
    if f < BOW_DOWN_FRAMES {
        f / BOW_DOWN_FRAMES * BOW_DEEPEST
    } else if f < BOW_DOWN_FRAMES + BOW_HOLD_FRAMES {
        BOW_DEEPEST
    } else {
        BOW_UP_FROM + ((f - BOW_DOWN_FRAMES - BOW_HOLD_FRAMES) / BOW_DOWN_FRAMES).min(1.) * (BOW_CLIP_FRAMES - BOW_UP_FROM)
    }
}
/// A person's talking move (Let's Go's speak01 loop), played while the line they say is printing; a pack without one
/// has its Idle in this place and the person just stands (talk.rs).
const TALK: usize = 11;
/// A person's chair loop (Let's Go's fi0032_chairwait01_loop), played by one who is on a seat (BUG-e08b971d).
const SIT: usize = 14;
/// Let's Go's treading clip (the player character's `fi0160_float01_loop`, lent to the swimmers by Setup).
const FLOAT: usize = 15;
/// A Pokemon out of its ball landing (Let's Go's ba01_landC01 / ba01_land01); a model without one has its Idle in that place.
const LAND: usize = 16;
/// What a person who treads water plays in place of standing or walking: the treading clip, where his model has it. Talking, a
/// battle and everything else keep their own motion.
fn swim_motion(want: usize, treads: bool, has_clip: bool) -> usize {
    if treads && has_clip && want < 3 { FLOAT } else { want }
}
/// The seat a person sits down on, of the height one stands at on a piece (`Scenery::stands`): a stool's pad or a chair's seat, not a bed or a floor cushion.
fn seat_under(stand: f32) -> Option<f32> {
    (0.2..=0.6).contains(&stand).then_some(stand)
}
/// The seat a person is lowered onto: the chair or stool under him while he stands; none while he walks.
fn seat_for(stand: f32, standing: bool) -> Option<f32> {
    seat_under(stand).filter(|_| standing)
}
/// What becomes of one whom his layer seats: he sits, stands beside the seat (no chair loop), or, a Pokemon, stands on it.
#[derive(Debug, PartialEq)]
enum Seating {
    Sit,
    Beside,
    OnTop,
}
fn seating(pokemon: bool, sits: bool) -> Seating {
    match (pokemon, sits) {
        (true, _) => Seating::OnTop,
        (false, true) => Seating::Sit,
        (false, false) => Seating::Beside,
    }
}
/// How far a sitter is shifted from where he is drawn onto the middle of his seat. One whose layer already draws him off his cell's middle
/// (Let's Go's own sitter's place) is on it: shifted twice, the Fan Club's man sat so far forward that his shoes came through the sofa's
/// front rail (BUG-5e1a7c80).
fn onto_seat(off: [f32; 2], middle: Option<(f32, f32)>) -> (f32, f32) {
    if off != [0.; 2] { (0., 0.) } else { middle.unwrap_or((0., 0.)) }
}
/// A person sits while he stands: lowered onto a built seat (`seat`), or where his layer says he sits (`laid`).
fn is_seated(seat: Option<f32>, laid: bool, standing: bool) -> bool {
    seat.is_some() || laid && standing
}
/// The seat under one the layer seats, as the made models have it: its top over the floor, the way it faces (none without a back)
/// and where its middle lies from him.
#[derive(Clone, Copy)]
struct Seat {
    top: f32,
    front: Option<(i32, i32)>,
    middle: Option<(f32, f32)>,
}
/// Let's Go's chair: its seat's top over the floor, and the height its chair loop holds the waist of one of common build (metres).
const SEAT_TOP: f32 = 0.40;
const SIT_WAIST: f32 = 0.58;
/// The top of the seat under a point: the highest face there at a seat's height over the floor (a back stands higher, and not under him).
fn seat_top(faces: &[[[f32; 3]; 3]], x: f32, z: f32, floor: f32) -> Option<f32> {
    faces.iter().filter_map(|[a, b, c]| {
        let across = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
        if across.abs() < 1e-6 {
            return None;
        }
        let u = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / across;
        let v = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / across;
        (u >= 0. && v >= 0. && u + v <= 1.).then(|| u * a[1] + v * b[1] + (1. - u - v) * c[1] - floor)
    }).filter(|h| (0.2..=0.5).contains(h)).reduce(f32::max)      // (higher is a table's top, not a seat's)
}
/// Where the middle of the seat under a point lies from that point (cells, east and south): of the faces within half a cell that lie
/// at the seat's top (`top`, over `floor`), each counted by its size; none where the point's own seat has no such face.
fn seat_middle(faces: &[[[f32; 3]; 3]], x: f32, z: f32, floor: f32, top: f32) -> Option<(f32, f32)> {
    let (mut dx, mut dz, mut all) = (0., 0., 0.);
    for [a, b, c] in faces {
        let [cx, cy, cz] = [0, 1, 2].map(|i| (a[i] + b[i] + c[i]) / 3.);
        if (cy - floor - top).abs() <= 0.03 && (cx - x).abs() <= 0.5 && (cz - z).abs() <= 0.5 {
            let size = ((b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])).abs();
            (dx, dz, all) = (dx + (cx - x) * size, dz + (cz - z) * size, all + size);
        }
    }
    (all > 0.).then(|| (dx / all, dz / all))
}
/// The way one on a seat faces by the seat's own shape: away from its back, the faces standing well over the seat's top (`top`, over
/// `floor`) within half a cell of the point (a table's top stands lower than that); none where it has no back (a stool).
fn seat_front(faces: &[[[f32; 3]; 3]], x: f32, z: f32, floor: f32, top: f32) -> Option<(i32, i32)> {
    let (mut dx, mut dz, mut all) = (0., 0., 0.);
    for face in faces {
        let [cx, cy, cz] = [0, 1, 2].map(|i| (face[0][i] + face[1][i] + face[2][i]) / 3.);
        if cy - floor >= top + 0.35 && (cx - x).abs() <= 0.5 && (cz - z).abs() <= 0.5 {
            (dx, dz, all) = (dx + cx - x, dz + cz - z, all + 1.);
        }
    }
    let (mut way, mut far) = ((dx / all, dz / all), 0.15);
    if all == 0. || way.0.abs().max(way.1.abs()) < far {
        // Counted about the point, a neighbour's small things hide the back: by size, about the seat's own middle (BUG-5e1a7c80).
        let (mx, mz) = seat_middle(faces, x, z, floor, top).map_or((x, z), |m| (x + m.0, z + m.1));
        (way, far) = (back_by_size(faces, mx, mz, floor + top + 0.35)?, 0.1);
        if way.0.abs().max(way.1.abs()) < far {
            return None;
        }
    }
    Some(if way.0.abs() > way.1.abs() { (-way.0.signum() as i32, 0) } else { (0, -way.1.signum() as i32) })
}
/// Where the faces standing over `over` within 0.4 of a seat's middle lie from it, each counted by its size; none where they are
/// too little to be a back.
fn back_by_size(faces: &[[[f32; 3]; 3]], x: f32, z: f32, over: f32) -> Option<(f32, f32)> {
    let (mut dx, mut dz, mut all) = (0., 0., 0.);
    for [a, b, c] in faces {
        let [cx, cy, cz] = [0, 1, 2].map(|i| (a[i] + b[i] + c[i]) / 3.);
        if cy >= over && cy <= over + 0.65 && (cx - x).abs() <= 0.4 && (cz - z).abs() <= 0.4 {
            let [u, v] = [b, c].map(|p| [0, 1, 2].map(|i| p[i] - a[i]));
            let size = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]].iter().map(|n| n * n).sum::<f32>().sqrt();
            (dx, dz, all) = (dx + (cx - x) * size, dz + (cz - z) * size, all + size);
        }
    }
    (all >= 0.2).then(|| (dx / all, dz / all))
}
/// The seat of one who sits at (x, z): under him, else a quarter cell beside, south first, where his point lies on the seat's own back
/// (the fan club's man stood inside a deep sofa and showed a fifth of himself), else half a cell round him, where the drawn chair
/// stands off his cell (BUG-5e1a7c80); `middle` is from (x, z).
fn seat_at(faces: &[[[f32; 3]; 3]], x: f32, z: f32, floor: f32) -> Option<Seat> {
    [(0., 0.), (0., 0.25), (0., -0.25), (0.25, 0.), (-0.25, 0.), (0.25, 0.25), (-0.25, 0.25), (0.25, -0.25), (-0.25, -0.25),
        (0., 0.5), (0., -0.5), (0.5, 0.), (-0.5, 0.), (0.5, 0.5), (-0.5, 0.5), (0.5, -0.5), (-0.5, -0.5)].into_iter().find_map(|(east, south)| {
        let (px, pz) = (x + east, z + south);
        seat_top(faces, px, pz, floor).map(|top| {
            let middle = seat_middle(faces, px, pz, floor, top).map_or((east, south), |m| (east + m.0, south + m.1));
            Seat { top, front: seat_front(faces, px, pz, floor, top), middle: Some(middle) }
        })
    })
}
/// The drawn seat of the sitter `id` of `map` at `at`: looked for in the zone that draws his cell.
fn drawn_seat(scenery: &Scenery, laid: Option<&firered_native_prototype::world_layer::Laid>, map: &str, id: u16, at: [f32; 2]) -> Option<Seat> {
    let cell = firered_native_prototype::Cell(at[0].round() as i32, at[1].round() as i32);
    let made = laid.map_or((map, cell), |l| l.file_at(map, cell));
    scenery.seat_of(map, id, at[0], at[1], made)
}
/// The ground shift (east, south) that puts a sitter's waist back over his own point: his loop's `aside` (model x, z forward), turned
/// as he faces.
fn hips_off(aside: [f32; 2], facing: (i32, i32)) -> (f32, f32) {
    let ([x, z], (fx, fz)) = (aside, (facing.0 as f32, facing.1 as f32));
    (-(x * fz + z * fx), -(z * fz - x * fx))
}
/// How far a sitter is raised from where his loop holds him: by what his seat's top stands over Let's Go's, and by how much higher or
/// lower than the common one his own loop sits (`waist` 0: a model made before the importer said it).
fn sit_lift(top: Option<f32>, waist: f32) -> f32 {
    top.map_or(0., |t| t - SEAT_TOP) + if waist > 0. { SIT_WAIST - waist } else { 0. }
}
/// Where one whom his layer seats stands when his model has no chair loop: the free cell beside the seat, behind it first (`way`: where
/// he faces), as an offset in cells; none free: where he is.
fn beside(way: (i32, i32), free: impl Fn(i32, i32) -> bool) -> (i32, i32) {
    [(-way.0, -way.1), (-1, 0), (1, 0), (0, 1), (0, -1)].into_iter().find(|&(x, z)| free(x, z)).unwrap_or((0, 0))
}
/// The way a FireRed movement type faces (MOVEMENT_TYPE_FACE_*); down for any other.
fn faced(movement: &str) -> (i32, i32) {
    [("FACE_LEFT", (-1, 0)), ("FACE_RIGHT", (1, 0)), ("FACE_UP", (0, -1))].iter().find(|(word, _)| movement.ends_with(word)).map_or((0, 1), |(_, way)| *way)
}
const FAINT: usize = 5;
/// The motions of a trainer's own clips (MOTIONS' places).
const THROW: usize = 7;
const LOSE_START: usize = 8;
const LOSE: usize = 9;
/// The foe's trainer's pose as a battle's picture first shows it (Let's Go's ba0002_wait02; its Idle where the model has none).
const POSE: usize = 10;
#[derive(Resource)]
pub(super) struct AnimationPreview(Option<usize>);
#[derive(Component)]
pub(super) struct PreviewCamera;

/// Where a person's feet are drawn: his floor, what he is walked over (D-2172) and his own lift.
fn person_height(floor: f32, over: f32, lift: f32) -> f32 {
    floor + over + lift
}

/// The model that draws a person or thing FireRed places, from the people table (people-models.json, BL-3109): the
/// field draws the stand-in for a kind it has no row for, or whose model was not imported (`Catalog::has`).
pub(super) fn npc_key(graphics: &str) -> Option<&'static str> {
    let held = HELD_KEYS.get();
    firered_native_prototype::people_models::model_key_in(graphics, |k| held.is_some_and(|h| h.contains(k)))
}
/// The keys the catalog holds, set once when it is made: an install whose models are an older import's draws its
/// people by their older keys until Setup adds the files again (BL-3109 review N1).
static HELD_KEYS: std::sync::OnceLock<std::collections::HashSet<String>> = std::sync::OnceLock::new();
/// The model of the foe's trainer the player has: of the person the battle is with (an object's picture, `OBJ_EVENT_GFX_...`),
/// else of the trainer's own picture (`TRAINER_PIC_...`), through the people table; a model that is not made counts as absent
/// at each step, and None when neither has one (nobody stands there). `specs` are those pictures in that order.
pub(super) fn foe_trainer_key(catalog: &Catalog, specs: &[&str]) -> Option<&'static str> {
    foe_trainer_key_in(specs, |k| catalog.has(k))
}
fn foe_trainer_key_in(specs: &[&str], made: impl Fn(&str) -> bool) -> Option<&'static str> {
    specs.iter().find_map(|spec| {
        let key = if spec.starts_with("TRAINER_PIC_") { firered_native_prototype::people_models::pic_key(spec) } else { npc_key(spec) };
        key.filter(|k| made(k))
    })
}
/// A thing or a Pokemon placed as an object, not a person (the people table's kind, BL-3184): it never plays a talking move, rests
/// this far above the ground (a ball on a table), and is drawn whether or not the people's models are on; a Pokemon's model
/// follows the POKEMON models setting instead. `size` is the share of its model's size it is drawn at: 1, or a doll's (D-1122,
/// people_models::doll_scale), which its footprint follows too.
#[derive(Component)]
pub(super) struct Thing {
    pub rest: f32,
    pub pokemon: bool,
    pub size: f32,
    /// From the object's own cell to where it is drawn, in cells (x, z): a doll in the wall row on the piece below it (D-1122).
    pub shift: Vec2,
}
/// A person of a map in view but not the one RED stands on (spawned with id 0): on a water cell he is sunk to his chest in that map's own
/// water, as the people of the current map are. `y` is where he would stand on dry ground; (x, z) is the map's own cell position.
pub(super) fn ahead_swim_y(world: &firered_native_prototype::World, scenery: &Scenery, enabled: bool, map: &str, x: f32, z: f32, key: &str, catalog: &Catalog, y: f32) -> f32 {
    let cell = firered_native_prototype::Cell(x.round() as i32, z.round() as i32);
    match firered_native_prototype::swim::sink(world.map(map), cell, catalog.height(key)) {
        Some(_) => firered_native_prototype::swim::feet(world.map(map), cell, catalog.height(key), scenery.surface(enabled, map, x, z), y),
        None => y,
    }
}
/// What takes last frame's rolls (a VS SEEKER wave's, a treading swimmer's sway) and a glide's lean off a person's rotation before he turns.
fn unlean(wave: f32, sway: f32, lean: f32) -> Quat {
    Quat::from_rotation_z(-wave) * Quat::from_rotation_z(-sway) * Quat::from_rotation_x(-lean)
}
/// The clip of a person treading water: no walk or run (1, 2), his idle instead.
fn waded(motion: usize, treading: bool) -> usize {
    if treading && (1..=2).contains(&motion) { 0 } else { motion }
}
pub(super) fn spawn(c: &mut Commands, catalog: &Catalog, key: &str, role: Role, at: Vec3) -> Entity {
    spawn_sized(c, catalog, key, role, at, 1.)
}
/// `spawn` at `size` times the model's own size (a doll, D-1122).
pub(super) fn spawn_sized(c: &mut Commands, catalog: &Catalog, key: &str, role: Role, at: Vec3, size: f32) -> Entity {
    c.spawn((
        Character::new(key, role),
        SceneRoot(catalog.scene(key)),
        Transform::from_translation(at).with_scale(Vec3::splat(catalog.0.get(key).map_or(1., |m| m.scale) * size)),
        Visibility::Hidden,
    ))
    .observe(scene_ready)
    .id()
}
/// The player's model keys: RED's, and the girl's (people-models.json "player" and "girl").
pub(super) const PLAYER: &str = "red";
pub(super) const GIRL: &str = "green";
/// The key that draws the player: the girl's where the save is a girl's and her model is installed, else RED's.
pub(super) fn player_key(girl: bool, has: impl Fn(&str) -> bool) -> &'static str {
    if girl && has(GIRL) { GIRL } else { PLAYER }
}
/// The field's one player model is the save's: it is made at start as RED's, before a save is loaded, and made again here when the game
/// loaded or begun says otherwise. (A model preview keeps the model it was asked for.)
pub(super) fn dress_player(mut c: Commands, catalog: Option<Res<Catalog>>, session: Option<Res<super::persistence::Session>>, players: Query<(Entity, &Character)>) {
    let (Some(catalog), Some(session)) = (catalog, session) else { return };
    for (e, drawn) in &players {
        if !matches!(drawn.role, Role::Player) || drawn.key != PLAYER && drawn.key != GIRL {
            continue;
        }
        let want = player_key(session.state.girl, |k| catalog.has(k));
        if drawn.key != want {
            c.entity(e).despawn();
            spawn(&mut c, &catalog, want, Role::Player, Vec3::ZERO);
        }
    }
}
pub(super) fn setup(
    mut c: Commands,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let from = std::time::Instant::now();
    // assets/models/slice-models.json beside the exe (written by tools/letsgo importers from the
    // player's own Let's Go RomFS) overrides the built-in default, so release builds can use imported models.
    let args: Vec<String> = std::env::args().collect();
    let arg = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    // Test runs: as if the player had added no Let's Go files (--no-models: only the built-in list), as
    // if some kinds had failed to import (--hide-model a,b), or as if a model file were missing
    // (--break-model a).
    let no_models = args.iter().any(|a| a == "--no-models");
    let runtime: Option<Vec<serde_json::Value>> = (!no_models).then(|| std::fs::read_to_string(asset_root().join("models/slice-models.json")).ok()).flatten()
        .and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(&t).ok())
        .filter(|m| m.iter().any(|e| e["key"] == "red"));
    let manifest: Vec<serde_json::Value> = runtime.unwrap_or_else(|| serde_json::from_str(include_str!("../models-default.json")).expect("Default model manifest"));
    let mut catalog = Catalog(HashMap::new(), server.clone());
    for mut entry in manifest {
        // S3 (the owner on Route 19's sea): no person's entry carries a `height`, and the fallback 1 sank every swimmer 0.55 (the hip of a
        // 1.65 m man) instead of 0.55 of his height. An entry with none takes the height of its own model's box.
        if entry["height"].as_f64().is_none() {
            if let Some(h) = entry["file"].as_str().and_then(|f| glb_height(&asset_root().join(f))) {
                entry["height"] = serde_json::json!(h);
            }
        }
        catalog.0.extend(shiny_model(&entry));
        catalog.0.insert(entry["key"].as_str().unwrap().into(), model_from_entry(&entry));
    }
    for k in arg("--hide-model").iter().flat_map(|l| l.split(',')) {
        catalog.0.remove(k);
    }
    for k in arg("--break-model").iter().flat_map(|l| l.split(',')) {
        if let Some(m) = catalog.0.get_mut(k) {
            m.path = MISSING.into();
        }
    }
    let _ = HELD_KEYS.set(catalog.0.keys().cloned().collect());
    firered_native_prototype::people_models::hold_bd_models(catalog.0.keys());      // the trainer classes Brilliant Diamond's people draw (bd-trainer-classes)
    let key = args.iter().position(|a| a == "--model-key").and_then(|i| args.get(i + 1)).map_or("red", String::as_str);
    assert!(catalog.0.contains_key(key), "Unknown preview model {key}");
    spawn(&mut c, &catalog, key, Role::Player, Vec3::ZERO);
    c.insert_resource(AnimationPreview(if args.iter().any(|a| a == "--model-walk") { Some(1) }
        else if args.iter().any(|a| a == "--model-run") { Some(2) } else { None }));
    let previews = Previews { images: std::array::from_fn(|_| images.add(Image::new_target_texture(512, 512, TextureFormat::Rgba8UnormSrgb))) };
    for index in 0..2 {
        let origin = preview_origin(index);
        let layers = RenderLayers::layer(index + 1);
        c.spawn((
            PreviewCamera, Camera3d::default(),
            Camera { target: RenderTarget::Image(previews.images[index].clone().into()),
                order: -2, is_active: false, clear_color: ClearColorConfig::Custom(Color::srgb_u8(31, 48, 61)), ..default() },
            Transform::from_translation(origin + Vec3::new(1.5, 1.1, 2.6)).looking_at(origin + Vec3::Y * 0.45, Vec3::Y),
            Projection::Perspective(PerspectiveProjection { fov: 35_f32.to_radians(), near: 0.05, ..default() }),
            Tonemapping::None, Msaa::Off, layers.clone(),
        ));
        c.spawn((
            DirectionalLight { illuminance: 2800., shadows_enabled: false, ..default() },
            Transform::from_xyz(-3., 6., 4.).looking_at(Vec3::ZERO, Vec3::Y), layers.clone(),
        ));
        c.spawn((Mesh3d(meshes.add(Cylinder::new(0.75, 0.035))),
            MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::srgb_u8(78, 102, 81), perceptual_roughness: 1., ..default() })),
            Transform::from_translation(origin - Vec3::Y * 0.02), layers,
        ));
    }
    c.insert_resource(previews);
    c.insert_resource(catalog);
    c.insert_resource(load_scenery());
    c.insert_resource(SceneResidency::default());
    let base = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets")));
    let kit = base.filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into()).join("letsgo/kit/kit.json");
    c.insert_resource(Kit { ready: kit.exists() });
    super::title_gate::span("models", from);
}
/// A kind the made files let carry RED on land (RD-1): its model's key, the ride-walk speed (metres a second at the size it is
/// made), the factor the mount is drawn at, how high the rider's origin goes, and how high the mount's ride pose reaches at that size.
pub(super) struct LandMount {
    pub key: String,
    pub speed: f32,
    pub scale: f32,
    pub lift: f32,
    pub top: f32,
}
/// The land mount of a Pokedex number over the catalog's models (the made files' land riders).
pub(super) fn land_mount_in(models: &HashMap<String, Model>, dex: u16) -> Option<LandMount> {
    mount_in(models, dex, false)
}
/// Whether a mount's model file (the manifest's path, under the assets) is on the disk, asked of the file system once for each path in a session
/// (BUG-26f13216: `carrier` asks it every frame the player rides or surfs, and the camera, two systems of the models and the HUD ask `carrier`
/// and `land_mount`: a stat on the main thread each time, which a busy disk holds for seconds).
pub(super) fn mount_file_there(path: &str) -> bool {
    cached_is_file(&MOUNT_FILES, path, &|p| asset_root().join(p).is_file())
}
static MOUNT_FILES: std::sync::Mutex<Option<HashMap<String, bool>>> = std::sync::Mutex::new(None);
/// `exists(path)` the first time `path` is asked of this `cache`, the answer kept after it.
pub(super) fn cached_is_file(cache: &std::sync::Mutex<Option<HashMap<String, bool>>>, path: &str, exists: &dyn Fn(&str) -> bool) -> bool {
    let mut held = cache.lock().unwrap_or_else(|e| e.into_inner());
    *held.get_or_insert_with(HashMap::new).entry(path.to_owned()).or_insert_with(|| exists(path))
}
/// `mount_in`, only where the mount's model file is there (`file_there`, asked of the manifest's path): a mount whose model is in the manifest
/// but not on the disk is drawn as nothing, so he would ride an invisible bicycle (owner, 0.17.2): there is no such mount.
pub(super) fn mount_with_file(models: &HashMap<String, Model>, dex: u16, water: bool, file_there: &dyn Fn(&str) -> bool) -> Option<LandMount> {
    let mount = mount_in(models, dex, water)?;
    models.get(&mount.key).is_some_and(|m| file_there(&m.path)).then_some(mount)
}
/// The mount of a Pokedex number for one medium (`water`: the files make it a water rider; else a land one) over the catalog's models.
pub(super) fn mount_in(models: &HashMap<String, Model>, dex: u16, water: bool) -> Option<LandMount> {
    // Number 0 is the bicycle (RD-7): the model the importer made of Let's Go's own, when RED's riding motions on it exist too.
    let (key, m) = if dex == firered_native_prototype::riding::Mount::BICYCLE {
        models.iter().find(|(_, m)| m.bicycle)?
    } else {
        models.iter().filter(|(_, m)| m.dex == dex && !m.form).min_by_key(|(k, _)| k.as_str())?
    };
    if !m.rideable || m.ride_water != water {
        return None;
    }
    let red = models.get("red")?;
    let mount = 1. / m.ride_scale;
    Some(LandMount { key: key.clone(), speed: m.ride_speed / m.ride_scale, scale: mount, lift: mount * m.lift_m - red.lift_m, top: m.ride_top * mount })
}
/// The key of the model that draws a Pokemon in the form `wanted` (a Mega Evolution's key, `_shiny` after it for a shiny one) of the kind
/// `kind`: the form's own when the catalog holds it, else the form without the shiny suffix, else the kind's (an install made before the
/// forms, or one whose forms were not imported, draws the kind as it always has). Before the catalog is made every key is held.
pub(super) fn drawn_key(wanted: &str, kind: &str) -> String {
    let Some(held) = HELD_KEYS.get() else { return wanted.to_owned() };
    drawn_key_in(held, wanted, kind)
}
/// `drawn_key` against the catalog's held keys.
pub(super) fn drawn_key_in(held: &std::collections::HashSet<String>, wanted: &str, kind: &str) -> String {
    if held.contains(wanted) {
        return wanted.to_owned();
    }
    let plain = wanted.strip_suffix(SHINY).unwrap_or(wanted);
    if held.contains(plain) { plain.to_owned() } else { kind.to_owned() }
}
/// The key of the kind whose number is `dex` among `models`: a Mega Evolution or a regional form carries its base kind's number
/// and is never the answer (the first of the kind's own entries by key when more than one holds it).
pub(super) fn kind_of_dex_in(models: &HashMap<String, Model>, dex: u16) -> Option<String> {
    models.iter().filter(|(_, m)| m.dex == dex && dex > 0 && !m.form).map(|(k, _)| k.clone()).min()
}
/// The suffix of the key a form's shiny model is held under (`charizard_mega_x_shiny`): the manifest's `shiny_file` made a
/// model of its own, so a shiny Pokemon is drawn with its own textures by one more key and no other rule.
pub(super) const SHINY: &str = firered_native_prototype::mega::SHINY;
/// A manifest entry's shiny model, if the import made one (`shiny_file`): the same model on the shiny file, never a kind's
/// number (it is not a kind) and never a form of anything.
pub(super) fn shiny_model(entry: &serde_json::Value) -> Option<(String, Model)> {
    let file = entry["shiny_file"].as_str()?;
    let mut model = model_from_entry(entry);
    model.path = file.to_owned();
    model.dex = 0;
    model.form = false;
    Some((format!("{}{SHINY}", entry["key"].as_str()?), model))
}
/// The height in metres of a glTF model's own box: the span of the vertical axis over every mesh's POSITION accessor (the importers write the models in
/// centimetres: tr0036_00_swimmerm is 164.96 units, 1.65 m). Only the file's header and its JSON chunk are read. None when the file has no box.
pub(super) fn glb_height(path: &std::path::Path) -> Option<f32> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = [0u8; 20];
    f.read_exact(&mut head).ok()?;
    let len = u32::from_le_bytes(head[12..16].try_into().ok()?) as usize;
    let mut json = vec![0u8; len];
    f.read_exact(&mut json).ok()?;
    let j: serde_json::Value = serde_json::from_slice(&json).ok()?;
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for mesh in j["meshes"].as_array()? {
        for prim in mesh["primitives"].as_array()? {
            let acc = &j["accessors"][prim["attributes"]["POSITION"].as_u64()? as usize];
            lo = lo.min(acc["min"][1].as_f64()?);
            hi = hi.max(acc["max"][1].as_f64()?);
        }
    }
    (hi > lo).then(|| ((hi - lo) / 100.) as f32)
}
/// A manifest entry of assets/models/slice-models.json as the catalog holds it: everything the importers wrote, with the
/// defaults of an import from before it.
pub(super) fn model_from_entry(entry: &serde_json::Value) -> Model {
    let mut speeds = [0.; 3];
    for (i, v) in entry["clip_speed"].as_array().into_iter().flatten().take(3).enumerate() {
        speeds[i] = v.as_f64().unwrap_or(0.) as f32;
    }
    let legs = legs_of(entry, speeds);
    let seconds = |name: &str| entry["ride_s"][name].as_f64().filter(|s| s.is_finite() && *s > 0.).unwrap_or(0.) as f32;
    Model {
        motions: entry["motions"].as_array().map_or_else(Vec::new, |a| a.iter().map(|n| n.as_str().unwrap_or_default().to_owned()).collect()),
        path: entry["file"].as_str().unwrap().to_owned(),
        height: entry["height"].as_f64().unwrap_or(1.) as f32,
        moves: entry["moves"].as_str().unwrap_or("walk").to_owned(),
        roam_speed: entry["roam_speed"].as_f64().unwrap_or(1.5) as f32,
        dex: entry["dex"].as_u64().unwrap_or(0) as u16,
        form: entry["mega_of"].is_string() || entry["form_of"].is_string(),
        stride: stride_speeds(entry, speeds),
        plant: triple(&entry["plant_start_s"]),
        warp: clip_warps(&entry["clip_warp"]),
        legs,
        idle_s: entry["idle_s"].as_f64().filter(|s| *s > 0.1).unwrap_or(1.4) as f32,
        float_m: entry["float_m"].as_f64().unwrap_or(0.) as f32,
        field_idle: entry["field_idle"].as_bool().unwrap_or(false),
        field_low_m: entry["field_low_m"].as_f64().unwrap_or(0.).max(0.) as f32,
        scale: entry["scale"].as_f64().filter(|s| *s > 0.).unwrap_or(1.) as f32,
        portrait_s: portrait_moment(entry),
        turn: turn_envelope(entry),
        walk_low_m: entry["walk_low_m"].as_f64().map(|h| h.max(0.) as f32),
        throw_release: entry["throw_release"].as_f64().filter(|r| r.is_finite() && *r > 0.).map(|r| r as f32),
        attack_release: attack_release_of(entry),
        attack_marks: entry["attacks"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|a| (a["clip"].as_str().unwrap_or_default().to_owned(), a["hit_s"].as_f64().filter(|s| s.is_finite() && *s > 0.).unwrap_or(0.) as f32))
            .collect(),
        extent: entry["extent"].as_f64().filter(|e| e.is_finite() && *e > 0.).unwrap_or(0.) as f32,
        size: match triple(&entry["size_m"]) { [x, y, z] if x > 0. && y > 0. && z > 0. => Vec3::new(x, y, z), _ => Vec3::ZERO },
        rideable: entry["rideable"].as_bool().unwrap_or(false),
        bicycle: entry["bicycle"].as_bool().unwrap_or(false),
        ride_scale: entry["ride_scale"].as_f64().filter(|s| s.is_finite() && *s > 0.).unwrap_or(1.) as f32,
        ride_s: [seconds("RideIdle"), seconds("RideWalk")],
        ride_water: entry["ride_medium"].as_str() == Some("water"),
        ride_speed: entry["ride_speed"].as_f64().filter(|s| s.is_finite() && *s > 0.).unwrap_or(0.) as f32,
        ride_top: entry["ride_top_m"].as_f64().filter(|s| s.is_finite() && *s > 0.).unwrap_or(0.) as f32,
        lift_m: entry["lift_m"].as_f64().filter(|l| l.is_finite()).unwrap_or(0.) as f32,
        battle_m: entry["battle_m"].as_f64().filter(|l| l.is_finite() && *l > 0.).map(|l| l as f32),
        battle_drawn_m: entry["battle_drawn_m"].as_f64().filter(|l| l.is_finite() && *l > 0.).map(|l| l as f32),
        // (at the file's own size in the manifest)
        float_waist_m: (entry["float_waist_m"].as_f64().filter(|l| l.is_finite() && *l > 0.).unwrap_or(0.) * entry["scale"].as_f64().filter(|s| *s > 0.).unwrap_or(1.)) as f32,
        sit_waist_aside_m: {
            let scale = entry["scale"].as_f64().filter(|s| *s > 0.).unwrap_or(1.);
            std::array::from_fn(|i| (entry["sit_waist_aside_m"][i].as_f64().filter(|v| v.is_finite()).unwrap_or(0.) * scale) as f32)
        },
        sit_waist_m: (entry["sit_waist_m"].as_f64().filter(|l| l.is_finite() && *l > 0.).unwrap_or(0.) * entry["scale"].as_f64().filter(|s| *s > 0.).unwrap_or(1.)) as f32,
    }
}
/// The manifest's `attacks`: where the first physical and the first special attack clip let the move go (seconds into the clip).
fn attack_release_of(entry: &serde_json::Value) -> [f32; 2] {
    let mut out = [0.; 2];
    let mut seen = [false; 2];
    for a in entry["attacks"].as_array().into_iter().flatten() {
        let i = usize::from(a["kind"].as_str() == Some("special"));
        if !seen[i] {
            seen[i] = true;
            out[i] = a["hit_s"].as_f64().filter(|s| s.is_finite() && *s > 0.).unwrap_or(0.) as f32;
        }
    }
    // A model with only one kind of attack clip plays it for both (the class clips fall back the same way).
    if out[0] == 0. {
        out[0] = out[1];
    }
    if out[1] == 0. {
        out[1] = out[0];
    }
    out
}
/// The manifest's walking clips as the plan reads them (`gait::Legs`): `clip_s` (lengths) and `clip_air` (the stretches in the air as
/// fractions of the clip, carried into the walk's phase where the clip has a curve). Without them: as an import from before them.
fn legs_of(entry: &serde_json::Value, recorded: [f32; 3]) -> firered_native_prototype::gait::Legs {
    let warp = clip_warps(&entry["clip_warp"]);
    let air = entry["clip_air"].is_array().then(|| {
        std::array::from_fn::<Vec<(f32, f32)>, 3, _>(|i| {
            let phase = |f: f32| {
                let whole = f.floor();
                whole + warp[i].as_ref().map_or(f - whole, |w| w.phase_of(f - whole))
            };
            entry["clip_air"][i].as_array().into_iter().flatten().filter_map(|s| {
                let (a, b) = (s[0].as_f64()? as f32, s[1].as_f64()? as f32);
                (a.is_finite() && b.is_finite() && a >= 0. && b > a && b - a < 1.).then(|| (phase(a), phase(b)))
            }).collect()
        })
    });
    // where a walk starts: the moment a foot has just been planted, as a phase
    let plant = triple(&entry["plant_start_s"]);
    let dur = triple(&entry["clip_s"]);
    let start = std::array::from_fn(|i| match &warp[i] {
        Some(w) => w.phase_of(plant[i] / w.dur),
        None if dur[i] > 0. => (plant[i] / dur[i]).rem_euclid(1.),
        None => 0.,
    });
    firered_native_prototype::gait::Legs {
        start,
        stride: stride_speeds(entry, recorded),
        edge: clip_rates(&entry["clip_rate"]),
        hop_over: hop_over_pace(&entry["hop_over"]),
        dur,
        measured: triple(&entry["stride_speed"]).map(|v| v > 0.),
        air,
        // (PIKACHU and its costumes: the owner saw this walk and run and called them right, D-1800)
        held: entry["key"].as_str().is_some_and(|k| k == "pikachu" || k.starts_with("pikachu_")),
    }
}
/// The manifest's `clip_warp`: [null, {dur, knots}, {dur, knots}] for Idle, Walk and Run; a clip without a usable curve plays as it is.
fn clip_warps(v: &serde_json::Value) -> [Option<firered_native_prototype::gait::Warp>; 3] {
    std::array::from_fn(|i| {
        let w = v.as_array()?.get(i)?;
        let knots: Vec<(f32, f32)> = w["knots"].as_array()?.iter().map(|k| Some((k.get(0)?.as_f64()? as f32, k.get(1)?.as_f64()? as f32))).collect::<Option<_>>()?;
        firered_native_prototype::gait::Warp::new(w["dur"].as_f64()? as f32, knots)
    })
}
/// The manifest's `hop_over`: the lowest FireRed pace (tiles a second) at which the kind hops (0 = never).
fn hop_over_pace(v: &serde_json::Value) -> f32 {
    v.as_f64().map(|x| x as f32).filter(|x| x.is_finite() && *x > 0.).unwrap_or(0.)
}
/// The manifest's `clip_rate`: the highest rate the Walk and Run clips may be played at (0 = the usual edge).
fn clip_rates(v: &serde_json::Value) -> [f32; 3] {
    triple(v)
}
/// Three numbers of a manifest entry's list (0 where missing or not a number).
fn triple(v: &serde_json::Value) -> [f32; 3] {
    let mut out = [0.; 3];
    for (i, x) in v.as_array().into_iter().flatten().take(3).enumerate() {
        out[i] = x.as_f64().map(|x| x as f32).filter(|x| x.is_finite() && *x > 0.).unwrap_or(0.);
    }
    out
}
/// The stride speeds of a manifest entry: the importer's measured ones (`stride_speed`), the recorded clip speeds where a
/// clip has none (a flier or a crawler has no planted foot; an older import has no measure).
fn stride_speeds(entry: &serde_json::Value, recorded: [f32; 3]) -> [f32; 3] {
    let measured = triple(&entry["stride_speed"]);
    std::array::from_fn(|i| if measured[i] > 0. { measured[i] } else { recorded[i] })
}
/// FT-9: the manifest's `turn_radius_m`, `turn_low_m`, `turn_high_m`, when all three are there and make a cylinder.
pub(super) fn turn_envelope(entry: &serde_json::Value) -> Option<(f32, f32, f32)> {
    let get = |k: &str| entry[k].as_f64().map(|v| v as f32).filter(|v| v.is_finite());
    let (r, lo, hi) = (get("turn_radius_m")?, get("turn_low_m")?, get("turn_high_m")?);
    (r > 0. && hi > lo).then_some((r, lo, hi))
}
/// FT-8: the manifest's `portrait_s`, kept inside the Idle clip (0 when it is missing or not a usable number).
fn portrait_moment(entry: &serde_json::Value) -> f32 {
    let t = entry["portrait_s"].as_f64().unwrap_or(0.) as f32;
    let idle = entry["idle_s"].as_f64().unwrap_or(f64::MAX) as f32;
    if t.is_finite() && t > 0. { t.min(idle) } else { 0. }
}
fn preview_origin(index: usize) -> Vec3 {
    Vec3::new(2000. + index as f32 * 10., 0., 2000.)
}
fn scene_ready(
    event: On<SceneInstanceReady>,
    mut c: Commands,
    mut roots: Query<&mut Character>,
    children: Query<&Children>,
    catalog: Res<Catalog>,
    gltfs: Res<Assets<bevy::gltf::Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut players: Query<&mut AnimationPlayer>,
    mut kinds: ResMut<KindGraphs>,
    extras: Query<&bevy::gltf::GltfExtras>,
) {
    let Ok(mut root) = roots.get_mut(event.entity) else { return };
    root.ready = true;
    eprintln!("[slice-model] ready {}", root.key);
    // Battle models are on the main layer too, for the 3D battle stage.
    let layers = match root.role {
        Role::Battle(i) => RenderLayers::from_layers(&[0, i + 1]),
        Role::Sheet | Role::SheetField => RenderLayers::layer(super::model_sheet::LAYER),
        Role::Portrait(i) => RenderLayers::layer(super::portraits::LAYER_BASE + i),
        _ => RenderLayers::layer(0),
    };
    let field_swimmer = !matches!(root.role, Role::Battle(_) | Role::Sheet | Role::SheetField | Role::Portrait(_));
    for child in children.iter_descendants(event.entity) {
        c.entity(child).try_insert(layers.clone());
        // A swimmer or tuber on the field casts no shadow: it would lie on the sea bed seen through the water (owner 12-17).
        if field_swimmer && firered_native_prototype::swim::treads(&root.key) {
            c.entity(child).try_insert(bevy::light::NotShadowCaster);
        }
        // Parts Let's Go shows only in special moves (the importer marks them, D-36) start hidden, by the standing clip of where the
        // model stands.
        let hidden = extras.get(child).is_ok_and(|x| part_hidden(&x.value, root.role));
        if hidden {
            c.entity(child).try_insert(Visibility::Hidden);
        }
        // A part a motion shows and hides (GOLEM's plates) is told so, to follow the motion that plays (BUG-5e1a7c91).
        if let Some(shows) = extras.get(child).ok().zip(gltfs.get(&catalog.gltf(&root.key))).and_then(|(x, gltf)| part_shows::of(&x.value, event.entity, hidden, gltf)) {
            c.entity(child).try_insert(shows);
        }
    }
    let mode = idle_mode(root.role, &root.key, &catalog);
    root.animated = attach_clips(&mut c, event.entity, &root.key, mode, &children, &catalog, &gltfs, &mut graphs, &mut players, &mut kinds);
}

/// Whether a part with these extras is not drawn for a model in this role: the mark of its place's standing clip (lg_hidden_field,
/// lg_hidden_battle) where the made model has one, else its default (lg_hidden).
fn part_hidden(extras: &str, role: Role) -> bool {
    let Ok(marks) = serde_json::from_str::<serde_json::Value>(extras) else { return false };
    let place = match role {
        Role::Battle(_) | Role::Trainer(_) => Some("lg_hidden_battle"),
        Role::Sheet | Role::Portrait(_) | Role::Warm => None,
        _ => Some("lg_hidden_field"),
    };
    place.and_then(|key| marks[key].as_bool()).unwrap_or_else(|| marks["lg_hidden"].as_bool() == Some(true))
}

/// Which idle a model stands with: its battle one (0), a roaming Pokemon's field one (1, D-36), or a trainer's BattleIdle (2).
fn idle_mode(role: Role, key: &str, catalog: &Catalog) -> u8 {
    if matches!(role, Role::Trainer(_)) {
        2
    } else {
        u8::from(matches!(role, Role::Wild(_) | Role::SheetField | Role::Follower) && catalog.0.get(key).is_some_and(|m| m.field_idle))
    }
}

/// One animation graph per kind and idle (battle, field or trainer's), shared by every model of it.
#[derive(Resource, Default)]
pub(super) struct KindGraphs(HashMap<(String, u8), (Handle<AnimationGraph>, [AnimationNodeIndex; 17], Vec<(String, AnimationNodeIndex)>)>);

/// Gives the model's animation player its clips (Idle, Walk, Run, Attack, Hurt, Faint) and starts Idle.
/// `field`: a roaming Pokemon idles with Let's Go's field idle when the importer chose it (D-36): fliers
/// and floaters (Pidgey, Dragonair, Kadabra...) hover in it at the height they walk at, where the battle
/// idle stands them on the ground, so they no longer land each time they stop.
/// False while the model file's clip list is not loaded yet: its scene can be ready first (small
/// models: Metapod, Magnemite, Voltorb...), and those then stood still in their bind pose for good,
/// sitting on the ground instead of floating (look report). `late_clips` retries those.
#[allow(clippy::too_many_arguments)]
fn attach_clips(
    c: &mut Commands,
    owner: Entity,
    key: &str,
    mode: u8,
    children: &Query<&Children>,
    catalog: &Catalog,
    gltfs: &Assets<bevy::gltf::Gltf>,
    graphs: &mut Assets<AnimationGraph>,
    players: &mut Query<&mut AnimationPlayer>,
    kinds: &mut KindGraphs,
) -> bool {
    let Some(gltf) = gltfs.get(&catalog.gltf(key)) else { return false };
    let wanted = (key.to_owned(), mode);
    let shared = match kinds.0.get(&wanted).filter(|(h, _, _)| graphs.contains(h.id())) {
        Some(found) => Some(found.clone()),
        None => gltf.named_animations.get("Idle").cloned().map(|battle_idle| {
            let idle = match mode {
                1 => gltf.named_animations.get("FieldIdle").cloned().unwrap_or(battle_idle),
                2 => gltf.named_animations.get("BattleIdle").cloned().unwrap_or(battle_idle),
                _ => battle_idle,
            };
            // A model without a walking clip (moves "hop") uses its idle clip for walking and running.
            let walk = gltf.named_animations.get("Walk").cloned().unwrap_or_else(|| idle.clone());
            let run = gltf.named_animations.get("Run").cloned().unwrap_or_else(|| walk.clone());
            let base = vec![idle, walk, run];
            // WS-3: a pack without its physical clip plays its special one, and the other way round, then its idle.
            let named = |name: &str| gltf.named_animations.get(name).cloned();
            let physical = named("Attack").or_else(|| named("Special")).unwrap_or_else(|| base[0].clone());
            let special = named("Special").or_else(|| named("Attack")).unwrap_or_else(|| base[0].clone());
            let extra: Vec<_> = vec![
                physical,
                named("Hurt").unwrap_or_else(|| base[0].clone()),
                named("Faint").unwrap_or_else(|| base[0].clone()),
                special,
                // A person's throw and defeat (a pack without them stands in its idle).
                named("Throw").unwrap_or_else(|| base[0].clone()),
                named("LoseStart").unwrap_or_else(|| base[0].clone()),
                named("Lose").or_else(|| named("LoseStart")).unwrap_or_else(|| base[0].clone()),
                named("BattlePose").unwrap_or_else(|| base[0].clone()),
                named("Talk").unwrap_or_else(|| base[0].clone()),
                named("Bow").unwrap_or_else(|| base[0].clone()),
                named("Sleep").unwrap_or_else(|| base[0].clone()),
                named("Sit").unwrap_or_else(|| base[0].clone()),
                named("Float").unwrap_or_else(|| base[0].clone()),
                named("Land").unwrap_or_else(|| base[0].clone()),
            ];
            // The riding motions (RD-6) follow the twelve, each under its own name.
            let mut ride: Vec<String> = gltf.named_animations.keys().filter(|n| n.starts_with("Ride") || n.starts_with("kw3") || n.starts_with("ba2")).map(|n| n.to_string()).collect();
            ride.sort();
            let riding: Vec<_> = ride.iter().filter_map(|n| gltf.named_animations.get(n.as_str()).cloned()).collect();
            let (graph, indices) = AnimationGraph::from_clips(base.into_iter().chain(extra).chain(riding));
            let named: Vec<(String, AnimationNodeIndex)> = ride.into_iter().enumerate().map(|(i, n)| (n, indices[MOTIONS.len() + i])).collect();
            let made = (graphs.add(graph), std::array::from_fn(|i| indices[i]), named);
            kinds.0.insert(wanted.clone(), made.clone());
            made
        }),
    };
    let Some((graph, clips, named)) = shared else { return true };
    for child in children.iter_descendants(owner) {
        if let Ok(mut player) = players.get_mut(child) {
            let mut transitions = AnimationTransitions::new();
            transitions.play(&mut player, clips[0], Duration::ZERO).repeat();
            c.entity(child).try_insert((AnimationGraphHandle(graph.clone()), transitions, Playback { owner, clips, home: [clips[3], clips[6]], current: 0, named: named.clone(), riding: None, phase: 0. }));
        }
    }
    true
}

/// The thin rings a treading swimmer sends out (reports/swimmers-design-1225.md step 2, Let's Go's numbers): one born at his waist every
/// RING_EVERY seconds, growing from RING_FROM to RING_TO metres in RING_LIFE seconds and fading as it grows. It stays where it was born.
#[derive(Component)]
pub(super) struct SwimRing {
    owner: Entity,
    born: f32,
}
const RING_EVERY: f32 = 2. / 3.;
const RING_LIFE: f32 = 2.;
const RING_FROM: f32 = 0.25;
const RING_TO: f32 = 0.5;
const RING_WIDTH: f32 = 0.03;
/// The steps of a ring's growth and fading that have their own mesh and paint.
const RING_STAGES: usize = 16;

fn ring_stage(age: f32) -> usize {
    ((age / RING_LIFE * RING_STAGES as f32) as usize).min(RING_STAGES - 1)
}

/// A flat ring `RING_WIDTH` wide round the radius of growth step `stage`.
fn ring_mesh(stage: usize) -> Mesh {
    use bevy::mesh::{Indices, PrimitiveTopology};
    const STEPS: usize = 32;
    let radius = RING_FROM + (RING_TO - RING_FROM) * stage as f32 / (RING_STAGES - 1) as f32;
    let mut pos = Vec::new();
    for r in [radius - RING_WIDTH * 0.5, radius + RING_WIDTH * 0.5] {
        for i in 0..STEPS {
            let t = i as f32 / STEPS as f32 * std::f32::consts::TAU;
            pos.push([r * t.cos(), 0., r * t.sin()]);
        }
    }
    let mut idx = Vec::new();
    for i in 0..STEPS {
        let (a, b) = (i as u32, ((i + 1) % STEPS) as u32);
        let (c2, d) = (a + STEPS as u32, b + STEPS as u32);
        idx.extend([a, c2, b, b, c2, d]);
    }
    let normals = vec![[0., 1., 0.]; pos.len()];
    Mesh::new(PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(idx))
}

/// What a battle at sea says of its stage (the design's step 3 fills it; nothing does yet): the water's level, how far under it the bed is
/// where known, each battler's kind and measures, and whether RED stands on a raft of his own (his carrier fights).
#[derive(Resource, Default)]
pub(super) struct SeaStage(pub Option<SeaRow>);

#[derive(Clone, Copy, Default)]
pub(super) struct SeaRow {
    pub surface: f32,
    pub bed: Option<f32>,
    pub battlers: [Option<SeaBattler>; 4],
    pub red_raft: bool,
}

#[derive(Clone, Copy)]
pub(super) struct SeaBattler {
    pub kind: battle_sea::Kind,
    pub height_m: f32,
    pub turn_radius_m: Option<f32>,
    /// It has Let's Go's water-riding idle.
    pub rider: bool,
}

/// RED as he stands on his own raft: as wide as a person turns.
const RED_HEIGHT_M: f32 = 1.5;

/// The raft under one who does not swim or fly (battles at sea, way C): its own thing, never the model's child, whose root carries the
/// kind's size. It takes its owner's place along the water and never his height, and goes when he is gone or hidden.
#[derive(Component)]
pub(super) struct Raft(Entity);

fn raft_mesh() -> Mesh {
    use bevy::mesh::{Indices, PrimitiveTopology};
    let (at, normal, index) = battle_sea::raft_shape();
    Mesh::new(PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normal)
        .with_inserted_indices(Indices::U32(index))
}

/// Battles at sea: after `update` has put each battler and RED in place, sinks the swimmers, lifts the fliers, stands the rest on rafts and
/// takes the shadows away (on the water they would lie on the sea bed).
pub(super) fn sea_rafts(
    mut c: Commands,
    sea: Res<SeaStage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shared: Local<Option<(Handle<Mesh>, Handle<StandardMaterial>)>>,
    mut owners: Query<(Entity, &Character, &mut Transform, &Visibility), Without<Raft>>,
    mut rafts: Query<(Entity, &Raft, &mut Transform), Without<Character>>,
    children: Query<&Children>,
    marked: Query<(), With<bevy::light::NotShadowCaster>>,
) {
    let Some(row) = sea.0 else {
        for (raft, ..) in &rafts {
            c.entity(raft).despawn();
        }
        return;
    };
    // Who needs a raft this frame, where, and how wide.
    let mut wanted: Vec<(Entity, Vec3, f32)> = Vec::new();
    for (entity, root, mut at, shown) in &mut owners {
        let (lift, radius) = match root.role {
            Role::Battle(i) => {
                let Some(b) = row.battlers.get(i).copied().flatten() else { continue };
                let lift = battle_sea::root_y(&b.kind, row.surface, b.height_m, row.bed, b.rider) - row.surface;
                let raft = (battle_sea::footing(&b.kind) == battle_sea::Footing::Raft).then(|| battle_sea::raft_radius(b.turn_radius_m, b.height_m));
                (lift, raft)
            }
            Role::Trainer(0) if row.red_raft => (battle_sea::DECK_M, Some(battle_sea::raft_radius(None, RED_HEIGHT_M))),
            _ => continue,
        };
        at.translation.y += lift;
        if let Some(radius) = radius.filter(|_| *shown != Visibility::Hidden) {
            wanted.push((entity, Vec3::new(at.translation.x, row.surface + battle_sea::DECK_M, at.translation.z), radius));
        }
        for child in children.iter_descendants(entity) {
            if !marked.contains(child) {
                c.entity(child).try_insert(bevy::light::NotShadowCaster);
            }
        }
    }
    for (raft, owner, mut at) in &mut rafts {
        match wanted.iter().position(|w| w.0 == owner.0) {
            Some(found) => {
                let (_, place, radius) = wanted.swap_remove(found);
                *at = Transform::from_translation(place).with_scale(Vec3::new(radius, 1., radius));
            }
            None => c.entity(raft).despawn(),
        }
    }
    if wanted.is_empty() {
        return;
    }
    let (mesh, material) = shared.get_or_insert_with(|| {
        (meshes.add(raft_mesh()), materials.add(StandardMaterial { base_color: Color::srgb(0.45, 0.3, 0.17), perceptual_roughness: 1., ..default() }))
    }).clone();
    for (owner, place, radius) in wanted {
        let at = Transform::from_translation(place).with_scale(Vec3::new(radius, 1., radius));
        c.spawn((Raft(owner), Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), at, bevy::light::NotShadowCaster));
    }
}

#[cfg(test)]
mod sea_raft_tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    fn battler(types: [u8; 2], height_m: f32) -> SeaBattler {
        SeaBattler { kind: battle_sea::Kind { types, measured: true, ..Default::default() }, height_m, turn_radius_m: None, rider: false }
    }

    fn rafts(app: &mut App) -> Vec<Transform> {
        app.world_mut().query_filtered::<&Transform, With<Raft>>().iter(app.world()).copied().collect()
    }

    /// PIKACHU (on a raft) against HORSEA (swimming), at a surface of -0.5; then SQUIRTLE; then RED's own raft; then no sea.
    #[test]
    fn a_walker_stands_on_a_raft_that_goes_with_it_and_a_swimmer_sinks() {
        let (pikachu, horsea, squirtle) = (battler([13, 13], 0.4), battler([11, 11], 1.0), battler([11, 11], 0.5));
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>().init_resource::<Assets<StandardMaterial>>();
        app.insert_resource(SeaStage(Some(SeaRow { surface: -0.5, battlers: [Some(pikachu), Some(horsea), None, None], ..Default::default() })));
        let mesh = app.world_mut().spawn_empty().id();
        let mine = app.world_mut().spawn((Character::new("pikachu", Role::Battle(0)), Transform::from_xyz(1., -0.5, 2.), Visibility::Inherited)).add_child(mesh).id();
        let foe = app.world_mut().spawn((Character::new("horsea", Role::Battle(1)), Transform::from_xyz(3., -0.5, -2.), Visibility::Inherited)).id();
        let red = app.world_mut().spawn((Character::new("Player_Red", Role::Trainer(0)), Transform::from_xyz(0., -0.5, 4.), Visibility::Inherited)).id();
        let run = |app: &mut App| {
            app.world_mut().run_system_once(sea_rafts).unwrap();
            app.world_mut().flush();
        };
        let y = |app: &App, e: Entity| app.world().get::<Transform>(e).unwrap().translation.y;
        run(&mut app);
        let under = rafts(&mut app);
        assert_eq!(under.len(), 1, "one raft, under PIKACHU");
        assert!(under[0].translation.abs_diff_eq(Vec3::new(1., -0.38, 2.), 1e-5), "{:?}", under[0].translation);
        assert!(under[0].scale.abs_diff_eq(Vec3::new(0.6, 1., 0.6), 1e-5));
        assert!((y(&app, mine) + 0.38).abs() < 1e-5 && (y(&app, foe) + 0.9).abs() < 1e-5, "on the deck; 4 tenths under");
        assert_eq!(y(&app, red), -0.5, "RED sits on his ride");
        assert!(app.world().get::<bevy::light::NotShadowCaster>(mesh).is_some(), "no shadow on the sea bed");
        // a lunge takes the raft along (`update` sets the place anew each frame)
        app.world_mut().get_mut::<Transform>(mine).unwrap().translation = Vec3::new(1.5, -0.5, 1.);
        run(&mut app);
        assert!(rafts(&mut app)[0].translation.abs_diff_eq(Vec3::new(1.5, -0.38, 1.), 1e-5));
        // recalled or fainted: it leaves with its owner
        *app.world_mut().get_mut::<Visibility>(mine).unwrap() = Visibility::Hidden;
        run(&mut app);
        assert_eq!(rafts(&mut app).len(), 0);
        app.world_mut().resource_mut::<SeaStage>().0 = Some(SeaRow { surface: -0.5, battlers: [Some(squirtle), Some(horsea), None, None], red_raft: true, ..Default::default() });
        app.world_mut().get_mut::<Transform>(red).unwrap().translation.y = -0.5;
        run(&mut app);
        let under = rafts(&mut app);
        assert_eq!(under.len(), 1, "none under SQUIRTLE; RED's, whose carrier fights");
        assert!((under[0].translation.z - 4.).abs() < 1e-5 && (under[0].scale.x - 0.675).abs() < 1e-5);
        app.world_mut().resource_mut::<SeaStage>().0 = None;
        run(&mut app);
        assert_eq!(rafts(&mut app).len(), 0);
    }
}


/// The drawn height of the model `key`, metres (a grown person's where there is no catalog, as in a test).
fn drawn_height(catalog: Option<&Catalog>, key: &str) -> f32 {
    catalog.map_or(1.65, |c| c.height(key)).max(0.5)
}
/// A tuber's swim ring: round him at his water line, turning, rising and falling with him.
#[derive(Component)]
pub(super) struct SwimTube {
    owner: Entity,
}
/// One ring for every tuber drawn on water; it goes when he is no longer drawn there.
pub(super) fn swim_tubes(
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    catalog: Option<Res<Catalog>>,
    tubers: Query<(Entity, &Character, &Transform, &Visibility), Without<SwimTube>>,
    mut tubes: Query<(Entity, &SwimTube, &mut Transform)>,
) {
    // (his water line, and the way he is turned)
    let place = |root: &Character, at: &Transform| {
        let line = drawn_height(catalog.as_deref(), &root.key) * firered_native_prototype::swim::TUBE_SINK;
        Transform::from_translation(at.translation + at.rotation * Vec3::new(0., line, 0.)).with_rotation(at.rotation)
    };
    let afloat = |root: &Character, shown: &Visibility| root.swimming && root.tube.is_some() && *shown != Visibility::Hidden;
    let mut worn = std::collections::HashSet::new();
    for (ring, of, mut at) in &mut tubes {
        match tubers.get(of.owner) {
            Ok((_, root, owner, shown)) if afloat(root, shown) && worn.insert(of.owner) => *at = place(root, owner),
            _ => c.entity(ring).despawn(),
        }
    }
    for (e, root, at, shown) in &tubers {
        let Some(colour) = root.tube.filter(|_| afloat(root, shown) && !worn.contains(&e)) else { continue };
        let height = drawn_height(catalog.as_deref(), &root.key);
        let (outer, thick) = (height * firered_native_prototype::swim::TUBE_RADIUS, height * firered_native_prototype::swim::TUBE_THICKNESS);
        let mesh = meshes.add(Torus { minor_radius: thick * 0.5, major_radius: outer - thick * 0.5 });
        let paint = materials.add(StandardMaterial { base_color: Color::srgb(colour[0], colour[1], colour[2]), perceptual_roughness: 0.45, ..default() });
        c.spawn((SwimTube { owner: e }, Mesh3d(mesh), MeshMaterial3d(paint), place(root, at), bevy::light::NotShadowCaster));
    }
}
pub(super) fn swim_rings(
    mut c: Commands,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut stages: Local<Vec<(Handle<Mesh>, Handle<StandardMaterial>)>>,
    mut last: Local<HashMap<Entity, f32>>,
    catalog: Option<Res<Catalog>>,
    swimmers: Query<(Entity, &Character, &GlobalTransform, &Visibility), Without<SwimRing>>,
    mut rings: Query<(Entity, &SwimRing, &mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    if stages.is_empty() {
        *stages = (0..RING_STAGES).map(|k| {
            let alpha = 0.7 * (1. - (k as f32 + 0.5) / RING_STAGES as f32);
            (meshes.add(ring_mesh(k)), materials.add(StandardMaterial { base_color: Color::srgba(0.95, 0.99, 1., alpha), unlit: true, alpha_mode: AlphaMode::Blend, double_sided: true, cull_mode: None, ..default() }))
        }).collect();
    }
    let now = time.elapsed_secs();
    let wet = |e: Entity| swimmers.get(e).is_ok_and(|(_, root, _, shown)| root.swimming && *shown != Visibility::Hidden);
    for (ring, of, mut mesh, mut paint) in &mut rings {
        let age = now - of.born;
        if age >= RING_LIFE - 1e-3 || !wet(of.owner) {
            c.entity(ring).despawn();
            continue;
        }
        let (m, p) = &stages[ring_stage(age)];
        (mesh.0, paint.0) = (m.clone(), p.clone());
    }
    last.retain(|&e, _| wet(e));
    for (e, root, at, _) in &swimmers {
        if !wet(e) {
            continue;
        }
        // (a tuber sends one ring at a time, born round his swim ring)
        let every = if root.tube.is_some() { RING_LIFE } else if root.gliding { RING_EVERY * 0.5 } else { RING_EVERY };
        let due = last.get(&e).map_or(now, |&t| t + every);
        if now + 1e-3 < due {
            continue;
        }
        // (the beat is kept from the ring before, unless frames were missed)
        last.insert(e, if now - due < every { due } else { now });
        let p = at.translation();
        let (mesh, paint) = &stages[0];
        let wide = if root.tube.is_some() { (drawn_height(catalog.as_deref(), &root.key) * firered_native_prototype::swim::TUBE_RADIUS / RING_FROM).max(1.) } else { 1. };
        c.spawn((SwimRing { owner: e, born: now }, Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), Transform::from_xyz(p.x, root.water_y + 0.02, p.z).with_scale(Vec3::new(wide, 1., wide)), bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
    }
}

/// Models whose scene was ready before their clip list: attach the clips once it is loaded.
pub(super) fn late_clips(
    mut c: Commands,
    mut roots: Query<(Entity, &mut Character)>,
    children: Query<&Children>,
    catalog: Res<Catalog>,
    gltfs: Res<Assets<bevy::gltf::Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut players: Query<&mut AnimationPlayer>,
    mut kinds: ResMut<KindGraphs>,
) {
    for (e, mut root) in &mut roots {
        if root.ready && !root.animated {
            let mode = idle_mode(root.role, &root.key, &catalog);
            root.animated = attach_clips(&mut c, e, &root.key, mode, &children, &catalog, &gltfs, &mut graphs, &mut players, &mut kinds);
        }
    }
}
/// Whether someone of `role` is drawn while a move's own stage stands in the arena's place.
fn on_the_stage(role: &Role, stage: bool) -> bool {
    // (the two Pokemon, and the trainers where the file itself shows them; the drawings off the battle's picture stay)
    !stage || !matches!(role, Role::Player | Role::Npc(_) | Role::Wild(_) | Role::Onlooker(_))
}

/// Whether the people round an arena battle are drawn: not in the versus shot, which holds the two who meet (BUG-5e1a7b4a).
fn onlooker_shown(battle: bool, view: Option<super::battle_director::View>, film: Option<u32>) -> bool {
    !battle_stage::in_its_own_set(battle, view, film)
}

pub(super) fn update(
    mut c: Commands,
    s: Res<Simulation>, p: Res<Preferences>, time: Res<Time>,
    field: Res<field_screen::Field>, battle: Res<battle_screen::Screen>, catalog: Res<Catalog>,
    mut roots: Query<(Entity, &mut Character, &mut Transform, &mut Visibility, Option<&Thing>)>,
    mut playback: Query<(&mut AnimationPlayer, &mut AnimationTransitions, &mut Playback)>,
    preview: Res<AnimationPreview>,
    mut cameras: Query<&mut Camera, With<PreviewCamera>>,
    shift: Res<presentation::WorldShift>,
    scenery: Res<Scenery>,
    stages: Res<battle_stage::Stages>,
    (roamers, mut director, team, close, replay, lift, follow, held, printer, gltfs, session, stage_state, move_stage): (Res<roaming::Roamers>, ResMut<super::battle_director::Director>, Res<super::team_screen::Team>, Res<presentation::CameraClose>, Res<smoke::Replay>, Res<super::escape_scene::PlayerLift>, Res<super::follow_field::Follow>, Query<(), With<presentation::AheadPerson>>, Res<super::field_hud::BoxPrinter>, Res<Assets<bevy::gltf::Gltf>>, Option<Res<super::persistence::Session>>, Option<Res<battle_stage::StageState>>, Option<Res<battle_stage::MoveStage>>),
    mut cue: Local<BattleCue>,
) {
    let stage = battle_stage::enabled(&p, &stages);
    // Until the battle's own scene is up (its rings and smear are still over the field) the field is drawn as it stood.
    let away = battle_stage::scene_up(&battle, &director);
    // What the director has asked the stage for since the last frame (W-1): its events are the only thing the stage
    // reacts to; no HP number and no line's text is read here.
    let directed = battle.active && director.directing();
    let mut ask: Option<battle_director::Act> = None;
    if !battle.active {
        cue.serial = 0;
    } else if directed && director.player.act_serial != cue.serial {
        cue.serial = director.player.act_serial;
        director.player.taken = cue.serial;
        ask = director.player.act.clone();
    }
    let now = time.elapsed_secs();
    let mut acting = false;
    // The settings panel or the Team screen is open: the world stands still (D-40).
    let still = p.menu || team.open;
    // The game's own seconds for each of the clock's: the game speed setting, and a scripted replay's one tick per frame.
    let game_speed = if replay.enabled { 1. / (firered_native_prototype::TICK_HZ as f32 * time.delta_secs().max(0.001)) } else { f32::from(p.game_speed) };
    // (what the eye sees of the game's time: a film is played a tick a frame, however long its frames took to make)
    let seen_speed = if replay.enabled { 1. } else { game_speed.max(0.01) };
    // The person a script is speaking for, while the field's box prints the page they say (field_hud::BoxPrinter, run by the hud; this
    // reads the box as the last frame drew it).
    let talking = firered_native_prototype::talk::talking(s.game.dialogue.as_ref().map(|_| field.spoken_to()), printer.printing());
    for mut camera in &mut cameras {
        camera.is_active = battle.active && p.pokemon_models && !p.menu && !stage;
    }
    let mut trainers = [false; 3];
    let mut previews = [false; 4];
    // Where this battle's Pokemon and people stand (a double battle's four and three).
    let layout = battle_stage::Layout::of(&battle);
    // The model of the person a trainer's battle is with (the one the field draws, else its class's), if the player has it.
    let foe_trainer: Option<&str> = foe_trainer_key(&catalog, &battle.foe_specs());
    // A double battle's second foe person (the other person on the map of the same trainer), if the player has its model.
    let foe_trainer2: Option<&str> = foe_trainer_key(&catalog, &battle.foe2_specs());
    // The player's own trainer on the stage: RED, or in the old man's lesson the old man (never RED).
    let own_trainer: Option<&str> = match &battle.demo {
        Some(lesson) => lesson.man,
        None => Some(player_key(session.as_ref().is_some_and(|s| s.state.girl), |k| catalog.has(k))).filter(|_| p.red_model),
    };
    // An arena battle's onlookers: the map's own people near RED, each drawn with the model it has on the field.
    let watching: Vec<(u16, String, Vec3, Quat)> = if battle.active && stage && p.trainer_models && stage_state.as_ref().is_some_and(|s| s.in_arena()) {
        let keys: Vec<(u16, String)> = roots.iter().filter_map(|(_, r, _, _, thing)| match r.role { Role::Npc(id) if thing.is_none() => Some((id, r.key.clone())), _ => None }).collect();
        let talked = battle.trainer_graphics.is_some().then(|| field.selected_person());
        let people: Vec<(u16, &str, (i32, i32))> = field.actors.shown()
            .filter_map(|a| keys.iter().find(|(id, _)| *id == a.object.local_id).map(|(id, key)| (*id, key.as_str(), (a.at.0, a.at.1))))
            .collect();
        let foes: Vec<u16> = talked.into_iter().chain(battle.foe_people.iter().copied()).collect();
        let red = (s.displayed.x.round() as i32, s.displayed.z.round() as i32);
        let alone = battle.trainer_pic.as_deref().is_some_and(battle_onlookers::one_of_a_kind);
        let people = battle_onlookers::not_the_foe(people, &foes, foe_trainer, alone);
        let cells: Vec<(i32, i32)> = people.iter().map(|p| p.2).collect();
        let stage_local = layout.local();
        let battlers: Vec<Vec3> = (0..stage_local.count()).map(|b| stage_local.battler(b)).chain((0..if layout.double { 3 } else { 2 }).map(|i| stage_local.person(i))).collect();
        // Those who watch yield to the moves' own shots, for every size the two parties have (D-1931).
        let tall = |key: String| if catalog.has(&key) { battle_stage::subject_height(catalog.height(&key), catalog.float_height(&key)) } else { 0.7 };
        let sizes = |mut all: Vec<f32>| {
            all.iter_mut().for_each(|h| *h = (*h * 10.).ceil() / 10.);
            all.sort_by(f32::total_cmp);
            all.dedup();
            all
        };
        let mine = sizes(session.iter().flat_map(|s| s.state.party.iter().filter(|m| m.species != 0).map(|m| tall(mon_key(&s.data, m)))).collect());
        let theirs = sizes(battle.battle.mons.iter().skip(1).step_by(2).chain(&battle.battle.foe_bench)
            .map(|m| tall(m.form_key().map_or_else(|| m.kind_key(), |form| drawn_key(&form, &m.kind_key())))).collect());
        let shots = battle_stage::shot_views(layout, [&mine, &theirs]);
        // Each by its own drawn box, never narrower than a person's (BUG-5e1a7c58); one not measured yet, a person's.
        let measured = battle_onlookers::DRAWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let body: Vec<(f32, f32)> = people.iter().map(|p| {
            let (reach, height) = measured.get(p.1).copied().unwrap_or((battle_stage::PERSON_RADIUS, battle_stage::trainer_height(None)));
            (reach.max(battle_stage::PERSON_RADIUS) / layout.frame.scale, height)
        }).collect();
        drop(measured);
        let view = battle_onlookers::View { middle: Vec3::new(0., 0., -0.3), eye: stage_local.eye(), aim: stage_local.aim(), lens: stage_local.lens(), battlers: &battlers, shots: &shots, made: &[], body: &body };
        // And to the cameras of the made moves the Pokemon of this battle know (BUG-5e1a7c0a).
        let cast = |side: usize| battle.battle.party_order[side].iter().chain(battle.battle.mons.iter().skip(side).step_by(2))
            .chain(battle.battle.foe_bench.iter().filter(move |_| side == 1));
        let mut who: Vec<u32> = (0..2).flat_map(|side| cast(side).map(|m| m.personality)).collect();
        who.sort_unstable();      // (a switch only reorders them: the same cast)
        who.dedup();
        let made = || made_play::made_cameras(stage_local, &[0, 1].map(|side| cast(side)
            .map(|m| {
                let key = m.form_key().map_or_else(|| m.kind_key(), |form| drawn_key(&form, &m.kind_key()));
                let grown = if catalog.has(&key) { made_play::body_beside(catalog.height(&key), catalog.battle_drawn(&key)) } else { 1. };
                let measure = if catalog.has(&key) { made_play::shot_measure(catalog.height(&key), catalog.battle_size(&key), catalog.battle_drawn(&key)) } else { tall(key.clone()) };
                (tall(key), grown, measure, m.moves.clone())
            }).collect()));
        // Turned so that the foe the map shows lies ahead, as in the arena; else the way RED faces.
        let foe = talked.and_then(|id| field.actors.actors.iter().find(|a| a.object.local_id == id && a.present)).map(|a| (a.at.0 - red.0, a.at.1 - red.1)).filter(|w| *w != (0, 0));
        battle_onlookers::ring_held(&cells, red, foe.unwrap_or((s.game.facing.0 as i32, s.game.facing.1 as i32)), &view, &who, made)
            .into_iter()
            .map(|o| (people[o.who].0, people[o.who].1.to_string(), layout.frame.world(o.at), layout.frame.rot() * o.facing))
            .collect()
    } else {
        Vec::new()
    };
    let mut watched: Vec<u16> = Vec::new();
    for (entity, mut root, mut transform, mut visibility, thing) in &mut roots {
        if shift.is_changed() && matches!(root.role, Role::Player) {
            root.previous = root.previous.map(|v| v + shift.0);
            transform.translation += shift.0;
        }
        let enabled = match root.role {
            Role::Player => {
                let yaw = if s.free_active && !s.game.script_locked { s.free.yaw }
                    else { (s.game.facing.0 as f32).atan2(s.game.facing.1 as f32) };
                // Lifted off the ground while the ESCAPE ROPE's effect has him up (escape_scene.rs); the camera stays where he was.
                transform.translation = s.displayed + Vec3::Y * (0.025 + lift.0 + field.warp_rise());
                // Turn towards the heading over a few frames instead of snapping.
                let goal = Quat::from_rotation_y(yaw);
                // He leans into a push; last frame's lean is taken off before the turn is blended, so it does not pile up.
                let upright = transform.rotation * Quat::from_rotation_x(-root.sway);
                let turned = if root.previous.is_none() { goal } else { upright.slerp(goal, 1. - (-16. * time.delta_secs()).exp()) };
                let into = if firered_native_prototype::strength::push_pace(&s.game).is_some() { PUSH_LEAN } else { 0. };
                root.sway = if root.previous.is_none() { into } else { root.sway + (into - root.sway) * (1. - (-12. * time.delta_secs()).exp()) };
                transform.rotation = turned * Quat::from_rotation_x(root.sway);
                // Not drawn while the camera is pushed right up to him (presentation (MIN_BOOM: it never is)).
                p.red_model && !close.0 && !field.warp_hidden() && !s.game.door_hidden && !(away && battle_stage::world_battle())
            }
            Role::FieldMove => {
                let Some(fx) = field.fx.as_ref() else {
                    c.entity(entity).despawn();
                    continue;
                };
                let pose = firered_native_prototype::field_move::pose(fx.frames);
                // Beside RED, to the left of the way he faces, a step ahead; turned to the cell it works on.
                let face = Vec3::new(s.game.facing.0 as f32, 0., s.game.facing.1 as f32);
                let side = Vec3::new(face.z, 0., -face.x);
                let at = s.displayed + side * 0.9 + face * 0.4;
                let target = Vec3::new(fx.target.0 as f32, at.y, fx.target.1 as f32);
                transform.translation = at + Vec3::Y * 0.025;
                transform.rotation = Quat::from_rotation_y((target.x - at.x).atan2(target.z - at.z));
                // FLY: under RED as the bird that carries him, up and away and back down at the landing; the Pokemon's own walking
                // clip plays while it rises (the imported motions hold no flying clip), so its model is what rises.
                if let Some(h) = fx.bird {
                    transform.translation = s.displayed + Vec3::Y * (0.025 + h);
                    transform.rotation = Quat::from_rotation_y(face.x.atan2(face.z));
                    root.action = Some((1, now + 1.));
                }
                transform.scale = Vec3::splat(pose.scale.max(0.001) * catalog.0.get(&root.key).map_or(1., |m| m.scale));
                if pose.attack && !root.attacked && root.ready {
                    root.attacked = true;
                    root.action = Some((3, now + ATTACK_LIMIT_SECS));
                    root.acting = true;
                }
                p.pokemon_models && !away
            }
            Role::Npc(id) => {
                // Every person is drawn where its own movement or a script has it (PA-5: MAP SCENES no
                // longer decides whether people move).
                if id != 0 && !field.actors.map.is_empty() {
                    if let Some((at, facing)) = field.actors.displayed_apart(id) {
                        // A Pokemon FireRed places in the world never reaches into a solid cell (SLOWBRO's tail into Cerulean's house):
                        // it is turned and nudged within its cell by `settle`, standing still on a cell of the map the player is on.
                        let (at, facing) = match thing.filter(|t| t.pokemon).and_then(|t| firered_native_prototype::people_models::table().foot_of_key(&root.key).map(|f| f.map(|v| v * t.size))) {
                            Some(foot) if (at[0] - at[0].round()).abs() < 0.01 && (at[1] - at[1].round()).abs() < 0.01 => {
                                let r = firered_native_prototype::people_models::settle_in(s.world.map(&s.game.map), foot, firered_native_prototype::Cell(at[0].round() as i32, at[1].round() as i32), facing);
                                ([at[0] + r.shift.0, at[1] + r.shift.1], firered_native_prototype::Cell(r.facing.0, r.facing.1))
                            }
                            _ => (at, facing),
                        };
                        let at = thing.map_or(at, |t| [at[0] + t.shift.x, at[1] + t.shift.y]);
                        let over = if thing.is_none() { firered_native_prototype::world_zone::over_at(s.world.map(&s.game.map), at[0], at[1]) } else { 0. };
                        let lift = thing.map_or(0.025, |t| firered_native_prototype::furniture_plan::thing_lift(t.rest));
                        transform.translation = Vec3::new(at[0], person_height(scenery.ground(p.letsgo_scenery, &s.game.map, at[0], at[1]), over, lift) + thing.map_or(0., |t| t.rest), at[1]);
                        // The boat floats: its water line (in the model) is the water's surface, not the sea's bed.
                        if root.key == firered_native_prototype::people_models::BOAT_KEY {
                            let sea = scenery.zones.get(&s.game.map).and_then(|m| firered_native_prototype::world_zone::float_level(m, at[0], at[1]));
                            transform.translation.y = sea.unwrap_or_else(|| scenery.surface(p.letsgo_scenery, &s.game.map, at[0], at[1]));
                        }
                        // A cut tree stands as its layer says (D-1743): off its cell's middle, and turned.
                        let mut posed = 0.;
                        if let Some(laid) = s.world.laid.as_deref().filter(|_| thing.is_some() && root.key.starts_with("kit_cut_tree")) {
                            let ([x, z], turn) = laid.pose(&s.game.map, firered_native_prototype::Cell(at[0].round() as i32, at[1].round() as i32));
                            transform.translation.x += x;
                            transform.translation.z += z;
                            posed = turn;
                        }
                        // A keeper is drawn where her layer says, off her cell's middle; her cell is where she is talked to.
                        if let Some(laid) = s.world.laid.as_deref().filter(|_| thing.is_none()) {
                            let [x, z] = laid.off(&s.game.map, id);
                            transform.translation.x += x;
                            transform.translation.z += z;
                        }
                        // BUG-e08b971d: a person on a chair or a stool sits, where his model has the chair loop (an older import's has none: he stands on it as before).
                        let sits = thing.is_none() && p.character_animation && gltfs.get(&catalog.gltf(&root.key)).is_some_and(|g| g.named_animations.contains_key("Sit"));
                        // (Only while he stands: one who walks over a chair walks over its seat, never through it; review of #1702.)
                        let standing = field.actors.standing(id);
                        // (a made room's floor is the sitter's own: the layer says who sits, and nothing lowers him)
                        let laid_seats = s.world.laid.as_deref().is_some_and(|l| l.sits(&s.game.map, id));
                        let seat = (sits && p.letsgo_scenery && !laid_seats).then(|| seat_for(scenery.stood_at(&s.game.map, at[0], at[1]), standing)).flatten();
                        root.seated = is_seated(seat, sits && laid_seats, standing);
                        transform.translation.y -= seat.unwrap_or(0.);
                        // (one the layer seats is kept on his seat, facing as it does; without the chair loop he stands beside it; a Pokemon
                        // has no such loop and stands on its seat, as FireRed draws it there)
                        let mut seat_way = None;
                        if thing.map_or(true, |t| t.pokemon) && laid_seats && standing {
                            let map = s.world.map(&s.game.map);
                            let way = map.npcs.iter().find(|n| n.local_id == id).map_or((0, 1), |n| faced(&n.movement));
                            match seating(thing.is_some(), sits) {
                                Seating::OnTop => transform.translation.y += drawn_seat(&scenery, s.world.laid.as_deref(), &s.game.map, id, at).map_or(0., |s| s.top),
                                Seating::Sit => {
                                    let seat = drawn_seat(&scenery, s.world.laid.as_deref(), &s.game.map, id, at);
                                    // (no drawn seat within reach: he stands)
                                    if seat.is_none() && scenery.zone_folder.is_some() {
                                        root.seated = false;
                                    } else {
                                        transform.translation.y += sit_lift(seat.map(|s| s.top), catalog.0.get(&root.key).map_or(0., |m| m.sit_waist_m));
                                    }
                                    // (his back to the chair's back; a seat without one: as FireRed has him)
                                    seat_way = Some(seat.and_then(|s| s.front).unwrap_or(way));
                                    // (and by what his own loop holds the waist aside, BUG-5e1a7c80)
                                    if root.seated {
                                        let aside = catalog.0.get(&root.key).map_or([0.; 2], |m| m.sit_waist_aside_m);
                                        let (east, south) = hips_off(aside, seat_way.unwrap_or(way));
                                        transform.translation.x += east;
                                        transform.translation.z += south;
                                    }
                                    // (and over its seat, not beside it in the cell)
                                    let off = s.world.laid.as_deref().map_or([0.; 2], |l| l.off(&s.game.map, id));
                                    let (east, south) = onto_seat(off, seat.and_then(|s| s.middle));
                                    transform.translation.x += east;
                                    transform.translation.z += south;
                                }
                                // (not before his model is read: till then nobody knows what motions it has)
                                Seating::Beside if gltfs.get(&catalog.gltf(&root.key)).is_some() => {
                                    let cell = (at[0].round() as i32, at[1].round() as i32);
                                    let (x, z) = beside(way, |x, z| map.walkable(firered_native_prototype::Cell(cell.0 + x, cell.1 + z)));
                                    transform.translation.x += x as f32;
                                    transform.translation.z += z as f32;
                                }
                                Seating::Beside => {}
                            }
                        }
                        // C36: a person whose cell is water swims: sunk to the water line (his chest), rocking a little on the swell.
                        // A swimmer or tuber treads water upright (swim::stance): the same depth, rising, falling and swaying.
                        let mut treading = None;
                        if thing.is_none() {
                            let cell = firered_native_prototype::Cell(at[0].round() as i32, at[1].round() as i32);
                            if let Some(depth) = firered_native_prototype::swim::sink(s.world.map(&s.game.map), cell, catalog.height(&root.key)) {
                                let surface = scenery.surface(p.letsgo_scenery, &s.game.map, at[0], at[1]);
                                if firered_native_prototype::swim::pose(&root.key, true) == firered_native_prototype::swim::Pose::Tread {
                                    let stance = firered_native_prototype::swim::stance(surface, catalog.height(&root.key), now, f32::from(id));
                                    transform.translation.y = stance.y;
                                    root.water_y = surface;
                                    // In the lent clip he is set by its waist; while he talks he stands as before. (One just drawn is
                                    // there at once.)
                                    let waist = catalog.0.get(&root.key).map_or(0., |m| m.float_waist_m);
                                    // A tuber sits higher, in his ring, and never floats: known by FireRed's picture, not by the swimmer's model he wears.
                                    root.tube = field.actors.actors.iter().find(|a| a.object.local_id == id).and_then(|a| firered_native_prototype::swim::tube_of(&a.object.graphics));
                                    let waist = if root.tube.is_some() { 0. } else { waist };
                                    let floats = waist > 0. && p.character_animation && talking != Some(id);
                                    root.floating = if root.previous.is_none() { f32::from(u8::from(floats)) } else { firered_native_prototype::swim::blend(root.floating, floats, time.delta_secs()) };
                                    transform.translation.y = firered_native_prototype::swim::float_y(stance.y, catalog.height(&root.key), waist, root.floating);
                                    if root.tube.is_some() {
                                        transform.translation.y += catalog.height(&root.key).max(0.5) * (firered_native_prototype::swim::SINK - firered_native_prototype::swim::TUBE_SINK);
                                    }
                                    treading = Some(stance.roll);
                                } else {
                                    transform.translation.y = surface - depth + firered_native_prototype::swim::bob(now, f32::from(id));
                                }
                            }
                        }
                        let facing = seat_way.map_or(facing, |(x, z)| firered_native_prototype::Cell(x, z));
                        // One who lies asleep never turns to the player (people_models::lies_asleep): as FireRed's map places it, facing down.
                        let facing = if root.asleep { firered_native_prototype::Cell(0, 1) } else { facing };
                        let facing = if root.key == firered_native_prototype::people_models::BOAT_KEY {
                            let (x, z) = firered_native_prototype::people_models::boat_heading((facing.0, facing.1));
                            firered_native_prototype::Cell(x, z)
                        } else {
                            facing
                        };
                        // A turn where FireRed snaps (PA-5), over about the player's own turning time.
                        let goal = Quat::from_rotation_y((facing.0 as f32).atan2(facing.1 as f32) + posed);
                        // Last frame's lean of a wave is taken off before the turn is blended, so it does not pile up.
                        let leaned = unlean(field.actors.wave_pose(id, now - time.delta_secs()).roll, root.sway, if root.gliding { firered_native_prototype::swim::LEAN } else { 0. });
                        transform.rotation = if root.previous.is_none() { goal }
                            else { (transform.rotation * leaned).slerp(goal, 1. - (-16. * time.delta_secs()).exp()) };
                        root.swimming = treading.is_some();
                        if !root.swimming {
                            root.tube = None;
                        }
                        root.sway = treading.unwrap_or(0.);
                        root.gliding = root.swimming && field.actors.moving(id);
                        if root.gliding {
                            // (leant about the water line, so that the chest stays where it was)
                            let (height, waist) = (catalog.height(&root.key), catalog.0.get(&root.key).map_or(0., |m| m.float_waist_m));
                            // (where the water lies over his feet: standing, or set by the waist in the treading clip)
                            let line = if root.tube.is_some() { height * firered_native_prototype::swim::TUBE_SINK }
                                else { -firered_native_prototype::swim::float_y(-height * firered_native_prototype::swim::SINK, height, waist, root.floating) };
                            let lean = firered_native_prototype::swim::LEAN;
                            let phi = (facing.0 as f32).atan2(facing.1 as f32);
                            transform.translation.x -= line * lean.sin() * phi.sin();
                            transform.translation.z -= line * lean.sin() * phi.cos();
                            transform.translation.y += line * (1. - lean.cos());
                            transform.rotation *= Quat::from_rotation_x(lean);
                        }
                        transform.rotation *= Quat::from_rotation_z(root.sway);
                        // A person who wants a rematch waves (the VS SEEKER's, vs_seeker.rs pose): lifted and leaning as his kind of wave goes.
                        let wave = field.actors.wave_pose(id, now);
                        transform.translation.y += wave.lift;
                        // A hop in place (MOVEMENT_ACTION_JUMP_IN_PLACE_*): FireRed's high jump table (actors::hop_lift).
                        transform.translation.y += field.actors.hop_of(id);
                        transform.rotation *= Quat::from_rotation_z(wave.roll);
                    } else {
                        *visibility = Visibility::Hidden;
                        root.previous = None;
                        root.motion = 0;
                        root.mover = Default::default();
                        continue;
                    }
                }
                let mut shown = match thing {
                    Some(t) if t.pokemon => p.pokemon_models,
                    Some(_) => true,
                    None => p.trainer_models,
                };
                // A battle on the world draws the foe's person as its own (the stage's person stands where the strip puts it): the one
                // the field draws is not drawn twice.
                shown &= !(away && battle_stage::world_battle() && battle.trainer_graphics.is_some() && field.selected_person() == id);
                // The person who walked up to the player is the foe of the battle: his field model is not drawn beside the stage's, whichever
                // object the script was about (C9: his shoes showed at the camera). Another person of his kind standing close to the player
                // is the one: a person of the foe's own model within three cells of the player (`foe_is_here`).
                shown &= !(away && battle_stage::world_battle() && foe_is_here(foe_trainer, &root.key, transform.translation, s.displayed));
                // A tree being cut (MOVEMENT_ACTION_CUT_TREE): it splits and falls over the animation's frames, then blinks away.
                if let Some(f) = field.actors.cut_frames(id) {
                    let split = (f as f32 / firered_native_prototype::actors::CUT_TREE_ANIMATION as f32).min(1.);
                    let base = catalog.0.get(&root.key).map_or(1., |m| m.scale);
                    transform.scale = Vec3::new(base * (1. - 0.4 * split), base * (1. - 0.6 * split), base * (1. - 0.4 * split));
                    shown &= f < firered_native_prototype::actors::CUT_TREE_ANIMATION || f % 2 == 0;
                }
                // A boulder sinking into a hole (HandleBoulderFallThroughHole, which FireRed does as a plain removal): it shrinks into the
                // hole over the fall's frames, narrowing a little faster than it sinks.
                if let Some(p) = field.actors.fall_progress(id) {
                    let base = catalog.0.get(&root.key).map_or(1., |m| m.scale);
                    transform.scale = Vec3::new(base * (1. - 0.9 * p), base * (1. - 0.7 * p), base * (1. - 0.9 * p));
                }
                shown
            }
            Role::Wild(id) => {
                let Some((at, r)) = roamers.drawn(id) else {
                    c.entity(entity).despawn();
                    continue;
                };
                // A kind with no walking clip hops from tile to tile on its idle animation.
                let hop = if r.moving() && matches!(r.movement, firered_native_prototype::roam::Movement::Hop(_)) {
                    (r.progress.clamp(0., 1.) * std::f32::consts::PI).sin() * 0.18
                } else {
                    0.
                };
                transform.translation = Vec3::new(at[0], 0.025 + hop + scenery.ground(p.letsgo_scenery, &s.game.map, at[0], at[1]), at[1]);
                let goal = Quat::from_rotation_y((r.facing.0 as f32).atan2(r.facing.1 as f32));
                transform.rotation = transform.rotation.slerp(goal, 1. - (-12. * time.delta_secs()).exp());
                // SZ-3: larger or smaller by its height scalar (average: exactly X57's size).
                let shown = roamers.shown(id);
                // ... at its model's own drawn size (a Brilliant Diamond model's `scale`, BD-23; 1 for Let's Go's, made at their size).
                let own = catalog.0.get(&root.key).map_or(1., |m| m.scale);
                transform.scale = Vec3::splat((r.scale() * shown).max(0.001) * firered_native_prototype::size::factor(roamers.size_of(id)) * own);
                p.pokemon_models && shown >= 0.02
            }
            Role::Follower => {
                // Where the trail of the player's way has it, turned the way it walks; a kind that hops (no walking clip) lifts at the
                // middle of each tile, as the wandering ones do. Not drawn while put away (the table in follower.rs), in a battle or
                // when the Pokemon models are off.
                root.asleep = follow.asleep;
                let drawn = follow.drawn.filter(|_| follow.key.as_deref() == Some(root.key.as_str()));
                let Some(d) = drawn else {
                    *visibility = Visibility::Hidden;
                    root.previous = None;
                    root.motion = 0;
                    root.mover = Default::default();
                    continue;
                };
                // a hop covers as many tiles at this pace as keeps the hops no more than CYCLES_MAX a second, whatever makes the kind hop
                let tiles = catalog.hop_tiles_at(&root.key, follow.pace.map(|v| v * seen_speed));
                let hops = tiles.is_some() || !matches!(catalog.movement(&root.key), Some(firered_native_prototype::roam::Movement::Walk(_)) | None);
                let tiles = tiles.unwrap_or_else(|| firered_native_prototype::gait::hop_tiles(follow.pace.unwrap_or(0.) * seen_speed));
                // (a kind that hops at the run alone comes down when he slows: a hop left off is brought down, never dropped in one frame)
                let hop = root.hop.advance(hops && d.moving, d.gone, tiles, time.delta_secs() * game_speed);
                transform.translation = Vec3::new(d.at[0], 0.025 + hop + d.lift + scenery.ground(p.letsgo_scenery, &s.game.map, d.at[0], d.at[1]), d.at[1]);
                let goal = Quat::from_rotation_y(d.face[0].atan2(d.face[1]));
                transform.rotation = if root.previous.is_none() { goal } else { transform.rotation.slerp(goal, 1. - (-12. * time.delta_secs()).exp()) };

                transform.scale = Vec3::splat(catalog.0.get(&root.key).map_or(1., |m| m.scale) * d.pop);
                // D-589: the follower is the one doing the move: the same model steps up beside him, works on the cell and goes back to
                // following, no second model (the scene's own is not spawned for it).
                match field.fx.as_ref().filter(|fx| follow.slot == Some(fx.slot) && !battle.active) {
                    Some(fx) => {
                        let pose = firered_native_prototype::field_move::pose(fx.frames);
                        let face = Vec3::new(s.game.facing.0 as f32, 0., s.game.facing.1 as f32);
                        let side = Vec3::new(face.z, 0., -face.x);
                        let at = s.displayed + side * 0.9 + face * 0.4;
                        let target = Vec3::new(fx.target.0 as f32, at.y, fx.target.1 as f32);
                        transform.translation = at + Vec3::Y * 0.025;
                        transform.rotation = Quat::from_rotation_y((target.x - at.x).atan2(target.z - at.z));
                        if let Some(h) = fx.bird {
                            transform.translation = s.displayed + Vec3::Y * (0.025 + h);
                            transform.rotation = Quat::from_rotation_y(face.x.atan2(face.z));
                            root.action = Some((1, now + 1.));
                        }
                        transform.scale = Vec3::splat(pose.scale.max(0.001) * catalog.0.get(&root.key).map_or(1., |m| m.scale));
                        if pose.attack && !root.attacked && root.ready {
                            root.attacked = true;
                            root.action = Some((3, now + ATTACK_LIMIT_SECS));
                            root.acting = true;
                        }
                    }
                    None => root.attacked = false,
                }
                true
            }
            Role::Battle(i) => {
                // The Pokemon the director shows on this side (a switch changes it where the ball opens, not before), by
                // its kind, never the name shown: a nicknamed Pokémon (SKY) has its kind's model.
                // (A double battle's second pair is gone with it: a single battle after it has two battlers.)
                if i >= battle.battle.mons.len() {
                    c.entity(entity).despawn();
                    continue;
                }
                let key = director.player.kind_on(i, directed, &battle.battle);
                if root.key != key {
                    c.entity(entity).despawn();
                    continue;
                }
                previews[i] = true;
                root.asleep = firered_native_prototype::sleep_look::asleep(director.player.box_of(i).filter(|_| directed).map_or(battle.battle.mons[i].status, |b| b.status));
                root.in_light = director.player.inside[i] > 0. || director.player.look.as_ref().is_some_and(|l| l.side == i && l.move_id.starts_with("ee"));
                match &ask {
                    Some(battle_director::Act::Attack { side, class, at_self, move_id }) if *side == i => {
                        // The clip by the move's class (WS-3): physical, special, a status move on itself or at the other
                        // side special; a pack without one falls back (attach_clips).
                        let class_clip = match class {
                            AttackClass::Physical => 3,
                            AttackClass::Special | AttackClass::Status => 6,
                        };
                        // A made move that names the user's clip by its slot has that one.
                        // Else the one the user's own row gives for its attack step's number (`asked_motion`).
                        let made = firered_native_prototype::made_move::plays(move_id, false);
                        let slot = made.and_then(|m| m.slot_clip(0, 0).map(|(_, clip)| clip));
                        let numbered = made.filter(|_| slot.is_none()).and_then(|m| m.attack_number()).map(|n| asked_motion(n, catalog.0.get(&root.key).map_or(&[][..], |m| m.motions.as_slice())));
                        root.asked_clip = numbered.and_then(|(_, name)| name.map(str::to_owned));
                        let clip = slot.or(numbered.map(|(clip, _)| clip)).unwrap_or_else(|| attack_clip(move_id, class_clip));
                        let _ = at_self;
                        // Its whole clip: it ends by itself (`finished` below), or at this limit.
                        root.action = Some((clip, now + ATTACK_LIMIT_SECS));
                        root.acting = true;
                    }
                    Some(battle_director::Act::Clip { side, clip }) if *side == i => {
                        root.asked_clip = None;
                        root.action = Some((*clip, now + ATTACK_LIMIT_SECS));
                        root.acting = true;
                    }
                    // The battle's own blink comes with every hit; a made move's own hurt clip stands in for ours.
                    Some(battle_director::Act::Hit { side }) if *side == i => {
                        struck(&mut root, director.player.made_hurt[i], now);
                    }
                    Some(battle_director::Act::Faint { side }) if *side == i => {
                        root.action = Some((5, f32::MAX));
                        root.acting = true;
                    }
                    _ => {}
                }
                // A made move's own clips, each as its step comes (made_move.rs).
                let (count, asked) = director.player.made_clip[i];
                if directed && count != root.clip_seen {
                    root.clip_seen = count;
                    if asked == made_move::Asked::Special { root.asked_clip = None; }
                    (root.action, root.acting) = asked_action(asked, now, root.action, root.acting);
                }
                let landing = directed && director.player.landing[i];
                if !landing {
                    root.landed = false;
                } else if !root.landed && root.ready {
                    root.landed = true;
                    root.action = Some((LAND, now + ATTACK_LIMIT_SECS));
                    root.acting = true;
                }
                let (run, secs) = director.player.made_run[i];
                if directed && run != root.run_seen {
                    root.run_seen = run;
                    root.action = Some((2, now + secs));
                    root.acting = false;
                }
                if directed && director.player.gone[i] && !root.acting {
                    root.action = None;
                }
                // The follower walking in to its place at a battle's start: its walking clip plays (no ball).
                if let Some(clip) = slide_clip(director.player.walking[i], director.player.running[i]).filter(|_| directed && !root.acting) {
                    root.action = Some((clip, now + 0.2));
                }
                // A new Pokemon on this side stands up again; a fallen one holds its fall until it goes (BUG-5e1a7c01).
                if stands_up_again(root.action, root.acting, director.player.gone[i], director.player.down[i]) {
                    root.action = None;
                }
                acting |= root.acting;
                if stage {
                    // On the stage: real clips only, facing the other side.
                    let pose = if directed { director.player.mon_pose[i] } else { firered_native_prototype::move_tasks::Pose::REST };
                    transform.translation = layout.battler(i) + if directed { director.player.body[i] + director.player.slide[i] + layout.frame.dir(Vec3::Z * director.player.lunge[i] + director.player.enter[i]) } else { Vec3::ZERO } + Vec3::from(pose.offset);
                    // The target's answer to a hit (MO-8): its turn and lean on top of the screen tasks' own.
                    let answer = if directed { director.player.answer[i] } else { firered_native_prototype::move_tasks::Pose::REST };
                    transform.rotation = battle_stage::facing(i) * Quat::from_rotation_y(pose.yaw + answer.yaw) * Quat::from_rotation_z(pose.roll + answer.roll) * Quat::from_rotation_x(root.lean);
                    // Inside the ball during a catch (W3), it shrinks away.
                    let inside = if directed { director.player.inside[i] } else { 0. };
                    let gone: f32 = if directed && director.player.gone[i] { 0. } else { 1. };
                    // Pinched narrow while the SILPH SCOPE's transform runs (battle_director Beat::Unveil).
                    let width = if directed { (1. - director.player.squeezed[i]).max(0.02) } else { 1. };
                    // SZ-3: its height scalar's factor (average: 1), the wild foe's as the spawner made it.
                    let size = firered_native_prototype::size::factor(battle.battle.mons[i].size);
                    // and its model's own drawn size (a Brilliant Diamond model's `scale`, BD-23; 1 for Let's Go's).
                    let own = catalog.0.get(&root.key).map_or(1., |m| m.scale);
                    transform.scale = Vec3::splat(grow(&mut root, time.elapsed_secs()) * (1. - inside).max(0.001) * gone.max(0.001) * size * own) * Vec3::new(width, 1., 1.) * Vec3::from(pose.scale) * Vec3::from(answer.scale);
                } else {
                    // Flat panel previews: a small planted idle sway.
                    let phase = if p.character_animation && !p.menu { time.elapsed_secs() } else { 0. };
                    transform.translation = preview_origin(i);
                    transform.rotation = Quat::from_rotation_y(-0.25 + (phase * 1.8).sin() * 0.025);
                    transform.scale = Vec3::new(1., 1. + (phase * 2.).sin() * 0.006, 1.) * catalog.0.get(&root.key).map_or(1., |m| m.scale);
                }
                battle.active && p.pokemon_models && !(directed && director.player.gone[i] && !root.acting) && !(directed && director.player.mon_pose[i].visible < 0.5) && !(directed && director.player.away_unseen(i))
            }
            // The look report places and turns it itself; warming and probe draws stay where they were put.
            Role::Sheet | Role::SheetField | Role::Warm | Role::Shown | Role::Portrait(_) | Role::Mount => true,
            Role::Onlooker(id) => {
                let Some((_, _, at, facing)) = watching.iter().find(|w| w.0 == id && w.1 == root.key) else {
                    c.entity(entity).despawn();
                    continue;
                };
                watched.push(id);
                (transform.translation, transform.rotation) = (*at, *facing);
                onlooker_shown(battle.active, director.player.view, battle.film)
            }
            Role::Seated(i) => {
                let seat = s.world.laid.as_deref().and_then(|l| l.audience(&s.game.map).nth(i));
                // (another map's list: this one goes, and the list's own is made below)
                let Some(seat) = seat.filter(|seat| seat_key(&seat.model, catalog.0.keys().map(String::as_str)) == Some(root.key.as_str())) else {
                    c.entity(entity).despawn();
                    continue;
                };
                transform.translation = Vec3::from(firered_native_prototype::world_zone::placed(seat.at));
                let facing = seat.facing.map_or(firered_native_prototype::SOUTH, firered_native_prototype::world_zone::Side::step);
                transform.rotation = Quat::from_rotation_y((facing.0 as f32).atan2(facing.1 as f32));
                p.trainer_models
            }
            Role::Trainer(side) => {
                // RED stands behind the player's Pokemon; the person the battle is with behind the foe's, from the battle's
                // opening to its end (a wild battle has none: no key); a double's second foe person behind the foe's right one.
                let wanted = match side {
                    0 => own_trainer,
                    1 => foe_trainer.filter(|_| p.trainer_models),
                    _ => foe_trainer2.filter(|_| p.trainer_models && battle.battle.double),
                };
                if !(battle.active && stage) || wanted != Some(root.key.as_str()) {
                    c.entity(entity).despawn();
                    continue;
                }
                trainers[side] = true;
                transform.translation = layout.person(side);
                transform.rotation = battle_stage::person_facing(side);
                if directed {
                    // Each send-out is a throw: the Throw clip plays once (a model without one stands as it is). The
                    // foe's trainer slumps when its defeat line is reached.
                    let serial = director.player.throw_serial[side];
                    if serial != root.throw_seen {
                        if director.player.throw_t[side].is_none() {
                            // That send-out is over: there is nothing left to throw.
                            root.throw_seen = serial;
                        } else if root.ready {
                            // Seen once it has really started on a model that is there (one still loading throws when it
                            // is, posed at the send-out's own moment).
                            root.throw_seen = serial;
                            if catalog.throw_release(&root.key).is_some() {
                                root.action = Some((THROW, f32::MAX));
                            }
                        }
                    }
                    // The foe's trainer stands in its pose from the wipe until its throw begins (the throw sets its own clip).
                    if side >= 1 {
                        let posing = director.player.pose;
                        if posing && root.action.is_none() {
                            root.action = Some((POSE, f32::MAX));
                        } else if !posing && matches!(root.action, Some((POSE, _))) {
                            root.action = None;
                        }
                    }
                    if side >= 1 && director.player.beaten && !root.beaten_shown {
                        root.beaten_shown = true;
                        root.action = Some((LOSE_START, f32::MAX));
                    }
                }
                // Every person of a battle stays in view for all of it, RED too (D-1051, Let's Go): the main view frames him (battle_stage::main_subjects).
                true
            }
        };
        // (a person made ahead of a border stays hidden until the crossing: `presentation::AheadPerson`)
        *visibility = body_visibility(&root, enabled && on_the_stage(&root.role, move_stage.as_ref().is_some_and(|m| m.0)), held.contains(entity));
        let distance = root.previous.map_or(0., |at| {
            let delta = transform.translation - at;
            Vec2::new(delta.x, delta.z).length()
        });
        root.previous = Some(transform.translation);
        // One clip for one movement (BL-3183, gait.rs): whether the model is going by the game's own movement, and the
        // pace of that movement (FireRed's step, the player's own state, a roaming Pokemon's speed), never a speed
        // measured from the drawn position.
        let walking = distance > 0.00001 && distance <= 0.5;
        let (going, pace) = match root.role {
            Role::Player => {
                let grid = s.game.motion.as_ref().filter(|m| m.from != m.to).map(|m| firered_native_prototype::gait::step_pace(
                    ((m.to.0 - m.from.0) as f32).hypot((m.to.1 - m.from.1) as f32), u16::from(m.duration)));
                // Pushing (STRENGTH): he walks in place for as long as the thing walks, as FireRed has him (BUG-5e1a7c71).
                let push = firered_native_prototype::strength::push_pace(&s.game);
                if push.is_some() {
                    (true, push)
                } else if s.free_active && !s.game.script_locked {
                    (s.free.moving, grid.or(Some(s.free.pace)))
                } else if grid.is_some() {
                    (true, grid)
                } else {
                    (s.game.script_locked && walking, field.actors.player_pace())
                }
            }
            Role::Npc(id) => (walking, field.actors.pace(id)),
            Role::FieldMove => (false, None),
            Role::Wild(id) => match roamers.state.get(id) {
                Some(r) if r.moving() => match r.movement {
                    firered_native_prototype::roam::Movement::Walk(v) => (true, Some(v)),
                    _ => (false, None),
                },
                _ => (false, None),
            },
            // Its walking clip plays while the trail moves, at the player's own pace; a kind with no walking clip hops on its idle.
            Role::Follower => match catalog.movement(&root.key) {
                Some(firered_native_prototype::roam::Movement::Walk(_)) | None if catalog.hop_tiles_at(&root.key, follow.pace.map(|v| v * seen_speed)).is_none() => (follow.drawn.is_some_and(|d| d.moving), follow.pace),
                // a kind that hops (no walking clip, or feet that cannot keep the pace: `hop_over`) stands on its idle clip and lifts
                _ => (false, None),
            },
            Role::Battle(_) | Role::Trainer(_) | Role::Onlooker(_) | Role::Sheet | Role::SheetField | Role::Warm | Role::Shown | Role::Portrait(_) | Role::Mount | Role::Seated(_) => (false, None),
        };
        let moving = going && enabled && p.character_animation && !still && !held_by_battle(root.role, battle.active);
        let mut mover = std::mem::take(&mut root.mover);
        match catalog.0.get(&root.key) {
            Some(m) => mover.advance_legs(time.delta_secs() * game_speed, moving, pace, &m.legs, seen_speed),
            None => mover.advance_legs(time.delta_secs() * game_speed, moving, pace, &Default::default(), seen_speed),
        };
        // a bound's longer flight carries the body higher than the clip does (gait::Bound)
        transform.translation.y += mover.lift;
        root.motion = mover.clip;
        root.rate = mover.rate;
        root.mover = mover;
        // Riding (R6): RED plays his rider motion for the mount, raised to sit on it (the mount follows him, ride_mount).
        if matches!(root.role, Role::Player) {
            match firered_native_prototype::riding::rider_shown(true, away).then(|| catalog.carrier(&s.game)).flatten() {
                Some((species, r)) => {
                    let (lift, native) = (catalog.lift_of(r.lift, &root.key), r.speed);
                    let walking = root.motion != 0;
                    root.ride = Some((format!("Ride{:04}{}", species, if walking { "Walk" } else { "Idle" }), None));
                    root.ride_rate = if walking { (pace.map_or(1., |v| v * game_speed) / native.max(0.1)).clamp(0.3, 4.) } else { 1. };
                    root.rider_lift = lift;
                    // FL-1, FL-7: a flyer ridden flies a metre up, and higher in the sky (flight.rs).
                    transform.translation.y += lift + firered_native_prototype::flight::lift_m(&s.game);
                }
                None => {
                    root.ride = None;
                    root.rider_lift = 0.;
                }
            }
        }
        // Nobody walks in the water: a swimmer on his way keeps his idle, a little faster (below).
        root.motion = waded(root.motion, root.swimming);
        // A person standing while their line prints plays their talking move (a pack with none stands, attach_clips).
        // (Only a person: a thing or a Pokemon placed as an object never gestures, whatever clips its model has.)
        if matches!(root.role, Role::Npc(id) if talking == Some(id)) && thing.is_none() && root.motion == 0 && enabled && p.character_animation && !still && !battle.active {
            root.motion = TALK;
        }
        // A person on a seat sits (and stays sitting while he talks: the talking move is made standing). One in the stands always does;
        // a model with no chair loop stands in its idle (attach_clips).
        if matches!(root.role, Role::Seated(_)) || root.seated && (root.motion == 0 || root.motion == TALK) {
            root.motion = SIT;
        }
        // A person bows (the Bow clip, once) for each bow a script's movement made them take: the action 0x5b of FireRed's movement
        // scripts, for anyone, not the nurse alone. The nurse's own Movement_Bow is also counted when no actors are loaded.
        if let Role::Npc(id) = root.role {
            let total = field.actors.bows_of(id);
            if total > root.bows_seen {
                root.bows_seen = total;
                if thing.is_none() && enabled && p.character_animation && !still && !battle.active {
                    root.action = Some((BOW, time.elapsed_secs() + f32::from(firered_native_prototype::actors::BOW_FRAMES) / (60. * game_speed.max(0.01))));
                }
            }
        }
        if let Some((clip, until)) = root.action {
            if time.elapsed_secs() < until && p.character_animation { root.motion = clip; } else { root.action = None; root.acting = false; root.asked_clip = None; }
        }
        if matches!(root.role, Role::Player) && p.character_animation && !p.menu {
            if let Some(motion) = preview.0 { root.motion = motion; }
        }
    }
    // A field move's scene (field_move.rs): its Pokemon's model comes in when the scene starts and goes when it is over.
    if let Some(fx) = field.fx.as_ref().filter(|fx| p.pokemon_models && !battle.active && (follow.slot != Some(fx.slot) || follow.drawn.is_none())) {
        if !roots.iter().any(|(_, r, _, _, _)| matches!(r.role, Role::FieldMove)) {
            if let Some(key) = catalog.kind_of_dex(fx.species) {
                spawn(&mut c, &catalog, &key, Role::FieldMove, s.displayed);
            }
        }
    }
    for (i, seat) in s.world.laid.as_deref().into_iter().flat_map(|l| l.audience(&s.game.map)).enumerate() {
        if !roots.iter().any(|(_, r, _, _, _)| matches!(r.role, Role::Seated(n) if n == i)) {
            if let Some(key) = seat_key(&seat.model, catalog.0.keys().map(String::as_str)) {
                spawn(&mut c, &catalog, key, Role::Seated(i), Vec3::ZERO);
            }
        }
    }
    if let Some(key) = own_trainer.filter(|k| battle.active && stage && !trainers[0] && catalog.0.contains_key(*k)) {
        spawn(&mut c, &catalog, key, Role::Trainer(0), layout.person(0));
    }
    if let Some(key) = foe_trainer.filter(|_| battle.active && stage && p.trainer_models && !trainers[1]) {
        spawn(&mut c, &catalog, key, Role::Trainer(1), layout.person(1));
    }
    if let Some(key) = foe_trainer2.filter(|_| battle.active && stage && p.trainer_models && battle.battle.double && !trainers[2]) {
        spawn(&mut c, &catalog, key, Role::Trainer(2), layout.person(2));
    }
    for (id, key, at, _) in watching.iter().filter(|w| !watched.contains(&w.0) && catalog.0.contains_key(&w.1)) {
        spawn(&mut c, &catalog, key, Role::Onlooker(*id), *at);
    }
    if battle.active && p.pokemon_models {
        for (i, present) in previews.into_iter().enumerate().take(battle.battle.mons.len()) {
            let key = director.player.kind_on(i, directed, &battle.battle);
            if !present && catalog.0.contains_key(&key) {
                spawn(&mut c, &catalog, &key, Role::Battle(i), preview_origin(i));
            }
        }
    }
    // The director's beat waits while a clip it asked for is still playing.
    if directed {
        director.player.acting = acting;
    }
    let mut finished = Vec::new();
    let mut moods_over = Vec::new();
    for (mut player, mut transitions, mut playback) in &mut playback {
        let Ok((_, root, _, _, _)) = roots.get(playback.owner) else { continue };
        // The ride sheet's motion (R5): a named riding clip, held at a moment or playing, instead of the usual clips.
        if let Some((name, at)) = root.ride.clone() {
            if let Some(&(_, node)) = playback.named.iter().find(|(n, _)| *n == name) {
                if playback.riding.as_deref() != Some(name.as_str()) {
                    transitions.play(&mut player, node, Duration::ZERO).repeat();
                    playback.riding = Some(name);
                }
                if let Some(t) = at {
                    if let Some(active) = player.animation_mut(node) { active.seek_to(t); }
                    player.pause_all();
                } else {
                    // Riding in the field: at the pace of the move, and still where the world stands still.
                    if let Some(active) = player.animation_mut(node) { active.set_speed(root.ride_rate); }
                    if !p.character_animation || still || held_by_battle(root.role, battle.active) {
                        player.pause_all();
                    } else {
                        player.resume_all();
                    }
                }
            }
            continue;
        }
        // A follower's mood (a named clip too), once; when it is over the usual clip comes back as off a mount.
        if let Some(asked) = root.mood {
            let riding = playback.riding.clone();
            let done = riding.as_ref().and_then(|r| playback.named.iter().find(|(n, _)| n == r)).is_some_and(|&(_, node)| player.animation(node).is_some_and(|a| a.is_finished()));
            let free = root.motion == 0 && !battle.active && p.character_animation && !still;
            match mood_step(asked, &playback.named, riding.as_deref(), done, free) {
                Mood::Start(name, node) => {
                    transitions.play(&mut player, node, Duration::from_millis(140));
                    playback.riding = Some(name);
                    player.resume_all();
                    continue;
                }
                Mood::Play => {
                    player.resume_all();
                    continue;
                }
                Mood::Over => moods_over.push(playback.owner),
            }
        }
        // Off the mount: the usual clip is played again even when it is the one that was current before he got on (the bicycle row,
        // 12-08 v0.18.6 install copy: RED stayed crouched on foot, the riding motion still playing, because Idle "had not changed").
        // The riding motion is stopped here, not left to the transition: AnimationTransitions::play fades out only an old clip that is not
        // paused (bevy_animation 0.17.3 transition.rs:78-100), and a world standing still (a menu, a line) pauses every clip, so a ride
        // clip paused when he got off would play on under Idle forever.
        let got_off = playback.riding.take().is_some();
        if got_off {
            for (_, node) in &playback.named {
                player.stop(*node);
            }
        }
        // The clip a move asked by name stands in its class clip's place; every other attack has the model's own.
        let asked = root.asked_clip.as_ref().filter(|_| matches!(root.motion, 3 | 6)).and_then(|n| playback.named.iter().find(|(m, _)| m == n)).map(|&(_, node)| node);
        let home = playback.home;
        playback.clips[3] = asked.filter(|_| root.motion == 3).unwrap_or(home[0]);
        playback.clips[6] = asked.filter(|_| root.motion == 6).unwrap_or(home[1]);
        // An attack clip that has played to its end hands back to the idle.
        let over = || player.animation(playback.clips[playback.current]).is_some_and(|a| a.is_finished());
        if root.acting && (matches!(playback.current, 3..=6) || playback.current == LAND) && root.motion == playback.current && over() {
            finished.push(playback.owner);
        }
        // A trainer's throw and the start of its defeat play once; the throw is posed at the director's own moment of the
        // send-out while it plays, so the hand and the ball agree at any speed, and plays on by itself after it.
        if matches!(playback.current, THROW | LOSE_START | BOW) && root.motion == playback.current && over() {
            finished.push(playback.owner);
        }
        // A pack with no landing has its Idle in that place: nothing to wait for.
        if root.motion == LAND && playback.clips[LAND] == playback.clips[0] {
            finished.push(playback.owner);
        }
        // A pack with no talking move has its Idle in that place: it keeps standing.
        let want = if root.motion == TALK && playback.clips[TALK] == playback.clips[0] { 0 } else { root.motion };
        let resting = rests(root.asleep, want, root.role);
        let want = if resting { sleep_motion(|m| playback.clips[m] != playback.clips[0]) } else { want };
        // A treading person neither stands nor strides where his model has the treading clip.
        let want = swim_motion(want, root.swimming && matches!(root.role, Role::Npc(_)), playback.clips[FLOAT] != playback.clips[0] && root.tube.is_none());
        if want != playback.current || got_off {
            // From standing into a walk over about 0.12 s, back to standing over about 0.15 s (BL-3183); the walk starts at
            // a moment a foot has just been planted.
            let field_clips = playback.current < 3 && want < 3;
            let duration = if !p.character_animation { Duration::ZERO }
                else if field_clips && want == 0 { Duration::from_millis(150) }
                else if field_clips { Duration::from_millis(120) }
                else if want == FLOAT || playback.current == FLOAT { Duration::from_secs_f32(firered_native_prototype::swim::BLEND_SECS) }
                else { Duration::from_millis(140) };
            let active = transitions.play(&mut player, playback.clips[want], duration);
            if want < 3 || want == LOSE || want == POSE || want == TALK || want == SLEEP || want == SIT || want == FLOAT { active.repeat(); }
            if (1..=2).contains(&want) && root.action.is_none() {
                active.seek_to(catalog.0.get(&root.key).map_or(0., |m| m.plant[want]));
                playback.phase = catalog.0.get(&root.key).and_then(|m| m.warp[want].as_ref().map(|w| w.phase_of(m.plant[want] / w.dur))).unwrap_or(0.);
            }
            playback.current = want;
            eprintln!("[slice-model] {} {}", root.key, MOTIONS[want]);
        }
        // The rate of a walk or run is the movement's pace over the clip's stride speed (gait.rs), so a planted foot stands.
        let rate = if (1..=2).contains(&playback.current) && root.motion == playback.current && root.action.is_none() { root.rate * (game_speed / seen_speed) }
            else if resting && playback.current == 0 { firered_native_prototype::sleep_look::SLOW_IDLE } else { 1. };
        if let Some(active) = player.animation_mut(playback.clips[playback.current]) { active.set_speed(root.pace * rate * if root.gliding { 1.5 } else { 1. }); }
        // A clip that slides as it is plays through its curve: the cycle goes round at the rate, the clip is shown where the curve says.
        let warp = catalog.0.get(&root.key).and_then(|m| m.warp.get(playback.current)).and_then(|w| w.as_ref());
        if let (Some(w), true) = (warp, (1..=2).contains(&playback.current) && root.motion == playback.current && root.action.is_none()) {
            let moving = p.character_animation && !still && !held_by_battle(root.role, battle.active);
            if moving {
                playback.phase = w.advance(playback.phase, rate, time.delta_secs() * game_speed / seen_speed);
            }
            if let Some(active) = player.animation_mut(playback.clips[playback.current]) {
                active.set_speed(0.);
                active.seek_to(w.clip_fraction(playback.phase) * w.dur);
            }
        }
        // A bound is sought to its own moment each frame: its phase goes round slower in the air than on the ground (gait::Bound).
        if root.mover.bound.is_some() && (1..=2).contains(&playback.current) && root.motion == playback.current && root.action.is_none() {
            if let Some(m) = catalog.0.get(&root.key) {
                let at = m.warp[playback.current].as_ref().map_or(root.mover.phase, |w| w.clip_fraction(root.mover.phase));
                if let Some(active) = player.animation_mut(playback.clips[playback.current]) {
                    active.set_speed(0.);
                    active.seek_to(at * m.legs.dur[playback.current]);
                }
                playback.phase = root.mover.phase;
            }
        }
        // The bow is posed at the frame of FireRed's own bow (8 down, 32 held, 8 up), by the time the movement has left.
        if let (BOW, Some((BOW, until))) = (playback.current, root.action) {
            let left = ((until - time.elapsed_secs()) * 60. * game_speed).max(0.);
            let f = f32::from(firered_native_prototype::actors::BOW_FRAMES) - left;
            if let Some(active) = player.animation_mut(playback.clips[BOW]) {
                active.seek_to(bow_clip_frame(f) / 60.);
                active.pause();
            }
        }
        if let (THROW, Role::Trainer(side)) = (playback.current, root.role) {
            if let (Some(t), Some(active)) = (director.player.throw_t[side], player.animation_mut(playback.clips[THROW])) {
                active.seek_to(t);
            }
        }
        if let Some(t) = root.hold {
            if let Some(active) = player.animation_mut(playback.clips[0]) { active.seek_to(t); }
            player.pause_all();
            continue;
        }
        let pause = !p.character_animation || still || held_by_battle(root.role, battle.active);
        if pause { player.pause_all(); } else { player.resume_all(); }
        if !p.character_animation {
            if let Some(active) = player.animation_mut(playback.clips[0]) { active.seek_to(0.); }
        }
    }
    for owner in moods_over {
        if let Ok((_, mut root, _, _, _)) = roots.get_mut(owner) {
            root.mood = None;
        }
    }
    for owner in finished {
        if let Ok((_, mut root, _, _, _)) = roots.get_mut(owner) {
            // The clip it was asked for has played out: the director may go on. An attack or a hurt clip hands
            // back to the idle; a faint stays down.
            root.acting = false;
            if root.action.is_some_and(|(clip, _)| matches!(clip, 3 | 4 | 6 | THROW | BOW)) {
                root.action = None;
            }
            // A trainer's defeat goes on from its start into its loop.
            if root.action.is_some_and(|(clip, _)| clip == LOSE_START) {
                root.action = Some((LOSE, f32::MAX));
            }
        }
    }
}
/// Riding (R6): the Pokemon the player rides stands under RED, at the size its rider motions were made for, turned as he is and
/// playing the ride motion that matches his (RideIdle, RideWalk at his pace); gone when he is not riding, drawn in the field only
/// (a battle starts with the mount away; FireRed's avatar flags, so the mount is still set after it, riding.rs).
pub(super) fn ride_mount(
    mut c: Commands,
    s: Res<Simulation>,
    catalog: Res<Catalog>,
    battle: Res<battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
    mut roots: Query<(Entity, &mut Character, &mut Transform, &mut Visibility)>,
) {
    let wanted = catalog.carrier(&s.game).map(|(_, r)| r);
    let mut player = None;
    for (_, root, transform, visibility) in &roots {
        if matches!(root.role, Role::Player) {
            player = Some((*transform, *visibility, root.ride.as_ref().map(|(n, _)| n.ends_with("Walk")), root.ride_rate, root.rider_lift));
        }
    }
    let mut found = false;
    for (entity, mut root, mut transform, mut visibility) in &mut roots {
        if !matches!(root.role, Role::Mount) {
            continue;
        }
        match (&wanted, &player) {
            (Some(r), Some((at, shown, walking, rate, lift))) if r.key == root.key && !found => {
                let scale = &r.scale;
                found = true;
                transform.translation = at.translation - Vec3::Y * *lift;
                transform.rotation = at.rotation;
                transform.scale = Vec3::splat(*scale);
                *visibility = mount_visibility(*shown, &battle, &director);
                root.ride = Some((if walking.unwrap_or(false) { "RideWalk" } else { "RideIdle" }.to_owned(), None));
                root.ride_rate = *rate;
            }
            _ => c.entity(entity).despawn(),
        }
    }
    if let (false, Some(r), Some((at, _, _, _, lift))) = (found, wanted, player) {
        let e = spawn(&mut c, &catalog, &r.key, Role::Mount, at.translation - Vec3::Y * lift);
        c.entity(e).try_insert(Transform::from_translation(at.translation - Vec3::Y * lift).with_rotation(at.rotation).with_scale(Vec3::splat(r.scale)));
    }
}
/// Whether the ridden Pokemon is drawn: with its rider, until the battle's own scene is up.
fn mount_visibility(rider: Visibility, battle: &battle_screen::Screen, director: &super::battle_director::Director) -> Visibility {
    let away = battle_stage::scene_up(battle, director);
    if !firered_native_prototype::riding::rider_shown(true, away) || rider == Visibility::Hidden { Visibility::Hidden } else { Visibility::Inherited }
}

/// A battle asked for while he surfs, the field still drawn: the ride stays under him until the battle's scene is up.
#[test]
fn the_ride_is_drawn_while_the_field_still_is_at_a_battle_s_start() {
    let mut screen = battle_screen::Screen::new(true);
    let director = super::battle_director::Director::default();
    screen.integrated = true;
    assert_eq!(mount_visibility(Visibility::Inherited, &screen, &director), Visibility::Inherited, "the opening has not covered the field");
    assert_eq!(mount_visibility(Visibility::Hidden, &screen, &director), Visibility::Hidden, "no rider, no ride");
    screen.integrated = false;
    assert_eq!(mount_visibility(Visibility::Inherited, &screen, &director), Visibility::Hidden, "the battle's own scene is up");
}

/// The pair moves on one clock (BUG-63a0ecd6): RED's riding clip and the mount's are one take of Let's Go's, the same length, and
/// each bobs (10 cm idle, 21 cm moving, on LAPRAS). The mount's player starts its clip when its own model is ready, later than
/// RED's, so left to itself it runs out of step and there is air under him, or he sinks into it. It is put at RED's moment of the clip.
pub(super) fn ride_clock(roots: Query<&Character>, mut playback: Query<(&mut AnimationPlayer, &Playback)>) {
    let riding = |pb: &Playback| pb.riding.as_ref().and_then(|name| pb.named.iter().find(|(n, _)| n == name)).map(|&(_, node)| node);
    let of = |pb: &Playback, mount: bool| roots.get(pb.owner).is_ok_and(|r| matches!((r.role, mount), (Role::Player, false) | (Role::Mount, true)));
    let Some(at) = playback.iter().filter(|(_, pb)| of(pb, false)).find_map(|(player, pb)| Some(player.animation(riding(pb)?)?.seek_time())) else { return };
    for (mut player, pb) in &mut playback {
        if let Some(active) = riding(pb).filter(|_| of(pb, true)).and_then(|node| player.animation_mut(node)) {
            active.seek_to(at);
        }
    }
}
#[cfg(test)]
mod ride_clock_tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::ecs::world::World;

    /// A model of this role playing its riding clip `at` seconds in.
    fn playing(world: &mut World, role: Role, at: f32) -> Entity {
        let owner = world.spawn(Character::new("x", role)).id();
        let node = AnimationNodeIndex::new(1);
        let mut player = AnimationPlayer::default();
        player.play(node).repeat().seek_to(at);
        let playback = Playback { owner, clips: [node; 17], home: [node; 2], current: 0, named: vec![("RideIdle".to_owned(), node)], riding: Some("RideIdle".to_owned()), phase: 0. };
        world.spawn((player, playback)).id()
    }

    #[test]
    fn a_mood_is_played_once_and_only_while_the_follower_stands_free() {
        let named = vec![("kw30_hate".to_owned(), AnimationNodeIndex::new(1)), ("kw32_happyA".to_owned(), AnimationNodeIndex::new(2))];
        let happy: &[&str] = &["kw32_happyB", "kw32_happyA"];
        let start = Mood::Start("kw32_happyA".to_owned(), AnimationNodeIndex::new(2));
        assert_eq!(mood_step(happy, &named, None, false, true), start, "the first one the pack has");
        assert_eq!(mood_step(happy, &named, Some("kw32_happyA"), false, true), Mood::Play);
        assert_eq!(mood_step(happy, &named, Some("kw32_happyA"), true, true), Mood::Over, "once");
        assert_eq!(mood_step(happy, &named, Some("kw32_happyA"), false, false), Mood::Over, "it walks off");
        assert_eq!(mood_step(&["kw34_lonely"], &named, None, false, true), Mood::Over, "a pack without it stands as before");
    }

    #[test]
    fn the_mount_is_at_the_riders_moment_of_the_clip() {
        let mut world = World::new();
        let rider = playing(&mut world, Role::Player, 2.25);
        let mount = playing(&mut world, Role::Mount, 0.75);
        let other = playing(&mut world, Role::Follower, 0.5);
        world.run_system_once(ride_clock).unwrap();
        let at = |e: Entity, world: &World| world.get::<AnimationPlayer>(e).unwrap().animation(AnimationNodeIndex::new(1)).unwrap().seek_time();
        assert_eq!([at(rider, &world), at(mount, &world), at(other, &world)], [2.25, 2.25, 0.5]);
    }
}
/// What the ridden mount's draw stands at, read from the world: whether its scene is ready and did not fail, how many meshes it holds, how
/// many may be seen (visibility) and how many some view saw last frame (`ViewVisibility`, after culling; set by ANY view, a light's shadow
/// view included, so not proof of a draw: the owner's 0.17.3 ride and the
/// 12-08 v0.18.6 install copy drew no bicycle while every mesh was "visible"), where it stands, how far the farthest of its meshes is from
/// that, and where RED stands (None: no mount root).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct MountDraw {
    pub ready: bool,
    pub failed: bool,
    pub meshes: usize,
    pub seen: usize,
    pub viewed: usize,
    pub root: Vec3,
    pub far: f32,
    pub player: Option<Vec3>,
}
pub(super) fn mount_draw(roots: &Query<(Entity, &Character, &Visibility, &GlobalTransform)>, children: &Query<&Children>, meshes: &Query<(&InheritedVisibility, &ViewVisibility, &GlobalTransform), With<Mesh3d>>) -> Option<MountDraw> {
    let (entity, root, visibility, at) = roots.iter().find(|(_, r, _, _)| matches!(r.role, Role::Mount))?;
    let (mut all, mut seen, mut viewed, mut far) = (0, 0, 0, 0f32);
    for child in children.iter_descendants(entity) {
        if let Ok((inherited, view, place)) = meshes.get(child) {
            all += 1;
            seen += usize::from(inherited.get() && *visibility != Visibility::Hidden);
            viewed += usize::from(view.get());
            far = far.max(place.translation().distance(at.translation()));
        }
    }
    let player = roots.iter().find(|(_, r, _, _)| matches!(r.role, Role::Player)).map(|(_, _, _, g)| g.translation());
    Some(MountDraw { ready: root.ready, failed: root.failed, meshes: all, seen, viewed, root: at.translation(), far, player })
}
/// The riding motions the player's model plays now, read from its AnimationPlayer (what is drawn, not what the Character asks for): none
/// may play once he is off (the bicycle row, 12-08: on foot RED stayed crouched in the bicycle's riding motion). An error, named, unless
/// exactly one AnimationPlayer plays the player's model and that model has riding motions: with none to read, "none playing" proves nothing.
pub(super) fn player_ride_clips(roots: &Query<(Entity, &Character, &Visibility, &GlobalTransform)>, players: &Query<(&AnimationPlayer, &Playback)>) -> Result<Vec<String>, String> {
    let mine: Vec<_> = players.iter().filter(|(_, pb)| roots.get(pb.owner).is_ok_and(|(_, r, _, _)| matches!(r.role, Role::Player))).collect();
    let [(player, pb)] = mine[..] else { return Err(format!("{} animation players play the player's model, not one", mine.len())) };
    if pb.named.is_empty() {
        return Err("the player's model has no riding motions (no clip called Ride...) to read".to_string());
    }
    Ok(pb.named.iter().filter(|(_, node)| player.is_playing_animation(*node)).map(|(n, _)| n.clone()).collect())
}
/// A ride smoke's look at the ridden mount (FR3D_RIDE_SMOKE set): every two seconds of real time while a mount stands, one `[mount]` line for
/// its root and one for each of its meshes: whether the mesh asset is loaded, may be seen, was seen by some view last frame, its box, and its
/// material with its base texture (loaded, size, mips, pixels in memory). The bicycle row (12-08): on the v0.18.6 install copy every mesh
/// was "visible" and none was drawn; these lines say which part of the draw is missing.
pub(super) fn mount_report(
    roots: Query<(Entity, &Character, &Visibility, &GlobalTransform)>,
    children: Query<&Children>,
    parts: Query<(&Mesh3d, &InheritedVisibility, &ViewVisibility, Option<&bevy::camera::primitives::Aabb>, Option<&MeshMaterial3d<super::letsgo_material::FieldMaterial>>, Option<&MeshMaterial3d<StandardMaterial>>, &GlobalTransform)>,
    (meshes, field, standard, images): (Res<Assets<Mesh>>, Res<Assets<super::letsgo_material::FieldMaterial>>, Res<Assets<StandardMaterial>>, Res<Assets<Image>>),
    cameras: Query<(Entity, &Camera, &bevy::camera::visibility::VisibleEntities, Option<&RenderLayers>)>,
    time: Res<Time<Real>>,
    mut next: Local<f32>,
) {
    if std::env::var_os("FR3D_RIDE_SMOKE").is_none() || time.elapsed_secs() < *next {
        return;
    }
    let Some((entity, root, visibility, at)) = roots.iter().find(|(_, r, _, _)| matches!(r.role, Role::Mount)) else { return };
    *next = time.elapsed_secs() + 2.;
    eprintln!("[mount] t {:.1} {} ready {} failed {} visibility {:?} at {:?} scale {:?}", time.elapsed_secs(), root.key, root.ready, root.failed, visibility, at.translation(), at.scale());
    let texture = |h: Option<&Handle<Image>>| match h {
        None => "no texture".to_string(),
        Some(h) => match images.get(h) {
            None => "image not loaded".to_string(),
            Some(i) => format!("{}x{} mips {} pixels {}", i.width(), i.height(), i.texture_descriptor.mip_level_count, if i.data.is_some() { "in memory" } else { "not in memory" }),
        },
    };
    for child in children.iter_descendants(entity) {
        let Ok((mesh, inherited, view, aabb, fm, sm, g)) = parts.get(child) else { continue };
        let material = match (fm, sm) {
            (Some(m), _) => field.get(&m.0).map_or("field material not loaded".to_string(), |f| format!("field material, base texture {}", texture(f.base.base_color_texture.as_ref()))),
            (None, Some(m)) => standard.get(&m.0).map_or("standard material not loaded".to_string(), |f| format!("standard material, base texture {}", texture(f.base_color_texture.as_ref()))),
            (None, None) => "no material".to_string(),
        };
        eprintln!("[mount]   mesh {} visible {} viewed {} box {:?} at {:?} | {}", if meshes.get(&mesh.0).is_some() { "loaded" } else { "not loaded" }, inherited.get(), view.get(), aabb.map(|a| (a.center, a.half_extents)), g.translation(), material);
    }
    // Which camera saw them (`ViewVisibility` is set by ANY view: the 12-08 train run said "viewed 6" while its stills showed no bicycle):
    // each camera's own list of what it will draw (`VisibleEntities`, every class), with its order, whether it is on and what it draws into.
    let parts_of: Vec<Entity> = children.iter_descendants(entity).filter(|e| parts.get(*e).is_ok()).collect();
    for (camera_entity, camera, visible, layers) in &cameras {
        let seen = visible.entities.values().flatten().filter(|e| parts_of.contains(e)).count();
        let target = match &camera.target {
            RenderTarget::Window(_) => "window",
            RenderTarget::Image(_) => "image",
            _ => "other",
        };
        eprintln!("[mount]   camera {camera_entity} order {} active {} into {target} layers {:?}: {seen} of {} mount meshes in its list", camera.order, camera.is_active, layers.map(|l| l.iter().collect::<Vec<_>>()), parts_of.len());
    }
}

/// The ride smoke's report of the mount from the render world, once in 2 seconds (FR3D_RIDE_SMOKE runs only): for each of the mount's meshes,
/// whether the render world holds its instance (`RenderMeshInstances`), its vertex buffer (`MeshAllocator`), its material instance and the
/// prepared material, and how many views' draw lists (`RenderVisibleEntities`) hold it. The main world's report says what a camera saw; this
/// says where between that and the draw the bicycle of the 12-08 train run was lost (no colour and no shadow while "viewed").
pub(super) fn mount_render_report(
    mut main: ResMut<bevy::render::MainWorld>,
    instances: Res<bevy::pbr::RenderMeshInstances>,
    allocator: Res<bevy::render::mesh::allocator::MeshAllocator>,
    material_instances: Res<bevy::pbr::RenderMaterialInstances>,
    prepared: Res<bevy::render::erased_render_asset::ErasedRenderAssets<bevy::pbr::PreparedMaterial>>,
    views: Query<&bevy::render::view::RenderVisibleEntities>,
    mut next: Local<f32>,
) {
    let now = main.resource::<Time<Real>>().elapsed_secs();
    if now < *next {
        return;
    }
    let mut roots = main.query::<(Entity, &Character)>();
    let Some(root) = roots.iter(&main).find(|(_, r)| matches!(r.role, Role::Mount)).map(|(e, _)| e) else { return };
    *next = now + 2.;
    let mut children = main.query::<&Children>();
    let mut meshes = main.query::<&Mesh3d>();
    let world: &bevy::ecs::world::World = &main;
    let parts: Vec<(Entity, AssetId<Mesh>)> = {
        let (children, meshes) = (children.query(world), meshes.query(world));
        children.iter_descendants(root).filter_map(|e| meshes.get(e).ok().map(|m| (e, m.0.id()))).collect()
    };
    let lists: Vec<Vec<Entity>> = views.iter().map(|v| v.entities.values().flatten().map(|(_, m)| m.id()).collect()).collect();
    for (e, mesh) in parts {
        let main_entity = bevy::render::sync_world::MainEntity::from(e);
        let material = material_instances.instances.get(&main_entity).map(|m| m.asset_id);
        eprintln!(
            "[mount-render] t {now:.1} {e}: instance {} (its mesh {}), vertices {}, material instance {}, prepared {}, in {} of {} views' lists",
            instances.mesh_asset_id(main_entity).is_some(),
            instances.mesh_asset_id(main_entity).map_or("none", |m| if m == mesh { "the same" } else { "another" }),
            allocator.mesh_vertex_slice(&mesh).is_some(),
            material.is_some(),
            material.is_some_and(|m| prepared.get(m).is_some()),
            lists.iter().filter(|l| l.contains(&e)).count(),
            lists.len(),
        );
    }
}
/// The follower's model (follower.rs): spawned for the Pokemon the player chose when its model is installed, and gone when another
/// one is chosen or none. Where it stands and whether it is drawn is `update`'s (the `Role::Follower` arm).
pub(super) fn follower_model(
    mut c: Commands,
    follow: Res<super::follow_field::Follow>,
    catalog: Res<Catalog>,
    roots: Query<(Entity, &Character)>,
) {
    let mut found = false;
    for (entity, root) in &roots {
        if !matches!(root.role, Role::Follower) {
            continue;
        }
        if follow.key.as_deref() == Some(root.key.as_str()) && !found {
            found = true;
        } else {
            c.entity(entity).despawn();
        }
    }
    if let (false, Some(key)) = (found, follow.key.as_ref()) {
        if catalog.has(key) {
            spawn(&mut c, &catalog, key, Role::Follower, Vec3::ZERO);
        }
    }
}
/// The ball the follower goes into and comes out of (follower.rs `Pop`): the battle's own send-out ball (its model and its Absorb and Open
/// clips, battle_stage.rs) at the follower's feet, with a white flash as the ball takes it in and as it opens, the same look as the battle's.
#[derive(Component)]
pub(super) struct FieldBall {
    key: &'static str,
    gltf: Handle<bevy::gltf::Gltf>,
    /// Its clips are in the animation player (they load after the scene).
    nodes: Option<[AnimationNodeIndex; 9]>,
    current: Option<usize>,
    /// Every part as it came in (the bind pose): each clip starts from it, as the battle's ball does.
    bind: Vec<(Entity, Transform)>,
}
#[derive(Component)]
pub(super) struct FieldBallFlash(Handle<StandardMaterial>);

#[allow(clippy::too_many_arguments)]
pub(super) fn follower_ball(
    mut c: Commands,
    follow: Res<super::follow_field::Follow>,
    catalog: Res<Catalog>,
    s: Res<super::Simulation>,
    p: Res<super::Preferences>,
    scenery: Res<Scenery>,
    gltfs: Res<Assets<bevy::gltf::Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut balls: Query<(Entity, &mut FieldBall, &mut Transform, &mut Visibility), Without<FieldBallFlash>>,
    mut flashes: Query<(Entity, &FieldBallFlash, &mut Transform, &mut Visibility), Without<FieldBall>>,
    children: Query<&Children>,
    mut players: Query<&mut AnimationPlayer>,
    mut bones: Query<&mut Transform, (Without<FieldBall>, Without<FieldBallFlash>)>,
) {
    use super::battle_stage::{ball_key, BALL_CLIP_NAMES, BALL_RADIUS, BALL_SCALE};
    use firered_native_prototype::follower::{BALL_IN_SECS, BALL_OUT_SECS};
    let drawn = follow.drawn.filter(|_| p.pokemon_models);
    let key = drawn.map(|d| ball_key(d.item, |k| catalog.has(k))).filter(|k| catalog.has(k));
    // The ball of the Pokemon's own kind is brought in hidden while it follows, so its clips are in when the first one plays.
    for (e, ball, _, _) in &balls {
        if Some(ball.key) != key {
            c.entity(e).despawn();
        }
    }
    if let (Some(key), None) = (key, balls.iter().find(|(_, b, _, _)| Some(b.key) == key)) {
        c.spawn((
            FieldBall { key, gltf: catalog.gltf(key), nodes: None, current: None, bind: Vec::new() },
            SceneRoot(catalog.scene(key)),
            Transform::default().with_scale(Vec3::splat(BALL_SCALE)),
            Visibility::Hidden,
        ));
    }
    if flashes.is_empty() {
        let material = materials.add(StandardMaterial { base_color: Color::srgba(1., 1., 1., 0.), unlit: true, alpha_mode: AlphaMode::Add, double_sided: true, cull_mode: None, ..default() });
        c.spawn((FieldBallFlash(material.clone()), Mesh3d(meshes.add(Sphere::new(1.).mesh().build())), MeshMaterial3d(material), Transform::default(), Visibility::Hidden));
    }
    let playing = drawn.and_then(|d| d.ball.map(|b| (d, b)));
    for (entity, mut ball, mut t, mut v) in &mut balls {
        // The clips: the glTF's named animations, once the file and its scene are both there.
        if ball.nodes.is_none() {
            let Some(gltf) = gltfs.get(&ball.gltf) else { continue };
            let names: Vec<Handle<AnimationClip>> = BALL_CLIP_NAMES.iter().filter_map(|n| gltf.named_animations.get(*n).cloned()).collect();
            if names.len() != BALL_CLIP_NAMES.len() {
                continue;
            }
            let (graph, indices) = AnimationGraph::from_clips(names);
            let handle = graphs.add(graph);
            let mut found = false;
            for e in children.iter_descendants(entity) {
                if players.get(e).is_ok() {
                    c.entity(e).try_insert(AnimationGraphHandle(handle.clone()));
                    found = true;
                }
            }
            if found {
                ball.bind = children.iter_descendants(entity).filter_map(|e| bones.get(e).ok().map(|t| (e, *t))).collect();
                ball.nodes = Some(std::array::from_fn(|i| indices[i]));
            }
            continue;
        }
        let Some((d, (out, secs))) = playing else {
            *v = Visibility::Hidden;
            continue;
        };
        // At the follower's feet, in front of it as the battle's ball lies in front of its Pokemon; the model hangs two radii under its middle.
        let at = [d.at[0] + d.face[0] * 0.3, d.at[1] + d.face[1] * 0.3];
        let ground = scenery.ground(p.letsgo_scenery, &s.game.map, at[0], at[1]);
        t.translation = Vec3::new(at[0], 0.025 + ground - BALL_RADIUS, at[1]);
        *v = Visibility::Inherited;
        let Some(nodes) = ball.nodes else { continue };
        let want = if out { 1 } else { 0 };
        let changed = ball.current != Some(want);
        if changed {
            for (e, bind) in &ball.bind {
                if let Ok(mut b) = bones.get_mut(*e) {
                    *b = *bind;
                }
            }
            ball.current = Some(want);
        }
        for e in children.iter_descendants(entity) {
            if let Ok(mut player) = players.get_mut(e) {
                if changed {
                    player.stop_all();
                    player.play(nodes[want]);
                }
                if let Some(active) = player.animation_mut(nodes[want]) {
                    active.seek_to(secs);
                    active.pause();
                }
            }
        }
    }
    // The white flash: as the ball opens (coming out) or takes the Pokemon in (going in), a bright sphere that swells and fades.
    for (_, flash, mut t, mut v) in &mut flashes {
        let Some((d, (out, secs))) = playing else {
            *v = Visibility::Hidden;
            continue;
        };
        let k = (secs / if out { BALL_OUT_SECS } else { BALL_IN_SECS }).clamp(0., 1.);
        let glow = (k * std::f32::consts::PI).sin();
        let ground = scenery.ground(p.letsgo_scenery, &s.game.map, d.at[0], d.at[1]);
        t.translation = Vec3::new(d.at[0], 0.25 + ground, d.at[1]);
        t.scale = Vec3::splat(0.15 + 0.35 * if out { k } else { 1. - k });
        *v = if glow > 0.02 { Visibility::Inherited } else { Visibility::Hidden };
        if let Some(m) = materials.get_mut(&flash.0) {
            m.base_color = Color::srgba(1., 1., 1., glow * 0.8);
        }
    }
}

impl Character {
    /// A battle's own Pokemon (`Some(false)`) or one of the people behind them (`Some(true)`); None for anything else.
    pub(super) fn stands(&self) -> Option<bool> {
        match self.role {
            Role::Battle(_) => Some(false),
            Role::Trainer(_) => Some(true),
            _ => None,
        }
    }
    /// One of the map's people who stands round an arena's battle and watches.
    pub(super) fn stands_by(&self) -> bool {
        matches!(self.role, Role::Onlooker(_))
    }
    /// What this model was stood for, and the person's local id where it is a person of the field (the drawn log).
    pub(super) fn stood_for(&self) -> (&'static str, Option<u16>) {
        match self.role {
            Role::Player => ("player", None),
            Role::FieldMove => ("field move", None),
            Role::Npc(id) => ("person", Some(id)),
            Role::Battle(_) => ("battle", None),
            Role::Wild(_) => ("wild", None),
            Role::Trainer(_) => ("trainer", None),
            Role::Onlooker(id) => ("onlooker", Some(id)),
            Role::Follower => ("follower", None),
            Role::Warm => ("warm", None),
            Role::Mount => ("mount", None),
            Role::Sheet | Role::SheetField => ("sheet", None),
            _ => ("other", None),
        }
    }
    pub(super) fn new(key: &str, role: Role) -> Self {
        Character { key: key.into(), ready: false, pace: 1., lean: 0., veiled: false, failed: false, role, previous: None, mover: Default::default(), motion: 0, rate: 1., swimming: false, water_y: 0., gliding: false, sway: 0., floating: 0., tube: None, action: None, acting: false, first_seen: None, grown_from: None, animated: false, hold: None, throw_seen: 0, beaten_shown: false, attacked: false, ride: None, mood: None, ride_rate: 1., rider_lift: 0., hop: Default::default(), bows_seen: 0, seated: false, asked_clip: None, clip_seen: 0, run_seen: 0, landed: false, in_light: false, asleep: matches!(role, Role::Npc(_)) && firered_native_prototype::people_models::lies_asleep(key) }
    }
    /// How the model stands: loaded, still loading, or never to load.
    pub(super) fn load(&self) -> Load {
        if self.ready { Load::Ready } else if self.failed { Load::Failed } else { Load::Pending }
    }
    /// Its load is over, one way or the other (the title waits for every one, title_gate.rs).
    pub(super) fn load_over(&self) -> bool {
        self.ready || self.failed
    }
    /// A person or Pokemon of the view: not the warm-up's draw off screen nor the look report's.
    pub(super) fn counts_for_title(&self) -> bool {
        !matches!(self.role, Role::Warm | Role::Sheet | Role::SheetField)
    }
    /// A person whose model is still loading: the arrival fade waits for it (fade.rs).
    pub(super) fn person_pending(&self) -> bool {
        matches!(self.role, Role::Npc(_) | Role::Seated(_)) && self.load() == Load::Pending
    }
    /// A person, the follower or the Pokemon the player rides (a mount, or the one he surfs on) whose model is still loading: a still of
    /// the place waits for it (world_shots::people_loading). A model that cannot load is marked failed (`watch_loads`), so nothing waits for it.
    pub(super) fn pictured_pending(&self) -> bool {
        matches!(self.role, Role::Npc(_) | Role::Follower | Role::Mount) && self.load() == Load::Pending
    }
    /// The side of the battle this model stands for (0 the player's Pokemon, 1 the foe's), None for any other role.
    pub(super) fn is_trainer(&self) -> bool {
        matches!(self.role, Role::Trainer(_))
    }
    /// The side a trainer's model stands on: 0 RED's, 1 the other (the person the battle is with, a double's second foe).
    pub(super) fn trainer_side(&self) -> Option<usize> {
        match self.role {
            Role::Trainer(i) => Some(usize::from(i != 0)),
            _ => None,
        }
    }
    pub(super) fn battle_side(&self) -> Option<usize> {
        match self.role {
            Role::Battle(i) => Some(i),
            _ => None,
        }
    }
}
/// A model's head joint by its name, whatever its case or prefix: ends with "head", not an effect locator (loc_eff_head). The
/// look report and the battle's shots both find the head by this one function.
pub(super) fn is_head_joint(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with("head") && !n.contains("eff")
}
/// Measures each field person's model once, as it is posed after it has stood drawn a while (`battle_onlookers::DRAWN`): every point of
/// its meshes through its bones, how far from the upright line through its feet and how high.
pub(super) fn person_boxes(
    roots: Query<(Entity, &Character, &GlobalTransform)>,
    children: Query<&Children>,
    drawn: Query<(&Mesh3d, &GlobalTransform, Option<&bevy::mesh::skinning::SkinnedMesh>)>,
    joints: Query<&GlobalTransform>,
    meshes: Res<Assets<Mesh>>,
    binds: Res<Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>,
    mut stood: Local<HashMap<Entity, u8>>,
) {
    let mut measured = battle_onlookers::DRAWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    for (entity, root, place) in &roots {
        if !matches!(root.role, Role::Npc(_)) || !root.ready || measured.contains_key(&root.key) {
            continue;
        }
        // (its first pictures may still be the pose it was rigged in, arms out)
        let waited = stood.entry(entity).or_insert(0);
        if *waited < 60 {
            *waited += 1;
            continue;
        }
        let feet = place.translation();
        let (mut reach, mut top) = (0_f32, 0_f32);
        for part in children.iter_descendants(entity) {
            let Ok((mesh, at, skin)) = drawn.get(part) else { continue };
            let Some(mesh) = meshes.get(&mesh.0) else { continue };
            let Some(points) = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()) else { continue };
            let bones: Option<Vec<Mat4>> = skin.and_then(|skin| {
                let bind = binds.get(&skin.inverse_bindposes)?;
                skin.joints.iter().zip(bind.iter()).map(|(joint, inverse)| Some(joints.get(*joint).ok()?.to_matrix() * *inverse)).collect()
            });
            let weighed = match (mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX), mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)) {
                (Some(bevy::mesh::VertexAttributeValues::Uint16x4(index)), Some(bevy::mesh::VertexAttributeValues::Float32x4(weight))) => Some((index, weight)),
                _ => None,
            };
            for (n, &point) in points.iter().enumerate() {
                let point = Vec3::from(point);
                let at = match (&bones, weighed) {
                    (Some(bones), Some((index, weight))) => (0..4).map(|k| bones.get(usize::from(index[n][k])).map_or(Vec3::ZERO, |m| m.transform_point3(point) * weight[n][k])).sum(),
                    _ => at.transform_point(point),
                };
                reach = reach.max((at.x - feet.x).hypot(at.z - feet.z));
                top = top.max(at.y - feet.y);
            }
        }
        if top > 0. {
            measured.insert(root.key.clone(), (reach, top.clamp(0.5, 4.)));
        }
    }
}

/// Reads where each trainer on the stage holds its ball: the world place of the model's own ball locator (its hand bone
/// where a pack has none), every frame (the stage's ball leaves from it).
pub(super) fn hands(
    mut hands: ResMut<battle_stage::Hands>,
    mut heads: ResMut<battle_stage::Heads>,
    roots: Query<(Entity, &Character)>,
    children: Query<&Children>,
    bones: Query<(&Name, &GlobalTransform)>,
    drawn: Query<(&bevy::camera::primitives::Aabb, &GlobalTransform), With<Mesh3d>>,
) {
    let mut found = [None; 3];
    let mut tall = [None; 3];
    for (entity, root) in &roots {
        let Role::Trainer(side) = root.role else { continue };
        if !root.ready {
            continue;
        }
        let mut hand = None;
        let mut located = false;
        for bone in children.iter_descendants(entity) {
            let Ok((name, at)) = bones.get(bone) else { continue };
            match name.as_str() {
                "loc_ob_ball" => {
                    hand = Some(at.translation());
                    located = true;
                }
                "RHand" if !located => hand = Some(at.translation()),
                // The head's height above the trainer's feet (the stage stands at height 0), for the shots.
                n if is_head_joint(n) => {
                    tall[side].get_or_insert(at.translation().y - battle_stage::current_origin_y());
                }
                _ => {}
            }
        }
        found[side] = hand;
        // (hair or a hat over the head: the drawn meshes' highest points)
        let tops = children.iter_descendants(entity).filter_map(|mesh| drawn.get(mesh).ok())
            .map(|(aabb, at)| at.transform_point(Vec3::from(aabb.center + aabb.half_extents)).y - battle_stage::current_origin_y());
        tall[side] = tall[side].map(|head| battle_stage::tall_of(head, tops));
    }
    if hands.0 != found {
        hands.0 = found;
    }
    if heads.0 != tall {
        heads.0 = tall;
    }
}
/// What the director has asked of the stage so far (W-1): the count of the last ask this module saw.
#[derive(Default)]
pub(super) struct BattleCue {
    serial: u32,
}
/// The attack motions the made models hold, by name: only the two class clips so far (clips 3 and 6). The re-made models
/// will hold the others by name (ML-16) and they are found here without a change anywhere else.
const NAMED_CLIPS: [(&str, usize); 2] = [("Attack", 3), ("Special", 6)];

/// For each attack motion number 30 to 42, the mark of the clip this kind plays for it (BUG-c6de142b): the clip its row names
/// where the model holds it, else the class clip's (`asked_motion`, as the stage picks the clip).
fn numbered_marks(m: &Model) -> [f32; 13] {
    std::array::from_fn(|i| {
        let (class_clip, name) = asked_motion(30 + i as u32, &m.motions);
        name.and_then(|n| m.attack_marks.iter().find(|(clip, _)| clip == n)).map_or(m.attack_release[usize::from(class_clip == 6)], |(_, mark)| *mark)
    })
}

/// ML-16: the clip a move's attacker plays: the move's own motion BY NAME (its row's `motion`, with the one chain of fall-backs
/// of move-looks.json), and when the model has none of that chain's named motions, the clip of the move's class as today.
pub(super) fn attack_clip(move_id: &str, class_clip: usize) -> usize {
    let looks = firered_native_prototype::move_looks::looks();
    let named = looks.row(move_id).and_then(|row| firered_native_prototype::move_looks::motion_clip(row, &|n| NAMED_CLIPS.iter().any(|(name, _)| *name == n)));
    named.and_then(|n| NAMED_CLIPS.iter().find(|(name, _)| *name == n).map(|(_, clip)| *clip)).unwrap_or(class_clip)
}
/// The user's clip for the attack motion number a move's step asks (BUG-5e1a7c36, D-2134): the class clip it stands for and, where
/// the Pokemon's own `row` names one, that clip (column number - 30: a reading of Let's Go's table); else the split of the numbers.
fn asked_motion(number: u32, row: &[String]) -> (usize, Option<&str>) {
    match number.checked_sub(30).and_then(|i| row.get(i as usize)).filter(|name| !name.is_empty()) {
        Some(name) => (if name.starts_with("ba20") { 3 } else { 6 }, Some(name)),
        None => (made_move::attack_split(number), None),
    }
}
/// Whether the attack motion number a move's step asks of a Pokemon with this `row` is its second special clip (the one its second
/// shoot locator goes with, BUG-5e1a7bb2). No step (Brilliant Diamond's files have none) or no row: not.
pub(super) fn second_special(number: Option<u32>, row: &[String]) -> bool {
    number.is_some_and(|n| asked_motion(n, row).1 == Some("ba21_tokusyu02"))
}
/// The longest an attack clip is given (they run 1.7 to 2.4 s), and a hurt clip (the Pokemon is held that long at most).
const ATTACK_LIMIT_SECS: f32 = 4.0;
const HURT_SECS: f32 = 1.0;

/// The action (and whether it holds the battle's turn) a made move's asked clip leaves a body with: the hurt for its second, the
/// special attack's clip whole (it ends by itself), and the wait ends a hurt only.
fn asked_action(asked: made_move::Asked, now: f32, action: Option<(usize, f32)>, acting: bool) -> (Option<(usize, f32)>, bool) {
    match asked {
        made_move::Asked::Hurt => (Some((4, now + HURT_SECS)), true),
        made_move::Asked::Special => (Some((6, now + ATTACK_LIMIT_SECS)), true),
        made_move::Asked::Wait if action.is_some_and(|(m, _)| m == 4) => (None, false),
        made_move::Asked::Wait => (action, acting),
    }
}

#[cfg(test)]
mod asked_clip_tests {
    use super::*;
    use made_move::Asked;

    #[test]
    fn the_users_clip_is_the_one_its_own_row_names() {
        // PIKACHU's and GOLEM's rows of Let's Go's table, numbers 30 to 42.
        let row = |slots: [usize; 13]| slots.map(|v| if v < 4 { format!("ba20_buturi{:02}", v + 1) } else { format!("ba21_tokusyu{:02}", v - 3) }).to_vec();
        let (pikachu, golem) = (row([1, 4, 1, 1, 0, 0, 1, 1, 4, 5, 4, 4, 4]), row([0, 4, 0, 0, 0, 0, 0, 0, 4, 4, 4, 4, 4]));
        assert_eq!(asked_motion(33, &pikachu), (3, Some("ba20_buturi02")));
        // BUG-c6de142b: the mark is that clip's own, not the first physical one's.
        let entry = serde_json::json!({"file": "a.glb", "motions": ["", "", "", "ba20_buturi02"], "attacks": [{"clip": "ba20_buturi01", "kind": "physical", "hit_s": 0.6}, {"clip": "ba20_buturi02", "kind": "physical", "hit_s": 0.9}]});
        let marks = numbered_marks(&model_from_entry(&entry));
        assert_eq!((marks[3], marks[0]), (0.9, 0.6));
        assert_eq!(asked_motion(39, &pikachu), (6, Some("ba21_tokusyu02")));
        assert_eq!(asked_motion(38, &golem), (6, Some("ba21_tokusyu01")), "EXPLOSION stays on its own ball");
        assert_eq!(asked_motion(33, &[]), (3, None), "no row: the split");
        assert_eq!(asked_motion(38, &[]), (6, None));
        let held: Vec<String> = golem.iter().enumerate().map(|(i, n)| if i == 8 { String::new() } else { n.clone() }).collect();
        assert_eq!(asked_motion(38, &held), (6, None), "a clip the model does not hold");
    }

    #[test]
    fn a_named_asking_starts_the_special_clip_and_the_wait_ends_a_hurt_only() {
        assert_eq!(MOTIONS[6], "Special");
        assert_eq!(asked_action(Asked::Special, 10., None, false), (Some((6, 10. + ATTACK_LIMIT_SECS)), true));
        assert_eq!(asked_action(Asked::Hurt, 10., Some((6, 12.)), true), (Some((4, 10. + HURT_SECS)), true));
        assert_eq!(asked_action(Asked::Wait, 10., Some((4, 12.)), true), (None, false));
        assert_eq!(asked_action(Asked::Wait, 10., Some((6, 12.)), true), (Some((6, 12.)), true));
    }
}
pub(super) fn preview_ready(roots: &Query<&Character>, index: usize, key: &str) -> bool {
    roots.iter().any(|r| matches!(r.role, Role::Battle(i) if i == index) && r.key.eq_ignore_ascii_case(key) && r.ready)
}
/// Which kind of model of the field a Character is, for the walking pictures (walk_stills.rs).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum FieldKind {
    Player,
    Npc,
    Wild,
}
impl Character {
    /// The local id of the person this model draws, and the name of the clip it was asked for (the talking pictures).
    pub(super) fn person_clip(&self) -> Option<(u16, &'static str)> {
        match self.role {
            Role::Npc(id) if self.ready => Some((id, MOTIONS[self.motion])),
            _ => None,
        }
    }
    /// A model of the field that is drawn, with the clip it plays now (0 Idle, 1 Walk, 2 Run): for the walking pictures.
    pub(super) fn field_clip(&self) -> Option<(FieldKind, usize)> {
        let kind = match self.role {
            Role::Player => FieldKind::Player,
            Role::Npc(_) => FieldKind::Npc,
            Role::Wild(_) => FieldKind::Wild,
            _ => return None,
        };
        self.ready.then_some((kind, self.motion))
    }
    /// Holds the model's idle at `t` seconds, posed and paused every frame (the portraits draw one pose through
    /// both framing passes and the copy, BL-3106).
    pub(super) fn hold_at(&mut self, t: f32) {
        self.hold = Some(t);
    }
    /// The model sheet's `--motion walk|run` (BL-3241): plays the field clip `motion` (1 Walk, 2 Run) for good.
    pub(super) fn play_motion(&mut self, motion: usize) {
        self.action = Some((motion, f32::INFINITY));
    }
    /// Holds the Idle pose at `t` seconds (None plays it again).
    pub(super) fn hold(&mut self, t: Option<f32>) {
        self.hold = t;
    }
    /// The ride sheet (R5): plays the model's riding clip `name` (RideIdle, RideWalk; Ride0059Walk on RED), held at `at` seconds
    /// or playing when None.
    pub(super) fn ride(&mut self, name: &str, at: Option<f32>) {
        self.ride = Some((name.to_owned(), at));
    }
    /// Ready and playing its clips.
    pub(super) fn animated(&self) -> bool {
        self.ready && self.animated
    }
    /// A person of the field with this local id (the healing scene turns and bows the nurse's).
    pub(super) fn is_person(&self, id: u16) -> bool {
        matches!(self.role, Role::Npc(i) if i == id)
    }
    /// A person's model that goes through a border's crossing takes the part it has on the map the player is on then: 0 for a
    /// neighbour's person, the person's own number for the map's own.
    pub(super) fn set_npc(&mut self, id: u16) {
        self.role = Role::Npc(id);
        self.previous = None;
        self.motion = 0;
        self.mover = Default::default();
    }
    /// How many bows of this person have been played (the Bow clip, once each).
    pub(super) fn bows_played(&self) -> u32 {
        self.bows_seen
    }
    /// The player's own model.
    pub(super) fn is_player(&self) -> bool {
        matches!(self.role, Role::Player)
    }
    /// On the battle stage on side `i` (1: the foe).
    pub(super) fn is_battle(&self, i: usize) -> bool {
        matches!(self.role, Role::Battle(j) if j == i)
    }
}
pub(super) fn player_ready(roots: &Query<&Character>) -> bool {
    roots.iter().any(|r| matches!(r.role, Role::Player) && r.ready)
}

/// Whether a model lies resting: asleep, asked for no other motion, and a battler or a person or thing the map places.
fn rests(asleep: bool, want: usize, role: Role) -> bool {
    asleep && want == 0 && matches!(role, Role::Battle(_) | Role::Npc(_))
}
/// The sleeping battler's resting motion: its own sleep motion where the pack has one, else 0 (its idle, played slowly). `has` says
/// whether a motion's place holds a clip of its own (not the idle standing in).
fn sleep_motion(has: impl Fn(usize) -> bool) -> usize {
    if has(SLEEP) { SLEEP } else { 0 }
}

mod faces;
mod iris;
mod part_shows;
pub(super) use part_shows::part_shows;
pub(super) use iris::{iris_play, iris_scan};
pub(super) use faces::{cry_listen, face_play, face_scan, film_faces, CryHeard, FaceClip};

/// A model posed for a picture that is taken once (portraits.rs): it does not blink, or the picture could keep its eyes shut.
#[derive(Component)]
pub(super) struct StillPicture;

/// An eye part of a Pokemon with a closed step (the importer's `eye_closed` in its material's extras, tools/letsgo/eye_steps.py): the
/// part's own mesh while the eyes are open, and a copy with its picture's cells moved to the closed one while it sleeps.
#[derive(Component)]
pub(super) struct EyeStep {
    by: Vec2,
    open: Handle<Mesh>,
    shut: Option<Handle<Mesh>>,
    /// No shut copy could be made of this part, and that has been said.
    warned: bool,
}
/// A mesh part looked at once for an `eye_closed`.
#[derive(Component)]
pub(super) struct EyeScanned;
impl EyeStep {
    fn new(by: Vec2, open: Handle<Mesh>) -> Self {
        EyeStep { by, open, shut: None, warned: false }
    }
}

/// `eye_closed` of a material's extras text (`{"lg":{... "eye_closed":[du,dv] ...}}`).
fn eye_closed_of(extras: &str) -> Option<Vec2> {
    let v: serde_json::Value = serde_json::from_str(extras).ok()?;
    let a = v["lg"]["eye_closed"].as_array()?;
    Some(Vec2::new(a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32))
}

/// The mesh with every picture coordinate moved by `by`.
fn shifted(mesh: &Mesh, by: Vec2) -> Option<Mesh> {
    use bevy::mesh::VertexAttributeValues;
    let mut m = mesh.clone();
    let Some(VertexAttributeValues::Float32x2(uv)) = m.attribute_mut(Mesh::ATTRIBUTE_UV_0) else { return None };
    for p in uv.iter_mut() {
        p[0] += by.x;
        p[1] += by.y;
    }
    Some(m)
}

/// Opens or closes one eye part: the shut copy of its mesh is made the first time, and the open mesh comes back on waking.
fn set_eyes(step: &mut EyeStep, mesh: &mut Mesh3d, meshes: &mut Assets<Mesh>, shut: bool) {
    if shut {
        if step.shut.is_none() {
            step.shut = meshes.get(&step.open).and_then(|m| shifted(m, step.by)).map(|m| meshes.add(m));
            if step.shut.is_none() && !step.warned {
                step.warned = true;
                let why = if meshes.get(&step.open).is_none() { "its mesh is not held in memory" } else { "its picture coordinates are not two floats" };
                eprintln!("models: eyes stay open: {why}");
            }
        }
        if let Some(h) = &step.shut {
            if mesh.0 != *h {
                mesh.0 = h.clone();
            }
        }
    } else if mesh.0 != step.open {
        mesh.0 = step.open.clone();
    }
}

/// Finds the eye parts of every model once (a part whose material extras name an `eye_closed`).
pub(super) fn eye_scan(mut c: Commands, parts: Query<(Entity, &bevy::gltf::GltfMaterialExtras, &Mesh3d), (Without<EyeStep>, Without<EyeScanned>)>) {
    for (e, extras, mesh) in &parts {
        match extras.value.contains("eye_closed").then(|| eye_closed_of(&extras.value)).flatten() {
            Some(by) => {
                c.entity(e).try_insert(EyeStep::new(by, mesh.0.clone()));
            }
            None => {
                c.entity(e).try_insert(EyeScanned);
            }
        }
    }
}

/// A battler was hit: it is asked for its hurt clip, unless the move's own look asks for one.
/// Whether the fall is taken off a model so that it stands again.
fn stands_up_again(action: Option<(usize, f32)>, acting: bool, gone: bool, down: bool) -> bool {
    !gone && !down && action.is_some_and(|(clip, _)| clip == 5) && !acting
}

#[test]
fn a_fainted_pokemon_stays_down_from_the_end_of_its_fall_to_its_going() {
    // It got up for three pictures between the fall's end and its going (BUG-5e1a7c01).
    assert!(!stands_up_again(Some((5, f32::MAX)), false, false, true), "down and not yet gone");
    assert!(stands_up_again(Some((5, f32::MAX)), false, false, false), "a new one on this side");
}

fn struck(root: &mut Character, made_hurt: bool, now: f32) {
    if !made_hurt {
        root.action = Some((4, now + HURT_SECS));
        root.acting = true;
    }
}

/// Whether a model's body is drawn this picture. A hit hides nothing: FireRed blinks its flat sprite, which on a model empties the
/// picture, and Let's Go's struck Pokemon never goes (BUG-5e1a7baa). The hurt clip and the shut eyes carry the hit.
fn body_visibility(root: &Character, enabled: bool, held: bool) -> Visibility {
    if enabled && root.ready && !root.veiled && !held { Visibility::Inherited } else { Visibility::Hidden }
}

/// BUG-5e1a7baa: after every hit the struck Pokemon was gone four times for four pictures.
#[test]
fn a_struck_pokemon_is_drawn_at_every_picture_and_asked_for_its_hurt_clip() {
    let mut root = Character::new("snorlax", Role::Battle(1));
    root.ready = true;
    struck(&mut root, false, 10.);
    assert!(matches!(root.action, Some((4, _))) && root.acting, "its hurt clip");
    assert_eq!(body_visibility(&root, true, false), Visibility::Inherited, "drawn: nothing of the hit hides it");
}

/// Whether a Pokemon's eyes are shut this moment: a sleeping one's are, wherever it stands; an awake one's for the length of a blink, never while it lies
/// asleep, or attacks, is hurt or faints (those clips may hold their own eyes).
fn eyes_shut(root: &Character, t: f32, seed: u64) -> bool {
    if root.asleep {
        return true;
    }
    // Struck: its face is screwed up while it is hurt.
    if root.motion == 4 || root.action.is_some_and(|(clip, _)| clip == 4) {
        return true;
    }
    !at_a_motion(root) && firered_native_prototype::sleep_look::blinking(t, seed)
}

/// Attacking, hit or fainted: no blink, the eyes are that motion's (a fainted one stays so while its ball takes it in).
fn at_a_motion(root: &Character) -> bool {
    let busy = |clip: usize| (3..=5).contains(&clip);
    root.in_light || busy(root.motion) || root.action.is_some_and(|(clip, _)| busy(clip))
}

/// Every Pokemon with a closed step blinks, each on its own time; a sleeping battler's eyes stay shut and open the moment it wakes.
pub(super) fn sleep_eyes(time: Res<Time>, roots: Query<(Entity, &Character, Has<StillPicture>)>, children: Query<&Children>, mut eyes: Query<(&mut EyeStep, &mut Mesh3d, Option<&faces::FacePart>)>, mut meshes: ResMut<Assets<Mesh>>) {
    let t = time.elapsed_secs();
    for (e, root, posed) in &roots {
        if !root.ready {
            continue;
        }
        // One posed for a picture does not blink; asleep it stays shut in it.
        let shut = if posed { root.asleep } else { eyes_shut(root, t, e.to_bits()) };
        let since = firered_native_prototype::sleep_look::blink_since(t, e.to_bits()).filter(|_| !posed && !at_a_motion(root));
        for d in children.iter_descendants(e) {
            if let Ok((mut step, mut mesh, face)) = eyes.get_mut(d) {
                // A motion that keys its own eyes holds them; asleep, only the sleep clip's own do (they are the shut ones), and
                // sleep shuts them under any other (D-2017).
                if face.is_some_and(|f| if root.asleep { f.sleeps } else { f.held }) {
                    continue;
                }
                // Let's Go's own blink, with its half-shut frame, wherever no motion holds the eyes.
                if let Some(face) = face.filter(|f| f.blinks() && !root.asleep) {
                    let want = since.and_then(|s| face.blink_cell(s)).unwrap_or(&step.open);
                    if mesh.0 != *want {
                        mesh.0 = want.clone();
                    }
                    continue;
                }
                set_eyes(&mut step, &mut mesh, &mut meshes, shut);
            }
        }
    }
}

/// One of the Zs rising over a sleeping battler.
#[derive(Component)]
pub(super) struct SleepZ {
    owner: Entity,
    n: usize,
}

/// Let's Go's Z (the picture of its sleep status effect) rising softly over a sleeping battler, a few at once, each fading in and out;
/// gone the moment it wakes or leaves the stage.
#[allow(clippy::too_many_arguments)]
pub(super) fn sleep_zzz(
    mut c: Commands,
    time: Res<Time>,
    server: Res<AssetServer>,
    catalog: Res<Catalog>,
    roots: Query<(Entity, &Character, &Transform, &Visibility)>,
    mut zs: Query<(Entity, &SleepZ, &mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>), Without<Character>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shared: Local<Option<(Handle<Mesh>, Handle<Image>)>>,
    mut there: Local<Option<bool>>,
) {
    use firered_native_prototype::sleep_look as z;
    if !*there.get_or_insert_with(|| asset_root().join("models/sleep_z.png").is_file()) {
        return;
    }
    let t = time.elapsed_secs();
    // Who sleeps on the stage now: where its feet are, and how tall it stands.
    let sleepers: Vec<(Entity, usize, Vec3, f32, bool)> = roots
        .iter()
        .filter_map(|(e, r, tf, v)| match r.role {
            Role::Battle(i) if r.asleep && r.ready => Some((e, i, tf.translation, catalog.0.get(&r.key).map_or(1., |m| m.height) * tf.scale.y.max(0.01), *v != Visibility::Hidden)),
            _ => None,
        })
        .collect();
    for (e, zn, mut tf, mut vis, material) in &mut zs {
        let Some(&(_, _, feet, height, shown)) = sleepers.iter().find(|s| s.0 == zn.owner) else {
            c.entity(e).despawn();
            continue;
        };
        let (rise, alpha, size) = z::z_at(t, zn.n);
        tf.translation = feet + Vec3::new((0.15 + 0.2 * rise) * height, height * (0.5 + 0.7 * rise), 0.) + Vec3::X * (0.07 * height * (rise * 7. + zn.n as f32 * 2.).sin());
        tf.scale = Vec3::new(size * height, size * height, 1.);
        let visible = if shown && alpha > 0.01 { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != visible {
            *vis = visible;
        }
        if let Some(m) = materials.get_mut(&material.0) {
            m.base_color = Color::srgba(0.86, 0.93, 1.0, alpha * 0.9);
        }
    }
    let (mesh, image) = shared.get_or_insert_with(|| (meshes.add(Rectangle::new(1., 1.)), server.load("models/sleep_z.png"))).clone();
    for &(owner, i, feet, height, _) in &sleepers {
        if zs.iter().any(|(_, zn, ..)| zn.owner == owner) {
            continue;
        }
        for n in 0..z::ZS {
            let material = materials.add(StandardMaterial { base_color: Color::srgba(0.86, 0.93, 1.0, 0.), base_color_texture: Some(image.clone()), unlit: true, alpha_mode: AlphaMode::Blend, double_sided: true, cull_mode: None, ..default() });
            c.spawn((
                SleepZ { owner, n },
                super::billboard::Billboard,
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material),
                Transform::from_translation(feet + Vec3::Y * height).with_scale(Vec3::splat(0.1)),
                Visibility::Hidden,
                RenderLayers::from_layers(&[0, i + 1]),
            ));
        }
    }
}

#[cfg(test)]
mod stands_tests {
    use super::seat_key;

    #[test]
    fn a_seat_s_model_is_its_own_or_the_first_look_of_its_number() {
        let keys = ["tr0027_00_shortpants", "tr0064_00_oldm", "tr0064_00_oldm-ev9999_sleep01_loop", "tr0065_02_oldf", "pikachu"];
        let of = |m| seat_key(m, keys.into_iter());
        assert_eq!(of("tr0065_02_oldf"), Some("tr0065_02_oldf"));
        assert_eq!(of("tr0027_02_shortpants"), Some("tr0027_00_shortpants"));
        assert_eq!(of("tr0064_01_oldm"), Some("tr0064_00_oldm"), "never a clip's own pack");
        assert_eq!(of("bd0001_00_pikachu"), Some("pikachu"));
        assert_eq!(of("tr0059_00_youngm"), None);
    }

    /// The layer's `audience` as audience.py writes it.
    #[test]
    fn a_layer_s_stands_are_read() {
        let layer: firered_native_prototype::world_layer::Layer = serde_json::from_str(
            r#"{"zone":"t","firered":"cerulean_gym","audience":[{"spot":"t:person:1","cell":[2,3],"at":[2.5,1.6,3.5],"facing":"east","model":"tr0027_02_shortpants"}]}"#,
        ).unwrap();
        assert_eq!(layer.audience.len(), 1);
        assert_eq!((layer.audience[0].at, layer.audience[0].model.as_str()), ([2.5, 1.6, 3.5], "tr0027_02_shortpants"));
    }
}

#[cfg(test)]
mod seated_tests {
    use super::*;

    #[test]
    fn one_on_a_chair_or_a_stool_sits_and_one_on_the_floor_or_a_bed_does_not() {
        assert_eq!(seat_under(0.4), Some(0.4), "a chair");
        assert_eq!(seat_under(0.26), Some(0.26), "a stool");
        assert_eq!(seat_under(0.), None, "the floor");
        assert_eq!(seat_under(0.1), None, "a floor cushion");
        assert_eq!(seat_under(0.8), None, "a tall piece");
        assert_eq!(MOTIONS[SIT], "Sit");
        assert_eq!(MOTIONS[super::FLOAT], "Float");
        // A treading model with the clip plays it for standing and walking; talking keeps its own; without the clip nothing changes.
        assert_eq!([0, 1, 2].map(|w| super::swim_motion(w, true, true)), [super::FLOAT; 3]);
        assert_eq!(super::swim_motion(super::TALK, true, true), super::TALK);
        assert_eq!((super::swim_motion(0, true, false), super::swim_motion(1, false, true)), (0, 1));
        let lent = super::model_from_entry(&serde_json::json!({"key": "s", "file": "models/s/s.glb", "float_waist_m": 1.07}));
        assert_eq!(lent.float_waist_m, 1.07);
    }

    /// A made-up chair: a flat seat 0.45 high over one cell, its back standing 0.9 high behind it.
    fn chair() -> Vec<[[f32; 3]; 3]> {
        let plate = |y: f32, z0: f32, z1: f32| [[[2.6, y, z0], [3.4, y, z0], [3.4, y, z1]], [[2.6, y, z0], [3.4, y, z1], [2.6, y, z1]]];
        [plate(0.45, 4.7, 5.4), plate(0.9, 4.6, 4.7), plate(0.02, 4., 6.)].concat()
    }

    #[test]
    fn a_pokemon_the_layer_seats_stands_on_its_seat_and_a_person_without_the_chair_loop_beside_it() {
        assert_eq!(super::seating(true, false), super::Seating::OnTop, "PIKACHU and SEEL of Vermilion's Fan Club");
        assert_eq!(super::seating(false, true), super::Seating::Sit);
        assert_eq!(super::seating(false, false), super::Seating::Beside);
    }
    #[test]
    fn a_sitter_rests_on_the_top_of_his_own_seat() {
        let top = seat_top(&chair(), 3., 5., 0.);
        assert!((top.unwrap() - 0.45).abs() < 1e-5, "the seat, not the back or the floor: {top:?}");
        assert_eq!(seat_top(&chair(), 8., 5., 0.), None, "no seat under the point");
        // His waist stands over the seat as Let's Go's sitters stand over theirs.
        let lift = sit_lift(top, SIT_WAIST);
        assert!((SIT_WAIST + lift - (0.45 + SIT_WAIST - SEAT_TOP)).abs() < 1e-5, "{lift}");
        // A loop that sits high (legs crossed) is let down by its own difference.
        assert!((sit_lift(top, 1.17) - (0.05 + SIT_WAIST - 1.17)).abs() < 1e-5);
        assert_eq!(sit_lift(None, 0.), 0., "nothing known: where the loop holds him");
        let made = super::model_from_entry(&serde_json::json!({"key": "s", "file": "models/s/s.glb", "sit_waist_m": 1.17}));
        assert_eq!(made.sit_waist_m, 1.17);
    }

    #[test]
    fn a_sitter_s_back_is_to_his_chair_s_back() {
        // the made-up chair's back stands north of the seat: he faces south
        assert_eq!(seat_front(&chair(), 3., 5., 0., 0.45), Some((0, 1)));
        let turned: Vec<_> = chair().into_iter().map(|f| f.map(|[x, y, z]| [3. + (5. - z), y, 5. + (x - 3.)])).collect();
        assert_eq!(seat_front(&turned, 3., 5., 0., 0.45), Some((-1, 0)), "its back to the east: he faces west");
        let stool: Vec<_> = chair().into_iter().filter(|f| f[0][1] < 0.5).collect();
        assert_eq!(seat_front(&stool, 3., 5., 0., 0.45), None, "no back: FireRed's way stands");
        // a table before him, its top a hand over the seat, is no back
        let table = [[[2.6, 0.65, 5.4], [3.4, 0.65, 5.4], [3.4, 0.65, 5.5]]];
        assert_eq!(seat_front(&[stool, table.to_vec()].concat(), 3., 5., 0., 0.45), None);
    }

    #[test]
    fn a_sitter_s_hips_are_over_the_middle_of_his_seat() {
        // the made-up chair's seat runs from z 4.7 to 5.4: its middle is 0.05 north of the point
        assert_eq!(onto_seat([0., 0.35], Some((0., 0.27))), (0., 0.), "one drawn on Let's Go's place is not shifted again");
        assert_eq!(onto_seat([0.; 2], Some((0., 0.27))), (0., 0.27));
        assert_eq!(onto_seat([0.; 2], None), (0., 0.));
        let (east, south) = seat_middle(&chair(), 3., 5., 0., 0.45).unwrap();
        assert!(east.abs() < 1e-5 && (south - 0.05).abs() < 1e-5, "{east} {south}");
        // a point at the cell's east side: he moves back over the seat
        let (east, _) = seat_middle(&chair(), 3.3, 5., 0., 0.45).unwrap();
        assert!((east + 0.3).abs() < 1e-5, "{east}");
        assert_eq!(seat_middle(&chair(), 8., 5., 0., 0.45), None);
    }

    /// The fan club's man: his point lies on his sofa's back, and he sits on the seat before it.
    #[test]
    fn a_sitter_whose_point_is_on_the_back_sits_on_the_seat_before_it() {
        assert_eq!(seat_top(&chair(), 3., 4.65, 0.), None, "the back is over the point");
        let seat = seat_at(&chair(), 3., 4.65, 0.).expect("the seat before it");
        let (east, south) = seat.middle.expect("its middle");
        assert!((seat.top - 0.45).abs() < 1e-5 && east.abs() < 1e-5 && (south - 0.4).abs() < 1e-4, "{} {east} {south}", seat.top);
        assert_eq!(seat.front, Some((0, 1)), "his back to the back");
        assert!(seat_at(&chair(), 8., 5., 0.).is_none(), "no seat near");
        let on = seat_at(&chair(), 3., 5., 0.).expect("on his seat");
        assert!((on.middle.expect("middle").1 - 0.05).abs() < 1e-5, "one already on it is where he was");
    }

    #[test]
    fn one_without_a_chair_loop_stands_beside_his_seat() {
        assert_eq!(faced("MOVEMENT_TYPE_FACE_LEFT"), (-1, 0));
        assert_eq!(faced("MOVEMENT_TYPE_LOOK_AROUND"), (0, 1));
        assert_eq!(beside((-1, 0), |_, _| true), (1, 0), "behind the chair first");
        assert_eq!(beside((-1, 0), |x, z| (x, z) == (0, 1)), (0, 1), "else the next free cell");
        assert_eq!(beside((0, 1), |_, _| false), (0, 0), "none free: where he is");
    }

    #[test]
    fn one_whose_layer_says_he_sits_sits_where_he_stands() {
        assert!(is_seated(None, true, true), "a made room: no table of seat heights");
        assert!(!is_seated(None, true, false), "not while he walks");
        assert!(!is_seated(None, false, true), "nobody says so");
        assert!(is_seated(Some(0.4), false, true));
    }

    #[test]
    fn one_who_walks_over_a_chair_is_neither_lowered_nor_seated() {
        assert_eq!(seat_for(0.4, true), Some(0.4));
        assert_eq!(seat_for(0.4, false), None);
    }
}

#[cfg(test)]
mod crossing_tests {
    use super::{map_cut, maps_to_warm};

    fn world() -> firered_native_prototype::World {
        firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap()
    }

    /// BUG-24511ded: a walk over a border is no cut (the warmer's one-a-frame moment is for a moment a hitch cannot be seen).
    #[test]
    fn a_walk_over_a_border_is_no_cut() {
        let w = world();
        assert!(!map_cut(&w, "pallet", "route1", false), "walked into");
        assert!(map_cut(&w, "pallet", "route1", true), "gone through a way (a fade)");
        assert!(map_cut(&w, "pallet", "viridian", false), "not a connection: flown or warped");
        assert!(map_cut(&w, "route1", "home", false));
        assert!(map_cut(&w, "", "pallet", false), "the first map of a run");
    }

    /// BUG-24511ded: the kinds of the map across a near border are warmed before the crossing, not after it.
    #[test]
    fn the_kinds_across_a_near_border_are_warmed_before_the_crossing() {
        let w = world();
        let h = w.map("route1").height() as i32;
        assert_eq!(maps_to_warm(&w, "route1", (10, 3)), ["route1", "viridian"]);
        assert_eq!(maps_to_warm(&w, "route1", (10, h - 3)), ["route1", "pallet"]);
        assert_eq!(maps_to_warm(&w, "route1", (10, h / 2)), ["route1"], "far from both");
    }
}

#[cfg(test)]
mod tests {
    /// D-2172: a person walked over a tree stands that much over its floor.
    #[test]
    fn a_persons_height_is_the_floor_and_what_he_is_lifted_over() {
        assert!((super::person_height(1.81, 3.0, 0.025) - 4.835).abs() < 1e-5);
        assert!((super::person_height(1.81, 0., 0.025) - 1.835).abs() < 1e-5);
    }

    /// BUG-5e1a7b4a: three onlookers stood in the versus shot, one without his head in the picture. None is drawn in any of its frames,
    /// and all are drawn again in the frame after it.
    /// BUG-c6de142b: the route's onlooker stood on EARTHQUAKE's own floor. Only the two sides stand on a move's stage.
    #[test]
    fn only_the_two_sides_stand_on_a_moves_stage() {
        use super::Role;
        for role in [Role::Onlooker(3), Role::Npc(2), Role::Player, Role::Wild(1)] {
            assert!(!super::on_the_stage(&role, true) && super::on_the_stage(&role, false));
        }
        assert!(super::on_the_stage(&Role::Battle(0), true) && super::on_the_stage(&Role::Trainer(0), true));
    }

    #[test]
    fn no_onlooker_is_drawn_in_the_versus_shot_and_all_are_the_frame_after() {
        use super::super::battle_director::View;
        let drawn = |view| (0..3).filter(|_| super::onlooker_shown(true, Some(view), None)).count();
        let frames = [View::Pose, View::Versus, View::Versus, View::Versus, View::Close];
        assert_eq!(frames.map(drawn), [3, 0, 0, 0, 3]);
        assert!(super::onlooker_shown(true, None, None), "a battle with no directed shot");
    }

    /// 2.0.0: the player is drawn by the save's answer. The girl's model where the save is a girl's and it is installed, else RED's.
    #[test]
    fn the_player_is_drawn_by_the_save_s_answer() {
        assert_eq!(super::player_key(false, |_| true), "red", "a boy's game, and every old save");
        assert_eq!(super::player_key(true, |_| true), "green");
        assert_eq!(super::player_key(true, |k| k == "red"), "red", "her model not installed: nothing is missing");
        let table: serde_json::Value = serde_json::from_str(include_str!("../people-models.json")).unwrap();
        assert_eq!((table["player"]["key"].as_str(), table["girl"]["key"].as_str(), table["girl"]["pack"].as_str()),
            (Some(super::PLAYER), Some(super::GIRL), Some("tr0089_00_blue")), "the table Setup reads names both");
    }

    /// Both players' motions are made in the mount's root space, and each model has its own raise off the floor.
    #[test]
    fn her_ride_sits_by_her_own_raise() {
        use bevy::prelude::*;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default())).init_asset::<Scene>();
        let held = [("red", 0.75), ("green", 0.5)].into_iter().map(|(k, lift)| (k.to_string(), super::model_from_entry(&serde_json::json!({"key": k, "file": format!("models/{k}/{k}.glb"), "lift_m": lift})))).collect();
        let catalog = super::Catalog(held, app.world().resource::<AssetServer>().clone());
        assert_eq!(catalog.lift_of(1., "red"), 1.);
        assert_eq!(catalog.lift_of(1., "green"), 1.25, "her raise in the place of his");
    }

    /// The field's one player model is made at start, before a save is loaded: it is made again when the game loaded or begun is a girl's.
    #[test]
    fn the_field_s_player_is_made_again_as_the_save_says() {
        use super::{Catalog, Character, Role};
        use bevy::prelude::*;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default())).init_asset::<Scene>();
        let held = ["red", "green"].into_iter().map(|k| (k.to_string(), super::model_from_entry(&serde_json::json!({"key": k, "file": format!("models/{k}/{k}.glb")})))).collect();
        let catalog = Catalog(held, app.world().resource::<AssetServer>().clone());
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let intro = firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let mut game = firered_native_prototype::Game::new_game(&world, &intro);
        let session = crate::persistence::Session::new_game_made(&mut game, &world, 7).unwrap();
        app.insert_resource(catalog).insert_resource(session).add_systems(Update, super::dress_player);
        app.world_mut().spawn(Character::new("red", Role::Player));
        let drawn = |app: &mut App| {
            app.update();
            app.update();
            let w = app.world_mut();
            w.query::<&Character>().iter(w).map(|c| c.key.clone()).collect::<Vec<_>>()
        };
        assert_eq!(drawn(&mut app), ["red"]);
        app.world_mut().resource_mut::<crate::persistence::Session>().state.girl = true;
        assert_eq!(drawn(&mut app), ["green"], "a girl's game: hers, and RED's is gone");
        app.world_mut().resource_mut::<crate::persistence::Session>().state.girl = false;
        assert_eq!(drawn(&mut app), ["red"], "a boy's save loaded after hers");
    }

    /// ssanne-stair-block: the step before a flight wears the pixels its first tread shows, not the flight's whole picture (planks and a white
    /// rail in one).
    #[test]
    fn a_stairs_step_wears_the_strip_its_first_tread_shows() {
        // two treads (the lowest at 0.2 reads v 0.89 to 0.99 of the file), and the small foot of a post under them
        let quads: [([f32; 2], f32, [[f32; 2]; 2]); 3] = [([1.0, 0.25], 0.2, [[0.0, 0.89], [0.7, 0.99]]), ([1.0, 0.25], 0.4, [[0.0, 0.43], [0.7, 0.51]]), ([0.05, 0.05], 0.0, [[0.9, 0.2], [0.95, 0.3]])];
        let (mut pos, mut uv) = (Vec::new(), Vec::new());
        for ([w, d], y, [lo, hi]) in quads {
            for (x, z, u, v) in [(0., 0., lo[0], lo[1]), (w, 0., hi[0], lo[1]), (w, d, hi[0], hi[1]), (0., 0., lo[0], lo[1]), (w, d, hi[0], hi[1]), (0., d, lo[0], hi[1])] {
                pos.extend([x, y, z].into_iter().flat_map(f32::to_le_bytes));
                uv.extend([u, v].into_iter().flat_map(f32::to_le_bytes));
            }
        }
        let json = serde_json::json!({"asset": {"version": "2.0"},
            "accessors": [{"bufferView": 0, "componentType": 5126, "count": 18, "type": "VEC3", "min": [0, 0, 0], "max": [1, 0.4, 0.25]},
                          {"bufferView": 1, "componentType": 5126, "count": 18, "type": "VEC2"}],
            "bufferViews": [{"byteOffset": 0, "byteLength": pos.len()}, {"byteOffset": pos.len(), "byteLength": uv.len()}],
            "materials": [{"name": "stairs01", "extras": {"lg": {"shader": "FieldObjectShader_room", "kind": 0}}}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "TEXCOORD_0": 1}, "material": 0}]}]});
        let mut j = serde_json::to_vec(&json).unwrap();
        while j.len() % 4 != 0 {
            j.push(b' ');
        }
        let mut b = b"glTF".to_vec();
        for n in [2u32, (28 + j.len() + pos.len() + uv.len()) as u32, j.len() as u32] {
            b.extend_from_slice(&n.to_le_bytes());
        }
        b.extend_from_slice(b"JSON");
        b.extend_from_slice(&j);
        b.extend_from_slice(&((pos.len() + uv.len()) as u32).to_le_bytes());
        b.extend_from_slice(b"BIN\0");
        b.extend(pos.into_iter().chain(uv));
        assert_eq!(super::tread_material(&b), Some((0, Some([[0.0, 0.89], [0.7, 0.99]]))));
        assert!(super::super::letsgo_material::turns_material(&b, 0, "letsgo/rooms/ssanne_b1f_corridor_stairs_up.glb"), "a room's own picture is read from the bottom");
    }

    #[test]
    fn a_stairs_step_takes_the_treads_material() {
        // a piece of two parts: its side wall (tall and narrow) and its treads (the widest level face)
        let json = br#"{"asset":{"version":"2.0"},"accessors":[{"min":[0.8,0.0,-1.5],"max":[1.0,1.9,1.3]},{"min":[-1.0,0.0,-1.5],"max":[0.8,1.3,1.2]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"material":0},{"attributes":{"POSITION":1},"material":2}]}]}"#;
        let mut j = json.to_vec();
        while j.len() % 4 != 0 {
            j.push(b' ');
        }
        let mut b = b"glTF".to_vec();
        for n in [2u32, (20 + j.len()) as u32, j.len() as u32] {
            b.extend_from_slice(&n.to_le_bytes());
        }
        b.extend_from_slice(b"JSON");
        b.extend_from_slice(&j);
        assert_eq!(super::tread_material(&b).map(|x| x.0), Some(2));
        assert_eq!(super::tread_material(b"glTF"), None);
    }

    /// D-1272: a battle stops the clips of the field's people and followers and the player, never the battle's own models, and never the wild
    /// Pokemon that roam beside it: their idle and walk clips play on.
    #[test]
    fn a_battle_holds_every_clip_but_the_battles_own_and_the_wild_ones() {
        use super::{held_by_battle, Role};
        for role in [Role::Wild(1), Role::Battle(0), Role::Trainer(1)] {
            assert!(!held_by_battle(role, true) && !held_by_battle(role, false));
        }
        for role in [Role::Player, Role::Npc(3), Role::Follower, Role::Mount, Role::FieldMove] {
            assert!(held_by_battle(role, true) && !held_by_battle(role, false));
        }
    }

    /// BUG-26f13216: the camera, the models' systems and the HUD ask a mount's model file every frame the player rides or surfs; the file system is
    /// asked once for each path, the answer kept (a missing file stays missing, as the catalog says).
    #[test]
    fn a_mounts_model_file_is_asked_of_the_file_system_once() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let asked = AtomicUsize::new(0);
        let cache = std::sync::Mutex::new(None);
        let exists = |p: &str| {
            asked.fetch_add(1, Ordering::SeqCst);
            p.ends_with("lapras.glb")
        };
        for _ in 0..5 {
            assert!(super::cached_is_file(&cache, "models/lapras/lapras.glb", &exists));
            assert!(!super::cached_is_file(&cache, "models/missing/missing.glb", &exists));
        }
        assert_eq!(asked.load(Ordering::SeqCst), 2, "one question for each of the two paths, not ten");
    }

    #[test]
    fn a_water_record_gives_both_colours_the_picture_and_the_cells_and_each_missing_one_is_named() {
        let ok = serde_json::json!({"texture": "t.png", "cells": 6.0, "color": [0.25, 0.5, 1.0], "net_color": [0.9, 0.9, 0.9]});
        let (body, net, texture, cells) = super::water_record(&ok).unwrap();
        assert_eq!(body, bevy::prelude::Color::linear_rgb(0.25, 0.5, 1.0));
        assert_eq!(net, bevy::prelude::Color::linear_rgb(0.9, 0.9, 0.9));
        assert_eq!((texture.as_str(), cells), ("t.png", 6.0));
        // D-1389: a record may name the water's bed; an old one has none
        assert_eq!(super::water_bed(&ok), None);
        assert_eq!(super::water_bed(&serde_json::json!({"bed": "b.png"})).as_deref(), Some("b.png"));
        for (what, key, rec) in [
            ("no colour", "`color`", serde_json::json!({"texture": "t.png", "cells": 6.0, "net_color": [0.9, 0.9, 0.9]})),
            ("no net colour", "`net_color`", serde_json::json!({"texture": "t.png", "cells": 6.0, "color": [0.25, 0.5, 1.0]})),
            ("two numbers", "`color`", serde_json::json!({"texture": "t.png", "cells": 6.0, "color": [0.25, 0.5], "net_color": [0.9, 0.9, 0.9]})),
            ("a word", "`color`", serde_json::json!({"texture": "t.png", "cells": 6.0, "color": [0.25, "x", 1.0], "net_color": [0.9, 0.9, 0.9]})),
            ("no picture", "`texture`", serde_json::json!({"cells": 6.0, "color": [0.25, 0.5, 1.0], "net_color": [0.9, 0.9, 0.9]})),
            ("no cells", "`cells`", serde_json::json!({"texture": "t.png", "color": [0.25, 0.5, 1.0], "net_color": [0.9, 0.9, 0.9]})),
        ] {
            let e = super::water_record(&rec).unwrap_err();
            assert!(e.starts_with("the water record") && e.contains(key), "{what}: {e}");
        }
    }
    use super::bow_clip_frame;

    /// A part as a loaded model brings it (the material's extras as the maker writes them beside its mesh) is found and blinks.
    #[test]
    fn a_part_with_the_makers_extras_is_found_and_blinks() {
        use super::{eye_scan, sleep_eyes, Character, EyeStep, Role};
        use bevy::prelude::*;
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>().init_resource::<Time>().add_systems(Update, (eye_scan, sleep_eyes).chain());
        let eye = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[2.5f32, -0.9], [3.4, -0.9], [2.5, -0.8]]);
        let open = app.world_mut().resource_mut::<Assets<Mesh>>().add(eye);
        let extras = bevy::gltf::GltfMaterialExtras { value: r#"{"lg":{"kind":8,"eye_closed":[1.0,-0.5]}}"#.into() };
        let mut character = Character::new("ivysaur", Role::Battle(0));
        character.ready = true;
        let part = app.world_mut().spawn((extras, Mesh3d(open.clone()))).id();
        let root = app.world_mut().spawn(character).id();
        app.world_mut().entity_mut(root).add_child(part);
        app.update();
        assert!(app.world().get::<EyeStep>(part).is_some(), "the part is found by its extras");
        let seed = root.to_bits();
        let at = (0..1200u32).map(|f| f as f32 / 120.).find(|&t| firered_native_prototype::sleep_look::blinking(t, seed)).unwrap();
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(at + 0.001));
        app.update();
        assert_ne!(app.world().get::<Mesh3d>(part).unwrap().0, open, "it blinks");
    }

    /// A sleeping battler's eye state is closed, and it is open again the moment it wakes: through the system that runs in the game,
    /// on a model whose eye part carries the importer's closed step. Closed, the eye's picture coordinates sit the step along (the
    /// eye01 clip's cell of the lowered lid); open, the part's own mesh is back, untouched.
    #[test]
    fn a_sleeping_battlers_eyes_close_and_open_again_on_waking() {
        use super::{sleep_eyes, Character, EyeStep, Role};
        use bevy::prelude::*;
        use bevy::mesh::VertexAttributeValues;
        let uv_of = |m: &Mesh| match m.attribute(Mesh::ATTRIBUTE_UV_0) {
            Some(VertexAttributeValues::Float32x2(uv)) => uv.clone(),
            _ => panic!("no uv"),
        };
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>().init_resource::<Time>().add_systems(Update, sleep_eyes);
        let eye = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[1.0f32, 0.9], [1.25, 0.9], [1.0, 1.0]]);
        let open = app.world_mut().resource_mut::<Assets<Mesh>>().add(eye);
        let mut character = Character::new("pikachu", Role::Battle(0));
        character.ready = true;
        let part = app.world_mut().spawn((EyeStep::new(Vec2::new(0., -0.5), open.clone()), Mesh3d(open.clone()))).id();
        let root = app.world_mut().spawn(character).id();
        app.world_mut().entity_mut(root).add_child(part);
        let shown = |app: &mut App| app.world().get::<Mesh3d>(part).unwrap().0.clone();
        let uv = |app: &App, h: &Handle<Mesh>| uv_of(app.world().resource::<Assets<Mesh>>().get(h).unwrap());
        // Awake: its own mesh.
        app.update();
        assert_eq!(shown(&mut app), open);
        // Asleep: a copy whose cells moved down the sheet by the step; the original's coordinates stay as they were.
        app.world_mut().get_mut::<Character>(root).unwrap().asleep = true;
        app.update();
        let shut = shown(&mut app);
        assert_ne!(shut, open, "the eyes are shut while it sleeps");
        let moved = uv(&app, &shut);
        for (got, want) in moved.iter().zip([[1.0f32, 0.4], [1.25, 0.4], [1.0, 0.5]]) {
            assert!((got[0] - want[0]).abs() < 1e-5 && (got[1] - want[1]).abs() < 1e-5, "{moved:?}");
        }
        assert_eq!(uv(&app, &open), vec![[1.0, 0.9], [1.25, 0.9], [1.0, 1.0]]);
        // It wakes: the open mesh at once.
        app.world_mut().get_mut::<Character>(root).unwrap().asleep = false;
        app.update();
        assert_eq!(shown(&mut app), open, "the eyes open the moment it wakes");
        // Awake it blinks: at the first moment its own time says so the eyes are the shut copy, and open again after the blink.
        let seed = root.to_bits();
        let at = (0..1200u32).map(|f| f as f32 / 120.).find(|&t| firered_native_prototype::sleep_look::blinking(t, seed)).unwrap();
        assert!(at > 0., "not at the start, which was looked at above");
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(at + 0.001));
        app.update();
        assert_eq!(shown(&mut app), shut, "it blinks");
        // An attack holds its own eyes: no blink over it.
        app.world_mut().get_mut::<Character>(root).unwrap().motion = 3;
        app.update();
        assert_eq!(shown(&mut app), open);
        app.world_mut().get_mut::<Character>(root).unwrap().motion = 0;
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(firered_native_prototype::sleep_look::BLINK_SECONDS + 0.01));
        app.update();
        assert_eq!(shown(&mut app), open, "and the blink is over");
        // Struck, it screws up its face: its eyes are shut for as long as it is hurt (BUG-5e1a7baa).
        app.world_mut().get_mut::<Character>(root).unwrap().motion = 4;
        app.update();
        assert_eq!(shown(&mut app), shut, "hurt");
        app.world_mut().get_mut::<Character>(root).unwrap().motion = 0;
        app.update();
        assert_eq!(shown(&mut app), open);
        // The SNORLAX FireRed places asleep is asleep from the moment it is made, and rests as a sleeping battler does; a follower,
        // a wild one or another placed Pokemon is not (people_models::lies_asleep).
        assert!(Character::new("snorlax", Role::Npc(10)).asleep, "the sleeping SNORLAX of Routes 12 and 16");
        assert!(!Character::new("snorlax", Role::Follower).asleep && !Character::new("chansey", Role::Npc(3)).asleep);
        assert!(super::rests(true, 0, Role::Npc(10)) && super::rests(true, 0, Role::Battle(0)));
        assert!(!super::rests(true, 1, Role::Npc(10)) && !super::rests(false, 0, Role::Npc(10)) && !super::rests(true, 0, Role::Follower));
        // And sleeps again: the same shut copy.
        app.world_mut().get_mut::<Character>(root).unwrap().asleep = true;
        app.update();
        assert_eq!(shown(&mut app), shut);
        // The importer's extras text names the step; a motion of its own beats a slowed idle.
        assert_eq!(super::eye_closed_of(r#"{"lg":{"kind":3,"eye_closed":[0.0,-0.5]}}"#), Some(Vec2::new(0., -0.5)));
        assert_eq!(super::eye_closed_of(r#"{"lg":{"kind":3}}"#), None);
        assert_eq!(super::sleep_motion(|m| m == super::SLEEP), super::SLEEP);
        assert_eq!(super::sleep_motion(|_| false), 0);
    }

    /// People are never seen as blocks while their model loads. Through the real pieces: a person whose model file is still being
    /// read draws no block and the arrival fade holds for it (and lifts at its own longest hold); once the asset server says the load
    /// FAILED (`watch_loads`), the block is drawn and nothing waits.
    #[test]
    fn a_loading_person_draws_no_block_and_holds_the_fade_and_a_failed_one_draws_the_block() {
        use super::{watch_loads, Character, Load, Role};
        use crate::{fade, presentation::block_shown};
        use bevy::prelude::*;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.init_asset::<Scene>();
        app.add_systems(Update, watch_loads);
        let handle: Handle<Scene> = app.world().resource::<AssetServer>().load("no-such-person.glb#Scene0");
        let person = app.world_mut().spawn((Character::new("no-such-person", Role::Npc(1)), SceneRoot(handle))).id();
        let state = |app: &App| app.world().get::<Character>(person).unwrap().load();
        let waiting = |app: &mut App| { let w = app.world_mut(); w.query::<&Character>().iter(&*w).filter(|c| c.person_pending()).count() };
        // Loading: no block, and the fade is held for it until its own longest hold.
        assert_eq!(state(&app), Load::Pending);
        assert!(!block_shown(true, Some(state(&app))), "no block while the model loads");
        let n = waiting(&mut app);
        assert_eq!(n, 1);
        assert!(!fade::lifts(2, 0.1, n), "the dark waits for the person");
        assert!(fade::lifts(2, fade::MODELS_HOLD_MAX, n), "but never past its own longest hold");
        assert!(fade::lifts(2, 0.1, 0), "a room with nobody loading is not slowed");
        // Failed: the file is not there, so the load fails and the block stands in.
        // (waits for the event, not a count of tries: the asset server's threads report it when the machine lets them)
        let asked = std::time::Instant::now();
        while state(&app) != Load::Failed && asked.elapsed() < std::time::Duration::from_secs(180) {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(state(&app), Load::Failed, "the asset server reports the missing model");
        assert!(block_shown(true, Some(state(&app))), "a failed load draws the block");
        assert_eq!(waiting(&mut app), 0, "nothing waits for it");
        assert!(block_shown(true, None) && block_shown(false, Some(Load::Ready)), "no model, or models off: the block as today");
        assert!(!block_shown(true, Some(Load::Ready)), "a loaded model hides it");
    }

    /// FireRed's bow is 8 frames down, 32 held, 8 up: the clip is at its start at 0, at its deepest pose from 8 to 40, and at its
    /// end at 48, never going back on its way.
    #[test]
    fn the_bow_clip_goes_down_in_8_holds_its_deepest_pose_for_32_and_comes_up_in_8() {
        assert_eq!(bow_clip_frame(0.), 0.);
        assert_eq!(bow_clip_frame(8.), 30.);
        assert_eq!(bow_clip_frame(24.), 30.);
        assert_eq!(bow_clip_frame(39.9), 30.);
        assert!(bow_clip_frame(44.) > 39. && bow_clip_frame(44.) < 70.);
        assert_eq!(bow_clip_frame(48.), 70.);
        let frames: Vec<f32> = (0..=48).map(|f| bow_clip_frame(f as f32)).collect();
        assert!(frames.windows(2).all(|w| w[1] >= w[0]), "the clip is only ever played forward");
    }

    /// held-map-set (12-09 stutter run): the scene files' meshes go to the render world a budget a frame, the player's own map whole and
    /// first, then the drawn maps in the order held (nearest first), at least one a frame; a map let go gets none; no budget, all of them.
    #[test]
    fn the_meshes_go_to_the_render_world_nearest_first_within_the_budget() {
        use super::handover_pick;
        let order: Vec<String> = ["route3", "route4", "pewter", "cerulean", "route2"].map(String::from).to_vec();
        let waiting = [("cerulean", 3), ("route3", 5), ("pewter", 2), ("route4", 2), ("viridian", 1), ("route3", 4), ("route4", 2)];
        // The player's map whole (9 bytes past a budget of 4), nothing else that frame.
        assert_eq!(handover_pick(&waiting, "route3", &order, &[], Some(4)), vec![1, 5]);
        // Standing on Route 2: Route 3's meshes first, then Route 4's, until the budget is used up.
        assert_eq!(handover_pick(&waiting, "route2", &order, &[], Some(10)), vec![1, 5, 3]);
        // One a frame even when that one is past the budget; a map not drawn (Viridian) never.
        assert_eq!(handover_pick(&waiting[..1], "route2", &order, &[], Some(1)), vec![0]);
        assert_eq!(handover_pick(&waiting[4..5], "route2", &order, &[], Some(100)), Vec::<usize>::new());
        // No budget (the cover is up, or a door's darkness): every drawn map's.
        assert_eq!(handover_pick(&waiting, "route2", &order, &[], None), vec![0, 1, 2, 3, 5, 6]);
    }

    /// held-map-set (hms-stutter4, 12-09): a way through's darkness waits for the meshes handed over in it until they are on the GPU: while a
    /// drawn map's mesh is held back, and until the render world's report two extracts after the hand-over says nothing waits.
    #[test]
    fn the_darkness_waits_for_the_meshes_handed_over_until_they_are_on_the_gpu() {
        use crate::gpu_uploads::GpuUploads;
        use super::MeshHandover;
        let at = |extracts, busy, held_back| GpuUploads { render_side: true, extracts, busy, held_back, ..Default::default() };
        assert!(!MeshHandover::default().on_the_way(&at(5, false, 0)), "nothing handed over: nothing to wait for");
        assert!(MeshHandover::default().on_the_way(&at(5, false, 2)), "a drawn map's mesh still held back");
        let given = MeshHandover { waiting: Vec::new(), given_at: Some(10) };
        assert!(given.on_the_way(&at(10, false, 0)), "handed over this frame: not extracted yet");
        assert!(given.on_the_way(&at(11, false, 0)), "extracted, its prepare not reported yet");
        assert!(given.on_the_way(&at(12, true, 0)), "the prepare used its whole budget: some may still wait");
        assert!(!given.on_the_way(&at(12, false, 0)), "on the GPU");
    }

    /// held-map-set: `give_meshes` on a real app and a real `Assets<Mesh>`: the player's map's meshes go to the render world whole, the
    /// other drawn maps' within the budget (at least one a frame), a map not drawn waits and is not counted as held back, it goes when its
    /// map is drawn again (no second `Added` comes for it), a mesh whose asset is gone leaves the list, and `given_at` is the extract
    /// number of the last hand-over.
    #[test]
    fn the_meshes_wait_for_their_map_and_go_to_the_render_world_on_a_real_app() {
        use super::{give_meshes, MeshHandover, SceneResidency};
        use crate::gpu_uploads::GpuUploads;
        use bevy::asset::RenderAssetUsages;
        use bevy::prelude::{App, AssetApp, AssetPlugin, Assets, Mesh, MinimalPlugins, Rectangle, Update};
        use bevy::render::render_asset::RenderAssetBytesPerFrame;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<Mesh>();
        app.insert_resource(SceneResidency { now: vec!["route1".into(), "pallet".into()], for_map: "route1".into(), ..Default::default() });
        app.insert_resource(RenderAssetBytesPerFrame::new(1));
        app.insert_resource(GpuUploads { extracts: 7, ..Default::default() }).init_resource::<MeshHandover>();
        app.add_systems(Update, give_meshes);
        // (the handles are held as a scene's entities hold them: an asset with no handle left is freed at the next frame's start)
        let add = |app: &mut App, map: &str| {
            let mut m = Mesh::from(Rectangle::new(1., 1.));
            m.asset_usage = RenderAssetUsages::MAIN_WORLD;
            let bytes = m.get_vertex_buffer_size();
            let h = app.world_mut().resource_mut::<Assets<Mesh>>().add(m);
            app.world_mut().resource_mut::<MeshHandover>().waiting.push((h.id(), map.into(), bytes));
            h
        };
        let usage = |app: &App, h: &bevy::prelude::Handle<Mesh>| app.world().resource::<Assets<Mesh>>().get(h).map(|m: &Mesh| m.asset_usage);
        let (own1, own2, near, far) = (add(&mut app, "route1"), add(&mut app, "route1"), add(&mut app, "pallet"), add(&mut app, "viridian"));
        app.update();
        // The player's map whole, past the budget of one byte; nothing else that frame; Viridian (not drawn) waits and is not counted.
        assert_eq!([usage(&app, &own1), usage(&app, &own2)], [Some(RenderAssetUsages::default()); 2]);
        assert_eq!([usage(&app, &near), usage(&app, &far)], [Some(RenderAssetUsages::MAIN_WORLD); 2]);
        assert_eq!(app.world().resource::<GpuUploads>().held_back, 1, "Pallet's mesh is held back; Viridian's is not a drawn map's");
        assert_eq!(app.world().resource::<MeshHandover>().given_at, Some(7));
        app.world_mut().resource_mut::<GpuUploads>().extracts = 8;
        app.update();
        // One a frame though it is past the budget.
        assert_eq!(usage(&app, &near), Some(RenderAssetUsages::default()));
        assert_eq!(app.world().resource::<GpuUploads>().held_back, 0);
        assert_eq!(app.world().resource::<MeshHandover>().given_at, Some(8));
        assert_eq!(usage(&app, &far), Some(RenderAssetUsages::MAIN_WORLD), "a map not drawn keeps waiting");
        // Viridian is drawn again: its mesh, still loaded, goes.
        app.world_mut().resource_mut::<SceneResidency>().now.push("viridian".into());
        app.update();
        assert_eq!(usage(&app, &far), Some(RenderAssetUsages::default()));
        assert!(app.world().resource::<MeshHandover>().waiting.is_empty());
        // A waiting mesh whose asset is gone (its last handle dropped: its scene was let go) leaves the list.
        let gone = add(&mut app, "viridian");
        drop(gone);
        app.world_mut().resource_mut::<SceneResidency>().now.clear();
        app.update();
        assert!(app.world().resource::<MeshHandover>().waiting.is_empty());
    }

    use super::{edge_cells, fit_levels, EdgePair, Heights, portrait_moment, turn_envelope, stride_speeds, foe_trainer_key_in, npc_key};

    /// The foe's trainer: the field person's model, else the picture's, else nobody; a model that is not made is absent at
    /// each step (the person's missing model no longer hides the picture's).
    #[test]
    fn the_foe_trainer_s_model_is_the_person_s_else_the_picture_s_else_nobody() {
        let pic = firered_native_prototype::people_models::pic_key("TRAINER_PIC_BUG_CATCHER").expect("the table's bug catcher");
        let person = ["OBJ_EVENT_GFX_BOY", "OBJ_EVENT_GFX_BUG_CATCHER"].into_iter().find(|g| npc_key(g).is_some_and(|k| k != pic)).expect("a person with a model of its own");
        let specs = [person, "TRAINER_PIC_BUG_CATCHER"];
        assert_eq!(foe_trainer_key_in(&specs, |_| true), npc_key(person), "the person's model first");
        assert_eq!(foe_trainer_key_in(&specs, |k| k == pic), Some(pic), "the person's not made: the picture's");
        assert_eq!(foe_trainer_key_in(&specs, |_| false), None, "neither made: nobody");
        assert_eq!(foe_trainer_key_in(&specs[1..], |k| k == pic), Some(pic), "no person: the picture's");
        assert_eq!(foe_trainer_key_in(&[], |_| true), None);
    }

    /// One key rule for a kind's model (the planner's ruling after #172): for all 386 kinds of the battle data, the
    /// key from the kind's name (battle::kind_key_of, what the battle, the show, the wild warming and the roaming
    /// models use) is the models' key from its SPECIES_ constant (species_key); MR. MIME, FARFETCH'D and both
    /// NIDORANs included. Every wild slot's kind (the wild warming's key) and roaming model key is a kind's key too.
    #[test]
    fn every_kind_s_name_gives_the_models_key() {
        use firered_native_prototype::battle::kind_key_of;
        let core = firered_native_prototype::core::Data::source();
        let battle = firered_native_prototype::battle::Data::source();
        let mut ids = std::collections::BTreeSet::new();
        for kind in battle.species.iter().filter(|s| !s.name.ends_with("_Alola")) {
            let id = core.ids[&format!("SPECIES_{}", kind.name.to_ascii_uppercase())];
            assert_eq!(kind_key_of(&kind.name), super::species_key(&core, id), "{}", kind.name);
            ids.insert(id);
        }
        assert_eq!(ids, (1..=251).chain(277..=411).collect(), "the 386 kinds of FireRed's table");
        for (name, key) in [("Mr_Mime", "mr_mime"), ("Farfetchd", "farfetchd"), ("Nidoran_F", "nidoran_f"), ("Nidoran_M", "nidoran_m")] {
            assert_eq!(kind_key_of(name), key);
        }
        // The wild tables hold kinds past Kanto's 151 (the Sevii Islands' SLUGMA): every kind's key.
        let keys: std::collections::BTreeSet<String> =
            core.ids.iter().filter(|(k, _)| k.starts_with("SPECIES_")).map(|(_, &id)| super::species_key(&core, id)).collect();
        let wild = firered_native_prototype::encounter::Data::source();
        for map in wild.encounters.values() {
            for slot in map.land.iter().flat_map(|l| &l.slots) {
                for name in slot.kinds(true) {
                    assert!(keys.contains(&kind_key_of(name)), "wild {name}");
                    assert!(keys.contains(&super::super::roaming::model_key(name)), "roaming {name}");
                }
            }
        }
    }

    /// No place lower-cases a kind's name to make a key: every one calls battle::kind_key_of. A line that does is
    /// allowed only when marked kind-key-source (the rule itself, a test's own expected key), or not-a-kind-key when
    /// the lower case makes something else than a model key (a script label's spelling).
    #[test]
    fn no_kind_s_name_is_lower_cased_into_a_key_by_hand() {
        let mut found = Vec::new();
        for entry in ["src", "app-base/src"].iter().flat_map(|d| std::fs::read_dir(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join(d)).unwrap()) {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for (n, line) in text.lines().enumerate() {
                let lower = line.to_ascii_lowercase();
                let lowers = ["to_lowercase()", "to_ascii_lowercase()"].iter().any(|l| line.contains(l));
                let kind = ["species", "kind"].iter().any(|k| lower.contains(k));
                if lowers && kind && !["kind-key-source", "not-a-kind-key"].iter().any(|m| line.contains(m)) && !line.trim_start().starts_with("//") {
                    found.push(format!("{}:{}: {}", path.file_name().unwrap().to_string_lossy(), n + 1, line.trim()));
                }
            }
        }
        assert!(found.is_empty(), "a kind's name lower-cased by hand: {found:?}");
    }
    /// FT-9: the turning envelope comes from the import; an older import, or one that is not a cylinder, has none.
    #[test]
    fn the_turning_envelope_comes_from_the_import() {
        let j = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
        assert_eq!(turn_envelope(&j(r#"{"turn_radius_m": 0.5, "turn_low_m": 0.8, "turn_high_m": 1.4}"#)), Some((0.5, 0.8, 1.4)));
        assert_eq!(turn_envelope(&j(r#"{"turn_radius_m": 0.5, "turn_low_m": 0.8}"#)), None, "an import from before FT-9");
        assert_eq!(turn_envelope(&j(r#"{"turn_radius_m": 0.0, "turn_low_m": 0.0, "turn_high_m": 1.0}"#)), None);
        assert_eq!(turn_envelope(&j(r#"{"turn_radius_m": 0.5, "turn_low_m": 1.0, "turn_high_m": 1.0}"#)), None);
        assert_eq!(turn_envelope(&j(r#"{"turn_radius_m": null, "turn_low_m": 0.0, "turn_high_m": 1.0}"#)), None);
    }
    /// 0.18.0: the manifest's `clip_warp` is a curve the importer made for a clip that slides; anything else plays the clip as it is.
    #[test]
    fn a_clip_warp_is_read_only_when_it_is_a_curve() {
        let j = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
        let w = super::clip_warps(&j(r#"[null, {"dur": 1.2, "knots": [[0,0],[0.7,0.5],[1,1]]}, {"dur": 1.0, "knots": [[0,0],[1,1]]}]"#));
        assert!(w[0].is_none() && w[1].is_some() && w[2].is_none(), "Run's curve has too few knots; Idle has none");
        assert!((w[1].as_ref().unwrap().clip_fraction(0.7) - 0.5).abs() < 1e-6);
        assert!(super::clip_warps(&j(r#"{}"#)).iter().all(Option::is_none), "an import from before it");
        assert!(super::clip_warps(&j(r#"[null, {"dur": "x", "knots": 3}]"#)).iter().all(Option::is_none));
    }
    /// foot-slide-rate: the manifest's `clip_rate` is the highest rate a clip may be played at; missing, short, zero, negative and text entries are "none".
    #[test]
    fn a_clip_rate_is_read_only_when_it_is_a_usable_number() {
        let j = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
        assert_eq!(super::clip_rates(&j(r#"[0, 0, 4.95]"#)), [0., 0., 4.95]);
        assert_eq!(super::clip_rates(&j(r#"{}"#)), [0.; 3], "an import from before it");
        assert_eq!(super::clip_rates(&j(r#"[0, "x", -1.0]"#)), [0.; 3]);
        assert_eq!(super::clip_rates(&j(r#"[0, 6.5]"#)), [0., 6.5, 0.]);
        let entry = j(r#"{"file": "models/ariados/ariados.glb", "clip_rate": [0, 0, 4.95]}"#);
        assert_eq!(super::model_from_entry(&entry).legs.edge, [0., 0., 4.95], "the catalog holds it");
    }
    /// foot-hop: the manifest's `hop_over` is a pace in tiles a second; missing, zero, negative and text are "none".
    #[test]
    fn a_hop_over_is_read_only_when_it_is_a_usable_pace() {
        let j = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
        assert_eq!(super::hop_over_pace(&j("3.733")), 3.733);
        for none in ["0", "-1.0", "\"x\"", "null", "[3.7]", "1e39"] {
            assert_eq!(super::hop_over_pace(&j(none)), 0., "{none}");
        }
        let entry = j(r#"{"file": "models/nincada/nincada.glb", "hop_over": 3.733}"#);
        assert_eq!(super::model_from_entry(&entry).legs.hop_over, 3.733, "the catalog holds it");
        assert_eq!(super::model_from_entry(&j(r#"{"file": "models/x/x.glb"}"#)).legs.hop_over, 0., "an import from before it");
    }
    /// BUG-5e1a7b55: the catalog reads each clip's length and its stretches off the ground, carried into the walk's phase by the clip's
    /// curve; an import from before them has none.
    #[test]
    fn a_clip_air_is_read_into_the_walk_s_phase() {
        let j = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
        let entry = j(r#"{"file": "models/x/x.glb", "stride_speed": [0, 0.7, 1.9], "clip_s": [0, 1.0, 0.4], "clip_air": [null, [], [[0.25, 0.5], [0.9, 1.15]]],
            "clip_warp": [null, null, {"dur": 0.4, "knots": [[0,0],[0.5,0.25],[1,1]]}]}"#);
        let legs = super::model_from_entry(&entry).legs;
        assert_eq!((legs.dur, legs.measured), ([0., 1.0, 0.4], [false, true, true]));
        let air = legs.air.expect("told");
        assert!(air[1].is_empty() && air[2].len() == 2, "{air:?}");
        // the curve shows a quarter of the clip at half the phase
        assert!((air[2][0].0 - 0.5).abs() < 1e-5 && (air[2][0].1 - 2. / 3.).abs() < 1e-4, "{air:?}");
        assert!(air[2][1].1 > 1., "a stretch over the end goes on past one: {air:?}");
        assert_eq!(super::model_from_entry(&j(r#"{"file": "models/x/x.glb"}"#)).legs.air, None, "an import from before it");
        let held = |key: &str| super::model_from_entry(&j(&format!(r#"{{"file": "models/x/x.glb", "key": "{key}"}}"#))).legs.held;
        assert_eq!((held("pikachu"), held("pikachu_rock_star"), held("pichu")), (true, true, false), "PIKACHU's leap is the film's");
    }
    /// reports/model-parts-census: Pidgey's folded wings are drawn in a battle and not behind RED; a juggler's balls the other way.
    #[test]
    fn a_part_is_hidden_by_the_mark_of_where_its_model_stands() {
        let (wing, ball) = (r#"{"lg_hidden_field":true}"#, r#"{"lg_hidden":true,"lg_hidden_battle":false}"#);
        assert!(super::part_hidden(wing, super::Role::Follower) && super::part_hidden(wing, super::Role::Wild(1)));
        assert!(!super::part_hidden(wing, super::Role::Battle(0)) && !super::part_hidden(wing, super::Role::Portrait(0)));
        assert!(super::part_hidden(ball, super::Role::Npc(3)) && !super::part_hidden(ball, super::Role::Trainer(1)));
        assert!(super::part_hidden(r#"{"lg_hidden":true}"#, super::Role::Battle(1)));
        assert!(!super::part_hidden("{}", super::Role::Follower) && !super::part_hidden("not json", super::Role::Follower));
    }
    use std::collections::HashMap;
    /// BL-3183: a model's stride speeds are the importer's measured ones, the recorded speeds where a clip has none, and
    /// nothing a clip could divide by: missing, short, zero, negative, null and text entries are all "none".
    #[test]
    fn stride_speeds_are_measured_recorded_or_zero_and_never_unusable() {
        let j = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
        let rec = [0., 1.0, 4.0];
        assert_eq!(stride_speeds(&j(r#"{}"#), rec), rec, "an import from before it");
        assert_eq!(stride_speeds(&j(r#"{"stride_speed": [0, 1.2, 4.5]}"#), rec), [0., 1.2, 4.5]);
        assert_eq!(stride_speeds(&j(r#"{"stride_speed": [0, 0, 4.5]}"#), rec), [0., 1.0, 4.5], "no planted foot in Walk: recorded");
        assert_eq!(stride_speeds(&j(r#"{"stride_speed": [0, -1.2, null]}"#), rec), rec);
        assert_eq!(stride_speeds(&j(r#"{"stride_speed": ["x", -3, 2.5]}"#), rec), [0., 1.0, 2.5]);
        assert_eq!(stride_speeds(&j(r#"{"stride_speed": 7}"#), [0.; 3]), [0.; 3]);
        assert_eq!(stride_speeds(&j(r#"{"stride_speed": [0.0, 1.1]}"#), [0.; 3]), [0., 1.1, 0.]);
        for v in stride_speeds(&j(r#"{"stride_speed": [-0.0, 1e39, 3]}"#), [0.; 3]) {
            assert!(v.is_finite() && v >= 0.);
        }
    }
    /// RD-1: whether a kind can be ridden is what the importer wrote from the made files; an older import and a person have none.
    /// A rider stands at the ridden kind's own scale, raised as it is less his own raise at that scale.
    #[test]
    fn a_kind_is_rideable_when_the_manifest_says_so() {
        let j = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
        let entry = |extra: &str| super::model_from_entry(&j(&format!(r#"{{"key": "k", "file": "models/k/k.glb", "dex": 95{extra}}}"#)));
        assert!(entry(r#", "rideable": true"#).rideable);
        assert!(!entry(r#", "rideable": false"#).rideable);
        assert!(!entry("").rideable, "an import from before riding");
        assert!(!entry(r#", "rideable": "yes""#).rideable, "only a true");
        let onix = entry(r#", "rideable": true, "ride_scale": 0.528, "lift_m": 0.02, "ride_s": {"RideIdle": 4.0, "RideWalk": 2.0}"#);
        assert_eq!((onix.ride_scale, onix.ride_s, onix.lift_m), (0.528, [4.0, 2.0], 0.02));
        let none = entry(r#", "ride_scale": 0, "ride_s": {"RideIdle": -3}"#);
        assert_eq!((none.ride_scale, none.ride_s), (1.0, [0.; 2]), "nothing a rider could be divided or scaled by");
    }
    /// FT-8: the portrait's moment is the importer's, kept inside the idle; an older import holds the first frame.
    #[test]
    fn the_portrait_moment_comes_from_the_import_and_stays_in_the_idle() {
        let j = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
        assert_eq!(portrait_moment(&j(r#"{"idle_s": 2.0, "portrait_s": 0.6}"#)), 0.6);
        assert_eq!(portrait_moment(&j(r#"{"idle_s": 2.0}"#)), 0.0, "an import from before FT-8");
        assert_eq!(portrait_moment(&j(r#"{"idle_s": 2.0, "portrait_s": 9.0}"#)), 2.0);
        assert_eq!(portrait_moment(&j(r#"{"idle_s": 2.0, "portrait_s": -1.0}"#)), 0.0);
        assert_eq!(portrait_moment(&j(r#"{"portrait_s": null}"#)), 0.0);
    }
    /// One-level sea: a height map for `id` with `land` on every land cell and `bed` on every water cell (one value a cell, res 1).
    fn sea_heights(world: &firered_native_prototype::World, id: &str, land: f32, bed: f32) -> Heights {
        let m = world.map(id);
        let grid = m.tiles.iter().flat_map(|row| row.bytes().map(|t| if t == b'W' { bed } else { land }).collect::<Vec<_>>()).collect();
        Heights::new(1, m.width(), m.height(), grid)
    }
    fn sea_world() -> firered_native_prototype::World {
        firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap()
    }

    /// A height map of `world`'s map `id` from a function of the map-local position (tiles), 4 samples a tile.
    fn made_heights(world: &firered_native_prototype::World, id: &str, f: &dyn Fn(f32, f32) -> f32) -> Heights {
        let m = world.map(id);
        let (w, h, res) = (m.width(), m.height(), 4usize);
        let grid = (0..h * res).flat_map(|j| (0..w * res).map(move |i| (i, j))).map(|(i, j)| f((i as f32 + 0.5) / res as f32 - 0.5, (j as f32 + 0.5) / res as f32 - 0.5)).collect();
        Heights::new(res, w, h, grid)
    }

    /// The maps Setup's Let's Go import makes a height map for (tools/letsgo/import_letsgo_field.py's MAPS, 0.17.0), each as a bare
    /// shape: a map's own height, 0 where a person can walk across the world without a climb, with Pallet Town rising 6 towards the
    /// sea. Every other outdoor map (Saffron City, the sea routes 19 to 21, Cinnabar Island and the islands) is the kit's, flat.
    const HEIGHT_MAPS: [&str; 34] = [
        "pallet", "route1", "route22", "route4", "cerulean", "route24", "route25", "route5", "vermilion", "route6", "route11", "route9", "route10", "lavender",
        "route8", "route7", "celadon", "route16", "route17", "route18", "fuchsia", "route15", "route14", "route13", "route12", "viridian", "pewter", "route3",
        "route2", "route23", "indigo_plateau", "viridian_forest", "mt_moon_1f", "mt_moon_b1f",
    ];

    /// BL-3258 (S-1, the owner's find after 0.10.8) and 0.17.1 (the owner's find playing 0.17.0: Route 3 met Pewter City across a wall
    /// of about 6): at EVERY border of EVERY outdoor map pair, the ring-closing ones included (0.17.0's maps close rings, e.g. Pallet
    /// Town, Route 21, Cinnabar Island, Route 19, Fuchsia City, the roads round to Pewter City, Route 2, Viridian City, Route 1), whatever
    /// maps have a Let's Go height map, the walkable ground of the two maps meets at one height, cell by cell, and no ramp is steeper than
    /// `MAX_RAMP`. The shapes are made up: every height map holds its own height (0), except Pallet Town, which rises 6 towards Route 1
    /// (a flat kit map), so the ring Pallet Town - Route 21 - Cinnabar - Route 19 - Fuchsia - roads - Pewter City - Route 1 - Pallet Town
    /// has a misfit of 6 that no level can take. Before 0.17.1 the levels were spread through a tree of borders and the border where the
    /// two ends met (Route 3 and Pewter City) kept all of it.
    /// A made world holds its zones only, some under a FireRed place's id: the import's per-map drawing is of FireRed's maps, so none of it
    /// is fitted to, or kept for, a map the world does not hold or holds as a zone. The game failed to start on the first of those.
    #[test]
    fn a_made_world_takes_nothing_of_the_drawing_of_fireds_maps() {
        use super::Scenery;
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut scenery = Scenery::default();
        for id in ["pallet", "route1", "berry_forest"] {
            scenery.heights.insert(id.to_string(), made_heights(&world, id, &|_, _| 1.));
            scenery.own_ground.insert(id.to_string());
            scenery.scenes.insert(id.to_string(), vec![format!("{id}.glb")]);
        }
        // "pallet" is a zone now (it has heights of its own), "berry_forest" is not there, "route1" stands as it did.
        world.maps.retain(|m| m.id == "pallet" || m.id == "route1");
        let pallet = world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
        pallet.heights = vec![0.; pallet.width() * pallet.height()];
        pallet.connections.clear();
        world.maps.iter_mut().find(|m| m.id == "route1").unwrap().connections.clear();
        super::fit_scenery(&mut scenery, &world);
        assert_eq!(scenery.own_ground.iter().collect::<Vec<_>>(), ["route1"]);
        assert_eq!(scenery.heights.keys().collect::<Vec<_>>(), ["route1"]);
        assert_eq!(scenery.scenes.keys().collect::<Vec<_>>(), ["route1"]);
    }
    /// The import's door records hold FireRed's cells: a zone of the made world has its own, so none is taken for it.
    #[test]
    fn a_made_zone_takes_no_door_cell_of_fireds_map() {
        use super::Scenery;
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let pallet = world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
        pallet.heights = vec![0.; pallet.width() * pallet.height()];
        let mut scenery = Scenery::default();
        for id in ["pallet", "route1"] {
            scenery.door_panels.insert(id.to_string(), super::DoorPanels { scene: 0, records: Vec::new() });
        }
        let doors = super::door_cells_on(scenery, &world);
        assert_eq!(doors.keys().collect::<Vec<_>>(), ["route1"]);
    }
    /// The import's berth is FireRed's harbour: a zone's ship is found in the zone's own pieces.
    #[test]
    fn a_made_zone_takes_no_berth_of_fireds_map() {
        use super::Scenery;
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let pallet = world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
        pallet.heights = vec![0.; pallet.width() * pallet.height()];
        let mut scenery = Scenery::default();
        for id in ["pallet", "route1"] {
            scenery.berths.insert(id.to_string(), super::Berth { scene: 0, at: [0.; 2], length: 1., depth: 1., top: 1. });
        }
        super::fit_scenery(&mut scenery, &world);
        assert_eq!(scenery.berths.keys().collect::<Vec<_>>(), ["route1"]);
    }
    /// The entries that name a scene of FireRed's drawing by its number must not fall on a zone's scene of the same number.
    #[test]
    fn a_made_zone_takes_no_entry_that_names_a_scene_of_fireds_drawing() {
        use super::Scenery;
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let pallet = world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
        pallet.heights = vec![0.; pallet.width() * pallet.height()];
        let mut scenery = Scenery::default();
        for id in ["pallet", "route1"] {
            scenery.gone_with.insert((id.to_string(), 1), (id.to_string(), "OBJ".to_string()));
            scenery.layouts.insert((id.to_string(), 1), "LAYOUT".to_string());
            scenery.while_shut.insert((id.to_string(), 1), (firered_native_prototype::Cell(1, 1), 1));
            scenery.rides_ship.insert(id.to_string(), vec![1]);
            scenery.leaving_ships.insert(id.to_string());
        }
        super::fit_scenery(&mut scenery, &world);
        let of = |mut ids: Vec<&String>| { ids.retain(|id| *id == "pallet" || *id == "route1"); ids.len() };
        assert_eq!(of(scenery.gone_with.keys().map(|k| &k.0).collect()), 1, "gone_with");
        assert_eq!(of(scenery.layouts.keys().map(|k| &k.0).collect()), 1, "layouts");
        assert_eq!(of(scenery.while_shut.keys().map(|k| &k.0).collect()), 1, "while_shut");
        assert_eq!(of(scenery.rides_ship.keys().collect()), 1, "rides_ship");
        assert_eq!(of(scenery.leaving_ships.iter().collect()), 1, "leaving_ships");
    }
    /// The same scenery on a world with no zone is left as the import made it.
    #[test]
    fn a_world_without_zones_keeps_the_whole_drawing() {
        use super::Scenery;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut scenery = Scenery::default();
        scenery.heights.insert("pallet".to_string(), made_heights(&world, "pallet", &|_, _| 1.));
        scenery.scenes.insert("a map the world does not list".to_string(), vec!["a.glb".to_string()]);
        super::fit_scenery(&mut scenery, &world);
        assert_eq!((scenery.heights.len(), scenery.scenes.len()), (1, 1));
    }

    /// A Mega Evolution or a regional form carries its base kind's number; no lookup of a model by number may take it for the kind
    /// (the field's Pokemon mount, a field move's Pokemon): with the form's key sorting first, the kind is still the answer.
    #[test]
    fn a_lookup_by_number_never_takes_a_form_for_its_kind() {
        let j = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
        let mut models = HashMap::new();
        for e in [
            r#"{"key": "red", "file": "red.glb", "lift_m": 0.1}"#,
            r#"{"key": "ponyta", "file": "ponyta.glb", "dex": 77, "rideable": true, "ride_speed": 3.0}"#,
            r#"{"key": "a_ponyta_galar", "file": "g.glb", "dex": 77, "rideable": true, "ride_speed": 9.0, "form_of": "ponyta", "form": "galar"}"#,
            r#"{"key": "charizard", "file": "c.glb", "dex": 6}"#,
            r#"{"key": "a_charizard_mega_x", "file": "m.glb", "dex": 6, "mega_of": "charizard", "shiny_file": "ms.glb"}"#,
            r#"{"key": "rattata_alola", "file": "r.glb", "dex": 19, "form_of": "rattata", "form": "alola"}"#,
        ] {
            let e = j(e);
            models.extend(super::shiny_model(&e));
            models.insert(e["key"].as_str().unwrap().into(), super::model_from_entry(&e));
        }
        assert_eq!(super::kind_of_dex_in(&models, 6).as_deref(), Some("charizard"));
        assert_eq!(super::kind_of_dex_in(&models, 77).as_deref(), Some("ponyta"));
        assert_eq!(super::kind_of_dex_in(&models, 19), None, "a number only a form holds is no kind's");
        assert_eq!(super::kind_of_dex_in(&models, 0), None);
        let mount = super::land_mount_in(&models, 77).expect("the kind's mount");
        assert_eq!((mount.key.as_str(), mount.speed), ("ponyta", 3.0), "the kind's ride speed, not the form's");
        // The shiny model is one more entry under its own key: never a kind (number 0), never a form, on the shiny file.
        let shiny = &models["a_charizard_mega_x_shiny"];
        assert_eq!((shiny.dex, shiny.form, shiny.path.as_str()), (0, false, "ms.glb"));
        assert_eq!(models["a_charizard_mega_x"].path, "m.glb");
        assert!(!models.contains_key("charizard_shiny"), "a kind with no shiny file has no shiny model");
    }

    use super::Lru;

    #[test]
    fn cache_keeps_recent_models_and_never_drops_the_team_or_one_on_screen() {
        let mut lru = Lru::default();
        for k in ["a", "b", "c", "d", "e"] {
            lru.touch(k);
        }
        lru.touch("b"); // used again: now the most recent
        assert_eq!(lru.trim(3), vec!["a".to_string(), "c".to_string()], "least recently used go first");
        lru.pinned = ["d".to_string(), "e".to_string()].into();
        assert_eq!(lru.trim(1), vec!["b".to_string()], "the team and models on screen stay, over budget if need be");
        assert_eq!(lru.trim(0), Vec::<String>::new());
        assert_eq!(lru.first().map(String::as_str), Some("e"));
    }

}

#[cfg(test)]
mod shiny_key_tests {
    /// SH-3: the team screen, the Summary and the field draw a Pokemon by `mon_key`: its kind's shiny model when its ids pass FireRed's
    /// shiny test (before the catalog is made every key is held), its kind's own when they do not.
    #[test]
    fn a_shiny_pokemon_is_drawn_by_the_shiny_key() {
        use firered_native_prototype::core::{self, OtId};
        let data = core::Data::source();
        let trainer = 0x1234_5678u32;
        let mut rng = core::Rng { state: 5, calls: 0 };
        let shiny_personality = ((trainer >> 16) ^ (trainer & 0xFFFF) ^ 2) << 16;
        let make = |personality: u32, rng: &mut core::Rng| core::Pokemon::create(&data, rng, 25, 5, 32, Some(personality), OtId::Player, trainer).unwrap();
        assert_eq!(super::mon_key(&data, &make(shiny_personality, &mut rng)), "pikachu_shiny");
        assert_eq!(super::mon_key(&data, &make(shiny_personality ^ 0x8000_0000, &mut rng)), "pikachu");
    }
}

#[cfg(test)]
mod attack_clip_tests {
    /// ML-16 with today's models: every move's attacker plays exactly the clip its class gave before the motions (3 physical, 6
    /// special and status), whatever the row's motion key.
    #[test]
    fn every_move_plays_its_class_clip_with_today_s_models() {
        for id in firered_native_prototype::move_looks::looks().moves.keys() {
            assert_eq!(super::attack_clip(id, 3), 3, "{id}");
            assert_eq!(super::attack_clip(id, 6), 6, "{id}");
        }
        assert_eq!(super::attack_clip("MOVE_NOT_A_MOVE", 6), 6);
    }
}

#[cfg(test)]
mod mount_draw_tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// The owner's find (0.17.3, Vermilion): RED rode with no bicycle drawn. A mount whose scene is ready and holds a mesh the camera may see is
    /// drawn; one with no mesh, one that failed to load and one hidden are not, and `mount_draw` says which.
    #[test]
    fn a_ridden_mount_is_drawn_only_with_a_visible_mesh() {
        let mut world = bevy::ecs::world::World::new();
        let mut character = Character::new("thing_bicycle", Role::Mount);
        character.ready = true;
        let root = world.spawn((character, Visibility::Inherited, GlobalTransform::from_xyz(1., 0., 1.))).id();
        let read = |world: &mut bevy::ecs::world::World| {
            world
                .run_system_once(
                    |roots: Query<(Entity, &Character, &Visibility, &GlobalTransform)>, children: Query<&Children>, meshes: Query<(&InheritedVisibility, &ViewVisibility, &GlobalTransform), With<Mesh3d>>| {
                        mount_draw(&roots, &children, &meshes)
                    },
                )
                .unwrap()
        };
        let counts = |d: Option<MountDraw>| d.map(|d| (d.ready, d.failed, d.meshes, d.seen));
        let viewed = |d: Option<MountDraw>| d.map(|d| d.viewed);
        assert_eq!(counts(read(&mut world)), Some((true, false, 0, 0)), "a mount with no mesh is nothing to see");
        let mesh = world.spawn((Mesh3d(Handle::default()), InheritedVisibility::VISIBLE, ViewVisibility::HIDDEN, GlobalTransform::from_xyz(1., 0.5, 1.), ChildOf(root))).id();
        let d = read(&mut world).unwrap();
        assert_eq!((d.meshes, d.seen, d.viewed), (1, 1, 0), "a visible mesh no view saw (culled by every view) is not viewed");
        world.entity_mut(mesh).get_mut::<ViewVisibility>().unwrap().set();
        assert_eq!(viewed(read(&mut world)), Some(1), "a mesh a camera saw is viewed");
        let d = read(&mut world).unwrap();
        assert_eq!((d.meshes, d.seen), (1, 1), "a visible mesh under the mount is drawn");
        assert!(d.far < 1. && d.root == Vec3::new(1., 0., 1.) && d.player.is_none(), "its meshes stand at the mount: {d:?}");
        world.spawn((Character::new("red", Role::Player), Visibility::Inherited, GlobalTransform::from_xyz(1., 0., 1.)));
        assert_eq!(read(&mut world).unwrap().player, Some(Vec3::new(1., 0., 1.)), "and RED's place is read too");
        world.entity_mut(root).insert(Visibility::Hidden);
        assert_eq!(counts(read(&mut world)), Some((true, false, 1, 0)), "a hidden mount is not");
        world.entity_mut(root).insert(Visibility::Inherited);
        world.entity_mut(mesh).insert(InheritedVisibility::HIDDEN);
        assert_eq!(counts(read(&mut world)), Some((true, false, 1, 0)), "a mesh the camera may not see is not");
        world.entity_mut(root).get_mut::<Character>().unwrap().failed = true;
        assert_eq!(read(&mut world).map(|d| d.failed), Some(true), "a failed load is told");
    }
}

/// A person of the foe's own model standing within three cells of the player in a battle on the world is the foe who walked up to him.
fn foe_is_here(foe: Option<&str>, key: &str, at: Vec3, player: Vec3) -> bool {
    foe == Some(key) && Vec2::new(at.x - player.x, at.z - player.z).length() <= 3.
}

#[cfg(test)]
mod foe_hiding_tests {
    use super::*;

    /// C9, a census: of the people standing round the player in a battle on the world, exactly the foe's own model within three cells is
    /// not drawn (his shoes at the camera); a person of another model, or of his model far away, stays.
    #[test]
    fn the_foe_who_walked_up_is_not_drawn_beside_the_stage_person() {
        let player = Vec3::new(10., 0., 6.);
        let crowd = [
            ("tr0083_00_bugcatcher", Vec3::new(10., 0., 7.), true),
            ("tr0083_00_bugcatcher", Vec3::new(12., 0., 8.), true),
            ("tr0083_00_bugcatcher", Vec3::new(21., 0., -14.), false),
            ("tr0071_00_clerkm", Vec3::new(10., 0., 7.), false),
        ];
        for (key, at, hidden) in crowd {
            assert_eq!(foe_is_here(Some("tr0083_00_bugcatcher"), key, at, player), hidden, "{key} at {at:?}");
            assert!(!foe_is_here(None, key, at, player), "no foe, nobody is hidden");
        }
    }

    /// C9, through the world: the root of the foe who walked up is set hidden the way `update` sets it (`foe_is_here`), and every mesh under it, the
    /// shoes, a prop in his hand and a part under that, is not drawn: a mesh is drawn only while no ancestor is hidden, and none of them sets itself
    /// visible (a child that did would show his shoes at the camera beside the stage's person).
    #[test]
    fn hiding_the_foe_hides_every_mesh_of_his_tree_shoes_and_props_included() {
        let mut world = bevy::ecs::world::World::new();
        let player = Vec3::new(10., 0., 6.);
        let foe = "tr0083_00_bugcatcher";
        let person = |world: &mut bevy::ecs::world::World, key: &str, at: Vec3| {
            let hidden = foe_is_here(Some(foe), key, at, player);
            let root = world.spawn((Character::new(key, Role::Npc(1)), if hidden { Visibility::Hidden } else { Visibility::Inherited })).id();
            let body = world.spawn((Name::new("body"), Mesh3d(Handle::default()), Visibility::Inherited, ChildOf(root))).id();
            let shoes = world.spawn((Name::new("shoes"), Mesh3d(Handle::default()), Visibility::Inherited, ChildOf(body))).id();
            let prop = world.spawn((Name::new("ball in hand"), Visibility::Inherited, ChildOf(body))).id();
            let part = world.spawn((Name::new("ball part"), Mesh3d(Handle::default()), Visibility::Inherited, ChildOf(prop))).id();
            (hidden, [body, shoes, part])
        };
        let drawn = |world: &bevy::ecs::world::World, mut e: Entity| loop {
            if *world.entity(e).get::<Visibility>().unwrap() == Visibility::Hidden {
                return false;
            }
            match world.entity(e).get::<ChildOf>() {
                Some(p) => e = p.parent(),
                None => return true,
            }
        };
        for (key, at) in [(foe, Vec3::new(10., 0., 7.)), (foe, Vec3::new(21., 0., -14.)), ("tr0071_00_clerkm", Vec3::new(10., 0., 7.))] {
            let (hidden, meshes) = person(&mut world, key, at);
            for m in meshes {
                assert_eq!(drawn(&world, m), !hidden, "{key} at {at:?}: {:?}", world.entity(m).get::<Name>());
                assert_ne!(*world.entity(m).get::<Visibility>().unwrap(), Visibility::Visible, "a mesh that sets itself visible would show through a hidden root");
            }
        }
    }

}

/// The shadow of a surfer and his mount (BUG-18d92d0a part 9, the owner's water record): a hard dark shadow of the mount and the rider lay on the
/// bed seen through the sea, as a swimmer's did before ("it would lie on the sea bed seen through the water"). What floats on the water
/// casts none: the player and the Pokemon he surfs on while he surfs (`surfing`), and every swimmer or tuber (`swim::treads`). Anything else keeps its shadow.
pub(super) fn casts_shadow(role: &Role, key: &str, surfing: bool) -> bool {
    if firered_native_prototype::swim::treads(key) && !matches!(role, Role::Battle(_)) {
        return false;
    }
    !(surfing && matches!(role, Role::Player | Role::Mount))
}

/// Gives each field model's meshes the shadow `casts_shadow` says, each frame (the player and his mount change with his surfing).
pub(super) fn afloat_casts_no_shadow(
    mut c: Commands,
    s: Res<Simulation>,
    roots: Query<(Entity, &Character)>,
    children: Query<&Children>,
    marked: Query<(), With<bevy::light::NotShadowCaster>>,
) {
    set_shadows(&mut c, s.game.surf.is_some(), &roots, &children, &marked);
}

fn set_shadows(c: &mut Commands, surfing: bool, roots: &Query<(Entity, &Character)>, children: &Query<&Children>, marked: &Query<(), With<bevy::light::NotShadowCaster>>) {
    for (entity, root) in roots {
        if !matches!(root.role, Role::Player | Role::Mount) || !root.ready {
            continue;
        }
        let casts = casts_shadow(&root.role, &root.key, surfing);
        for child in children.iter_descendants(entity) {
            match (casts, marked.contains(child)) {
                (false, false) => { c.entity(child).try_insert(bevy::light::NotShadowCaster); }
                (true, true) => { c.entity(child).remove::<bevy::light::NotShadowCaster>(); }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod afloat_shadow_tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// The rule: while he surfs, RED and his mount cast no shadow; ashore, or riding on land, they do; a Pokemon in a battle or a person on the
    /// land is not touched by it.
    #[test]
    fn a_surfer_and_his_mount_cast_no_shadow_on_the_water_but_cast_it_ashore() {
        assert!(!casts_shadow(&Role::Player, "Player_Red", true), "RED afloat on his mount");
        assert!(!casts_shadow(&Role::Mount, "Lapras", true), "the mount afloat");
        assert!(casts_shadow(&Role::Player, "Player_Red", false), "RED ashore");
        assert!(casts_shadow(&Role::Mount, "Arcanine", false), "a land mount ashore");
        assert!(casts_shadow(&Role::Npc(3), "Oldman", true), "a person on the land is not the surfer");
        assert!(casts_shadow(&Role::Battle(0), "Lapras", true), "a battle model keeps its shadow");
    }

    /// The wiring: the meshes below a surfer's roots get `NotShadowCaster` the frame he surfs, and lose it when he steps ashore.
    #[test]
    fn the_meshes_under_the_surfer_and_the_mount_take_and_lose_the_shadow_switch() {
        use bevy::light::NotShadowCaster;
        let mut app = App::new();
        let mut spawn = |key: &str, role: Role| {
            let mut root = Character::new(key, role);
            root.ready = true;
            let mesh = app.world_mut().spawn_empty().id();
            let mid = app.world_mut().spawn_empty().add_child(mesh).id();
            let top = app.world_mut().spawn(root).add_child(mid).id();
            (top, mesh)
        };
        let (_, red_mesh) = spawn("Player_Red", Role::Player);
        let (_, mount_mesh) = spawn("Lapras", Role::Mount);
        let (_, man_mesh) = spawn("Oldman", Role::Npc(3));
        let mut surf = |app: &mut App, surfing: bool| {
            app.world_mut().run_system_once(move |mut c: Commands, roots: Query<(Entity, &Character)>, children: Query<&Children>, marked: Query<(), With<NotShadowCaster>>| {
                set_shadows(&mut c, surfing, &roots, &children, &marked);
            }).unwrap();
        };
        surf(&mut app, true);
        assert!(app.world().get::<NotShadowCaster>(red_mesh).is_some(), "his mesh, two levels down");
        assert!(app.world().get::<NotShadowCaster>(mount_mesh).is_some(), "the mount's mesh");
        assert!(app.world().get::<NotShadowCaster>(man_mesh).is_none(), "a person on the land keeps it");
        surf(&mut app, false);
        assert!(app.world().get::<NotShadowCaster>(red_mesh).is_none(), "ashore: the shadow back");
        assert!(app.world().get::<NotShadowCaster>(mount_mesh).is_none());
    }

    /// The system is in the game's schedule.
    #[test]
    fn the_system_is_registered_in_the_game() {
        let main = include_str!("main.rs");
        assert!(main.contains("models::afloat_casts_no_shadow"), "main.rs adds the system");
    }
}

#[cfg(test)]
pub(crate) mod mesh_handover_tests {
    use super::*;
    use bevy::asset::io::Reader;
    use bevy::asset::{AssetLoader, AssetPlugin, LoadContext, RenderAssetUsages};

    /// A reader of "a scene file" that makes one mesh for the main world only, as `load_scenery_glb` has the glTF reader make them.
    #[derive(Default)]
    pub(crate) struct OneMesh;
    impl AssetLoader for OneMesh {
        type Asset = Mesh;
        type Settings = ();
        type Error = std::io::Error;
        async fn load(&self, _reader: &mut dyn Reader, _settings: &(), _cx: &mut LoadContext<'_>) -> Result<Mesh, Self::Error> {
            let mut mesh = Mesh::from(Rectangle::new(2., 2.));
            mesh.asset_usage = RenderAssetUsages::MAIN_WORLD;
            Ok(mesh)
        }
        fn extensions(&self) -> &[&str] {
            &["glb"]
        }
    }

    /// The app of the hand-over: the two systems the game runs, one map holding `a.glb`, no upload limit. Returns it with its folder and the mesh `a.glb` loads.
    pub(super) fn handover_app(name: &str) -> (App, firered_native_prototype::TestPath, Handle<Mesh>) {
        handover_app_of(name, "pallet", SceneResidency { for_map: "pallet".into(), now: vec!["pallet".into()], ..default() })
    }

    /// `handover_app`, the file `a.glb` belonging to `map` and the residency as given.
    pub(super) fn handover_app_of(name: &str, map: &str, residency: SceneResidency) -> (App, firered_native_prototype::TestPath, Handle<Mesh>) {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-handover-{}-{}", firered_native_prototype::test_run_id(), name));
        std::fs::create_dir_all(&dir).expect("the test makes its own folder");
        std::fs::write(dir.join("a.glb"), b"x").expect("the test writes its file");
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }))
            .init_asset::<Mesh>()
            .register_asset_loader(OneMesh)
            .init_resource::<MeshHandover>()
            .init_resource::<crate::gpu_uploads::GpuUploads>()
            .insert_resource(bevy::render::render_asset::RenderAssetBytesPerFrame::new(usize::MAX))
            .insert_resource(residency)
            .insert_resource(Scenery { scenes: HashMap::from([(map.to_string(), vec!["a.glb".to_string()])]), ..default() })
            .add_systems(Update, (collect_meshes, give_meshes).chain());
        let handle: Handle<Mesh> = app.world().resource::<AssetServer>().load("a.glb");
        while !matches!(app.world().resource::<AssetServer>().load_state(&handle), bevy::asset::LoadState::Loaded) {
            app.update();
        }
        (app, dir, handle)
    }

    /// Row mesh-never-uploaded (SEA-LOST-1221, change 1): a file read again puts a main-world-only copy over a mesh that was handed over (`Modified`, not
    /// `Added`: the extract frees the card's copy and takes nothing back). The new copy is handed over like the first: its usage holds the render world.
    #[test]
    fn a_main_world_copy_put_over_a_handed_over_mesh_is_handed_over_again() {
        let (mut app, _dir, handle) = handover_app("again");
        for _ in 0..2 {
            app.update();
        }
        let usage = |app: &App| app.world().resource::<Assets<Mesh>>().get(&handle).expect("the mesh is there").asset_usage;
        assert!(usage(&app).contains(RenderAssetUsages::RENDER_WORLD), "the first copy was handed over");
        // The file is read again: a main-world-only copy of the same mesh lands over the handed-over one.
        let mut copy = Mesh::from(Rectangle::new(2., 2.));
        copy.asset_usage = RenderAssetUsages::MAIN_WORLD;
        app.world_mut().resource_mut::<Assets<Mesh>>().insert(&handle, copy).expect("the insert");
        assert!(!usage(&app).contains(RenderAssetUsages::RENDER_WORLD));
        for _ in 0..2 {
            app.update();
        }
        assert!(usage(&app).contains(RenderAssetUsages::RENDER_WORLD), "the copy that landed over it is handed over again");
        assert!(app.world().resource::<MeshHandover>().waiting.is_empty());
    }

}

/// The clip a battle's Pokemon moves to its place with: running (the intro film's two sliding in), or walking (the follower at a start).
pub(super) fn slide_clip(walking: bool, running: bool) -> Option<usize> {
    if running { Some(2) } else { walking.then_some(1) }
}

#[cfg(test)]
mod film_run_tests {
    #[test]
    fn a_pokemon_that_slides_in_at_a_run_plays_its_run() {
        assert_eq!((super::slide_clip(false, true), super::slide_clip(true, false), super::slide_clip(false, false)), (Some(2), Some(1), None));
    }
}

#[cfg(test)]
mod tread_tests {
    use super::*;

    /// 600 frames of a turn with the sway put on and taken off again: nothing of it piles up, and the body is never pitched.
    #[test]
    fn a_treading_swimmer_s_sway_does_not_pile_up_in_his_turn() {
        let (goal, dt) = (Quat::from_rotation_y(1.9), 1. / 60.);
        let (mut turned, mut sway) = (Quat::IDENTITY, 0.);
        for i in 0..600 {
            let stance = firered_native_prototype::swim::stance(0., 1.65, i as f32 * dt, 3.);
            turned = (turned * unlean(0., sway, 0.)).slerp(goal, 1. - (-16f32 * dt).exp());
            sway = stance.roll;
            turned *= Quat::from_rotation_z(sway);
        }
        let (yaw, pitch, roll) = (turned * unlean(0., sway, 0.)).to_euler(EulerRot::YXZ);
        assert!((yaw - 1.9).abs() < 1e-3 && pitch.abs() < 1e-4 && roll.abs() < 1e-4, "{yaw} {pitch} {roll}");
    }
}

#[cfg(test)]
mod ring_tests {
    use super::*;
    use std::time::Duration;

    /// Step 6: a tuber on water wears one ring at his water line that follows him; a swimmer wears none, and it goes when he is dry.
    #[test]
    fn a_tuber_on_water_wears_one_ring_that_follows_him() {
        let mut app = app();
        app.add_systems(Update, swim_tubes);
        let boy = swimmer(&mut app, true, Visibility::Visible);
        swimmer(&mut app, true, Visibility::Visible);
        app.world_mut().get_mut::<Character>(boy).unwrap().tube = Some([0.52, 0.28, 0.72]);
        let rings = |app: &mut App| app.world_mut().query_filtered::<&Transform, With<SwimTube>>().iter(app.world()).map(|t| t.translation).collect::<Vec<_>>();
        for _ in 0..3 {
            app.update();
        }
        let at = app.world().get::<Transform>(boy).unwrap().translation;
        assert_eq!(rings(&mut app).len(), 1);
        assert!((rings(&mut app)[0] - (at + Vec3::Y * 1.65 * 0.5)).length() < 1e-4);
        app.world_mut().get_mut::<Transform>(boy).unwrap().translation.x += 2.;
        app.update();
        assert!((rings(&mut app)[0].x - (at.x + 2.)).abs() < 1e-4);
        app.world_mut().get_mut::<Character>(boy).unwrap().swimming = false;
        app.update();
        app.update();
        assert!(rings(&mut app).is_empty());
    }


    fn app() -> App {
        let mut app = App::new();
        app.init_resource::<Time>().init_resource::<Assets<Mesh>>().init_resource::<Assets<StandardMaterial>>().add_systems(Update, swim_rings);
        app
    }
    fn swimmer(app: &mut App, swimming: bool, shown: Visibility) -> Entity {
        let mut who = Character::new("tr0036_00_swimmerm", Role::Npc(1));
        (who.swimming, who.water_y) = (swimming, -0.5);
        app.world_mut().spawn((who, Transform::from_xyz(3., -1.457, 4.), GlobalTransform::from_xyz(3., -1.457, 4.), shown)).id()
    }
    fn run(app: &mut App, frames: usize) {
        for _ in 0..frames {
            app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(50));
            app.update();
        }
    }
    /// (entity, mean radius, width) of every ring.
    fn rings(app: &mut App) -> Vec<(Entity, f32, f32)> {
        let found: Vec<(Entity, Handle<Mesh>, Vec3)> = app.world_mut().query_filtered::<(Entity, &Mesh3d, &Transform), With<SwimRing>>().iter(app.world()).map(|(e, m, t)| (e, m.0.clone(), t.translation)).collect();
        found.into_iter().map(|(e, mesh, at)| {
            assert!((at - Vec3::new(3., -0.48, 4.)).length() < 1e-4, "on the water at his waist: {at}");
            let meshes = app.world().resource::<Assets<Mesh>>();
            let points = meshes.get(&mesh).unwrap().attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            let r: Vec<f32> = points.iter().map(|p| p[0].hypot(p[2])).collect();
            let (low, high) = r.iter().fold((f32::MAX, 0f32), |(l, h), &v| (l.min(v), h.max(v)));
            (e, (low + high) * 0.5, high - low)
        }).collect()
    }

    #[test]
    fn a_treading_swimmer_sends_out_three_thin_rings_from_the_waist() {
        let mut app = app();
        swimmer(&mut app, true, Visibility::Inherited);
        run(&mut app, 40);
        let first = rings(&mut app);
        assert_eq!(first.len(), 3);
        for &(_, radius, width) in &first {
            assert!((0.25 - 1e-4..=0.5 + 1e-4).contains(&radius) && (width - 0.03).abs() < 1e-4, "{radius} {width}");
        }
        run(&mut app, 40);
        let later = rings(&mut app);
        assert!(later.len() == 3 && later.iter().all(|r| first.iter().all(|f| f.0 != r.0)), "a ring 2.0 s old is gone: {later:?}");
    }

    #[test]
    fn a_gliding_swimmer_sends_rings_twice_as_often_and_never_walks() {
        let mut app = app();
        let who = swimmer(&mut app, true, Visibility::Inherited);
        app.world_mut().get_mut::<Character>(who).unwrap().gliding = true;
        run(&mut app, 40);
        assert_eq!(rings(&mut app).len(), 6);
        assert_eq!((waded(1, true), waded(2, true), waded(TALK, true), waded(1, false)), (0, 0, TALK, 1));
        // the lean comes off again before the next turn
        let lean = firered_native_prototype::swim::LEAN;
        assert!((Quat::from_rotation_x(lean) * unlean(0., 0., lean)).angle_between(Quat::IDENTITY) < 1e-3);
    }

    #[test]
    fn no_ring_on_land_and_none_from_a_hidden_swimmer() {
        let mut app = app();
        swimmer(&mut app, false, Visibility::Inherited);
        swimmer(&mut app, true, Visibility::Hidden);
        run(&mut app, 40);
        assert!(rings(&mut app).is_empty());
    }
}

#[cfg(test)]
#[path = "seat_drawn_test.rs"]
mod seat_drawn_test;

#[cfg(test)]
#[path = "sitter_hips_test.rs"]
mod sitter_hips_test;

#[cfg(test)]
#[path = "models_sitter_back_test.rs"]
mod sitter_back_test;
