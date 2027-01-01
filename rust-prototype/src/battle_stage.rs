//! 3D battle stage (Settings G / `battle_3d`, default on). The FireRed battle engine is
//! unchanged; this only presents it: the Let's Go battle backdrop for the current map
//! (bin/archive/background), both Pokemon and the trainer on the field, an intro camera
//! sweep and small hit shakes. The battle UI turns into a translucent overlay.
use super::*;
use bevy::mesh::skinning::SkinnedMesh;
use firered_native_prototype::battle_camera;
use firered_native_prototype::battle_seen;
use firered_native_prototype::battle_waiting;
use firered_native_prototype::camera_measure;
use std::collections::HashMap;

pub(super) use super::battle_strip::{world_battle, STAGE};
use super::battle_sight::{ball_points, search as sight_search, Sight, Stand, View as Sighted};
use super::battle_strip::{self, Frame};
/// The stage GLBs already carry the 0.01 (cm to tile) root scale.
const LG_SCALE: f32 = 1.0;
/// A single battle's places (stage-local metres): the player's Pokemon and the foe's, 5.4 m apart (the middle of nine frames
/// of Let's Go, 4.0 to 7.3; the player's side keeps its place before the camera). A person stands behind its Pokemon and a
/// little to its side as Let's Go places it: RED 2.3 behind his and 0.3 to the side, the foe's trainer the same behind the
/// foe's, on the far side (to the right as the player sees it), facing the player's side.
const SINGLE_SPOTS: [Vec3; 2] = [Vec3::new(0., 0., 1.6), Vec3::new(0., 0., -3.8)];
const SINGLE_PEOPLE: [Vec3; 2] = [Vec3::new(-0.3, 0., 3.9), Vec3::new(0.3, 0., -6.1)];
/// A double battle's four, by FireRed's battler number (0 the player's left, 1 the foe's left, 2 the player's right, 3 the foe's
/// right; R-2 section 4): 2.0 m between partners, the right one of the player's 0.4 m nearer the camera and the foe's right 0.4 m
/// farther (FireRed draws them lower and higher, sBattlerCoords, battle_anim_mons.c 39-45). The foe's left stands at the screen's
/// right: the foes face the player, so their left is his right.
const DOUBLE_SPOTS: [Vec3; 4] = [Vec3::new(-1.0, 0., 1.6), Vec3::new(1.0, 0., -3.8), Vec3::new(1.0, 0., 2.0), Vec3::new(-1.0, 0., -4.2)];
/// A double's people: RED 2.3 m behind his row and beside the pair, 1.8 m outside his left Pokemon (BC-30, the lead 12-09: standing behind
/// it, 0.2 m out, he stood over it in every wide view and no place of the arc cleared him); each foe person 2.3 m behind its own Pokemon and
/// 0.3 m outward (the single rule, twice): the one talked to behind the foe's left, the other behind its right.
const DOUBLE_PEOPLE: [Vec3; 3] = [Vec3::new(-2.8, 0., 3.9), Vec3::new(1.3, 0., -6.1), Vec3::new(-1.3, 0., -6.5)];
/// A double whose trainer has no second person on the map draws the trainer's picture once, behind the middle of the foe's pair.
const DOUBLE_LONE_PERSON: Vec3 = Vec3::new(0., 0., -6.3);

/// Where a battle's Pokemon and people stand and where its camera looks from: a single battle's two and two, or a double's four and
/// three. `pair`: the foe's two people are both on the stage (a double with a second person on the map).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Layout {
    pub double: bool,
    pub pair: bool,
    /// Where the stage's own frame lies: the far stage, or the world where the player stands (BS-1, `battle_strip`).
    pub frame: Frame,
}
impl Default for Layout {
    fn default() -> Self {
        Layout::SINGLE
    }
}
impl Layout {
    pub(super) const SINGLE: Layout = Layout { double: false, pair: false, frame: Frame::STAGE };
    /// The layout of the battle on screen.
    pub(super) fn of(screen: &battle_screen::Screen) -> Self {
        Layout { double: screen.battle.double, pair: screen.second_person(), frame: battle_strip::current() }
    }
    /// The same battle written in the far stage's own frame (the camera's shots are worked out there, and laid on the world after).
    pub(super) fn local(self) -> Self {
        Layout { frame: Frame::STAGE, ..self }
    }
    /// RED's own place in the frame (a person stands where the finder lays him on the ground he stood on).
    pub(super) fn red_local(double: bool) -> Vec3 {
        if double { DOUBLE_PEOPLE[0] } else { SINGLE_PEOPLE[0] }
    }
    /// How many battlers stand (FireRed's gBattlersCount).
    pub(super) fn count(self) -> usize {
        if self.double { 4 } else { 2 }
    }
    /// A battler's spot, by FireRed's number (a single battle has 0 and 1).
    pub(super) fn battler(self, b: usize) -> Vec3 {
        self.frame.world((if self.double { DOUBLE_SPOTS[b] } else { SINGLE_SPOTS[b] }) + Vec3::X * battle_strip::aside(b)) + Vec3::Y * self.lift(b)
    }
    /// How far the ground under a place of the world's strip lies above the frame's origin (0 on the far stage).
    fn lift(self, place: usize) -> f32 {
        if self.frame == Frame::STAGE { 0. } else { battle_strip::lift(place) }
    }
    /// A person's spot: 0 RED, 1 the person the battle is with (behind the foe's left battler), 2 the second foe person (behind the
    /// foe's right one).
    pub(super) fn person(self, i: usize) -> Vec3 {
        self.frame.world(match (self.double, i) {
            (false, i) => SINGLE_PEOPLE[i.min(1)],
            (true, 1) if !self.pair => DOUBLE_LONE_PERSON,
            (true, i) => DOUBLE_PEOPLE[i],
        } + Vec3::X * battle_strip::aside(4 + i.min(3))) + Vec3::Y * self.lift(4 + i.min(3))
    }
    /// The point the foe's people stand around: the middle of the two, or the one.
    pub(super) fn foe_people(self) -> Vec3 {
        if self.pair { (self.person(1) + self.person(2)) / 2. } else { self.person(1) }
    }
    /// The main view's eye (`WIDE_SINGLE`, `WIDE_DOUBLE`).
    pub(super) fn eye(self) -> Vec3 {
        self.frame.world(battle_strip::home_eye().unwrap_or(self.wide().eye()))
    }
    /// What the main view looks at.
    pub(super) fn aim(self) -> Vec3 {
        self.frame.world(self.wide().look)
    }
    /// The main view's vertical lens, degrees.
    pub(super) fn lens(self) -> f32 {
        self.wide().lens
    }
    fn wide(self) -> Wide {
        if self.double { WIDE_DOUBLE } else { WIDE_SINGLE }
    }
}

/// The height of the frame's origin: the ground the battle stands on (0 on the far stage).
pub(super) fn current_origin_y() -> f32 {
    battle_strip::current().origin.y
}
/// A single battle's spot of battler `i` (0 the player's, 1 the foe's).
pub(super) fn spot(i: usize) -> Vec3 {
    Layout { frame: battle_strip::current(), ..Layout::SINGLE }.battler(i)
}
pub(super) fn facing(i: usize) -> Quat {
    // models face +Z; the player's side (and its trainer) looks towards the foe (-Z), the foe's towards the player: the battler's
    // side is its number's low bit (FireRed's)
    battle_strip::current().rot() * if i & 1 == 1 { Quat::IDENTITY } else { Quat::from_rotation_y(std::f32::consts::PI) }
}
/// Which way a person faces: RED (0) towards the foes, the foe's people (1, 2) towards the player.
pub(super) fn person_facing(i: usize) -> Quat {
    facing(usize::from(i != 0))
}

/// Where each person on the stage holds the ball, in the world (0 RED, 1 the person the battle is with, 2 a double's second foe
/// person): the model's own hand (the locator its ball sits at, read from the model by `models::hands` every frame); None while
/// the person is not on the stage.
#[derive(Resource, Default)]
pub(super) struct Hands(pub [Option<Vec3>; 3]);

/// The hand's place; with no trainer model to read it from, a point at shoulder height and an arm's reach in front of its
/// spot, towards its Pokemon.
fn hand_or_reach(hands: &Hands, layout: Layout, person: usize) -> Vec3 {
    hands.0[person].unwrap_or_else(|| layout.person(person) + person_facing(person) * Vec3::new(0., 1.2, 0.45))
}

/// How high each person on the stage stands on the stage (its Head bone's height above its feet), read from the model by
/// `models::hands` every frame; None while the trainer is not on the stage. The trainer shots frame by it.
#[derive(Resource, Default)]
pub(super) struct Heads(pub [Option<f32>; 3]);

/// The head's top is a little above its bone (the bone is where the neck meets it).
const HEAD_TOP: f32 = 0.14;
/// A trainer whose model has not shown its head yet stands this tall for the shots (a grown person's).
pub(super) const FALLBACK_HEIGHT: f32 = 1.6;
/// How far a person's body reaches from their feet, sideways.
pub(super) const PERSON_RADIUS: f32 = 0.35;

/// The height kept for a trainer (`Heads`): his head bone's, or higher where hair or a hat stands more than HEAD_TOP over it
/// (`tops`, his drawn meshes' highest points), so that `trainer_height` reaches his very top (BUG-5e1a7b95).
pub(super) fn tall_of(head: f32, tops: impl Iterator<Item = f32>) -> f32 {
    tops.fold(head, |held, top| held.max(top - HEAD_TOP))
}

/// The trainer's height for its shots: its own head bone, else a grown person's.
pub(super) fn trainer_height(head: Option<f32>) -> f32 {
    head.map_or(FALLBACK_HEIGHT, |y| (y + HEAD_TOP).clamp(0.5, 4.))
}

#[derive(Resource, Default)]
pub(super) struct Stages {
    /// Each arena's file, by its name: loaded by the battle that stands in it, and dropped with the stage.
    files: HashMap<String, String>,
    by_map: HashMap<String, String>,
    sky: Option<String>,
    /// {arena: its far ring's file} (battle.json `far`): firs, hills and forest round the arena.
    far: HashMap<String, String>,
    /// Let's Go's waiting clips of the arena (`battle/waiting.json`); none where Setup made none.
    waiting: Vec<battle_waiting::Clip>,
    /// Its send-out and entrance tracks (the same file).
    views: Vec<battle_waiting::Clip>,
}
/// Each weather's standing effect is drawn on the field and its own sequences play: one switch a kind, in the order sun, rain,
/// hail, sandstorm (`ShowEvent::WeatherChanged`'s 1 to 4). Off, that weather is its lines alone.
pub(super) const BATTLE_WEATHER: [bool; 4] = [true; 4];

/// Whether weather `kind` is shown under `switches`; none (0) is not.
pub(super) fn weather_on(kind: u8, switches: [bool; 4]) -> bool {
    usize::from(kind).checked_sub(1).and_then(|k| switches.get(k)).copied().unwrap_or(false)
}

#[derive(Component)]
pub(super) struct StagePart;
#[derive(Resource, Default)]
pub(super) struct StageState {
    /// The colour past a cave arena's rock wall in this battle (`wall_colour`).
    behind: Option<Color>,
    spawned: bool,
    /// The home view moves over when who stands changes, or a line begins or ends to be told (camera_glide, BUG-5e1a7c5a).
    home_glide: super::camera_glide::Glide<HomeSubject>,
    home_kept: HomeKept,
    /// The battle's place was settled (at its first frame): the world where the player stands (`world`) or the far stage (BS-1).
    decided: bool,
    /// The frame of the strip of the world the battle stands on; None on the far stage.
    pub world: Option<Frame>,
    /// Out of doors on a made place: the faces every view is asked against (`Outdoor::view`).
    outdoor: Option<Outdoor>,
    /// FR3D_CAMERA_LOG: the battle's count so far (`camera_measure`).
    measure: camera_measure::Log,
    /// Let's Go's waiting clip that is playing (`battle_waiting`); a new battle starts with the first.
    wait: battle_waiting::Waiting,
    /// The clips as this battle can play them and which of them it may (`battle_waiting::fitted`), made with the arc's table.
    wait_clips: Vec<battle_waiting::Clip>,
    wait_ok: Vec<bool>,
    /// The faces of the arena this battle stands in, which its waiting clips must see past; none on the world's floor or the far set.
    wait_walls: Vec<[[f32; 3]; 3]>,
    started: f32,
    /// When the legendaries' arrival was first drawn (its clock begins then, not when the arena is laid).
    legend_from: Option<f32>,
    /// How long the menu or an entry's line has been watched from home: Let's Go's clips take their turn after it.
    at_home: f32,
    shake: f32,
    /// The director's hit count last seen (the camera shakes when a hit is shown, WS-2).
    shake_seen: u32,
    /// The camera's blend towards the side view (0 the main view, 1 the attacker's side), the attacker's battler, and the battler its
    /// view looks towards.
    side_k: f32,
    side: usize,
    side_target: usize,
    /// The idle arc (BC-1 to BC-6): its table of distances, its clock and the speed the clock runs at.
    arc: ArcState,
    /// The reference pose (BC-20): the wide view's place (in the world) when the look now playing began, or the wide view's place now while
    /// none plays. A look is sized from it, not from the moving camera, so one look has one size from start to end.
    ref_eye: Vec3,
    ref_look: Vec3,
    ref_serial: Option<u32>,
    /// The path of the look playing (BC-9 to BC-16): its class, its two keys, made when the look began, and `move_k`, how much of the
    /// path is in the camera (eased at the rate of `side_k`).
    path: PathState,
    /// The view of a move whose user would hide its target (`past_the_user`), made when the look begins, and `clear_k`, how much of
    /// it is in the camera.
    clear: (Option<u32>, Option<(Vec3, Vec3)>),
    clear_k: f32,
    /// What each drawn model has taken past its feet of late (sideways, up), battlers first, then people: eased down slowly, so a
    /// clip's swing does not move the camera to and fro.
    drawn_hold: Vec<(f32, f32)>,
    /// The place the camera chose in place of a view a body spoils.
    kept: Held,
    /// The view a move told from home is seen from, chosen at its look's first picture (`told_view`).
    told: Option<(u32, (Vec3, Vec3))>,
    /// The bodies drawn this frame, in the world, each with the battler it is: what a move's own shot is asked about.
    pub(super) bodies: Vec<(Option<usize>, Stand)>,
    /// Each of them by itself, in the same order.
    pub(super) own: Vec<Own>,
    /// The arena's faces, for a view that takes the place of a move's own.
    arena_sight: Option<Sight>,
}

/// A body's own size apart from what it is posed as, and, for a trainer, the side it stands for.
#[derive(Clone, Copy)]
pub(super) struct Own {
    pub(super) radius: f32,
    pub(super) height: f32,
    pub(super) trainer: Option<usize>,
}

/// One look's camera path: key 0 and key 1 as (eye, look) in the stage's frame, fitted once when the look began (BC-16).
#[derive(Default)]
struct PathState {
    serial: Option<u32>,
    class: Option<battle_camera::Class>,
    keys: [(Vec3, Vec3); 2],
    /// The row's hit as a part of its length, and whether its body moves fast (for the lunge curve).
    hit: f32,
    fast: bool,
    move_k: f32,
    /// The last pose the path asked for (eye, look at full weight): kept when the look ends so the camera eases out of it, never jumps.
    last: Option<(Vec3, Vec3)>,
}

impl StageState {
    /// The faces the battle stands among and the floor under it: the field's, else the arena's; None on the far set.
    pub(super) fn faces(&self) -> Option<(&Sight, f32)> {
        self.outdoor.as_ref().map(|o| (&o.sight, o.floor)).or_else(|| self.arena_sight.as_ref().map(|s| (s, STAGE.y)))
    }

    /// This battle stands in an arena (the far stage), not on the world.
    pub(super) fn in_arena(&self) -> bool {
        self.decided && self.world.is_none()
    }
    /// The reference pose of the look playing (BC-20): the eye and the point looked at, in the world.
    pub(super) fn reference(&self) -> (Vec3, Vec3) {
        (self.ref_eye, self.ref_look)
    }
}

/// The arc's table of distances (BC-3): the distance of the eye from what the wide view looks at, as a multiple of the home distance, at
/// every `ARC_STEP` degrees from the arc's start (`near`) to `far` past it, the least that keeps every battler whole at that place of the arc
/// and RED clear of them (`red_clear`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ArcTable {
    /// Where the arc starts, in degrees from home (BC-30): the first place of the arc at which RED is clear without backing away; with none,
    /// the first place that is good with the distance backed away as little as RED needs (D-1051), else 0.
    pub near: f32,
    /// How far the arc goes past `near` (BC-4); 0: none, the distance breathes instead.
    pub far: f32,
    /// What the arc was measured over (the rise of the eye goes by it).
    pub range: f32,
    pub dist: Vec<f32>,
    /// How far it went before the eye's speed cut it (BC-2): for the measuring run's log.
    pub before_speed: f32,
}

#[derive(Default)]
struct ArcState {
    /// What the table was made for (the battlers' and people's sizes, the layout, the window); a new key makes a new table.
    key: Vec<i32>,
    table: ArcTable,
    /// The table before this one, eased out over half a second (BC-3).
    old: ArcTable,
    mix: f32,
    /// The arc's own clock and how fast it runs now (0 to 1: eased in over two seconds after it stopped).
    t: f32,
    speed: f32,
    /// The wide view's answer to the battle, and how many of the director's cues it has heard.
    answer: battle_camera::Answer,
    heard: usize,
}

impl StageState {
    pub(super) fn behind_the_wall(&self) -> Option<Color> {
        self.behind.filter(|_| self.spawned)
    }
    /// The stage camera is moving on purpose: the intro sweep (it ends 2.2 s in) or a hit shake.
    pub(super) fn animating(&self, now: f32) -> bool {
        self.spawned && (now - self.started < 2.3 || now - self.shake < 0.4 || (self.side_k > 0.01 && self.side_k < 0.99))
    }
}

pub(super) fn setup(mut c: Commands) {
    let base = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets")));
    let path = base.filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into()).join("letsgo/battle/battle.json");
    let tables = std::fs::read_to_string(path.with_file_name("waiting.json")).unwrap_or_default();
    let manifest = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    let mut stages = read_stages(&manifest.unwrap_or_default());
    (stages.waiting, stages.views) = (battle_waiting::parse(&tables), battle_waiting::parse_views(&tables));
    c.insert_resource(stages);
    c.insert_resource(StageState::default());
    c.insert_resource(Hands::default());
    c.insert_resource(Heads::default());
}

/// The mean colour of a cave ring's cliff pictures (Let's Go's own, in the arena's file: KTX2, RGBA bytes, zlib or plain), each
/// picture once. None where the file holds none that reads so.
fn wall_colour(glb: &[u8]) -> Option<Color> {
    let word = |b: &[u8], at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize);
    let long = |b: &[u8], at: usize| Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?) as usize);
    (glb.get(..4)? == b"glTF").then_some(())?;
    let len = word(glb, 12)?;
    let json: serde_json::Value = serde_json::from_slice(glb.get(20..20 + len)?).ok()?;
    let bin = glb.get(28 + len..)?;
    let index = |v: &serde_json::Value| v.as_u64().map(|i| i as usize);
    let pictures: std::collections::BTreeSet<usize> = json["materials"].as_array()?.iter()
        .filter(|m| m["name"].as_str().is_some_and(|n| n.starts_with("cliff")))
        .filter_map(|m| index(&m["pbrMetallicRoughness"]["baseColorTexture"]["index"]))
        .filter_map(|t| index(&json["textures"][t]["source"]).or_else(|| index(&json["textures"][t]["extensions"]["KHR_texture_basisu"]["source"])))
        .collect();
    let (mut sum, mut count) = ([0u64; 3], 0u64);
    for picture in pictures {
        let view = &json["bufferViews"][index(&json["images"][picture]["bufferView"])?];
        let at = index(&view["byteOffset"]).unwrap_or(0);
        let ktx = bin.get(at..at + index(&view["byteLength"])?)?;
        // (RGBA8, plain or sRGB; level 0's place and size in the level index)
        if !matches!(word(ktx, 12)?, 37 | 43) {
            continue;
        }
        let level = ktx.get(long(ktx, 80)?..long(ktx, 80)? + long(ktx, 88)?)?;
        let pixels = match word(ktx, 44)? {
            0 => level.to_vec(),
            3 => {
                let mut out = Vec::new();
                std::io::Read::read_to_end(&mut flate2::read::ZlibDecoder::new(level), &mut out).ok()?;
                out
            }
            _ => continue,
        };
        for p in pixels.chunks_exact(4).filter(|p| p[3] > 0) {
            sum = std::array::from_fn(|c| sum[c] + u64::from(p[c]));
            count += 1;
        }
    }
    let [r, g, b] = sum.map(|v| v.checked_div(count).map(|v| v as u8));
    Some(Color::srgb_u8(r?, g?, b?))
}

/// The arenas battle.json lists: the files' names only.
fn read_stages(manifest: &serde_json::Value) -> Stages {
    let mut stages = Stages::default();
    for (name, entry) in manifest.as_object().into_iter().flatten() {
        let Some(file) = entry["path"].as_str() else { continue };
        if name == "btl_sky" {
            stages.sky = Some(file.to_owned());
            continue;
        }
        for m in entry["maps"].as_array().into_iter().flatten().filter_map(|m| m.as_str()) {
            stages.by_map.insert(m.to_owned(), name.clone());
        }
        if let Some(far) = entry["far"].as_str() {
            stages.far.insert(name.clone(), far.to_owned());
        }
        stages.files.insert(name.clone(), file.to_owned());
    }
    stages
}

/// The scenes of an arena's battle: the arena and, under an open sky, its far ring and the sky. Under the ground a cave arena keeps
/// its own ring (the rock wall behind it) and no sky; a room has neither.
fn stage_scenes<'a>(stages: &'a Stages, name: &str, set: FarSet) -> impl Iterator<Item = &'a String> {
    let outdoor = set == FarSet::Outdoor;
    let walled = outdoor || (set == FarSet::Cave && name.starts_with("btl_N_cave"));
    stages.files.get(name).or_else(|| stages.files.values().next()).into_iter()
        .chain(stages.far.get(name).filter(move |_| walled))
        .chain(stages.sky.iter().filter(move |_| outdoor))
}

/// The arena a battle of this place stands in: a made zone's by its ground, an old map's by battle.json; None: the far set.
fn place_arena(stages: &Stages, id: &str, map: Option<&firered_native_prototype::Map>, cell: usize, surfing: bool) -> Option<String> {
    match map {
        Some(map) if !map.heights.is_empty() => made_arena(map, cell, surfing, |n| stages.files.contains_key(n)),
        _ if map.map_or(FarSet::Outdoor, far_set) != FarSet::Outdoor => None,
        _ => Some(stages.by_map.get(id).cloned().unwrap_or_else(|| "btl_N_grass".into())),
    }
}

/// Every file a battle of this place may put on the screen: what the warm-up draws ahead.
fn place_scenes(stages: &Stages, id: &str, map: Option<&firered_native_prototype::Map>, cell: usize, surfing: bool) -> Vec<String> {
    let set = map.map_or(FarSet::Outdoor, far_set);
    let mut files: Vec<String> = place_arena(stages, id, map, cell, surfing).iter().flat_map(|name| stage_scenes(stages, name, set).cloned()).collect();
    // (on the world of a made place only the ground kind's far ring stands round the spot)
    if let Some(map) = map.filter(|map| !map.heights.is_empty() && set == FarSet::Outdoor) {
        if let Some(ring) = made_arena(map, cell, false, |n| stages.far.contains_key(n)).and_then(|name| stages.far.get(&name)) {
            if !files.contains(ring) {
                files.push(ring.clone());
            }
        }
    }
    files
}

#[path = "arena_warm.rs"]
pub(super) mod arena_warm;

pub(super) fn enabled(p: &Preferences, stages: &Stages) -> bool {
    p.battle_3d && !stages.files.is_empty()
}

/// Whether the shot stands in a set of its own (the versus shot's `backdrop`, and the intro film's two once the sky behind them has
/// turned white): the place's scenery is not drawn then, nor the people who stand round an arena battle.
pub(super) fn in_its_own_set(battle: bool, view: Option<super::battle_director::View>, film: Option<u32>) -> bool {
    battle && (view == Some(super::battle_director::View::Versus) || film.is_some_and(|f| firered_native_prototype::intro_film::behind_white(f) >= 1.))
}

/// The versus shot's backdrop: speed lines in FireRed's fire colours where the place's scenery would be (BL-3233).
#[derive(Component)]
pub(super) struct SpeedLines;

/// The target marker (R-2 D-9): a gold ring on the ground under the Pokemon a move is being aimed at in a double battle (the card it
/// belongs to is outlined in the same gold, `Screen::marked`).
#[derive(Component)]
pub(super) struct TargetMarker;

/// The ring's own radius, in metres, for a Pokemon of this height: a little wider than the Pokemon, never smaller than a small one's.
fn marker_radius(height: f32) -> f32 {
    (0.5 * height).clamp(0.45, 1.4)
}

/// The ball a catch throws (W3; design B-8: drawn by the game, no asset): a red top, a white band.
#[derive(Component)]
pub(super) struct BallPart(pub usize);

/// The drawn ball's own parts (hidden while a model of the ball is on the stage), of the ball in this slot.
#[derive(Component)]
pub(super) struct DrawnBall(pub usize);

/// The model that draws a ball item (0.11.0 W-2): Let's Go's own model for the five balls that have a pack (MASTER, ULTRA, GREAT,
/// POKE, PREMIER). The seven FireRed balls with no pack take the model nearest their own colours (include/constants/items.h
/// numbers; the colours are the balls' icons): LUXURY (black and gold) and SAFARI (dark) the ULTRA BALL's, DIVE and NET (blue) the
/// GREAT BALL's, TIMER and NEST (pale) the PREMIER BALL's, REPEAT (red) the POKE BALL's. One table: the battle, the heal machine
/// and the evolution scene all read it. Brilliant Diamond's own models of those seven (tools/letsgo/bdsp_balls.py, ob0205-ob0211, the
/// optional Brilliant Diamond row of Setup) draw them where they are in the game (`has`, the model catalog's test).
pub(super) fn ball_key(ball: u16, has: impl Fn(&str) -> bool) -> &'static str {
    let own = match ball {
        5 => Some("ball_safari"),
        6 => Some("ball_net"),
        7 => Some("ball_dive"),
        8 => Some("ball_nest"),
        9 => Some("ball_repeat"),
        10 => Some("ball_timer"),
        11 => Some("ball_luxury"),
        _ => None,
    };
    if let Some(key) = own.filter(|k| has(k)) {
        return key;
    }
    match ball {
        1 => "ball_master",
        2 => "ball_ultra",
        3 => "ball_great",
        12 => "ball_premier",
        // The seven with no pack (see above), one arm each.
        5 | 11 => "ball_ultra",
        6 | 7 => "ball_great",
        8 | 10 => "ball_premier",
        _ => "ball_poke",
    }
}
/// The clips the importer gives every ball model, by name (tools/letsgo/import_letsgo_balls.py BALL_CLIPS).
pub(super) const BALL_CLIP_NAMES: [&str; 9] = ["Absorb", "Open", "Fall", "Rock1", "Rock2", "Rock3", "Close", "Click", "Wait"];
/// The ball model is 8.5 cm across at its own size (its bounding box is 2 x 0.0423 m), the size Let's Go draws it at. The stage
/// draws every ball at that size, in the metres the people and the Pokemon stand in (1): the catch is read from the close shot
/// below (`CATCH_EYE`). The one place a ball's size is set: its height at rest and the drawn ball's parts follow it.
pub(super) const BALL_SCALE: f32 = 1.0;
/// Where the catch's close camera stands from the ball, by a rule (metres): this far towards the side the player's camera is on,
/// this far to the side of that line, this far above the ball's centre; and its lens.
const CATCH_BACK: f32 = 0.40;
const CATCH_SIDE: f32 = 0.16;
const CATCH_UP: f32 = 0.11;
const CATCH_FOV_DEGREES: f32 = 30.;
/// Where the wide view stands, in numbers, one row each case: how far behind the point it looks at, how high the eye, how far to the side,
/// and that point (metres, the stage's frame). The fifth number is its lens (the fitting
/// of the other shots reads the single's); the trainer's opening and the catch have their own numbers
/// (`VERSUS_*`, `CATCH_*`). Ours until Let's Go's own are measured: the measure goes in here.
#[derive(Clone, Copy, Debug)]
pub(super) struct Wide {
    pub distance: f32,
    pub height: f32,
    pub side: f32,
    pub look: Vec3,
    /// The vertical lens, in degrees.
    pub lens: f32,
}
impl Wide {
    pub(super) const fn eye(self) -> Vec3 {
        Vec3::new(self.side, self.height, self.look.z + self.distance)
    }
}
/// One against one: 0.9 m to the side puts its one Pokemon beside the foe.
pub(super) const WIDE_SINGLE: Wide = Wide { distance: 6.6, height: 1.5, side: 0.9, look: Vec3::new(-0.1, 0.45, -1.0), lens: 42. };
/// Two against two: straight on, the pair framing the foes.
pub(super) const WIDE_DOUBLE: Wide = Wide { distance: 6.6, height: 1.5, side: 0., look: Vec3::new(0., 0.45, -1.0), lens: 42. };
/// The player's camera, relative to the stage (the main view's eye).
const MAIN_EYE: Vec3 = WIDE_SINGLE.eye();

/// How far the ball's shadow reaches from its foot, in ball radii (the lowest point on the screen the shot must keep above the text box).
const CATCH_SHADOW: f32 = 1.5;
/// The room kept between the ball's lowest point and the text box's top edge, and between its top and the cards, as a fraction of the
/// screen's height.
const CATCH_MARGIN: f32 = 0.03;

/// Where points fall on the screen (0 the top edge, 1 the bottom) seen from `eye` towards `look` with the vertical lens `fov`;
/// the highest and the lowest of them. None when one is behind the camera.
fn span_of(eye: Vec3, look: Vec3, fov: f32, points: &[Vec3]) -> Option<(f32, f32)> {
    let forward = (look - eye).normalize_or_zero();
    let right = forward.cross(Vec3::Y).normalize_or_zero();
    let up = right.cross(forward);
    let half = (fov / 2.).tan();
    let mut span = (f32::MAX, f32::MIN);
    for p in points {
        let v = *p - eye;
        let z = v.dot(forward);
        if z <= 0.05 {
            return None;
        }
        let y = 0.5 - v.dot(up) / z / (2. * half);
        span = (span.0.min(y), span.1.max(y));
    }
    Some(span)
}

/// The ball's top, and the lowest point of it and its shadow (the shadow's edge nearest the camera), for the rest pose at `ball`.
fn catch_points(ball: Vec3, toward: Vec3) -> [Vec3; 2] {
    [ball + Vec3::Y * BALL_RADIUS, ball - Vec3::Y * BALL_RADIUS + toward * (BALL_RADIUS * CATCH_SHADOW)]
}

/// The catch's close view, by one rule: from the ball's own place, on the side of the stage the player's camera is on (`camera_at`),
/// a little to the side and above; aimed so the whole ball and its shadow sit in the middle of the free part of the screen, above
/// the text box (whose top edge is `safe_bottom`, from the layout's own numbers) and under the cards, with a margin, and drawn back
/// only as far as that needs. The eye and the point it looks at.
pub(super) fn catch_view(ball: Vec3, camera_at: Vec3, safe_bottom: f32) -> (Vec3, Vec3) {
    let toward = Vec3::new(camera_at.x - ball.x, 0., camera_at.z - ball.z).try_normalize().unwrap_or(Vec3::Z);
    let side = toward.cross(Vec3::Y);
    let fov = CATCH_FOV_DEGREES.to_radians();
    let points = catch_points(ball, toward);
    let (top_line, bottom_line) = (SAFE_TOP + CATCH_MARGIN, safe_bottom - CATCH_MARGIN);
    let mut k = 1.;
    let mut best = (ball, ball);
    for _ in 0..24 {
        let eye = ball + (toward * CATCH_BACK + side * CATCH_SIDE + Vec3::Y * CATCH_UP) * k;
        let mut look = ball + Vec3::Y * BALL_RADIUS * 0.3;
        let seen = (eye - look).length() * 2. * (fov / 2.).tan();
        for _ in 0..8 {
            let Some((top, bottom)) = span_of(eye, look, fov, &points) else { break };
            // Too low on the screen: look lower, and it rises.
            look.y -= ((top + bottom) / 2. - (top_line + bottom_line) / 2.) * seen;
        }
        best = (eye, look);
        if span_of(eye, look, fov, &points).is_some_and(|(top, bottom)| top >= top_line && bottom <= bottom_line) {
            break;
        }
        k *= 1.1;
    }
    best
}
/// Its radius at that scale: the model stands on its origin, so it hangs this far below the ball's centre.
pub(super) const BALL_RADIUS: f32 = 0.0423 * BALL_SCALE;

/// A line of a hidden close-up run's ball log (`--battle-flow-ball-close`): the file `ball-clip.log` in the run's folder.
fn ball_log(line: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("ball-clip.log") {
        let _ = writeln!(f, "{line}");
    }
}

/// A ball model standing in the stage's ball, for one ball key.
#[derive(Component)]
pub(super) struct BallModel {
    key: &'static str,
    /// Which of the stage's balls it stands in (a double battle's send-out of two has a second).
    slot: usize,
    /// Its animation player has the clips (they load after the scene).
    ready: bool,
    /// The model file's own handle, held for as long as the model stands: a `Gltf` asset nobody holds is unloaded as soon
    /// as it is loaded (a scene's handle keeps only the scene), so asking for it afresh each frame never found it, the
    /// clips never came in and the drawn stand-in ball (a sphere with no lid) was shown for every opening (BL-3242).
    gltf: Handle<bevy::gltf::Gltf>,
    /// The lid's turn when the model came in (its bind pose, closed), and whether it was ever off it while the ball fell or
    /// rocked: those clips turn the ball's waist and nothing else, so a lid left open by an earlier clip stayed open (BL-3242).
    lid_closed: Option<Quat>,
    lid_open_at_rest: bool,
    /// Some part of the drawn stand-in was seen while the model was shown (the hidden run fails on it).
    stand_in_drawn: bool,
}
impl BallModel {
    /// The lid stood open while the ball fell or rocked (the hidden run fails on it).
    pub(super) fn lid_open_at_rest(&self) -> bool {
        self.lid_open_at_rest
    }
    pub(super) fn stand_in_drawn(&self) -> bool {
        self.stand_in_drawn
    }
    /// The model is drawn: its clips are in and it is not hidden (the hidden run checks that an opening shows it, BL-3242).
    pub(super) fn is_shown(&self, visibility: &Visibility) -> bool {
        self.ready && *visibility != Visibility::Hidden
    }
}
/// On the model's animation player: the graph's node of each clip, and the clip posed now.
#[derive(Component)]
pub(super) struct BallClips {
    key: &'static str,
    slot: usize,
    nodes: [AnimationNodeIndex; 9],
    /// Each clip's own length, seconds (`AnimationClip::duration`): the director's beat is stretched over it (`clip_moment`).
    lengths: [f32; 9],
    current: Option<usize>,
    /// Every part of the model as it came in (the bind pose): a clip that does not turn a part leaves it as the clip before
    /// it left it, so each clip starts from this.
    bind: Vec<(Entity, Transform)>,
}

/// Brings the ball's model and its clips in for the ball item the director is showing, and poses the clip the director
/// asks for. A ball with no model (an older import, or none of Let's Go's) stays the drawn one.
#[allow(clippy::too_many_arguments)]
pub(super) fn ball_model(
    mut c: Commands,
    director: Res<super::battle_director::Director>,
    state: Res<StageState>,
    catalog: Res<models::Catalog>,
    gltfs: Res<Assets<bevy::gltf::Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut parent: Query<(Entity, &mut Transform, &BallPart)>,
    mut models: Query<(Entity, &mut BallModel, &mut Visibility), Without<DrawnBall>>,
    mut drawn: Query<(&DrawnBall, &mut Visibility), Without<BallModel>>,
    drawn_seen: Query<(&DrawnBall, &InheritedVisibility)>,
    children: Query<&Children>,
    mut players: Query<(Entity, &mut AnimationPlayer, Option<&mut BallClips>)>,
    mut bones: Query<(&Name, &mut Transform, Option<&bevy::animation::AnimationTarget>, Option<&ChildOf>), Without<BallPart>>,
    clip_assets: Res<Assets<AnimationClip>>,
) {
    if std::env::args().any(|a| a == "--battle-flow-ball-close") && matches!(director.player.ball, Some(super::battle_director::Ball::Opening(_))) {
        for (name, t, target, parent) in &bones {
            if matches!(name.as_str(), "UpperParts" | "LowerParts") {
                let players_now: Vec<String> = players.iter().map(|(e, p, _)| format!("{e:?} playing {}", p.playing_animations().count())).collect();
                ball_log(&format!("bone {name} rot {:?} target {:?} parent {:?} players {players_now:?}", t.rotation.to_array().map(|v| (v * 100.).round() / 100.), target.map(|t| t.player), parent.map(|p| p.parent())));
            }
        }
    }
    for slot in 0..2usize {
    let view = director.player.ball_view(slot);
    let on = view.ball.is_some() && state.spawned;
    let key = ball_key(view.item, |k| catalog.has(k));
    let has = catalog.has(key);
    if slot == 0 && on && std::env::args().any(|a| a == "--battle-flow-ball-close") {
        use std::sync::atomic::{AtomicU32, Ordering};
        static LOGGED: AtomicU32 = AtomicU32::new(0);
        if LOGGED.fetch_add(1, Ordering::Relaxed) < 4 {
            ball_log(&format!("ball_model: key {key} has {has} models {} spawned {}", models.iter().count(), models.iter().map(|(_, m, _)| format!("{}:{}", m.key, m.ready)).collect::<Vec<_>>().join(",")));
        }
    }
    let Some((parent, mut parent_at)) = parent.iter_mut().find(|(_, _, p)| p.0 == slot).map(|(e, t, _)| (e, t)) else { continue };
    // The model is brought in as the battle's stage is up, hidden, so its scene is loaded and its clips are in by the time the
    // first ball is shown (a ball first asked for at its opening showed the drawn stand-in, which has no lid to open).
    if state.spawned && has && !models.iter().any(|(_, m, _)| m.key == key && m.slot == slot) {
        let scene = catalog.scene(key);
        c.entity(parent).with_children(|p| {
            p.spawn((
                BallModel { key, slot, ready: false, gltf: catalog.gltf(key), lid_closed: None, lid_open_at_rest: false, stand_in_drawn: false },
                SceneRoot(scene),
                // The model's own clips (the closed pose, the fall, the rocks, the opening) all stand the ball one radius above its
                // bind pose (the file's lowest point is 0.0423 m above the model's origin in every clip, 0 in the bind pose), so the
                // model hangs two radii below the ball's centre: one for the ball's own half height, one for the clips' lift
                // (at one radius only, the ball floated a radius above its shadow, BL-3242).
                Transform::from_translation(Vec3::NEG_Y * (BALL_RADIUS * 2.)).with_scale(Vec3::splat(BALL_SCALE)),
                Visibility::Hidden,
            ));
        });
        continue;
    }
    let mut shown = false;
    for (entity, mut model, mut visibility) in models.iter_mut().filter(|(_, m, _)| m.slot == slot) {
        if !model.ready {
            // Its clips: the glTF's named animations, once the file and its scene are both there.
            let Some(gltf) = gltfs.get(&model.gltf) else {
                if std::env::args().any(|a| a == "--battle-flow-ball-close") {
                    ball_log("gltf not loaded");
                }
                continue;
            };
            let names: Vec<Handle<AnimationClip>> = BALL_CLIP_NAMES.iter().filter_map(|n| gltf.named_animations.get(*n).cloned()).collect();
            if names.len() != BALL_CLIP_NAMES.len() {
                ball_log(&format!("clips found {} of {}: {:?}", names.len(), BALL_CLIP_NAMES.len(), gltf.named_animations.keys().collect::<Vec<_>>()));
                continue;
            }
            // Each clip's own length, once the clips are in the assets (they come with the file).
            let Some(lengths) = names.iter().map(|h| clip_assets.get(h).map(|a| a.duration())).collect::<Option<Vec<f32>>>() else {
                ball_log("clips not loaded");
                continue;
            };
            let lengths: [f32; 9] = std::array::from_fn(|i| lengths[i]);
            let (graph, indices) = AnimationGraph::from_clips(names);
            let graph = graphs.add(graph);
            let bind: Vec<(Entity, Transform)> = children.iter_descendants(entity).filter_map(|e| bones.get(e).ok().map(|(_, t, _, _)| (e, *t))).collect();
            model.lid_closed = children.iter_descendants(entity).find_map(|e| bones.get(e).ok().filter(|(n, ..)| n.as_str() == "UpperParts").map(|(_, t, _, _)| t.rotation));
            for e in children.iter_descendants(entity) {
                if players.get(e).is_ok() {
                    c.entity(e).try_insert((AnimationGraphHandle(graph.clone()), BallClips { key: model.key, slot, nodes: std::array::from_fn(|i| indices[i]), lengths, current: None, bind: bind.clone() }));
                    model.ready = true;
                    ball_log(&format!("ready: model {} player {e:?}", model.key));
                }
            }
            continue;
        }
        let this = on && model.key == key;
        *visibility = if this { Visibility::Inherited } else { Visibility::Hidden };
        shown |= this;
        // While the ball falls or rocks its lid is shut: the proof of the reset below.
        if this && matches!(view.clip, Some((super::battle_director::BallClip::Fall | super::battle_director::BallClip::Rock(_), t)) if t > 0.05) {
            let lid = children.iter_descendants(entity).find_map(|e| bones.get(e).ok().filter(|(n, ..)| n.as_str() == "UpperParts").map(|(_, t, _, _)| t.rotation));
            if let (Some(lid), Some(closed)) = (lid, model.lid_closed) {
                model.lid_open_at_rest |= lid.angle_between(closed) > 0.1;
            }
            model.stand_in_drawn |= drawn_seen.iter().any(|(d, v)| d.0 == slot && v.get());
        }
    }
    if slot == 0 && std::env::args().any(|a| a == "--battle-flow-ball-close") && matches!(view.ball, Some(super::battle_director::Ball::Opening(_))) {
        ball_log(&format!("opening: on {on} has {has} shown {shown}"));
    }
    // A model's own clips rock and open it: the drawn ball's tilt and burst are not added to them.
    if on && shown {
        if matches!(view.ball, Some(super::battle_director::Ball::Resting(_) | super::battle_director::Ball::Opening(_))) {
            parent_at.rotation = Quat::IDENTITY;
        }
        if matches!(view.ball, Some(super::battle_director::Ball::Opening(_))) {
            parent_at.scale = Vec3::ONE;
        }
    }
    // The drawn ball shows only where no model is.
    for (_, mut v) in drawn.iter_mut().filter(|(d, _)| d.0 == slot) {
        *v = if on && !shown { Visibility::Inherited } else { Visibility::Hidden };
    }
    // The clip the director asks for, posed at its moment (paused, set each frame); none: the ball as it stands.
    for (_, mut player, clips) in &mut players {
        let Some(mut clips) = clips else { continue };
        if clips.key != key || clips.slot != slot || !on {
            continue;
        }
        use super::battle_director::BallClip;
        let want = view.clip.map(|(clip, t)| {
            let i = match clip {
                BallClip::Absorb => 0,
                BallClip::Open => 1,
                BallClip::Fall => 2,
                BallClip::Rock(n) => 3 + usize::from(n.min(2)),
                BallClip::Click => 7,
            };
            (i, t)
        });
        // With no clip asked (in the hand, in flight) the ball is CLOSED: the Open clip at its first frame. Bevy leaves
        // a stopped clip's last pose on the bones, so a ball used before came back open (BL-3236 point 6).
        let want = want.or(Some((1, 0.)));
        if std::env::args().any(|a| a == "--battle-flow-ball-close") {
            ball_log(&format!("clip want {want:?} current {:?} key {} seek {:?}", clips.current, clips.key, clips.current.and_then(|i| player.animation(clips.nodes[i]).map(|a| (a.seek_time(), a.is_paused())))));
        }
        match want {
            Some((i, t)) => {
                if clips.current != Some(i) {
                    for (e, bind) in &clips.bind {
                        if let Ok((_, mut t, _, _)) = bones.get_mut(*e) {
                            *t = *bind;
                        }
                    }
                    player.stop_all();
                    player.play(clips.nodes[i]);
                    clips.current = Some(i);
                }
                if let Some(active) = player.animation_mut(clips.nodes[i]) {
                    active.seek_to(clip_moment(i, t, clips.lengths[i]));
                    active.pause();
                }
            }
            None => {
                if clips.current.take().is_some() {
                    player.stop_all();
                }
            }
        }
    }
    }
}

/// A mesh of the catch's ball whose material is a darkened copy (BUG-4aaecb82): the handle it had is kept here and put back when the shade
/// is over.
#[derive(Component)]
pub(super) struct Shaded {
    standard: Option<(Handle<StandardMaterial>, Handle<StandardMaterial>)>,
    field: Option<(Handle<super::letsgo_material::FieldMaterial>, Handle<super::letsgo_material::FieldMaterial>)>,
}

/// A colour darkened as FireRed blends a palette toward black by `shade` (0 none to 1 black): each channel times `1 - shade`, alpha kept.
pub(super) fn shaded(c: Color, shade: f32) -> Color {
    Color::LinearRgba(dimmed(c.to_linear(), shade))
}
/// A linear colour (a material's glow) darkened the same way.
fn dimmed(l: LinearRgba, shade: f32) -> LinearRgba {
    let k = (1. - shade).clamp(0., 1.);
    LinearRgba::new(l.red * k, l.green * k, l.blue * k, l.alpha)
}

/// The catch's ball at its click (FireRed's SpriteCB_ThrowBall_DoClick: the ball's palette blended 6/16 toward black, faded back):
/// the meshes of the ball's model get copies of their materials darkened by `Player::ball_shade`; when it is over the very handles
/// they had are put back and the copies dropped (the model's materials are shared, never written).
#[allow(clippy::too_many_arguments)]
pub(super) fn shade_ball(
    mut c: Commands,
    director: Res<super::battle_director::Director>,
    balls: Query<(Entity, &BallModel)>,
    children: Query<&Children>,
    standard: Query<(&MeshMaterial3d<StandardMaterial>, Option<&Shaded>)>,
    field: Query<(&MeshMaterial3d<super::letsgo_material::FieldMaterial>, Option<&Shaded>)>,
    mut std_assets: ResMut<Assets<StandardMaterial>>,
    mut field_assets: ResMut<Assets<super::letsgo_material::FieldMaterial>>,
    mut last: Local<f32>,
) {
    let shade = director.player.ball_shade();
    if shade == *last {
        return;
    }
    *last = shade;
    // The catch's ball is the first slot's (a double's second ball is only ever a send-out's).
    for (root, _) in balls.iter().filter(|(_, b)| b.slot == 0) {
        for e in children.iter_descendants(root) {
            if let Ok((m, had)) = standard.get(e) {
                match (shade > 0., had.and_then(|h| h.standard.clone())) {
                    (true, Some((original, copy))) => {
                        let src = std_assets.get(&original).map(|o| (o.base_color, o.emissive));
                        if let (Some((colour, glow)), Some(mat)) = (src, std_assets.get_mut(&copy)) {
                            mat.base_color = shaded(colour, shade);
                            mat.emissive = dimmed(glow, shade);
                        }
                    }
                    (true, None) => {
                        let Some(mut copy) = std_assets.get(&m.0).cloned() else { continue };
                        copy.base_color = shaded(copy.base_color, shade);
                        copy.emissive = dimmed(copy.emissive, shade);
                        let copy = std_assets.add(copy);
                        c.entity(e).try_insert((Shaded { standard: Some((m.0.clone(), copy.clone())), field: None }, MeshMaterial3d(copy)));
                    }
                    (false, Some((original, copy))) => {
                        c.entity(e).try_insert(MeshMaterial3d(original)).remove::<Shaded>();
                        std_assets.remove(&copy);
                    }
                    (false, None) => {}
                }
            }
            if let Ok((m, had)) = field.get(e) {
                match (shade > 0., had.and_then(|h| h.field.clone())) {
                    (true, Some((original, copy))) => {
                        let src = field_assets.get(&original).map(|o| (o.base.base_color, o.base.emissive));
                        if let (Some((colour, glow)), Some(mat)) = (src, field_assets.get_mut(&copy)) {
                            mat.base.base_color = shaded(colour, shade);
                            mat.base.emissive = dimmed(glow, shade);
                        }
                    }
                    (true, None) => {
                        let Some(mut copy) = field_assets.get(&m.0).cloned() else { continue };
                        copy.base.base_color = shaded(copy.base.base_color, shade);
                        copy.base.emissive = dimmed(copy.base.emissive, shade);
                        let copy = field_assets.add(copy);
                        c.entity(e).try_insert((Shaded { standard: None, field: Some((m.0.clone(), copy.clone())) }, MeshMaterial3d(copy)));
                    }
                    (false, Some((original, copy))) => {
                        c.entity(e).try_insert(MeshMaterial3d(original)).remove::<Shaded>();
                        field_assets.remove(&copy);
                    }
                    (false, None) => {}
                }
            }
        }
    }
}

/// Where in clip `i` (BALL_CLIP_NAMES' order) the ball is `t` seconds into the director's beat for it: the beat lasts the
/// director's own time (battle_director's ABSORB_SECS and the rest, Let's Go's clip lengths, FireRed's pace), and a model's
/// clip of another length (Brilliant Diamond's balls play theirs at 30 frames a second, longer) is stretched over it, so it
/// begins and ends with the beat. A Let's Go clip is its beat's length, and plays as it is.
fn clip_moment(i: usize, t: f32, length: f32) -> f32 {
    use super::battle_director::{ABSORB_SECS, CLICK_SECS, FALL_SECS, OPEN_SECS, ROCK_SECS};
    let beat = match i {
        0 => ABSORB_SECS,
        1 => OPEN_SECS,
        2 => FALL_SECS,
        3..=5 => ROCK_SECS[i - 3],
        7 => CLICK_SECS,
        _ => panic!("the director asks for no {} clip", BALL_CLIP_NAMES[i]),
    };
    t / beat * length
}

/// Places the balls the director describes: in an arc from the player's side to the Pokemon, then on the
/// ground in front of it, tilting as it rocks; gone when no catch plays. A double battle's send-out of two has a second.
pub(super) fn ball(
    director: Res<super::battle_director::Director>,
    state: Res<StageState>,
    screen: Res<battle_screen::Screen>,
    hands: Res<Hands>,
    mut origin: Local<[Option<Vec3>; 2]>,
    mut balls: Query<(&BallPart, &mut Transform, &mut Visibility)>,
) {
    use super::battle_director::Ball;
    let layout = Layout::of(&screen);
    for (part, mut t, mut v) in &mut balls {
        let slot = part.0.min(1);
        let view = director.player.ball_view(slot);
        let Some(b) = view.ball.filter(|_| state.spawned) else {
            *v = Visibility::Hidden;
            origin[slot] = None;
            continue;
        };
        if !matches!(b, Ball::Flying(_)) {
            origin[slot] = None;
        }
        *v = Visibility::Inherited;
        // The ball is thrown from the side that owns it and lands in front of the Pokemon it holds (a catch: the player's
        // ball, the foe's Pokemon; a send-out: the trainer's ball, its own Pokemon).
        let from = match view.from {
            0 => spot(0) + Vec3::new(0.3, 1.1, 0.),
            _ => spot(1) + Vec3::new(0.3, 1.4, -1.6),
        };
        // (A single battle's ball side is 0 or 1; a double's is the battler, 0 to 3.)
        let side = view.side.min(layout.count() - 1);
        // The ball lies on the ground: its centre is one radius above it.
        let rest = layout.battler(side) + Vec3::new(0., BALL_RADIUS, if side & 1 == 1 { 0.35 } else { -0.35 });
        match b {
            // A trainer's ball: in its hand until the throw lets it go, from the hand's place at that moment to the Pokemon's
            // spot, and back to the hand when the Pokemon is recalled.
            Ball::Held => {
                // The hand that holds it: the thrower's (a catch's ball leaves the player's hand while the Pokemon it is thrown
                // at is on the other side).
                t.translation = hand_or_reach(&hands, layout, view.hand.unwrap_or(side & 1));
                t.rotation = Quat::IDENTITY;
                t.scale = Vec3::ONE;
            }
            Ball::Returning(k) => {
                let arc = (k * std::f32::consts::PI).sin() * 0.4;
                t.translation = rest.lerp(hand_or_reach(&hands, layout, view.hand.unwrap_or(side & 1)), k) + Vec3::Y * arc;
                t.rotation = Quat::from_rotation_x(k * 9.);
                t.scale = Vec3::ONE;
            }
            Ball::Flying(k) => {
                let from = match view.hand {
                    Some(thrower) => *origin[slot].get_or_insert_with(|| hand_or_reach(&hands, layout, thrower)),
                    None => from,
                };
                let arc = (k * std::f32::consts::PI).sin() * 1.2;
                t.translation = from.lerp(rest, k) + Vec3::Y * arc;
                t.rotation = Quat::from_rotation_x(k * 9.);
                t.scale = Vec3::ONE;
            }
            Ball::Resting(tilt) => {
                t.translation = rest;
                t.rotation = Quat::from_rotation_z(tilt);
                t.scale = Vec3::ONE;
            }
            Ball::Opening(_) => {
                t.translation = rest;
                t.rotation = Quat::IDENTITY;
                // Nothing scales a ball up "to be seen": the lid's own clip opens it.
                t.scale = Vec3::ONE;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    p: Res<Preferences>,
    s: Res<Simulation>,
    screen: Res<battle_screen::Screen>,
    stages: Res<Stages>,
    mut state: ResMut<StageState>,
    parts: Query<Entity, With<StagePart>>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    balls: Query<Entity, With<BallPart>>,
    director: Res<super::battle_director::Director>,
    catalog: Res<models::Catalog>,
    mut marker: Query<(&mut Transform, &mut Visibility), (With<TargetMarker>, Without<StagePart>)>,
    mut part_vis: Query<&mut Visibility, (With<StagePart>, Without<TargetMarker>)>,
    server: Res<AssetServer>,
) {
    let versus = in_its_own_set(screen.active, director.player.view, screen.film);
    for mut visibility in &mut part_vis {
        let want = if versus { Visibility::Hidden } else { Visibility::Inherited };
        if *visibility != want {
            *visibility = want;
        }
    }
    // The balls exist once each (a single battle's one, and a double's second), hidden until a catch or a send-out plays.
    if balls.is_empty() {
        let red = materials.add(StandardMaterial { base_color: Color::srgb_u8(214, 40, 40), perceptual_roughness: 0.5, ..default() });
        let white = materials.add(StandardMaterial { base_color: Color::srgb_u8(240, 240, 236), perceptual_roughness: 0.5, ..default() });
        let dark = materials.add(StandardMaterial { base_color: Color::srgb_u8(30, 30, 30), ..default() });
        // The drawn fallback ball, every part in the ball's own size: one scale (BALL_RADIUS) for all of them.
        let k = BALL_RADIUS / 0.12;
        for slot in 0..2usize {
            c.spawn((BallPart(slot), Transform::default(), Visibility::Hidden)).with_children(|b| {
                b.spawn((DrawnBall(slot), Mesh3d(meshes.add(Sphere::new(BALL_RADIUS))), MeshMaterial3d(red.clone())));
                // The white lower half: a slightly larger flattened sphere below the middle.
                // Every part of the stand-in is marked: a model of the ball hides them all (the white half, the band and the button stayed
                // drawn under the model's own ball, which looked like a second ball stacked below it, BL-3242).
                b.spawn((DrawnBall(slot), Mesh3d(meshes.add(Sphere::new(0.121 * k))), MeshMaterial3d(white.clone()), Transform::from_xyz(0., -0.03 * k, 0.).with_scale(Vec3::new(1., 0.75, 1.))));
                b.spawn((DrawnBall(slot), Mesh3d(meshes.add(Cylinder::new(0.123 * k, 0.018 * k))), MeshMaterial3d(dark.clone())));
                b.spawn((DrawnBall(slot), Mesh3d(meshes.add(Cylinder::new(0.035 * k, 0.02 * k))), MeshMaterial3d(dark.clone()), Transform::from_xyz(0., 0., 0.118 * k).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))));
            });
        }
    }
    // The marker under the Pokemon being aimed at (a double battle's target pick): one ring, moved to it.
    if marker.is_empty() {
        let material = materials.add(StandardMaterial { base_color: super::ui_tokens::GOLD, unlit: true, fog_enabled: false, cull_mode: None, double_sided: true, ..default() });
        c.spawn((TargetMarker, Mesh3d(meshes.add(Annulus::new(0.84, 1.0))), MeshMaterial3d(material), Transform::default(), Visibility::Hidden));
    }
    let aimed = screen.marked().filter(|b| screen.active && state.spawned && *b < screen.battle.mons.len());
    for (mut at, mut visibility) in &mut marker {
        let want = if aimed.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if *visibility != want {
            *visibility = want;
        }
        if let Some(b) = aimed {
            let key = director.player.kind_on(b, director.directing(), &screen.battle);
            let height = if catalog.has(&key) { catalog.height(&key) } else { 0.7 };
            let pulse = 1. + 0.05 * (time.elapsed_secs() * 6.).sin();
            at.translation = Layout::of(&screen).battler(b) + director.player.body[b] + director.player.slide[b] + Vec3::Y * 0.04;
            at.rotation = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
            at.scale = Vec3::splat(marker_radius(height) * pulse);
        }
    }
    let want = screen.active && enabled(&p, &stages);
    if let Some(why) = screen.active.then(|| no_stage_reason(p.battle_3d, stages.files.len())).flatten() {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| warn!("[battle] {why}"));
    }
    if want && !state.spawned {
        // Outdoors, where the strip of the world fits, the world is the stage (BS-1): nothing of the far stage is drawn.
        let map = s.world.maps.iter().find(|m| m.id == s.game.map);
        let set = if screen.film.is_some() { FarSet::Outdoor } else { map.map_or(FarSet::Outdoor, far_set) };
        // A made zone's arena is chosen by the place, an old map's by battle.json; None: the far set.
        let here = map.map_or(0, |map| s.game.position.1 as usize * map.width() + s.game.position.0 as usize);
        let arena = place_arena(&stages, &s.game.map, map, here, s.game.surf.is_some());
        let arena = arena_named(screen.film.is_some(), arena);
        state.behind = arena.as_ref().filter(|name| set == FarSet::Cave && name.starts_with("btl_N_cave")).and_then(|name| stages.far.get(name))
            .and_then(|file| std::fs::read(super::models::asset_root().join(file)).ok()).and_then(|bytes| wall_colour(&bytes));
        state.wait_walls = arena.as_ref().filter(|_| state.world.is_none()).and_then(|name| stages.files.get(name)).map_or_else(Vec::new, |file| firered_native_prototype::world_zone::model_faces(&super::models::asset_root().join(file)));
        let walls = state.wait_walls.iter().map(|t| t.map(|v| (Vec3::from(v) + STAGE).to_array()));
        state.arena_sight = (!state.wait_walls.is_empty()).then(|| Sight::new(walls, STAGE));
        if state.world.is_none() && arena.is_none() {
            spawn_far_set(&mut c, &mut meshes, &mut materials, set);
        } else if let (None, Some(name)) = (state.world, arena) {
            for file in stage_scenes(&stages, &name, set) {
                let scene: Handle<Scene> = server.load(GltfAssetLabel::Scene(0).from_asset(file.clone()));
                c.spawn((StagePart, SceneRoot(scene), Transform::from_translation(STAGE).with_scale(Vec3::splat(LG_SCALE))));
            }
        }
        // On a made zone's own floor the horizon is closed by the ground kind's far ring, stood round the spot (D-1768).
        if let (Some(frame), Some(map)) = (state.world, map) {
            if !map.heights.is_empty() && set == FarSet::Outdoor {
                let cell = s.game.position.1 as usize * map.width() + s.game.position.0 as usize;
                let ring = made_arena(map, cell, false, |n| stages.far.contains_key(n)).and_then(|name| stages.far.get(&name));
                if let Some(file) = ring {
                    let scene: Handle<Scene> = server.load(GltfAssetLabel::Scene(0).from_asset(file.clone()));
                    c.spawn((StagePart, SceneRoot(scene), Transform::from_translation(frame.origin).with_scale(Vec3::splat(LG_SCALE))));
                }
            }
        }
        // (another arena, other walls: the clips are fitted again even where the same battlers stand)
        state.arc.key.clear();
        state.spawned = true;
        state.started = time.elapsed_secs();
        state.legend_from = None;
        state.at_home = 0.;
        state.shake_seen = director.player.shake_serial;
    } else if !want && state.spawned {
        for e in &parts {
            c.entity(e).despawn();
        }
        state.spawned = false;
    }
    // A hit the director shows shakes the camera (nothing guesses it from the HP).
    if want && director.player.shake_serial != state.shake_seen {
        state.shake_seen = director.player.shake_serial;
        state.shake = time.elapsed_secs();
    }
}

/// The arena a battle stands in: the intro film's is the grass, whatever the save's place.
pub(super) fn arena_named(film: bool, otherwise: Option<String>) -> Option<String> {
    if film { Some("btl_N_grass".into()) } else { otherwise }
}

#[cfg(test)]
mod film_arena_tests {
    use super::arena_named;

    #[test]
    fn a_film_fights_on_the_grass_arena_whatever_the_map() {
        let cave = Some("btl_N_cave".to_string());
        assert_eq!(arena_named(true, cave.clone()).as_deref(), Some("btl_N_grass"));
        assert_eq!(arena_named(true, None).as_deref(), Some("btl_N_grass"));
        assert_eq!(arena_named(false, cave.clone()), cave);
    }
}

/// FireRed's own picture of the unidentified GHOST (gGhostFrontPic: `battle/ghost_front.png`, made by Setup from the player's file) on
/// the foe's spot of the stage: a flat picture facing the player's side, as FireRed draws every Pokemon. Let's Go has no model of
/// this GHOST (Setup makes none), so the picture is what stands there.
#[derive(Component)]
pub(super) struct GhostBoard;
/// How tall the GHOST's picture stands, in metres (about a middle-sized Pokemon's model).
const GHOST_BOARD_HEIGHT: f32 = 1.4;

pub(super) fn ghost_board(
    mut c: Commands,
    p: Res<Preferences>,
    stages: Res<Stages>,
    screen: Res<battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut boards: Query<(Entity, &mut Transform), With<GhostBoard>>,
) {
    let directed = screen.active && director.directing();
    let key = firered_native_prototype::battle::kind_key_of(firered_native_prototype::battle::GHOST_KIND);
    let want = screen.active && p.pokemon_models && enabled(&p, &stages) && director.player.kind_on(1, directed, &screen.battle) == key && !(directed && director.player.gone[1]);
    if !want {
        for (e, _) in &boards {
            c.entity(e).despawn();
        }
        return;
    }
    // Where it stands: the foe's spot, its step toward the player when it dodges, narrower while the unveiling pinches it away.
    let (lunge, width) = if directed { (director.player.lunge[1], (1. - director.player.squeezed[1]).max(0.02)) } else { (0., 1.) };
    let at = spot(1) + Vec3::Y * (GHOST_BOARD_HEIGHT * 0.5) + battle_strip::current().dir(Vec3::Z * lunge);
    if boards.is_empty() {
        let super::ui_parts::Portrait::Battle(picture) = super::portraits::fallback(&server, &key) else { return };
        let material = materials.add(StandardMaterial { base_color_texture: Some(picture), unlit: true, alpha_mode: AlphaMode::Blend, double_sided: true, cull_mode: None, ..default() });
        c.spawn((
            GhostBoard,
            Mesh3d(meshes.add(Rectangle::new(1., 1.))),
            MeshMaterial3d(material),
            Transform::from_translation(at).with_rotation(facing(1)).with_scale(Vec3::new(GHOST_BOARD_HEIGHT * width, GHOST_BOARD_HEIGHT, 1.)),
            Visibility::Inherited,
        ));
    }
    for (_, mut t) in &mut boards {
        t.translation = at;
        t.scale = Vec3::new(GHOST_BOARD_HEIGHT * width, GHOST_BOARD_HEIGHT, 1.);
    }
}

/// A battler of a kind with no model, drawn as FireRed's own picture standing on its spot and turned to the camera (0.21.0, billboard.rs):
/// the front picture for the foe, the back for the player's side, the shiny pair for a shiny Pokemon.
#[derive(Component)]
pub(super) struct BattleBoard {
    slot: usize,
    key: String,
    shiny: bool,
}
impl BattleBoard {
    /// The kind this picture stands in for (the looks smoke's kind proof).
    pub(super) fn key(&self) -> &str {
        &self.key
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn battle_boards(
    mut c: Commands,
    p: Res<Preferences>,
    stages: Res<Stages>,
    screen: Res<battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
    catalog: Res<models::Catalog>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut files: Local<HashMap<String, bool>>,
    mut boards: Query<(Entity, &BattleBoard, &mut Transform, &mut Visibility)>,
) {
    use super::billboard as b;
    let directed = screen.active && director.directing();
    let layout = Layout::of(&screen);
    let ghost = firered_native_prototype::battle::kind_key_of(firered_native_prototype::battle::GHOST_KIND);
    let on = screen.active && p.pokemon_models && enabled(&p, &stages);
    // What each battler should stand as now: (the kind's key, shiny), for the ones whose kind has no model and has a picture.
    let mut want: Vec<Option<(String, bool)>> = Vec::new();
    for slot in 0..layout.count().min(screen.battle.mons.len()) {
        let shown = director.player.kind_on(slot, directed, &screen.battle);
        let mon = &screen.battle.mons[slot];
        // The picture is the look's own (an UNOWN's letter, CASTFORM's look, DEOXYS's ATTACK Forme; a Mega's form has none: its plain kind's),
        // the GHOST's is `ghost_board`'s.
        let key = mon.picture_key();
        let stand = on && key != ghost && shown != ghost && !catalog.has(&shown);
        let shiny = mon.is_shiny();
        let found = stand
            && b::battle_file(|f| *files.entry(f.to_owned()).or_insert_with(|| b::exists(f)), &key, slot, shiny).is_some();
        want.push(found.then_some((key, shiny)));
    }
    for (e, board, mut at, mut visible) in &mut boards {
        let same = want.get(board.slot).is_some_and(|w| w.as_ref() == Some(&(board.key.clone(), board.shiny)));
        if !same {
            c.entity(e).despawn();
            continue;
        }
        let slot = board.slot;
        let gone = director.player.gone[slot] || director.player.held_gone[slot];
        // It shrinks into its ball and grows out of it (`inside`), as the model's scene does.
        let size = b::BATTLE_FRAME_M * (1. - director.player.inside[slot]).clamp(0.02, 1.) * (1. - director.player.squeezed[slot]).clamp(0.02, 1.);
        at.translation = layout.battler(slot) + director.player.body[slot] + director.player.slide[slot] + Vec3::Y * (size * 0.5);
        at.scale = Vec3::new(size, size, 1.);
        *visible = if gone { Visibility::Hidden } else { Visibility::Inherited };
    }
    for (slot, w) in want.iter().enumerate() {
        let Some((key, shiny)) = w else { continue };
        if boards.iter().any(|(_, board, _, _)| board.slot == slot) {
            continue;
        }
        let Some(file) = b::battle_file(|f| files.get(f).copied().unwrap_or(false), key, slot, *shiny) else { continue };
        let (mesh, material) = b::parts(&server, &mut meshes, &mut materials, &file);
        c.spawn((
            BattleBoard { slot, key: key.clone(), shiny: *shiny },
            b::Billboard,
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::from_translation(layout.battler(slot) + Vec3::Y * (b::BATTLE_FRAME_M * 0.5)).with_scale(Vec3::new(b::BATTLE_FRAME_M, b::BATTLE_FRAME_M, 1.)),
            Visibility::Inherited,
        ));
    }
}

/// The camera's vertical field of view.
const FOV_Y_DEGREES: f32 = WIDE_SINGLE.lens;
/// How long home is watched before Let's Go's clips take their turn (ours: no file says).
const HOME_FIRST_SECS: f32 = 4.;

/// A made move that brings no view of its own: it is told from home, its camera steps laid on that view (`made_play`), and none of
/// the stage's own shots runs under it (BUG-5e1a7c58: the side view and the give-way swung under RAGE and BLIZZARD).
fn told_from_home(made: Option<&firered_native_prototype::made_move::Made>) -> bool {
    made.is_some_and(|m| m.view.is_none())
}

/// Under a made move told from home none of the stage's own shots runs, nor stands waiting for the move's end.
fn shots_stand_down(side_k: &mut f32, move_k: &mut f32) {
    (*side_k, *move_k) = (0., 0.);
}

/// What the drawn home view follows: whether something is told (still) or the battle waits (turning), and what it is told from (`told_from`).
#[derive(PartialEq, Debug)]
pub(super) struct HomeSubject(bool, Vec<i32>);

/// What one picture says of a single battle to the home view: the row's two spots (the stage's frame) and where each lies in the world; the
/// Pokemon standing on each, by its kind's own figures (`standing`) and as posed in this picture (`drawn`); RED and whether his model has
/// shown its head; those who stand by; the picture's safe part; and the row's own view (eye, aim).
#[derive(Clone)]
struct HomeSaid {
    spots: [Vec3; 2],
    world: [Vec3; 2],
    standing: [Option<battle_seen::Body>; 2],
    /// (not read: the home view takes no figure from a pose; a test breathes them)
    #[cfg_attr(not(test), allow(dead_code))]
    drawn: [Option<battle_seen::Body>; 2],
    red: battle_seen::Body,
    red_seen: bool,
    by: Vec<battle_seen::Body>,
    safe: battle_waiting::Safe,
    row_view: (Vec3, Vec3),
}

/// The single battle's home view, kept (Let's Go: the view of both stands until another Pokemon stands): the bodies last seen on the two
/// spots and the view as last told from them.
#[derive(Default)]
pub(super) struct HomeKept {
    last: [Option<battle_seen::Body>; 2],
    told: Option<HomeTold>,
}

/// Home as told: what from, and the view that stands (eye, aim, lens); `turns`: it is the place home itself told, so the slow turn may
/// start from it.
struct HomeTold {
    key: Vec<i32>,
    bodies: [Option<battle_seen::Body>; 2],
    red: battle_seen::Body,
    by: Vec<battle_seen::Body>,
    safe: battle_waiting::Safe,
    still: (Vec3, Vec3, f32),
    turns: bool,
}

/// What the home view is told from, as whole numbers: each spot's body by its kind, RED's head shown, those who stand by, the window.
fn told_from(last: &[Option<battle_seen::Body>; 2], said: &HomeSaid) -> Vec<i32> {
    let cm = |v: f32| (v * 100.).round() as i32;
    let mut key = Vec::new();
    for body in last {
        key.extend(body.map_or([0; 3], |b| [1, cm(b.top), cm(b.reach)]));
    }
    key.push(i32::from(said.red_seen));
    for body in &said.by {
        key.extend([cm(body.feet[0]) / 10, cm(body.feet[2]) / 10]);
    }
    key.extend([cm(said.safe.aspect), cm(said.safe.bottom)]);
    key
}

/// Home told anew. On a made field the view is one the field's test passed (as told, else turned by the test's own turns), or the row's
/// own view; the grass the bodies reach into is not drawn from now on.
fn tell_home(bodies: [Option<battle_seen::Body>; 2], said: &HomeSaid, outdoor: Option<&mut Outdoor>, frame: Frame, key: Vec<i32>) -> HomeTold {
    let row = battle_seen::Row { near_spot: said.spots[0].to_array(), far_spot: said.spots[1].to_array(), near: bodies[0], far: bodies[1], red: Some(said.red), others: &said.by };
    let view = battle_seen::home(&row, said.safe);
    let place = (Vec3::from(view.eye), Vec3::from(view.eye) + Vec3::from(view.forward) * 8.);
    let (mut still, mut turns) = ((place.0, place.1, battle_seen::HOME_FOV), true);
    if let Some(o) = outdoor {
        let cast: Vec<Stand> = (0..2).filter_map(|b| bodies[b].map(|body| Stand { feet: said.world[b], height: body.top, radius: body.reach * frame.scale })).collect();
        o.clear_under(&cast);
        match o.view_of(frame, place, battle_seen::HOME_FOV.to_degrees(), &cast, &[], &[]) {
            Some(found) => {
                turns = found.0.distance(place.0) < 0.05 && found.1.distance(place.1) < 0.05;
                still = (found.0, found.1, battle_seen::HOME_FOV);
            }
            None => (still, turns) = ((said.row_view.0, said.row_view.1, FOV_Y_DEGREES.to_radians()), false),
        }
    }
    HomeTold { key, bodies, red: said.red, by: said.by.clone(), safe: said.safe, still, turns }
}

/// The single battle's home of this picture: the shot drawn (eye, aim, lens) and the view as it stands (eye, aim). It is told anew only
/// when what it is told from changes (a Pokemon comes to stand on a spot, RED's head shows, the window changes shape): a body that
/// leaves, a pose, a line or the clock tells nothing. `telling`: the view stands; else the slow turn (`arc_t`, seconds) goes from it.
#[allow(clippy::too_many_arguments)]
fn home_step(kept: &mut HomeKept, glide: &mut super::camera_glide::Glide<HomeSubject>, said: &HomeSaid, outdoor: Option<&mut Outdoor>, frame: Frame, telling: bool, arc_t: Option<f32>, dt: f32) -> ((Vec3, Vec3, f32), (Vec3, Vec3)) {
    for (last, now) in kept.last.iter_mut().zip(said.standing) {
        *last = now.or(*last);
    }
    let key = told_from(&kept.last, said);
    if kept.told.as_ref().is_none_or(|t| t.key != key) {
        kept.told = Some(tell_home(kept.last, said, outdoor, frame, key.clone()));
    }
    let Some(told) = kept.told.as_ref() else { return ((said.row_view.0, said.row_view.1, FOV_Y_DEGREES.to_radians()), said.row_view) };
    let turning = arc_t.filter(|_| told.turns).and_then(|t| {
        let row = battle_seen::Row { near_spot: said.spots[0].to_array(), far_spot: said.spots[1].to_array(), near: told.bodies[0], far: told.bodies[1], red: Some(told.red), others: &told.by };
        let view = battle_seen::home_turned(&row, battle_camera::arc_degrees(t, battle_seen::most_turn(&row, told.safe)), told.safe)?;
        Some((Vec3::from(view.eye), Vec3::from(view.eye) + Vec3::from(view.forward) * 8., battle_seen::HOME_FOV))
    });
    let shot = glide.step(HomeSubject(telling, key), from_home((told.still, turning.unwrap_or(told.still)), telling), dt, false);
    (shot, (told.still.0, told.still.1))
}

/// The arc's half second of a new table laid on the view (BC-3): the arc's own, so only where the arc's view is the one drawn (a double).
fn arc_blend(double: bool, mix: f32, old: (Vec3, Vec3), now: (Vec3, Vec3)) -> (Vec3, Vec3) {
    let k = mix * mix * (3. - 2. * mix);
    if double && mix < 1. { (old.0.lerp(now.0, k), old.1.lerp(now.1, k)) } else { now }
}

/// The lens drawn: the waiting clip's, or the view's own; a shot of ours brings its lens in by the weight that brings its eye in.
fn drawn_lens(clip: Option<f32>, own: f32, away: f32, shot: bool) -> f32 {
    let ours = if shot { own + (FOV_Y_DEGREES.to_radians() - own) * away.clamp(0., 1.) } else { own };
    battle_waiting::lens(clip, ours, away)
}

/// Which of home's two views shows the moment: while something is told (a line that names an act, a falling bar) home as it
/// stands, while the battle only waits the slow turn from it.
fn from_home<T>((still, turning): (T, T), telling: bool) -> T {
    if telling { still } else { turning }
}

/// A question or a list stands over the battle (the team chooser, "Use next POKéMON?", a move to forget, the BAG): the view under
/// it stands as it is (BUG-5e1a7c5a: a new angle every few seconds behind a standing YES/NO; Let's Go's list lies over the
/// standing view and the same view stands when it closes).
fn question_stands(screen: &battle_screen::Screen) -> bool {
    screen.team.is_some() || screen.use_next.is_some() || !screen.learn.is_empty() || screen.bag.is_some()
}

/// A side of the battle has nobody left on the stage (`gone`: fainted or caught): from the faint to the next Pokemon, or to the
/// end, the standing view holds (BUG-5e1a7c5a; Let's Go shows 'fainted!' and the Exp. from that one view). Not the Safari Game,
/// which has no Pokemon of the player's at all.
fn side_down(gone: &[bool; 4], count: usize, safari: bool) -> bool {
    (usize::from(safari)..2).any(|side| (side..count).step_by(2).all(|b| gone[b]))
}

/// What the waiting clips are fitted by: the heights of all, who STANDS, and the battle's shape and window. A new key, a new fit.
fn clips_key(tall: &[f32], stand: &[bool], shape: [i32; 6]) -> Vec<i32> {
    tall.iter().map(|h| (h * 100.).round() as i32).chain(stand.iter().map(|s| i32::from(*s))).chain(shape).collect()
}

/// The legendaries' arrival begins when its picture is first seen, not while the rings and the white still cover the field.
fn legend_begins(from: &mut Option<f32>, now: f32, over_field: bool) -> f32 {
    if !over_field {
        from.get_or_insert(now);
    }
    from.unwrap_or(now)
}

fn front_now(view: Option<super::battle_director::View>) -> bool {
    matches!(view, Some(super::battle_director::View::Front(_)))
}

/// A clip's pose (told from the stage's own origin) as the view that judges it, in the world's metres, where the bodies stand.
fn clip_view(p: battle_waiting::Pose) -> battle_seen::View {
    battle_seen::View { eye: (STAGE + Vec3::from(p.eye)).to_array(), forward: p.forward, fov: p.fov }
}

fn seen_body(feet: Vec3, reach: f32, top: f32) -> battle_seen::Body {
    battle_seen::Body { feet: feet.to_array(), reach, top }
}

/// The part of the picture a single battle's views keep their subject in: over the text box and under the two cards.
fn home_safe() -> battle_waiting::Safe {
    let (w, h) = window_size();
    battle_waiting::Safe { aspect: w / h.max(1.), bottom: safe_bottom(), cards: [(0., 0.3, SAFE_TOP), (0.7, 1., SAFE_TOP)] }
}

/// The part of the screen a battle view keeps its subject in, as fractions of the screen's height from the top: under the
/// name cards, above the text box (the box's top edge is about 0.74 of the way down).
pub(super) const SAFE_TOP: f32 = 0.17;

/// The bottom of the safe part, from the layout's own numbers (never a typed fraction): the top of the battle's text box over the
/// stage. From the bottom of the screen: the panel's bottom padding, the command bar (two rows of buttons and their gap), the
/// gap, and the text box (two lines of the battle's type and its padding). Its top is where a Pokemon's feet must stay above.
pub(super) fn safe_bottom_for(screen_height: f32) -> f32 {
    use super::ui_tokens as t;
    let box_h = 2. * t::BATTLE_TEXT_PAD.1 + 2. * t::BATTLE_LINE.size * t::DIALOGUE_LINE;
    ((screen_height - t::BATTLE_STAGE_BOTTOM - t::BATTLE_BAR_H - t::BATTLE_STAGE_GAP - box_h) / screen_height).clamp(0.3, 0.9)
}
/// The safe bottom of the window now (bits of an f32; 0 until the first frame, which is a 720-high window's).
static SAFE_BOTTOM_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub(super) fn safe_bottom() -> f32 {
    match SAFE_BOTTOM_BITS.load(std::sync::atomic::Ordering::Relaxed) {
        0 => safe_bottom_for(720.),
        bits => f32::from_bits(bits),
    }
}
/// The window's size now (bits of two f32s; 0 until the first frame, which is a 1280x720 window's).
static WINDOW_BITS: [std::sync::atomic::AtomicU32; 2] = [std::sync::atomic::AtomicU32::new(0), std::sync::atomic::AtomicU32::new(0)];
pub(super) fn window_size() -> (f32, f32) {
    let load = |i: usize, default: f32| match WINDOW_BITS[i].load(std::sync::atomic::Ordering::Relaxed) {
        0 => default,
        bits => f32::from_bits(bits),
    };
    (load(0, 1280.), load(1, 720.))
}
/// Follows the window's size each frame.
pub(super) fn track_safe_bottom(window: Query<&Window, With<bevy::window::PrimaryWindow>>) {
    if let Ok(w) = window.single() {
        SAFE_BOTTOM_BITS.store(safe_bottom_for(w.height()).to_bits(), std::sync::atomic::Ordering::Relaxed);
        WINDOW_BITS[0].store(w.width().to_bits(), std::sync::atomic::Ordering::Relaxed);
        WINDOW_BITS[1].store(w.height().to_bits(), std::sync::atomic::Ordering::Relaxed);
    }
}

/// Where a double battle's cards stand over the stage, as fractions of the window (R-2 D-9): the player's stack in the left column,
/// the foe's in the right, each `card_geometry`'s 360 px wide at the panel's 20 px padding, as tall as `stage_stack_heights` says.
/// A single battle's two cards are one tall, which `SAFE_TOP` already is; a double's player stack reaches about 0.33 of a 720 px
/// window, so a Pokemon standing under a column must keep below the stack, not below `SAFE_TOP`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CardColumns {
    /// (left edge, right edge, bottom edge): the player's column, then the foe's.
    pub columns: [(f32, f32, f32); 2],
}
pub(super) fn card_columns_for(width: f32, height: f32) -> CardColumns {
    let pad = 20.;
    let card = 360.;
    let [own, foe] = battle_screen::stage_stack_heights();
    CardColumns { columns: [(pad / width, (pad + card) / width, (pad + own) / height), (1. - (pad + card) / width, 1. - pad / width, (pad + foe) / height)] }
}
impl CardColumns {
    /// The top of the free part of the screen for something across `x0..x1` of the width: `SAFE_TOP`, or the bottom of a column of
    /// cards it stands under.
    fn top_for(&self, x0: f32, x1: f32) -> f32 {
        self.columns.iter().filter(|(l, r, _)| x0 < *r && x1 > *l).fold(SAFE_TOP, |top, (_, _, bottom)| top.max(*bottom))
    }
}

/// Where a standing Pokemon's top and bottom fall on the screen (0 the top edge, 1 the bottom) seen from `eye` towards
/// `look`; None when it is behind the camera.
pub(super) fn screen_span(eye: Vec3, look: Vec3, feet: Vec3, height: f32) -> Option<(f32, f32)> {
    let forward = (look - eye).normalize_or_zero();
    let right = forward.cross(Vec3::Y).normalize_or_zero();
    let up = right.cross(forward);
    let half = (FOV_Y_DEGREES.to_radians() / 2.).tan();
    let at = |p: Vec3| {
        let v = p - eye;
        let z = v.dot(forward);
        (z > 0.05).then(|| 0.5 - v.dot(up) / z / (2. * half))
    };
    Some((at(feet + Vec3::Y * height)?, at(feet)?))
}

/// A standing Pokemon is about this wide for its height, half of it on each side of its feet: the rule that says how far across the
/// screen it reaches (no model's width is known here), never more than 1.2 m a side.
fn half_width(height: f32) -> f32 {
    (0.4 * height).clamp(0.15, 1.2)
}

/// Where a standing Pokemon's left and right edges fall across the screen (0 the left edge, 1 the right) seen from `eye` towards `look`,
/// in a window of the shape the game is in.
fn screen_across(eye: Vec3, look: Vec3, feet: Vec3, height: f32) -> Option<(f32, f32)> {
    screen_across_reach(eye, look, feet, height, half_width(height))
}
/// `screen_across` for a body whose reach sideways is known (a person's).
fn screen_across_reach(eye: Vec3, look: Vec3, feet: Vec3, height: f32, reach: f32) -> Option<(f32, f32)> {
    let forward = (look - eye).normalize_or_zero();
    let right = forward.cross(Vec3::Y).normalize_or_zero();
    let half = (FOV_Y_DEGREES.to_radians() / 2.).tan();
    let (w, h) = window_size();
    let mut span = (f32::MAX, f32::MIN);
    for p in [feet - right * reach, feet + right * reach, feet + Vec3::Y * height - right * reach, feet + Vec3::Y * height + right * reach] {
        let v = p - eye;
        let z = v.dot(forward);
        if z <= 0.05 {
            return None;
        }
        let x = 0.5 + v.dot(right) / z / (2. * half * (w / h));
        span = (span.0.min(x), span.1.max(x));
    }
    Some(span)
}

/// Does every subject (feet, height) stay whole inside the part of the screen above the text box, and, with a double battle's `cards`,
/// below the stack of cards it stands under?
fn fits(eye: Vec3, look: Vec3, subjects: &[(Vec3, f32)], cards: Option<&CardColumns>) -> bool {
    subjects.iter().all(|(feet, h)| {
        // ... and between the screen's left and right edges (a subject off to a side is not in view).
        if !screen_across(eye, look, *feet, *h).is_some_and(|(x0, x1)| x0 >= 0. && x1 <= 1.) {
            return false;
        }
        let top_line = match (cards, screen_across(eye, look, *feet, *h)) {
            (Some(cards), Some((x0, x1))) => cards.top_for(x0, x1),
            _ => SAFE_TOP,
        };
        screen_span(eye, look, *feet, *h).is_some_and(|(top, bottom)| top >= top_line && bottom <= safe_bottom())
    })
}

/// Tilts the view so the subjects, together, sit in the middle of the safe part of the screen.
fn centre(eye: Vec3, mut look: Vec3, subjects: &[(Vec3, f32)]) -> Vec3 {
    let half = (FOV_Y_DEGREES.to_radians() / 2.).tan();
    let target = (SAFE_TOP + safe_bottom()) / 2.;
    for _ in 0..10 {
        let spans: Vec<(f32, f32)> = subjects.iter().filter_map(|(f, h)| screen_span(eye, look, *f, *h)).collect();
        if spans.len() != subjects.len() {
            break;
        }
        let (top, bottom) = spans.iter().fold((f32::MAX, f32::MIN), |a, s| (a.0.min(s.0), a.1.max(s.1)));
        let seen = (eye - look).length() * 2. * half;
        // Too low on the screen: look lower, and it rises.
        look.y -= ((top + bottom) / 2. - target) * seen;
    }
    look
}

/// A close view of one Pokemon from behind it, towards `toward` (the attacker's side, the foe's side, the first sight of
/// a wild one): as far back as its own height needs, so the whole of it stays inside the part of the screen above the
/// text box, whatever its size. Returns the eye and the point looked at.
pub(super) fn close_view(feet: Vec3, toward: Vec3, height: f32) -> (Vec3, Vec3) {
    let height = height.max(0.2);
    let dir = (toward - feet).with_y(0.).normalize_or_zero();
    let mut d = (2.7 * height).max(0.9);
    let mut best = (feet, feet);
    for _ in 0..16 {
        let eye = feet - dir * d + Vec3::X * 0.25 * d + Vec3::Y * 0.5 * height;
        let aim = feet.lerp(toward, 0.25) + Vec3::Y * 0.5 * height;
        let look = centre(eye, aim, &[(feet, height)]);
        best = (eye, look);
        if fits(eye, look, &[(feet, height)], None) {
            break;
        }
        d *= 1.1;
    }
    best
}

/// How tall the battle's views take a Pokemon to be: from the ground to its head where it floats in its idle.
pub(super) fn subject_height(rest: f32, float: f32) -> f32 {
    rest + float
}

/// A close view of one Pokemon from in front of it, on the side `toward` (the foe it faces), low: the user's wind-up shot or the target's
/// hit shot (MO-20). As far from it as its own height needs.
pub(super) fn front_view(feet: Vec3, toward: Vec3, height: f32) -> (Vec3, Vec3) {
    let height = height.max(0.2);
    let dir = (toward - feet).with_y(0.).normalize_or_zero();
    let d = (2.4 * height).max(1.0);
    let eye = feet + dir * d + Vec3::X * 0.2 * d + Vec3::Y * 0.35 * height;
    (eye, feet + Vec3::Y * 0.5 * height)
}

/// A standing thing the camera must neither stand in nor look through (a Pokemon or a person): a cylinder on its feet.
#[derive(Clone, Copy, Debug)]
pub(super) struct Body {
    pub feet: Vec3,
    pub height: f32,
    pub radius: f32,
}
impl Body {
    /// A Pokemon or person of this height, as wide as the rule says (`half_width`) unless its model's own reach is known.
    pub(super) fn new(feet: Vec3, height: f32, radius: Option<f32>) -> Self {
        Body { feet, height, radius: radius.filter(|r| r.is_finite() && *r > 0.).map_or_else(|| half_width(height), |r| r.min(MAX_RADIUS)) }
    }
    /// Is `p` inside it, or within `clearance` metres of it sideways (and not far above its top)?
    fn near(&self, p: Vec3, clearance: f32) -> bool {
        let d = Vec2::new(p.x - self.feet.x, p.z - self.feet.z).length();
        d < self.radius + clearance && p.y > self.feet.y - 0.3 && p.y < self.feet.y + self.height + clearance
    }
    /// Does the straight line from `a` to `b` pass through it?
    fn blocks(&self, a: Vec3, b: Vec3) -> bool {
        (0..=32).any(|i| {
            let p = a.lerp(b, i as f32 / 32.);
            let d = Vec2::new(p.x - self.feet.x, p.z - self.feet.z).length();
            d < self.radius * 0.9 && p.y > self.feet.y && p.y < self.feet.y + self.height
        })
    }
}
/// Who a move's view looks past (`past_the_user`): its user and RED, as in every battle; in a battle on the spot (the made
/// place's own floor, arm A) everyone else who stands there too. An arena's views stay as they are (the checker, 12-25).
fn move_blockers(user: Body, red: Body, others: impl Iterator<Item = Body>, on_spot: bool) -> Vec<Body> {
    [user, red].into_iter().chain(others.filter(|_| on_spot)).collect()
}

/// The view of a move that does not hide its target: `(eye, look)` when no blocker stands before the target's middle or head,
/// else the nearest view turned about the point looked at (and raised if need be) that shows both and keeps `keep` whole.
/// `blockers` are the move's user, RED, and then everyone else who stands on the stage (the people and the other Pokemon): the user is
/// kept in sight past all of those too (a foe's trainer's hat and net stood between the camera and PIKACHU all through THUNDERBOLT).
pub(super) fn past_the_user(eye: Vec3, look: Vec3, blockers: &[Body], target: Body, keep: &[(Vec3, f32)], cards: Option<&CardColumns>) -> (Vec3, Vec3) {
    let clear = |eye: Vec3, of: Body, past: &[Body]| [0.5, 0.9].iter().all(|k| past.iter().all(|b| !b.blocks(eye, of.feet + Vec3::Y * of.height * k)));
    let shows = |eye: Vec3| clear(eye, target, blockers) && blockers.first().is_none_or(|user| clear(eye, *user, &blockers[blockers.len().min(2)..]));
    if shows(eye) {
        return (eye, look);
    }
    // The smallest turn first, then the smallest rise.
    let mut tries: Vec<(f32, f32)> = (0..=9).flat_map(|turn| (0..=4).flat_map(move |rise| [1., -1.].map(move |side| (side * turn as f32 * 8., rise as f32 * 0.4)))).collect();
    tries.sort_by(|a, b| (a.0.abs() / 8. + a.1 / 0.4).total_cmp(&(b.0.abs() / 8. + b.1 / 0.4)));
    for (degrees, rise) in tries {
        let from = look + Quat::from_rotation_y(degrees.to_radians()) * (eye - look) + Vec3::Y * rise;
        let (e, l) = main_view(from, look, keep, cards);
        if e.is_finite() && l.is_finite() && shows(e) && fits(e, l, keep, cards) && blockers.iter().all(|b| !b.near(e, 0.3)) {
            return (e, l);
        }
    }
    (eye, look)
}

/// The home view a made move with no camera of its own is played from (D-1725), turned past its user where he would hide the one it
/// lands on (BUG-5e1a7b98: COMET PUNCH by SNORLAX, the fist and the burst behind its own back).
fn held_view(eye: Vec3, look: Vec3, user: Body, target: Body, red: Body, others: Vec<Body>, on_spot: bool, cards: Option<&CardColumns>) -> (Vec3, Vec3) {
    let keep = [(user.feet, user.height), (target.feet, target.height), (red.feet, red.height)];
    // (the user taken as wider by most of the target's half width: the two then stand side by side, as in Let's Go's own view)
    let wide = Body { radius: user.radius + target.radius * 0.8, ..user };
    let turned = past_the_user(eye, look, &move_blockers(wide, red, others.iter().copied(), on_spot), target, &keep, cards);
    if turned != (eye, look) {
        return turned;
    }
    past_the_user(eye, look, &move_blockers(user, red, others.into_iter(), on_spot), target, &keep, cards)
}

/// How near a drawn body the eye may come: a hand.
const HAND: f32 = 0.2;

/// The room a drawn Pokemon or person takes, for the eye alone: a cylinder on its feet by the model's own reach and top, with no cap.
#[derive(Clone, Copy, Debug)]
pub(super) struct Drawn {
    pub feet: Vec3,
    pub reach: f32,
    pub top: f32,
    /// One who only stands by (an onlooker): no view looks through it either.
    pub stands_by: bool,
}
impl Drawn {
    /// Is the eye within a hand of it?
    fn holds(&self, eye: Vec3) -> bool {
        Vec2::new(eye.x - self.feet.x, eye.z - self.feet.z).length() < self.reach + HAND && eye.y > self.feet.y - HAND && eye.y < self.feet.y + self.top + HAND
    }
    /// Does the eye's line to the middle of any of `keep` pass through it?
    fn crosses(&self, eye: Vec3, keep: &[(Vec3, f32)]) -> bool {
        keep.iter().any(|(feet, height)| {
            let to = *feet + Vec3::Y * 0.5 * *height;
            (1..32).any(|i| {
                let p = eye.lerp(to, i as f32 / 32.);
                Vec2::new(p.x - self.feet.x, p.z - self.feet.z).length() < self.reach && p.y > self.feet.y && p.y < self.feet.y + self.top
            })
        })
    }
    /// Is a view from `eye` at `keep` spoiled by it?
    fn spoils(&self, eye: Vec3, keep: &[(Vec3, f32)]) -> bool {
        self.holds(eye) || (self.stands_by && self.crosses(eye, keep))
    }
}

/// No battle view has its eye within a hand of a drawn body: the view itself when its eye is free, else the nearest free one that
/// shows `keep` whole, turned about the point looked at, raised, drawn back; with no such place, straight up over what holds it.
pub(super) fn kept_out(eye: Vec3, look: Vec3, drawn: &[Drawn], keep: &[(Vec3, f32)], cards: Option<&CardColumns>) -> (Vec3, Vec3) {
    if drawn.iter().all(|d| !d.spoils(eye, keep)) {
        return (eye, look);
    }
    search(eye, look, drawn, keep, cards).map_or_else(|| over(eye, look, drawn), |(_, view)| view)
}

/// A free place near a spoiled view: turned about the point looked at (degrees), raised, drawn back (times).
type Turned = (f32, f32, f32);

/// The view from the place `t`, where its eye is free and it shows `keep` whole.
fn placed((degrees, rise, back): Turned, eye: Vec3, look: Vec3, drawn: &[Drawn], keep: &[(Vec3, f32)], cards: Option<&CardColumns>) -> Option<(Vec3, Vec3)> {
    let free = |e: Vec3| drawn.iter().all(|d| !d.spoils(e, keep));
    let from = look + Quat::from_rotation_y(degrees.to_radians()) * (eye - look) * back + Vec3::Y * rise;
    if !free(from) {
        return None;
    }
    let (e, l) = main_view(from, look, keep, cards);
    (e.is_finite() && l.is_finite() && free(e) && fits(e, l, keep, cards)).then_some((e, l))
}

/// The nearest such place.
fn search(eye: Vec3, look: Vec3, drawn: &[Drawn], keep: &[(Vec3, f32)], cards: Option<&CardColumns>) -> Option<(Turned, (Vec3, Vec3))> {
    let mut tries: Vec<Turned> = Vec::new();
    for turn in 0..=18 {
        for side in [1_f32, -1.] {
            for rise in 0..=4 {
                for back in [1_f32, 1.25, 1.6, 2., 2.6, 3.4] {
                    tries.push((side * turn as f32 * 10., rise as f32 * 0.4, back));
                }
            }
        }
    }
    let cost = |t: &Turned| t.0.abs() / 10. + t.1 / 0.4 + (t.2 - 1.) * 4.;
    tries.sort_by(|a, b| cost(a).total_cmp(&cost(b)));
    tries.into_iter().find_map(|t| placed(t, eye, look, drawn, keep, cards).map(|view| (t, view)))
}

/// With no free place: straight up over what holds the eye.
fn over(eye: Vec3, look: Vec3, drawn: &[Drawn]) -> (Vec3, Vec3) {
    let up = drawn
        .iter()
        .filter(|d| Vec2::new(eye.x - d.feet.x, eye.z - d.feet.z).length() < d.reach + HAND)
        .fold(eye.y, |y, d| y.max(d.feet.y + d.top + HAND + 0.05));
    (Vec3::new(eye.x, up, eye.z), look)
}

/// How long the view asked for must have been free before the camera leaves the place it chose, in seconds.
const BACK_AFTER: f32 = 1.;
/// The view asked for has cut to another when its eye moves farther than this between two frames, in metres.
const CUT: f32 = 0.5;

/// The place the camera chose instead of a spoiled view, and for how long that view has been free again.
#[derive(Default)]
pub(super) struct Held {
    place: Option<Turned>,
    clear: f32,
    asked: Option<Vec3>,
}

/// `kept_out` from frame to frame: the place once chosen is kept while it stays free, so that a body at the edge of the view does
/// not throw the camera to and fro a picture at a time. It is left when it is free no more, when the view asked for has been free
/// for `BACK_AFTER`, or when that view cuts to another.
pub(super) fn kept_held(held: &mut Held, dt: f32, eye: Vec3, look: Vec3, drawn: &[Drawn], keep: &[(Vec3, f32)], cards: Option<&CardColumns>) -> (Vec3, Vec3) {
    if held.asked.is_some_and(|was| was.distance(eye) > CUT) {
        held.place = None;
    }
    held.asked = Some(eye);
    let free = drawn.iter().all(|d| !d.spoils(eye, keep));
    held.clear = if free { held.clear + dt } else { 0. };
    if free && held.clear >= BACK_AFTER {
        held.place = None;
    }
    if let Some(view) = held.place.and_then(|t| placed(t, eye, look, drawn, keep, cards)) {
        return view;
    }
    held.place = None;
    if free {
        return (eye, look);
    }
    match search(eye, look, drawn, keep, cards) {
        Some((t, view)) => {
            held.place = Some(t);
            view
        }
        None => over(eye, look, drawn),
    }
}

/// One view for one move's look, from its first picture to its last: chosen at the first and held. Asked anew each picture of a
/// body that turns, the choice went to and fro (BUG-5e1a7c54: RAPID SPIN, six jumps in 22 pictures).
fn told_view(held: &mut Option<(u32, (Vec3, Vec3))>, serial: Option<u32>, choose: impl FnOnce() -> (Vec3, Vec3)) -> (Vec3, Vec3) {
    match (serial, *held) {
        (Some(now), Some((was, view))) if was == now => view,
        _ => {
            let view = choose();
            *held = serial.map(|serial| (serial, view));
            view
        }
    }
}

/// `kept_out` for a view as it stands: what it shows whole now is what the moved one must show, else the subject nearest the point
/// looked at.
fn to_keep(eye: Vec3, look: Vec3, subjects: &[(Vec3, f32)]) -> Vec<(Vec3, f32)> {
    let mut keep: Vec<(Vec3, f32)> = subjects.iter().copied().filter(|s| fits(eye, look, &[*s], None)).collect();
    if keep.is_empty() {
        let off = |s: &(Vec3, f32)| (s.0 + Vec3::Y * 0.5 * s.1 - look).length_squared();
        keep.extend(subjects.iter().copied().min_by(|a, b| off(a).total_cmp(&off(b))));
    }
    keep
}

fn kept_of(eye: Vec3, look: Vec3, drawn: &[Drawn], subjects: &[(Vec3, f32)], cards: Option<&CardColumns>) -> (Vec3, Vec3) {
    kept_out(eye, look, drawn, &to_keep(eye, look, subjects), cards) // the view itself where nobody spoils it
}

/// How far a surface is taken to lie past its outermost bone where the model carries no measure of its own.
const SKIN: f32 = 0.25;

/// What one posed body takes past `at`: the farthest sideways and the highest. `measured` is the model's own radius and height (the
/// import's turning envelope): what of them lies past its bones is carried with the bones wherever its clip takes them, so a round
/// body that leaps or lunges is as large there as at home.
fn body_of(bones: &[Vec3], at: Vec3, measured: Option<(f32, f32)>) -> (f32, f32) {
    if bones.is_empty() {
        return (0., 0.);
    }
    let flat = |a: Vec3, b: Vec3| Vec2::new(a.x - b.x, a.z - b.z).length();
    let centre = bones.iter().copied().sum::<Vec3>() / bones.len() as f32;
    let spread = bones.iter().map(|b| flat(*b, centre)).fold(0., f32::max);
    let (low, high) = bones.iter().fold((f32::MAX, f32::MIN), |(l, h), b| (l.min(b.y), h.max(b.y)));
    let (side, above) = measured.map_or((SKIN, SKIN), |(radius, height)| ((radius - spread).max(0.), (height - (high - low)).max(0.)));
    (bones.iter().map(|b| flat(*b, at)).fold(0., f32::max) + side, high - at.y + above)
}

/// What each model drawn now takes past its feet, by its bones as its clip has posed them (`body_of`, with `measured` for each
/// place). A Pokemon or person belongs to the place it stands nearest; whatever else wears bones (scenery) is not asked.
fn posed(feet: &[Vec3], measured: &[Option<(f32, f32)>], frame: Frame, models: &DrawnModels) -> Vec<(f32, f32)> {
    let (characters, children, skins, joints) = models;
    let flat = |a: Vec3, b: Vec3| Vec2::new(a.x - b.x, a.z - b.z).length();
    let mut out = vec![(0_f32, 0_f32); feet.len()];
    for (entity, one, stands, seen) in characters.iter() {
        if one.stands().is_none() || !seen.get() {
            continue;
        }
        let root = frame.to_stage(stands.translation());
        let Some((i, at)) = feet.iter().copied().enumerate().min_by(|a, b| flat(root, a.1).total_cmp(&flat(root, b.1))) else { continue };
        if flat(root, at) > 3. {
            continue;
        }
        let bones: Vec<Vec3> = children.iter_descendants(entity).filter_map(|child| skins.get(child).ok())
            .flat_map(|skin| skin.joints.iter().filter_map(|&j| joints.get(j).ok()).map(|g| frame.to_stage(g.translation()))).collect();
        let (reach, top) = body_of(&bones, at, measured.get(i).copied().flatten());
        out[i] = (out[i].0.max(reach), out[i].1.max(top));
    }
    out
}

/// The Pokemon and people drawn, their parts, and the bones of those that wear any.
type DrawnModels<'w, 's> = (
    Query<'w, 's, (Entity, &'static models::Character, &'static GlobalTransform, &'static InheritedVisibility)>,
    Query<'w, 's, &'static Children>,
    Query<'w, 's, &'static SkinnedMesh>,
    Query<'w, 's, &'static GlobalTransform>,
);

/// The widest a body is taken to be, a side: the import's turning reach (RAPIDASH's is 2.7 m, flames and all) is more than the body.
const MAX_RADIUS: f32 = 1.2;
/// The farthest the camera stands from the middle of the stage, sideways, in a side view.
const SIDE_REACH: f32 = 16.;

/// The side view of one standing thing, from behind it towards `toward` (the place of one of `others`, the thing it aims at):
/// `close_view`'s own place when it is free, else the nearest place round it (turned about it a little at a time, then drawn back)
/// that is. Free: the eye stands in no one's space and clear of it, nothing stands between the eye and the subject or the thing aimed
/// at, no nearer thing fills the picture, and the subject is whole above the text box (and below the stack of cards it stands under,
/// with `cards`). When no place is free, the one that breaks the fewest of these. The eye and the point it looks at.
pub(super) fn side_view(subject: Body, toward: Vec3, others: &[Body], cards: Option<&CardColumns>) -> (Vec3, Vec3) {
    let height = subject.height.max(0.2);
    let base = close_view(subject.feet, toward, height);
    let aim_points = [0.15, 0.5, 0.95].map(|k| subject.feet + Vec3::Y * height * k);
    let target = others.iter().find(|o| (o.feet - toward).length() < 0.01).copied();
    // How many of the conditions a view breaks (0: free).
    let broken = |eye: Vec3, look: Vec3| -> u32 {
        if !(eye.is_finite() && look.is_finite()) || Vec2::new(eye.x - STAGE.x, eye.z - STAGE.z).length() > SIDE_REACH {
            return 100;
        }
        let mut n = if fits(eye, look, &[(subject.feet, height)], cards) { 0 } else { 4 };
        let near_subject = (eye - subject.feet).length();
        for o in others {
            let clearance = (0.5 * o.height).max(0.9);
            if o.near(eye, clearance) {
                n += 3;
            }
            let is_target = target.is_some_and(|t| (t.feet - o.feet).length() < 0.01);
            if aim_points.iter().any(|p| o.blocks(eye, *p)) {
                n += 3;
            }
            // A thing nearer the eye than the subject must not fill the picture.
            let nearer = (eye - o.feet).length() < near_subject;
            if nearer && !screen_span(eye, look, o.feet, o.height).is_none_or(|(top, bottom)| bottom - top < 0.5) {
                n += 2;
            }
            // Nothing but the aimed-at thing itself stands between the eye and it.
            if let Some(t) = target.filter(|_| !is_target) {
                if o.blocks(eye, t.feet + Vec3::Y * 0.5 * t.height) {
                    n += 1;
                }
            }
        }
        n
    };
    if broken(base.0, base.1) == 0 {
        return base;
    }
    let back = (subject.feet - toward).with_y(0.).normalize_or_zero();
    let aim = subject.feet.lerp(toward, 0.25) + Vec3::Y * 0.5 * height;
    let first = (2.7 * height).max(0.9);
    let mut best = (base, broken(base.0, base.1) as f32 * 10. + 5.);
    for (n, scale) in [1., 1.25, 1.6, 2., 2.6, 3.4].into_iter().enumerate() {
        for step in 0..=18 {
            // 0, +20, -20, +40, -40 ... +180 degrees about the subject.
            let degrees = if step == 0 { 0. } else { ((step + 1) / 2) as f32 * 20. * if step % 2 == 1 { 1. } else { -1. } };
            let dir = Quat::from_rotation_y(degrees.to_radians()) * back;
            let eye = subject.feet + dir * (first * scale) + Vec3::Y * 0.5 * height;
            let look = centre(eye, aim, &[(subject.feet, height)]);
            let cost = broken(eye, look) as f32 * 10. + degrees.abs() / 180. + n as f32 * 0.3;
            if cost < best.1 {
                best = ((eye, look), cost);
            }
        }
    }
    best.0
}

/// How far above his feet RED's head stands on the stage, metres (presentation.rs).
const RED_HEAD: f32 = 1.15;
/// RED's height for the shots: the one rule every person's is (`trainer_height`, his head and the top of it), so the main view, the arc's
/// people and the tests measure the same RED. `fits` measures a subject's width by `half_width(height)`, wider than his body's PERSON_RADIUS:
/// the main view keeps a little more than his body whole.
fn red_height() -> f32 {
    trainer_height(Some(RED_HEAD))
}

/// What the main view must keep whole: every Pokemon on the stage, and RED standing behind his own (D-1051: RED is in view for the whole of every
/// battle, wild or trainer's, as in Let's Go).
pub(super) fn main_subjects(layout: Layout) -> Vec<(Vec3, f32)> {
    let mut subjects: Vec<(Vec3, f32)> = (0..layout.count()).map(|b| (layout.battler(b), 0.7)).collect();
    subjects.push((layout.person(0), red_height()));
    subjects
}

/// Every view the moves' own shots cut to on a Pokemon of one of `heights` (the player's side, the foe's), as (eye, look) in the
/// stage's own frame, each after the quarters of the camera's way to it from the home view. The wide view is the home view, where
/// those who watch are meant to be seen, and is not among them itself.
pub(super) fn shot_views(layout: Layout, heights: [&[f32]; 2]) -> Vec<(Vec3, Vec3)> {
    use firered_native_prototype::big_moments::{self, Pick, ShotMod};
    let layout = layout.local();
    let mut mods: Vec<ShotMod> = Vec::new();
    for style in big_moments::STYLES {
        for (turn, face) in [(0, false), (1, false), (0, true)] {
            for m in big_moments::style_mods(style, turn, face) {
                if m.pick != Pick::Wide && !mods.contains(&m) {
                    mods.push(m);
                }
            }
        }
    }
    let mut views = Vec::new();
    for b in 0..layout.count() {
        for &h in heights[b & 1] {
            for m in &mods {
                // (a shot on the target is a front view of the Pokemon at `b` when it is the one aimed at)
                let (eye, mut look) = match m.pick {
                    Pick::Side => close_view(layout.battler(b), layout.battler(b ^ 1), h),
                    _ => front_view(layout.battler(b), layout.battler(b ^ 1), h),
                };
                let mut eye = look + (eye - look) * (1. + m.back);
                eye.y += m.up * h;
                look.y += m.tilt * h;
                // The camera eases between the home view and the cut: the way there is asked at its quarters.
                views.extend([0.25, 0.5, 0.75, 1.].map(|k| (layout.eye().lerp(eye, k), layout.aim().lerp(look, k))));
            }
        }
    }
    views
}

/// The main view with every Pokemon on the stage whole above the text box: the given view backed away along its own
/// line (and tilted) until all of them fit.
pub(super) fn main_view(eye: Vec3, look: Vec3, subjects: &[(Vec3, f32)], cards: Option<&CardColumns>) -> (Vec3, Vec3) {
    let mut k = 1.;
    let mut best = (eye, look);
    for _ in 0..24 {
        let e = look + (eye - look) * k;
        let l = centre(e, look, subjects);
        best = (e, l);
        if fits(e, l, subjects, cards) {
            break;
        }
        k *= 1.07;
    }
    best
}

/// One shot of a trainer's opening: where the camera stands, what it looks at, and its lens.
#[derive(Clone, Copy, Debug)]
pub(super) struct Shot {
    pub eye: Vec3,
    pub look: Vec3,
    pub fov: f32,
}

/// The versus shot's lens: narrow, so the foe's trainer across the stage is not a speck behind the player's back.
const VERSUS_FOV_DEGREES: f32 = 9.9;
/// Where the picture's width puts what the versus shot shows: the player's back near the left edge, the foe's trainer right of
/// the middle (fractions of the width). The foe's feet stand at VERSUS_FEET_AT of the height from the top (just above the line box).
const VERSUS_PLAYER_AT: f32 = 0.2;
pub(super) const VERSUS_FEET_AT: f32 = 0.62;
const VERSUS_FOE_AT: f32 = 0.74;
/// The most of the picture's height a single foe stands: his feet at VERSUS_FEET_AT, his top 0.05 under the top edge.
const VERSUS_TALLEST: f32 = 0.57;
/// How far behind the player's trainer the versus camera stands, in metres.
const VERSUS_BEHIND: f32 = 3.6;
/// A double's: farther back, so the cap and back of RED (whose place is off to the side) are not the picture, and the eye is well clear of him.
const VERSUS_BEHIND_DOUBLE: f32 = 7.2;

/// The shots of a trainer's opening (BL-3233), placed from the stage's own spots and the people's heights, never from
/// numbers for one trainer: `heights` are the people's (RED, the foe's, a double's second foe person). A cut view only; others return the
/// main view. A double's shots show both foe people where one would stand: the pose centres the two, the versus shot looks at the
/// middle of the two (R-2 section 4); the close and mid shots are of the one the battle is with.
pub(super) fn trainer_shot(view: super::battle_director::View, heights: [f32; 3], layout: Layout) -> Shot {
    use super::battle_director::View;
    let default_fov = FOV_Y_DEGREES.to_radians();
    let aspect = 16. / 9.;
    let (player_h, foe_h) = (heights[0], heights[1]);
    let foe = layout.person(1);
    // The people the foe's side is drawn with: its one or two.
    let foes: Vec<(Vec3, f32)> = if layout.pair { vec![(layout.person(1), heights[1]), (layout.person(2), heights[2])] } else { vec![(foe, foe_h)] };
    let middle = layout.foe_people();
    let tallest = foes.iter().fold(0_f32, |a, (_, h)| a.max(*h));
    match view {
        // The foe's trainer alone, whole, at the left of the picture, seen from in front of him (two people: both, in the middle).
        View::Pose | View::Beaten => {
            let h = tallest;
            let aim = middle + Vec3::Y * 0.5 * h;
            let (mut eye, mut look) = (middle + Vec3::new(0., 0.5 * h, 2.4 * h), aim);
            let mut d = 2.4 * h;
            for _ in 0..16 {
                eye = middle + Vec3::new(0., 0.5 * h, d);
                look = centre(eye, aim, &foes);
                // (Two people also stand whole across the picture, not cut by its edges.)
                if fits(eye, look, &foes, None) && foes.iter().all(|(f, h)| screen_across(eye, look, *f, *h).is_some_and(|(x0, x1)| x0 >= 0.04 && x1 <= 0.96)) {
                    break;
                }
                d *= 1.1;
            }
            // Looking to his right puts him at the left: a fifth of the picture's width (a pair stays in the middle).
            let width = 2. * d * (default_fov / 2.).tan() * aspect;
            if !layout.pair {
                look.x += 0.22 * width;
            }
            Shot { eye, look, fov: default_fov }
        }
        // Behind the player's trainer, his back and cap near at the left, the foe's trainer (the middle of two) across from him at the right.
        View::Versus => {
            let mut fov = VERSUS_FOV_DEGREES.to_radians();
            let (th, tw) = ((fov / 2.).tan(), (fov / 2.).tan() * aspect);
            let me = layout.person(0);
            let foe = middle;
            let (mut ez, ey) = (me.z + if layout.double { VERSUS_BEHIND_DOUBLE } else { VERSUS_BEHIND }, me.y + 0.93 * player_h);
            // A pair of foe people is drawn whole: far enough back that the two (and the room between them) take under 0.70 of the
            // width and the taller about 0.42 of the height; they then stand at the right, RED's back at the far left.
            let (mut player_at, mut foe_at) = (VERSUS_PLAYER_AT, VERSUS_FOE_AT);
            if layout.pair {
                let half = foes.iter().map(|(f, _)| (f.x - foe.x).abs()).fold(0_f32, f32::max) + PERSON_RADIUS;
                let dz2 = (tallest / (0.42 * 2. * th)).max(2. * half / (0.70 * 2. * tw)).min(20.);
                ez = ez.max(foe.z + dz2);
                player_at = 0.12;
                foe_at = 0.97 - half / (((ez - foe.z) * 2. * tw).max(1e-3));
            }
            let (dz1, dz2) = (ez - me.z, ez - foe.z);
            // A tall foe (hair, a hat) takes a wider lens from the same spot, so that he is whole from his top to his shoes above
            // the line box.
            if !layout.pair {
                fov = fov.max(2. * (tallest / (VERSUS_TALLEST * 2. * dz2)).atan());
            }
            let (th, tw) = ((fov / 2.).tan(), (fov / 2.).tan() * aspect);
            // The eye's sideways place and the view's sideways slope that put the two at their places across the picture:
            // a point `dz` ahead and `x` across lands at 0.5 + ((x - eye) / dz - slope) / (2 tw).
            let (a, b) = ((player_at - 0.5) * 2. * tw, (foe_at - 0.5) * 2. * tw);
            let ex = (me.x / dz1 - foe.x / dz2 - (a - b)) / (1. / dz1 - 1. / dz2);
            let slope = (foe.x - ex) / dz2 - b;
            // Its upward slope puts the foe's feet at VERSUS_FEET_AT of the height (the design's: Let's Go's foe stands half the picture tall).
            // (A tall foe's feet are let down so his head stays 0.03 of the height under the top edge.)
            let feet_at = VERSUS_FEET_AT.max(0.03 + tallest / dz2 / (2. * th)).min(0.97);
            let up = (foe.y - ey) / dz2 + (feet_at - 0.5) * 2. * th;
            let l = 10.;
            Shot { eye: Vec3::new(ex, ey, ez), look: Vec3::new(ex + slope * l, ey + up * l, ez - l), fov }
        }
        // His head and the hand with the ball, from in front of him and a little to his left.
        View::Close => {
            let h = foe_h;
            let (part_feet, part_h) = (foe + Vec3::Y * 0.42 * h, 0.62 * h);
            let aim = foe + Vec3::new(-0.10 * h, 0.74 * h, 0.);
            let mut d = 1.2 * h;
            let (mut eye, mut look) = (aim, aim);
            for _ in 0..16 {
                eye = foe + Vec3::new(0.12 * h, 0.75 * h, d);
                look = centre(eye, aim, &[(part_feet, part_h)]);
                if fits(eye, look, &[(part_feet, part_h)], None) {
                    break;
                }
                d *= 1.1;
            }
            Shot { eye, look, fov: default_fov }
        }
        // Him whole and the way the ball goes, from the player's side at an angle.
        View::Mid => {
            let h = foe_h;
            let aim = foe + Vec3::new(0., 0.55 * h, 1.1);
            let away = Vec3::new(0.5, 0.12, 1.).normalize();
            let mut d = 2.6 * h;
            let (mut eye, mut look) = (aim, aim);
            for _ in 0..16 {
                eye = aim + away * d;
                look = centre(eye, aim, &[(foe, h)]);
                if fits(eye, look, &[(foe, h)], None) {
                    break;
                }
                d *= 1.1;
            }
            Shot { eye, look, fov: default_fov }
        }
        View::Main | View::Side(_) | View::Ball | View::Front(_) => {
            let subjects = main_subjects(layout);
            let cards = layout.double.then(|| card_columns_for(window_size().0, window_size().1));
            let (eye, look) = main_view(layout.eye(), layout.aim(), &subjects, cards.as_ref());
            Shot { eye, look, fov: default_fov }
        }
    }
}

/// How far the arc may go at most (BC-1, BC-26).
fn arc_range(layout: Layout) -> f32 {
    if layout.double { battle_camera::ARC_FAR_DOUBLE } else { battle_camera::ARC_FAR_SINGLE }
}

/// The wide view's eye turned `degrees` to the player's right about the point it looks at, risen as the arc asks (BC-1), at the home distance.
fn arc_eye(layout: Layout, degrees: f32, range: f32) -> Vec3 {
    let aim = layout.aim();
    let turned = Quat::from_rotation_y(degrees.to_radians()) * (layout.eye() - aim);
    aim + turned + Vec3::Y * battle_camera::arc_rise(degrees, range)
}

/// `main_view`'s answer made exact: its backing away goes in steps of seven percent, so the last step is searched for the least distance that
/// still fits (the table must not carry the steps: the camera would pop). The eye, the look and the multiple of the distance.
fn least_back(eye: Vec3, aim: Vec3, subjects: &[(Vec3, f32)], cards: Option<&CardColumns>) -> (Vec3, Vec3, f32) {
    let (e, l) = main_view(eye, aim, subjects, cards);
    let to = (e - aim).length() / (eye - aim).length().max(1e-3);
    if !(to.is_finite() && to > 1.0001) {
        return (e, l, if to.is_finite() { to } else { 1. });
    }
    let (mut lo, mut hi) = ((to / 1.07).max(1.), to);
    for _ in 0..10 {
        let mid = (lo + hi) / 2.;
        let at = aim + (eye - aim) * mid;
        if fits(at, centre(at, aim, subjects), subjects, cards) { hi = mid } else { lo = mid }
    }
    let at = aim + (eye - aim) * hi;
    (at, centre(at, aim, subjects), hi)
}

/// BC-30 (owner's 1.0 look fault: "the player's head and cap fill the left third of every battle frame") and D-1051 (the owner: "Red always
/// disappears in every battle"): seen from `eye` towards `look`, RED is WHOLE in the picture (between its edges, his top under the cards, his feet
/// over the command bar: the safe zone the battlers are kept in) and his box on the screen overlaps no battler's box (the battlers are the
/// subject: he may stand beside them, never over them). D-1051 replaces BC-30's "a RED off the picture is clear": a RED behind the eye, off to a
/// side or cut by the zone is not clear. One standing partly behind the eye stands at the lens: not clear.
fn red_clear(eye: Vec3, look: Vec3, red: &Body, subjects: &[(Vec3, f32)], cards: Option<&CardColumns>) -> bool {
    let (Some((top, bottom)), Some((x0, x1))) = (screen_span(eye, look, red.feet, red.height), screen_across_reach(eye, look, red.feet, red.height, red.radius)) else {
        return false;
    };
    if x0 < 0. || x1 > 1. || bottom > safe_bottom() {
        return false;
    }
    let line = cards.map_or(SAFE_TOP, |c| c.top_for(x0, x1));
    top >= line
        && subjects.iter().all(|(feet, h)| match (screen_span(eye, look, *feet, *h), screen_across(eye, look, *feet, *h)) {
            (Some((bt, bb)), Some((bx0, bx1))) => !(x0 < bx1 && bx0 < x1 && top < bb && bt < bottom),
            _ => true,
        })
}

/// The least distance (a multiple of `home`'s, from `from` on) at which every battler is whole (`fits`) and RED is clear (`red_clear`), the
/// view centred on the battlers: backed away in `main_view`'s steps (as far as `main_view` itself goes), the last step searched as
/// `least_back` does. None when no distance in that reach clears him.
fn least_clear(home: Vec3, aim: Vec3, from: f32, subjects: &[(Vec3, f32)], red: &Body, cards: Option<&CardColumns>) -> Option<(Vec3, Vec3, f32)> {
    let at = |k: f32| {
        let e = aim + (home - aim) * k;
        (e, centre(e, aim, subjects))
    };
    let good = |k: f32| {
        let (e, l) = at(k);
        fits(e, l, subjects, cards) && red_clear(e, l, red, subjects, cards)
    };
    if good(from) {
        let (e, l) = at(from);
        return Some((e, l, from));
    }
    let mut hi = from;
    let mut found = false;
    for _ in 0..24 {
        hi *= 1.07;
        if good(hi) {
            found = true;
            break;
        }
    }
    if !found {
        return None;
    }
    let mut lo = (hi / 1.07).max(from);
    for _ in 0..10 {
        let mid = (lo + hi) / 2.;
        if good(mid) { hi = mid } else { lo = mid }
    }
    let (e, l) = at(hi);
    Some((e, l, hi))
}

/// The table of the arc (BC-3, BC-4) for the battlers `subjects` (feet, height) and the standing `people` (RED first, then the foe's): at
/// every sample the wide view is backed away until every battler stands whole inside the safe zone (and, in a double, below the cards);
/// the arc ends before the first sample at which a person or another battler stands between the eye and a battler's body, or the foe's
/// person has his head under a card. D-1051: it starts where RED (the first of `people`) is whole in the picture and clear of the battlers
/// (`red_clear`), turned along the arc first and backed away as little as he needs; every place of it keeps him so.
pub(super) fn arc_table(layout: Layout, subjects: &[(Vec3, f32)], people: &[Body], cards: Option<&CardColumns>) -> ArcTable {
    let range = arc_range(layout);
    let aim = layout.aim();
    let samples = (range / battle_camera::ARC_STEP).round() as usize;
    let bodies: Vec<Body> = subjects.iter().map(|(f, h)| Body::new(*f, *h, None)).chain(people.iter().copied()).collect();
    let red = people.first();
    // A place of the arc is good when every battler is whole, nothing stands between the eye and a battler's body (a person or another
    // battler), and the foe's person (the second of the people) does not stand with his head under a card.
    let good = |eye: Vec3, look: Vec3, k: f32| {
        let mut ok = k.is_finite() && fits(eye, look, subjects, cards);
        for (i, (feet, h)) in subjects.iter().enumerate() {
            for (j, o) in bodies.iter().enumerate() {
                if j != i && [0.15, 0.5, 0.95].iter().any(|f| o.blocks(eye, *feet + Vec3::Y * h * f)) {
                    ok = false;
                }
            }
        }
        if let Some(foe) = people.get(1) {
            let top = cards.map_or(SAFE_TOP, |c| screen_across(eye, look, foe.feet, foe.height).map_or(SAFE_TOP, |(x0, x1)| c.top_for(x0, x1)));
            ok &= screen_span(eye, look, foe.feet, foe.height).is_some_and(|(t, _)| t >= top);
        }
        ok
    };
    // Each place: (good at the battlers' least distance, RED clear there, that distance).
    let homes: Vec<Vec3> = (0..=samples).map(|n| arc_eye(layout, n as f32 * battle_camera::ARC_STEP, range)).collect();
    let made: Vec<(bool, bool, f32)> = homes
        .iter()
        .map(|home| {
            let (eye, look, k) = least_back(*home, aim, subjects, cards);
            (good(eye, look, k), red.is_none_or(|r| red_clear(eye, look, r, subjects, cards)), k)
        })
        .collect();
    // On the world the ground may end it sooner (BC-8: the frame's `arc_room`, from home).
    let room = battle_strip::arc_room();
    // BC-30 with D-1051: RED is kept whole in the picture and clear of the battlers by turning along the arc first: the arc starts at its first
    // place where he is clear at the battlers' own distance. With no such place the arc keeps its start at home and each place is backed
    // away as little as RED needs (the battlers are the subject: never further).
    // (Home is the wide view whatever the arc's rules say, as before: the arc may start there when RED is clear, good or not. A start past
    // home must be a good place, and within the ground's room.)
    let start = made.iter().enumerate().position(|(n, m)| m.1 && (n == 0 || (m.0 && n as f32 * battle_camera::ARC_STEP <= room)));
    let (near_n, dist_at): (usize, Vec<(bool, f32)>) = match start {
        Some(n0) => (n0, made[n0..].iter().map(|m| (m.0 && m.1, m.2)).collect()),
        None => {
            // No place is clear at the battlers' own distance: each place is backed away as RED needs (`least_clear`), and the arc starts at the
            // first place that is good that way and within the ground's room (a big pair has none at home: RED is cut or over a battler there);
            // with none it starts at home.
            let backed: Vec<(bool, f32)> = homes
                .iter()
                .zip(&made)
                .map(|(home, m)| match red.map(|r| least_clear(*home, aim, m.2, subjects, r, cards)) {
                    Some(Some((eye, look, k))) => (good(eye, look, k), k),
                    Some(None) => (false, m.2),
                    None => (m.0, m.2),
                })
                .collect();
            // With no such place the arc starts at home (BC-30: home is the wide view whatever the arc's rules say; a place past home must be good
            // and within the room, and none is): `backed[0]` is home backed away as RED needs, and its `good` flag is what `far_end` below reads, so
            // an arc that is not good at home is empty and the eye stands at home.
            match backed.iter().enumerate().position(|(n, m)| m.0 && n as f32 * battle_camera::ARC_STEP <= room) {
                Some(n0) => (n0, backed[n0..].to_vec()),
                None => (0, backed),
            }
        }
    };
    let near = near_n as f32 * battle_camera::ARC_STEP;
    let far = battle_camera::far_end(range - near, |degrees| near + degrees <= room && dist_at.get((degrees / battle_camera::ARC_STEP).round() as usize).is_some_and(|m| m.0));
    let keep = (far / battle_camera::ARC_STEP).round() as usize + 1;
    let dist: Vec<f32> = dist_at.iter().take(keep).map(|m| m.1).collect();
    let table = ArcTable { near, far, range, dist: battle_camera::raise_to_neighbours(&dist), before_speed: far };
    // BC-2: while the game waits the eye never moves more than 0.4 m a second, for every arc: one that starts at home as well as one that
    // starts past it (turned for RED), whose clock is the shortest (`half_secs`). Far back for a big Pokemon (a 4.5 m foe against a 0.25 m
    // one moved the eye about 0.67 m/s) the eye would move faster: then there is no arc, the eye stands at the arc's start and the
    // distance breathes (BC-4; the lead 12-09, a 4.5 m player Pokemon). D-1051: with RED kept whole the eye stands far back for a small wild pair
    // too, so the arc is shortened a step at a time until its eye is slow enough (none under `ARC_LEAST`), never dropped whole.
    let mut table = table;
    while table.far > 0. && arc_eye_speed(&table, layout, subjects) > battle_camera::EYE_SPEED_MAX {
        let far = table.far - battle_camera::ARC_STEP;
        let far = if far < battle_camera::ARC_LEAST { 0. } else { far };
        let keep = (far / battle_camera::ARC_STEP).round() as usize + 1;
        table = ArcTable { near, far, range, dist: table.dist[..keep].to_vec(), before_speed: table.before_speed };
    }
    table
}

/// How long the arc's own clock is watched for BC-2, seconds: the minute the rule is stated over (the arc goes out and back as often as that holds,
/// and each frame's time is worked out from the clock as the game does, so the frames of the later turns are the ones measured too).
const EYE_WATCH_SECS: f32 = 60.;

/// The fastest the eye moves along `table`'s arc, in metres a second, over `EYE_WATCH_SECS` at 60 frames a second, on its own clock (BC-2).
fn arc_eye_speed(table: &ArcTable, layout: Layout, subjects: &[(Vec3, f32)]) -> f32 {
    let frames = (EYE_WATCH_SECS * 60.) as usize;
    let mut last: Option<Vec3> = None;
    let mut most = 0f32;
    for f in 0..=frames {
        let (eye, _) = arc_view(table, layout, battle_camera::arc_degrees(f as f32 / 60., table.far), 0., subjects);
        if let Some(l) = last {
            most = most.max((eye - l).length() * 60.);
        }
        last = Some(eye);
    }
    most
}

/// The wide view at `degrees` of the arc (BC-1, BC-3): the eye at the table's distance (`breath` more of it), looking at the point the
/// wide view looks at, tilted to centre the battlers.
pub(super) fn arc_view(table: &ArcTable, layout: Layout, degrees: f32, breath: f32, subjects: &[(Vec3, f32)]) -> (Vec3, Vec3) {
    let aim = layout.aim();
    let degrees = degrees.clamp(0., table.far);
    // The arc runs from its start (`near`, BC-30); its table is read from there.
    let home = arc_eye(layout, table.near + degrees, table.range.max(1.));
    let eye = aim + (home - aim) * (battle_camera::table_at(&table.dist, degrees) * (1. + breath));
    (eye, centre(eye, aim, subjects))
}

/// Who a camera path is about: the user, the target (never the user's own side) and how far the user's body lunges (BC-10).
#[derive(Clone, Copy)]
pub(super) struct PathWho {
    pub user: usize,
    pub target: usize,
    pub lunge: f32,
}

/// How near a battle's camera sees, metres: no eye stands less than this over the floor, or the floor is cut out of the picture.
pub(super) const BATTLE_NEAR: f32 = 0.05;

/// How high the arena's lawn is drawn over its floor about the middle, where the cameras stand (the grass arena's tufts, measured
/// once: the highest of them). Under it the grass covers the picture.
pub(super) const LAWN_TOP: f32 = 0.17;

/// The one floor of every arena view, the battle's own and a move's camera alike: the eye no lower than the drawn lawn's top plus
/// what the camera sees near (`near`), so neither the grass nor the floor is cut through (the aim stays). On the field the ground is
/// the place's own, held elsewhere.
pub(super) fn over_lawn(eye: Vec3, near: f32, on_field: bool) -> Vec3 {
    if on_field {
        eye
    } else {
        eye.with_y(eye.y.max(STAGE.y + LAWN_TOP + near))
    }
}

#[test]
fn a_picture_of_bare_ground_does_not_hold_the_thrower() {
    let feet = Vec3::new(0., 0., 4.);
    assert!(holds_body(Vec3::new(0., 1.5, 8.), Vec3::new(0., 0.8, 0.), feet, 1.6), "the view from behind him");
    assert!(!holds_body(Vec3::new(0., 0.7, 2.), Vec3::new(0.3, 0., 2.4), feet, 1.6), "the lawn before his feet");
    assert!(!holds_body(Vec3::new(0., 3., 2.), Vec3::new(0., 0., 2.), feet, 1.6), "straight down");
    assert!(!holds_body(Vec3::new(0., 1.5, 2.), Vec3::new(0., 1.5, -2.), feet, 1.6), "he is behind the eye");
}

/// Whether the middle of a body standing at `feet`, `height` tall, is in the picture of the eye at `eye` looking at `look`.
fn holds_body(eye: Vec3, look: Vec3, feet: Vec3, height: f32) -> bool {
    let ahead = (look - eye).normalize_or(Vec3::NEG_Z);
    let right = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = right.cross(ahead);
    let half = (FOV_Y_DEGREES.to_radians() / 2.).tan();
    let to = feet + Vec3::Y * (height / 2.) - eye;
    let far = to.dot(ahead);
    far > 0. && to.dot(right).abs() <= far * half * 16. / 9. && to.dot(up).abs() <= far * half
}

#[test]
fn no_shot_s_eye_lies_under_the_arena_s_lawn() {
    // The eye the camera log showed after a hit: two hundredths under the floor.
    let low = STAGE + Vec3::new(-1.86, -0.021, 0.73);
    let up = over_lawn(low, BATTLE_NEAR, false);
    assert!(up.y >= STAGE.y + LAWN_TOP + BATTLE_NEAR && (up.x, up.z) == (low.x, low.z), "{up:?}");
    let high = STAGE + Vec3::new(0., 1.2, 3.);
    assert_eq!((over_lawn(high, BATTLE_NEAR, false), over_lawn(low, BATTLE_NEAR, true)), (high, low));
}

/// The two keys of a look's path, (eye, look) each, fitted once when the look begins (BC-10 to BC-16). Key 0 is the side view (`side_pose`) for
/// Contact, Travel and Self and the arc pose `main` for the others; key 1 is the class's own place, passed through `main_view` with the
/// battlers it must show whole (in a double also breaking none of the side view's conditions: `others` are the bodies in the way), else
/// key 0, so the camera holds the view it had. Stream and Field try their whole amount, then half, then none.
/// How fast a move's camera path eases in and out (per second): a turn of the eased path never goes over 140 degrees a second (it did at 7).
/// `battle_camera::swung` (plain numbers: the logic side has no bevy) on vectors.
fn swung_v(from_eye: Vec3, from_look: Vec3, to_eye: Vec3, to_look: Vec3, k: f32, aim: Vec3) -> (Vec3, Vec3) {
    let (e, l) = battle_camera::swung(from_eye.to_array(), from_look.to_array(), to_eye.to_array(), to_look.to_array(), k, aim.to_array());
    (Vec3::from_array(e), Vec3::from_array(l))
}
const PATH_EASE: f32 = 1.4;
fn smoothstep_k(x: f32) -> f32 {
    battle_camera::smoothstep(x)
}

/// Contact's second key as it is asked of the view fit: the side view carried in with the lunge, and who it must show (the
/// user first, where the lunge takes him).
fn contact_ask(side: (Vec3, Vec3), d: Vec3, r: Vec3, gap: f32, hu: f32, tgt_mid: Vec3, lunge: f32, mut need: Vec<(Vec3, f32)>) -> (Vec3, Vec3, Vec<(Vec3, f32)>) {
    let eye = side.0 + d * (0.35 * lunge) + r * (0.32 * gap) + Vec3::Y * (0.25 * hu);
    need[0].0 += d * lunge;
    (eye, side.1.lerp(tgt_mid, 0.6), need)
}

pub(super) fn path_keys(class: battle_camera::Class, layout: Layout, heights: &[f32], who: PathWho, main: (Vec3, Vec3), side_pose: (Vec3, Vec3), others: &[Body], cards: Option<&CardColumns>) -> [(Vec3, Vec3); 2] {
    use battle_camera::Class;
    let (user, tgt) = (who.user, who.target);
    let hu = heights[user];
    let user_mid = layout.battler(user) + Vec3::Y * 0.5 * hu;
    let tgt_mid = layout.battler(tgt) + Vec3::Y * 0.5 * heights[tgt];
    let level = |v: Vec3| Vec3::new(v.x, 0., v.z);
    let d = level(tgt_mid - user_mid).normalize_or_zero();
    let gap = level(tgt_mid - user_mid).length();
    // r: level, square to d, on the stage's +X side.
    let mut r = Vec3::new(d.z, 0., -d.x);
    if r.x < 0. || (r.x == 0. && r.z < 0.) {
        r = -r;
    }
    let all: Vec<(Vec3, f32)> = (0..layout.count()).map(|b| (layout.battler(b), heights[b])).collect();
    let pair = |a: usize, b: usize| vec![(layout.battler(a), heights[a]), (layout.battler(b), heights[b])];
    let clear = |eye: Vec3| !layout.double || others.iter().all(|o| !o.near(eye, 0.) && ![0.15, 0.5, 0.95].iter().any(|k| o.blocks(eye, layout.battler(user) + Vec3::Y * hu * k)));
    let fit = |eye: Vec3, look: Vec3, need: &[(Vec3, f32)]| -> Option<(Vec3, Vec3)> {
        let (e, l) = main_view(eye, look, need, cards);
        (e.is_finite() && l.is_finite() && fits(e, l, need, cards) && clear(e)).then_some((e, l))
    };
    let keys = match class {
        Class::Contact | Class::Travel | Class::SelfView => {
            let k0 = side_pose;
            let k1 = match class {
                Class::Contact => {
                    let (eye, look, need) = contact_ask(k0, d, r, gap, hu, tgt_mid, who.lunge, pair(user, tgt));
                    fit(eye, look, &need)
                }
                Class::Travel => fit(k0.0 + r * (0.30 * gap) + Vec3::Y * (0.25 * hu) - d * (0.15 * gap), k0.1.lerp(tgt_mid, 0.7), &pair(user, tgt)),
                _ => {
                    let q = |deg: f32| Quat::from_rotation_y(deg.to_radians()) * (k0.0 - user_mid);
                    let turned = if q(24.).dot(r) > q(-24.).dot(r) { q(24.) } else { q(-24.) };
                    fit(user_mid + turned * 0.92, k0.1, &[(layout.battler(user), hu)])
                }
            };
            [k0, k1.unwrap_or(k0)]
        }
        Class::Target => {
            let look1 = main.1.lerp(tgt_mid, 0.6);
            [main, fit(look1 + (main.0 - look1) * 0.85, look1, &pair(user, tgt)).unwrap_or(main)]
        }
        Class::Stream | Class::Field => {
            let delta = |f: f32| -> (Vec3, Vec3) {
                if class == Class::Stream {
                    (main.1 + (main.0 - main.1) * (1. - 0.10 * f) - Vec3::Y * (0.25 * f), main.1)
                } else {
                    (main.1 + (main.0 - main.1) * (1. + 0.20 * f) + Vec3::Y * (0.5 * f), main.1)
                }
            };
            let found = [1., 0.5].into_iter().find_map(|f| {
                let (e, l) = delta(f);
                (e.is_finite() && fits(e, l, &all, cards)).then_some((e, l))
            });
            [main, found.unwrap_or(main)]
        }
    };
    if class == Class::SelfView {
        return keys;
    }
    // At a blow the one struck is in the picture: a shot that would lose it is turned to hold it beside the one who strikes, else
    // by itself, else the wide view stands.
    let struck = [(layout.battler(tgt), heights[tgt])];
    // (drawn back along a line that looks up, the eye would sink under the floor: such a shot is none)
    let over = |k: &(Vec3, Vec3)| k.0.y > 0.3;
    let holds = keys.map(|(e, l)| fits(e, l, &struck, cards));
    // Where either key would lose the one struck, ONE view stands for the whole path: a blend between a swapped view and the other
    // key is a turn of any size at the blow.
    let swapped = |(e, l): (Vec3, Vec3)| fit(e, l, &pair(user, tgt)).filter(over).or_else(|| fit(e, l, &struck).filter(over)).unwrap_or(main);
    match holds {
        [true, true] => keys,
        [false, true] => [keys[1]; 2],
        [true, false] => [keys[0]; 2],
        [false, false] => [swapped(keys[1]); 2],
    }
}

/// FR3D_CAMERA_LOG: one line for a part of the battle that has ended.
fn say_measured(state: &StageState, double: bool, part: &Option<String>, seen: camera_measure::Seen) {
    let table = &state.arc.table;
    let cause = camera_measure::stopped_by(table.near, table.far, table.range, battle_strip::arc_room(), table.before_speed);
    eprintln!("{}", camera_measure::line(&state.measure.place, double, table.near, table.far, cause, part, seen));
}

/// The distances the battle's camera gives the scene's fog, or None to leave the fog as it is. A move that clears the air pushes it past
/// everything and the far stage pushes it past its backdrop; else it is the field's own, but never over a place's own haze
/// (`zone_scene::zone_fog`): the field's distances were written over Viridian Forest's every frame, so no veil was drawn.
fn stage_fog(cleared: bool, far_stage: bool, in_battle: bool, haze: bool) -> Option<FogFalloff> {
    let linear = |start, end| Some(FogFalloff::Linear { start, end });
    if cleared {
        linear(1e6, 2e6)
    } else if far_stage {
        linear(60., 260.)
    } else if haze && !in_battle {
        None
    } else {
        linear(28., 120.)
    }
}

/// Runs after presentation::animate and overrides the scene camera while a battle is on.
pub(super) fn camera(
    p: Res<Preferences>,
    screen: Res<battle_screen::Screen>,
    stages: Res<Stages>,
    mut state: ResMut<StageState>,
    director: Res<super::battle_director::Director>,
    catalog: Res<models::Catalog>,
    heads: Res<Heads>,
    mut latched: Local<(Option<super::battle_director::View>, [Option<f32>; 3])>,
    mut big: Local<(f32, Vec3, Vec3)>,
    mut flags: Local<Option<(bool, Option<f32>, bool)>>,
    mut log: Local<Option<Option<std::io::BufWriter<std::fs::File>>>>,
    time: Res<Time>,
    mut camera: Single<(&mut Transform, &mut Projection, Option<&mut DistanceFog>), With<SceneCamera>>,
    ball: Query<(&BallPart, &Transform), Without<SceneCamera>>,
    models_drawn: DrawnModels,
    zone_fog: Option<Res<super::zone_scene::ZoneFog>>,
) {
    // `--battle-flow-ball-close` (hidden runs only): the camera stands near the ball while one is shown, to take its pictures.
    if std::env::args().any(|a| a == "--battle-flow-ball-close") && screen.active && director.player.ball.is_some() {
        if let Some((_, b)) = ball.iter().find(|(p, _)| p.0 == 0) {
            // From above and a little in front: the Pokemon beside the ball does not stand between it and the camera.
            let eye = b.translation + Vec3::new(0.15, 0.85, 0.45) * (BALL_RADIUS / 0.127);
            *camera.0 = Transform::from_translation(eye).looking_at(b.translation, Vec3::Y);
            *camera.1 = Projection::Perspective(PerspectiveProjection { fov: 30_f32.to_radians(), near: 0.02, far: 600., ..default() });
            return;
        }
    }
    // The shots are worked out in the far stage's own frame and laid on the world after (`frame`).
    let frame = Layout::of(&screen).frame;
    let layout = Layout::of(&screen).local();
    let world = |p: Vec3| frame.from_stage(p);
    // Where each really stands, lifted to its ground: what a view out of doors is asked about.
    let real = Layout::of(&screen);
    // The stage's camera waits while the field's picture is still under the opening's rings, smear and white.
    let on = scene_up(&screen, &director) && enabled(&p, &stages) && state.spawned;
    // The backdrop reaches ~90 units and the sky ~100: push the field fog out while on the far stage (the world keeps its own).
    // A move may put the scene's fog out of sight for a stretch of its own (`field_fog`): pushed past everything that is drawn.
    let cleared = director.player.look.as_ref().filter(|l| screen.active && l.delay <= 0.).is_some_and(|l| {
        firered_native_prototype::made_move::plays(&l.move_id, l.charging).map(|m| m.seen_by(l.side)).is_some_and(|m| !m.fog_drawn(m.frame(l.turn, l.t)))
    });
    let haze = zone_fog.is_some_and(|f| f.0.is_some());
    if let (Some(fog), Some(falloff)) = (camera.2.as_mut(), stage_fog(cleared, on && !battle_strip::in_world(), screen.active, haze)) {
        if format!("{:?}", fog.falloff) != format!("{falloff:?}") { fog.falloff = falloff; }
    }
    // A new battle starts with no height kept from the last one's views.
    if !on {
        *latched = Default::default();
        state.wait = Default::default();
        state.home_glide = Default::default();
        if !screen.active {
            state.home_kept = Default::default();
        }
        if let Some((part, seen)) = state.measure.end() {
            say_measured(&state, layout.double, &part, seen);
        }
    }
    if !on || p.menu {
        return;
    }
    // What the drawn Pokemon and people take this frame, for the eye: by the import's reach and by the bones as they are posed.
    let people_here = if layout.pair { 3 } else { 2 };
    let spots: Vec<Vec3> = (0..layout.count()).map(|b| frame.to_stage(real.battler(b))).chain((0..people_here).map(|i| frame.to_stage(real.person(i)))).collect();
    let measured: Vec<Option<(f32, f32)>> = (0..layout.count()).map(|b| {
        let key = director.player.kind_on(b, director.directing(), &screen.battle);
        catalog.turn_envelope(&key).map(|e| (e.0 / frame.scale, (e.2 - e.1) / frame.scale))
    }).collect();
    let now = posed(&spots, &measured, frame, &models_drawn);
    let ease = time.delta_secs().min(0.1) * 0.5;
    state.drawn_hold.resize(spots.len(), (0., 0.));
    for (held, now) in state.drawn_hold.iter_mut().zip(&now) {
        *held = (now.0.max(held.0 - ease), now.1.max(held.1 - ease));
    }
    let mut drawn: Vec<Drawn> = Vec::new();
    let mut mons: Vec<(Vec3, f32)> = Vec::new();
    let mut own: Vec<Own> = Vec::new();
    for b in (0..layout.count()).filter(|b| !director.player.gone[*b]) {
        let key = director.player.kind_on(b, director.directing(), &screen.battle);
        let height = if catalog.has(&key) { subject_height(catalog.height(&key), catalog.float_height(&key)) } else { 0.7 };
        let (reach, top) = catalog.turn_envelope(&key).map_or((half_width(height), height), |e| (e.0, e.2.max(height)));
        drawn.push(Drawn { feet: spots[b], reach: (reach / frame.scale).max(state.drawn_hold[b].0), top: top.max(state.drawn_hold[b].1), stands_by: false });
        own.push(Own { radius: reach, height: top, trainer: None });
        mons.push((spots[b], height));
    }
    for i in (0..people_here).filter(|i| *i == 0 || heads.0[*i].is_some()) {
        let at = layout.count() + i;
        drawn.push(Drawn { feet: spots[at], reach: (PERSON_RADIUS / frame.scale).max(state.drawn_hold[at].0), top: trainer_height(heads.0[i]).max(state.drawn_hold[at].1), stands_by: false });
        own.push(Own { radius: PERSON_RADIUS, height: trainer_height(heads.0[i]), trainer: Some(usize::from(i != 0)) });
    }
    // Those who only stand round an arena's battle: no eye in them and none looked through.
    for (_, one, stands, seen) in models_drawn.0.iter() {
        if one.stands_by() && seen.get() {
            drawn.push(Drawn { feet: frame.to_stage(stands.translation()), reach: PERSON_RADIUS / frame.scale, top: trainer_height(None), stands_by: true });
            own.push(Own { radius: PERSON_RADIUS, height: trainer_height(None), trainer: None });
        }
    }
    let battlers = (0..layout.count()).filter(|b| !director.player.gone[*b]).map(Some).chain(std::iter::repeat(None));
    state.bodies = battlers.zip(&drawn).map(|(b, d)| (b, Stand { feet: frame.from_stage(d.feet), height: d.top, radius: d.reach * frame.scale })).collect();
    state.own = own;
    let kept_cards = layout.double.then(|| card_columns_for(window_size().0, window_size().1));
    // The intro film's own shots; at its end the eye goes half the way in on the two.
    if let Some(frame) = screen.film {
        use firered_native_prototype::intro_film as film;
        let push = film::push_in(frame);
        let shot = film::camera(frame, true).map(|(eye, look, fov)| (STAGE + Vec3::from(eye), STAGE + Vec3::from(look), fov.to_radians())).or_else(|| {
            let aim = STAGE + Vec3::new(0., 0.8, -0.5);
            (push > 0.).then(|| ((STAGE + MAIN_EYE).lerp(aim, 0.5 * push), aim, CATCH_FOV_DEGREES.to_radians()))
        });
        if let Some((eye, look, fov)) = shot {
            *camera.0 = Transform::from_translation(world(over_lawn(eye, BATTLE_NEAR, battle_strip::in_world()))).looking_at(world(look), Vec3::Y);
            *camera.1 = Projection::Perspective(PerspectiveProjection { fov, near: 0.01, far: 600., ..default() });
            return;
        }
    }
    // A catch cuts to a close shot of the ball on the ground, from its landing through the rocks and the click or the break-out
    // (the director's `View::Ball`); the flight, a send-out and a return keep the wide view.
    if director.player.view == Some(super::battle_director::View::Ball) && director.player.ball.is_some() {
        if let Some((_, b)) = ball.iter().find(|(p, _)| p.0 == 0) {
            let ball = frame.to_stage(b.translation);
            let (mut eye, mut aim) = catch_view(ball, STAGE + MAIN_EYE, safe_bottom());
            let mut fov = CATCH_FOV_DEGREES.to_radians();
            // Out of doors the ball, and the foe until it is inside, are seen or the catch is shown from the home view.
            if let Some(o) = state.outdoor.as_mut() {
                let foe: Vec<(Vec3, f32)> = (!director.player.gone[1]).then(|| (real.battler(1), 0.7)).into_iter().collect();
                (eye, aim) = o.view(frame, (eye, aim), CATCH_FOV_DEGREES, &foe, &ball_points(ball - Vec3::Y * BALL_RADIUS), &[]).unwrap_or((layout.eye(), layout.aim()));
            }
            // The arena's catch has Let's Go's own camera for the ball's fall, shakes and click, where Setup made it; a break-out, the
            // world's floor and BATTLE CAMERA STATIC keep the close view above.
            let own = director.player.ball_clip.filter(|_| (!battle_strip::in_world() || state.outdoor.is_some()) && director.player.battle_camera).and_then(|(clip, t)| {
                use super::battle_director::BallClip;
                let name = match clip {
                    BallClip::Fall => "catch_fall",
                    BallClip::Rock(n) => ["catch_rock1", "catch_rock2", "catch_rock3"][usize::from(n.min(2))],
                    BallClip::Click => "catch_click",
                    _ => return None,
                };
                let track = stages.views.iter().find(|c| c.name == name)?;
                let spot = ball - Vec3::Y * BALL_RADIUS;
                let pose = |frame_no: f32| battle_waiting::at_ball(track, frame_no, spot.to_array(), (STAGE + MAIN_EYE - ball).to_array());
                // Out of doors the whole slide sees the ball, or ours plays.
                if let Some(o) = state.outdoor.as_ref() {
                    let frames: Vec<Sighted> = (0..track.position.len()).map(|i| {
                        let p = pose(i as f32);
                        let eye = Vec3::from(p.eye);
                        Sighted { eye: frame.from_stage(eye), look: frame.from_stage(eye + Vec3::from(p.forward)), lens: p.fov.to_degrees() }
                    }).collect();
                    if !o.sight.shot_with(&frames, &[], &ball_points(spot).map(|p| frame.from_stage(p)), &[], &[], o.floor) {
                        return None;
                    }
                }
                Some(pose(t * track.fps))
            });
            if let Some(p) = own {
                eye = Vec3::from(p.eye);
                aim = eye + Vec3::from(p.forward);
                fov = p.fov;
            }
            let (eye, aim) = if state.outdoor.is_some() { (eye, aim) } else { kept_of(eye, aim, &drawn, &mons, kept_cards.as_ref()) };
            *camera.0 = Transform::from_translation(world(over_lawn(eye, BATTLE_NEAR, battle_strip::in_world()))).looking_at(world(aim), Vec3::Y);
            *camera.1 = Projection::Perspective(PerspectiveProjection { fov, near: 0.01, far: 600., ..default() });
            return;
        }
    }
    // A trainer's opening cuts to its shots (BL-3233): placed from the trainers' spots and heights, no easing, no drift.
    if let Some(view) = director.player.view.filter(|v| v.is_cut()) {
        // The heads are read once when a view begins (as soon as the model shows its head) and kept for that view: the camera
        // does not drift with the pose's own motion.
        if latched.0 != Some(view) {
            *latched = (Some(view), [None; 3]);
        }
        for person in 0..3 {
            if latched.1[person].is_none() {
                latched.1[person] = heads.0[person];
            }
        }
        let mut shot = trainer_shot(view, latched.1.map(trainer_height), layout);
        // Out of doors each of the foe's person's shots sees him (and his Pokemon once it is out), else it is the home view's beat. The
        // versus shot stands in a set of its own.
        if let Some(o) = state.outdoor.as_mut().filter(|_| view != super::battle_director::View::Versus) {
            let mut shown = vec![(real.person(1), trainer_height(latched.1[1]))];
            if view == super::battle_director::View::Mid && !director.player.gone[1] {
                shown.push((real.battler(1), 0.7));
            }
            let home = (layout.eye(), layout.aim());
            (shot.eye, shot.look) = o.view(frame, (shot.eye, shot.look), shot.fov.to_degrees(), &shown, &[], &[]).unwrap_or(home);
        }
        *camera.0 = Transform::from_translation(world(over_lawn(shot.eye, BATTLE_NEAR, battle_strip::in_world()))).looking_at(world(shot.look), Vec3::Y);
        *camera.1 = Projection::Perspective(PerspectiveProjection { fov: shot.fov, near: BATTLE_NEAR, far: 600., ..default() });
        return;
    }
    // Each Pokemon's own height (the drawn size the import gave it), so every view keeps the subject whole.
    let height = |i: usize| {
        let key = director.player.kind_on(i, director.directing(), &screen.battle);
        if catalog.has(&key) { subject_height(catalog.height(&key), catalog.float_height(&key)) } else { 0.7 }
    };
    let heights: Vec<f32> = (0..layout.count()).map(height).collect();
    let subjects: Vec<(Vec3, f32)> = heights.iter().enumerate().map(|(b, h)| (layout.battler(b), *h)).collect();
    // Main view: over the trainer's shoulder towards the foe, like Let's Go (a double's from the middle, its pair framing the foes),
    // backed away as far as the biggest of them needs; in a double also so that a Pokemon under a column of cards stays below its stack.
    let cards = layout.double.then(|| card_columns_for(window_size().0, window_size().1));
    // The wide view is one slow arc to the player's right (BC-1 to BC-6): its table of distances is made when the battlers change, its clock
    // runs while the wide view is the whole view and holds still in the pictures (BC-7).
    let (holds, pin, keep_wide) = *flags.get_or_insert_with(|| {
        let args: Vec<String> = std::env::args().collect();
        (battle_camera::holds_at_home(&args), battle_camera::pinned(&args), battle_camera::keeps_wide(&args))
    });
    // BATTLE CAMERA STATIC (BC-24): no arc, no paths; the camera stands at home as it did before the arc.
    let holds = holds || !director.player.battle_camera;
    let people_n = if layout.pair { 3 } else { 2 };
    let people: Vec<Body> = (0..people_n).filter(|i| *i == 0 || heads.0[*i].is_some()).map(|i| Body::new(layout.person(i), trainer_height(heads.0[i]), Some(PERSON_RADIUS))).collect();
    let (win_w, win_h) = window_size();
    let tall: Vec<f32> = heights.iter().chain(people.iter().map(|b| &b.height)).copied().collect();
    let stand: Vec<bool> = (0..layout.count()).map(|b| director.player.stands(b)).collect();
    let key = clips_key(&tall, &stand, [i32::from(layout.double), i32::from(layout.pair), people.len() as i32, win_w as i32, win_h as i32, battle_strip::arc_room().min(1000.) as i32]);
    let dt = time.delta_secs().min(0.1);
    if state.arc.key != key {
        let fresh = arc_table(layout, &subjects, &people, cards.as_ref());
        state.arc.mix = if state.arc.table.dist.is_empty() { 1. } else { 0. };
        state.arc.old = std::mem::replace(&mut state.arc.table, fresh);
        state.arc.key = key;
        // Who stands where, facing whom: the Pokemon (the player's side has the even numbers) and the people who are on the stage.
        let turned = |own: bool| if own { std::f32::consts::PI } else { 0. };
        let mut battlers: Vec<battle_waiting::Battler> = subjects.iter().enumerate()
            .map(|(b, (at, h))| battle_waiting::Battler { at: (*at - STAGE).to_array(), yaw: turned(b % 2 == 0), height: *h, own: b % 2 == 0, trainer: false, stands: director.player.stands(b) }).collect();
        battlers.extend((0..people_n).filter(|i| *i == 0 || heads.0[*i].is_some())
            .map(|i| battle_waiting::Battler { at: (layout.person(i) - STAGE).to_array(), yaw: turned(i == 0), height: trainer_height(heads.0[i]), own: i == 0, trainer: true, stands: true }));
        let safe = battle_waiting::Safe { aspect: win_w / win_h.max(1.), bottom: safe_bottom(), cards: card_columns_for(win_w, win_h).columns };
        (state.wait_clips, state.wait_ok) = match state.outdoor.as_ref() {
            Some(o) => battle_waiting::fitted_by(&stages.waiting, &battlers, safe, &[], &|clip, keep| o.clip(frame, clip, keep, &[], None)),
            None => battle_waiting::fitted(&stages.waiting, &battlers, safe, &state.wait_walls),
        };
    }
    state.arc.mix = (state.arc.mix + dt / 0.5).min(1.);
    // The clock runs while the wide view is the camera's whole view; it eases in over two seconds after it stopped (BC-5).
    let running = state.side_k < 0.01 && big.0 < 0.01 && !holds && pin.is_none();
    state.arc.speed = if running { (state.arc.speed + dt / battle_camera::ARC_EASE_IN_SECS).min(1.) } else { 0. };
    let rate_up = if state.path.serial.is_some() && state.path.move_k > 0.5 { battle_camera::arc_rate(state.path.class) } else { 1. };
    state.arc.t += dt * state.arc.speed * rate_up;
    let far = state.arc.table.far;
    let degrees = match pin {
        Some(d) => battle_camera::pinned_place(d, far),
        None if holds => 0.,
        None => battle_camera::arc_degrees(state.arc.t, far),
    };
    // The wide view answers the battle (design 2.0.0 section 11, B): a lean toward the one who acts, closer for a faint or a catch,
    // never outside the arc the table allows nor faster than it.
    let cues = &director.player.answered;
    if state.arc.heard > cues.len() {
        state.arc.heard = 0; // another battle: the director began again
        state.arc.answer = Default::default();
    }
    for cue in &cues[state.arc.heard..] {
        state.arc.answer.cue(*cue);
    }
    state.arc.heard = cues.len();
    let (degrees, share) = if pin.is_none() && !holds && !keep_wide {
        let arc = &mut state.arc;
        let table = &arc.table;
        arc.answer.frame(dt, degrees, far, |share| {
            let (eye, look) = arc_view(table, layout, degrees, share - 1., &subjects);
            fits(eye, look, &subjects, cards.as_ref())
        })
    } else {
        (degrees, 1.)
    };
    // With no room for an arc the distance breathes by three percent over sixteen seconds (BC-4).
    let breath = if far > 0. { 0. } else { battle_camera::BREATH * 0.5 * (1. - (std::f32::consts::TAU * state.arc.t / battle_camera::BREATH_SECS).cos()) };
    let breath = (1. + breath) * share - 1.;
    let (eye, look) = arc_view(&state.arc.table, layout, degrees, breath, &subjects);
    let (mut eye, mut look) = (eye, look);
    // D-2023: a single battle's own view is Let's Go's home, told from those who stand; the slow turn starts from it.
    let stood = (!layout.double).then(|| {
        let one = |b: usize| {
            let at = (0..b).filter(|c| !director.player.gone[*c]).count();
            let reach = drawn.get(at).filter(|_| !director.player.gone[b]).map_or_else(|| half_width(heights[b]), |d| d.reach);
            director.player.stands(b).then(|| seen_body(layout.battler(b), reach, heights[b]))
        };
        let red = seen_body(layout.person(0), PERSON_RADIUS, trainer_height(heads.0[0]));
        let by: Vec<battle_seen::Body> = drawn.iter().filter(|d| d.stands_by).map(|d| seen_body(d.feet, d.reach, d.top)).collect();
        (one(0), one(1), red, by)
    });
    let home = stood.as_ref().map(|(near, far, red, by)| {
        let kind = |b: usize| {
            director.player.stands(b).then(|| {
                let key = director.player.kind_on(b, director.directing(), &screen.battle);
                let reach = catalog.turn_envelope(&key).map_or_else(|| half_width(heights[b]), |e| e.0);
                seen_body(layout.battler(b), reach / frame.scale, heights[b])
            })
        };
        let said = HomeSaid {
            spots: [layout.battler(0), layout.battler(1)],
            world: [real.battler(0), real.battler(1)],
            standing: [kind(0), kind(1)],
            drawn: [*near, *far],
            red: *red,
            red_seen: heads.0[0].is_some(),
            by: by.clone(),
            safe: home_safe(),
            row_view: (layout.eye(), layout.aim()),
        };
        let telling = !director.player.waiting_views_play() || side_down(&director.player.gone, layout.count(), screen.battle.safari.is_some());
        let arc_t = (pin.is_none() && !holds).then_some(state.arc.t);
        let StageState { home_kept, home_glide, outdoor, .. } = &mut *state;
        home_step(home_kept, home_glide, &said, outdoor.as_mut(), frame, telling, arc_t, dt)
    });
    if let Some(((e, l, _), _)) = home {
        (eye, look) = (e, l);
        // The way over is not the view that was tried for tall grass: with one gone, what stands before the winner from here is
        // not drawn (BUG-5e1a7c3b).
        let left: Vec<(Vec3, f32)> = (0..layout.count()).filter(|b| !director.player.gone[*b]).map(|b| (real.battler(b), heights[b])).collect();
        if left.len() < layout.count() {
            if let Some(o) = state.outdoor.as_mut() {
                o.clear_before(frame, eye, &left);
            }
        }
    }
    // (home's own lens: Let's Go's, or the row's view's where the field passed no other)
    let home_lens = home.map(|((_, _, lens), _)| lens);
    let home = home.map(|(_, still)| still);
    if camera_measure::on() {
        let moving = director.player.look.as_ref().map(|l| l.move_id.as_str());
        let part = camera_measure::part_of(moving, director.player.waits_for_the_player());
        if let Some((part, seen)) = state.measure.frame(dt, degrees, part) {
            say_measured(&state, layout.double, &part, seen);
        }
    }
    if state.arc.mix < 1. && !state.arc.old.dist.is_empty() {
        // A new table's distances are eased in over half a second (BC-3).
        let (old_eye, old_look) = arc_view(&state.arc.old, layout, degrees, breath, &subjects);
        (eye, look) = arc_blend(layout.double, state.arc.mix, (old_eye, old_look), (eye, look));
    }
    // A made move whose file places no camera is seen from the home view for its length (D-1725): a close waiting clip, or the
    // side view, would leave its pieces out of sight or across the lens.
    let held = director.player.look.as_ref().filter(|l| l.delay <= 0.).and_then(|l| firered_native_prototype::made_move::plays(&l.move_id, l.charging).map(|m| m.seen_by(l.side)));
    let told = told_from_home(held);
    if told {
        let StageState { side_k, path, .. } = &mut *state;
        shots_stand_down(side_k, &mut path.move_k);
    }
    if let (Some(_), true) = (home, told) {
        *camera.0 = Transform::from_translation(world(over_lawn(eye, BATTLE_NEAR, battle_strip::in_world()))).looking_at(world(look), Vec3::Y);
        *camera.1 = Projection::Perspective(PerspectiveProjection { fov: home_lens.unwrap_or(battle_seen::HOME_FOV), near: BATTLE_NEAR, far: 600., ..default() });
        return;
    }
    if told_from_home(held) {
        let home = arc_view(&state.arc.table, layout, 0., 0., &subjects);
        let shown: Vec<(Vec3, f32)> = (0..layout.count()).filter(|b| !director.player.gone[*b]).map(|b| (real.battler(b), heights[b])).collect();
        let (mut eye, mut look) = home_on_field(state.outdoor.as_mut(), frame, home, FOV_Y_DEGREES, &shown).unwrap_or(home);
        let at_other = director.player.look.as_ref().filter(|l| !l.at_self && l.target != l.side && l.side < layout.count() && l.target < layout.count());
        if let Some(l) = at_other {
            let body = |b: usize| Body::new(layout.battler(b), heights[b], None);
            let red = Body::new(layout.person(0), trainer_height(heads.0[0]), Some(PERSON_RADIUS));
            let others = (0..layout.count()).filter(|b| *b != l.side && *b != l.target && !director.player.gone[*b]).map(&body);
            let others = others.chain((1..if layout.pair { 3 } else { 2 }).filter(|i| heads.0[*i].is_some()).map(|i| Body::new(layout.person(i), trainer_height(heads.0[i]), Some(PERSON_RADIUS))));
            let found = held_view(eye, look, body(l.side), body(l.target), red, others.collect(), battle_strip::in_world(), cards.as_ref());
            if found != (eye, look) {
                let both = [(real.battler(l.side), heights[l.side]), (real.battler(l.target), heights[l.target])];
                (eye, look) = state.outdoor.as_mut().map_or(Some(found), |o| o.view(frame, found, FOV_Y_DEGREES, &both, &[], &[])).unwrap_or((eye, look));
            }
        }
        let keep = to_keep(eye, look, &mons);
        let serial = director.player.look.as_ref().map(|l| l.serial);
        let (eye, look) = if state.outdoor.is_some() { (eye, look) } else { told_view(&mut state.told, serial, || kept_out(eye, look, &drawn, &keep, kept_cards.as_ref())) };
        *camera.0 = Transform::from_translation(world(over_lawn(eye, BATTLE_NEAR, battle_strip::in_world()))).looking_at(world(look), Vec3::Y);
        *camera.1 = Projection::Perspective(PerspectiveProjection { fov: FOV_Y_DEGREES.to_radians(), near: BATTLE_NEAR, far: 600., ..default() });
        return;
    }
    // Between moves the arena plays Let's Go's own waiting clips, where Setup made them (D-1564 is the decision; our arc stands in without
    // them, on the world's floor, and with BATTLE CAMERA STATIC). The clip's clock runs where the arc's does, and holds with it.
    // While the battle waits the clip wins over the arc's lean; at a faint or a catch the arc's closer view has the camera and the
    // clip starts again after it.
    let event = state.arc.answer.closer_on();
    // (on the world's floor the clips play only where the faces are read to fit them: a made place out of doors)
    let barred = battle_strip::in_world() && state.outdoor.is_none();
    let clip = if barred || !director.player.battle_camera {
        None
    } else {
        let spot = state.outdoor.is_some();
        let StageState { wait, wait_clips, wait_ok, .. } = &mut *state;
        wait.spot = spot;
        // (and only while the battle waits: its clock stands while a turn is told)
        let may = director.player.waiting_views_play() && !side_down(&director.player.gone, layout.count(), screen.battle.safari.is_some());
        // (home first, then the clips in turn; under a question their clocks stand)
        let dt = if question_stands(&screen) { 0. } else { dt };
        state.at_home = if may && !event { state.at_home + dt } else { 0. };
        let turn = layout.double || state.at_home >= HOME_FIRST_SECS;
        let StageState { wait, wait_clips, wait_ok, .. } = &mut *state;
        wait.beside(event, wait_clips, wait_ok, if running && may && turn { dt } else { 0. }).filter(|_| may && turn)
    };
    // A send-out, and a legendary's arrival, have Let's Go's own camera: it cuts there, told from the Pokemon it is about.
    let legend_from = legend_begins(&mut state.legend_from, time.elapsed_secs(), director.player.over_field);
    let (outdoor, row) = (state.outdoor.as_ref(), frame);
    let own = (!barred && director.player.battle_camera).then(|| {
        let by = |b: usize, height: f32| battle_waiting::Battler { at: (layout.battler(b) - STAGE).to_array(), yaw: if b % 2 == 0 { std::f32::consts::PI } else { 0. }, height, own: b % 2 == 0, trainer: false, stands: true };
        // One of Let's Go's clips about Pokemon `b`, at its frame `n`: out of doors only where the whole of it sees him.
        let held = |track: &battle_waiting::Clip, b: usize, n: f32, until: usize| {
            let one = by(b, heights.get(b).copied().unwrap_or(1.));
            let mut played = battle_waiting::carry(track, &one);
            if let Some(o) = outdoor {
                // (that side's trainer, where the side has one in the picture: RED, or the foe's person of a trainer's battle)
                let person = director.player.person_of(b);
                let with = (b % 2 == 0 || screen.trainer_graphics.is_some()).then(|| (battle_waiting::Battler { at: (layout.person(person) - STAGE).to_array(), yaw: 0., height: trainer_height(heads.0[person]), own: b % 2 == 0, trainer: true, stands: true }, until));
                let (as_here, may) = o.clip(row, &played, &[one], &[], with);
                if !may {
                    return None;
                }
                played = as_here;
            }
            Some(battle_waiting::at(&played, n))
        };
        let shown = |name: &str, b: usize, frame: &dyn Fn(&battle_waiting::Clip) -> f32, until: &dyn Fn(&battle_waiting::Clip) -> usize| {
            let track = stages.views.iter().find(|c| c.name == name)?;
            let n = frame(track);
            (n < track.position.len() as f32).then(|| held(track, b, n, until(track))).flatten()
        };
        if let Some((b, track, n)) = director.player.light_view() {
            // A move's own camera passes the player's Pokemon on its right in Let's Go, where its file's runs on the left: mirrored
            // for that side. The foe's side is not seen; unmirrored, it passes on the same side of the arena (a reading).
            if director.player.moves_view() && b % 2 == 0 {
                return held(&battle_waiting::mirrored(track), b, n, track.position.len());
            }
            return held(track, b, n, track.position.len());
        }
        if let Some((b, t, release, opens)) = director.player.coming_out() {
            return shown(battle_waiting::send_out_name(b, heights.get(b).copied().unwrap_or(1.)), b, &|c| battle_waiting::send_out_frame(c, t, release, opens), &|c| if c.appear > 0. { c.appear as usize } else { c.position.len() });
        }
        let arrives = screen.battle.is_wild && director.player.boxes[1].as_ref().is_some_and(|m| battle_waiting::legend(&m.species));
        arrives.then(|| shown("legend", 1, &|c| (time.elapsed_secs() - legend_from) * c.fps, &|_| 0)).flatten()
            .map(|p| battle_waiting::holds_head(p, (layout.battler(1) - STAGE).to_array(), heights.get(1).copied().unwrap_or(1.)))
    }).flatten();
    let light = director.player.light_view().is_some();
    let off_floor = |p| if battle_strip::in_world() { p } else { battle_waiting::off_the_floor(p, 8.) };
    // D-2023: a view that fails its moment is not shown, home is: a send-out's sees the thrower until the ball opens and the
    // Pokemon after, a legendary's the legendary, and none has one who stands by across its subject.
    let moves_view = director.player.moves_view() && own.is_some();
    let (clip, refused) = light_shot(light, own.map(off_floor), clip.map(off_floor), |p| {
        // (a move's own camera file is the move's: it plays as the file has it, a person across the user's place or not; a reading)
        let Some((near, far, red, by)) = stood.as_ref().filter(|_| !moves_view) else { return true };
        // (a ball's light is told from the Pokemon it is about, standing or not)
        let thrown = director.player.coming_out().map(|(b, t, _, opens)| match t < opens {
            true => Some(seen_body(layout.person(director.player.person_of(b)), PERSON_RADIUS, trainer_height(heads.0[director.player.person_of(b)]))),
            false => if b == 0 { *near } else { *far },
        });
        let lit = director.player.light_view().map(|(b, ..)| seen_body(layout.battler(b), half_width(heights[b]), heights[b]));
        let subjects: Vec<battle_seen::Body> = match lit.map(Some).or(thrown) {
            Some(subject) => subject.into_iter().collect(),
            None => far.iter().copied().collect(),
        };
        let others: Vec<battle_seen::Body> = by.iter().copied().chain([*red].into_iter().filter(|r| !subjects.contains(r))).collect();
        let view = clip_view(*p);
        if thrown.is_some() || own.is_some() {
            return battle_seen::may_show(view, battle_seen::Must::Whole, &subjects, &others, home_safe());
        }
        battle_seen::waiting_may_show(view, director.player.in_opening(), *near, *far, Some(*red), by, home_safe())
    });
    LIGHT_REFUSED.store(refused, std::sync::atomic::Ordering::Relaxed);
    if let Some(p) = clip {
        eye = STAGE + Vec3::from(p.eye);
        look = eye + Vec3::from(p.forward) * 8.;
        // (no side view, arc path or shot over a move's own camera)
        if moves_view {
            (state.side_k, state.path.move_k, big.0) = (0., 0., 0.);
            *camera.0 = Transform::from_translation(world(over_lawn(eye, BATTLE_NEAR, battle_strip::in_world()))).looking_at(world(look), Vec3::Y);
            *camera.1 = Projection::Perspective(PerspectiveProjection { fov: p.fov, near: BATTLE_NEAR, far: 600., ..default() });
            return;
        }
    }
    let main = (eye, look);
    // BC-20: the pose a look is sized from is the wide view's place when the look began (no look: the place now).
    let serial = director.player.look.as_ref().map(|l| l.serial);
    if serial.is_none() || serial != state.ref_serial {
        state.ref_eye = world(main.0);
        state.ref_look = world(main.1);
        state.ref_serial = serial;
    }
    // The three views (WS-4): the main one, the attacker's side while its clip plays, and back for the hit. The camera
    // moves only as the director's events change the view, and eases there.
    let (want_side, side) = match director.player.view {
        // The reel's battle takes (--battle-keep-wide) stay in the wide view: the side view from behind the attacker shows RED's back.
        Some(super::battle_director::View::Side(s)) => (if keep_wide { 0. } else { 1. }, s),
        _ => (0., state.side),
    };
    // The side view looks from behind the attacker towards what it aims at: the look's own target while one plays, else the foe
    // facing it (FireRed's `opposite`); kept while the camera eases back.
    if want_side > 0. {
        let aimed = director.player.look.as_ref().filter(|l| l.side == side && !l.at_self && l.target != side && l.target < layout.count()).map(|l| l.target);
        state.side_target = aimed.unwrap_or(side ^ 1);
    }
    // (those an ease must keep: the Pokemon that are out, where they stand)
    let out: Vec<(Vec3, f32)> = (0..layout.count()).filter(|b| !director.player.gone[*b]).map(|b| (real.battler(b), heights[b])).collect();
    state.side = side.min(layout.count() - 1);
    let (side, target) = (state.side, state.side_target.min(layout.count() - 1));
    let rate = 1. - (-time.delta_secs() * 7.).exp();
    state.side_k += (want_side - state.side_k) * rate;
    if state.side_k > 0.001 {
        // (In a double the others stand in its way: the partner, the foes, the people; each by its own height and reach.)
        let reach = |b: usize| {
            let key = director.player.kind_on(b, director.directing(), &screen.battle);
            catalog.turn_envelope(&key).map(|e| e.0)
        };
        let (side_eye, side_look) = if layout.double {
            let mut others: Vec<Body> = (0..layout.count()).filter(|b| *b != side && !director.player.gone[*b]).map(|b| Body::new(layout.battler(b), heights[b], reach(b))).collect();
            let people = if layout.pair { 3 } else { 2 };
            others.extend((0..people).map(|i| Body::new(layout.person(i), trainer_height(heads.0[i]), Some(PERSON_RADIUS))));
            side_view(Body::new(layout.battler(side), heights[side], reach(side)), layout.battler(target), &others, cards.as_ref())
        } else {
            close_view(layout.battler(side), layout.battler(target), heights[side])
        };
        let (side_eye, side_look) = match state.outdoor.as_mut() {
            Some(o) => o.view(frame, (side_eye, side_look), FOV_Y_DEGREES, &[(real.battler(side), heights[side]), (real.battler(target), heights[target])], &[], &[]).unwrap_or(main),
            None => (side_eye, side_look),
        };
        let (from, k) = ((eye, look), state.side_k);
        let blend = |k: f32| (from.0.lerp(side_eye, k), from.1.lerp(side_look, k));
        (eye, look) = match state.outdoor.as_mut() {
            Some(o) => o.eased(frame, k, &out, &blend),
            None => blend(k),
        };
    }
    // BC-9 to BC-16: the path of the look playing, one continuous move picked by the kind of move, no cuts: a Contact move runs in with its
    // user, a Travel shot is followed, a Target move leans in, a Self move turns slowly round its user, a Field move rises and draws
    // back (a Stream's is the arc itself, run faster, above). The two keys are made once, when the look begins, and fitted (BC-16).
    // BATTLE SCENES FULL and BATTLE CAMERA DYNAMIC only; the pictures keep the camera still (BC-7); the 69 big moves keep their own three shots (BC-17).
    {
        let playing = director.player.look.as_ref().filter(|l| firered_native_prototype::made_move::plays(&l.move_id, l.charging).is_none() && !holds && director.player.shot.is_none() && director.player.battle_scenes == firered_native_prototype::big_moments::Scenes::Full);
        if let Some(l) = playing {
            if state.path.serial != Some(l.serial) {
                state.path = PathState { serial: Some(l.serial), move_k: state.path.move_k, last: state.path.last, ..PathState::default() };
                let row = firered_native_prototype::move_looks::looks().row_for(&l.move_id, l.charging);
                if let Some(row) = row.filter(|_| l.side < layout.count() && l.target < layout.count()) {
                    state.path.class = battle_camera::class_of(&row.recipe, &row.body, &row.view, l.at_self || l.target == l.side);
                    state.path.hit = if row.length > 0 { row.hit as f32 / row.length as f32 } else { 0.5 };
                    state.path.fast = row.fast;
                    if let Some(class) = state.path.class {
                        let user = l.side;
                        let tgt = (if l.target == l.side { user ^ 1 } else { l.target }).min(layout.count() - 1);
                        let others: Vec<Body> = (0..layout.count()).filter(|b| *b != user && !director.player.gone[*b]).map(|b| Body::new(layout.battler(b), heights[b], None)).chain((0..people_n).map(|i| Body::new(layout.person(i), trainer_height(heads.0[i]), Some(PERSON_RADIUS)))).collect();
                        let hu = heights[user];
                        let side_pose = if layout.double {
                            side_view(Body::new(layout.battler(user), hu, None), layout.battler(tgt), &others, cards.as_ref())
                        } else {
                            close_view(layout.battler(user), layout.battler(tgt), hu)
                        };
                        let side_pose = match state.outdoor.as_mut() {
                            Some(o) => o.view(frame, side_pose, FOV_Y_DEGREES, &[(real.battler(user), hu), (real.battler(tgt), heights[tgt])], &[], &[]).unwrap_or(main),
                            None => side_pose,
                        };
                        let lung = {
                            let (mine, _) = super::move_look::body_offsets(&row, l.at_self, layout.battler(user), layout.battler(tgt), [heights[user], heights[tgt]], state.path.hit);
                            Vec3::new(mine.x, 0., mine.z).length()
                        };
                        let who = PathWho { user, target: tgt, lunge: lung };
                        state.path.keys = path_keys(class, layout, &heights, who, main, side_pose, &others, cards.as_ref());
                        // Out of doors the key the blow is seen from passes the sight test as the waiting shots do.
                        let keys = state.path.keys;
                        if let (Some(o), false) = (state.outdoor.as_mut(), class == battle_camera::Class::SelfView) {
                            let both = [(real.battler(user), hu), (real.battler(tgt), heights[tgt])];
                            let tried = keys.map(|key| o.view(frame, key, FOV_Y_DEGREES, &both, &[], &[]).unwrap_or(main));
                            state.path.keys = tried;
                        }
                    }
                }
            }
        }
        let want = f32::from(playing.is_some() && state.path.class.is_some() && state.path.serial == playing.map(|l| l.serial));
        let rate = 1. - (-time.delta_secs() * PATH_EASE).exp();
        state.path.move_k += (want - state.path.move_k) * rate;
        if let (Some(l), Some(class)) = (playing, state.path.class) {
            if state.path.move_k > 0.001 && state.path.serial == Some(l.serial) {
                let w = match battle_camera::weight(class, l.t.max(0.), l.hit_secs, l.length) {
                    Some(w) => w,
                    None => super::move_look::lunge_k((l.t / l.length.max(0.05)).clamp(0., 1.), state.path.hit, state.path.fast),
                };
                let (k0, k1) = (state.path.keys[0], state.path.keys[1]);
                let (pe, pl) = (k0.0.lerp(k1.0, w), k0.1.lerp(k1.1, w));
                if pe.is_finite() && pl.is_finite() {
                    state.path.last = Some((pe, pl));
                }
            }
        }
        // The look may be over (or cut) while the camera is still on the path: it eases out of the last pose it was given.
        if let (true, Some((pe, pl))) = (state.path.move_k > 0.001, state.path.last) {
            let m = state.path.move_k;
            let k = m * m * m * (m * (m * 6. - 15.) + 10.);
            let from = (eye, look);
            let blend = |k: f32| swung_v(from.0, from.1, pe, pl, k, layout.aim());
            (eye, look) = match state.outdoor.as_mut() {
                Some(o) => o.eased(frame, k, &out, &blend),
                None => blend(k),
            };
        }
    }
    // THE HIDDEN TARGET RULE: a move on the other side is seen past its user. The camera's paths are still in pictures and with a small
    // lean, so this is its own step: found once when the look begins, eased in over half a second and out when it ends.
    {
        let playing = director.player.look.as_ref().filter(|l| layout.double && firered_native_prototype::made_move::plays(&l.move_id, l.charging).is_none() && director.player.battle_camera && director.player.shot.is_none() && !l.at_self && l.side < layout.count() && l.target < layout.count() && l.target != l.side);
        if let Some(l) = playing {
            if state.clear.0 != Some(l.serial) {
                let body = |b: usize| Body::new(layout.battler(b), heights[b], None);
                let red = Body::new(layout.person(0), trainer_height(heads.0[0]), Some(PERSON_RADIUS));
                let (user, target) = (body(l.side), body(l.target));
                let keep = [(user.feet, user.height), (target.feet, target.height), (red.feet, red.height)];
                let others = (0..layout.count()).filter(|b| *b != l.side && *b != l.target && !director.player.gone[*b]).map(&body);
                let others = others.chain((1..people_n).filter(|i| heads.0[*i].is_some()).map(|i| Body::new(layout.person(i), trainer_height(heads.0[i]), Some(PERSON_RADIUS))));
                let blockers = move_blockers(user, red, others, battle_strip::in_world());
                let found = past_the_user(eye, look, &blockers, target, &keep, cards.as_ref());
                let found = match state.outdoor.as_mut() {
                    Some(o) => o.view(frame, found, FOV_Y_DEGREES, &[(real.battler(l.side), user.height), (real.battler(l.target), target.height)], &[], &[]).unwrap_or((layout.eye(), layout.aim())),
                    None => found,
                };
                state.clear = (Some(l.serial), (found != (eye, look)).then_some(found));
            }
        }
        let want = playing.is_some() && state.clear.1.is_some();
        let step = time.delta_secs() / 0.5;
        state.clear_k = (state.clear_k + if want { step } else { -step }).clamp(0., 1.);
        if let (true, Some((e, l))) = (state.clear_k > 0., state.clear.1) {
            let (from, k) = ((eye, look), state.clear_k);
            let blend = |k: f32| swung_v(from.0, from.1, e, l, smoothstep_k(k), layout.aim());
            (eye, look) = match state.outdoor.as_mut() {
                Some(o) => o.eased(frame, k, &out, &blend),
                None => blend(k),
            };
        }
    }
    // MO-20, MO-28 (step O2): a big move's three shots (close and low on the user, wide, the target) or a moment's one, blended by the
    // director's weights, eased in and out so the camera is back on the battle's own view when the look ends or is cut. Only the view
    // changes (MO-34): the clock and the draw cost nothing.
    {
        let want = f32::from(director.player.shot.is_some());
        let dt = time.delta_secs().min(0.1);
        big.0 += (want - big.0).clamp(-dt / 0.25, dt / 0.25);
        if let Some(shot) = director.player.shot.as_ref() {
            use firered_native_prototype::big_moments::Pick;
            let (s, t) = (shot.side.min(layout.count() - 1), shot.target.min(layout.count() - 1));
            let (mut e_sum, mut l_sum) = (Vec3::ZERO, Vec3::ZERO);
            let cut = |pick: Pick| match pick {
                Pick::Wide => main,
                Pick::Side => close_view(layout.battler(s), layout.battler(t), heights[s]),
                Pick::UserFront => front_view(layout.battler(s), layout.battler(t), heights[s]),
                Pick::TargetFront => front_view(layout.battler(t), layout.battler(s), heights[t]),
            };
            // Each cut as it will be drawn, drawn back and raised already: out of doors that eye is the one tested (`big_cut`).
            let cuts: Vec<(Vec3, Vec3)> = shot.mods.iter().map(|m| {
                let who = if matches!(m.pick, Pick::TargetFront) { t } else { s };
                let asked = if matches!(m.pick, Pick::Wide) { main } else { cut(m.pick) };
                let subject = Stand { feet: real.battler(who), height: heights[who], radius: half_width(heights[who]) };
                let pull = (m.back * shot.amount, m.up * shot.amount, m.tilt * shot.amount);
                big_cut(state.outdoor.as_ref(), frame, asked, pull, heights[s], subject, real.battler(s).lerp(real.battler(t), 0.5), main)
            }).collect();
            for (w, at) in shot.weights.into_iter().zip(cuts) {
                if w < 1e-4 {
                    continue;
                }
                let (e, l) = at;
                e_sum += e * w;
                l_sum += l * w;
            }
            // The Mega scene's quarter circle: the eye turns round what it looks at.
            // BC-17: each shot also turns 4 degrees about what it looks at over the look, so no shot is dead still (STATIC: none).
            let slow = if holds { 0. } else { 4_f32.to_radians() * director.player.look.as_ref().map_or(0., |l| (l.t / l.length.max(0.05)).clamp(0., 1.)) };
            let swing = shot.swing + slow;
            if swing != 0. {
                e_sum = l_sum + Quat::from_rotation_y(swing) * (e_sum - l_sum);
            }
            if e_sum.is_finite() && l_sum.is_finite() {
                big.1 = e_sum;
                big.2 = l_sum;
            }
        }
        // The last shot is blended in by how far the camera has eased to it; once the shots are over it eases back to the battle's own view.
        if big.0 > 0.001 {
            let k = big.0 * big.0 * (3. - 2. * big.0);
            let (from, to) = ((eye, look), (big.1, big.2));
            let blend = |k: f32| (from.0.lerp(to.0, k), from.1.lerp(to.1, k));
            (eye, look) = match state.outdoor.as_mut() {
                Some(o) => o.eased(frame, k, &out, &blend),
                None => blend(k),
            };
        }
    }
    if let Some(super::battle_director::View::Front(b)) = director.player.view {
        let b = b.min(layout.count() - 1);
        (eye, look) = front_view(layout.battler(b), layout.battler(b ^ 1), heights[b]);
        if let Some(o) = state.outdoor.as_mut() {
            (eye, look) = o.view(frame, (eye, look), FOV_Y_DEGREES, &[(real.battler(b), heights[b])], &[], &[]).unwrap_or(main);
        }
        // (The Pokemon is framed high, above the command bar.)
        look.y -= 0.4 * heights[b].max(0.2);
    }
    // A short shake when a hit is shown (the old idle sway is gone: the arc is the idle motion, BC-6).
    let since = time.elapsed_secs() - state.shake;
    // BC-22: the shakes are along the camera's own right, up and back, whatever way the view has turned (at home these are the stage's
    // X, Y and Z, as before).
    let forward = (look - eye).normalize_or_zero();
    let right = forward.cross(Vec3::Y).normalize_or_zero();
    let up = right.cross(forward);
    if since < 0.35 {
        let a = (0.35 - since) * 0.18;
        eye += right * ((since * 90.).sin() * a) + up * ((since * 70.).cos() * a);
    }
    if !(eye.is_finite() && look.is_finite()) {
        return;
    }
    // FireRed's whole-screen shakes (the screen tasks that shake every sprite), nothing else.
    let shake = director.player.screen_fx.camera;
    eye += right * shake[0] + up * shake[1] - forward * shake[2];
    // Last of all, whatever view it is: the eye stands in nobody's drawn body.
    let keep = to_keep(eye, look, &mons);
    // (in a single battle only a move's own shot is moved: home and the clips are clear by the rule)
    let mut shot = state.side_k > 0.001 || state.path.move_k > 0.001 || big.0 > 0.001 || front_now(director.player.view);
    let (mut eye, mut look) = if state.outdoor.is_some() || (!layout.double && !shot) { (eye, look) } else { kept_held(&mut state.kept, time.delta_secs(), eye, look, &drawn, &keep, kept_cards.as_ref()) };
    // And a shot that keeps none of those who stand gives way to home.
    if let (Some((near, far, _, by)), Some(still), true) = (stood.as_ref(), home, shot) {
        let fov = battle_waiting::lens(clip.map(|p| p.fov), FOV_Y_DEGREES.to_radians(), 1.);
        let view = battle_seen::View { eye: eye.to_array(), forward: (look - eye).normalize_or_zero().to_array(), fov };
        let stand: Vec<battle_seen::Body> = near.iter().chain(far).copied().collect();
        if !battle_seen::may_show(view, battle_seen::Must::One, &stand, by, home_safe()) {
            ((eye, look), shot) = (still, false);
        }
    }
    // BC-28: `--battle-camera-log <file>` writes one line a frame for the checker (hidden runs).
    let sink = log.get_or_insert_with(|| {
        let args: Vec<String> = std::env::args().collect();
        args.iter().position(|a| a == "--battle-camera-log").and_then(|i| args.get(i + 1)).and_then(|f| std::fs::File::create(f).ok()).map(std::io::BufWriter::new)
    });
    if let Some(out) = sink.as_mut() {
        use std::io::Write;
        let boxes: Vec<String> = subjects
            .iter()
            .map(|(feet, h)| match (screen_span(eye, look, *feet, *h), screen_across(eye, look, *feet, *h)) {
                (Some((top, bottom)), Some((x0, x1))) => format!("{top:.3},{bottom:.3},{x0:.3},{x1:.3}"),
                _ => "none".to_string(),
            })
            .collect();
        let l = director.player.look.as_ref();
        let _ = writeln!(
            out,
            "t {:.3} eye {:.3},{:.3},{:.3} look {:.3},{:.3},{:.3} view {:?} look_id {} class {:?} side_k {:.3} move_k {:.3} big {:.3} arc {:.2} boxes {}",
            time.elapsed_secs(),
            eye.x - STAGE.x, eye.y, eye.z - STAGE.z,
            look.x - STAGE.x, look.y, look.z - STAGE.z,
            director.player.view,
            l.map_or("-", |l| l.move_id.as_str()),
            state.path.class,
            state.side_k,
            state.path.move_k,
            big.0,
            degrees,
            boxes.join(" ")
        );
        let _ = out.flush();
    }
    // Until the ball opens a send-out's picture holds the one who threw it: a throw's camera that comes to lie on bare ground
    // (BUG-5e1a7bb6, at a small Pokemon's) gives way to the wide view. (A single battle's is asked above.)
    if let Some((b, t, _, opens)) = director.player.coming_out().filter(|_| layout.double) {
        let person = director.player.person_of(b);
        if t < opens && !holds_body(eye, look, layout.person(person), trainer_height(heads.0[person])) {
            (eye, look) = (layout.eye(), layout.aim());
        }
    }
    *camera.0 = Transform::from_translation(world(over_lawn(eye, BATTLE_NEAR, battle_strip::in_world()))).looking_at(world(look), Vec3::Y);
    let front = matches!(director.player.view, Some(super::battle_director::View::Front(_)));
    let away = if front { 1. } else if shot { state.side_k.max(state.path.move_k).max(big.0) } else { 0. };
    let own_lens = home_lens.unwrap_or(FOV_Y_DEGREES.to_radians());
    let fov = drawn_lens(clip.map(|p| p.fov), own_lens, away, shot);
    *camera.1 = Projection::Perspective(PerspectiveProjection { fov, near: BATTLE_NEAR, far: 600., ..default() });
}

/// Settles where the battle stands (BS-1, BS-2) at its first frame and keeps the frame in use up to date every frame: outdoors the
/// strip of the world the finder lays the row on (`world_frame`); anywhere else, and during the versus shot (which stands in a set of
/// its own, `backdrop`), the far stage. Runs before everything that places a Pokemon, a person or the camera.
#[allow(clippy::too_many_arguments)]
pub(super) fn sync(
    p: Res<Preferences>,
    stages: Res<Stages>,
    screen: Res<battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
    s: Res<Simulation>,
    scenery: Res<models::Scenery>,
    field: Res<field_screen::Field>,
    mut state: ResMut<StageState>,
    zone_solid: Option<Res<super::zone_scene::ZoneSolid>>,
    zones: Option<Res<super::zone_scene::ZoneScenes>>,
    catalog: Res<models::Catalog>,
    session: Option<Res<super::persistence::Session>>,
    mut sea: Option<ResMut<models::SeaStage>>,
) {
    if !screen.active || !enabled(&p, &stages) {
        if state.decided || state.world.is_some() {
            state.decided = false;
            state.world = None;
            state.outdoor = None;
        }
        battle_strip::set(None);
        battle_strip::set_world_battle(false);
        if let Some(sea) = sea.as_mut().filter(|sea| sea.0.is_some()) {
            sea.0 = None;
        }
        return;
    }
    if !state.decided {
        state.decided = true;
        *MADE_GROUND.write().unwrap_or_else(std::sync::PoisonError::into_inner) = s.world.maps.iter().find(|m| m.id == s.game.map)
            .map(|m| zone_solid.as_ref().map_or_else(Default::default, |z| tall_cells(m, &z.beside)));
        let mut sight = None;
        state.world = world_frame(&p, &s, &scenery, &screen, &field, zones.as_ref().and_then(|z| z.0.as_ref()).map(|(folder, _)| folder.as_path()), &catalog, &mut sight);
        state.outdoor = sight.zip(state.world).map(|((sight, cleared, tall, watching), frame)| {
            let real = Layout { double: screen.battle.double, pair: screen.second_person(), frame };
            let watching = with_foes(watching, real, screen.trainer_graphics.is_some());
            Outdoor { tall, watching, eases: HashMap::new(), sight, floor: frame.origin.y, seen: HashMap::new(), cleared }
        });
        let surface = state.world.and(sea_level());
        if let Some(sea) = sea.as_mut() {
            let map = s.world.maps.iter().find(|m| m.id == s.game.map);
            sea.0 = surface.zip(session.as_ref()).zip(state.world).zip(map).map(|(((surface, session), frame), map)| {
                // Each stands by the cell under it: in the water as its kind does there, on land on its feet.
                let wet = |b: usize| {
                    let (x, z) = cell_under(frame, battle_strip::aside(b), screen.battle.double, b);
                    map.water(firered_native_prototype::Cell(x, z))
                };
                sea_row(surface, &session.data, &catalog, &screen, &wet)
            });
        }
        battle_strip::set_lifts(state.world.map_or([0.; 8], |frame| place_lifts(&p, &s, &scenery, &screen, frame)));
        battle_strip::set_back_room(state.world.map_or(f32::MAX, |frame| back_room_for(&s, &p, &scenery, &screen, frame)));
        battle_strip::set_arc_room(state.world.map_or(0., |frame| match state.outdoor.as_ref() {
            // Out of doors on a made place the faces say how far the arc goes: every sample sees all who stand there.
            Some(o) => outdoor_arc(o, &screen, frame),
            None => arc_room_for(&s, &p, &scenery, &screen, frame),
        }));
        if camera_measure::on() {
            if let Some(map) = s.world.maps.iter().find(|m| m.id == s.game.map) {
                state.measure.place = format!("map {} cell ({:.0},{:.0}) {}", map.id, s.displayed.x, s.displayed.z, camera_measure::kind_of(map));
            }
        }
    }
    // The row is laid on the world once the opening's transition has covered the screen: before it the field shows, RED where he stands, so
    // nothing of him can be seen to move.
    let versus = director.player.view == Some(super::battle_director::View::Versus);
    let covered = director.covered();
    battle_strip::set(state.world.filter(|_| !versus && covered));
    battle_strip::set_world_battle(state.world.is_some() && covered);
}

/// What a battle on the water says of its stage (battles at sea): the face's level and each battler's kind and measures.
fn sea_row(surface: f32, data: &firered_native_prototype::core::Data, catalog: &models::Catalog, screen: &battle_screen::Screen, wet: &dyn Fn(usize) -> bool) -> models::SeaRow {
    use firered_native_prototype::battle_sea;
    /// FireRed's LEVITATE and the machine number of HM03 (SURF).
    const LEVITATE: u8 = 26;
    const SURF_MACHINE: usize = 52;
    let mut battlers = [None; 4];
    for (slot, mon) in screen.battle.mons.iter().take(4).enumerate().filter(|(slot, _)| wet(*slot)) {
        let key = mon.kind_key();
        let id = data.ids.get(&format!("SPECIES_{}", key.to_uppercase())).copied();
        let walk = catalog.walk_low(&key);
        let kind = battle_sea::Kind {
            types: mon.types,
            levitates: mon.ability == LEVITATE,
            learns_surf: id.is_some_and(|id| data.can_learn_tmhm(id, SURF_MACHINE)),
            float_m: catalog.float_height(&key),
            field_low_m: catalog.field_idle(&key).unwrap_or(0.),
            walk_low_m: walk.unwrap_or(0.),
            measured: walk.is_some(),
        };
        let rider = id.and_then(|id| data.species.get(&id)).is_some_and(|s| catalog.water_mount(s.dex).is_some());
        battlers[slot] = Some(models::SeaBattler { kind, height_m: catalog.height(&key), turn_radius_m: catalog.turn_envelope(&key).map(|t| t.0), rider });
    }
    // (RED on a raft of his own, his carrier fighting, is step 5)
    models::SeaRow { surface, bed: None, battlers, red_raft: false }
}

/// How far the idle arc may go on the ground this battle stands on (BC-8, `battle_strip::arc_room_of`): tested with the finder's own ground, at
/// every sample of the arc, in the world's own coordinates.
fn arc_room_for(s: &Simulation, p: &Preferences, scenery: &models::Scenery, screen: &battle_screen::Screen, frame: Frame) -> f32 {
    let Some(map) = s.world.maps.iter().find(|m| m.id == s.game.map) else { return 0. };
    let layout = Layout { double: screen.battle.double, pair: screen.second_person(), frame: Frame::STAGE };
    let range = arc_range(layout);
    let eye_at = |degrees: f32| frame.from_stage(arc_eye(layout, degrees, range));
    strip_ground(map, p.letsgo_scenery, scenery, |g| battle_strip::arc_room_of(&eye_at, frame.from_stage(layout.aim()), range, g))
}

/// `arc_room_for` on the real faces (D-1815): the last sample of the idle arc, from home on, that sees the Pokemon and the people.
fn outdoor_arc(o: &Outdoor, screen: &battle_screen::Screen, frame: Frame) -> f32 {
    let local = Layout { double: screen.battle.double, pair: screen.second_person(), frame: Frame::STAGE };
    let real = Layout { frame, ..local };
    let places: Vec<(Vec3, Vec3, f32)> = (0..local.count())
        .map(|b| (local.battler(b), real.battler(b), o.tall[b % 2]))
        .chain([(local.person(0), real.person(0), red_height())])
        .chain(screen.trainer_graphics.is_some().then(|| (local.person(1), real.person(1), FOE_PERSON_HEIGHT)))
        .collect();
    let shown: Vec<Stand> = places.iter().map(|&(_, feet, height)| Stand { feet, height, radius: half_width(height) }).collect();
    let bodies: Vec<Stand> = shown.iter().copied().chain(bystanders(&o.watching, &shown)).collect();
    let subjects: Vec<(Vec3, f32)> = places.iter().map(|&(at, _, height)| (at, height)).collect();
    let cards = local.double.then(|| card_columns_for(window_size().0, window_size().1));
    let range = arc_range(local);
    // (asked of the eye as it will be drawn: the wide view's own table of distances, made with the arc's whole range open; the
    // caller sets the room to what this answers)
    battle_strip::set_arc_room(range);
    let people: Vec<Body> = places.iter().skip(local.count()).map(|&(at, _, height)| Body::new(at, height, Some(PERSON_RADIUS))).collect();
    let table = arc_table(local, &subjects[..local.count()], &people, cards.as_ref());
    let view = |degrees: f32| {
        let along = degrees - table.near;
        let (eye, look) = if (0. ..=table.far).contains(&along) {
            arc_view(&table, local, along, 0., &subjects[..local.count()])
        } else {
            main_view(arc_eye(local, degrees, range), local.aim(), &subjects, cards.as_ref())
        };
        Sighted { eye: frame.from_stage(eye), look: frame.from_stage(look), lens: local.lens() }
    };
    // (the arc is one shot: each step is asked with the step it comes from, so no face stands between them either)
    battle_camera::far_end(range, |degrees| {
        let frames = [view((degrees - battle_camera::ARC_STEP).max(0.)), view(degrees)];
        o.sight.shot(&frames, &shown, &bodies, o.floor)
    })
}

/// The free ground behind the foe's battlers (the least of them).
fn back_room_for(s: &Simulation, p: &Preferences, scenery: &models::Scenery, screen: &battle_screen::Screen, frame: Frame) -> f32 {
    let Some(map) = s.world.maps.iter().find(|m| m.id == s.game.map) else { return f32::MAX };
    let foes: &[Vec3] = if screen.battle.double { &[DOUBLE_SPOTS[1], DOUBLE_SPOTS[3]] } else { &[SINGLE_SPOTS[1]] };
    strip_ground(map, p.letsgo_scenery, scenery, |g| foes.iter().map(|&at| battle_strip::free_behind(frame, at, g)).fold(f32::MAX, f32::min))
}

/// How far the ground under each place of the strip lies above the frame's origin (battlers 0 to 3, people 0 to 3), within a metre
/// either way: every Pokemon and person stands on the ground under it, not on the origin's level.
fn place_lifts(p: &Preferences, s: &Simulation, scenery: &models::Scenery, screen: &battle_screen::Screen, frame: Frame) -> [f32; 8] {
    let layout = Layout { double: screen.battle.double, pair: screen.second_person(), frame };
    let map = s.world.maps.iter().find(|m| m.id == s.game.map);
    let on = |place: usize, local: Vec3| {
        let w = frame.world(local + Vec3::X * battle_strip::aside(place));
        let wet = map.is_some_and(|m| m.water(firered_native_prototype::Cell(w.x.round() as i32, w.z.round() as i32)));
        let under = sea_level().filter(|_| wet).unwrap_or_else(|| scenery.ground(p.letsgo_scenery, &s.game.map, w.x, w.z));
        (under - frame.origin.y).clamp(-1., 1.)
    };
    let mut lifts = [0.; 8];
    for b in 0..layout.count() {
        lifts[b] = on(b, if layout.double { DOUBLE_SPOTS[b] } else { SINGLE_SPOTS[b] });
    }
    for i in 0..if layout.double { 3 } else { 2 } {
        lifts[4 + i] = on(4 + i, match (layout.double, i) {
            (false, i) => SINGLE_PEOPLE[i.min(1)],
            (true, 1) if !layout.pair => DOUBLE_LONE_PERSON,
            (true, i) => DOUBLE_PEOPLE[i],
        });
    }
    lifts
}

/// The strip of the world a battle at the player's place stands on (BS-2): the frame that lays the row on the ground RED stands on, turned
/// to the nearest way (from the one the foe's person stands in, or the way RED faces) whose whole length is walkable, level and clear of
/// solid scenery; None when the place is not outdoors or no turn fits (the far stage then, BS-3).
pub(super) fn world_frame(p: &Preferences, s: &Simulation, scenery: &models::Scenery, screen: &battle_screen::Screen, field: &field_screen::Field, zones: Option<&std::path::Path>, catalog: &models::Catalog, faces: &mut Option<(Sight, Vec<Vec3>, [f32; 2], Vec<Vec3>)>) -> Option<Frame> {
    use firered_native_prototype::Cell;
    battle_strip::set_home(None);
    battle_strip::set_aside([0.; 8]);
    if screen.demo.is_some() || screen.film.is_some() {
        return None;
    }
    // Every map: a cave, a tower or a hideout stands the battle on its own floor between its own walls, as a route does (a place with no
    // room for the row gets the far set of its own kind, `far_set`, never the outdoor one).
    let map = s.world.maps.iter().find(|m| m.id == s.game.map)?;
    // Step 7: a battle fished from the bank stands across the shore (out of doors only, as every battle on the field).
    let surfing = s.game.surf.is_some();
    let shore = !surfing && screen.battle.catch_context.on_water && !map.heights.is_empty();
    *SEA_LEVEL.write().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    if !on_the_field(map) {
        return None;
    }
    let red = s.displayed;
    // The way the row runs: towards the foe's person where the map has one, else the way RED faces.
    let facing = if s.free_active && !s.game.script_locked { Vec2::new(s.free.yaw.sin(), s.free.yaw.cos()) } else { Vec2::new(s.game.facing.0 as f32, s.game.facing.1 as f32) };
    let person = (screen.trainer_graphics.is_some() && field.selected_person() != 0).then(|| field.actors.displayed(field.selected_person())).flatten();
    let way = person.map(|(at, _)| Vec2::new(at[0] - red.x, at[1] - red.z)).filter(|w| w.length() > 0.5).unwrap_or(facing);
    let double = screen.battle.double;
    // Out of doors on a made place (D-1815): the row stands where the home view sees it, on the real faces; nowhere: the arena.
    if !map.heights.is_empty() {
        let folder = zones?;
        let drawn = s.world.laid.as_deref().map_or_else(|| vec![(map.id.clone(), Cell::default())], |laid| laid.drawn(&map.id, Cell::default()));
        let beside = map.joined.iter().filter(|(id, _)| drawn.iter().all(|(z, _)| z != id)).cloned().collect::<Vec<_>>();
        let tall = |x: i32, z: i32| map.encounter_type(Cell(x, z)) == 1;
        let sight = sight_of(folder, &[drawn, beside].concat(), red, &tall);
        // At sea the row's floor is the water's face, and its cells the open water on RED's level.
        // (the water's level: under RED on his ride, else of the cell he fishes)
        let fished = s.game.position.offset(s.game.facing);
        let cast = if surfing { (red.x, red.z) } else { (fished.0 as f32, fished.1 as f32) };
        let surface = (surfing || shore).then(|| scenery.afloat(p.letsgo_scenery, &map.id, cast.0, cast.1).unwrap_or(red.y));
        let red = surface.filter(|_| surfing).map_or(red, |y| Vec3::new(red.x, y, red.z));
        let water = |x: i32, z: i32| map.water(Cell(x, z)) && (shore || map.elevation(Cell(x, z)) == s.game.elevation);
        let near = |at: Vec3, r: f32| sight.near(at, r);
        let walkable = |x: i32, z: i32| match surface {
            Some(y) => battle_strip::open_water(x, z, y, &water, &near) || (shore && map.terrain_walkable(Cell(x, z))),
            None => map.terrain_walkable(Cell(x, z)),
        };
        let ground = |x: f32, z: f32| {
            let on_water = surfing || shore && water(x.round() as i32, z.round() as i32);
            surface.filter(|_| on_water).unwrap_or_else(|| scenery.ground(p.letsgo_scenery, &map.id, x, z))
        };
        let mons = vec![0.7; if double { 4 } else { 2 }];
        // Step 5: a turn must hold the tallest either party can send, past those who stand by (never the foe himself).
        let parties = tallest(&screen.battle, |key| catalog.has(key).then(|| subject_height(catalog.height(key), catalog.float_height(key))));
        let talked = screen.trainer_graphics.is_some().then(|| field.selected_person());
        let watching: Vec<Vec3> = field.actors.shown()
            .filter(|a| Some(a.object.local_id) != talked && !screen.foe_people.contains(&a.object.local_id))
            .map(|a| Vec3::new(a.at.0 as f32, ground(a.at.0 as f32, a.at.1 as f32), a.at.1 as f32))
            .filter(|at| at.distance(red) > 0.5)
            .collect();
        let found = outdoor_row(red, way, double, person.is_some(), &mons, &parties, &watching, &sight, &walkable, &ground);
        // (what was hooked comes up in the water, or there is no row)
        let found = found.filter(|row| !shore || on_cell(row, double, 1, &water));
        *SEA_LEVEL.write().unwrap_or_else(std::sync::PoisonError::into_inner) = surface.filter(|_| found.is_some());
        eprintln!("[battle-strip] {} ({}): outdoor row {:?}", map.id, map.map_type, found);
        let cleared = found.as_ref().map_or_else(Vec::new, |row| sight.grass_on(&row.under));
        *faces = Some((sight, cleared, parties, watching));
        return found.map(|row| {
            battle_strip::set_home(Some(row.eye));
            battle_strip::set_aside(row.aside);
            row.frame
        });
    }
    // D-577: a room's battle stands where RED does, or centred in the room's largest free rectangle, or takes the indoor far set (never a squeezed or forced row).
    if map.indoor {
        let place = strip_ground(map, p.letsgo_scenery, scenery, |g| battle_strip::room_place(red, Layout::red_local(double), way, double, g, (map.width() as i32, map.height() as i32)));
        eprintln!("[battle-strip] {} ({}): room {:?}", map.id, map.map_type, place);
        return match place {
            battle_strip::RoomPlace::Fits(f) | battle_strip::RoomPlace::Recentred(f) => Some(f),
            battle_strip::RoomPlace::Far => None,
        };
    }
    let (frame, forced) = place_for(map, p.letsgo_scenery, scenery, red, way, double, person.map(|(at, _)| Vec2::new(at[0], at[1])));
    if forced && !takes_forced_row(map) {
        eprintln!("[battle-strip] {}: no row fits whole on the made floor: the arena", map.id);
        return None;
    }
    let found = Some(frame);
    eprintln!("[battle-strip] {} ({}): {}", map.id, map.map_type, if forced {
        format!("no row fits whole; the turn that breaks least is used: {}", strip_ground(map, p.letsgo_scenery, scenery, |g| battle_strip::refusal(red, Layout::red_local(double), way, double, g) + "; " + &standing_refusal_for(red, way, double, person.map(|(at, _)| Vec2::new(at[0], at[1])), g)))
    } else {
        "the row stands on the world".to_string()
    });
    found
}

/// The water's face a battle on the water (or across the shore) stands by: set when its row is chosen.
static SEA_LEVEL: std::sync::RwLock<Option<f32>> = std::sync::RwLock::new(None);
pub(super) fn sea_level() -> Option<f32> {
    *SEA_LEVEL.read().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The cell under battler `b`'s place in `row`.
fn cell_under(frame: Frame, aside: f32, double: bool, b: usize) -> (i32, i32) {
    let at = if double { DOUBLE_SPOTS[b] } else { SINGLE_SPOTS[b] };
    let w = frame.world(at + Vec3::X * aside);
    (w.x.round() as i32, w.z.round() as i32)
}
fn on_cell(row: &Row, double: bool, b: usize, water: &dyn Fn(i32, i32) -> bool) -> bool {
    let (x, z) = cell_under(row.frame, row.aside[b], double, b);
    water(x, z)
}

/// Step 3 of the outdoor camera (D-1815): the row about RED, who never moves: turned towards the foe (`way`), else 15 to 75 degrees
/// either side, then the same drawn closer together (0.85, 0.7). A turn is taken when every place is on walked ground no more than
/// 1 m off RED's level and the home view, searched from its own place (`battle_sight::search`), shows everyone whole and clear.
/// A place on a ledge's lip, on water or against a face first steps sideways, 0.5 then 1 m, either side. `mons` are the Pokemon's
/// heights. None: the arena.
pub(super) fn outdoor_row(red: Vec3, way: Vec2, double: bool, trainer: bool, mons: &[f32], tall: &[f32; 2], watching: &[Vec3], sight: &Sight, walkable: &dyn Fn(i32, i32) -> bool, ground: &dyn Fn(f32, f32) -> f32) -> Option<Row> {
    let wanted = Frame::yaw_towards(if way.length_squared() > 1e-6 { way.normalize() } else { Vec2::new(0., -1.) });
    let wide = if double { WIDE_DOUBLE } else { WIDE_SINGLE };
    let cards = double.then(|| card_columns_for(window_size().0, window_size().1));
    let spots: &[Vec3] = if double { &DOUBLE_SPOTS } else { &SINGLE_SPOTS };
    // (each one's place number, as the lifts count them: battlers 0 to 3, then RED 4 and the foe's person 5)
    let mut people = vec![(4, Layout::red_local(double), red_height())];
    if trainer {
        people.push((5, if double { DOUBLE_LONE_PERSON } else { SINGLE_PEOPLE[1] }, FOE_PERSON_HEIGHT));
    }
    for scale in [1., 0.85, 0.7] {
        for step in [0i32, 1, -1, 2, -2, 3, -3, 4, -4, 5, -5] {
            let frame = Frame::at_red_scaled(red, Layout::red_local(double), wanted + (step as f32 * 15.).to_radians(), scale);
            let mut aside = [0.; 8];
            // (RED stays on his own cell whatever it is; the others need walked ground level with his, no lip and no face by them)
            let mut stood = |place: usize, local: Vec3| {
                if place == 4 {
                    let w = frame.world(local);
                    return Some(Vec3::new(w.x, red.y, w.z));
                }
                [0., 0.5, -0.5, 1., -1.].into_iter().find_map(|step: f32| {
                    let moved = local + Vec3::X * step / scale;
                    let w = frame.world(moved);
                    let y = ground(w.x, w.z);
                    let level = |dx: f32, dz: f32| (ground(w.x + dx, w.z + dz) - y).abs() <= 0.3;
                    let good = walkable(w.x.round() as i32, w.z.round() as i32)
                        && (y - red.y).abs() <= 1.
                        && level(0.4, 0.) && level(-0.4, 0.) && level(0., 0.4) && level(0., -0.4)
                        && !sight.near(Vec3::new(w.x, y + 0.6, w.z), 0.5);
                    good.then(|| {
                        aside[place] = step / scale;
                        Vec3::new(w.x, y, w.z)
                    })
                })
            };
            let mons: Option<Vec<Stand>> = spots.iter().zip(mons).enumerate().map(|(b, (at, h))| stood(b, *at).map(|feet| Stand { feet, height: *h, radius: half_width(*h) })).collect();
            let people: Option<Vec<Stand>> = people.iter().map(|(place, at, h)| stood(*place, *at).map(|feet| Stand { feet, height: *h, radius: PERSON_RADIUS })).collect();
            let (Some(mons), Some(people)) = (mons, people) else { continue };
            let shown: Vec<Stand> = mons.into_iter().chain(people).collect();
            // (the same places with the tallest either side may send there, and those who stand by)
            let grown: Vec<Stand> = shown.iter().enumerate().map(|(i, one)| {
                let height = if i < spots.len() { one.height.max(tall[i % 2]) } else { one.height };
                Stand { height, radius: if i < spots.len() { half_width(height) } else { one.radius }, ..*one }
            }).collect();
            let bodies: Vec<Stand> = grown.iter().copied().chain(watching.iter().map(|&feet| onlooker(feet))).collect();
            let tallest: Vec<(Vec3, f32)> = grown.iter().map(|s| (s.feet, s.height)).collect();
            let subjects: Vec<(Vec3, f32)> = shown.iter().map(|s| (s.feet, s.height)).collect();
            let first = Sighted { eye: frame.world(wide.eye()), look: frame.world(wide.look), lens: wide.lens };
            // (nothing is ever taken away: a turn with no clear view is left, and no turn at all is the arena)
            let found = sight_search(first, |v| {
                // (the main view backs away as far as they all need: what is asked is what will be shown)
                let (eye, look) = main_view(v.eye, v.look, &subjects, cards.as_ref());
                if !(sight.clear(Sighted { eye, look, lens: v.lens }, &shown, &shown, ground(eye.x, eye.z)) && fits(eye, look, &subjects, cards.as_ref())) {
                    return false;
                }
                // (and the view as it will stand once the tallest are out: nothing hidden, or the turn is left)
                let (eye, look) = main_view(v.eye, v.look, &tallest, cards.as_ref());
                sight.shot(&[Sighted { eye, look, lens: v.lens }], &grown, &bodies, ground(eye.x, eye.z))
            });
            if let Some(v) = found {
                let back = Quat::from_rotation_y(-frame.yaw) * (v.eye - frame.origin);
                let moved = step != 0 || scale != 1. || v.eye != first.eye || aside != [0.; 8];
                return Some(Row { frame, eye: Vec3::new(back.x / scale, back.y, back.z / scale), aside, moved, under: super::battle_sight::cells_under(&shown) });
            }
        }
    }
    None
}
/// One of the map's people who stands by a battle on the spot: no view of it may be hidden behind them.
fn onlooker(feet: Vec3) -> Stand {
    Stand { feet, height: trainer_height(None), radius: PERSON_RADIUS }
}

/// Those who stand by a battle out of doors, for its views: the map's people (`watching`) and the foe's trainer, both of a pair.
fn with_foes(mut watching: Vec<Vec3>, real: Layout, trainer: bool) -> Vec<Vec3> {
    if trainer {
        watching.extend((1..=if real.pair { 2 } else { 1 }).map(|i| real.person(i)));
    }
    watching
}

/// The bodies of those who stand by, without whom the view holds (`shown`): nobody is counted against himself.
fn bystanders<'a>(watching: &'a [Vec3], shown: &'a [Stand]) -> impl Iterator<Item = Stand> + 'a {
    watching.iter().filter(|&&feet| shown.iter().all(|one| one.feet.distance(feet) > 0.5)).map(|&feet| onlooker(feet))
}

/// The tallest each side may put out: every Pokemon of its party and those out now, by the drawn height `height` gives its
/// model (0.7 m without one). The player's side first.
fn tallest(battle: &firered_native_prototype::battle::Battle, height: impl Fn(&str) -> Option<f32>) -> [f32; 2] {
    let of = |mon: &firered_native_prototype::battle::Mon| {
        let kind = mon.kind_key();
        let key = mon.form_key().map_or_else(|| kind.clone(), |form| super::models::drawn_key(&form, &kind));
        height(&key).unwrap_or(0.7)
    };
    std::array::from_fn(|side| battle.party_order[side].iter().chain(battle.mons.iter().skip(side).step_by(2)).map(of).fold(0.7, f32::max))
}

/// Where an outdoor battle stands: the frame, the home view's eye and each place's sideways step (both in the frame's own places),
/// and whether anything of the first place was moved for it.
#[derive(Clone, Debug)]
pub(super) struct Row {
    pub frame: Frame,
    pub eye: Vec3,
    pub aside: [f32; 8],
    pub moved: bool,
    /// The cells the cast stands on: their tall grass is not drawn while the battle lasts.
    pub under: Vec<(i32, i32)>,
}
/// How tall the foe's person is taken to be before his model says.
const FOE_PERSON_HEIGHT: f32 = 1.6;

/// What a battle out of doors on a made place asks each view against (D-1815, step 4), and the answers kept.
struct Outdoor {
    /// The tallest each side may put out, and those of the map who stand by (step 5).
    tall: [f32; 2],
    watching: Vec<Vec3>,
    /// The eases asked already, and whether each plays.
    eases: HashMap<[i32; 18], bool>,
    sight: Sight,
    floor: f32,
    seen: HashMap<[i32; 10], Option<(Vec3, Vec3)>>,
    /// The tall grass under the cast, not drawn while the battle lasts.
    cleared: Vec<Vec3>,
}
impl Outdoor {
    /// `first` (eye and look, in the stage's own frame) if it sees each of `shown` (feet in the world, height) and every one of
    /// `points` (stage's frame) past the faces and `bodies`, else searched; None: no clear place.
    fn view(&mut self, frame: Frame, first: (Vec3, Vec3), lens: f32, shown: &[(Vec3, f32)], points: &[Vec3], bodies: &[(Vec3, f32)]) -> Option<(Vec3, Vec3)> {
        let stand = |(feet, height): &(Vec3, f32)| Stand { feet: *feet, height: *height, radius: half_width(*height) };
        let shown: Vec<Stand> = shown.iter().map(stand).collect();
        self.view_of(frame, first, lens, &shown, points, bodies)
    }

    /// The tall grass `cast` reaches into is not drawn from now to the battle's end (what the sight test takes away).
    fn clear_under(&mut self, cast: &[Stand]) {
        for piece in self.sight.grass_on(&super::battle_sight::cells_under(cast)) {
            if self.cleared.iter().all(|p| p.distance(piece) > 0.01) {
                self.cleared.push(piece);
            }
        }
    }

    /// `view`, for bodies of their own reach.
    fn view_of(&mut self, frame: Frame, first: (Vec3, Vec3), lens: f32, shown: &[Stand], points: &[Vec3], bodies: &[(Vec3, f32)]) -> Option<(Vec3, Vec3)> {
        let near = |v: f32| (v * 10.).round() as i32;
        let wide = shown.iter().map(|s| near(s.radius) + near(s.height) * 100).sum::<i32>();
        let key = [near(first.0.x), near(first.0.y), near(first.0.z), near(first.1.x), near(first.1.y), near(first.1.z), shown.len() as i32, points.first().map_or(0, |p| near(p.x + p.y + p.z)), near(lens), wide];
        if let Some(found) = self.seen.get(&key) {
            return *found;
        }
        let stand = |(feet, height): &(Vec3, f32)| Stand { feet: *feet, height: *height, radius: half_width(*height) };
        let shown: Vec<Stand> = shown.to_vec();
        // (the map's people who stand by are looked past as well)
        let bodies: Vec<Stand> = shown.iter().copied().chain(bodies.iter().map(stand)).chain(bystanders(&self.watching, &shown)).collect();
        let points: Vec<Vec3> = points.iter().map(|p| frame.from_stage(*p)).collect();
        let at: Vec<Vec3> = shown.iter().map(|s| s.feet).chain(points.iter().copied()).collect();
        let middle = at.iter().sum::<Vec3>() / at.len().max(1) as f32;
        let clip = vec![Sighted { eye: frame.from_stage(first.0), look: frame.from_stage(first.1), lens }];
        let found = self.sight.choose_with(std::slice::from_ref(&clip), middle, &shown, &points, &bodies, self.floor)
            .map(|(_, degrees)| super::battle_sight::turned(&clip, middle, degrees)[0])
            .map(|v| (frame.to_stage(v.eye), frame.to_stage(v.look)));
        self.seen.insert(key, found);
        found
    }

    /// The tall grass between `eye` (the stage's own frame) and each of `shown` (feet in the world, height) is not drawn: a view
    /// on its way from one place to another passes where none was tried (BUG-5e1a7c3b). Only where the line to the middle of the
    /// body runs low enough for blades to stand in it.
    fn clear_before(&mut self, frame: Frame, eye: Vec3, shown: &[(Vec3, f32)]) {
        let from = frame.from_stage(eye);
        let mut cells = Vec::new();
        for (feet, height) in shown {
            let to = *feet + Vec3::Y * (height * 0.5);
            let steps = (from.distance(to) * 32.).ceil().max(1.) as u32;
            for i in 0..=steps {
                let p = from.lerp(to, i as f32 / steps as f32);
                if p.y - feet.y < GRASS_HIGH {
                    cells.push((p.x.round() as i32, p.z.round() as i32));
                }
            }
        }
        cells.sort_unstable();
        cells.dedup();
        for at in self.sight.grass_on(&cells) {
            if !self.cleared.contains(&at) {
                self.cleared.push(at);
            }
        }
    }

    /// The view `k` of the way through an ease (`blend`, in the stage's own frame). It plays only if every step of it passes the
    /// one test for each of `shown`; else the camera cuts at its middle.
    fn eased(&mut self, frame: Frame, k: f32, shown: &[(Vec3, f32)], blend: &dyn Fn(f32) -> (Vec3, Vec3)) -> (Vec3, Vec3) {
        if k <= 0. || k >= 1. {
            return blend(k);
        }
        let near = |v: f32| (v * 10.).round() as i32;
        let [a, b, c] = [blend(0.), blend(0.5), blend(1.)];
        let points = [a.0, a.1, b.0, b.1, c.0, c.1];
        let key: [i32; 18] = std::array::from_fn(|i| near(points[i / 3][i % 3]));
        let passes = match self.eases.get(&key) {
            Some(known) => *known,
            None => {
                let shown: Vec<Stand> = shown.iter().map(|(feet, height)| Stand { feet: *feet, height: *height, radius: half_width(*height) }).collect();
                let bodies: Vec<Stand> = shown.iter().copied().chain(bystanders(&self.watching, &shown)).collect();
                let frames: Vec<Sighted> = (0..=8).map(|i| blend(i as f32 / 8.)).map(|(eye, look)| Sighted { eye: frame.from_stage(eye), look: frame.from_stage(look), lens: FOV_Y_DEGREES }).collect();
                let passes = self.sight.shot(&frames, &shown, &bodies, self.floor);
                self.eases.insert(key, passes);
                passes
            }
        };
        blend(if passes { k } else if k < 0.5 { 0. } else { 1. })
    }

    /// Let's Go's `clip` as this place plays it, and whether it may: its whole slide clear to each it must keep. A clip by one
    /// Pokemon or person is carried to that one's place unscaled; an arena clip is drawn in with a squeezed row, as the places are.
    fn clip(&self, frame: Frame, clip: &battle_waiting::Clip, keep: &[battle_waiting::Battler], points: &[Vec3], with: Option<(battle_waiting::Battler, usize)>) -> (battle_waiting::Clip, bool) {
        let mut played = clip.clone();
        if let (false, [one]) = (clip.subject == 0, keep) {
            for p in &mut played.position {
                (p[0], p[2]) = (one.at[0] + (p[0] - one.at[0]) / frame.scale, one.at[2] + (p[2] - one.at[2]) / frame.scale);
            }
        }
        let shown: Vec<Stand> = keep.iter().map(|b| Stand { feet: frame.from_stage(STAGE + Vec3::from(b.at)), height: b.height, radius: half_width(b.height) }).collect();
        let frames: Vec<Sighted> = (0..played.position.len()).map(|i| {
            let pose = battle_waiting::at(&played, i as f32);
            let eye = STAGE + Vec3::from(pose.eye);
            Sighted { eye: frame.from_stage(eye), look: frame.from_stage(eye + Vec3::from(pose.forward)), lens: pose.fov.to_degrees() }
        }).collect();
        // (the clip's trainer is of its cast for the frames given: the thrower until the ball opens)
        let trainer = with.map(|(b, until)| (Stand { feet: frame.from_stage(STAGE + Vec3::from(b.at)), height: b.height, radius: PERSON_RADIUS }, until.min(frames.len())));
        let cast: Vec<Stand> = shown.iter().copied().chain(trainer.map(|t| t.0)).collect();
        let bodies: Vec<Stand> = cast.iter().copied().chain(bystanders(&self.watching, &cast)).collect();
        // (a refused clip is first turned about those it keeps, smallest turn first; only then does the next clip take its place)
        let at: Vec<Vec3> = shown.iter().map(|s| s.feet).chain(points.iter().copied()).collect();
        let middle = at.iter().sum::<Vec3>() / at.len().max(1) as f32;
        let passes = |degrees: f32| {
            let turned = super::battle_sight::turned(&frames, middle, degrees);
            self.sight.shot_with(&turned, &shown, points, trainer.map(|t| t.0).as_slice(), &bodies, self.floor) && trainer.is_none_or(|(one, until)| self.sight.shot_with(&turned[..until], &[one], &[], &shown, &bodies, self.floor))
        };
        let Some(degrees) = super::battle_sight::turns().find(|d| passes(*d)) else { return (played, false) };
        if degrees != 0. {
            let (turn, about) = (Quat::from_rotation_y(degrees.to_radians()), frame.to_stage(middle) - STAGE);
            for p in &mut played.position {
                *p = (about + turn * (Vec3::from(*p) - about)).to_array();
            }
            for r in &mut played.rotation {
                *r = (turn * Quat::from_array(*r)).to_array();
            }
        }
        (played, true)
    }
}

/// A big move's cut as it will be drawn: `asked` drawn back, raised and tilted by the move's own `pull` (back, up, tilt, the two
/// last by `height`).
fn pulled((eye, look): (Vec3, Vec3), (back, up, tilt): (f32, f32, f32), height: f32) -> (Vec3, Vec3) {
    (look + (eye - look) * (1. + back) + Vec3::Y * up * height, look + Vec3::Y * tilt * height)
}

/// The cut to draw. On the field the eye that is tested is the eye that is drawn: the pulled one, turned about `middle` until it
/// passes, and the `wide` view where none does.
fn big_cut(o: Option<&Outdoor>, frame: Frame, asked: (Vec3, Vec3), pull: (f32, f32, f32), height: f32, subject: Stand, middle: Vec3, wide: (Vec3, Vec3)) -> (Vec3, Vec3) {
    let (eye, look) = pulled(asked, pull, height);
    let Some(o) = o else { return (eye, look) };
    let clip = vec![Sighted { eye: frame.from_stage(eye), look: frame.from_stage(look), lens: FOV_Y_DEGREES }];
    match o.sight.choose(std::slice::from_ref(&clip), middle, &[subject], &[], o.floor) {
        Some((_, degrees)) => {
            let turned = super::battle_sight::turned(&clip, middle, degrees)[0];
            (frame.to_stage(turned.eye), frame.to_stage(turned.look))
        }
        None => wide,
    }
}

/// The light of a return or a faint plays and the shot shown is not its own clip: what it hides stays drawn (D-1550).
static LIGHT_REFUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(super) fn light_refused() -> bool {
    LIGHT_REFUSED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether a light's hiding applies: only while its own clip is the shot played (`chosen`: which of the allowed clips and how far
/// turned, its own first; None is the wide view).
pub(super) fn light_hides(light: bool, chosen: Option<(usize, f32)>) -> bool {
    light && matches!(chosen, Some((0, _)))
}

/// The clip drawn (a light's `own` ahead of the `waiting` one, none where it fails `passes`: then home) and whether a playing
/// light's hiding is refused.
fn light_shot<P: Copy>(light: bool, own: Option<P>, waiting: Option<P>, passes: impl FnOnce(&P) -> bool) -> (Option<P>, bool) {
    let clip = own.or(waiting).filter(|p| passes(p));
    // (its own view is shown only where the light has one and it passed)
    (clip, light && !light_hides(light, own.filter(|_| clip.is_some()).map(|_| (0, 0.))))
}

/// A view of the row as it is played on the field: it passes the sight test as every other shot does, turned where it must be; None:
/// no turn of it passes.
fn home_on_field(outdoor: Option<&mut Outdoor>, frame: Frame, home: (Vec3, Vec3), lens: f32, shown: &[(Vec3, f32)]) -> Option<(Vec3, Vec3)> {
    match outdoor {
        Some(o) => o.view(frame, home, lens, shown, &[], &[]),
        None => Some(home),
    }
}

/// No blade of the tall grass stands higher than this over the ground, in cells.
const GRASS_HIGH: f32 = 1.5;

/// The faces a battle out of doors is asked against: every zone's model and every piece as it stands, none ever taken away, and
/// each tuft of tall grass as a block on its cell.
fn sight_of(folder: &std::path::Path, drawn: &[(String, firered_native_prototype::Cell)], about: Vec3, grass: &dyn Fn(i32, i32) -> bool) -> Sight {
    let mut sight = Sight::default();
    for (model, at, faces) in firered_native_prototype::world_zone::solid_pieces(folder, drawn) {
        let at = Vec3::from(at);
        if !model && grass(at.x.round() as i32, at.z.round() as i32) {
            sight.add_grass(&faces, at, about);
            continue;
        }
        sight.add_faces(faces, about);
    }
    sight
}

/// Out of doors the tall grass under the cast is not drawn while the battle lasts, and stands again after it.
pub(super) fn lens_pieces(
    state: Res<StageState>,
    mut pieces: Query<(Entity, &Transform, &mut Visibility), (With<super::zone_scene::ZonePiece>, Without<super::zone_scene::ZoneModel>, Without<SceneCamera>)>,
    mut hidden: Local<Vec<Entity>>,
) {
    let cleared: &[Vec3] = state.outdoor.as_ref().map_or(&[], |o| &o.cleared[..]);
    let want: Vec<Entity> = pieces.iter().filter(|(_, t, _)| cleared.iter().any(|p| p.distance(t.translation) < 0.01)).map(|(e, ..)| e).collect();
    for e in hidden.iter().filter(|e| !want.contains(e)) {
        if let Ok((.., mut v)) = pieces.get_mut(*e) {
            *v = Visibility::Inherited;
        }
    }
    for e in &want {
        if let Ok((.., mut v)) = pieces.get_mut(*e) {
            v.set_if_neq(Visibility::Hidden);
        }
    }
    *hidden = want;
}

/// Arm A (D-1764): what stands this high over a made zone's floor, in cells, is solid to the battle, as a tree or a building is on an
/// old map: the camera's arc looks under 1 cell below its eye (`arc_room_of`), so anything lower is looked over.
const BATTLE_SOLID: f32 = 1.0;

/// The cells of a made zone that are solid to a battle: of those the zone says something stands over (`solid` of `models/<zone>.json`,
/// the field camera's own list), the ones `BATTLE_SOLID` or more above their floor.
fn tall_cells(map: &firered_native_prototype::Map, tops: &HashMap<firered_native_prototype::Cell, f32>) -> std::collections::HashSet<(i32, i32)> {
    tops.iter()
        .filter(|(c, top)| {
            // (a neighbour's cell stands off this map: against the floor of the nearest cell of it)
            let (x, z) = (c.0.clamp(0, map.width() as i32 - 1), c.1.clamp(0, map.height() as i32 - 1));
            map.heights.get(z as usize * map.width() + x as usize).is_some_and(|floor| **top - floor >= BATTLE_SOLID)
        })
        .map(|(c, _)| (c.0, c.1))
        .collect()
}

/// The made zone's solid cells: set when a battle's stage is chosen.
static MADE_GROUND: std::sync::RwLock<Option<std::collections::HashSet<(i32, i32)>>> = std::sync::RwLock::new(None);

/// Runs `f` on the ground of a map as the strip finder reads it: FireRed's own collision for the cells, Let's Go's trees, canopy and buildings
/// as solid scenery where the map has them, the area's own heights.
fn strip_ground<T>(map: &firered_native_prototype::Map, letsgo: bool, scenery: &models::Scenery, f: impl FnOnce(&battle_strip::Ground) -> T) -> T {
    use firered_native_prototype::Cell;
    let heights = scenery.heights.get(&map.id).filter(|_| letsgo);
    let now = MADE_GROUND.read().unwrap_or_else(std::sync::PoisonError::into_inner);
    let made = now.as_ref().filter(|_| !map.heights.is_empty());
    let walkable = |x: i32, z: i32| map.terrain_walkable(Cell(x, z));
    let solid = |x: f32, z: f32| {
        made.is_some_and(|m| m.contains(&(x.round() as i32, z.round() as i32))) || heights.is_some_and(|h| {
            // Canopy over walkable ground is overhead, not in the way (`covered` marks every treetop of Viridian Forest); only trunks and buildings stand on the strip.
            h.trees.iter().any(|t| (t.x - x).hypot(t.y - z) < 0.8)
                || h.buildings.iter().any(|b| x >= b[0] - 0.3 && x <= b[1] + 0.3 && z >= b[2] - 0.3 && z <= b[3] + 0.3)
        })
    };
    let height = |x: f32, z: f32| scenery.ground(letsgo, &map.id, x, z);
    f(&battle_strip::Ground { walkable: &walkable, solid: &solid, height: &height })
}

/// The places something stands on in a battle (C38), in the frame's own metres: RED, his Pokemon and the foe's need ground; the foe's person
/// in a trainer battle stands where his own script put him, so only solid scenery rules him out.
fn standing_places(double: bool, trainer: bool) -> (Vec<Vec3>, Vec<Vec3>, f32) {
    let (mut points, people): (Vec<Vec3>, Vec<Vec3>) = if double {
        (DOUBLE_SPOTS.to_vec(), vec![DOUBLE_PEOPLE[0], DOUBLE_LONE_PERSON])
    } else {
        (SINGLE_SPOTS.to_vec(), vec![SINGLE_PEOPLE[0], SINGLE_PEOPLE[1]])
    };
    points.push(people[0]);
    // A wild battle has no foe person; a trainer's stands where his own script put him.
    if trainer {
        (points, vec![people[1]], people[1].z)
    } else {
        let end = points.iter().map(|p| p.z).fold(f32::MAX, f32::min);
        (points, Vec::new(), end)
    }
}

fn standing_refusal_for(red: Vec3, way: Vec2, double: bool, trainer: Option<Vec2>, g: &battle_strip::Ground) -> String {
    let (points, free, line_end) = standing_places(double, trainer.is_some());
    format!("standing places: {}", battle_strip::standing_refusal(red, Layout::red_local(double), way, g, &battle_strip::Standing { points: &points, free: &free, line_end, trainer_at: trainer }))
}

/// The one rule of where a battle stands: the strip finder on the map's own ground, for RED at `red` and the row running along `way`; where no
/// whole row fits, the turn on which only the standing places need ground (C38). None sends the battle to the far set.
pub(super) fn strip_for(map: &firered_native_prototype::Map, letsgo: bool, scenery: &models::Scenery, red: Vec3, way: Vec2, double: bool, trainer: Option<Vec2>) -> Option<Frame> {
    strip_ground(map, letsgo, scenery, |g| {
        // A whole row counts only when every place something stands on is on ground a person can stand on, to the cell (the row's samples are half a
        // metre apart, a place can fall in the next cell).
        let (points, free, _) = standing_places(double, trainer.is_some());
        let exact = |frame: Frame| {
            let on = |p: &Vec3| {
                let w = frame.world(*p);
                (g.walkable)(w.x.round() as i32, w.z.round() as i32)
            };
            points.iter().all(on) && free.iter().all(|p| on(p) || trainer.is_some_and(|t| (t - Vec2::new(frame.world(*p).x, frame.world(*p).z)).length() < 0.75))
        };
        battle_strip::find(red, Layout::red_local(double), way, double, g, &exact).or_else(|| {
            let (points, free, line_end) = standing_places(double, trainer.is_some());
            let standing = battle_strip::Standing { points: &points, free: &free, line_end, trainer_at: trainer };
            // The stage's own spacing first, then the people and Pokemon drawn closer together (Let's Go's indoor battles stand close).
            battle_strip::find_standing(red, Layout::red_local(double), way, g, &standing).or_else(|| battle_strip::find_squeezed(red, Layout::red_local(double), way, g, &standing))
        })
    })
}

/// Whether the battle's own scene may draw (owner, 0.17.2: the battle's background flashed for a moment while the trainer's words were still up):
/// not before the director has begun the opening, and not while the opening's rings and smear are still over the field's picture. A battle that
/// is not directed (the plain panel) has its scene as soon as it is active.
pub(super) fn scene_up(screen: &battle_screen::Screen, director: &super::battle_director::Director) -> bool {
    scene_is_up(screen.active, screen.integrated, director.directing(), director.player.over_field)
}
pub(super) fn scene_is_up(active: bool, integrated: bool, directing: bool, over_field: bool) -> bool {
    active && (!integrated || (directing && !over_field))
}

/// The place of a battle: always on the world (never the far set, owner 0.17.2): the strip finder's, the standing places', or at the last the turn that
/// breaks the least. The `bool` is whether it is that last resort.
pub(super) fn place_for(map: &firered_native_prototype::Map, letsgo: bool, scenery: &models::Scenery, red: Vec3, way: Vec2, double: bool, trainer: Option<Vec2>) -> (Frame, bool) {
    match strip_for(map, letsgo, scenery, red, way, double, trainer) {
        Some(f) => (f, false),
        None => {
            let (points, free, line_end) = standing_places(double, trainer.is_some());
            let frame = strip_ground(map, letsgo, scenery, |g| battle_strip::find_forced(red, Layout::red_local(double), way, g, &battle_strip::Standing { points: &points, free: &free, line_end, trainer_at: trainer }));
            (frame, true)
        }
    }
}

/// One map's row in the census of where battles stand (C38): its land-encounter cells and how many (cell, way RED faces) pairs have no
/// place for the battle (the far set is used), how many cells have none whichever way he faces; and the same for the places RED stands
/// when a trainer battle begins (every walkable cell on the four lines out of each trainer, as far as his sight, the way pointing at him).
#[derive(Clone, Debug, serde::Serialize)]
pub(super) struct Census {
    pub map: String,
    pub kind: String,
    pub cells: usize,
    pub pairs_far: usize,
    pub cells_far: usize,
    pub why: String,
    pub trainer_spots: usize,
    pub trainer_far: usize,
    pub trainer_why: String,
    /// Standing points (RED, the Pokemon, the foe's person) that the chosen place puts on a cell nobody can stand on (water, a ledge face, the void): must be 0.
    pub bad_points: usize,
    /// Battles whose place moves RED from where he stands (must be 0: only the row turns about him).
    pub red_moved: usize,
    /// Battles that would load the default (far) background: always 0 (`place_for` never gives up), the ones that break a rule are `cells_far` / `trainer_far`.
    pub default_bg: usize,
    /// Of the forced places (no rule's place fits), the standing points that still land on a cell nobody can stand on after the best turn is chosen,
    /// and the first cells they happen at.
    pub forced_water: usize,
    /// Battles placed with the people and Pokemon drawn closer together (the row's spacing below the stage's own).
    pub squeezed: usize,
    pub forced_water_cells: Vec<String>,
}

/// The census of every map's battle places, by the one rule (`strip_for`) on the ground as the game reads it (`scenery` empty: the collision
/// alone). `trainers` are the maps' trainer objects (cell, sight in cells), by map id.
pub(super) fn census(world: &firered_native_prototype::World, letsgo: bool, scenery: &models::Scenery, trainers: &std::collections::HashMap<String, Vec<(firered_native_prototype::Cell, u8)>>) -> Vec<Census> {
    use firered_native_prototype::Cell;
    let ways = [Vec2::new(0., 1.), Vec2::new(0., -1.), Vec2::new(1., 0.), Vec2::new(-1., 0.)];
    world
        .maps
        .iter()
        .map(|map| {
            let mut row = Census { map: map.id.clone(), kind: format!("{:?}", far_set(map)), cells: 0, pairs_far: 0, cells_far: 0, why: String::new(), trainer_spots: 0, trainer_far: 0, trainer_why: String::new(), bad_points: 0, red_moved: 0, default_bg: 0, forced_water: 0, squeezed: 0, forced_water_cells: Vec::new() };
            let at = |x: i32, z: i32| Vec3::new(x as f32, scenery.ground(letsgo, &map.id, x as f32, z as f32) + 0.025, z as f32);
            for z in 0..map.height() as i32 {
                for x in 0..map.width() as i32 {
                    if map.encounter_type(Cell(x, z)) != 1 || !map.terrain_walkable(Cell(x, z)) {
                        continue;
                    }
                    row.cells += 1;
                    let red = at(x, z);
                    let far = ways
                        .iter()
                        .filter(|w| match strip_for(map, letsgo, scenery, red, **w, false, None) {
                            Some(frame) => {
                                row.bad_points += bad_points(map, letsgo, scenery, frame, false, None);
                                row.squeezed += usize::from(frame.scale < 1.);
                                row.red_moved += usize::from((frame.world(Layout::red_local(false)) - red).length() > 0.01);
                                false
                            }
                            None => {
                                let (frame, _) = place_for(map, letsgo, scenery, red, **w, false, None);
                                let n = bad_points(map, letsgo, scenery, frame, false, None);
                                row.forced_water += n;
                                if n > 0 && row.forced_water_cells.len() < 20 {
                                    row.forced_water_cells.push(format!("encounter cell {x},{z} facing {},{}: {n} on water", w.x, w.y));
                                }
                                true
                            }
                        })
                        .count();
                    row.pairs_far += far;
                    row.cells_far += usize::from(far == ways.len());
                    if far > 0 && row.why.is_empty() {
                        row.why = format!("cell {x},{z}: {}", strip_ground(map, letsgo, scenery, |g| battle_strip::refusal(red, Layout::red_local(false), ways[0], false, g)) + "; " + &strip_ground(map, letsgo, scenery, |g| standing_refusal_for(red, ways[0], false, None, g)));
                    }
                }
            }
            let mut seen = std::collections::HashSet::new();
            for &(t, sight) in trainers.get(&map.id).map(|v| v.as_slice()).unwrap_or(&[]) {
                for w in ways {
                    for d in 1..=(sight.max(1) as i32) {
                        let c = Cell(t.0 + w.x as i32 * d, t.1 + w.y as i32 * d);
                        if !map.terrain_walkable(c) || !seen.insert((c.0, c.1, t.0, t.1)) {
                            continue;
                        }
                        row.trainer_spots += 1;
                        let red = at(c.0, c.1);
                        let toward = Vec2::new(-w.x, -w.y);
                        let trainer = Some(Vec2::new(t.0 as f32, t.1 as f32));
                        let placed = strip_for(map, letsgo, scenery, red, toward, false, trainer);
                        if let Some(frame) = placed {
                            row.bad_points += bad_points(map, letsgo, scenery, frame, false, trainer);
                            row.squeezed += usize::from(frame.scale < 1.);
                            row.red_moved += usize::from((frame.world(Layout::red_local(false)) - red).length() > 0.01);
                        }
                        if placed.is_none() {
                            let (frame, _) = place_for(map, letsgo, scenery, red, toward, false, trainer);
                            let n = bad_points(map, letsgo, scenery, frame, false, trainer);
                            row.forced_water += n;
                            if n > 0 && row.forced_water_cells.len() < 20 {
                                row.forced_water_cells.push(format!("trainer {},{} seen from {},{}: {n} on water", t.0, t.1, c.0, c.1));
                            }
                            row.trainer_far += 1;
                            if row.trainer_why.is_empty() {
                                row.trainer_why = format!("trainer at {},{} seen from {},{}: {}", t.0, t.1, c.0, c.1, strip_ground(map, letsgo, scenery, |g| battle_strip::refusal(red, Layout::red_local(false), toward, false, g)) + "; " + &strip_ground(map, letsgo, scenery, |g| standing_refusal_for(red, toward, false, Some(Vec2::new(t.0 as f32, t.1 as f32)), g)));
                            }
                        }
                    }
                }
            }
            row
        })
        .collect()
}

/// How many of the places something stands on, in the frame `frame` lays, are not on ground a person can stand on (the foe's person may be on the
/// trainer's own cell instead).
pub(super) fn bad_points(map: &firered_native_prototype::Map, letsgo: bool, scenery: &models::Scenery, frame: Frame, double: bool, trainer: Option<Vec2>) -> usize {
    let (points, free, _) = standing_places(double, trainer.is_some());
    strip_ground(map, letsgo, scenery, |g| {
        let off = |p: &Vec3| {
            let w = frame.world(*p);
            !(g.walkable)(w.x.round() as i32, w.z.round() as i32)
        };
        points.iter().filter(|p| off(p)).count()
            + free.iter().filter(|p| off(p) && !trainer.is_some_and(|t| (t - Vec2::new(frame.world(**p).x, frame.world(**p).z)).length() < 0.75)).count()
    })
}

/// The trainers of each map (cell, sight) as the actor data holds them.
pub(super) fn trainers_of(data: &firered_native_prototype::actors::Data) -> std::collections::HashMap<String, Vec<(firered_native_prototype::Cell, u8)>> {
    data.maps.iter().map(|(id, m)| (id.clone(), m.objects.iter().filter(|o| o.trainer_type != 0).map(|o| (o.at, o.trainer_sight)).collect())).collect()
}

/// `--battle-strip-census <file>` (a hidden run): writes the census on the game's own scenery, then ends.
pub(super) fn strip_census_run(p: Res<Preferences>, s: Res<Simulation>, scenery: Res<models::Scenery>, field: Res<field_screen::Field>, mut exit: MessageWriter<AppExit>, mut frames: Local<u32>) {
    let args: Vec<String> = std::env::args().collect();
    let Some(file) = args.iter().position(|a| a == "--battle-strip-census").and_then(|i| args.get(i + 1)) else { return };
    *frames += 1;
    if *frames < 120 {
        return;
    }
    let rows = census(&s.world, p.letsgo_scenery, &scenery, &trainers_of(&field.actor_data));
    let _ = std::fs::write(file, serde_json::to_string_pretty(&rows).unwrap_or_default());
    exit.write(AppExit::Success);
}

/// The start option that stands a battle out of doors on the spot.
const ON_SPOT: &str = "--battles-on-spot";

fn on_spot_asked(mut args: impl Iterator<Item = String>) -> bool {
    args.any(|a| a == ON_SPOT)
}

/// Where a battle is fought: an old map's stands on its field; a made place's takes Let's Go's arena. Out of doors (a town, a route, a
/// wood: `far_set`) it stands on the place's own floor, or on the water where RED surfs, only when that is asked for (`--battles-on-spot`):
/// the camera on the spot is not yet right (D-1920, D-1812 "A outdoors once its camera is fixed").
fn stands_on_field(map: &firered_native_prototype::Map, on_spot: bool) -> bool {
    map.heights.is_empty() || (on_spot && far_set(map) == FarSet::Outdoor)
}

/// Whether a battle may be fought on the field of `map`.
pub(super) fn on_the_field(map: &firered_native_prototype::Map) -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    stands_on_field(map, *ASKED.get_or_init(|| on_spot_asked(std::env::args())))
}

/// Whether a battle may stand in a row that breaks something: on an old map yes (the turn that breaks least), on a made zone never:
/// something of its model would stand in the lens (D-1768).
fn takes_forced_row(map: &firered_native_prototype::Map) -> bool {
    map.heights.is_empty()
}

/// What the clearing rule hides for a mesh it found in the way, `chain` the mesh and its parents from the mesh up and `kind` what each
/// is: nothing of a made zone's own model; a piece of a made zone whole; else the mesh itself.
fn to_hide<E: Copy>(chain: impl Iterator<Item = E>, kind: impl Fn(E) -> Part, mesh: E) -> Option<E> {
    for e in chain {
        match kind(e) {
            Part::ZoneModel => return None,
            Part::ZonePiece => return Some(e),
            Part::Other => {}
        }
    }
    Some(mesh)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    ZoneModel,
    ZonePiece,
    Other,
}

/// The arena a made zone's battle is fought in, None for the far set drawn in the game's own shapes.
pub(super) fn made_arena(map: &firered_native_prototype::Map, cell: usize, surfing: bool, made: impl Fn(&str) -> bool) -> Option<String> {
    let ground = map.arenas.at(cell, surfing).filter(|n| made(n)).or_else(|| map.arenas.other.as_deref().filter(|n| made(n)));
    // Neither made: Let's Go's nearest of the place's kind that is (never grass under a roof). None of those: the far set.
    let kin: &[&str] = match far_set(map) {
        FarSet::Outdoor => &["btl_N_grass", "btl_N_road"],
        FarSet::Room => &["btl_N_indoorB", "btl_N_house", "btl_N_indoorD"],
        FarSet::Cave => &["btl_N_cave", "btl_N_caveH", "btl_N_mountain"],
    };
    ground.or_else(|| kin.iter().copied().find(|n| made(n))).map(str::to_string)
}

/// A made zone's own pieces where the battle stands: not the neighbours, nor what is loaded ahead, nor one given up on.
type OwnField = (With<super::zone_scene::ZonePiece>, Without<super::zone_scene::Neighbour>, Without<super::zone_scene::MadeAhead>, Without<super::zone_scene::GivenUp>);

/// The longest the reveal waits for the PLACE to say it is on the screen (`SceneryLoaded::room_up`, which also waits for things that
/// are no piece of it) (seconds). No time lifts the cover over a piece of the stage that is still coming (BUG-5e1a7c72).
const FIELD_HOLD_MAX: f32 = 10.;

/// The wait past which the log names what the reveal is still waiting for (seconds).
const FIELD_HOLD_SAID: f32 = 3.;

/// What the log says of a cover held past `FIELD_HOLD_SAID`.
fn late_line(late: &[String], waited: f32) -> String {
    format!("[battle] the cover has waited {waited:.0} s for: {}", late.join(", "))
}

/// What a late part is called in the line of the cover's lift: a file by its name would fill the line.
fn held_for(late: &str) -> &str {
    if late.ends_with("(not in the world yet)") {
        "scenes not in the world yet"
    } else if late == "a battler's model" {
        late
    } else {
        late.strip_prefix("the ").unwrap_or("files")
    }
}

/// The log's line when the cover lifts: how long it held and for what, so a plain start tells the figure.
fn held_line(secs: f32, kinds: &[String]) -> String {
    format!("[battle] the cover held {secs:.1} s: {}", kinds.join(", "))
}

/// Holds the reveal of the stage until every scene of it, and of the field it stands on, is in, made, given its materials and able
/// to be drawn. Only a piece that has FAILED is passed over, and the log names it: a battle never waits for a file that will not
/// come. (A limit of ten seconds lifted the cover over a lawn whose pipelines were still being made, and a turn was played on it.)
#[allow(clippy::too_many_arguments)]
pub(super) fn hold_reveal(parts: Query<(&SceneRoot, Option<&bevy::scene::SceneInstance>), With<StagePart>>, field: Query<(&SceneRoot, Option<&bevy::scene::SceneInstance>), OwnField>, server: Res<AssetServer>, scenes: Res<Assets<Scene>>, drawn: Option<Res<super::scenery_loaded::SceneryLoaded>>, time: Option<Res<Time<Real>>>, mut waited: Local<f32>, mut said: Local<bool>, mut failed_said: Local<Vec<AssetId<Scene>>>, mut held: Local<(f32, Vec<String>)>, mut director: ResMut<super::battle_director::Director>,
    (plain, parents, stage): (super::scenery_loaded::UnswappedMeshes, Query<&ChildOf>, Query<(), With<StagePart>>), battlers: Query<&super::models::Character>,
    (spawner, pipelines): (Option<Res<bevy::scene::SceneSpawner>>, Option<Res<super::title_gate::PipelinesIdle>>),
    (dressed, fields, images): (Query<(Entity, &MeshMaterial3d<super::letsgo_material::FieldMaterial>)>, Option<Res<Assets<super::letsgo_material::FieldMaterial>>>, Option<Res<Assets<Image>>>)) {
    use super::scenery_loaded::{in_flight, standard_pictures};
    use bevy::asset::RecursiveDependencyLoadState::Failed;
    let failed = |id: AssetId<Scene>| matches!(server.get_recursive_dependency_load_state(id), Some(Failed(_)));
    let name = |id: AssetId<Scene>| server.get_path(id).map_or_else(|| "a scene".to_string(), |p| p.to_string());
    let roots = || parts.iter().chain(field.iter());
    for id in roots().map(|(root, _)| root.0.id()).filter(|id| failed(*id)) {
        if !failed_said.contains(&id) {
            failed_said.push(id);
            warn!("[battle] {} failed to load: the battle is shown without it", name(id));
        }
    }
    // What is still coming, by name.
    let mut late: Vec<String> = roots().filter(|(root, _)| {
        let id = root.0.id();
        // A scene the server never loaded (made in code) is in once the store holds it.
        let made = server.get_load_state(id).is_none() && scenes.contains(id);
        !(made || server.is_loaded_with_dependencies(id) || failed(id))
    }).map(|(root, _)| name(root.0.id())).collect();
    // The files are in; the field is on the screen only once the card has drawn it (flat blue stood under the first printed line).
    // Nor do the files make the arena stand: its scene is put into the world, its leaves are given their material, the pipelines
    // are compiled, and each battler's model comes. A line was said over flat blue, then over bare trunks with nobody there.
    if late.is_empty() {
        // A pipeline whose shader FILE will not come stays waiting for good (Bevy asks for it again every frame); one whose shader
        // cannot be built is dropped from the waiting ones, so only the file is passed over here.
        let lost = server.get_handle::<bevy::shader::Shader>(super::letsgo_material::FIELD_SHADER).is_some_and(|h| matches!(server.get_load_state(&h), Some(bevy::asset::LoadState::Failed(_))));
        if !pipelines.is_none_or(|p| p.0) && !lost {
            late.push("the render pipelines".to_string());
        }
        if let Some(s) = spawner.as_ref() {
            late.extend(roots().filter(|(root, instance)| !failed(root.0.id()) && !super::scenery_loaded::made(*instance, s)).map(|(root, _)| format!("{} (not in the world yet)", name(root.0.id()))));
        }
        let on_stage = |e| parents.iter_ancestors(e).any(|a| stage.contains(a));
        if plain.iter().any(|(e, _, m)| !matches!(server.load_state(&m.0), bevy::asset::LoadState::Failed(_)) && on_stage(e)) {
            late.push("the stage's materials".to_string());
        }
        if let (Some(fields), Some(images)) = (fields.as_ref(), images.as_ref()) {
            if dressed.iter().any(|(e, m)| on_stage(e) && fields.get(&m.0).is_some_and(|m| standard_pictures(&m.base).chain(m.extension.pictures()).any(|h| in_flight(images, &server, h)))) {
                late.push("the stage's pictures".to_string());
            }
        }
        late.extend(battlers.iter().filter(|ch| ch.battle_side().is_some() && !ch.is_trainer() && !ch.ready && !ch.failed).map(|_| "a battler's model".to_string()));
    }
    let room = late.is_empty() && drawn.is_some_and(|d| !d.room_up(&d.map));
    *waited = if room || !late.is_empty() { *waited + time.as_ref().map_or(0., |t| t.delta_secs()) } else { 0. };
    let hold = !late.is_empty() || room && *waited < FIELD_HOLD_MAX;
    if hold && director.player.under_its_cover() {
        held.0 += time.as_ref().map_or(0., |t| t.delta_secs());
        for kind in late.iter().map(|l| held_for(l)).chain(room.then_some("place")) {
            if !held.1.iter().any(|k| k == kind) {
                held.1.push(kind.to_string());
            }
        }
    } else if !held.1.is_empty() {
        info!("{}", held_line(held.0, &held.1));
        *held = Default::default();
    }
    if !hold {
        *said = false;
    } else if !*said && *waited >= FIELD_HOLD_SAID && director.player.under_its_cover() {
        *said = true;
        if room {
            late.push("the place".to_string());
        }
        warn!("{}", late_line(&late, *waited));
    }
    if director.player.hold_reveal != hold {
        director.player.hold_reveal = hold;
    }
}

/// What the far stage is made of when no row fits a map: a cave's rock, a building's walls, or the outdoor stage (BS-3, 0.17.2: never the
/// outdoor one under a roof of rock).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FarSet {
    Outdoor,
    Cave,
    Room,
}
pub(super) fn far_set(map: &firered_native_prototype::Map) -> FarSet {
    if map.open_sky() {
        FarSet::Outdoor
    } else if map.indoor {
        FarSet::Room
    } else if map.map_type == "MAP_TYPE_UNDERGROUND" {
        FarSet::Cave
    } else {
        FarSet::Outdoor
    }
}

/// The far set of a cave or a building, drawn in the game's own shapes (no file): a floor, a ring of wall and a ceiling round the stage, dark,
/// no sky. The floor and the walls are one rock (cave) or one plaster (room) colour; the ceiling is darker so the picture closes over.
fn spawn_far_set(c: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, set: FarSet) {
    let (floor, wall, ceiling) = match set {
        FarSet::Cave => ([0.30, 0.25, 0.21], [0.20, 0.17, 0.15], [0.08, 0.07, 0.07]),
        _ => ([0.42, 0.38, 0.33], [0.62, 0.58, 0.52], [0.30, 0.28, 0.26]),
    };
    let mut make = |rgb: [f32; 3], rough: f32| materials.add(StandardMaterial { base_color: Color::srgb(rgb[0], rgb[1], rgb[2]), perceptual_roughness: rough, cull_mode: None, double_sided: true, ..default() });
    let (floor, wall, ceiling) = (make(floor, 0.95), make(wall, 0.9), make(ceiling, 1.));
    c.spawn((StagePart, Mesh3d(meshes.add(Circle::new(FAR_SET_RADIUS))), MeshMaterial3d(floor), Transform::from_translation(STAGE).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))));
    c.spawn((StagePart, Mesh3d(meshes.add(Cylinder::new(FAR_SET_RADIUS, FAR_SET_HEIGHT).mesh().resolution(48))), MeshMaterial3d(wall), Transform::from_translation(STAGE + Vec3::Y * FAR_SET_HEIGHT * 0.5)));
    c.spawn((StagePart, Mesh3d(meshes.add(Circle::new(FAR_SET_RADIUS))), MeshMaterial3d(ceiling), Transform::from_translation(STAGE + Vec3::Y * FAR_SET_HEIGHT).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))));
}
/// The far set's walls stand this far from the stage's middle (the camera is 5.6 m and the foe's person 4.5 m from it) and this high.
const FAR_SET_RADIUS: f32 = 16.;
const FAR_SET_HEIGHT: f32 = 7.;

/// The versus shot's set (BL-3233, the owner's report of 2026-12-04; redesigned 2026-12-07, design/TRAINER-INTRO-REDESIGN.md): straight streaks of
/// ember light and one band at the challenger's knees, drawn by `versus_backdrop`'s shader on one rectangle that stands in front of the stage
/// camera, as big as its picture, so its UV is the picture's UV. Nothing turns. It runs after `camera` (so the cut shows no wrong frame), and
/// the shot's own settle clock starts when the view becomes the versus shot (real seconds, never sped up by the game's speed).
#[allow(clippy::too_many_arguments)]
pub(super) fn backdrop(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
    time: Res<Time<Real>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<super::versus_backdrop::VersusMaterial>>,
    camera: Single<(Entity, &Projection), (With<SceneCamera>, Without<SpeedLines>)>,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    mut lines: Query<(&MeshMaterial3d<super::versus_backdrop::VersusMaterial>, &mut Visibility, &mut Transform), (With<SpeedLines>, Without<SceneCamera>)>,
    mut since: Local<Option<f32>>,
) {
    if lines.is_empty() {
        let material = materials.add(super::versus_backdrop::VersusMaterial::new());
        // A child of the camera: always square to it and as far in front, whatever order the systems run in (a panel placed from the camera's pose of
        // the frame before showed slanted, with the clear colour round it).
        c.spawn((SpeedLines, Mesh3d(meshes.add(Rectangle::new(1., 1.))), MeshMaterial3d(material), Transform::default(), Visibility::Hidden, ChildOf(camera.0)));
        return;
    }
    let versus = screen.active && director.player.view == Some(super::battle_director::View::Versus);
    if !versus {
        *since = None;
    }
    let t = if versus { time.elapsed_secs() - *since.get_or_insert(time.elapsed_secs()) } else { 0. };
    // The camera's own vertical field of view, read each frame, and the window's shape: the trainer shots (`camera`) write a fresh projection
    // every frame whose `aspect_ratio` is bevy's default 1.0 until bevy's own camera system sets it later in the frame, so the projection's
    // aspect is never read here (it made the panel square: 9/16 of the width at 16:9).
    // Outside a battle the camera is the field's, and that is an orthographic one with CAMERA WITH THE MOUSE OR STICK off (the fixed camera
    // above): the panel is hidden then and needs no size. Only the versus shot itself must have a field of view to size the panel from.
    let Projection::Perspective(projection) = camera.1 else {
        if versus {
            panic!("the stage camera is not a perspective camera: the versus panel cannot be sized from its field of view");
        }
        for (_, mut visibility, _) in &mut lines {
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
        }
        return;
    };
    let (fov, aspect) = (projection.fov, window.width() / window.height());
    for (material, mut visibility, mut at) in &mut lines {
        // In a battle the panel is drawn all along, covering nothing until its shot: a hidden mesh has no render pipeline, so a panel first
        // shown on the frame that hides the scenery left that frame with neither, one black frame (BUG-5e1a7b46).
        let want = if screen.active { Visibility::Inherited } else { Visibility::Hidden };
        if *visibility != want {
            *visibility = want;
        }
        if screen.active && !versus {
            *at = Transform { translation: Vec3::new(0., 0., -BACKDROP_DISTANCE), rotation: Quat::IDENTITY, scale: Vec3::ZERO };
        }
        if versus {
            // 30 m in front of the camera (its own child: square to it), exactly as big as its view there.
            let size = backdrop_size(fov, aspect);
            *at = Transform { translation: Vec3::new(0., 0., -BACKDROP_DISTANCE), rotation: Quat::IDENTITY, scale: size.extend(1.) };
            if let Some(m) = materials.get_mut(&material.0) {
                m.show(t, aspect, (VERSUS_FOE_AT, 0.56));
            }
        }
    }
}
/// The width and height of the plane `BACKDROP_DISTANCE` in front of a camera of vertical field of view `fov` and shape `aspect` (width over
/// height) that fills its view exactly.
fn backdrop_size(fov: f32, aspect: f32) -> Vec2 {
    let height = 2. * BACKDROP_DISTANCE * (fov / 2.).tan();
    Vec2::new(height * aspect, height)
}
/// How far in front of the camera the versus backdrop stands, in metres: behind every person and Pokemon of the stage.
const BACKDROP_DISTANCE: f32 = 30.;
/// BS-2: the grass pressed flat under a battle on the world. The kit's grass tufts (and flowers: every piece that sways) that stand on the
/// strip, from the camera's place to the foe's person and a little wider than the row, are hidden while the battle lasts and shown again
/// after it; the finder keeps trees off the strip, so nothing else sways there.
pub(super) fn clear_strip(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    pieces: Query<(Entity, &Transform, &Visibility), With<super::presentation::Sway>>,
    meshes: Query<(Entity, &GlobalTransform, &bevy::camera::primitives::Aabb, &Visibility, Option<&MeshMaterial3d<StandardMaterial>>), With<Mesh3d>>,
    art: Res<super::presentation::Art>,
    (drawn, people, parents, made): (Query<(), Or<(With<super::presentation::Geometry>, With<super::presentation::LetsGoScene>)>>, Query<(), With<super::models::Character>>, Query<&ChildOf>, Query<Has<super::zone_scene::ZoneModel>, With<super::zone_scene::ZonePiece>>),
    (mut hidden, mut done): (Local<Vec<Entity>>, Local<bool>),
) {
    // (out of doors on a made place pieces go per view: `lens_pieces`)
    if !(screen.active && battle_strip::world_battle()) || battle_strip::home_eye().is_some() {
        *done = false;
        for e in hidden.drain(..) {
            if let Ok(mut e) = c.get_entity(e) {
                e.insert(Visibility::Inherited);
            }
        }
        return;
    }
    if *done {
        return;
    }
    *done = true;
    let layout = Layout::of(&screen);
    let (a, b) = (layout.eye(), layout.person(1));
    let along = Vec2::new(b.x - a.x, b.z - a.z);
    let len2 = along.length_squared().max(1e-4);
    // BC-8: grass is pressed flat under the whole fan the eye sweeps: from every place of the arc (as far as the ground lets it go) to the foe.
    let room = battle_strip::arc_room().min(arc_range(layout));
    let mut fan = vec![a];
    let mut at = battle_camera::ARC_STEP;
    while at <= room + 1e-3 {
        fan.push(layout.frame.from_stage(arc_eye(layout.local(), at, arc_range(layout))));
        at += battle_camera::ARC_STEP;
    }
    for (e, t, v) in &pieces {
        if *v == Visibility::Hidden {
            continue;
        }
        let clear = fan.iter().any(|a| {
            let along = Vec2::new(b.x - a.x, b.z - a.z);
            let len2 = along.length_squared().max(1e-4);
            let rel = Vec2::new(t.translation.x - a.x, t.translation.z - a.z);
            let u = (rel.dot(along) / len2).clamp(0., 1.);
            (rel - along * u).length() < STRIP_CLEAR_NEAR - (STRIP_CLEAR_NEAR - STRIP_CLEAR_HALF_WIDTH) * u
        });
        if clear {
            c.entity(e).try_insert(Visibility::Hidden);
            hidden.push(e);
        }
    }
    // One rule for everything the game draws (a kit piece, or a part of a Let's Go area scene: a ledge's lip, a bank's wall, a block, a log, a
    // tree): whose world bounds come within NEAR_LENS_CLEAR of the lens, ahead of it or to its sides, and rise above the strip's ground, is
    // hidden for the battle, so nothing stands in the lens. What the lens stands over (the ground, the sky: bounds that hold the lens's own
    // place) and what lies flat on the ground stay. The bounds are the mesh's own, not its kind; people and Pokemon are not scene parts.
    let lens = Vec2::new(a.x, a.z);
    let toward = along.normalize_or_zero();
    let foe_at = Vec2::new(b.x, b.z);
    let ground = layout.person(0).y;
    for (e, gt, aabb, v, material) in &meshes {
        if *v == Visibility::Hidden {
            continue;
        }
        let centre = gt.affine().transform_point3a(aabb.center);
        let half = Vec3::from(aabb.half_extents) * gt.scale();
        let (lo, hi) = (Vec2::new(centre.x - half.x, centre.z - half.z), Vec2::new(centre.x + half.x, centre.z + half.z));
        let near = lens.clamp(lo, hi);
        // (What the lens stands over is no obstacle: bounds that hold its place and reach down to the strip's ground. A ledge lip's merged mesh
        // holds the place of the lens but is no ground.)
        let holds = [lens, foe_at, Vec2::new(layout.person(0).x, layout.person(0).z)].iter().any(|p| p.clamp(lo, hi) == *p);
        let reaches_ground = centre.y - half.y <= ground + FLAT_GROUND;
        let stands_over = reaches_ground && (holds || half.x.max(half.z) > 6.) && !material.is_some_and(|m| art.is_lip(&m.0));
        if stands_over || centre.y + half.y < ground + FLAT_GROUND {
            continue;
        }
        // In the lens zone, or across the corridor from the camera to the foe (wide near the camera, narrowing towards the foe): its box
        // comes within the width at some point of the line, and the piece rises over the strip's ground by a third of a metre.
        let in_zone = (near - lens).dot(toward) > -0.5 && (near - lens).length() < NEAR_LENS_CLEAR;
        let across = centre.y + half.y > ground + STRIP_CLEAR_RISE
            && (1..=16).any(|k| {
                let u = k as f32 / 20.;
                let p = lens + (foe_at - lens) * u;
                u < 0.8 && p.clamp(lo, hi).distance(p) < STRIP_CLEAR_NEAR + 0.2 - 1.6 * u
            });
        if !(in_zone || across) {
            continue;
        }
        if scene_part(e, &drawn, &people, &parents) {
            let chain = std::iter::successors(Some(e), |e| parents.get(*e).ok().map(ChildOf::parent));
            let kind = |e| made.get(e).map_or(Part::Other, |model| if model { Part::ZoneModel } else { Part::ZonePiece });
            if let Some(gone) = to_hide(chain, kind, e).filter(|gone| !hidden.contains(gone)) {
                c.entity(gone).try_insert(Visibility::Hidden);
                hidden.push(gone);
            }
        }
    }
    // What the rule took away: the meshes of a made zone's own parts are the sheet's measure (D-1768).
    let zone = hidden.iter().filter(|e| made.get(**e).is_ok()).count();
    eprintln!("[battle-strip] cleared {} ({zone} pieces of a made zone)", hidden.len());
}
/// Whether the move that plays now has taken the arena away for ground of its own (`made_play::draw` says, each frame).
#[derive(Resource, Default)]
pub(super) struct MoveStage(pub bool);

/// The arena goes while a move shows ground of its own (the stage's parts, the world's scenery), and comes back after.
pub(super) fn move_stage(
    shown: Res<MoveStage>,
    parts: Query<Entity, With<StagePart>>,
    meshes: Query<Entity, With<Mesh3d>>,
    (drawn, people, parents): (Query<(), Or<(With<super::presentation::Geometry>, With<super::presentation::LetsGoScene>)>>, Query<(), With<super::models::Character>>, Query<&ChildOf>),
    mut visibility: Query<&mut Visibility>,
    mut hidden: Local<Vec<Entity>>,
) {
    if shown.0 {
        for e in parts.iter().chain(meshes.iter().filter(|e| scene_part(*e, &drawn, &people, &parents))) {
            if let Ok(mut v) = visibility.get_mut(e) {
                if *v != Visibility::Hidden {
                    *v = Visibility::Hidden;
                    if !hidden.contains(&e) {
                        hidden.push(e);
                    }
                }
            }
        }
    } else {
        for e in hidden.drain(..) {
            if let Ok(mut v) = visibility.get_mut(e) {
                *v = Visibility::Inherited;
            }
        }
    }
}

/// Whether a mesh is a part of the game's own scenery (itself or a parent carries the drawing's marker) and no part of a person or a Pokemon (a
/// `Character` above it). A person is hidden or shown whole, by his root, never part by part: a part-by-part rule that hid his body and left his
/// shoes (they stand lower than FLAT_GROUND, so they read as flat ground) showed a pair of shoes standing alone in the Oak's Lab battle.
fn scene_part(
    mesh: Entity,
    drawn: &Query<(), Or<(With<super::presentation::Geometry>, With<super::presentation::LetsGoScene>)>>,
    people: &Query<(), With<super::models::Character>>,
    parents: &Query<&ChildOf>,
) -> bool {
    let mut at = mesh;
    let mut mine = false;
    for _ in 0..=12 {
        if people.contains(at) {
            return false;
        }
        mine |= drawn.contains(at);
        let Ok(parent) = parents.get(at) else { break };
        at = parent.parent();
    }
    mine
}
/// What lies lower than this above the strip's ground is flat ground, not something standing in the lens, in metres.
const FLAT_GROUND: f32 = 0.15;
/// What must rise over the strip's ground to stand in the corridor, in metres.
const STRIP_CLEAR_RISE: f32 = 0.3;
/// How near the lens a game-drawn block must stand to be hidden from a battle's picture, in metres.
const NEAR_LENS_CLEAR: f32 = 4.2;
/// Half the width of the strip the grass is cleared from, in metres (the row's own half width, with a little over).
const STRIP_CLEAR_HALF_WIDTH: f32 = 1.8;
/// And near the camera, where what stands in front of the lens is cleared in a wider way.
const STRIP_CLEAR_NEAR: f32 = 3.0;

/// Battle HUD over the 3D stage: compact translucent cards at the top, the latest log
/// lines and the buttons at the bottom; restores the flat panel layout when off.
pub(super) fn hud_style(
    p: Res<Preferences>,
    stages: Res<Stages>,
    screen: Res<battle_screen::Screen>,
    mut panel: Query<(&mut Node, &mut BackgroundColor), (With<battle_screen::Panel>, Without<battle_screen::MonImage>)>,
    mut images: Query<(&mut Node, &ChildOf), (With<battle_screen::MonImage>, Without<battle_screen::Panel>)>,
    mut boxes: Query<(&mut Node, &mut BackgroundColor, Option<&ChildOf>, Has<battle_screen::Header>, Has<battle_screen::Subtitle>, Has<battle_screen::Status>), (Without<battle_screen::Panel>, Without<battle_screen::MonImage>, Without<battle_screen::Log>, Without<battle_screen::LogBox>)>,
    mut log: Query<&mut Text, With<battle_screen::Log>>,
    mut log_box: Query<(&mut Node, &mut BackgroundColor), (With<battle_screen::LogBox>, Without<battle_screen::Panel>, Without<battle_screen::MonImage>)>,
    (field_hud, shown): (Query<&ChildOf, With<Hud>>, Res<TextBoxShown>),
    mut c: Commands,
    mut hud_hidden: Local<bool>,
    mut last: Local<Option<(bool, bool)>>,
    director: Res<super::battle_director::Director>,
    mut log_vis: Query<&mut Visibility, With<battle_screen::LogBox>>,
    parts: Query<(Entity, &battle_screen::CardPart)>,
) {
    // No line said yet in the opening: no box (an empty one showed as a grey bar in the wipe). Between two lines it stands.
    let empty = screen.active && ((screen.integrated && !director.directing()) || (director.opening() && !director.player.box_up()) || director.player.line_cleared);
    for mut v in &mut log_vis {
        let want = if empty { Visibility::Hidden } else { Visibility::Inherited };
        if *v != want {
            *v = want;
        }
    }
    let on = enabled(&p, &stages);
    // The field HUD box (parent of the Hud text) would sit over the stage; the player can also
    // hide it while exploring (F1 / View, decided in hud()).
    let hide = (on && screen.active && !p.menu) || !shown.0;
    if hide != *hud_hidden {
        *hud_hidden = hide;
        for parent in &field_hud {
            c.entity(parent.parent()).try_insert(if hide { Visibility::Hidden } else { Visibility::Inherited });
        }
    }
    if on && screen.active {
        // Only the latest lines; the full log stays in the battle state. "Forget which move?" is one line, alone (battle_screen::draw);
        // its compare panel is a part of its own (battle_screen::forget_panel).
        let keep = 2;
        for mut text in &mut log {
            let lines: Vec<&str> = text.0.lines().collect();
            if lines.len() > keep {
                text.0 = lines[lines.len() - keep..].join("\n");
            }
        }
    }
    if *last == Some((on, screen.battle.double)) || !screen.active {
        return;
    }
    *last = Some((on, screen.battle.double));
    let panel_color = super::ui_tokens::BATTLE_GROUND;
    let card_color = super::ui_tokens::BATTLE_CARD_FILL;
    let text_color = super::ui_tokens::BATTLE_INFO_FILL;
    // The cards by the one rule of their layout (battle_screen::card_geometry): a single battle's two, or a double battle's four,
    // over the stage or on the flat panel.
    let geo = battle_screen::card_geometry(on, screen.battle.double);
    for (mut node, _) in &mut images {
        node.display = if on { Display::None } else { Display::Flex };
        node.width = px(geo.image);
        node.height = px(geo.image);
    }
    for (part, kind) in &parts {
        let Ok((mut node, mut bg, ..)) = boxes.get_mut(part) else { continue };
        match kind {
            battle_screen::CardPart::Card(_) => {
                node.padding = UiRect::all(px(geo.pad));
                node.align_items = battle_screen::card_align(on);
                bg.0 = card_color;
            }
            battle_screen::CardPart::Half(_) => {
                node.width = geo.half_width;
                node.row_gap = px(geo.gap);
            }
            battle_screen::CardPart::Row => {
                node.height = if on { Val::Auto } else { px(battle_screen::ROW_H) };
                node.justify_content = if on { JustifyContent::SpaceBetween } else { JustifyContent::Default };
            }
        }
    }
    for (mut node, mut bg) in &mut panel {
        bg.0 = if on { panel_color.with_alpha(0.) } else { panel_color };
        node.padding = if on { UiRect { bottom: px(super::ui_tokens::BATTLE_STAGE_BOTTOM), ..UiRect::all(px(20)) } } else { UiRect::all(px(28)) };
        // Over the stage the text box is pushed down by an auto margin, and the layout then leaves out the
        // column's gaps (the buttons sat against the text box and too high): the room is the text box's
        // own bottom margin instead.
        node.row_gap = px(if on { 0. } else { 12. });
    }
    for (mut node, _, _, header, subtitle, status) in &mut boxes {
        if header || subtitle || status {
            node.display = if on { Display::None } else { Display::Flex };
        }
    }
    // The battle text's box: the fill and the padding are the box's, so the text never touches its edge.
    for (mut node, mut bg) in &mut log_box {
        node.flex_grow = if on { 0. } else { 1. };
        node.margin = if on { UiRect { top: Val::Auto, bottom: px(super::ui_tokens::BATTLE_STAGE_GAP), ..default() } } else { UiRect::ZERO };
        node.padding = battle_screen::log_box_padding(on);
        bg.0 = if on { text_color.with_alpha(super::ui_tokens::BATTLE_GLASS) } else { Color::NONE };
    }
}

#[cfg(test)]
mod tests {
    /// OWNER 12-30: at a battle's end the camera cuts. The foe fainting (it stands no longer), and a line beginning to be told,
    /// are moved over to, not cut to.
    #[test]
    fn a_question_or_a_list_over_the_battle_holds_the_view() {
        let mut screen = battle_screen::Screen::new(false);
        assert!(!question_stands(&screen), "under the move buttons the waiting views play");
        screen.bag = Some(Default::default());
        assert!(question_stands(&screen));
        screen.bag = None;
        screen.use_next = Some(battle_screen::UseNext { cursor: 0, answer: None, first: 0, shift: false });
        assert!(question_stands(&screen));
    }

    #[test]
    fn after_a_faint_the_standing_view_holds() {
        assert!(!side_down(&[false; 4], 2, false));
        assert!(side_down(&[false, true, false, false], 2, false), "the wild one has fainted: no new angle through the Exp.");
        assert!(side_down(&[true, false, false, false], 2, false), "and one's own, through the question");
        assert!(!side_down(&[false, true, false, false], 4, false), "a double with one of two left goes on");
        assert!(side_down(&[false, true, false, true], 4, false));
        assert!(!side_down(&[true, false, false, false], 2, true), "the Safari Game has no Pokemon of the player's");
    }

    // ---- The view after a faint (BUG-5e1a7c3b): the single battle's home is kept ----

    type Drawn3 = (Vec3, Vec3, f32);

    /// Made-up: a picture of a single battle with an own one and a foe of these heights standing (none: not on its spot).
    fn said(own: Option<f32>, foe: Option<f32>) -> super::HomeSaid {
        let layout = super::Layout::SINGLE;
        let body = |b: usize, h: f32| super::seen_body(layout.battler(b), super::half_width(h), h);
        let standing = [own.map(|h| body(0, h)), foe.map(|h| body(1, h))];
        super::HomeSaid {
            spots: [layout.battler(0), layout.battler(1)],
            world: [layout.battler(0), layout.battler(1)],
            standing,
            drawn: standing,
            red: super::seen_body(layout.person(0), super::PERSON_RADIUS, 1.6),
            red_seen: true,
            by: Vec::new(),
            safe: battle_waiting::Safe { aspect: 16. / 9., bottom: 0.649, cards: [(0., 0.3, 0.17), (0.7, 1., 0.17)] },
            row_view: (super::STAGE + Vec3::new(0., 3., 9.), super::STAGE + Vec3::new(0., 0.8, 0.)),
        }
    }

    #[derive(Default)]
    struct Home {
        kept: super::HomeKept,
        glide: crate::camera_glide::Glide<super::HomeSubject>,
        outdoor: Option<super::Outdoor>,
    }

    impl Home {
        fn picture(&mut self, said: &super::HomeSaid, telling: bool) -> Drawn3 {
            super::home_step(&mut self.kept, &mut self.glide, said, self.outdoor.as_mut(), super::Frame::STAGE, telling, Some(0.), 1. / 60.).0
        }
        fn pictures(&mut self, n: usize, said: &super::HomeSaid, telling: bool) -> Vec<Drawn3> {
            (0..n).map(|_| self.picture(said, telling)).collect()
        }
    }

    fn all_as(first: Drawn3, later: &[Drawn3], what: &str) {
        for (i, v) in later.iter().enumerate() {
            // (the stage stands 4 km off, where one step of an f32 is a quarter of a millimetre: a millimetre is the same view)
            assert!(v.0.distance(first.0) < 1e-3 && v.1.distance(first.1) < 1e-3 && (v.2 - first.2).abs() < 1e-5, "{what}: picture {i} is {v:?}, not {first:?}");
        }
    }

    #[test]
    fn the_view_that_stood_when_the_foe_fell_is_kept() {
        let mut home = Home::default();
        let before = home.pictures(60, &said(Some(2.02), Some(0.53)), true);
        all_as(before[0], &home.pictures(540, &said(Some(2.02), None), true), "the foe gone");
    }

    #[test]
    fn a_breathing_body_moves_no_view() {
        let mut home = Home::default();
        let first = home.picture(&said(Some(2.02), Some(0.53)), true);
        for gone in [false, true] {
            for i in 0..600 {
                let mut now = said(Some(2.02), (!gone).then_some(0.53));
                let swing = (i as f32 / 30.).sin();
                for body in now.drawn.iter_mut().flatten() {
                    (body.reach, body.top) = (1.1 + 0.3 * swing, body.top + 0.05 * swing);
                }
                all_as(first, &[home.picture(&now, true)], "a breathing body");
            }
        }
    }

    #[test]
    fn a_body_that_leaves_tells_nothing_and_one_that_stands_does() {
        for left in [said(Some(1.0), None), said(None, Some(0.53))] {
            let mut home = Home::default();
            let first = home.picture(&said(Some(1.0), Some(0.53)), true);
            all_as(first, &home.pictures(120, &left, true), "one left (a faint, a catch, a recall, an absence)");
        }
        let mut home = Home::default();
        let first = home.picture(&said(Some(1.0), Some(0.53)), true);
        home.pictures(30, &said(Some(1.0), None), true);
        let next = home.picture(&said(Some(1.0), Some(2.4)), true);
        let settled = home.pictures(120, &said(Some(1.0), Some(2.4)), true)[119];
        assert!(settled.0.distance(first.0) > 0.1, "another stands: told anew, {settled:?}");
        assert!(next.0.distance(first.0) < settled.0.distance(first.0) / 15. + 1e-4, "and moved over to: {next:?}");
    }

    fn grass(x: f32, z: f32) -> [[[f32; 3]; 3]; 2] {
        let s = super::STAGE;
        let at = |dx: f32, y: f32| [s.x + x + dx, s.y + y, s.z + z];
        [[at(-0.5, 0.), at(0.5, 0.), at(0.5, 1.4)], [at(-0.5, 0.), at(0.5, 1.4), at(-0.5, 1.4)]]
    }

    /// A made field with a tuft on every cell asked for, about the stage.
    fn meadow(tuft_on: impl Fn(i32, i32) -> bool) -> super::Outdoor {
        let mut sight = super::Sight::default();
        for x in -30..=30 {
            for z in -30..=30 {
                if tuft_on(x, z) {
                    let at = super::STAGE + Vec3::new(x as f32, 0., z as f32);
                    sight.add_grass(&grass(x as f32, z as f32), at, super::STAGE);
                }
            }
        }
        super::Outdoor { tall: [0.7; 2], watching: Vec::new(), eases: Default::default(), sight, floor: super::STAGE.y, seen: Default::default(), cleared: Vec::new() }
    }

    #[test]
    fn on_a_meadow_the_kept_view_is_one_the_field_passed() {
        // (where home would stand on an open floor: a tuft on that very cell)
        let open = Home::default().picture(&said(Some(1.0), Some(0.53)), true);
        let at = open.0 - super::STAGE;
        let mut home = Home { outdoor: Some(meadow(|x, z| (x, z) == (at.x.round() as i32, at.z.round() as i32))), ..Default::default() };
        let now = said(Some(1.0), Some(0.53));
        let first = home.picture(&now, true);
        assert!(first.0.distance(open.0) > 0.3, "the eye leaves the tuft: {first:?}");
        all_as(first, &home.pictures(120, &said(Some(1.0), None), true), "the foe gone on a meadow");
    }

    #[test]
    fn where_no_turn_passes_the_row_s_own_view_stands() {
        let mut home = Home { outdoor: Some(meadow(|_, _| true)), ..Default::default() };
        let now = said(Some(1.0), Some(0.53));
        let want = (now.row_view.0, now.row_view.1, super::FOV_Y_DEGREES.to_radians());
        all_as(want, &[home.picture(&now, true)], "tufts all round");
        all_as(want, &home.pictures(120, &said(Some(1.0), None), true), "and after the faint");
    }

    #[test]
    fn the_grass_a_wide_body_reaches_into_is_not_drawn() {
        let mut home = Home { outdoor: Some(meadow(|_, _| true)), ..Default::default() };
        let now = said(Some(2.02), Some(0.53));
        home.picture(&now, true);
        let stands: Vec<super::Stand> = (0..2).filter_map(|b| now.standing[b].map(|body| super::Stand { feet: now.world[b], height: body.top, radius: body.reach })).collect();
        let under = home.outdoor.as_ref().unwrap().sight.grass_on(&crate::battle_sight::cells_under(&stands));
        let cleared = home.outdoor.as_ref().unwrap().cleared.clone();
        assert!(!under.is_empty() && under.iter().all(|p| cleared.iter().any(|c| c.distance(*p) < 0.01)), "{} of {} cleared", cleared.len(), under.len());
        home.picture(&said(Some(0.4), Some(0.53)), true);
        let after = home.outdoor.as_ref().unwrap().cleared.clone();
        assert!(cleared.iter().all(|p| after.contains(p)), "none stands up again");
    }

    #[test]
    fn a_single_battle_s_home_is_not_blended_with_the_arc_s_table() {
        let (old, now) = ((Vec3::new(0., 3., 9.), Vec3::ZERO), (Vec3::new(2., 1., 4.), Vec3::Y));
        assert_eq!(super::arc_blend(false, 0., old, now), now, "a single battle");
        assert_eq!(super::arc_blend(true, 0., old, now), old, "a double's blend starts at the old table's view");
        assert_eq!(super::arc_blend(true, 1., old, now), now);
    }

    #[test]
    fn the_lens_never_changes_alone() {
        let own = super::battle_seen::HOME_FOV;
        let twelve = 12_f32.to_radians();
        let ways: Vec<f32> = (0..=20).map(|i| i as f32 / 20.).chain((0..=20).rev().map(|i| i as f32 / 20.)).collect();
        let lens = |away: f32| super::drawn_lens(None, own, away, away > 0.001);
        for w in ways.windows(2) {
            assert!((lens(w[1]) - lens(w[0])).abs() <= twelve * (w[1] - w[0]).abs() + 1e-4, "eye moved {} of its way, lens {} degrees", w[1] - w[0], (lens(w[1]) - lens(w[0])).to_degrees());
        }
        assert!((lens(0.) - own).abs() < 1e-5 && (lens(1.) - super::FOV_Y_DEGREES.to_radians()).abs() < 1e-5);
    }

    /// The director plays `beats` to the battle's leaving (or 900 pictures); `gone`: the spot a catch or a flight empties. Every picture
    /// of home, from the first of the choice to the last, is one view.
    fn one_view_to_the_end(beats: Vec<super::super::battle_director::Beat>, gone: Option<usize>, what: &str) {
        use super::super::battle_director::{Beat, Player};
        let mut p = Player::default();
        p.begin(vec![Beat::Choose]);
        p.step(0.05, false, false);
        let mut home = Home::default();
        let heights = [2.02, 0.53];
        let first = home.picture(&said(Some(heights[0]), Some(heights[1])), !p.waiting_views_play());
        p.chosen(beats);
        for i in 0..900 {
            let left = p.step(1. / 60., i % 90 == 89, false).is_some();
            let stands: [Option<f32>; 2] = std::array::from_fn(|b| (p.stands(b) && !(gone == Some(b) && i > 30)).then_some(heights[b]));
            let telling = !p.waiting_views_play() || side_down(&p.gone, 2, false);
            all_as(first, &[home.picture(&said(stands[0], stands[1]), telling)], &format!("{what}, picture {i}, {}", p.standing_at()));
            if left {
                return;
            }
        }
    }

    fn fall(side: u8) -> Vec<super::super::battle_director::Beat> {
        super::super::battle_director::turn_beats(&[firered_native_prototype::show::ShowEvent::FaintAnimation { side }], false, "", true)
    }

    fn then(mut beats: Vec<super::super::battle_director::Beat>, lines: &[&str], end: super::super::battle_director::Beat) -> Vec<super::super::battle_director::Beat> {
        beats.extend(lines.iter().map(|l| super::super::battle_director::Beat::Page((*l).into(), false)));
        beats.push(end);
        beats
    }

    #[test]
    fn won_wild_the_view_of_both_stands_from_the_fall_to_the_black() {
        use super::super::battle_director::Beat;
        one_view_to_the_end(then(fall(1), &["Wild RATTATA fainted!", "SNORLAX gained\n24 EXP. Points!"], Beat::Return), None, "won, a wild one");
    }

    #[test]
    fn won_trainer_the_view_of_both_stands_until_the_beaten_trainer_s_cut() {
        use super::super::battle_director::Beat;
        one_view_to_the_end(then(fall(1), &["Foe's ZUBAT fainted!", "PLAYER defeated\nLASS JOCELYN!"], Beat::Return), None, "won, a trainer's last");
    }

    #[test]
    fn between_two_of_a_trainer_s_the_view_stands_until_the_next_one_stands() {
        use super::super::battle_director::Beat;
        one_view_to_the_end(then(fall(1), &["Foe's ZUBAT fainted!", "BLUE is about to use\nPIDGEOTTO."], Beat::Choose), None, "between two");
    }

    #[test]
    fn own_faint_the_view_of_both_stands_through_the_question_and_the_list() {
        use super::super::battle_director::Beat;
        one_view_to_the_end(then(fall(0), &["SNORLAX fainted!", "Use next POKéMON?"], Beat::Choose), None, "one's own");
    }

    #[test]
    fn lost_the_view_stands_to_the_black() {
        use super::super::battle_director::Beat;
        one_view_to_the_end(then(fall(0), &["SNORLAX fainted!", "PLAYER is out of\nusable POKéMON!"], Beat::Return), None, "lost");
    }

    /// BUG-5e1a7c3b's two cases the films still owe, on the beats a turn's events make: two falls one after the other, both of one
    /// turn, and one's own last faint. One view from the first of the choice to the leaving.
    #[test]
    fn two_of_a_trainer_s_fall_one_after_the_other_and_no_view_starts_at_either_fall() {
        use super::super::battle_director::turn_beats;
        use firered_native_prototype::show::ShowEvent;
        let faint = |side| ShowEvent::FaintAnimation { side };
        let next = ShowEvent::SwitchInAnim { side: 1, name: "ZUBAT".into(), species: "ZUBAT".into(), level: 10, hp: 20, max: 20, status: 0, ball: 4, form: None };
        one_view_to_the_end(turn_beats(&[faint(1), next, faint(1)], true, "", true), None, "two of a trainer's");
    }

    #[test]
    fn both_fall_in_one_turn_and_the_view_that_stood_is_kept() {
        use super::super::battle_director::turn_beats;
        use firered_native_prototype::show::ShowEvent;
        let faint = |side| ShowEvent::FaintAnimation { side };
        one_view_to_the_end(turn_beats(&[faint(1), faint(0)], true, "", true), None, "the foe, then one's own");
    }

    #[test]
    fn one_s_own_last_falls_and_the_view_stands_to_the_leaving() {
        use super::super::battle_director::turn_beats;
        use firered_native_prototype::show::ShowEvent;
        one_view_to_the_end(turn_beats(&[ShowEvent::FaintAnimation { side: 0 }], true, "", true), None, "one's own last");
    }

    #[test]
    fn fled_the_view_stands_from_got_away_to_the_black() {
        use super::super::battle_director::Beat;
        one_view_to_the_end(then(Vec::new(), &["Got away safely!"], Beat::Return), None, "fled");
    }

    #[test]
    fn caught_the_view_of_both_stands_after_the_click() {
        use super::super::battle_director::Beat;
        one_view_to_the_end(then(Vec::new(), &["Gotcha!\nRATTATA was caught!"], Beat::Return), Some(1), "caught");
    }

    #[test]
    fn the_foe_fled_the_view_of_both_stands() {
        use super::super::battle_director::Beat;
        one_view_to_the_end(then(Vec::new(), &["Wild ABRA fled!"], Beat::Return), Some(1), "the foe fled");
    }

    /// BUG-5e1a7bb6 (program 98): under the move buttons RED stood alone for three seconds. A waiting clip was judged from its eye told
    /// from the stage's origin against bodies standing in the world, 4000 m off: whichever way the clip looked decided it.
    #[test]
    fn a_waiting_clip_is_judged_where_its_bodies_stand() {
        let layout = super::Layout::SINGLE;
        let near = super::seen_body(layout.battler(0), 0.4, 1.0);
        let feet = layout.battler(0) - super::STAGE;
        let toward = |from: Vec3| (feet + Vec3::new(0., 0.5, 0.) - from).normalize().to_array();
        let at = feet + Vec3::new(0., 0.6, 5.);
        let on = super::clip_view(battle_waiting::Pose { eye: at.to_array(), forward: toward(at), fov: super::battle_seen::HOME_FOV });
        assert!(super::battle_seen::waiting_may_show(on, false, Some(near), None, None, &[], super::home_safe()), "a clip on the Pokemon is shown");
        let diagonal = [std::f32::consts::FRAC_1_SQRT_2, 0., std::f32::consts::FRAC_1_SQRT_2];
        let away = super::clip_view(battle_waiting::Pose { eye: at.to_array(), forward: diagonal, fov: super::battle_seen::HOME_FOV });
        assert!(!super::battle_seen::waiting_may_show(away, false, Some(near), None, None, &[], super::home_safe()), "no Pokemon stands in it");
    }

    /// BUG-5e1a7c58: RAGE's records place the camera and are told from home all the same; a move that brings a view of its own is not.
    #[test]
    fn a_made_move_that_places_the_camera_is_told_from_home_too() {
        use firered_native_prototype::made_move::Made;
        let made = || Made::parse(&format!(r#"{{"format":1,"move":{{"rate":60,"end":160,"steps":[
            {{"at":0,"to":0,"do":"camera_reset"}},{{"at":25,"to":74,"do":"camera_pos","relative":1,"pos":[0,50,80],"look":[0,0,0],"fov":30}}]}},"files":{{}}}}"#)).unwrap();
        assert!(super::told_from_home(Some(&made())));
        let mut brought = made();
        brought.view = Some(Default::default());
        assert!(!super::told_from_home(Some(&brought)));
    }

    /// Design 12-28 test 4: a made move with only `camera_reset`, and a bar's beat, are shown from home as it stands.
    #[test]
    fn a_move_with_no_camera_and_a_falling_bar_are_seen_from_home() {
        use firered_native_prototype::made_move::Made;
        let made = |steps: &str| Made::parse(&format!(r#"{{"format":1,"move":{{"format":1,"move":1,"game":"letsgo","rate":60,"end":60,"steps":[{steps}]}},"files":{{}}}}"#)).unwrap();
        let reset = made(r#"{"at":0,"to":0,"do":"camera_reset"}"#);
        assert!(super::told_from_home(Some(&reset)), "a reset places no camera");
        let placed = made(r#"{"at":0,"to":0,"do":"camera_to","who":1,"node":5,"pos":[0,0,100],"look":[0,0,0]}"#);
        assert!(super::told_from_home(Some(&placed)), "a made move that places the camera starts and ends at home too");
        let still = (bevy::math::Vec3::X, bevy::math::Vec3::Y);
        let turning = (bevy::math::Vec3::Z, bevy::math::Vec3::Y);
        assert_eq!(super::from_home((still, turning), true), still, "a bar falls in home as it stands");
        assert_eq!(super::from_home((still, turning), false), turning, "the battle only waits");
    }

    /// Design 12-28 test 7: the clips are fitted again when someone comes out or falls.
    #[test]
    fn the_clips_are_fitted_again_when_someone_comes_out_or_falls() {
        let shape = [0, 0, 1, 1280, 720, 0];
        let key = |stand: [bool; 2]| super::clips_key(&[0.3, 2.0, 1.6], &stand, shape);
        assert_ne!(key([true, true]), key([false, true]), "the own one in its ball");
        assert_ne!(key([true, true]), key([true, false]), "the foe fallen");
    }

    /// Design 12-28 test 10: the legendaries' track is at its frame 0 at the first picture the camera draws of the arena.
    #[test]
    fn the_legendaries_track_begins_when_its_picture_is_first_seen() {
        let mut from = None;
        for now in [10., 10.5, 11.] {
            assert_eq!(super::legend_begins(&mut from, now, true), now, "covered: still at its beginning");
        }
        assert_eq!(super::legend_begins(&mut from, 11.5, false), 11.5);
        assert_eq!(super::legend_begins(&mut from, 12., false), 11.5, "its clock runs from the first picture");
    }

    /// DRAGONITE hovers in its idle: the battle's views took it to be as tall as it rests and its head left the frame.
    /// (height, the model's own reach): VENUSAUR, SNORLAX, ONIX, GYARADOS and a WAILORD-sized one, the widest and longest.
    const BIG: [(f32, f32); 5] = [(1.79, 1.43), (2.02, 1.18), (2.2, 1.49), (2.2, 3.26), (2.2, 2.6)];
    const SMALL: (f32, f32) = (0.36, 0.25);

    #[test]
    fn a_place_s_own_haze_is_not_written_over_on_the_field() {
        use bevy::pbr::FogFalloff;
        let said = |falloff: Option<FogFalloff>| format!("{falloff:?}");
        let of = |start, end| said(Some(FogFalloff::Linear { start, end }));
        // (cleared, the far stage, a battle, the place has a haze where the player stands)
        assert!(super::stage_fog(false, false, false, true).is_none(), "out of battle the forest's distances stay");
        assert_eq!(said(super::stage_fog(false, false, false, false)), of(28., 120.), "the field's own elsewhere");
        assert_eq!(said(super::stage_fog(false, false, true, true)), of(28., 120.), "a battle in the forest comes with its own");
        assert_eq!(said(super::stage_fog(false, true, true, true)), of(60., 260.), "and on the far stage");
        assert_eq!(said(super::stage_fog(true, false, true, true)), of(1e6, 2e6), "a move clears it");
        assert!(super::stage_fog(false, false, false, true).is_none(), "the battle over, the haze is the place's again");
    }

    #[test]
    fn no_battle_view_has_its_eye_in_a_drawn_body() {
        use super::{close_view, fits, front_view, kept_out, side_view, Body, Drawn, Layout, PERSON_RADIUS};
        let layout = Layout { double: false, pair: false, frame: super::Frame::STAGE };
        let mut held = 0;
        for big in BIG {
            for big_side in 0..2 {
                let sizes = if big_side == 0 { [big, SMALL] } else { [SMALL, big] };
                let mut drawn: Vec<Drawn> = (0..2).map(|b| Drawn { feet: layout.battler(b), reach: sizes[b].1, top: sizes[b].0, stands_by: false }).collect();
                drawn.extend((0..2).map(|i| Drawn { feet: layout.person(i), reach: PERSON_RADIUS, top: 1.7, stands_by: false }));
                for user in 0..2 {
                    let (at, other, h) = (layout.battler(user), layout.battler(user ^ 1), sizes[user].0);
                    let beside: Vec<Body> = vec![Body::new(other, sizes[user ^ 1].0, Some(sizes[user ^ 1].1))];
                    let views = [
                        ("front", front_view(at, other, h)),
                        ("close", close_view(at, other, h)),
                        ("side", side_view(Body::new(at, h, Some(sizes[user].1)), other, &beside, None)),
                        ("home", (layout.eye(), layout.aim())),
                    ];
                    // Each view as it stands, then with one more body drawn at its own eye: whatever the places are, the rule is put to use.
                    for ((name, (eye, look)), planted) in views.into_iter().flat_map(|v| [(v, false), (v, true)]) {
                        let mut drawn = drawn.clone();
                        if planted {
                            let feet = eye.with_y(layout.battler(0).y);
                            drawn.push(Drawn { feet, reach: PERSON_RADIUS, top: eye.y - feet.y + 0.3, stands_by: false });
                        }
                        held += usize::from(planted && drawn.iter().any(|d| d.holds(eye)));
                        let keep = [(at, h)];
                        let (e, l) = kept_out(eye, look, &drawn, &keep, None);
                        assert!(e.is_finite() && l.is_finite());
                        for (i, d) in drawn.iter().enumerate() {
                            assert!(!d.holds(e), "{name} of battler {user}, sizes {sizes:?}: the eye {e} is within a hand of body {i} at {}", d.feet);
                        }
                        if (e, l) != (eye, look) {
                            assert!(fits(e, l, &keep, None), "{name} of battler {user}, sizes {sizes:?}: the moved view does not hold its subject whole");
                        }
                    }
                }
            }
        }
        assert!(held > 0, "no view stood in a body to begin with: the test holds nothing");
    }

    /// COMET PUNCH: a body at the edge of the view threw the camera to another place and back, a picture at a time.
    #[test]
    fn a_moved_view_keeps_its_place_while_it_stays_free() {
        use super::{kept_held, Drawn, Held};
        let (eye, look, subject) = (Vec3::new(0., 1., 6.), Vec3::new(0., 0.8, 0.), (Vec3::ZERO, 1.6));
        let body = |z: f32| [Drawn { feet: Vec3::new(0., 0., z), reach: 0.6, top: 1.7, stands_by: false }];
        let mut held = Held::default();
        let dt = 1. / 60.;
        let moved = kept_held(&mut held, dt, eye, look, &body(6.), &[subject], None);
        assert_ne!(moved.0, eye, "a body holds the eye");
        for z in [3., 6., 3., 6., 3.] {
            assert_eq!(kept_held(&mut held, dt, eye, look, &body(z), &[subject], None), moved, "the body at {z}");
        }
        for _ in 0..61 {
            kept_held(&mut held, dt, eye, look, &body(3.), &[subject], None);
        }
        assert_eq!(kept_held(&mut held, dt, eye, look, &body(3.), &[subject], None), (eye, look), "long free: back");
        assert_ne!(kept_held(&mut held, dt, eye, look, &body(6.), &[subject], None).0, eye);
        let cut = Vec3::new(4., 1., 4.);
        assert_eq!(kept_held(&mut held, dt, cut, look, &body(3.), &[subject], None), (cut, look), "another view is taken as it is");
    }

    /// CLEFAIRY and SNORLAX: the surface lies far past the bones, and a quarter metre did not reach it.
    #[test]
    fn a_body_is_measured_by_its_model_not_by_a_fixed_skin() {
        use super::{body_of, SKIN};
        let bones = |x: f32| [Vec3::new(x - 0.1, 0.3, 0.), Vec3::new(x + 0.1, 0.8, 0.)];
        let (reach, top) = body_of(&bones(0.), Vec3::ZERO, Some((0.7, 1.2)));
        assert!((reach - 0.7).abs() < 0.001 && (top - 1.5).abs() < 0.001, "{reach} {top}");
        let (leapt, _) = body_of(&bones(0.8), Vec3::ZERO, Some((0.7, 1.2)));
        assert!((leapt - 1.5).abs() < 0.001, "carried with its bones: {leapt}");
        assert_eq!(body_of(&bones(0.), Vec3::ZERO, None), (0.1 + SKIN, 0.8 + SKIN));
    }

    /// BUG-5e1a7c54: a body that turns reaches the eye on one picture and not on the next; the move's view stays where it was put.
    #[test]
    fn a_move_told_from_home_keeps_one_view_while_its_body_turns() {
        use super::{kept_out, told_view, Drawn};
        let (eye, look, subject) = (Vec3::new(0., 1.5, 4.), Vec3::new(0., 0.8, 0.), (Vec3::ZERO, 1.6));
        // (the user at the eye: a leg out on the odd pictures, in on the even)
        let turning = |picture: usize| [Drawn { feet: Vec3::new(0., 0., 3.), reach: if picture % 2 == 0 { 0.4 } else { 1.2 }, top: 1.7, stands_by: false }];
        let asked_each_time: Vec<_> = (0..4).map(|n| kept_out(eye, look, &turning(n), &[subject], None)).collect();
        assert_ne!(asked_each_time[0], asked_each_time[1], "the body must be one that spoils on some pictures only");
        let mut held = None;
        let first = told_view(&mut held, Some(7), || kept_out(eye, look, &turning(1), &[subject], None));
        for picture in 0..22 {
            assert_eq!(told_view(&mut held, Some(7), || kept_out(eye, look, &turning(picture), &[subject], None)), first, "picture {picture}");
        }
        // The next look chooses its own.
        assert_eq!(told_view(&mut held, Some(8), || kept_out(eye, look, &turning(0), &[subject], None)), (eye, look));
    }

    /// Three Island's Bikers: the camera stood behind two of the onlookers, their backs across the picture.
    #[test]
    fn no_battle_view_looks_through_somebody_who_stands_by() {
        use super::{kept_out, Drawn, PERSON_RADIUS};
        let (eye, look, subject) = (Vec3::new(0., 1.5, 6.), Vec3::new(0., 0.8, 0.), (Vec3::ZERO, 1.6));
        let one = |z: f32, stands_by| Drawn { feet: Vec3::new(0., 0., z), reach: PERSON_RADIUS, top: 1.7, stands_by };
        for z in [3., 5.6, 6.] {
            let drawn = [one(z, true)];
            let (e, l) = kept_out(eye, look, &drawn, &[subject], None);
            let through = (1..32).any(|i| { let p = e.lerp(subject.0 + Vec3::Y * 0.8, i as f32 / 32.); (p.x.hypot(p.z - z) < PERSON_RADIUS) && p.y > 0. && p.y < 1.7 });
            assert!(!through && !drawn[0].holds(e), "an onlooker at {z}: the eye {e} still stands in them or looks through them at {l}");
            assert_ne!(e, eye);
        }
        // a battler or a trainer in the line has rules of its own: only the eye is kept out of him
        assert_eq!(kept_out(eye, look, &[one(3., false)], &[subject], None), (eye, look));
    }

    #[test]
    fn a_hovering_models_head_is_in_the_battles_view() {
        use bevy::prelude::Vec3;
        let tall = super::subject_height(2.2, 0.6);
        assert!((tall - 2.8).abs() < 1e-5, "{tall}");
        let (eye, look) = super::close_view(Vec3::ZERO, Vec3::new(0., 0., 5.), tall);
        assert!(super::fits(eye, look, &[(Vec3::ZERO, 2.8)], None));
    }

    /// The wide view stands where its case's numbers put it: today's, until measured ones go in.
    #[test]
    fn the_wide_view_stands_by_its_case_s_numbers() {
        let double = super::Layout { double: true, ..super::Layout::SINGLE };
        for (layout, eye, look) in [(super::Layout::SINGLE, [0.9, 1.5, 5.6], [-0.1, 0.45, -1.0]), (double, [0., 1.5, 5.6], [0., 0.45, -1.0])] {
            // The numbers are written in the stage's frame; `eye` and `aim` are those points laid in the world.
            let wide = layout.wide();
            assert!((wide.eye() - bevy::prelude::Vec3::from(eye)).length() < 1e-5, "{:?}", wide.eye());
            assert!((wide.look - bevy::prelude::Vec3::from(look)).length() < 1e-5, "{:?}", wide.look);
            assert_eq!((layout.eye(), layout.aim()), (layout.frame.world(wide.eye()), layout.frame.world(wide.look)));
            assert_eq!(layout.wide().lens, 42.);
        }
    }

    /// Beat 6 on the made lab: the rival's battle stands on the lab's own floor, from whichever cell of his line RED is stopped on. It runs
    /// where FR3D_WORLD_ZONES names a made world with layers.
    #[test]
    fn the_made_labs_floor_takes_the_rivals_battle() {
        use firered_native_prototype::{Cell, world_zone};
        let Some(folder) = world_zone::setting(std::env::var_os(world_zone::SETTING)) else {
            eprintln!("skipped: {} names no made world", world_zone::SETTING);
            return;
        };
        let world = world_zone::places(Some(&folder), &firered_native_prototype::game_data("world.json"), &|_, n| n.always_there()).unwrap();
        let laid = world.laid.as_deref().expect("the folder holds layers");
        let lab = world.map("lab");
        assert!(lab.indoor, "a room's battle");
        let mut actors = firered_native_prototype::actors::Data::source();
        laid.lay_actors(&mut actors);
        let line: Vec<Cell> = actors.maps["lab"].coords.iter().map(|c| c.at).collect();
        assert!(!line.is_empty(), "the rival's line");
        let walkable = |x: i32, z: i32| lab.terrain_walkable(Cell(x, z));
        let solid = |_: f32, _: f32| false;
        let height = |x: f32, z: f32| world_zone::height_at(lab, x, z).unwrap_or(0.);
        let ground = super::super::battle_strip::Ground { walkable: &walkable, solid: &solid, height: &height };
        let mut wrong: Vec<String> = Vec::new();
        for at in line {
            let red = Vec3::new(at.0 as f32, height(at.0 as f32, at.1 as f32), at.1 as f32);
            // the rival stops him from the north
            let place = super::super::battle_strip::room_place(red, Layout::red_local(false), Vec2::new(0., -1.), false, &ground, (lab.width() as i32, lab.height() as i32));
            let frame = match place {
                super::super::battle_strip::RoomPlace::Fits(f) | super::super::battle_strip::RoomPlace::Recentred(f) => f,
                super::super::battle_strip::RoomPlace::Far => {
                    wrong.push(format!("{at:?}: no room for the row, the far set is shown"));
                    continue;
                }
            };
            for local in SINGLE_SPOTS.into_iter().chain(SINGLE_PEOPLE) {
                let p = frame.world(local);
                let cell = Cell(p.x.round() as i32, p.z.round() as i32);
                if !lab.terrain_walkable(cell) || (height(p.x, p.z) - red.y).abs() > 0.25 {
                    wrong.push(format!("{at:?}: a place of the row on {cell:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// The foe's person between the camera and the user's middle: the view turns until he is not (a single battle, in numbers).
    #[test]
    fn a_move_s_view_shows_its_user_past_the_foe_s_person() {
        let layout = super::Layout::SINGLE;
        let user = super::Body::new(layout.battler(0), 0.4, None);
        let target = super::Body::new(layout.battler(1), 0.7, None);
        let red = super::Body::new(layout.person(0), super::red_height(), Some(super::PERSON_RADIUS));
        let keep = [(user.feet, user.height), (target.feet, target.height), (red.feet, red.height)];
        let (eye, look) = super::main_view(layout.eye(), layout.aim(), &keep, None);
        // (a person stood half way from the camera to the user)
        let mid = eye.lerp(user.feet + bevy::math::Vec3::Y * 0.2, 0.5);
        let person = super::Body::new(bevy::math::Vec3::new(mid.x, user.feet.y, mid.z), 2.2, Some(super::PERSON_RADIUS));
        let hidden = |e: bevy::math::Vec3| [0.5, 0.9].iter().any(|k| person.blocks(e, user.feet + bevy::math::Vec3::Y * user.height * k));
        assert!(hidden(eye), "the person stands before the user in the view at rest");
        let (turned, _) = super::past_the_user(eye, look, &[user, red, person], target, &keep, None);
        assert!(!hidden(turned), "the user is still behind him from {turned:?}");
    }

    /// In an arena a move's view is the one it was: for three users' heights on both sides, with the foe's person and a partner
    /// standing by, the lens's place and distance equal those of the user and RED alone. On the spot the same people move it.
    #[test]
    fn an_arena_s_move_views_are_unchanged_by_who_else_stands_there() {
        let layout = super::Layout::SINGLE;
        let mut moved_on_spot = 0;
        for side in [0, 1] {
            for height in [0.4, 1.0, 2.0] {
                let user = super::Body::new(layout.battler(side), height, None);
                let target = super::Body::new(layout.battler(side ^ 1), 0.7, None);
                let red = super::Body::new(layout.person(0), super::red_height(), Some(super::PERSON_RADIUS));
                let keep = [(user.feet, user.height), (target.feet, target.height), (red.feet, red.height)];
                let main = super::main_view(layout.eye(), layout.aim(), &keep, None);
                // a person halfway between the home eye and the user: what the longer list moves the camera for
                let between = super::Body::new(main.0.lerp(user.feet, 0.5) * bevy::math::Vec3::new(1., 0., 1.), 1.8, Some(super::PERSON_RADIUS));
                let line = super::past_the_user(main.0, main.1, &[user, red], target, &keep, None);
                let arena = super::past_the_user(main.0, main.1, &super::move_blockers(user, red, [between].into_iter(), false), target, &keep, None);
                assert_eq!(arena, line, "side {side}, user {height}");
                assert_eq!(arena.0.distance(layout.aim()), line.0.distance(layout.aim()), "side {side}, user {height}");
                let spot = super::past_the_user(main.0, main.1, &super::move_blockers(user, red, [between].into_iter(), true), target, &keep, None);
                moved_on_spot += usize::from(spot != line);
            }
        }
        assert!(moved_on_spot > 0, "the person in the way moves no view on the spot either: the case shows nothing");
    }

    /// BUG-5e1a7b98: COMET PUNCH only resets the camera, so it is played from the home view, and SNORLAX's own back stood between
    /// that eye and the SNORLAX it punched: neither the fist nor the burst was seen.
    #[test]
    fn a_held_move_s_view_shows_its_target_past_a_big_user() {
        let layout = super::Layout::SINGLE;
        let user = super::Body::new(layout.battler(0), 2.1, None);
        let target = super::Body::new(layout.battler(1), 2.1, None);
        let red = super::Body::new(layout.person(0), super::red_height(), Some(super::PERSON_RADIUS));
        let keep = [(user.feet, user.height), (target.feet, target.height), (red.feet, red.height)];
        let (eye, look) = super::main_view(layout.eye(), layout.aim(), &keep, None);
        let seen = |eye: bevy::math::Vec3| [0.5, 0.9].iter().all(|k| [user, red].iter().all(|b| !b.blocks(eye, target.feet + bevy::math::Vec3::Y * target.height * k)));
        assert!(!seen(eye), "the user hides it from the home view");
        let (turned, at) = super::held_view(eye, look, user, target, red, Vec::new(), false, None);
        assert!(seen(turned), "still hidden from {turned:?}");
        // Side by side, as Let's Go's own view has the two: the user's body hides neither flank of the one it punches.
        let across = (at - turned).cross(bevy::math::Vec3::Y).normalize() * target.radius * 0.7;
        for flank in [across, -across] {
            assert!(!user.blocks(turned, target.feet + flank + bevy::math::Vec3::Y * target.height * 0.5), "a flank is behind the user from {turned:?}");
        }
        assert!(super::fits(turned, at, &keep, None), "all whole");
    }

    /// WOOD HAMMER by a VENUSAUR at a MANKEY: the user's body stood between the main view and the target for the whole move.
    #[test]
    fn a_move_s_view_shows_the_target_past_a_big_user() {
        let layout = super::Layout::SINGLE;
        let target = super::Body::new(layout.battler(1), 0.7, None);
        let red = super::Body::new(layout.person(0), super::red_height(), Some(super::PERSON_RADIUS));
        let seen = |eye: bevy::math::Vec3, blockers: &[super::Body]| [0.5, 0.9].iter().all(|k| blockers.iter().all(|b| !b.blocks(eye, target.feet + bevy::math::Vec3::Y * target.height * k)));
        for (user_height, hidden) in [(2.0, true), (0.4, false)] {
            let user = super::Body::new(layout.battler(0), user_height, None);
            let keep = [(user.feet, user.height), (target.feet, target.height), (red.feet, red.height)];
            let main = super::main_view(layout.eye(), layout.aim(), &keep, None);
            assert_eq!(!seen(main.0, &[user, red]), hidden, "the main view with a user of {user_height}");
            let (eye, look) = super::past_the_user(main.0, main.1, &[user, red], target, &keep, None);
            assert!(seen(eye, &[user, red]), "user {user_height}: the target is still hidden from {eye:?}");
            assert!(super::fits(eye, look, &keep, None), "user {user_height}: all whole");
            assert!(!user.near(eye, 0.3), "the eye is clear of the user");
            if !hidden {
                assert_eq!((eye, look), main, "a view that shows the target stays");
            }
        }
    }

    use super::*;

    #[test]
    fn a_made_zone_s_own_model_is_never_hidden_and_its_piece_goes_whole() {
        // 0 a mesh, 1 its parent, 2 the root
        let chain = || [0u32, 1, 2].into_iter();
        let under = |root: Part| move |e: u32| if e == 2 { root } else { Part::Other };
        assert_eq!(to_hide(chain(), under(Part::ZoneModel), 0), None, "the zone's own ground and banks");
        assert_eq!(to_hide(chain(), under(Part::ZonePiece), 0), Some(2), "a tree goes whole");
        assert_eq!(to_hide(chain(), under(Part::Other), 0), Some(0), "an old map's scenery as before");
        let mut map = firered_native_prototype::Map::empty("route1", vec![".".into()], firered_native_prototype::Cell(0, 0));
        assert!(takes_forced_row(&map));
        map.heights = vec![0.];
        assert!(!takes_forced_row(&map), "a made zone's forced row falls to the arena");
    }

    #[test]
    fn a_fished_battle_crosses_the_shore_with_nothing_set() {
        let mut map = firered_native_prototype::Map::empty("route1", vec![".".into()], firered_native_prototype::Cell(0, 0));
        assert!(stands_on_field(&map, false), "an old map's");
        map.heights = vec![0.];
        assert!(stands_on_field(&map, true), "a made route with the switch: the battle is on it, surfing or not");
        // Step 7: fished facing north from a bank, the hooked Pokemon stands on a water cell.
        // (the bank reaches 3 cells ahead: each place stands by the cell under it, and his own is 2.3 m ahead of RED)
        let water = |_: i32, z: i32| z < -3;
        let sight = Sight::new(Vec::new(), Vec3::ZERO);
        let ground = |_: f32, z: f32| if z.round() < -3. { -0.2 } else { 0. };
        let row = outdoor_row(Vec3::ZERO, Vec2::new(0., -1.), false, false, &[0.7, 0.7], &[0.7; 2], &[], &sight, &|_, _| true, &ground).expect("an open shore has a row");
        assert!(on_cell(&row, false, 1, &water), "the foe is in the water: {:?}", cell_under(row.frame, row.aside[1], false, 1));
        assert!(!on_cell(&row, false, 0, &water), "and his own Pokemon on the bank");
    }

    /// Step 1 of the outdoor camera (D-1815): every made zone by its own kind. A town, route or wood stands on the spot; every cave, room
    /// and gate (the harbour and the S.S. ANNE's deck among them) takes its arena. Over the small world kept with the tests, or the one
    /// FR3D_WORLD_ZONES names.
    #[test]
    fn only_a_made_zone_out_of_doors_fights_on_the_spot() {
        let named = firered_native_prototype::world_zone::setting(std::env::var_os(firered_native_prototype::world_zone::SETTING));
        let kept = std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("tests").join("fixtures").join("made-world");
        let made = firered_native_prototype::world_zone::read(named.as_deref().unwrap_or(&kept)).unwrap();
        let (mut stands, mut arena) = (0, 0);
        for zone in &made.zones {
            let map = zone.map(&made.zones).unwrap();
            let outdoors = matches!(zone.kind.as_str(), "town" | "route" | "wood");
            assert_eq!(stands_on_field(&map, true), outdoors, "{} ({})", zone.zone, zone.kind);
            assert!(!stands_on_field(&map, false), "{}: with nothing set, the arena", zone.zone);
            *(if outdoors { &mut stands } else { &mut arena }) += 1;
        }
        println!("outdoor zones {stands}, arena zones {arena}");
        if named.is_none() {
            assert_eq!((stands, arena), (5, 7));
        }
    }

    /// Step 3 of the outdoor camera on the made world (skipped where FR3D_WORLD_ZONES names none): the designer's five places, in
    /// zone cells. At each a row is found and its home view sees everyone past every face, with nothing close in the picture.
    #[test]
    fn the_five_places_of_the_films_have_a_clear_home_view() {
        use firered_native_prototype::{Cell, world_zone};
        let Some(folder) = world_zone::setting(std::env::var_os(world_zone::SETTING)) else { return };
        let made = world_zone::read(&folder).unwrap();
        // (zone, RED's cell, the way he faces, a trainer battle, the foe's Pokemon's height)
        let places = [
            ("road003", (17, 3), (-1., 0.), true, 0.3),
            ("road001", (8, 33), (0., -1.), false, 0.3),
            ("road024", (13, 28), (-1., 0.), true, 0.5),
            ("town004", (24, 4), (0., -1.), true, 1.1),
            ("road006", (11, 17), (1., 0.), true, 0.3),
        ];
        let mut failed = Vec::new();
        for (zone, (x, z), way, trainer, foe) in places {
            let map = made.zones.iter().find(|m| m.zone == zone).unwrap().map(&made.zones).unwrap();
            let ground = |x: f32, z: f32| {
                let (x, z) = ((x.round() as i32).clamp(0, map.width() as i32 - 1), (z.round() as i32).clamp(0, map.height() as i32 - 1));
                map.heights[z as usize * map.width() + x as usize]
            };
            let red = bevy::math::Vec3::new(x as f32, ground(x as f32, z as f32), z as f32);
            let drawn: Vec<(String, Cell)> = std::iter::once((zone.to_owned(), Cell::default())).chain(map.joined.iter().cloned()).collect();
            let sight = super::Sight::new(world_zone::solid_triangles(&folder, &drawn), red);
            let walkable = |x: i32, z: i32| map.terrain_walkable(Cell(x, z));
            let found = super::outdoor_row(red, bevy::math::Vec2::new(way.0, way.1), false, trainer, &[0.4, foe], &[0.4, foe], &[], &sight, &walkable, &ground);
            println!("{zone} ({x},{z}): {found:?}");
            // (step 5's pieces are tried in the pure tests; here the whole faces stand)
            if found.is_none() {
                failed.push(zone);
            }
        }
        assert!(failed.is_empty(), "no clear home view: {failed:?}");
    }

    /// The design's count, printed and gating nothing: of the outdoor zones' walked cells, each way RED can face, how many host at
    /// the first place, only turned, drawn closer or moved, or take the arena. FR3D_CAMERA_CENSUS=N counts every Nth cell of the
    /// made world FR3D_WORLD_ZONES names (1: all of them; it is long).
    #[test]
    fn the_outdoor_cells_are_counted() {
        use firered_native_prototype::{Cell, world_zone};
        let every: usize = std::env::var("FR3D_CAMERA_CENSUS").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
        let Some(folder) = world_zone::setting(std::env::var_os(world_zone::SETTING)).filter(|_| every > 0) else { return };
        let made = world_zone::read(&folder).unwrap();
        let (mut first, mut moved, mut arena, mut walked) = (0, 0, 0, 0usize);
        for zone in made.zones.iter().filter(|z| matches!(z.kind.as_str(), "town" | "route" | "wood")) {
            let map = zone.map(&made.zones).unwrap();
            let drawn: Vec<(String, Cell)> = std::iter::once((zone.zone.clone(), Cell::default())).chain(map.joined.iter().cloned()).collect();
            let faces = world_zone::solid_triangles(&folder, &drawn);
            let ground = |x: f32, z: f32| {
                let (x, z) = ((x.round() as i32).clamp(0, map.width() as i32 - 1), (z.round() as i32).clamp(0, map.height() as i32 - 1));
                map.heights[z as usize * map.width() + x as usize]
            };
            let walkable = |x: i32, z: i32| map.terrain_walkable(Cell(x, z));
            for z in 0..map.height() as i32 {
                for x in 0..map.width() as i32 {
                    if !walkable(x, z) {
                        continue;
                    }
                    walked += 1;
                    if walked % every != 0 {
                        continue;
                    }
                    let red = bevy::math::Vec3::new(x as f32, ground(x as f32, z as f32), z as f32);
                    let sight = super::Sight::new(faces.iter().copied(), red);
                    for way in [(0., 1.), (0., -1.), (1., 0.), (-1., 0.)] {
                        match super::outdoor_row(red, bevy::math::Vec2::new(way.0, way.1), false, false, &[0.4, 0.3], &[0.4, 0.3], &[], &sight, &walkable, &ground) {
                            Some(row) if !row.moved => first += 1,
                            Some(_) => moved += 1,
                            None => arena += 1,
                        }
                    }
                }
            }
            println!("{}: so far first {first}, moved {moved}, arena {arena}", zone.zone);
        }
        println!("outdoor cells walked {walked}, every {every}th counted each way: first {first}, moved {moved}, arena {arena}");
    }

    /// Arm A: the camera's ground on a made zone holds what stands over it.
    #[test]
    fn a_made_zone_s_tall_things_are_solid() {
        use firered_native_prototype::Cell;
        let mut map = firered_native_prototype::Map::empty("route1", vec!["...".into()], Cell(0, 0));
        (map.cells, map.behaviors) = (vec![0, 1 << 10, 1 << 10], vec![0, 0, 0x10]);
        map.heights = vec![0.5, 0.5, -0.5];
        let tops = HashMap::from([(Cell(1, 0), 2.), (Cell(0, 0), 1.), (Cell(9, 0), 5.), (Cell(-4, 0), 1.2)]);
        // (9,0 is a neighbour's tree past the east edge, against the edge's floor; -4,0 is low ground of the west neighbour)
        assert_eq!(tall_cells(&map, &tops), std::collections::HashSet::from([(1, 0), (9, 0)]), "a wall and a neighbour's tree, not a counter");
    }

    /// BUG-5e1a7c47: a cell with only a ceiling light over it is free to a battle's stage; a wall's is not.
    #[test]
    fn a_cell_under_a_ceiling_light_is_free_to_a_battle_s_stage() {
        use firered_native_prototype::Cell;
        let mut map = firered_native_prototype::Map::empty("gym", vec!["...".into()], Cell(0, 0));
        map.heights = vec![0., 0., 0.];
        let level = |x: f32, y: f32| [[[x - 0.5, y, -0.5], [x - 0.5, y, 0.5], [x + 0.5, y, 0.5]], [[x - 0.5, y, -0.5], [x + 0.5, y, 0.5], [x + 0.5, y, -0.5]]];
        let mut faces = level(1., 0.).to_vec();
        faces.extend(level(1., 4.6)); // the light
        faces.extend(level(2., 0.));
        faces.push([[1.5, 0., 0.5], [2.5, 0., 0.5], [2.5, 4.6, 0.5]]); // the wall's front
        faces.extend(level(2., 4.6));
        let mut tops = HashMap::from([(Cell(1, 0), 4.6), (Cell(2, 0), 4.6)]);
        firered_native_prototype::world_zone::unhang(&mut tops, &faces, |_| Some(0.));
        assert_eq!(tall_cells(&map, &tops), std::collections::HashSet::from([(2, 0)]));
        // two made cells of the standing world with only a hung thing over the floor: Saffron Gym (32,22), Viridian Gym (13,16)
        for (from, to) in [(52., 54.), (1.96, 3.3)] {
            let mut faces = level(1., 0.).to_vec();
            faces.extend(level(1., from));
            faces.extend(level(1., to));
            let mut tops = HashMap::from([(Cell(1, 0), to)]);
            firered_native_prototype::world_zone::unhang(&mut tops, &faces, |_| Some(0.));
            assert!(tall_cells(&map, &tops).is_empty(), "hung from {from} to {to}");
        }
    }

    /// A battle out of doors, wild or a trainer's (the place alone is asked), takes the arena with nothing set; the switch stands it on
    /// the spot; a cave's takes the arena either way.
    #[test]
    fn a_battle_out_of_doors_takes_the_arena_unless_the_spot_is_asked() {
        let set = |args: &[&str]| on_spot_asked(args.iter().map(|a| a.to_string()));
        assert!(!set(&["game.exe", "--battle-keep-wide"]) && set(&["game.exe", "--battles-on-spot"]));
        let mut map = firered_native_prototype::Map::empty("route1", vec![".".into()], firered_native_prototype::Cell(0, 0));
        assert!(stands_on_field(&map, false), "an old map's");
        map.heights = vec![0.];
        assert!(!stands_on_field(&map, false) && !on_the_field(&map), "out of doors with nothing set: the arena");
        assert!(stands_on_field(&map, true), "asked for: on its floor or on the water");
        map.map_type = "MAP_TYPE_UNDERGROUND".into();
        assert!(!stands_on_field(&map, true) && !stands_on_field(&map, false), "a cave: the arena");
    }

    // Changed: the choice was by the kind of place and by names; Let's Go chooses by the ground, and the zone's file says it.
    #[test]
    fn a_made_zone_s_battle_is_fought_in_the_arena_of_its_ground() {
        let arena = |kind: &str, cell: usize, surfing: bool, made: &[&str]| {
            let mut map = firered_native_prototype::Map::empty("place", vec!["..".into()], firered_native_prototype::Cell(0, 0));
            (map.map_type, map.indoor, map.heights) = (kind.into(), kind == "MAP_TYPE_INDOOR", vec![0.; 2]);
            map.arenas = firered_native_prototype::Arenas { names: vec![String::new(), "btl_N_sand".into()], cells: vec![1, 0], water: Some("btl_N_sea".into()), other: Some("btl_N_road".into()) };
            made_arena(&map, cell, surfing, |n| made.contains(&n))
        };
        let all = ["btl_N_grass", "btl_N_road", "btl_N_sand", "btl_N_sea"];
        assert_eq!(arena("MAP_TYPE_ROUTE", 0, false, &all).as_deref(), Some("btl_N_sand"), "the ground he stands on");
        assert_eq!(arena("MAP_TYPE_ROUTE", 1, false, &all).as_deref(), Some("btl_N_road"), "the place's");
        assert_eq!(arena("MAP_TYPE_ROUTE", 0, true, &all).as_deref(), Some("btl_N_sea"));
        assert_eq!(arena("MAP_TYPE_ROUTE", 0, false, &["btl_N_grass", "btl_N_road"]).as_deref(), Some("btl_N_road"), "the ground's is not made");
        assert_eq!(arena("MAP_TYPE_ROUTE", 0, false, &["btl_N_grass"]).as_deref(), Some("btl_N_grass"), "out of doors never the walls");
        assert_eq!(arena("MAP_TYPE_INDOOR", 0, false, &["btl_N_grass"]), None, "a room takes its far set, never grass");
    }

    /// Setup leaves out an arena it could not make: a place whose own are missing is fought in Let's Go's nearest of its kind that is
    /// there, a room in a room's, a cave in a cave's, and only with none of those in the game's drawn far set.
    #[test]
    fn a_place_whose_arena_is_not_made_takes_the_nearest_of_its_kind() {
        let arena = |kind: &str, made: &[&str]| {
            let mut map = firered_native_prototype::Map::empty("place", vec![".".into()], firered_native_prototype::Cell(0, 0));
            (map.map_type, map.indoor, map.heights) = (kind.into(), kind == "MAP_TYPE_INDOOR", vec![0.]);
            map.arenas = firered_native_prototype::Arenas { names: vec![String::new(), "btl_N_nibi".into()], cells: vec![1], water: None, other: Some("btl_N_tokiwa".into()) };
            made_arena(&map, 0, false, |n| made.contains(&n))
        };
        assert_eq!(arena("MAP_TYPE_INDOOR", &["btl_N_grass", "btl_N_cave", "btl_N_indoorB"]).as_deref(), Some("btl_N_indoorB"));
        assert_eq!(arena("MAP_TYPE_INDOOR", &["btl_N_grass", "btl_N_house"]).as_deref(), Some("btl_N_house"), "the next room");
        assert_eq!(arena("MAP_TYPE_UNDERGROUND", &["btl_N_grass", "btl_N_indoorB", "btl_N_cave"]).as_deref(), Some("btl_N_cave"));
        assert_eq!(arena("MAP_TYPE_UNDERGROUND", &["btl_N_grass", "btl_N_mountain"]).as_deref(), Some("btl_N_mountain"), "rock, not grass");
        assert_eq!(arena("MAP_TYPE_ROUTE", &["btl_N_cave", "btl_N_road"]).as_deref(), Some("btl_N_road"), "grass not made: the road");
    }

    /// Under the ground Let's Go stands the cave's own far ring behind its arena, a rock wall to the picture's top; the arena's own
    /// pieces reach no higher than 7 m, so without it black stands behind them. No sky; a room has neither.
    #[test]
    fn a_cave_ring_s_colour_is_its_cliff_pictures_mean() {
        use std::io::Write;
        let ktx = |pixels: &[u8]| {
            let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            z.write_all(pixels).unwrap();
            let data = z.finish().unwrap();
            let mut k = vec![0u8; 104];
            k[12..16].copy_from_slice(&37u32.to_le_bytes());
            k[44..48].copy_from_slice(&3u32.to_le_bytes());
            k[80..88].copy_from_slice(&104u64.to_le_bytes());
            k[88..96].copy_from_slice(&(data.len() as u64).to_le_bytes());
            k.extend(data);
            k
        };
        let (rock, fog) = (ktx(&[10, 20, 30, 255, 30, 40, 50, 255, 200, 200, 200, 0]), ktx(&[250, 250, 250, 255]));
        let json = serde_json::json!({
            "materials": [{"name": "cliff1", "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}},
                          {"name": "fog01", "pbrMetallicRoughness": {"baseColorTexture": {"index": 1}}}],
            "textures": [{"source": 0}, {"source": 1}], "images": [{"bufferView": 0}, {"bufferView": 1}],
            "bufferViews": [{"byteOffset": 0, "byteLength": rock.len()}, {"byteOffset": rock.len(), "byteLength": fog.len()}]
        }).to_string();
        let mut glb = b"glTF".to_vec();
        for n in [2u32, 0, json.len() as u32, 0] {
            glb.extend(n.to_le_bytes());
        }
        glb.extend(json.as_bytes());
        glb.extend([0u8; 8]);
        glb.extend(rock.iter().chain(&fog));
        assert_eq!(super::wall_colour(&glb), Some(Color::srgb_u8(20, 30, 40)));
        assert_eq!(super::wall_colour(b"nothing"), None);
    }

    #[test]
    fn a_cave_arena_has_its_rock_wall_and_no_sky() {
        let stages = read_stages(&serde_json::json!({ "btl_sky": { "path": "sky.glb" }, "btl_N_cave": { "path": "cave.glb", "far": "wall.glb" },
            "btl_N_caveH": { "path": "caveh.glb", "far": "wallh.glb" }, "btl_N_mountain": { "path": "rock.glb", "far": "peaks.glb" } }));
        let of = |name, set| stage_scenes(&stages, name, set).map(String::as_str).collect::<Vec<_>>();
        assert_eq!(of("btl_N_cave", FarSet::Cave), ["cave.glb", "wall.glb"]);
        assert_eq!(of("btl_N_caveH", FarSet::Cave), ["caveh.glb", "wallh.glb"]);
        assert_eq!(of("btl_N_cave", FarSet::Room), ["cave.glb"]);
        assert_eq!(of("btl_N_mountain", FarSet::Cave), ["rock.glb"], "a mountain's ring stands under the sky only");
    }

    /// A made gym or cave is fought in its arena with no sky over it.
    #[test]
    fn only_an_arena_under_the_open_sky_has_the_sky() {
        let ringed = read_stages(&serde_json::json!({ "btl_sky": { "path": "sky.glb" }, "btl_N_grass": { "path": "grass.glb", "far": "ring.glb" } }));
        let of = |set| stage_scenes(&ringed, "btl_N_grass", set).map(String::as_str).collect::<Vec<_>>();
        assert_eq!(of(FarSet::Outdoor), ["grass.glb", "ring.glb", "sky.glb"], "the arena's far ring stands where its sky does");
        assert_eq!(of(FarSet::Cave), ["grass.glb"]);
        let stages = read_stages(&serde_json::json!({ "btl_sky": { "path": "sky.glb" }, "btl_N_cave": { "path": "cave.glb" } }));
        let of = |set| stage_scenes(&stages, "btl_N_cave", set).map(String::as_str).collect::<Vec<_>>();
        assert_eq!(of(FarSet::Outdoor), ["cave.glb", "sky.glb"]);
        for set in [FarSet::Room, FarSet::Cave] {
            assert_eq!(of(set), ["cave.glb"]);
        }
    }

    /// A stage whose scene is not in yet holds the reveal; once it is, the reveal goes on.
    #[test]
    fn a_stage_that_is_not_loaded_holds_the_reveal() {
        use bevy::prelude::*;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default())).init_asset::<Scene>();
        app.init_resource::<super::super::battle_director::Director>().add_systems(Update, hold_reveal);
        let scene = app.world().resource::<Assets<Scene>>().reserve_handle();
        app.world_mut().spawn((StagePart, SceneRoot(scene.clone())));
        app.update();
        assert!(app.world().resource::<super::super::battle_director::Director>().player.hold_reveal);
        let _ = app.world_mut().resource_mut::<Assets<Scene>>().insert(scene.id(), Scene::new(World::new()));
        app.update();
        assert!(!app.world().resource::<super::super::battle_director::Director>().player.hold_reveal);
    }

    /// 39 arenas are not held at once: none is loaded until a battle needs it.
    #[test]
    fn no_arena_is_loaded_until_a_battle_needs_it() {
        use bevy::prelude::*;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default())).init_asset::<Scene>();
        let server = app.world().resource::<AssetServer>().clone();
        let manifest = serde_json::json!({"btl_N_grass": {"path": "letsgo/battle/btl_N_grass.glb", "maps": []}});
        let _stages = read_stages(&manifest);
        assert!(server.get_handle::<Scene>(bevy::gltf::GltfAssetLabel::Scene(0).from_asset("letsgo/battle/btl_N_grass.glb")).is_none());
    }
    use bevy::ecs::system::RunSystemOnce;

    /// BUG-4aaecb82: at the catch's click (the real beats, stepped to it) the ball model's meshes are drawn with a copy of their material
    /// darkened 6/16 toward black, as FireRed's SpriteCB_ThrowBall_DoClick blends the ball's palette; when the shade is over each mesh has
    /// its very own material back and the copy is gone. The model's own material is never written.
    #[test]
    fn the_ball_model_is_drawn_darkened_at_the_click_and_given_its_own_material_back() {
        use super::super::battle_director::{Beat, Director, turn_beats};
        use firered_native_prototype::show::ShowEvent;
        let mut app = App::new();
        app.init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<super::super::letsgo_material::FieldMaterial>>()
            .init_resource::<Director>()
            .add_systems(Update, shade_ball);
        let own = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial { base_color: Color::WHITE, ..default() });
        let root = app.world_mut().spawn(BallModel { key: "ball", slot: 0, ready: true, gltf: Handle::default(), lid_closed: None, lid_open_at_rest: false, stand_in_drawn: false }).id();
        let mesh = app.world_mut().spawn((MeshMaterial3d(own.clone()), ChildOf(root))).id();
        {
            let mut director = app.world_mut().resource_mut::<Director>();
            let p = &mut director.player;
            p.begin(vec![Beat::Choose]);
            p.step(0.01, false, false);
            let catch = [ShowEvent::BallThrow { ball: 4 }, ShowEvent::BallRock, ShowEvent::BallRock, ShowEvent::BallRock, ShowEvent::BallClick];
            p.chosen(turn_beats(&catch, false, "PIDGEY", true));
            for _ in 0..2400 {
                if p.ball_shade() > 0. {
                    break;
                }
                let press = p.waiting_for_button();
                p.step(1. / 60., press, false);
            }
            assert_eq!(p.ball_shade(), 6. / 16., "the click");
        }
        app.update();
        let drawn = |app: &App| app.world().get::<MeshMaterial3d<StandardMaterial>>(mesh).unwrap().0.clone();
        let copy = drawn(&app);
        assert_ne!(copy, own, "the mesh draws a copy");
        let materials = app.world().resource::<Assets<StandardMaterial>>();
        let dark = materials.get(&copy).unwrap().base_color.to_linear();
        assert!((dark.red - 10. / 16.).abs() < 1e-5 && (dark.blue - 10. / 16.).abs() < 1e-5 && dark.alpha == 1., "6/16 toward black: {dark:?}");
        assert_eq!(materials.get(&own).unwrap().base_color, Color::WHITE, "the model's own material is never written");
        {
            let mut director = app.world_mut().resource_mut::<Director>();
            let p = &mut director.player;
            for _ in 0..120 {
                p.step(1. / 60., false, false);
            }
            assert_eq!(p.ball_shade(), 0., "the shade is over");
        }
        app.update();
        assert_eq!(drawn(&app), own, "its very own material back");
        assert!(app.world().get::<Shaded>(mesh).is_none() && app.world().resource::<Assets<StandardMaterial>>().get(&copy).is_none(), "the copy is gone");
    }

    /// A battle on the world hides the game's own scenery that stands in the lens, but never a part of a person (row
    /// battle-shoes-of-hidden-people-oak-lab: in the Oak's Lab battle the aides' bodies went and their shoes, under FLAT_GROUND, stayed, a pair of
    /// shoes standing alone). A person is the game's drawing (his root carries `Geometry`, as `presentation` makes it) and a `Character`: each
    /// of his parts, the shoes and the body alike, is left to his root; a wall's part is the scenery's, and a mesh no drawing owns is nobody's.
    #[test]
    fn the_strip_never_hides_a_part_of_a_person_shoes_or_body() {
        use super::super::models::{Character, Role};
        use super::super::presentation::Geometry;
        let mut world = bevy::ecs::world::World::new();
        let person = world.spawn((Character::new("tr0086_00_nresearcher", Role::Npc(1)), Geometry)).id();
        let node = world.spawn((Name::new("letsgo_char"), ChildOf(person))).id();
        let shoes = world.spawn((Name::new("tr0086_00_shoesSkin.body"), Mesh3d(Handle::default()), ChildOf(node))).id();
        let body = world.spawn((Name::new("tr0086_00_bodySkin.skin"), Mesh3d(Handle::default()), ChildOf(node))).id();
        let wall = world.spawn(Geometry).id();
        let wall_part = world.spawn((Name::new("wall"), Mesh3d(Handle::default()), ChildOf(wall))).id();
        let bare = world.spawn((Name::new("bare"), Mesh3d(Handle::default()))).id();
        let asked = world
            .run_system_once(
                move |drawn: Query<(), Or<(With<Geometry>, With<super::super::presentation::LetsGoScene>)>>, people: Query<(), With<Character>>, parents: Query<&ChildOf>| {
                    [shoes, body, person, wall_part, bare].map(|e| scene_part(e, &drawn, &people, &parents))
                },
            )
            .expect("the system runs");
        assert_eq!(asked, [false, false, false, true, false], "shoes, body and root of a person are not scene parts; a wall's part is; a bare mesh is not");
    }

    /// With CAMERA WITH THE MOUSE OR STICK off the field's camera is an orthographic one: outside a battle the versus panel stays hidden and
    /// asks nothing of it (it panicked on every frame there since 12-10, so turning that OPTION off ended the game; the controller smoke C15 did).
    #[test]
    fn the_versus_panel_outside_a_battle_lets_the_field_camera_be_orthographic() {
        let mut world = bevy::ecs::world::World::new();
        world.insert_resource(battle_screen::Screen::new(false));
        world.init_resource::<super::super::battle_director::Director>();
        world.init_resource::<Time<Real>>();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<super::super::versus_backdrop::VersusMaterial>>();
        world.spawn((Window::default(), bevy::window::PrimaryWindow));
        world.spawn((SceneCamera, Projection::Orthographic(OrthographicProjection::default_3d())));
        // The first frame makes the panel, the next ones read the camera.
        for _ in 0..3 {
            world.run_system_once(backdrop).expect("the system runs");
        }
        let shown: Vec<Visibility> = world.query_filtered::<&Visibility, With<SpeedLines>>().iter(&world).copied().collect();
        assert_eq!(shown, [Visibility::Hidden], "one panel, hidden outside a battle");
    }

    /// BUG-5e1a7b46: the versus shot opened on one black frame. The scenery is hidden on the shot's first frame and the panel was first drawn on
    /// that frame too, so its pipeline was not there yet: the panel is drawn, covering nothing, for the whole battle before the shot.
    #[test]
    fn the_versus_panel_is_drawn_before_the_frame_that_hides_the_scenery() {
        let mut world = bevy::ecs::world::World::new();
        let mut screen = battle_screen::Screen::new(false);
        screen.active = true;
        world.insert_resource(screen);
        world.init_resource::<super::super::battle_director::Director>();
        world.init_resource::<Time<Real>>();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<super::super::versus_backdrop::VersusMaterial>>();
        world.spawn((Window::default(), bevy::window::PrimaryWindow));
        world.spawn((SceneCamera, Projection::Perspective(PerspectiveProjection::default())));
        let panel = |world: &mut bevy::ecs::world::World| {
            world.run_system_once(backdrop).expect("the system runs");
            world.run_system_once(backdrop).expect("the system runs");
            let mut q = world.query_filtered::<(&Visibility, &Transform), With<SpeedLines>>();
            let (v, t) = q.iter(world).next().expect("a panel");
            (*v, t.scale.x)
        };
        for view in [None, Some(super::super::battle_director::View::Pose)] {
            world.resource_mut::<super::super::battle_director::Director>().player.view = view;
            let (seen, wide) = panel(&mut world);
            assert!(seen == Visibility::Inherited && wide < 0.001, "{view:?}: {seen:?} {wide}");
        }
        world.resource_mut::<super::super::battle_director::Director>().player.view = Some(super::super::battle_director::View::Versus);
        let (seen, wide) = panel(&mut world);
        assert!(seen == Visibility::Inherited && wide > 1., "{seen:?} {wide}");
    }

    /// A ball clip begins and ends with the director's beat for it, whatever its own length: a Brilliant Diamond clip of 0.6667 s over
    /// the 20/60 s absorb, and a Let's Go clip of the beat's own length, each at its first and last moment.
    #[test]
    fn a_ball_clip_is_stretched_over_its_beat() {
        use super::super::battle_director::{ABSORB_SECS, CLICK_SECS, FALL_SECS, OPEN_SECS, ROCK_SECS};
        let beats = [(0, ABSORB_SECS), (1, OPEN_SECS), (2, FALL_SECS), (3, ROCK_SECS[0]), (4, ROCK_SECS[1]), (5, ROCK_SECS[2]), (7, CLICK_SECS)];
        for (i, beat) in beats {
            for length in [0.6667_f32, beat] {
                assert_eq!((clip_moment(i, 0., length), clip_moment(i, beat, length)), (0., length), "{} over {length}", BALL_CLIP_NAMES[i]);
            }
        }
    }

    /// The safe zone's bottom is the text box's top from the layout's numbers: at 720 high it lies above the box's top edge (the
    /// bar's 132 px, the gaps and the two-line box under it), and a taller window gives a larger fraction.
    #[test]
    fn the_safe_zone_ends_where_the_text_box_begins() {
        use super::super::ui_tokens as t;
        let box_top = |h: f32| h - t::BATTLE_STAGE_BOTTOM - t::BATTLE_BAR_H - t::BATTLE_STAGE_GAP - (2. * t::BATTLE_TEXT_PAD.1 + 2. * t::BATTLE_LINE.size * t::DIALOGUE_LINE);
        assert!((safe_bottom_for(720.) * 720. - box_top(720.)).abs() < 0.01);
        assert!(safe_bottom_for(720.) < 0.7, "under the old typed 0.72: the box top was 0.686 of the height before the bar had two rows");
        assert!(safe_bottom_for(1080.) > safe_bottom_for(720.) && safe_bottom_for(540.) < safe_bottom_for(720.));
    }

    /// The catch's close camera looks at the ball, stands above the ground, at the shot's distance and on the side of the player's camera.
    #[test]
    fn the_catch_camera_is_placed_from_the_ball_by_a_rule() {
        for ball in [STAGE + Vec3::new(-0.1, BALL_RADIUS, -1.0), STAGE + Vec3::new(1.5, BALL_RADIUS, 2.0), STAGE + Vec3::new(-3., BALL_RADIUS, 0.)] {
            let camera_at = STAGE + MAIN_EYE;
            let (eye, aim) = catch_view(ball, camera_at, safe_bottom_for(720.));
            let to_ball = (ball - eye).normalize();
            assert!(to_ball.dot((aim - eye).normalize()) > 0.98, "looks at the ball");
            assert!(eye.y > ball.y - BALL_RADIUS, "above the ground");
            let away = Vec3::new(eye.x - ball.x, 0., eye.z - ball.z);
            assert!(away.length() >= (CATCH_BACK * CATCH_BACK + CATCH_SIDE * CATCH_SIDE).sqrt() - 2e-3, "no nearer than the shot's distance (f32 at the stage steps by 0.00024)");
            assert!(away.dot(Vec3::new(camera_at.x - ball.x, 0., camera_at.z - ball.z)) > 0., "on the player's camera's side");
        }
    }

    /// In the catch's close view the whole ball and its shadow stay inside the free part of the screen, above the text box (whose top
    /// is the layout's own number for the window's height) and under the cards, with a margin: at 16:9 and 4:3, small and large
    /// windows, for balls resting in different places (BL-3242). The lens is vertical, so the screen's width does not move a point
    /// up or down; the heights decide, and both shapes are run through the real projection.
    #[test]
    fn the_catch_view_keeps_the_resting_ball_and_its_shadow_above_the_text_box() {
        for (w, h) in [(1280., 720.), (960., 720.), (1920., 1080.), (1440., 1080.), (854., 480.), (640., 480.)] {
            let safe = safe_bottom_for(h);
            for rest in [STAGE + Vec3::new(-0.1, BALL_RADIUS, -1.0), STAGE + Vec3::new(1.5, BALL_RADIUS, 2.0), STAGE + Vec3::new(-3., BALL_RADIUS, 0.)] {
                let camera_at = STAGE + MAIN_EYE;
                let (eye, aim) = catch_view(rest, camera_at, safe);
                let toward = Vec3::new(camera_at.x - rest.x, 0., camera_at.z - rest.z).normalize();
                let view = Mat4::look_at_rh(eye, aim, Vec3::Y);
                let proj = Mat4::perspective_rh(CATCH_FOV_DEGREES.to_radians(), w / h, 0.01, 600.);
                for p in catch_points(rest, toward) {
                    let clip = proj * view * p.extend(1.);
                    let (x, y) = (clip.x / clip.w, 0.5 - clip.y / clip.w / 2.);
                    assert!(clip.w > 0. && x.abs() < 1., "in front and inside the width at {w}x{h}");
                    assert!(y <= safe - CATCH_MARGIN + 1e-3, "{w}x{h}: a point of the ball or its shadow at {y:.3}, the box's top at {safe:.3}");
                    assert!(y >= SAFE_TOP + CATCH_MARGIN - 1e-3, "{w}x{h}: a point at {y:.3} under the cards ({SAFE_TOP})");
                }
            }
        }
    }

    /// D-1051: RED is in view for the whole of every battle, a wild one and a trainer's alike (both lay the same single stage; the stage places RED for
    /// both, models.rs own_trainer): the main view, as the camera works it out (`main_subjects`), keeps him whole, between the screen's edges and
    /// between the cards' line and the text box, with the Pokemon, at the window's default size.
    #[test]
    fn red_stays_whole_in_the_main_view_of_a_single_and_a_double_battle() {
        for layout in [Layout::SINGLE, Layout { double: true, pair: false, frame: Frame::STAGE }, Layout { double: true, pair: true, frame: Frame::STAGE }] {
            let subjects = main_subjects(layout);
            assert_eq!(subjects.last().copied(), Some((layout.person(0), red_height())), "RED is a subject of the main view");
            let cards = layout.double.then(|| card_columns_for(window_size().0, window_size().1));
            let (eye, look) = main_view(layout.eye(), layout.aim(), &subjects, cards.as_ref());
            let (feet, height) = *subjects.last().unwrap();
            let (top, bottom) = screen_span(eye, look, feet, height).expect("RED is in front of the camera");
            let (x0, x1) = screen_across(eye, look, feet, height).expect("RED is in front of the camera");
            let line = cards.as_ref().map_or(SAFE_TOP, |c| c.top_for(x0, x1));
            assert!(top >= line && bottom <= safe_bottom(), "{layout:?}: RED spans {top:.3}..{bottom:.3} of the screen's height, the cards' line {line:.3}");
            assert!(x0 >= 0. && x1 <= 1., "{layout:?}: RED spans {x0:.3}..{x1:.3} across the screen");
        }
    }

    /// The versus panel is a child of the camera and exactly its view's size at its distance: its four corners land on the view's four corners
    /// (clip x and y at +-1) for each shape a window takes, and at the versus shot's field of view.
    #[test]
    fn the_versus_panel_fills_the_view_exactly_at_every_window_shape() {
        use bevy::camera::CameraProjection;
        for (w, h) in [(16., 9.), (16., 10.), (4., 3.)] {
            let aspect = w / h;
            for fov in [VERSUS_FOV_DEGREES.to_radians(), FOV_Y_DEGREES.to_radians()] {
                // the camera's own projection, as the game builds it (bevy's perspective matrix)
                let proj = Projection::Perspective(PerspectiveProjection { fov, aspect_ratio: aspect, ..default() }).get_clip_from_view();
                let size = backdrop_size(fov, aspect);
                for (sx, sy) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
                    let clip = proj * Vec4::new(sx * size.x / 2., sy * size.y / 2., -BACKDROP_DISTANCE, 1.);
                    let (x, y) = (clip.x / clip.w, clip.y / clip.w);
                    // (single-precision rounding of the matrix product only: far under a pixel)
                    assert!((x - sx).abs() < 1e-4 && (y - sy).abs() < 1e-4, "{w}:{h} at fov {fov}: a corner lands at ({x}, {y})");
                }
            }
        }
    }

    /// In every battle view the Pokemon the view is of stays whole inside the part of the screen above the text box, by
    /// its own height: a small kind and a large one, from each side, and the main view with both on the stage; and a double
    /// battle's four (R-2 D-9), the widest pair among them, stay whole between the cards and the text box in the main view and in
    /// the side view of each battler towards each other one.
    #[test]
    fn every_view_keeps_its_subject_whole_above_the_text_box() {
        let mine = spot(0);
        let foe = spot(1);
        for h in [0.25_f32, 0.5, 1.0, 2.0, 4.5] {
            for (feet, toward) in [(mine, foe), (foe, mine)] {
                let (eye, look) = close_view(feet, toward, h);
                let (top, bottom) = screen_span(eye, look, feet, h).expect("in front of the camera");
                assert!(top >= SAFE_TOP - 0.001 && bottom <= safe_bottom() + 0.001, "close view of a {h} m Pokemon: {top:.2} to {bottom:.2}");
            }
        }
        for (a, b) in [(0.25_f32, 0.25_f32), (0.25, 4.5), (4.5, 0.25), (1.0, 1.0), (4.5, 4.5)] {
            let (eye, look) = main_view(Layout::SINGLE.eye(), Layout::SINGLE.aim(), &[(mine, a), (foe, b)], None);
            for (feet, h) in [(mine, a), (foe, b)] {
                let (top, bottom) = screen_span(eye, look, feet, h).expect("in front of the camera");
                assert!(top >= SAFE_TOP - 0.001 && bottom <= safe_bottom() + 0.001, "main view of {a} m and {b} m: a {h} m one at {top:.2} to {bottom:.2}");
            }
        }
        // A double: four subjects, whole between the cards (a Pokemon under a column of them stays below its stack) and the text box.
        let layout = Layout { double: true, pair: true, frame: Frame::STAGE };
        let (w, h) = window_size();
        let cards = card_columns_for(w, h);
        let four = |heights: [f32; 4]| -> Vec<(Vec3, f32)> { (0..4).map(|b| (layout.battler(b), heights[b])).collect() };
        // (ONIX beside SNORLAX, the widest pair, among the sets: the kinds' own sizes are the import's; these are the extremes.)
        for heights in [[0.25; 4], [4.5; 4], [4.5, 0.25, 2.1, 0.25], [2.1, 0.5, 4.5, 1.0], [0.25, 4.5, 0.25, 4.5], [1.0; 4], [8.8, 1.0, 2.1, 1.0]] {
            let subjects = four(heights);
            let (eye, look) = main_view(layout.eye(), layout.aim(), &subjects, Some(&cards));
            for (b, (feet, ht)) in subjects.iter().enumerate() {
                let (top, bottom) = screen_span(eye, look, *feet, *ht).expect("in front of the camera");
                let (x0, x1) = screen_across(eye, look, *feet, *ht).expect("in front of the camera");
                let under = cards.top_for(x0, x1);
                assert!(top >= under - 0.001 && bottom <= safe_bottom() + 0.001, "double main view of {heights:?}: battler {b} at {top:.2} to {bottom:.2} across {x0:.2} to {x1:.2}, free from {under:.2} to {:.2}", safe_bottom());
            }
        }
    }

    /// The sizes the import wrote for kinds the pictures use (height, the model's own reach): ONIX beside SNORLAX is the widest pair of a
    /// player's, CLEFAIRY and JIGGLYPUFF the Twins', CHARMANDER the usual; and two extremes (a tiny one, a huge one by the width rule).
    const SIZES: [(f32, Option<f32>); 7] = [(2.2, Some(1.49)), (2.02, Some(1.18)), (0.65, Some(0.55)), (0.64, Some(0.37)), (0.63, Some(0.57)), (0.25, None), (4.5, None)];

    fn bodies_of(layout: Layout, sizes: [(f32, Option<f32>); 4], skip: Option<usize>) -> Vec<Body> {
        let mut all: Vec<Body> = (0..4).filter(|b| Some(*b) != skip).map(|b| Body::new(layout.battler(b), sizes[b].0, sizes[b].1)).collect();
        let people = if layout.pair { 3 } else { 2 };
        // (RED 1.7 m, the foe's people 1.7 and 1.9 m.)
        all.extend((0..people).map(|i| Body::new(layout.person(i), [1.7, 1.7, 1.9][i], Some(PERSON_RADIUS))));
        all
    }

    /// BC-30 and D-1051: RED never overlaps a battler's box, his top stays under the cards, and he is WHOLE in the picture (D-1051 replaces BC-30's
    /// "out of the picture is clear"), by turning along the arc first and backing away only as far as he needs. A small pair (BULBASAUR 0.7 m against
    /// CATERPIE 0.36 m) and a big one (CHARIZARD 1.98 m against ONIX 2.2 m), the heights the import wrote (v0.18.6's slice-models.json), wild and
    /// against a trainer; every size set of C1's doubles, with one foe person and with a pair. At every place of the arc every battler is whole and RED
    /// is whole in view and clear of them; at home at the battlers' least distance he is not (the fault).
    #[test]
    fn red_never_stands_over_a_battler_nor_under_the_cards_on_the_arc() {
        let (w, h) = window_size();
        let cards = card_columns_for(w, h);
        let single = Layout::SINGLE.local();
        let mut cases: Vec<(&str, Layout, Vec<f32>, usize)> = Vec::new();
        for people_n in [1, 2] {
            cases.push((if people_n == 1 { "BULBASAUR/CATERPIE wild" } else { "BULBASAUR/CATERPIE trainer" }, single, vec![0.7, 0.36], people_n));
            cases.push(("CHARIZARD/ONIX", single, vec![1.98, 2.2], people_n));
            cases.push(("4.5 m player Pokemon", single, vec![4.5, 0.25], people_n));
        }
        for (pair, people_n) in [(false, 2), (true, 3)] {
            for heights in [[0.25; 4], [4.5; 4], [4.5, 0.25, 2.1, 0.25], [2.1, 0.5, 4.5, 1.0], [0.65, 1.81, 0.65, 1.11], [1.0; 4]] {
                cases.push(("double", Layout { double: true, pair, frame: Frame::STAGE }, heights.to_vec(), people_n));
            }
        }
        for (name, layout, heights, people_n) in cases {
            let cards = layout.double.then_some(cards);
            let subjects: Vec<(Vec3, f32)> = heights.iter().enumerate().map(|(b, h)| (layout.battler(b), *h)).collect();
            let people: Vec<Body> = (0..people_n).map(|i| Body::new(layout.person(i), [red_height(), 1.7, 1.9][i], Some(PERSON_RADIUS))).collect();
            let red = &people[0];
            let table = arc_table(layout, &subjects, &people, cards.as_ref());
            let what = format!("{name} {heights:?} people {people_n}: near {} far {} dist {:?}", table.near, table.far, table.dist);
            assert!(!table.dist.is_empty(), "{what}");
            for n in 0..table.dist.len() {
                let degrees = n as f32 * battle_camera::ARC_STEP;
                let (eye, look) = arc_view(&table, layout, degrees, 0., &subjects);
                assert!(fits(eye, look, &subjects, cards.as_ref()), "{what}: a battler is cut at {degrees} degrees past the start");
                assert!(red_clear(eye, look, red, &subjects, cards.as_ref()), "{what}: RED over a battler or under the cards at {} degrees", table.near + degrees);
            }
            // Home at the battlers' least distance: RED is not clear there (the fault, as the stills show it) in a single battle; a double stands
            // him beside the pair.
            if !layout.double {
                let aim = layout.aim();
                let (e0, l0, _) = least_back(arc_eye(layout, 0., table.range), aim, &subjects, None);
                assert!(!red_clear(e0, l0, red, &subjects, None), "{what}: RED is clear at home already (the case does not show the fault)");
            }
        }
    }

    /// The view a turn is told from (the wide one) holds a small Pokemon beside a very tall one, whichever side is which: the one
    /// whose HP bar falls is whole in it and above the text box.
    #[test]
    fn the_wide_view_holds_a_small_pokemon_beside_a_tall_one() {
        for heights in [[8.8, 0.3], [0.3, 8.8]] {
            let layout = Layout::SINGLE;
            let subjects: Vec<(Vec3, f32)> = heights.iter().enumerate().map(|(b, h)| (layout.battler(b), *h)).collect();
            let people = [Body::new(layout.person(0), red_height(), Some(PERSON_RADIUS))];
            let table = arc_table(layout, &subjects, &people, None);
            assert!(!table.dist.is_empty(), "{heights:?}");
            for n in 0..table.dist.len() {
                let (eye, look) = arc_view(&table, layout, n as f32 * battle_camera::ARC_STEP, 0., &subjects);
                for one in &subjects {
                    assert!(fits(eye, look, std::slice::from_ref(one), None), "{heights:?}: the one {} tall is cut at step {n}", one.1);
                }
            }
        }
    }

    /// C1 (BC-2 to BC-4): for the sizes the import wrote, in a single battle (wild or against a trainer), a double and a double with a pair
    /// of foe people: the arc is none or at least 6 degrees; at every 2 degree sample of it every battler is whole inside the safe zone
    /// (below the cards in a double) and no body stands between the eye and it; the distance changes by under 4 percent between
    /// neighbouring samples; and sixty seconds of the arc at 60 frames a second never turn the eye faster than 3 degrees a second nor
    /// move it faster than 0.4 m a second.
    #[test]
    fn the_arc_keeps_every_battler_whole_and_moves_slowly() {
        let (w, h) = window_size();
        let cards = card_columns_for(w, h);
        let mut cases: Vec<(Layout, Vec<f32>, usize)> = Vec::new();
        for a in SIZES {
            for b in SIZES {
                for people in [1, 2] {
                    cases.push((Layout::SINGLE.local(), vec![a.0, b.0], people));
                }
            }
        }
        for (pair, people) in [(false, 2), (true, 3)] {
            for heights in [[0.25; 4], [4.5; 4], [4.5, 0.25, 2.1, 0.25], [2.1, 0.5, 4.5, 1.0], [0.65, 1.81, 0.65, 1.11], [1.0; 4]] {
                cases.push((Layout { double: true, pair, frame: Frame::STAGE }, heights.to_vec(), people));
            }
        }
        for (layout, heights, people_n) in cases {
            let subjects: Vec<(Vec3, f32)> = heights.iter().enumerate().map(|(b, h)| (layout.battler(b), *h)).collect();
            let people: Vec<Body> = (0..people_n).map(|i| Body::new(layout.person(i), [1.7, 1.7, 1.9][i], Some(PERSON_RADIUS))).collect();
            let cards = layout.double.then_some(cards);
            let table = arc_table(layout, &subjects, &people, cards.as_ref());
            let what = format!("{heights:?} double {} people {people_n}: far {}", layout.double, table.far);
            assert!(table.far == 0. || table.far >= battle_camera::ARC_LEAST, "{what}");
            assert!(table.far <= arc_range(layout) + 1e-3, "{what}");
            // The eye of the table is whole at every sample, and no body hides a battler.
            for n in 0..table.dist.len() {
                let degrees = n as f32 * battle_camera::ARC_STEP;
                let (eye, look) = arc_view(&table, layout, degrees, 0., &subjects);
                assert!(fits(eye, look, &subjects, cards.as_ref()), "{what}: a battler is cut at {degrees} degrees");
                for (i, (feet, ht)) in subjects.iter().enumerate() {
                    for (j, o) in subjects.iter().map(|(f, h)| Body::new(*f, *h, None)).chain(people.iter().copied()).enumerate() {
                        assert!(j == i || n == 0 || ![0.15, 0.5, 0.95].iter().any(|k| o.blocks(eye, *feet + Vec3::Y * ht * k)), "{what}: body {j} hides battler {i} at {degrees} degrees");
                    }
                }
                if n > 0 {
                    let ratio = table.dist[n] / table.dist[n - 1];
                    assert!((0.96..=1.04).contains(&ratio), "{what}: the distance changes by {ratio} between {} and {degrees} degrees", degrees - battle_camera::ARC_STEP);
                }
            }
            // Wild single battles with the usual sizes keep an arc of the length D-1051 leaves them (below).
            // (BC-30: an arc turned for RED starts past home; its reach is counted from home.)
            if !layout.double && people_n == 1 && heights.iter().all(|h| (0.6..=0.7).contains(h)) {
                // D-1051: RED stays whole, so the eye stands far back and BC-2's eye speed limit shortens the arc to 14 degrees from home for these
                // sizes (BC-30's 24 counted a RED out of the picture as clear). With the foe 5.4 m from the player's Pokemon, Let's Go's
                // distance, the eye stands a little farther back still and the same speed limit leaves 12: every other rule of the arc
                // still allows 14 and more, which the first line holds.
                assert!(table.near + table.before_speed >= 14., "{what}: something else than the eye's speed ends the arc: {}", table.before_speed);
                assert!(table.near + table.far >= 12., "{what}: near {} far {}", table.near, table.far);
            }
            // Sixty seconds at sixty frames a second.
            let aim = layout.aim();
            let mut last: Option<(Vec3, f32)> = None;
            for f in 0..=3600 {
                let t = f as f32 / 60.;
                let degrees = battle_camera::arc_degrees(t, table.far);
                let (eye, look) = arc_view(&table, layout, degrees, 0., &subjects);
                assert!(eye.is_finite() && look.is_finite(), "{what}: not finite at {t} s");
                let yaw = (eye.x - aim.x).atan2(eye.z - aim.z).to_degrees();
                if let Some((e0, y0)) = last {
                    assert!(((yaw - y0).abs() * 60.) <= battle_camera::ARC_MAX_SPEED + 0.05, "{what}: turned {} degrees a second at {t} s", (yaw - y0).abs() * 60.);
                    assert!((eye - e0).length() * 60. <= battle_camera::EYE_SPEED_MAX + 0.001, "{what}: the eye moved {} m a second (BC-2: at most {}) at {t} s", (eye - e0).length() * 60., battle_camera::EYE_SPEED_MAX);
                }
                last = Some((eye, yaw));
            }
        }
    }

    /// C4 (BC-16, BC-19): for every pair of the sizes, either way round, in a single battle and a double, every class's second key is finite
    /// and, where it is not the first (the camera held), shows every battler whole; and a path run at 60 frames a second (eased in at
    /// 7 a second, the weight of its class, eased out) never turns the view faster than 140 degrees a second nor 45 degrees in half a second.
    /// Asked of the key itself: where no view fits it, another stands in its place and a fault in it is not seen.
    #[test]
    fn contact_s_second_key_goes_in_with_the_lunge() {
        let side = (Vec3::new(4., 2., 0.), Vec3::ZERO);
        let need = vec![(Vec3::ZERO, 1.), (Vec3::Z * 3., 1.)];
        for lunge in [0., 2.5] {
            let (eye, look, need) = super::contact_ask(side, Vec3::Z, Vec3::X, 3., 1., Vec3::new(0., 0.5, 3.), lunge, need.clone());
            assert!(eye.is_finite() && look.is_finite(), "lunge {lunge}: {eye} {look}");
            assert!(((eye - side.0).z - 0.35 * lunge).abs() < 1e-5, "lunge {lunge}: the eye went in {}", (eye - side.0).z);
            assert_eq!(need[0].0, Vec3::Z * lunge, "the user is asked for where the lunge takes him");
            assert_eq!(need[1].0, Vec3::Z * 3., "the one struck stays");
        }
    }

    #[test]
    fn every_path_key_fits_and_a_path_never_turns_too_fast() {
        use battle_camera::Class;
        let (w, h) = window_size();
        let cards = card_columns_for(w, h);
        let classes = [Class::Contact, Class::Travel, Class::Target, Class::SelfView, Class::Stream, Class::Field];
        let yaw = |e: Vec3, l: Vec3| (l.x - e.x).atan2(l.z - e.z).to_degrees();
        let mut cases: Vec<(Layout, Vec<(f32, Option<f32>)>, usize, usize)> = Vec::new();
        for a in SIZES {
            for b in SIZES {
                for (user, target) in [(0, 1), (1, 0)] {
                    cases.push((Layout::SINGLE.local(), vec![a, b], user, target));
                }
            }
        }
        for sizes in [[SIZES[0], SIZES[2], SIZES[1], SIZES[3]], [SIZES[4], SIZES[2], SIZES[4], SIZES[3]], [SIZES[5]; 4], [SIZES[6], SIZES[5], SIZES[0], SIZES[5]]] {
            for pair in [false, true] {
                for (user, target) in [(0, 1), (1, 0), (0, 3), (2, 1), (3, 2)] {
                    cases.push((Layout { double: true, pair, frame: Frame::STAGE }, sizes.to_vec(), user, target));
                }
            }
        }
        let mut bad: Vec<String> = Vec::new();
        for (layout, sizes, user, target) in cases {
            let heights: Vec<f32> = sizes.iter().map(|s| s.0).collect();
            let subjects: Vec<(Vec3, f32)> = heights.iter().enumerate().map(|(b, h)| (layout.battler(b), *h)).collect();
            let cards = layout.double.then_some(cards);
            let people_n = if layout.pair { 3 } else { 2 };
            let people: Vec<Body> = (0..people_n).map(|i| Body::new(layout.person(i), [1.7, 1.7, 1.9][i], Some(PERSON_RADIUS))).collect();
            let table = arc_table(layout, &subjects, &people, cards.as_ref());
            let main = arc_view(&table, layout, 0., 0., &subjects);
            let others: Vec<Body> = (0..layout.count()).filter(|b| *b != user).map(|b| Body::new(layout.battler(b), heights[b], sizes[b].1)).chain(people.iter().copied()).collect();
            let side = if layout.double { side_view(Body::new(layout.battler(user), heights[user], sizes[user].1), layout.battler(target), &others, cards.as_ref()) } else { close_view(layout.battler(user), layout.battler(target), heights[user]) };
            // The lunge's two ends (move_look::body_offsets): none (a move that only steps, casts or stands), and the whole way to
            // striking distance by both models' sizes. It moves Contact's second key.
            let apart = layout.battler(target) - layout.battler(user);
            let whole = (apart.x.hypot(apart.z) - (0.35 * heights[user] + 0.35 * heights[target] + 0.25)).max(0.);
            for (class, lunge) in classes.into_iter().flat_map(|c| if c == Class::Contact { vec![(c, 0.), (c, whole)] } else { vec![(c, 1.)] }) {
                let what = format!("{class:?} {sizes:?} {user} to {target} double {} lunge {lunge}", layout.double);
                let keys = path_keys(class, layout, &heights, PathWho { user, target, lunge }, main, side, &others, cards.as_ref());
                for k in keys {
                    assert!(k.0.is_finite() && k.1.is_finite(), "{what}: a key is not finite");
                }
                if keys[1] != keys[0] && !matches!(class, Class::Contact | Class::SelfView) {
                    assert!(fits(keys[1].0, keys[1].1, &subjects[..], cards.as_ref()) || matches!(class, Class::Travel | Class::Target), "{what}: key 1 cuts a battler");
                }
                // The run: 1 s of easing in, a look of 3 s with its hit at 1 s, 1 s of easing out.
                let mut path_k = 0_f32;
                let mut history: Vec<(f32, f32)> = Vec::new();
                let mut last: Option<f32> = None;
                for f in 0..300 {
                    let t = f as f32 / 60.;
                    let playing = (0.5..3.5).contains(&t);
                    path_k += ((if playing { 1. } else { 0. }) - path_k) * (1. - (-PATH_EASE / 60.0_f32).exp());
                    let look_t = (t - 0.5).max(0.);
                    let wgt = battle_camera::weight(class, look_t, 1., 3.).unwrap_or_else(|| super::super::move_look::lunge_k(look_t / 3., 0.33, false));
                    let k = path_k * path_k * path_k * (path_k * (path_k * 6. - 15.) + 10.);
                    let (e, l) = swung_v(main.0, main.1, keys[0].0.lerp(keys[1].0, wgt), keys[0].1.lerp(keys[1].1, wgt), k, layout.aim());
                    let y = yaw(e, l);
                    if let Some(y0) = last {
                        let step = (y - y0 + 180.).rem_euclid(360.) - 180.;
                        if step.abs() * 60. > 140. { bad.push(format!("{what}: turned {} degrees a second at {t} s (eye {e:?} look {l:?} weight {wgt} k {k} keys {keys:?} main {main:?})", step.abs() * 60.)); break; }
                        history.push((t, step));
                    }
                    last = Some(y);
                }
                for i in 0..history.len() {
                    let sum: f32 = history[i..].iter().take_while(|(t, _)| *t < history[i].0 + 0.5).map(|(_, s)| *s).sum();
                    if sum.abs() > 45. { bad.push(format!("{what}: turned {sum} degrees in half a second at {} s", history[i].0)); break; }
                }
            }
        }
        assert!(bad.is_empty(), "{} runs turn too fast; first ones: {:#?}", bad.len(), &bad[..bad.len().min(6)]);
    }

    /// A made move whose file places no camera is seen from the home view: on the field a wall between that view and the two is
    /// turned past, as for every other shot.
    #[test]
    fn a_made_move_s_home_view_passes_the_field_s_sight_test() {
        use super::{home_on_field, Frame, Outdoor, Sight, Stand, FOV_Y_DEGREES, STAGE};
        let at = |x: f32, y: f32, z: f32| [STAGE.x + x, STAGE.y + y, STAGE.z + z];
        let wall = [[at(-0.8, 0., 3.), at(0.8, 0., 3.), at(0.8, 3., 3.)], [at(-0.8, 0., 3.), at(0.8, 3., 3.), at(-0.8, 3., 3.)]];
        let mut o = Outdoor { tall: [0.7; 2], watching: Vec::new(), eases: Default::default(), sight: Sight::new(wall, STAGE), floor: STAGE.y, seen: Default::default(), cleared: Vec::new() };
        let home = (STAGE + Vec3::new(0., 1.5, 7.), STAGE + Vec3::new(0., 0.8, 0.));
        let shown = [(STAGE + Vec3::new(-0.5, 0., 0.), 1.), (STAGE + Vec3::new(0.5, 0., 0.), 1.)];
        let stands: Vec<Stand> = shown.iter().map(|(feet, height)| Stand { feet: *feet, height: *height, radius: 0.2 }).collect();
        assert!(!o.sight.sees(home.0, &stands, &[], &[], o.floor, &[]), "the wall hides them from home");
        let (eye, _) = home_on_field(Some(&mut o), Frame::STAGE, home, FOV_Y_DEGREES, &shown).expect("a turn that sees them");
        assert!(o.sight.sees(eye, &stands, &[], &[], o.floor, &[]), "seen from {eye}");
        assert_eq!(home_on_field(None, Frame::STAGE, home, FOV_Y_DEGREES, &shown), Some(home), "the arena keeps its home");
    }

    /// BUG-5e1a7c3b with the view's way over (BUG-5e1a7c5a): the grass is tried for the view it ends on, not for the way there,
    /// and after a faint the view passed through blades. At every step no tuft stands uncleared before the winner.
    #[test]
    fn no_grass_stands_before_the_winner_while_the_view_moves_over() {
        use super::{Frame, Outdoor, Sight, STAGE};
        let mut sight = Sight::default();
        let tufts: Vec<Vec3> = (-4..=4).flat_map(|x| (1..=4).map(move |z| STAGE + Vec3::new(x as f32, 0., z as f32))).collect();
        for at in &tufts {
            let v = |dx: f32, y: f32| [at.x + dx, STAGE.y + y, at.z];
            sight.add_grass(&[[v(-0.5, 0.), v(0.5, 0.), v(0.5, 1.4)], [v(-0.5, 0.), v(0.5, 1.4), v(-0.5, 1.4)]], *at, STAGE);
        }
        let mut o = Outdoor { tall: [0.7; 2], watching: Vec::new(), eases: Default::default(), sight, floor: STAGE.y, seen: Default::default(), cleared: Vec::new() };
        let winner = [(STAGE, 1.)];
        let (from, to) = (STAGE + Vec3::new(-4., 0.8, 5.), STAGE + Vec3::new(4., 0.8, 5.));
        for i in 0..=30 {
            let eye = from.lerp(to, i as f32 / 30.);
            o.clear_before(Frame::STAGE, eye, &winner);
            let line = STAGE + Vec3::Y * 0.5;
            for k in 1..40 {
                let p = eye.lerp(line, k as f32 / 40.);
                let on = tufts.iter().find(|t| (t.x.round(), t.z.round()) == (p.x.round(), p.z.round()));
                assert!(on.is_none_or(|t| o.cleared.contains(t)), "a tuft at {on:?} before him from {eye}");
            }
        }
        assert!(o.cleared.len() < tufts.len(), "not the whole field");
    }

    /// A battle on four grass cells: their tufts are not drawn while it lasts and all are drawn again after it.
    #[test]
    fn the_grass_under_the_cast_is_drawn_again_after_the_battle() {
        use super::{lens_pieces, Outdoor, Sight, StageState, STAGE};
        use bevy::prelude::{App, Transform, Update, Visibility};
        let mut app = App::new();
        let under: Vec<Vec3> = (0..4).map(|i| STAGE + Vec3::X * i as f32).collect();
        let mut state = StageState::default();
        state.outdoor = Some(Outdoor { tall: [0.7; 2], watching: Vec::new(), eases: Default::default(), sight: Sight::default(), floor: STAGE.y, seen: Default::default(), cleared: under.clone() });
        app.insert_resource(state);
        let mut spawn = |at: Vec3| app.world_mut().spawn((super::super::zone_scene::ZonePiece(0), Transform::from_translation(at), Visibility::Inherited)).id();
        let pieces: Vec<_> = under.iter().copied().chain([STAGE + Vec3::Z * 3.]).map(&mut spawn).collect();
        app.add_systems(Update, lens_pieces);
        app.update();
        let shown = |app: &App| pieces.iter().map(|e| *app.world().get::<Visibility>(*e).unwrap() != Visibility::Hidden).collect::<Vec<_>>();
        assert_eq!(shown(&app), [false, false, false, false, true]);
        app.world_mut().resource_mut::<StageState>().outdoor = None;
        app.update();
        assert_eq!(shown(&app), [true; 5]);
    }

    /// Without the switch there is no test of the spot's: an arena battle's home view is taken as it is, and a move's cut is drawn
    /// back, raised and tilted by the move's own figures and nothing else (the figures are today's, written out).
    #[test]
    fn an_arena_battle_s_views_are_as_they_were() {
        use super::{big_cut, home_on_field, Frame, Stand, STAGE};
        let home = (STAGE + Vec3::new(0.9, 1.5, 5.), STAGE + Vec3::new(-0.1, 0.45, -1.));
        assert_eq!(home_on_field(None, Frame::STAGE, home, 42., &[(STAGE, 1.)]), Some(home));
        let asked = (STAGE + Vec3::new(0., 1.5, 4.), STAGE + Vec3::Y * 0.5);
        let one = Stand { feet: STAGE, height: 1., radius: 0.3 };
        let (eye, look) = big_cut(None, Frame::STAGE, asked, (0.5, 0.2, 0.1), 2., one, STAGE, home);
        assert!((eye - (asked.1 + (asked.0 - asked.1) * 1.5 + Vec3::Y * 0.4)).length() < 1e-5, "{eye}");
        assert!((look - (asked.1 + Vec3::Y * 0.2)).length() < 1e-5, "{look}");
    }

    /// The foe's trainer stands by every view out of doors, the second one of a pair too: his hat is a body near the lens as anyone's
    /// is. He is not counted against a view that holds him.
    #[test]
    fn the_foe_s_trainer_stands_by_every_view_but_one_that_holds_him() {
        use super::{bystanders, with_foes, Frame, Layout, Stand};
        let real = Layout { double: true, pair: true, frame: Frame::STAGE };
        assert_eq!(with_foes(Vec::new(), real, false), Vec::<Vec3>::new(), "a wild battle");
        assert_eq!(with_foes(vec![Vec3::ZERO], real, true), [Vec3::ZERO, real.person(1), real.person(2)]);
        let alone = Layout { double: false, pair: false, frame: Frame::STAGE };
        let watching = with_foes(Vec::new(), alone, true);
        let held = Stand { feet: alone.person(1), height: 1.7, radius: 0.35 };
        assert_eq!(bystanders(&watching, &[]).count(), 1);
        assert_eq!(bystanders(&watching, &[held]).count(), 0);
    }

    /// An ease between two good views plays only if its steps pass; with a fir in its way the camera cuts instead.
    #[test]
    fn an_ease_plays_only_if_its_frames_pass_else_a_cut() {
        use super::{Frame, Outdoor, Sight, STAGE};
        let at = |x: f32, y: f32, z: f32| [STAGE.x + x, STAGE.y + y, STAGE.z + z];
        let wall = [[at(-0.3, 0., 2.), at(0.3, 0., 2.), at(0.3, 4., 2.)], [at(-0.3, 0., 2.), at(0.3, 4., 2.), at(-0.3, 4., 2.)]];
        let made = |faces: Vec<[[f32; 3]; 3]>| Outdoor { tall: [0.7; 2], watching: Vec::new(), eases: Default::default(), sight: Sight::new(faces, STAGE), floor: STAGE.y, seen: Default::default(), cleared: Vec::new() };
        let (from, to) = (STAGE + Vec3::new(-6., 1., 7.), STAGE + Vec3::new(6., 1., 7.));
        let blend = |k: f32| (from.lerp(to, k), STAGE + Vec3::Y * 0.5);
        let shown = [(STAGE, 1.)];
        assert_eq!(made(Vec::new()).eased(Frame::STAGE, 0.4, &shown, &blend), blend(0.4), "nothing in the way: it eases");
        let mut o = made(wall.to_vec());
        assert_eq!(o.eased(Frame::STAGE, 0.4, &shown, &blend), blend(0.), "not yet half way: the view it leaves");
        assert_eq!(o.eased(Frame::STAGE, 0.6, &shown, &blend), blend(1.), "past half way: the view it goes to");
    }

    /// The thrower is of a send-out clip's cast until the ball opens: a clip that has him behind its eye is not played.
    #[test]
    fn a_send_out_clip_holds_the_thrower_until_the_ball_opens() {
        use super::{Frame, Outdoor, Sight, STAGE};
        use firered_native_prototype::battle_waiting::{Battler, Clip, Lens};
        let o = Outdoor { tall: [0.7; 2], watching: Vec::new(), eases: Default::default(), sight: Sight::new(Vec::new(), STAGE), floor: STAGE.y, seen: Default::default(), cleared: Vec::new() };
        let clip = Clip { name: "w".into(), fps: 30., fov: Lens::One(0.7), position: vec![[0., 1., 4.]], rotation: vec![[0., 0., 0., 1.]], ..Clip::default() };
        let one = Battler { at: [0., 0., 0.], yaw: 0., height: 1., own: true, trainer: false, stands: true };
        let behind = Battler { at: [0., 0., 12.], yaw: 0., height: 1.6, own: true, trainer: true, stands: true };
        assert!(o.clip(Frame::STAGE, &clip, &[one], &[], None).1, "the Pokemon alone is held");
        assert!(!o.clip(Frame::STAGE, &clip, &[one], &[], Some((behind, 1))).1, "the thrower is out of the picture");
        assert!(o.clip(Frame::STAGE, &clip, &[one], &[], Some((behind, 0))).1, "once the ball is open he is not asked for");
    }

    /// A waiting or send-out clip behind something is turned about the one it keeps before another takes its place.
    #[test]
    fn a_refused_waiting_clip_is_turned_before_it_is_given_up() {
        use super::{Frame, Outdoor, Sight, STAGE};
        use firered_native_prototype::battle_waiting::{Battler, Clip, Lens};
        let at = |x: f32, y: f32, z: f32| [STAGE.x + x, STAGE.y + y, STAGE.z + z];
        let wall = [[at(-0.3, 0., 2.), at(0.3, 0., 2.), at(0.3, 4., 2.)], [at(-0.3, 0., 2.), at(0.3, 4., 2.), at(-0.3, 4., 2.)]];
        let o = Outdoor { tall: [0.7; 2], watching: Vec::new(), eases: Default::default(), sight: Sight::new(wall.to_vec(), STAGE), floor: STAGE.y, seen: Default::default(), cleared: Vec::new() };
        let clip = Clip { name: "w".into(), fps: 30., fov: Lens::One(0.7), position: vec![[0., 1., 4.]], rotation: vec![[0., 0., 0., 1.]], ..Clip::default() };
        let one = Battler { at: [0., 0., 0.], yaw: 0., height: 1., own: true, trainer: false, stands: true };
        let (played, may) = o.clip(Frame::STAGE, &clip, &[one], &[], None);
        assert!(may, "some turn sees past the wall");
        assert!(played.position[0] != clip.position[0] && played.rotation[0] != clip.rotation[0], "and the clip that plays is that turn");
    }

    /// A move's cut is drawn back and raised after it is chosen: what is tested is where the eye ends.
    #[test]
    fn a_move_s_eye_with_back_and_rise_never_ends_in_the_fir() {
        use super::{big_cut, Frame, Outdoor, Sight, Stand, STAGE};
        let at = |x: f32, y: f32, z: f32| [STAGE.x + x, STAGE.y + y, STAGE.z + z];
        let side = |a: (f32, f32), b: (f32, f32)| [at(a.0, 0., a.1), at(b.0, 0., b.1), at(b.0, 4., b.1), at(a.0, 4., a.1)];
        let round = [(-0.5, 7.5), (0.5, 7.5), (0.5, 8.5), (-0.5, 8.5)];
        let fir: Vec<[[f32; 3]; 3]> = (0..4).map(|i| side(round[i], round[(i + 1) % 4])).flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).collect();
        let o = Outdoor { tall: [0.7; 2], watching: Vec::new(), eases: Default::default(), sight: Sight::new(fir, STAGE), floor: STAGE.y, seen: Default::default(), cleared: Vec::new() };
        let one = Stand { feet: STAGE, height: 1., radius: 0.3 };
        let asked = (STAGE + Vec3::new(0., 1.5, 4.), STAGE + Vec3::Y * 0.5);
        let wide = (STAGE + Vec3::new(9., 3., 0.), STAGE);
        let (eye, _) = big_cut(Some(&o), Frame::STAGE, asked, (1., 0.5, 0.), 1., one, STAGE, wide);
        let from = eye - STAGE;
        assert!(from.x.abs() > 1.1 || from.z < 6.9 || from.z > 9.1, "the eye ends in the fir: {from}");
        let (open, _) = big_cut(None, Frame::STAGE, asked, (1., 0.5, 0.), 1., one, STAGE, wide);
        assert_eq!(open, STAGE + Vec3::new(0., 3., 8.), "the arena draws the cut as pulled");
    }

    /// The pair between a wall, a row of firs and the water: no view of them without taking a fir away, so no row at all.
    #[test]
    fn a_pair_between_wall_firs_and_water_takes_the_arena() {
        use super::{outdoor_row, Sight};
        let block = |x0: f32, x1: f32, z0: f32, z1: f32| {
            let side = |a: (f32, f32), b: (f32, f32)| [[a.0, 0., a.1], [b.0, 0., b.1], [b.0, 6., b.1], [a.0, 6., a.1]];
            let round = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)];
            (0..4).map(|i| side(round[i], round[(i + 1) % 4])).flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).collect::<Vec<_>>()
        };
        let walkable = |x: i32, z: i32| x.abs() <= 1 && (-8..=1).contains(&z);
        let ground = |_: f32, _: f32| 0.;
        let row = |sight: &Sight| outdoor_row(Vec3::ZERO, Vec2::new(0., -1.), false, false, &[0.7, 0.7], &[0.7; 2], &[], sight, &walkable, &ground);
        assert!(row(&Sight::default()).is_some(), "the strip alone holds a row");
        let mut shut = Sight::new([block(-2.2, -2., -12., 0.6), block(2., 2.2, -12., 0.6)].concat(), Vec3::ZERO);
        for x in -2..=2 {
            let x = x as f32;
            shut.add_faces(block(x - 0.5, x + 0.5, 0.5, 0.7), Vec3::ZERO);
        }
        assert!(row(&shut).is_none(), "seen only with a fir taken away");
    }

    /// The wide view holds the tallest either party can send and hides them behind no one: a roof that would cover a tall one's
    /// head leaves no row (the arena), and people standing in the way move the view.
    #[test]
    fn the_tallest_and_the_onlookers_are_asked_before_a_row_is_taken() {
        use super::{outdoor_row, Sight};
        let ground = |_: f32, _: f32| 0.;
        let row = |tall: f32, watching: &[Vec3], sight: &Sight| outdoor_row(Vec3::ZERO, Vec2::new(0., -1.), false, false, &[0.7, 0.7], &[0.7, tall], watching, sight, &|_, _| true, &ground);
        let open = Sight::default();
        let first = row(0.7, &[], &open).expect("open ground");
        assert!(row(3.0, &[], &open).is_some(), "open ground holds a tall one");
        // A flat roof 4 m up over all: a small one is seen under it, a 6 m one's head is above it from below and its feet from above.
        let roof = [[[-30., 4., -30.], [30., 4., -30.], [30., 4., 30.]], [[-30., 4., -30.], [30., 4., 30.], [-30., 4., 30.]]];
        let covered = Sight::new(roof.to_vec(), Vec3::ZERO);
        assert!(row(0.7, &[], &covered).is_some(), "the small ones stand under the roof");
        assert!(row(6.0, &[], &covered).is_none(), "the tall one would be hidden at every turn");
        // A line of people across, just behind RED.
        let watching: Vec<Vec3> = (-8..=8).map(|i| Vec3::new(i as f32 * 0.25, 0., 1.2)).collect();
        let past = row(0.7, &watching, &open);
        assert!(past.is_none_or(|r| r.eye != first.eye || r.frame.yaw != first.frame.yaw), "the first view looks through them");
    }

    /// A light that hides the others for its own camera hides nobody under another view.
    #[test]
    fn a_move_with_a_view_is_not_seen_from_home() {
        let made = |view: &str| firered_native_prototype::made_move::Made::parse(&format!(r#"{{"format":1,{view}"move":{{"rate":60,"end":60,"steps":[]}},"files":{{}}}}"#)).expect("the made-up move reads");
        let with = made(r#""view":{"name":"ew100","fps":60,"avoid":[],"fov":[0.5],"position":[[0,1,5]],"rotation":[[0,0,0,1]]},"#);
        assert!(super::told_from_home(Some(&made(""))) && !super::told_from_home(Some(&with)));
    }

    #[test]
    fn a_lights_own_view_refused_for_home_hides_nobody() {
        use super::light_shot;
        // The faint's light (ee620) takes the others away; its view fails the moment and home is drawn, across the field.
        assert_eq!(light_shot(true, Some(1), None, |_| false), (None, true), "home looks at the other's place: he stands on it");
        assert_eq!(light_shot(true, Some(1), None, |_| true), (Some(1), false), "its own view: hidden as the file has it");
        assert_eq!(light_shot(true, None, Some(2), |_| true), (Some(2), true), "another clip");
        assert_eq!(light_shot(false, None, Some(2), |_| true), (Some(2), false), "no light");
    }

    #[test]
    fn a_light_hides_others_only_while_its_own_clip_plays() {
        use super::light_hides;
        assert!(light_hides(true, Some((0, 0.))) && light_hides(true, Some((0, 8.))), "its own clip, turned or not");
        assert!(!light_hides(true, Some((1, 0.))), "another clip");
        assert!(!light_hides(true, None), "the wide view");
        assert!(!light_hides(false, Some((0, 0.))), "no light");
    }

    /// COMET PUNCH's blows landed out of the picture: at the hit of every class of path that strikes another, the one struck is in
    /// view, for every pair of the sizes, either way round, singly and doubly.
    #[test]
    fn at_a_blow_every_class_path_holds_the_one_struck() {
        use battle_camera::Class;
        let (w, h) = window_size();
        let cards = card_columns_for(w, h);
        let mut cases: Vec<(Layout, Vec<(f32, Option<f32>)>, usize, usize)> = Vec::new();
        for a in SIZES {
            for b in SIZES {
                for (user, target) in [(0, 1), (1, 0)] {
                    cases.push((Layout::SINGLE.local(), vec![a, b], user, target));
                }
            }
        }
        for sizes in [[SIZES[0], SIZES[2], SIZES[1], SIZES[3]], [SIZES[5]; 4], [SIZES[6], SIZES[5], SIZES[0], SIZES[5]]] {
            for (user, target) in [(0, 1), (1, 0), (0, 3), (2, 1), (3, 2)] {
                cases.push((Layout { double: true, pair: false, frame: Frame::STAGE }, sizes.to_vec(), user, target));
            }
        }
        let mut lost: Vec<String> = Vec::new();
        for (layout, sizes, user, target) in cases {
            let heights: Vec<f32> = sizes.iter().map(|s| s.0).collect();
            let subjects: Vec<(Vec3, f32)> = heights.iter().enumerate().map(|(b, h)| (layout.battler(b), *h)).collect();
            let cards = layout.double.then_some(cards);
            let people: Vec<Body> = (0..2).map(|i| Body::new(layout.person(i), [1.7, 1.7][i], Some(PERSON_RADIUS))).collect();
            let table = arc_table(layout, &subjects, &people, cards.as_ref());
            let main = arc_view(&table, layout, 0., 0., &subjects);
            let others: Vec<Body> = (0..layout.count()).filter(|b| *b != user).map(|b| Body::new(layout.battler(b), heights[b], sizes[b].1)).chain(people.iter().copied()).collect();
            let side = if layout.double { side_view(Body::new(layout.battler(user), heights[user], sizes[user].1), layout.battler(target), &others, cards.as_ref()) } else { close_view(layout.battler(user), layout.battler(target), heights[user]) };
            for class in [Class::Contact, Class::Travel, Class::Target, Class::Stream, Class::Field] {
                let keys = path_keys(class, layout, &heights, PathWho { user, target, lunge: 1.0 }, main, side, &others, cards.as_ref());
                // (the hit a second into a look of three, as the path's own run has it)
                let weight = battle_camera::weight(class, 1., 1., 3.).unwrap_or_else(|| super::super::move_look::lunge_k(1. / 3., 0.33, false));
                let (eye, look) = (keys[0].0.lerp(keys[1].0, weight), keys[0].1.lerp(keys[1].1, weight));
                if !fits(eye, look, &[(layout.battler(target), heights[target])], cards.as_ref()) {
                    lost.push(format!("{class:?} {sizes:?} {user} to {target} double {}: eye {eye:?} look {look:?}", layout.double));
                }
            }
        }
        assert!(lost.is_empty(), "{} blows out of the picture; first ones: {:#?}", lost.len(), &lost[..lost.len().min(6)]);
    }

    /// A side view of battler N has nothing between the eye and N and the eye starts inside no one's bounds (a Pokemon's or a person's),
    /// no nearer thing fills the picture, and N stands whole between the cards and the text box: for each of the four towards each of
    /// the other three, for the real sizes (ONIX beside SNORLAX the widest) and the extremes, with the foe's two people or the one.
    #[test]
    fn a_doubles_side_view_stands_clear_of_everyone_and_keeps_its_subject_whole() {
        let (w, h) = window_size();
        let cards = card_columns_for(w, h);
        // Route 16's LEA and JED, as the import sizes them: CHARMANDER, RAPIDASH (a turning reach of 2.7 m), CHARMANDER, NINETALES; the
        // woman (LEA) stands behind RAPIDASH and the man (JED) behind NINETALES, at the layout's places for the second person.
        let r16 = [SIZES[4], (1.81, Some(2.6917)), SIZES[4], (1.11, Some(1.0835))];
        let sets: Vec<[(f32, Option<f32>); 4]> = vec![
            r16,
            [SIZES[0], SIZES[2], SIZES[1], SIZES[3]],
            [SIZES[4], SIZES[2], SIZES[4], SIZES[3]],
            [SIZES[1], SIZES[0], SIZES[0], SIZES[1]],
            [SIZES[5]; 4],
            [SIZES[6]; 4],
            [SIZES[6], SIZES[5], SIZES[0], SIZES[5]],
        ];
        for pair in [true, false] {
            let layout = Layout { double: true, pair, frame: Frame::STAGE };
            for sizes in &sets {
                for from in 0..4 {
                    for to in (0..4).filter(|t| *t != from) {
                        let subject = Body::new(layout.battler(from), sizes[from].0, sizes[from].1);
                        let others = bodies_of(layout, *sizes, Some(from));
                        let (eye, look) = side_view(subject, layout.battler(to), &others, Some(&cards));
                        let what = format!("side view of {from} towards {to}, pair {pair}, sizes {sizes:?}: eye {:?} look {:?}", eye - STAGE, look - STAGE);
                        for o in &others {
                            assert!(!o.near(eye, 0.), "{what}: the eye is inside a body at {:?}", o.feet - STAGE);
                            for k in [0.15, 0.5, 0.95] {
                                assert!(!o.blocks(eye, subject.feet + Vec3::Y * subject.height * k), "{what}: a body at {:?} stands between", o.feet - STAGE);
                            }
                            // Nothing but the aimed-at one stands between the eye and it.
                            let aimed = Body::new(layout.battler(to), sizes[to].0, sizes[to].1);
                            if (o.feet - aimed.feet).length() > 0.01 {
                                assert!(!o.blocks(eye, aimed.feet + Vec3::Y * 0.5 * aimed.height), "{what}: a body at {:?} hides the one aimed at", o.feet - STAGE);
                            }
                            let (top, bottom) = screen_span(eye, look, o.feet, o.height).unwrap_or((0.5, 0.5));
                            let nearer = (eye - o.feet).length() < (eye - subject.feet).length();
                            assert!(!nearer || bottom - top < 0.5, "{what}: a nearer body at {:?} fills the picture ({top:.2} to {bottom:.2})", o.feet - STAGE);
                        }
                        let (top, bottom) = screen_span(eye, look, subject.feet, subject.height).expect("in front of the camera");
                        let (x0, x1) = screen_across(eye, look, subject.feet, subject.height).expect("in front of the camera");
                        assert!(top >= cards.top_for(x0, x1) - 0.001 && bottom <= safe_bottom() + 0.001, "{what}: the subject at {top:.2} to {bottom:.2} across {x0:.2} to {x1:.2}");
                    }
                }
            }
        }
    }

    /// A double's opening shots show both foe people whole across the picture, and the versus shot's eye stands clear of RED with his
    /// back no more than a third of the picture's width, the foe's two people to the right of him.
    #[test]
    fn a_doubles_pose_and_versus_shots_frame_both_foe_people_and_stand_clear_of_red() {
        use super::super::battle_director::View;
        for heights in [[1.7, 1.7, 1.9], [1.5, 1.2, 1.2], [1.8, 1.0, 2.4]] {
            let layout = Layout { double: true, pair: true, frame: Frame::STAGE };
            let people = [0, 1, 2].map(|i| Body::new(layout.person(i), heights[i], Some(PERSON_RADIUS)));
            let pose = trainer_shot(View::Pose, heights, layout);
            for (i, o) in people.iter().enumerate() {
                assert!(!o.near(pose.eye, 0.), "pose {heights:?}: the eye is inside person {i}");
            }
            let tan = (pose.fov / 2.).tan();
            let (forward, aspect) = ((pose.look - pose.eye).normalize(), 16. / 9.);
            let right = forward.cross(Vec3::Y).normalize();
            let up = right.cross(forward);
            for i in [1, 2] {
                // Both whole: head and feet inside the picture, left and right edges of the body inside it.
                for p in [people[i].feet, people[i].feet + Vec3::Y * people[i].height] {
                    for side in [-1., 1.] {
                        let v = p + right * side * PERSON_RADIUS - pose.eye;
                        let z = v.dot(forward);
                        assert!(z > 0.1, "pose {heights:?}: person {i} behind the camera");
                        let (x, y) = (0.5 + v.dot(right) / z / (2. * tan * aspect), 0.5 - v.dot(up) / z / (2. * tan));
                        assert!((0.02..=0.98).contains(&x) && (0.02..=0.98).contains(&y), "pose {heights:?}: person {i} cut by the picture at {x:.2}, {y:.2}");
                    }
                }
            }
            let versus = trainer_shot(View::Versus, heights, layout);
            for (i, o) in people.iter().enumerate() {
                assert!(!o.near(versus.eye, 0.5), "versus {heights:?}: the eye is within reach of person {i}");
            }
            let tan = (versus.fov / 2.).tan();
            let (forward, aspect) = ((versus.look - versus.eye).normalize(), 16. / 9.);
            let right = forward.cross(Vec3::Y).normalize();
            let across = |o: &Body| {
                let xs: Vec<f32> = [-1., 1.].iter().map(|side| {
                    let v = o.feet + right * side * o.radius + Vec3::Y * 0.5 * o.height - versus.eye;
                    0.5 + v.dot(right) / v.dot(forward) / (2. * tan * aspect)
                }).collect();
                (xs[0].min(xs[1]), xs[0].max(xs[1]))
            };
            let red = across(&people[0]);
            assert!(red.1 - red.0 < 0.34, "versus {heights:?}: RED's back is {:.2} of the picture's width", red.1 - red.0);
            for i in [1, 2] {
                let (x0, x1) = across(&people[i]);
                assert!(x0 > red.1 && x1 < 0.98, "versus {heights:?}: person {i} across {x0:.2} to {x1:.2}, RED {:.2} to {:.2}", red.0, red.1);
            }
        }
    }

    /// BUG-5e1a7b95: SELPHY's hair and BLUE's spikes were cut by the top edge. Hair over the head bone counts in the height, and a
    /// single foe of any height stands whole between the top edge and the line box.
    #[test]
    fn a_single_foe_of_any_height_is_whole_from_hair_to_shoes_in_the_challenge_shot() {
        use super::super::battle_director::View;
        assert_eq!(trainer_height(Some(tall_of(1.5, [0.9, 2.1].into_iter()))), 2.1, "hair over the bone");
        assert_eq!(trainer_height(Some(tall_of(1.5, [1.55].into_iter()))), 1.5 + HEAD_TOP, "nothing higher than a head");
        let layout = Layout { double: false, pair: false, frame: Frame::STAGE };
        for tenths in 8..=30 {
            let h = tenths as f32 / 10.;
            let shot = trainer_shot(View::Versus, [1.7, h, h], layout);
            let tan = (shot.fov / 2.).tan();
            let forward = (shot.look - shot.eye).normalize();
            let up = forward.cross(Vec3::Y).normalize().cross(forward);
            let at = |p: Vec3| {
                let v = p - shot.eye;
                0.5 - v.dot(up) / v.dot(forward) / (2. * tan)
            };
            let middle = layout.foe_people();
            let (feet, head) = (at(middle), at(middle + Vec3::Y * h));
            assert!(head >= 0.03 - 1e-3 && feet <= 0.63, "{h}: from {head:.2} to {feet:.2}");
        }
    }

    /// The redesigned versus shot (design/TRAINER-INTRO-REDESIGN.md): a grown trainer (1.0 m to his head bone) stands 0.40 to 0.60 of the picture
    /// tall with his feet at 0.62 (above the line box at 0.63), RED's back under 0.34 of the width at the left, the foe right of him; and a
    /// tall one is still whole (head 0.03 under the top edge) in a single battle and a double.
    #[test]
    fn the_versus_shot_stands_the_foe_half_the_picture_tall_with_his_feet_above_the_line_box() {
        use super::super::battle_director::View;
        for (double, pair, heights) in [(false, false, [1.0, 1.0, 1.0]), (false, false, [1.0, 1.2, 1.2]), (true, true, [1.0, 1.0, 1.1]), (false, false, [1.7, 1.9, 1.9]), (true, true, [1.8, 1.0, 2.4])] {
            let layout = Layout { double, pair, frame: Frame::STAGE };
            let shot = trainer_shot(View::Versus, heights, layout);
            let tan = (shot.fov / 2.).tan();
            let (forward, aspect) = ((shot.look - shot.eye).normalize(), 16. / 9.);
            let right = forward.cross(Vec3::Y).normalize();
            let up = right.cross(forward);
            let at = |p: Vec3| {
                let v = p - shot.eye;
                let z = v.dot(forward);
                (0.5 + v.dot(right) / z / (2. * tan * aspect), 0.5 - v.dot(up) / z / (2. * tan))
            };
            let middle = layout.foe_people();
            let tallest = if layout.pair { heights[1].max(heights[2]) } else { heights[1] };
            let (feet, head) = (at(middle).1, at(middle + Vec3::Y * tallest).1);
            assert!(head >= 0.03 - 1e-3, "{heights:?}: the head top is at {head:.2} of the height");
            assert!(feet <= 0.97, "{heights:?}: the feet are at {feet:.2}");
            if tallest <= 1.2 {
                assert!((feet - 0.62).abs() < 0.01 && feet < 0.63, "{heights:?}: the feet are at {feet:.2}");
                if !layout.pair {
                    assert!((0.40..=0.60).contains(&(feet - head)), "{heights:?}: the foe is {:.2} of the height", feet - head);
                } else {
                    // A pair has three rules, and the eye stands where the farthest of them puts it, so exactly one binds and the other two
                    // are under their limits: the eye is never nearer than VERSUS_BEHIND_DOUBLE behind RED; the two foes take no more than
                    // 0.70 of the width (they are drawn whole); the taller stands 0.42 of the height.
                    let ahead = |p: Vec3| (p - shot.eye).dot(forward);
                    let half = (layout.person(1).x - middle.x).abs().max((layout.person(2).x - middle.x).abs()) + PERSON_RADIUS;
                    let (tall, width) = (feet - head, 2. * half / (ahead(middle) * 2. * tan * aspect));
                    let behind = shot.eye.z - layout.person(0).z;
                    let (eps, eps_m) = (5e-3, 1e-3);
                    assert!(tall <= 0.42 + eps && width <= 0.70 + eps && behind >= VERSUS_BEHIND_DOUBLE - eps_m, "{heights:?}: the taller is {tall:.3} of the height (at most 0.42), the pair {width:.3} of the width (at most 0.70), the eye {behind:.3} m behind RED (at least {VERSUS_BEHIND_DOUBLE})");
                    let binding = [("height", (tall - 0.42).abs() <= eps), ("width", (width - 0.70).abs() <= eps), ("RED's distance", (behind - VERSUS_BEHIND_DOUBLE).abs() <= eps_m)];
                    let bound: Vec<&str> = binding.iter().filter(|b| b.1).map(|b| b.0).collect();
                    assert_eq!(bound.len(), 1, "{heights:?}: exactly one rule binds, and these do: {bound:?} (taller {tall:.3}, width {width:.3}, behind {behind:.3})");
                }
            }
            let red = layout.person(0);
            let (rl, rr) = (at(red - right * PERSON_RADIUS).0, at(red + right * PERSON_RADIUS).0);
            // His back, a shoulder's 0.17 m to each side (PERSON_RADIUS is the room he takes up, a wider thing): under a third of the width.
            let (rl, rr) = (at(red - right * 0.17).0, at(red + right * 0.17).0);
            assert!(rr - rl < 0.34, "{heights:?}: RED's back is {:.2} of the width", rr - rl);
        }
    }

    /// Let's Go's battlers stand 5.4 m apart in the middle of nine frames of the game (4.0 to 7.3). The user's side keeps its
    /// place before the camera, so it is the foe's that stands farther; the row found in a room or on the field reaches past
    /// the foe's person, and the shortest one still holds the foe's Pokemon and a metre round it.
    #[test]
    fn the_battlers_stand_as_far_apart_as_let_s_go_s() {
        assert!((SINGLE_SPOTS[0].z - SINGLE_SPOTS[1].z - 5.4).abs() < 1e-3, "{}", SINGLE_SPOTS[0].z - SINGLE_SPOTS[1].z);
        assert!((SINGLE_SPOTS[0].z - 1.6).abs() < 1e-3, "the user's side keeps its place");
        for (person, battler) in SINGLE_PEOPLE.iter().zip(SINGLE_SPOTS) {
            assert!(((person.z - battler.z).abs() - 2.3).abs() < 1e-3, "a person stands 2.3 m behind its Pokemon: {person} {battler}");
        }
        let far = SINGLE_PEOPLE[1].z.min(DOUBLE_PEOPLE[2].z).min(DOUBLE_LONE_PERSON.z);
        assert!(super::super::battle_strip::REACH_FRONT <= far - 0.5, "the row ends before the foe's person at {far}");
        assert!(super::super::battle_strip::REACH_FRONT_SHORT <= SINGLE_SPOTS[1].z - 1.0, "the shortest row ends before the foe");
    }

    /// The double's places are the design's: partners 2.0 m apart, the player's right one 0.4 m nearer the camera and the foe's right
    /// 0.4 m farther, each foe person 2.3 m behind its Pokemon and 0.3 m outward, RED 2.3 m behind his row; and from the double's eye
    /// the four stand across the picture in order, none covering another (-0.37, +0.41 and -0.15, +0.16 of the half-width at 16:9; the foes stand 5.4 m from the player's, as Let's Go's do, so nearer the middle).
    #[test]
    fn a_doubles_places_are_the_designs_and_no_pokemon_covers_another() {
        let layout = Layout { double: true, pair: true, frame: Frame::STAGE };
        let at = |b: usize| layout.battler(b) - STAGE;
        assert_eq!(at(0).x - at(2).x, -2.0);
        assert_eq!(at(1).x - at(3).x, 2.0);
        assert!((at(2).z - at(0).z - 0.4).abs() < 2e-3 && (at(3).z - at(1).z + 0.4).abs() < 2e-3);
        assert!((at(0).z - SINGLE_SPOTS[0].z).abs() < 2e-3 && (at(1).z - SINGLE_SPOTS[1].z).abs() < 2e-3, "the left ones stand on a single battle's row");
        for (person, battler, out) in [(1, 1, 0.3), (2, 3, -0.3)] {
            let (p, m) = (layout.person(person) - STAGE, at(battler));
            assert!((m.z - p.z - 2.3).abs() < 2e-3 && (p.x - m.x - out).abs() < 2e-3, "person {person} behind battler {battler}");
        }
        assert!((layout.person(0) - STAGE).z - at(0).z - 2.3 < 2e-3);
        let eye = layout.eye();
        let across: Vec<f32> = (0..4).map(|b| (layout.battler(b).x - eye.x) / ((eye.z - layout.battler(b).z) * 0.683)).collect();
        assert!((across[0] + 0.37).abs() < 0.01 && (across[2] - 0.41).abs() < 0.01 && (across[1] - 0.156).abs() < 0.01 && (across[3] + 0.149).abs() < 0.01, "{across:?}");
        // Left to right on the screen: 0, 3, 1, 2 (the player's left, the foe's right, the foe's left, the player's right), no two
        // of them closer than 0.05 of the half-width.
        let mut sorted = across.clone();
        sorted.sort_by(f32::total_cmp);
        assert!(sorted.windows(2).all(|p| p[1] - p[0] > 0.05), "{sorted:?}");
    }

    /// BS-1, BS-2 at the owner's spot (Route 3, 2026-12-04: LASS JANICE stands at (19, 9) facing west, RED comes from the west): from FireRed's
    /// own map data the finder lays the row on Route 3's own ground, every place of it (both Pokemon, both people, the camera) on a cell a
    /// person can stand on, the foe's side the way JANICE stands; and the versus shot's set is the far stage, not the world.
    #[test]
    fn a_battle_on_route_3_stands_on_its_own_ground_and_the_versus_shot_has_a_set_of_its_own() {
        use firered_native_prototype::{Cell, World};
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let map = world.maps.iter().find(|m| m.id == "route3").unwrap();
        let janice = map.npcs.iter().find(|n| n.script.contains("Janice")).unwrap().at;
        let walkable = |x: i32, z: i32| map.terrain_walkable(Cell(x, z));
        let ground = battle_strip::Ground { walkable: &walkable, solid: &|_, _| false, height: &|_, _| 0. };
        let red = Vec3::new(15., 0., 9.);
        let way = Vec2::new(janice.0 as f32 - red.x, janice.1 as f32 - red.z);
        // (A whole row, else the standing places with the people and Pokemon as the stage spaces them, else closer together: the rows turn under a quarter turn only.)
        let (points, free, line_end) = standing_places(false, true);
        let standing = battle_strip::Standing { points: &points, free: &free, line_end, trainer_at: Some(Vec2::new(janice.0 as f32, janice.1 as f32)) };
        let frame = battle_strip::find(red, Layout::red_local(false), way, false, &ground, &|_| true)
            .or_else(|| battle_strip::find_standing(red, Layout::red_local(false), way, &ground, &standing))
            .or_else(|| battle_strip::find_squeezed(red, Layout::red_local(false), way, &ground, &standing))
            .expect("a row fits on Route 3 at the owner's spot");
        let layout = Layout { frame, ..Layout::SINGLE };
        for (what, p) in [("the player's Pokemon", layout.battler(0)), ("the foe's Pokemon", layout.battler(1)), ("RED", layout.person(0)), ("the foe's person", layout.person(1)), ("the camera", layout.eye())] {
            assert!(walkable(p.x.round() as i32, p.z.round() as i32), "{what} stands at {p:?}, not on a cell of Route 3 a person can stand on");
        }
        // The row runs the way JANICE stands, and RED stays within the finder's reach of where he stood.
        let ahead = layout.battler(1) - layout.battler(0);
        assert!(ahead.x > 0., "the foe's Pokemon is {ahead:?} from the player's, JANICE stands east");
        assert!(ahead.x * way.x + ahead.z * way.y > 0., "the foe's side faces JANICE, never turned behind RED");
        assert!((layout.person(0) - red).length() <= 5.1, "RED was put {:?} from where he stood", layout.person(0) - red);
        // The camera's own shots are worked out in the far stage's frame and laid on the world: the same lengths either way.
        let local = layout.local();
        assert!(((layout.battler(1) - layout.battler(0)).length() - (local.battler(1) - local.battler(0)).length()).abs() < 1e-3);
        assert!((frame.from_stage(local.eye()) - layout.eye()).length() < 1e-3);
        // The versus shot's set is the far stage.
        assert_eq!(Layout { frame: Frame::STAGE, ..layout }.person(0), STAGE + SINGLE_PEOPLE[0]);
    }

    /// D-577 (owner 0.18.0, a small S.S. ANNE cabin: the stage in a corner, a wall and a bed in view, the foe off screen): the one rule of every room, over
    /// every room map and every (cell, way) RED can stand in, a single and a double battle. A battle either fits where RED stands, is recentred in the
    /// room's largest free rectangle, or takes the indoor far set; whichever it is, the row's whole footprint is free ground (no wall or furniture in
    /// it, so none between the camera and the stage), and no row is squeezed below 0.7 or forced.
    #[test]
    fn every_room_battle_fits_is_recentred_or_takes_the_far_set_and_never_stands_in_a_wall() {
        use firered_native_prototype::{Cell, World};
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let ways = [Vec2::new(0., 1.), Vec2::new(0., -1.), Vec2::new(1., 0.), Vec2::new(-1., 0.)];
        let (mut fit, mut recentred, mut far) = (0usize, 0usize, 0usize);
        let (mut rooms_far, mut cabin_fit, mut cabin_recentred, mut cabin_far) = (Vec::new(), 0usize, 0usize, 0usize);
        let mut beside = std::collections::BTreeMap::<String, usize>::new();
        // Each room by itself, the rooms shared out over the machine's threads: on one thread this was the last test of every run.
        let indoor: Vec<_> = world.maps.iter().filter(|m| m.indoor).collect();
        let rooms = indoor.len();
        let room = |map: &firered_native_prototype::Map| {
            let scenery = models::Scenery::default();
            let mut moved = 0usize;
            let size = (map.width() as i32, map.height() as i32);
            let mut classes = [0usize; 3];
            strip_ground(map, false, &scenery, |g| {
                for double in [false, true] {
                    for z in 0..size.1 {
                        for x in 0..size.0 {
                            if !map.terrain_walkable(Cell(x, z)) {
                                continue;
                            }
                            let red = Vec3::new(x as f32, 0., z as f32);
                            for way in ways {
                                let place = battle_strip::room_place(red, Layout::red_local(double), way, double, g, size);
                                match place {
                                    battle_strip::RoomPlace::Fits(f) | battle_strip::RoomPlace::Recentred(f) => {
                                        assert!(f.scale >= 0.7 - 1e-6, "{}: a room's row is never squeezed below 0.7", map.id);
                                        // The footprint (people, Pokemon, the camera at home) is free ground: nothing stands between the camera and the stage.
                                        assert!(battle_strip::PASSES[..2].iter().any(|pass| battle_strip::fits_pass(f, double, g, pass)), "{}: the row stands in a wall", map.id);
                                        if let battle_strip::RoomPlace::Fits(_) = place {
                                            assert!((f.world(Layout::red_local(double)) - red).length() < 0.01, "{}: a battle that fits where RED stands never moves him", map.id);
                                        }
                                    }
                                    battle_strip::RoomPlace::Far => {}
                                }
                                // A room that held its row in its largest rectangle keeps that very row; the rest of the room is for those that held none.
                                if !matches!(place, battle_strip::RoomPlace::Fits(_)) {
                                    match battle_strip::recentred_in_largest(way, double, g, size) {
                                        Some(kept) => assert_eq!(place, battle_strip::RoomPlace::Recentred(kept), "{}: the row moved", map.id),
                                        None if place != battle_strip::RoomPlace::Far => moved += 1,
                                        None => {}
                                    }
                                }
                                let k = match place { battle_strip::RoomPlace::Fits(_) => 0, battle_strip::RoomPlace::Recentred(_) => 1, battle_strip::RoomPlace::Far => 2 };
                                classes[k] += 1;
                            }
                        }
                    }
                }
            });
            (classes, moved)
        };
        let next = std::sync::atomic::AtomicUsize::new(0);
        let threads = std::thread::available_parallelism().map_or(4, usize::from).min(12);
        let mut read: Vec<(usize, ([usize; 3], usize))> = std::thread::scope(|s| {
            let share = || {
                let mut out = Vec::new();
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(map) = indoor.get(i) else { break out };
                    out.push((i, room(map)));
                }
            };
            let shares: Vec<_> = (0..threads).map(|_| s.spawn(share)).collect();
            shares.into_iter().flat_map(|h| h.join().unwrap_or_else(|told| std::panic::resume_unwind(told))).collect()
        });
        read.sort_unstable_by_key(|(i, _)| *i);
        assert_eq!(read.iter().map(|(i, _)| *i).collect::<Vec<_>>(), (0..rooms).collect::<Vec<_>>(), "every room is read once");
        for (i, (classes, moved)) in read {
            let map = indoor[i];
            if moved > 0 {
                beside.insert(map.id.clone(), moved);
            }
            fit += classes[0];
            recentred += classes[1];
            far += classes[2];
            if map.id.starts_with("ssanne") {
                (cabin_fit, cabin_recentred, cabin_far) = (cabin_fit + classes[0], cabin_recentred + classes[1], cabin_far + classes[2]);
            }
            if classes[2] > 0 && classes[0] + classes[1] == 0 {
                rooms_far.push(map.id.clone());
            }
        }
        eprintln!("rooms {rooms}: {fit} (cell, way, size) fit where RED stands, {recentred} recentred, {far} take the far set; S.S. ANNE {cabin_fit}/{cabin_recentred}/{cabin_far}; rooms always far: {}", rooms_far.len());
        eprintln!("rooms that always take the far set: {rooms_far:?}");
        eprintln!("rooms whose row now stands outside the largest rectangle, where they took the far set (cell, way, size): {beside:?}");
        assert!(rooms > 100, "the census reads the rooms: {rooms}");
        assert!(fit > 0 && recentred > 0, "a big room fits where RED stands and a cramped one is recentred: {fit}/{recentred}");
        assert!(far > 0, "a room too small for the footprint takes the far set");
    }

    /// The census's one verdict (every rule a row of it must keep), as lines: none for rows as the game has them. Every cell that has no row is named with the
    /// reason the finder gave (a shore or path too narrow for the row, ground that is not level, solid scenery), and the count only goes down: a finder change
    /// that sends more cells to the far set fails here.
    fn census_faults(rows: &[Census]) -> Vec<String> {
        let mut faults = Vec::new();
        for r in rows.iter().filter(|r| r.cells_far > 0 && r.why.is_empty()) {
            faults.push(format!("{} sends {} cells to the far set with no reason logged", r.map, r.cells_far));
        }
        let (cells, far): (usize, usize) = (rows.iter().map(|r| r.cells).sum(), rows.iter().map(|r| r.cells_far).sum());
        let (spots, trainer_far): (usize, usize) = (rows.iter().map(|r| r.trainer_spots).sum(), rows.iter().map(|r| r.trainer_far).sum());
        let (bad, moved, default_bg) = (rows.iter().map(|r| r.bad_points).sum::<usize>(), rows.iter().map(|r| r.red_moved).sum::<usize>(), rows.iter().map(|r| r.default_bg).sum::<usize>());
        if bad != 0 {
            faults.push(format!("{bad} standing points on water, a ledge face or the void (no battle stands anything there)"));
        }
        if moved != 0 {
            faults.push(format!("{moved} battles move RED from where he stands"));
        }
        if default_bg != 0 {
            faults.push(format!("{default_bg} battles load the default background"));
        }
        // With no slide (RED never moves) fewer rows fit whole; what fits no rule takes the turn that breaks least, still on the world (never the far set).
        if far * 100 > cells * 4 {
            faults.push(format!("{far} of {cells} encounter cells need the forced turn (at most 4% on the collision alone)"));
        }
        if trainer_far * 100 > spots * 6 {
            faults.push(format!("{trainer_far} of {spots} trainer spots need the forced turn (at most 6%: cabins and gyms with no room for a row)"));
        }
        faults
    }

    /// W10 (the battle-place census's two cases): Route 24 (a river, a bridge, grass, five trainers) as the game has it, the census says no fault; the
    /// same map with every cell blocked but the grass and the cells a trainer sees (nowhere for a row to lie) has the census say more than 0.
    #[test]
    fn the_battle_place_census_says_zero_for_a_good_map_and_more_for_a_bad_one() {
        use firered_native_prototype::World;
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let trainers = trainers_of(&firered_native_prototype::actors::Data::source());
        let one = |map: &firered_native_prototype::Map| World { maps: vec![map.clone()], ..world.clone() };
        let good = world.maps.iter().find(|m| m.id == "route24").unwrap();
        let rows = census(&one(good), true, &models::Scenery::default(), &trainers);
        assert!(rows[0].cells > 0 && rows[0].trainer_spots > 0, "the good case has encounter cells and trainers' spots: {} {}", rows[0].cells, rows[0].trainer_spots);
        let faults = census_faults(&rows);
        assert!(faults.is_empty(), "a map known good: {faults:#?}");
        // The bad case: only the cells that count stay walkable, each alone among blocked ones.
        let mut bad = good.clone();
        let keep: Vec<bool> = (0..bad.height() as i32)
            .flat_map(|z| (0..bad.width() as i32).map(move |x| (x, z)))
            .map(|(x, z)| good.encounter_type(firered_native_prototype::Cell(x, z)) == 1 && good.terrain_walkable(firered_native_prototype::Cell(x, z)) && (x + z) % 2 == 0)
            .collect();
        for (cell, keep) in bad.cells.iter_mut().zip(keep) {
            if !keep {
                *cell |= 1 << 10;
            }
        }
        let rows = census(&one(&bad), true, &models::Scenery::default(), &trainers);
        assert!(rows[0].cells > 0, "the bad case still has encounter cells");
        assert!(!census_faults(&rows).is_empty(), "grass cells alone among blocked ones have no row: the census must say so ({} of {} cells far)", rows[0].cells_far, rows[0].cells);
    }

    /// 0.17.2 (the owner: Viridian Forest, Mt. Moon and the towers stood on the generic outdoor stage): the census of every map's land-encounter
    /// cells through the one rule (`strip_for`), on the collision alone (the game's own scenery is in the hidden run's list). Every map that has
    /// cells for which no row fits gets the far set of its own kind: a cave's rock or a building's walls, never the outdoor stage.
    #[test]
    fn every_map_a_wild_battle_stands_on_has_its_row_or_a_far_set_of_its_own_kind() {
        use firered_native_prototype::World;
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let trainers = trainers_of(&firered_native_prototype::actors::Data::source());
        let rows = census(&world, true, &models::Scenery::default(), &trainers);
        let (cells, far): (usize, usize) = (rows.iter().map(|r| r.cells).sum(), rows.iter().map(|r| r.cells_far).sum());
        assert!(cells > 1000, "the census reads the encounter cells: {cells}");
        for r in rows.iter().filter(|r| r.cells_far > 0) {
            eprintln!("{} ({}): {} of {} cells have no row ({} pairs): {}", r.map, r.kind, r.cells_far, r.cells, r.pairs_far, r.why);
        }
        for map in &world.maps {
            let want = if map.open_sky() { FarSet::Outdoor } else if map.indoor { FarSet::Room } else if map.map_type == "MAP_TYPE_UNDERGROUND" { FarSet::Cave } else { FarSet::Outdoor };
            assert_eq!(far_set(map), want, "{}", map.id);
        }
        // C38: a battle stands where only its standing places have ground, so at least 99% of the encounter cells and of the places RED stands
        // when a trainer sees him have a place on the world; every other one is listed above with its reason.
        let (spots, trainer_far): (usize, usize) = (rows.iter().map(|r| r.trainer_spots).sum(), rows.iter().map(|r| r.trainer_far).sum());
        for r in rows.iter().filter(|r| r.trainer_far > 0) {
            eprintln!("{} ({}): {} of {} trainer spots have no place: {}", r.map, r.kind, r.trainer_far, r.trainer_spots, r.trainer_why);
        }
        assert!(spots > 1000, "the census reads the trainers' places: {spots}");
        let faults = census_faults(&rows);
        assert!(faults.is_empty(), "{faults:#?}");
        for r in rows.iter().filter(|r| r.forced_water > 0) {
            eprintln!("{}: {} forced standing points on water, e.g. {:?}", r.map, r.forced_water, r.forced_water_cells);
        }
        eprintln!("{} forced standing points still land on water; {} battles stand with the row squeezed", rows.iter().map(|r| r.forced_water).sum::<usize>(), rows.iter().map(|r| r.squeezed).sum::<usize>());
        eprintln!("{far} of {cells} cells and {trainer_far} of {spots} trainer spots have no place on the collision alone");
    }
    /// The owner's find (Route 24, beside Nugget Bridge): a trainer and his Pokemon stood IN the river, where the row's old rule let the foe's person
    /// stand on water. Every trainer of Route 24 and 25, seen from every cell of his four lines, has a place or the far set, and none of the places
    /// stands RED, a Pokemon or the foe's person on a cell nobody can stand on (the foe's person may stand on his own cell).
    #[test]
    fn nothing_stands_in_the_river_beside_nugget_bridge() {
        use firered_native_prototype::World;
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let all = trainers_of(&firered_native_prototype::actors::Data::source());
        let mut placed = 0;
        for id in ["route24", "route25"] {
            let map = world.maps.iter().find(|m| m.id == id).unwrap();
            let scenery = models::Scenery::default();
            for &(t, sight) in &all[id] {
                for w in [Vec2::new(0., 1.), Vec2::new(0., -1.), Vec2::new(1., 0.), Vec2::new(-1., 0.)] {
                    for d in 1..=(sight.max(1) as i32) {
                        let c = firered_native_prototype::Cell(t.0 + w.x as i32 * d, t.1 + w.y as i32 * d);
                        if !map.terrain_walkable(c) {
                            continue;
                        }
                        let red = Vec3::new(c.0 as f32, 0.025, c.1 as f32);
                        let trainer = Some(Vec2::new(t.0 as f32, t.1 as f32));
                        if let Some(frame) = strip_for(map, true, &scenery, red, Vec2::new(-w.x, -w.y), false, trainer) {
                            placed += 1;
                            assert_eq!(bad_points(map, true, &scenery, frame, false, trainer), 0, "{id}: trainer {t:?} seen from {c:?} has a place standing on water");
                        }
                    }
                }
            }
        }
        assert!(placed > 20, "the bridge's trainers are placed: {placed}");
        // A narrow patch of grass (owner: RED teleported and flashed at the start of a battle in one): a strip three cells wide along the way he faces. The place
        // turns about him or is the far set; it never slides him.
        let strip = |x: i32, _z: i32| (15..=17).contains(&x);
        let ground = battle_strip::Ground { walkable: &strip, solid: &|_, _| false, height: &|_, _| 0. };
        let red = Vec3::new(16., 0.025, 20.);
        for way in [Vec2::new(0., 1.), Vec2::new(0., -1.), Vec2::new(1., 0.), Vec2::new(-1., 0.)] {
            let (points, free, line_end) = standing_places(false, false);
            let standing = battle_strip::Standing { points: &points, free: &free, line_end, trainer_at: None };
            for frame in [battle_strip::find(red, Layout::red_local(false), way, false, &ground, &|_| true), battle_strip::find_standing(red, Layout::red_local(false), way, &ground, &standing)].into_iter().flatten() {
                assert!((frame.world(Layout::red_local(false)) - red).length() < 1e-3, "RED stays where he stands in a narrow patch, facing {way:?}");
            }
        }
    }
    /// The owner's find (0.17.2): "When a trainer starts talking to you the text briefly flashes the battle bg": no battle scene is drawn on the frame the
    /// battle becomes active (the trainer's words are still on the field's text box), nor through the opening's rings and smear over the field.
    #[test]
    fn no_battle_scene_draws_before_the_opening_covers_the_field() {
        use super::super::battle_director::{start_beats_from, opening_lines, Director};
        let mut d = Director::default();
        assert!(!scene_is_up(true, true, d.directing(), d.player.over_field), "the frame the battle becomes active: the field's text box is still up");
        d.directing = true;
        d.player.begin(start_beats_from(&opening_lines(Some("BUG CATCHER RICK"), "Weedle"), "Charmander", &[]));
        let mut covered_at = None;
        for frame in 0..4000 {
            d.player.step(1. / 60., d.player.waiting_for_button(), false);
            let up = scene_is_up(true, true, d.directing(), d.player.over_field);
            assert!(!up || d.covered(), "frame {frame}: the scene draws while the rings or the smear are still over the field");
            if up && covered_at.is_none() {
                covered_at = Some(frame);
            }
        }
        assert!(covered_at.is_some(), "the scene draws once the opening has covered the field");
        // A trainer's sighting: the battle is set up (active, integrated) on the frames its words are still on the field's text box, before the
        // director has begun: the scene stays away for every one of them.
        let waiting = Director::default();
        for frame in 0..120 {
            assert!(!scene_is_up(true, true, waiting.directing(), waiting.player.over_field), "frame {frame} of the trainer's words");
        }
    }

    #[test]
    fn the_arena_goes_while_a_move_shows_ground_of_its_own_and_comes_back() {
        let mut app = App::new();
        app.insert_resource(MoveStage(true)).add_systems(Update, move_stage);
        let world = app.world_mut();
        let arena = world.spawn((StagePart, Visibility::Inherited)).id();
        let scenery = world.spawn((super::super::presentation::Geometry, Mesh3d::default(), Visibility::Inherited)).id();
        let other = world.spawn((Mesh3d::default(), Visibility::Inherited)).id();
        app.update();
        let seen = |app: &App, e: Entity| *app.world().get::<Visibility>(e).expect("a visibility") != Visibility::Hidden;
        assert_eq!([arena, scenery, other].map(|e| seen(&app, e)), [false, false, true]);
        app.world_mut().resource_mut::<MoveStage>().0 = false;
        app.update();
        assert_eq!([arena, scenery, other].map(|e| seen(&app, e)), [true, true, true]);
    }
}

/// Why a battle that was to have the 3D stage is drawn on the flat panel instead, for the log.
pub(super) fn no_stage_reason(battle_3d: bool, files: usize) -> Option<&'static str> {
    (battle_3d && files == 0).then_some("no arena files under assets/letsgo/battle (Setup makes them): the battle is drawn on the flat panel")
}

#[cfg(test)]
mod no_stage_tests {
    #[test]
    fn a_battle_without_its_files_says_why_it_is_flat() {
        assert!(super::no_stage_reason(true, 0).is_some_and(|why| why.contains("assets/letsgo/battle")));
        assert_eq!((super::no_stage_reason(true, 3), super::no_stage_reason(false, 0)), (None, None));
    }
}

#[cfg(test)]
mod model_piece_view_tests {
    use bevy::prelude::{Transform, Vec3};

    /// BONE CLUB's bone as its file places it (0.8 up, 2.5 m ahead of the target) stands inside the home view. The view a move's
    /// BUG-5e1a7c0a (design/move-camera-carried-off-design-1231.md, rule 2): a wild GEODUDE's TACKLE. At the reset that ends the
    /// BUG-5e1a7c54 (design/move-camera-carried-off-design-1231.md, rule 2): HARDEN's and SUCKER PUNCH's own resets showed the
    /// battle's side view, two pictures at the start and a lurch and glide at the end.
    #[test]
    fn harden_s_first_picture_and_sucker_punch_s_end_are_home() {
        use firered_native_prototype::made_move::Made;
        let made = |end: u32, steps: &str| Made::parse(&format!(r#"{{"format":1,"move":{{"rate":60,"end":{end},"steps":[{steps}]}},"files":{{}}}}"#)).unwrap();
        let harden = made(130, r#"{"at":0,"to":0,"do":"camera_reset"},{"at":8,"to":8,"do":"camera_to","who":0,"node":15,"pos":[180,30,240],"look":[0,10,0],"by_size":1},{"at":130,"to":130,"do":"camera_reset"}"#);
        let punch = made(99, r#"{"at":0,"to":0,"do":"camera_reset"},{"at":0,"to":0,"do":"camera_to","who":0,"node":15,"pos":[350,80,150],"look":[20,10,0],"by_size":1},{"at":26,"to":47,"do":"camera_to","who":1,"node":5,"pos":[250,20,350],"look":[20,10,0],"ease":7,"by_size":1},{"at":99,"to":99,"do":"camera_reset"}"#);
        assert!(super::told_from_home(Some(&harden)) && super::told_from_home(Some(&punch)), "none of the stage's own shots runs under them");
        let first = harden.camera(0.);
        assert!(first.from.is_none() && first.to.is_none(), "the eye of the first picture is home's");
        let last = punch.camera(99.);
        assert!(last.to.is_none() && last.k == 1., "and at its end");
    }

    /// The side view that swung before a made move does not stand waiting and come back after it.
    #[test]
    fn a_shot_of_the_stage_s_own_does_not_outlast_a_made_move_told_from_home() {
        let (mut side_k, mut move_k) = (0.8, 0.5);
        super::shots_stand_down(&mut side_k, &mut move_k);
        assert_eq!((side_k, move_k), (0., 0.));
    }

    /// target's shot the battle's side view, run under the move, showed through: RED's side from behind a HIKER, for two pictures.
    #[test]
    fn tackle_s_reset_shows_no_view_but_home() {
        use firered_native_prototype::made_move::Made;
        let m = Made::parse(&format!(r#"{{"format":1,"move":{{"rate":60,"end":129,"steps":[
            {{"at":20,"to":20,"do":"camera_reset"}},{{"at":20,"to":20,"do":"camera_to","who":0,"node":5,"pos":[230,80,-250],"look":[0,50,50],"fov":35,"ease":8,"by_size":1}},
            {{"at":28,"to":41,"do":"move_to","who":0,"toward":0,"node":16,"offset":[0,0,50],"rate":100}},
            {{"at":46,"to":70,"do":"camera_to","who":1,"node":5,"pos":[150,80,280],"look":[0,50,50],"ease":7,"by_size":1}},
            {{"at":50,"to":61,"do":"move_to","who":0,"toward":0,"node":16,"offset":[0,0,100],"rate":100}},
            {{"at":56,"to":56,"do":"attack_motion","who":0,"motion":32}},{{"at":64,"to":75,"do":"move_back","who":0}},
            {{"at":120,"to":129,"do":"move_back","who":0}},{{"at":124,"to":124,"do":"camera_reset","ease":8}}]}},"files":{{}}}}"#)).unwrap();
        assert!(super::told_from_home(Some(&m)), "none of the stage's own shots runs under it");
        let target = m.camera(70.).to;
        assert!(target.is_some());
        for frame in 140..=258 {
            let at = m.camera(frame as f32 / 2.);
            let shown = if frame < 248 { at.to == target } else { at.to.is_none() && at.k == 1. };
            assert!(shown, "frame {}: the target's shot until the reset, then home at once", frame as f32 / 2.);
        }
    }

    /// model piece is lost in is a close one by one Pokemon, not this one.
    #[test]
    fn the_home_view_holds_where_bone_club_stands_its_bone() {
        let bone = super::SINGLE_SPOTS[1] + Vec3::Y * 0.8 + super::facing(1) * Vec3::Z * 2.5;
        let wide = super::WIDE_SINGLE;
        let camera = Transform::from_translation(wide.eye()).looking_at(wide.look, Vec3::Y);
        let seen = camera.rotation.inverse() * (bone - wide.eye());
        let half = (wide.lens.to_radians() * 0.5).tan();
        assert!(seen.z < 0. && seen.y.abs() < half * -seen.z && seen.x.abs() < half * 16. / 9. * -seen.z, "{seen:?}");
    }
}

#[cfg(test)]
#[path = "battle_stage_field_hold_tests.rs"]
mod field_hold_tests;

#[cfg(test)]
mod arena_warm_list_tests {
    use super::*;

    #[test]
    fn the_cover_s_line_says_the_seconds_and_what_for() {
        let kinds: Vec<String> = ["the render pipelines", "letsgo/battle/btl_N_cave.glb#Scene0", "a battler's model"].iter().map(|l| held_for(l).to_string()).collect();
        assert_eq!(held_line(1.42, &kinds), "[battle] the cover held 1.4 s: render pipelines, files, a battler's model");
        assert_eq!(held_for("x.glb (not in the world yet)"), "scenes not in the world yet");
    }

    /// MEW's battle stood about five seconds behind the cover for its pipelines: whatever arena a place's battle stands in, each
    /// of its files is one the warm-up draws while RED walks.
    #[test]
    fn every_arena_of_a_place_is_in_the_warm_up_s_list() {
        let stages = read_stages(&serde_json::json!({ "btl_sky": { "path": "sky.glb" }, "btl_N_grass": { "path": "grass.glb", "far": "ring.glb" },
            "btl_N_cave": { "path": "cave.glb", "far": "wall.glb" }, "btl_N_indoorB": { "path": "room.glb" } }));
        for (kind, name, set) in [("MAP_TYPE_ROUTE", "btl_N_grass", FarSet::Outdoor), ("MAP_TYPE_UNDERGROUND", "btl_N_cave", FarSet::Cave), ("MAP_TYPE_INDOOR", "btl_N_indoorB", FarSet::Room)] {
            let mut map = firered_native_prototype::Map::empty("place", vec![".".into()], firered_native_prototype::Cell(0, 0));
            (map.map_type, map.indoor, map.heights) = (kind.into(), kind == "MAP_TYPE_INDOOR", vec![0.]);
            map.arenas = firered_native_prototype::Arenas { names: vec![String::new()], cells: vec![0], water: None, other: Some(name.into()) };
            let listed = place_scenes(&stages, "place", Some(&map), 0, false);
            let drawn: Vec<_> = stage_scenes(&stages, name, set).collect();
            assert!(!drawn.is_empty() && drawn.iter().all(|file| listed.contains(*file)), "{name}: {listed:?}");
        }
    }
}
