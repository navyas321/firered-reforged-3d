//! 0.11.0 "a look for every move" (design 0.11.0-a-look-for-every-move.md, step L1): the rows that say how every move looks.
//! `move-looks.json` (made by tools/gen_move_looks.py from each move's own data, checked in, never edited) holds ONE row per
//! shipped move (ML-3: recipe, type, size, start and end joints, hit frame, length), the recipes' parts (an effect is data:
//! the game draws any recipe from its parts) and the chain of joints a model is searched along (ML-8). The game reads it
//! compiled in, so a build always has every row. Nothing here draws; move_look.rs (the game's) does.
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

const FILE: &str = include_str!("../move-looks.json");
/// A look never runs longer than this (the hidden run "every move plays" fails a longer one).
pub const MAX_LOOK_SECS: f32 = 6.0;
/// What a move with no row (a bug, never a shipped move) takes: a short plain beat, so no battle waits on it.
pub const FALLBACK_SECS: f32 = 0.4;
/// An emitter never makes more particles than this (the generator caps the same).
pub const MAX_PARTICLES: u32 = 40;
/// Rows are in frames at 60 a second, FireRed's own.
const FRAMES_PER_SEC: f32 = 60.;

/// A piece of a look (step L3, the kit): a mesh part or an emitter of billboards. Data only: a row is a list
/// of these.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Piece {
    Mesh(Part),
    Emitter(Emitter),
}

/// Billboards born one after the other from `t0` to `t1` at a point that travels from `from` to `to`, each living `life` (a part
/// of the look), thrown at `speed` (heights a second) within `spread` degrees of its `aim`, pulled down by `gravity` (heights a
/// second squared, negative lifts), growing from `size[0]` to `size[1]` (fractions of the height of `ref`'s model) and fading from
/// `alpha[0]` to `alpha[1]`, coloured along the type's ramp, wearing a kit picture.
#[derive(Clone, Debug, Deserialize)]
pub struct Emitter {
    #[serde(rename = "from")]
    pub from: Place,
    pub to: Place,
    pub t0: f32,
    pub t1: f32,
    pub count: u32,
    pub life: f32,
    pub speed: f32,
    pub spread: f32,
    pub size: [f32; 2],
    pub alpha: [f32; 2],
    #[serde(rename = "ref")]
    pub on: Side,
    pub aim: Aim,
    pub gravity: f32,
    /// A kit picture's name, or "type": the type's own.
    pub picture: String,
    /// Frames of the picture's sheet (the frame follows the particle's age).
    pub frames: u32,
    /// The particles stay where the point was when they were born (a ribbon).
    pub trail: bool,
    pub white: f32,
    /// Its upward throw follows the row's direction (stat arrows that fall).
    pub rises: bool,
    /// The particles gather in to the point instead of leaving it (light drawn into a charging user).
    #[serde(default)]
    pub inward: bool,
    /// The particles are born over a circle this wide (heights) round the point (weather over the field).
    #[serde(default)]
    pub area: f32,
    /// How the emitter's point gets from `from` to `to` (a ribbon follows a thrown thing's arc).
    #[serde(default)]
    pub path: PathKind,
    #[serde(default)]
    pub bend: f32,
    /// The least a particle's width is on screen, as a part of the frame's height.
    #[serde(default = "floor_default")]
    pub min_screen: f32,
    /// The seam for step L7's particle library: an emitter marked dense is asked of `move_kit::dense_or_own`, which today always
    /// answers the kit's own emitter. `dense_kind` (fire, smoke, spray, sparks) and `blend` are what a library asks for; the rest of
    /// what it needs (a ramp over life, sizes, rate from count and life, speed, spread, gravity, a picture) is above.
    pub dense: bool,
    #[serde(default)]
    pub dense_kind: String,
    /// "add" (light) or "alpha" (smoke).
    #[serde(default = "add")]
    pub blend: String,
    /// The type's colour ramp (hot, the type's own, dark), written into the row by the generator.
    #[serde(default)]
    pub ramp: Option<[[u8; 3]; 3]>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Aim {
    /// Along the way from the start to the end.
    Path,
    Up,
    /// Every way.
    Out,
    /// Falling.
    Down,
}

/// One mesh part of a recipe: a shape that lives from `t0` to `t1` (parts of the look's length), moves from `from` to `to` (the
/// row's "start" and "end" places), and changes in size and opacity over that life.
#[derive(Clone, Debug, Deserialize)]
pub struct Part {
    pub shape: Shape,
    #[serde(rename = "from")]
    pub from: Place,
    pub to: Place,
    pub t0: f32,
    pub t1: f32,
    /// Its radius as a fraction of the height of the Pokemon `ref` names.
    pub r: f32,
    #[serde(rename = "ref")]
    pub on: Side,
    pub grow: [f32; 2],
    pub alpha: [f32; 2],
    /// Opacity rises and falls over the life instead of running from the first value to the second.
    #[serde(default)]
    pub pulse: bool,
    /// How far it rises over its life (a fraction of the height, times the row's direction).
    #[serde(default)]
    pub lift: f32,
    #[serde(default)]
    pub plane: Plane,
    /// Copies of it, each `lag` (a fraction of the look) after the one before, on a circle of radius `spread` (a fraction
    /// of the height) round the place.
    #[serde(default = "one")]
    pub count: u32,
    #[serde(default)]
    pub lag: f32,
    #[serde(default)]
    pub spread: f32,
    /// How much of the type's colour is washed to white (0 to 1).
    #[serde(default)]
    pub white: f32,
    /// A streak's length behind its head, as a part of its path (1 is all of it).
    #[serde(default)]
    pub tail: f32,
    /// A standing offset up (fraction of the height; negative down) and a turn (radians) for a slash.
    #[serde(default)]
    pub offy: f32,
    #[serde(default)]
    pub roll: f32,
    /// The least this piece's width is on screen, as a part of the frame's height (the readability rule: the generator's).
    #[serde(default = "floor_default")]
    pub min_screen: f32,
    /// THE BOLT RULE: a streak with a `jag` and a `count` over one is a jagged bolt: `count` straight segments between nodes that swing
    /// to one side and the other of its line by `jag` of its length.
    #[serde(default)]
    pub jag: f32,
    /// How it gets from `from` to `to`.
    #[serde(default)]
    pub path: PathKind,
    /// An arc's height or a homing swing's width, as a part of the distance.
    #[serde(default)]
    pub bend: f32,
    /// MO-11 (step O2): "add" (light, every type but two) or "dark" (DARK and GHOST: the part takes light away, drawn with alpha
    /// blend in the type's dark colour instead of adding light).
    #[serde(default = "add")]
    pub blend: String,
    /// A glow's own kit picture (a heart, a star ...) in place of the plain soft one; empty keeps "soft".
    #[serde(default)]
    pub picture: String,
    /// Turns the copies make round their circle over the look (a ring of stars that orbits: 1 is one full turn).
    #[serde(default)]
    pub spin: f32,
    /// A colour of its own (0 to 255) in place of the type's: the wave MUDDY WATER sweeps is the colour of mud (AnimTask_CreateSurfWave's argument),
    /// not the water type's.
    #[serde(default)]
    pub rgb: Option<[u8; 3]>,
}

impl Part {
    /// The picture a mesh wears: only a glow has one (its own, else the plain soft one).
    pub fn picture_name(&self) -> Option<&str> {
        (self.shape == Shape::Glow).then(|| if self.picture.is_empty() { "soft" } else { self.picture.as_str() })
    }
    /// Whether the part adds light (every blend but "dark").
    pub fn additive(&self) -> bool {
        self.blend != "dark"
    }
    /// The colour the part is drawn in, from the type's own colour `tint`: washed toward white by `white`, or, for a dark part,
    /// darkened to a third (it takes light away; no white).
    pub fn colour(&self, tint: [f32; 3]) -> [f32; 3] {
        let tint = self.rgb.map_or(tint, |c| [f32::from(c[0]) / 255., f32::from(c[1]) / 255., f32::from(c[2]) / 255.]);
        if self.additive() {
            let k = self.white.clamp(0., 1.);
            [tint[0] + (1. - tint[0]) * k, tint[1] + (1. - tint[1]) * k, tint[2] + (1. - tint[2]) * k]
        } else {
            [tint[0] * 0.3, tint[1] * 0.3, tint[2] * 0.3]
        }
    }
}

/// The projectile mover: straight, in an arc, or homing (a swing that closes on the joint, which is read every frame).
fn one() -> u32 {
    1
}
fn floor_default() -> f32 {
    0.015
}
fn add() -> String {
    "add".into()
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PathKind {
    #[default]
    Straight,
    Arc,
    Homing,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Sphere,
    Cone,
    Ring,
    Streak,
    Cylinder,
    /// A crescent that cuts across (a claw's mark).
    Slash,
    /// A soft round picture that faces the camera.
    Glow,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Start,
    End,
    /// Over the target: two of its heights above its place at the end.
    Over,
    /// Halfway between the start and the end.
    Mid,
}
/// Whose height a size is measured on.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    User,
    Target,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Plane {
    /// Flat on the ground.
    Ground,
    /// Facing the camera.
    #[default]
    Screen,
    /// Facing along the way from the start to the end.
    Path,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Recipe {
    pub parts: Vec<Piece>,
}

/// A type's material: a colour ramp (hot, the type's own, dark) and the kit picture its emitters wear.
#[derive(Clone, Debug, Deserialize)]
pub struct TypeMaterial {
    pub ramp: [[u8; 3]; 3],
    pub picture: String,
}

/// A move's row. `start` and `end` are "user.mouth", "target.center": whose model, which joint word of `Looks::joints`.
#[derive(Clone, Debug, Deserialize)]
pub struct Row {
    pub recipe: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub size: String,
    pub start: String,
    pub end: String,
    /// ML-15 (a): how the user's own body moves: "lunge" (crosses to the target and back), "step" (a step from its spot),
    /// "spot" (done from where it stands), "own" (FireRed's script moves the body itself: the screen tasks of step L4 play it).
    /// Other words are step L4's (leaving the field, recoil, self-destruct).
    pub body: String,
    /// ML-16: the rule key of the user's own attack motion (`Looks::motions` gives the names to ask the model for).
    pub motion: String,
    /// A priority move (QUICK ATTACK and its kind): its body moves fast.
    pub fast: bool,
    /// Frames (60 a second): the one the look reaches the target, and the look's whole length.
    pub hit: u32,
    pub length: u32,
    /// 1 for arrows that rise, -1 for those that fall.
    pub dir: i8,
    pub multi: bool,
    pub two_turn: bool,
    /// Cues of sounds (step L2 fills them; empty in L1).
    #[serde(default)]
    pub sound: Vec<serde_json::Value>,
    pub why: String,
    /// The row's parts: its recipe's, made for its size.
    pub parts: Vec<Piece>,
    /// The camera while the look plays: "user" keeps the view the attack had on that side, "both" holds the two Pokemon.
    pub view: String,
    /// How far the target is pushed back at the hit, as a part of its height (0 for a move that does no damage).
    pub push: f32,
    /// MO-14 to MO-17 (step O2): the step of strength 1 to 5 the row is dressed in (0: not a FireRed move's O1 row), the signature that
    /// no other move's look has (MO-4), what stays on the ground after it (`marks`, BS-7) and how big the target's answer is.
    /// The wind-up and aftermath are already in `hit` and `length`.
    #[serde(default)]
    pub step: u8,
    #[serde(default)]
    pub signature: String,
    #[serde(default)]
    pub marks: String,
    #[serde(default)]
    pub answer: String,
    /// Seconds the step's wind-up (before the hit) and aftermath (after the look's script) added: both are in `hit` and `length`, and
    /// BATTLE SCENES PLAIN takes them out again (MO-26).
    #[serde(default)]
    pub windup: f32,
    #[serde(default)]
    pub aftermath: f32,
    /// MO-8: how the target answers the hit (`answers::Answer::named`): pushed, lifted, spun, pressed, shaken, stiff or pulled.
    #[serde(default)]
    pub reaction: String,
    /// MO-6: for an added move, the FireRed move whose parts it started from (the sounds' own pairing).
    #[serde(default)]
    pub like: String,
    /// The game's own number of the move (a FireRed move's place in its table, an added move's national number): what Let's Go's files are
    /// numbered by (O4, `letsgo_dress`).
    #[serde(default)]
    pub num: u32,
    /// O4: effect models of Let's Go's drawn on this look (only a Row made by `letsgo_dress`: the file has none) and the places on the look
    /// where its timeline cuts the camera, as parts of the look.
    #[serde(default)]
    pub models: Vec<ModelPart>,
    #[serde(default)]
    pub cuts: Vec<f32>,
}

/// One of Let's Go's effect models (a .glb Setup made) on a look: it shows from `t0` to `t1` (parts of the look) moving from the place `from`
/// to `to`, `r` of the height of `on`'s Pokemon across.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ModelPart {
    /// Under the assets folder: `letsgo_effects/models/<name>.glb`.
    pub file: String,
    pub t0: f32,
    pub t1: f32,
    pub from: Place,
    pub to: Place,
    #[serde(rename = "ref")]
    pub on: Side,
    pub r: f32,
    /// A look in its own colour (a move of tools/move_borrow.json) gives it to its effect models too; any other look's models keep the
    /// colour Setup made them in.
    #[serde(default)]
    pub tint: Option<[f32; 3]>,
}

impl Row {
    /// The look's own colour, the one every mesh of it wears (a move of tools/move_borrow.json: its own, not its type's); None for a
    /// look in its type's colours.
    pub fn own_colour(&self) -> Option<[f32; 3]> {
        let mut own = self.parts.iter().filter_map(|p| match p {
            Piece::Mesh(m) => Some(m.rgb),
            Piece::Emitter(_) => None,
        });
        match own.next() {
            Some(Some(first)) if own.all(|c| c == Some(first)) => Some(first.map(|v| f32::from(v) / 255.)),
            _ => None,
        }
    }
}

/// The part of a row the charge turn replaces: a charge on the user, the user staying on its spot.
#[derive(Clone, Debug, Deserialize)]
pub struct ChargeTurn {
    pub recipe: String,
    pub body: String,
    pub start: String,
    pub end: String,
    pub hit: u32,
    pub length: u32,
    pub fast: bool,
    pub parts: Vec<Piece>,
    pub view: String,
    pub push: f32,
}

impl Row {
    pub fn length_secs(&self) -> f32 {
        self.length as f32 / FRAMES_PER_SEC
    }
    pub fn hit_secs(&self) -> f32 {
        self.hit as f32 / FRAMES_PER_SEC
    }
    /// The length under BATTLE SCENES PLAIN (MO-26): without the step's wind-up and aftermath, never under a quarter of a second.
    pub fn plain_length_secs(&self) -> f32 {
        (self.length_secs() - self.windup - self.aftermath).max(0.25).min(self.length_secs())
    }
    /// The hit under BATTLE SCENES PLAIN: the wind-up taken out.
    pub fn plain_hit_secs(&self) -> f32 {
        (self.hit_secs() - self.windup).clamp(0.05, self.plain_length_secs())
    }
    /// Where in the row (seconds) its effect first LEAVES the attacker: the first piece that starts at the user and goes
    /// somewhere else (a projectile, a beam, a wave). None for a row whose effect never leaves (a strike, a glow on the user).
    pub fn launch_secs(&self) -> Option<f32> {
        let t0 = self
            .parts
            .iter()
            .filter_map(|p| match p {
                Piece::Emitter(e) if e.from == Place::Start && e.to != Place::Start && !e.inward => Some(e.t0),
                Piece::Mesh(m) if m.from == Place::Start && m.to != Place::Start => Some(m.t0),
                _ => None,
            })
            .fold(f32::INFINITY, f32::min);
        t0.is_finite().then(|| t0 * self.length_secs())
    }
}

/// A joint of one of the two Pokemon: whose model, and the word the chain is looked up by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub user: bool,
    pub joint: String,
}
/// "user.mouth" -> (the user's, "mouth"); None for anything else.
pub fn anchor(text: &str) -> Option<Anchor> {
    let (who, joint) = text.split_once('.')?;
    let user = match who {
        "user" => true,
        "target" => false,
        _ => return None,
    };
    (!joint.is_empty()).then(|| Anchor { user, joint: joint.to_string() })
}

#[derive(Debug, Deserialize)]
pub struct Looks {
    pub sizes: HashMap<String, f32>,
    /// A joint word -> the node names of a model to try in order (ML-8's one chain, ending at the model's centre).
    pub joints: HashMap<String, Vec<String>>,
    /// A motion key -> the clip names to ask a model for in order; the last is today's clip of the move's class.
    pub motions: HashMap<String, Vec<String>>,
    /// What the first turn of a two-turn move shows (step L1, until L4 builds leaving the field): laid over the move's row.
    pub charge_turn: ChargeTurn,
    /// ML-10: the eighteen type materials, the ONE table.
    pub types: HashMap<String, TypeMaterial>,
    pub recipes: HashMap<String, Recipe>,
    pub moves: HashMap<String, Row>,
}

impl Looks {
    pub fn parse(text: &str) -> Result<Looks, String> {
        let looks: Looks = serde_json::from_str(text).map_err(|e| format!("move-looks.json: {e}"))?;
        looks.check()?;
        Ok(looks)
    }
    /// Every row names a recipe, a size and joints the file holds, and has a hit within its length, which is within the limit.
    pub fn check(&self) -> Result<(), String> {
        for (id, r) in &self.moves {
            if !self.recipes.contains_key(&r.recipe) {
                return Err(format!("{id}: no recipe {}", r.recipe));
            }
            if !self.sizes.contains_key(&r.size) {
                return Err(format!("{id}: no size {}", r.size));
            }
            check_pieces("the charge turn", &self.charge_turn.parts)?;
            if !self.recipes.contains_key(&self.charge_turn.recipe) || anchor(&self.charge_turn.start).is_none() || self.charge_turn.hit == 0 || self.charge_turn.hit > self.charge_turn.length {
                return Err("move-looks.json: the charge turn is not a recipe, a joint and a length".into());
            }
            if !self.motions.contains_key(&r.motion) {
                return Err(format!("{id}: no motion {}", r.motion));
            }
            for a in [&r.start, &r.end] {
                let ok = anchor(a).is_some_and(|a| self.joints.contains_key(&a.joint));
                if !ok {
                    return Err(format!("{id}: no joint {a}"));
                }
            }
            check_pieces(id, &r.parts)?;
            if r.hit == 0 || r.hit > r.length || r.length_secs() > MAX_LOOK_SECS {
                return Err(format!("{id}: hit {} length {}", r.hit, r.length));
            }
        }
        Ok(())
    }
    pub fn row(&self, move_id: &str) -> Option<&Row> {
        self.moves.get(move_id)
    }
    /// Every row as the game plays it: Let's Go's dress (O4) where a player has one, else the file's own.
    pub fn playing(&self) -> impl Iterator<Item = &Row> {
        let dress = dress();
        self.moves.iter().map(move |(id, r)| dress.and_then(|d| d.get(id)).unwrap_or(r))
    }
    /// The row a look plays: the move's own, or on the FIRST turn of a two-turn move (`charging`, which the engine's event
    /// says: its effect takes two turns and the user is not yet charged) a charge on the user.
    pub fn row_for(&self, move_id: &str, charging: bool) -> Option<Row> {
        if is_stat_look(move_id) {
            return self.stat_row(move_id);
        }
        if is_status_look(move_id) {
            return crate::status_looks::row(move_id);
        }
        if let Some(key) = move_id.strip_prefix(MEGA_SCENE) {
            return mega_scene(key);
        }
        let mut row = dress().and_then(|d| d.get(move_id)).or_else(|| self.moves.get(move_id))?.clone();
        if charging {
            let c = &self.charge_turn;
            (row.recipe, row.body, row.start, row.end, row.hit, row.length, row.fast, row.parts, row.view, row.push) = (c.recipe.clone(), c.body.clone(), c.start.clone(), c.end.clone(), c.hit, c.length, c.fast, c.parts.clone(), c.view.clone(), c.push);
        }
        Some(row)
    }
}

/// The seven stats a stage change names, in FireRed's order (STAT_ATK to STAT_EVASION), by the word their looks' ids carry.
pub const STAT_WORDS: [&str; 7] = ["ATK", "DEF", "SPD", "SPA", "SPE", "ACC", "EVA"];

/// The id of a stat stage change's look: `STAT_UP_ATK`, `STAT_DOWN2_SPD` (two stages), `STAT_UP_ALL` (several stats at once).
pub fn stat_look_id(down: bool, by_two: bool, stat: Option<usize>) -> String {
    format!("STAT_{}{}_{}", if down { "DOWN" } else { "UP" }, if by_two { "2" } else { "" }, stat.and_then(|s| STAT_WORDS.get(s)).copied().unwrap_or("ALL"))
}

/// Whether a look id is a status condition's or a trapped turn's (`B_ANIM_STATUS_BRN`, `B_ANIM_TURN_TRAP_BIND`: FireRed's own animation
/// names; it has no move: no attack clip, and its row is `status_looks`'s).
pub fn is_status_look(id: &str) -> bool {
    id.starts_with("B_ANIM_")
}

/// Whether a look id is a stat change's (it has no move: no attack clip, no row of the moves).
pub fn is_stat_look(id: &str) -> bool {
    id.starts_with("STAT_")
}

/// FireRed's colours of the stat change's stripes (graphics/battle_anims/masks/stat1.pal to stat8.pal): the field (palette entry 4),
/// the arrows' edge (entry 8) and their middle (entry 1), by the stat's number in `AnimTask_StatsChange` (`animStatId`: ATK 0, DEF 1,
/// ACC 2, SPEED 3, EVASION 4, SPATK 5, SPDEF 6, several 7). The colours are the stat's: a rise and a fall of one stat share them,
/// only the arrows' direction and the way the stripes run tell which it is.
pub const STAT_STRIPE_COLOURS: [[[u8; 3]; 3]; 8] = [
    [[255, 255, 57], [255, 8, 8], [255, 255, 255]],
    [[156, 255, 123], [0, 148, 0], [255, 255, 255]],
    [[205, 156, 246], [131, 57, 180], [255, 255, 255]],
    [[57, 255, 255], [65, 57, 205], [255, 255, 255]],
    [[106, 246, 197], [0, 148, 98], [255, 255, 255]],
    [[255, 189, 41], [255, 255, 255], [255, 8, 8]],
    [[115, 222, 90], [255, 255, 255], [0, 148, 0]],
    [[180, 180, 189], [98, 98, 106], [255, 255, 255]],
];

/// FireRed's `animStatId` of each of `STAT_WORDS` (ATK, DEF, SPD, SPA, SPE, ACC, EVA); the several-stats look is 7.
const STAT_ANIM_IDS: [usize; 7] = [0, 1, 3, 5, 6, 2, 4];

/// What the stripes of a stat change look show (FireRed's AnimTask_StatsChange, battle_anim_utility_funcs.c): the arrows' colours, whether
/// they point and run down (a fall) or up (a rise) and whether it is sharply (two stages: the stripes come in to 13/16 and stay 30
/// frames, else 10/16 and 20).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatStripe {
    pub colours: [[u8; 3]; 3],
    pub down: bool,
    pub sharply: bool,
}

/// The stripes of a stat look's id (`stat_look_id`); None for any other id.
pub fn stat_stripe_of(id: &str) -> Option<StatStripe> {
    let rest = id.strip_prefix("STAT_")?;
    let (way, stat) = rest.split_once('_')?;
    let (down, sharply) = match way {
        "UP" => (false, false),
        "UP2" => (false, true),
        "DOWN" => (true, false),
        "DOWN2" => (true, true),
        _ => return None,
    };
    let anim = match STAT_WORDS.iter().position(|w| *w == stat) {
        Some(i) => STAT_ANIM_IDS[i],
        None if stat == "ALL" => 7,
        None => return None,
    };
    Some(StatStripe { colours: STAT_STRIPE_COLOURS[anim], down, sharply })
}

/// How strongly the stripes show at game frame `f` of the look, as FireRed's StatsChangeAnimation_Step3 blends them (the blend's own
/// number out of 16 grows one every two frames to 10 (13 sharply), holds 20 (30) frames, and goes down again at the same pace),
/// and how far the stripes have scrolled by then in FireRed's pixels (3 a frame, up or down).
pub fn stat_stripe_at(s: &StatStripe, f: f32) -> (f32, f32) {
    let peak = if s.sharply { 13. } else { 10. };
    let hold = if s.sharply { 30. } else { 20. };
    let rise = 2. * peak;
    let blend = if f < rise {
        (f / 2.).floor()
    } else if f < rise + hold {
        peak
    } else {
        (peak - ((f - rise - hold) / 2.).floor()).max(0.)
    };
    (blend / 16., if s.down { -3. } else { 3. } * f)
}

/// The length in frames of a stat look: the stripes come in, hold and go out (FireRed's 60, sharply 82).
pub fn stat_look_frames(sharply: bool) -> u32 {
    if sharply { 82 } else { 60 }
}

impl Looks {
    /// The row of a stat change's look (`stat_look_id`): it has no parts of the kit; the stripes over the Pokemon are the stage's
    /// (`stat_stripe_of`). Built on the row of a stat-raising move for its place in the kit.
    pub fn stat_row(&self, id: &str) -> Option<Row> {
        let st = stat_stripe_of(id)?;
        let mut row = self.moves.get("MOVE_SWORDS_DANCE")?.clone();
        row.recipe = "stat_change".into();
        row.kind = "NORMAL".into();
        row.size = if st.sharply { "medium".into() } else { "small".into() };
        row.start = "user.feet".into();
        row.end = "user.over".into();
        row.body = "spot".into();
        row.motion = "plain".into();
        (row.fast, row.hit, row.length, row.dir, row.multi, row.two_turn) = (false, 30, stat_look_frames(st.sharply), if st.down { -1 } else { 1 }, false, false);
        row.sound = Vec::new();
        row.why = "a stat stage changed".into();
        row.view = "user".into();
        row.push = 0.;
        row.parts = Vec::new();
        Some(row)
    }
}

/// Every stat change look's row (for the kit's warm-up: the materials it will ask for are made before the look plays).
pub fn stat_rows() -> Vec<Row> {
    let looks = looks();
    let mut rows = Vec::new();
    for down in [false, true] {
        for by_two in [false, true] {
            for stat in (0..STAT_WORDS.len()).map(Some).chain([None]) {
                rows.extend(looks.stat_row(&stat_look_id(down, by_two, stat)));
            }
        }
    }
    rows
}

/// The id the director gives the look of a Mega Evolution (MG-10): this and the form's key (`MEGA:charizard_mega_x`). Its row is
/// not a move's: `mega_scene` makes it from the pieces below, in the same parts as every move's, so the one stage draws it.
pub const MEGA_SCENE: &str = "MEGA:";

/// The pieces of the Mega Evolution scene, in the row's own parts (a piece's times are parts of the 300 frames at 60 a second,
/// 5 seconds, and the form's model is put on at frame 150, the row's `hit`). The order of what happens is Let's Go's own
/// timeline for its Mega Evolution (em000_0.bseq, read by tools/letsgo/lg_timeline.py: a storm and fire round the Pokemon, a
/// start and energy at the user, the ball of light appearing, the ball's break model, the shine and the burst, then the Mega
/// mark and its aura), its pieces here are the kit's, as Let's Go's particle files are not drawn by this game: the stones
/// glow (frames 0 to 100), light gathers (30 to 150), the sphere of light closes round the Pokemon (36 to 162, the model
/// changes inside it at 150), the sphere breaks with a flash, rings and a burst (150 to 246), a shine rises, and the mark
/// shines over its head (204 to 300).
const MEGA_SCENE_PARTS: &str = r#"[
 {"kind":"mesh","shape":"glow","from":"start","to":"start","t0":0.0,"t1":0.34,"r":0.2,"ref":"user","grow":[0.8,1.4],"alpha":[0.95,0.95],"pulse":true,"white":0.7},
 {"kind":"emitter","from":"end","to":"start","t0":0.0,"t1":0.22,"count":16,"life":0.14,"speed":0.3,"spread":10,"size":[0.08,0.02],"alpha":[1,0.4],"ref":"user","aim":"path","gravity":0,"picture":"spark","frames":1,"trail":false,"white":0.7,"rises":false,"dense":false,"blend":"add","ramp":[[255,255,255],[255,238,190],[170,130,255]]},
 {"kind":"emitter","from":"start","to":"start","t0":0.1,"t1":0.5,"count":28,"life":0.22,"speed":0.5,"spread":60,"size":[0.05,0.012],"alpha":[0.9,0],"ref":"user","aim":"up","gravity":-0.15,"picture":"spark","frames":1,"trail":false,"white":0.6,"rises":false,"dense":false,"blend":"add","ramp":[[255,255,255],[255,238,190],[170,130,255]]},
 {"kind":"mesh","shape":"sphere","from":"start","to":"start","t0":0.12,"t1":0.54,"r":0.62,"ref":"user","grow":[0.25,1.0],"alpha":[0.1,0.95],"white":0.9},
 {"kind":"mesh","shape":"glow","from":"start","to":"start","t0":0.12,"t1":0.54,"r":0.8,"ref":"user","grow":[0.5,1.3],"alpha":[0.0,0.9],"white":1.0},
 {"kind":"mesh","shape":"ring","from":"start","to":"start","t0":0.14,"t1":0.5,"r":0.55,"ref":"user","grow":[1.3,0.7],"alpha":[0.0,0.8],"pulse":true,"plane":"ground","count":3,"lag":0.1,"white":0.9},
 {"kind":"mesh","shape":"glow","from":"start","to":"start","t0":0.5,"t1":0.68,"r":1.0,"ref":"user","grow":[0.7,1.9],"alpha":[1.0,0.0],"white":1.0},
 {"kind":"mesh","shape":"sphere","from":"start","to":"start","t0":0.54,"t1":0.68,"r":0.62,"ref":"user","grow":[1.0,1.8],"alpha":[0.9,0.0],"white":0.9},
 {"kind":"mesh","shape":"ring","from":"start","to":"start","t0":0.5,"t1":0.82,"r":0.5,"ref":"user","grow":[0.6,2.6],"alpha":[1.0,0.0],"plane":"screen","count":2,"lag":0.07,"white":0.9},
 {"kind":"emitter","from":"start","to":"start","t0":0.5,"t1":0.56,"count":36,"life":0.32,"speed":1.5,"spread":180,"size":[0.1,0.02],"alpha":[1,0],"ref":"user","aim":"out","gravity":0.5,"picture":"shard","frames":1,"trail":false,"white":0.6,"rises":false,"dense":false,"blend":"add","ramp":[[255,255,255],[255,238,190],[170,130,255]]},
 {"kind":"emitter","from":"start","to":"start","t0":0.54,"t1":0.95,"count":30,"life":0.3,"speed":0.35,"spread":70,"size":[0.09,0.015],"alpha":[1,0],"ref":"user","aim":"up","gravity":-0.2,"picture":"spark","frames":1,"trail":false,"white":0.8,"rises":false,"dense":false,"blend":"add","ramp":[[255,255,255],[255,238,190],[170,130,255]]},
 {"kind":"mesh","shape":"ring","from":"end","to":"end","t0":0.68,"t1":1.0,"r":0.24,"ref":"user","grow":[0.4,1.0],"alpha":[1.0,1.0],"pulse":true,"plane":"screen","white":0.8},
 {"kind":"mesh","shape":"glow","from":"end","to":"end","t0":0.68,"t1":1.0,"r":0.3,"ref":"user","grow":[0.6,1.1],"alpha":[0.8,0.8],"pulse":true,"white":0.9}
]"#;

/// A type's name from FireRed's own number for it (the order of the battle's type table, 9 the unnamed ???).
pub fn type_name_of(number: u8) -> &'static str {
    const NAMES: [&str; 18] = [
        "NORMAL", "FIGHTING", "FLYING", "POISON", "GROUND", "ROCK", "BUG", "GHOST", "STEEL", "???", "FIRE", "WATER", "GRASS", "ELECTRIC",
        "PSYCHIC", "ICE", "DRAGON", "DARK",
    ];
    NAMES.get(usize::from(number)).copied().unwrap_or("NORMAL")
}

/// The row of the Mega Evolution scene of the form `key` (MG-10): the pieces above, light in the colour of the form's first type,
/// on the Pokemon's centre and over its head, the Pokemon staying on its spot. Its `hit` is the moment the model changes. None
/// for a key that is no form.
pub fn mega_scene(key: &str) -> Option<Row> {
    static ROW: OnceLock<Row> = OnceLock::new();
    let form = crate::mega::form_named(key)?;
    let mut row = ROW
        .get_or_init(|| {
            serde_json::from_value(serde_json::json!({
                "recipe": "aura", "type": "NORMAL", "size": "medium", "start": "user.center", "end": "user.over", "body": "spot",
                "motion": "bite", "fast": false, "hit": 150, "length": 300, "dir": 1, "multi": false, "two_turn": false,
                "why": "the Mega Evolution scene (MG-10)", "parts": [], "view": "user", "push": 0.0,
            }))
            .map(|r: Row| Row { parts: mega_scene_parts().to_vec(), ..r })
            .expect("the Mega Evolution scene's row")
        })
        .clone();
    row.kind = type_name_of(form.types[0]).to_string();
    Some(row)
}

/// The scene's pieces, read once (the same for every form: only the light's colour differs by the row's type).
pub fn mega_scene_parts() -> &'static [Piece] {
    static PARTS: OnceLock<Vec<Piece>> = OnceLock::new();
    PARTS.get_or_init(|| {
        let parts: Vec<Piece> = serde_json::from_str(MEGA_SCENE_PARTS).expect("the Mega Evolution scene's pieces");
        check_pieces("the Mega Evolution scene", &parts).expect("the Mega Evolution scene's pieces are in time");
        parts
    })
}

/// Every piece's times are inside the look, in order, and an emitter makes a sensible number of particles.
pub(crate) fn check_pieces(id: &str, parts: &[Piece]) -> Result<(), String> {
    for p in parts {
        let (t0, t1, what) = match p {
            Piece::Mesh(m) => {
                if m.blend != "add" && m.blend != "dark" {
                    return Err(format!("{id}: a mesh with blend {}", m.blend));
                }
                (m.t0, m.t1, "mesh")
            }
            Piece::Emitter(e) => {
                if e.count == 0 || e.count > MAX_PARTICLES || e.life <= 0. || e.frames == 0 {
                    return Err(format!("{id}: an emitter of {} particles, life {}, {} frames", e.count, e.life, e.frames));
                }
                (e.t0, e.t1, "emitter")
            }
        };
        if !(0. ..=1.).contains(&t0) || !(0. ..=1.).contains(&t1) || t1 < t0 {
            return Err(format!("{id}: a {what} lives from {t0} to {t1}"));
        }
    }
    Ok(())
}

/// The checked-in rows, read once.
/// The rows Let's Go's files dress (O4, made once at the game's start by `letsgo_dress`, from the player's own files; none without them).
static DRESS: OnceLock<HashMap<String, Row>> = OnceLock::new();

/// Sets the dressed rows (once; a second call is ignored).
pub fn install_dress(rows: HashMap<String, Row>) {
    let _ = DRESS.set(rows);
}

/// The dressed rows, if any were installed.
pub fn dress() -> Option<&'static HashMap<String, Row>> {
    DRESS.get().filter(|d| !d.is_empty())
}

pub fn looks() -> &'static Looks {
    static LOOKS: OnceLock<Looks> = OnceLock::new();
    LOOKS.get_or_init(|| Looks::parse(FILE).expect("move-looks.json (made by tools/gen_move_looks.py)"))
}

/// The names every model has had since the first made models: the move's class clips. A motion's chain ends in one of them.
pub const GENERIC_CLIPS: [&str; 2] = ["Attack", "Special"];

/// ML-16: the clip a model plays for a move's OWN motion: the first named motion of the key's chain (not the generic class
/// clips) that the model `has`; None when it has none, and the game then plays its class's clip, exactly as before the motions.
pub fn motion_clip<'a>(row: &'a Row, has: &dyn Fn(&str) -> bool) -> Option<&'a str> {
    looks().motions.get(&row.motion)?.iter().map(String::as_str).filter(|n| !GENERIC_CLIPS.contains(n)).find(|n| has(n))
}

/// A move's look length in seconds at 1x: its row's; a move with no row takes a short plain beat.
pub fn length_secs(move_id: &str, charging: bool) -> f32 {
    looks().row_for(move_id, charging).map_or(FALLBACK_SECS, |r| r.length_secs())
}

/// ML-10: a type's colour ramp (sRGB 0 to 1: hot, the type's own, dark) from the ONE table of the eighteen (move-looks.json's
/// `types`). A type with no entry (`???`) is plain white all through.
pub fn type_ramp(kind: &str) -> [[f32; 3]; 3] {
    let to = |c: [u8; 3]| [f32::from(c[0]) / 255., f32::from(c[1]) / 255., f32::from(c[2]) / 255.];
    looks().types.get(&kind.to_ascii_uppercase()).map_or([[1.; 3]; 3], |m| [to(m.ramp[0]), to(m.ramp[1]), to(m.ramp[2])])
}
/// The type's own colour.
pub fn type_colour(kind: &str) -> [f32; 3] {
    type_ramp(kind)[1]
}
/// The kit picture the type's emitters wear.
pub fn type_picture(kind: &str) -> &str {
    looks().types.get(&kind.to_ascii_uppercase()).map_or("soft", |m| m.picture.as_str())
}
/// The eighteen types the colour table holds.
pub const TYPES: [&str; 18] = [
    "NORMAL", "FIGHTING", "FLYING", "POISON", "GROUND", "ROCK", "BUG", "GHOST", "STEEL", "FIRE", "WATER", "GRASS", "ELECTRIC",
    "PSYCHIC", "ICE", "DRAGON", "DARK", "FAIRY",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The file the game ships loads, and holds a row for every move the game ships (FireRed's 354 and the 202 added), each
    /// of a type with a colour; the numbers are the game's own table's, not the file's.
    #[test]
    fn every_shipped_move_has_a_row_that_loads() {
        let looks = looks();
        let table = crate::battle::modern_table();
        let mut shipped: Vec<String> = table["moves"].as_object().unwrap().keys().cloned().collect();
        shipped.extend(table["added_moves"].as_object().unwrap().keys().cloned());
        assert_eq!(shipped.len(), 556);
        let missing: Vec<&String> = shipped.iter().filter(|m| looks.row(m).is_none()).collect();
        assert!(missing.is_empty(), "no row: {missing:?}");
        assert_eq!(looks.moves.len(), shipped.len(), "a row for a move the game does not ship");
        for id in &shipped {
            let r = looks.row(id).unwrap();
            assert!(TYPES.contains(&r.kind.as_str()), "{id}: type {}", r.kind);
            let want = table["moves"].get(id).or_else(|| table["added_moves"].get(id)).unwrap()["type_name"].as_str().unwrap();
            assert_eq!(r.kind, want, "{id}: the row's type is the move's");
        }
    }

    /// The type table holds all eighteen, each with a ramp and a picture the kit has; every row has parts that are in time.
    #[test]
    fn the_eighteen_type_materials_and_every_row_s_parts() {
        let looks = looks();
        for t in TYPES {
            let m = looks.types.get(t).unwrap_or_else(|| panic!("{t}"));
            assert!(m.ramp[0].iter().map(|c| u32::from(*c)).sum::<u32>() >= m.ramp[2].iter().map(|c| u32::from(*c)).sum::<u32>(), "{t}: hot first, dark last");
            assert!(["soft", "spark", "ring", "puff", "streak", "drop", "shard", "leaf"].contains(&m.picture.as_str()), "{t}");
        }
        assert_eq!(looks.types.len(), 18);
        // (A FireRed move whose script draws no picture has no parts but the wave its task sweeps: MO-1, move-o1.json `screen`.)
        let o1: serde_json::Value = serde_json::from_str(include_str!("../move-o1.json")).unwrap();
        let big: serde_json::Value = serde_json::from_str(include_str!("../move-big.json")).unwrap();
        for (id, row) in &looks.moves {
            let bare = o1["moves"][id.as_str()]["screen"].as_bool() == Some(true) && big["moves"].get(id.as_str()).is_none() && o1["moves"][id.as_str().to_owned()]["like"].is_null();
            assert!(!row.parts.is_empty() || bare, "{id}");
        }
        // Three steps of strength make three different looks: the stronger, the larger its biggest part (and the strongest the most particles), and
        // its step is the one its power gives (MO-14 to MO-17).
        let rows = ["MOVE_TACKLE", "MOVE_BODY_SLAM", "MOVE_DOUBLE_EDGE"].map(|m| looks.row(m).unwrap());
        assert_eq!(rows.map(|r| r.size.as_str()), ["small", "medium", "large"]);
        assert_eq!(rows.map(|r| r.step), [1, 3, 5]);
        let radius = |r: &Row| r.parts.iter().filter_map(|p| if let Piece::Mesh(m) = p { Some(m.r) } else { None }).fold(0., f32::max);
        assert!(radius(rows[0]) < radius(rows[1]) && radius(rows[1]) < radius(rows[2]));
        // The strongest has the most parts (MO-15: a step adds a core, a trail, debris...). Particle totals are not ordered by step: MO-5 may
        // give a weaker look more particles to tell it from its family (TACKLE from RETURN, both a splat of NORMAL step 1).
        assert!(rows[0].parts.len() < rows[1].parts.len() && rows[1].parts.len() < rows[2].parts.len(), "the stronger, the more parts");
    }

    /// A model with only today's clips plays them for every move; one with a named motion plays that one.
    #[test]
    fn a_named_motion_is_found_and_today_s_clip_is_the_last_resort() {
        let bite = looks().row("MOVE_BITE").unwrap();
        assert_eq!(bite.motion, "bite");
        assert_eq!(motion_clip(bite, &|n| n == "Attack"), None);
        assert_eq!(motion_clip(bite, &|n| n == "Attack" || n == "Attack_bite"), Some("Attack_bite"));
        assert_eq!(motion_clip(bite, &|_| false), None);
        // With today's models (they have the two class clips and no other) EVERY move resolves to no named motion: it plays the
        // class clip it plays today.
        for (id, row) in &looks().moves {
            assert_eq!(motion_clip(row, &|n| GENERIC_CLIPS.contains(&n)), None, "{id}");
        }
    }

    /// O3 (MO-6, MO-7, MO-8): every one of the 556 moves has a way its target answers (one of the seven), the added ones say which move they
    /// started from, and the striking parts each have their clip names.
    #[test]
    fn every_move_has_an_answer_and_the_added_ones_a_pair() {
        use crate::answers::Answer;
        let looks = looks();
        assert_eq!(looks.moves.len(), 556);
        let mut seen = std::collections::HashSet::new();
        for (id, row) in &looks.moves {
            assert!(Answer::ALL.iter().any(|a| a.word() == row.reaction), "{id}: {:?} is not one of the seven answers", row.reaction);
            seen.insert(row.reaction.as_str());
            if !row.like.is_empty() {
                assert!(looks.moves.get(&row.like).is_some_and(|l| l.like.is_empty()), "{id} is paired with {}, which is no FireRed move", row.like);
            }
        }
        assert_eq!(seen.len(), 7, "all seven answers are used");
        assert_eq!(looks.moves.values().filter(|r| !r.like.is_empty()).count(), 202);
        assert_eq!(looks.row("MOVE_IRON_TAIL").unwrap().motion, "tail");
        assert_eq!(looks.row("MOVE_WING_ATTACK").unwrap().motion, "wing");
        assert_eq!(motion_clip(looks.row("MOVE_WING_ATTACK").unwrap(), &|n| n == "Attack_wing"), Some("Attack_wing"));
    }

    /// The first turn of a two-turn move is a charge on the user; the second turn, and every other move, plays its own row.
    #[test]
    fn the_charge_turn_replaces_the_row_only_when_charging() {
        let fly = looks().row("MOVE_FLY").unwrap();
        assert!(fly.two_turn);
        let (first, second) = (looks().row_for("MOVE_FLY", true).unwrap(), looks().row_for("MOVE_FLY", false).unwrap());
        assert_eq!((first.recipe.as_str(), first.body.as_str(), first.start.as_str()), ("charge", "spot", "user.center"));
        assert_eq!((second.recipe.as_str(), second.body.as_str()), (fly.recipe.as_str(), fly.body.as_str()));
        assert_eq!(second.length, fly.length);
        assert!(looks().row_for("MOVE_NOT_A_MOVE", true).is_none());
    }

    /// MG-10: the Mega Evolution scene has a row for each of the 15 forms, in the colour of the form's first type, the model
    /// changing inside the sphere (after it has closed, before it breaks) and the scene inside the six seconds a look may last;
    /// the row's joints are the file's; a key that is no form has none; and a move's id is never taken for a scene's.
    #[test]
    fn every_mega_form_has_a_scene_that_changes_the_model_inside_the_sphere() {
        let looks = looks();
        for f in crate::mega::forms() {
            let id = format!("{MEGA_SCENE}{}", f.key);
            let row = looks.row_for(&id, false).unwrap_or_else(|| panic!("{id}"));
            assert_eq!(row.kind, type_name_of(f.types[0]), "{id}");
            assert!(TYPES.contains(&row.kind.as_str()), "{id}: {}", row.kind);
            assert!(row.length_secs() <= MAX_LOOK_SECS && row.hit < row.length, "{id}");
            // The sphere (the first sphere piece) closes before the model changes and breaks after it.
            let spheres: Vec<&Part> = row.parts.iter().filter_map(|p| if let Piece::Mesh(m) = p { Some(m).filter(|m| m.shape == Shape::Sphere) } else { None }).collect();
            let at = row.hit as f32 / row.length as f32;
            assert!(spheres[0].t1 > at && spheres[0].t0 < at && spheres[1].t0 >= at, "{id}: the model changes while the sphere is whole");
            for a in [&row.start, &row.end] {
                assert!(anchor(a).is_some_and(|a| looks.joints.contains_key(&a.joint)), "{id}: {a}");
            }
            check_pieces(&id, &row.parts).unwrap();
            assert_eq!(length_secs(&id, false), row.length_secs());
        }
        assert!(looks.row_for("MEGA:pikachu", false).is_none() && looks.row_for("MOVE_TACKLE", false).is_some());
        assert!(looks.row("MEGA:charizard_mega_x").is_none(), "a scene is no move's row");
    }

    /// A row that points at nothing the file holds is refused with its move named, never played.
    #[test]
    fn a_bad_row_is_refused_by_name() {
        let mut v: serde_json::Value = serde_json::from_str(FILE).unwrap();
        v["moves"]["MOVE_TACKLE"]["start"] = "user.nowhere".into();
        let e = Looks::parse(&v.to_string()).unwrap_err();
        assert!(e.contains("MOVE_TACKLE") && e.contains("user.nowhere"), "{e}");
        let mut v: serde_json::Value = serde_json::from_str(FILE).unwrap();
        v["moves"]["MOVE_TACKLE"]["length"] = 400_000.into();
        assert!(Looks::parse(&v.to_string()).is_err());
        assert_eq!(anchor("target.center"), Some(Anchor { user: false, joint: "center".into() }));
        assert_eq!(anchor("them.center"), None);
    }

    /// D-1170: CURSE, EXTRASENSORY, IRON DEFENSE and MAGNITUDE (FireRed scripts that play screen tasks only) drew nothing in the battle-looks
    /// smoke of the installed 1.0.0 candidate: each now has pieces of its own (tools/build_move_parts.py OWN_FORMS), and each piece is in time.
    #[test]
    fn curse_extrasensory_iron_defense_and_magnitude_have_a_look_that_draws() {
        let looks = looks();
        for id in ["MOVE_CURSE", "MOVE_EXTRASENSORY", "MOVE_IRON_DEFENSE", "MOVE_MAGNITUDE"] {
            let row = looks.row(id).unwrap();
            assert!(row.parts.len() >= 3, "{id}: {} parts", row.parts.len());
            check_pieces(id, &row.parts).unwrap();
        }
    }

    /// The 1.0.0 candidate 3's full battle-looks smoke (536 moves) saw CONFUSION, FAKE OUT, FLASH, GROWTH, HARDEN, HAZE and PSYCHIC draw nothing: MO-1
    /// had left every FireRed move that plays screen tasks only without a piece, and the smoke counts pieces. The census over the WHOLE table, so no
    /// move hides: every row of the file (the look a move plays without a Let's Go timeline over it) makes at least one piece, and every one of the
    /// seven has forms of the kit of its own (tools/build_move_parts.py OWN_FORMS). A unit test cannot see Let's Go's timelines (the player's dress,
    /// built from the owner's files): the smoke of the installed game is what checks those.
    #[test]
    fn every_move_plays_at_least_one_piece() {
        let looks = looks();
        let bare: Vec<&str> = looks.moves.iter().filter(|(_, r)| r.parts.is_empty()).map(|(id, _)| id.as_str()).collect();
        assert!(bare.is_empty(), "moves whose look draws nothing: {bare:?}");
        let bare: Vec<usize> = looks.playing().enumerate().filter(|(_, r)| r.parts.is_empty()).map(|(i, _)| i).collect();
        assert!(bare.is_empty(), "rows as played that draw nothing: {bare:?}");
        for id in ["MOVE_CONFUSION", "MOVE_FAKE_OUT", "MOVE_FLASH", "MOVE_GROWTH", "MOVE_HARDEN", "MOVE_HAZE", "MOVE_PSYCHIC"] {
            let row = looks.row(id).unwrap();
            assert!(row.parts.len() >= 2, "{id}: {} parts", row.parts.len());
            check_pieces(id, &row.parts).unwrap();
        }
    }

    /// BUG-6f193802: SURF and MUDDY WATER play the wave their task sweeps; MUDDY WATER's wave is mud-coloured and SURF's the type's own.
    #[test]
    fn a_swept_wave_is_the_types_own_but_mud() {
        let looks = looks();
        let colour = |id: &str| looks.row(id).unwrap().parts.iter().map(|p| match p {
            Piece::Mesh(m) => m.rgb,
            Piece::Emitter(_) => None,
        }).collect::<Vec<_>>();
        assert_eq!(colour("MOVE_SURF"), vec![None, None]);
        assert_eq!(colour("MOVE_MUDDY_WATER"), vec![Some([226, 190, 96]); 2]);
        let water = [0.25, 0.5, 1.];
        let mud = looks.row("MOVE_MUDDY_WATER").unwrap().parts.iter().find_map(|p| if let Piece::Mesh(m) = p { Some(m.colour(water)) } else { None }).unwrap();
        let sea = looks.row("MOVE_SURF").unwrap().parts.iter().find_map(|p| if let Piece::Mesh(m) = p { Some(m.colour(water)) } else { None }).unwrap();
        assert!(mud[2] < sea[2] && mud[0] > sea[0], "the mud wave is yellow-brown, the sea's is blue: {mud:?} {sea:?}");
    }

    /// The census of the 536 moves' looks (reports/critical-missing-0173.md item 10), from the files the game ships: a move has its OWN
    /// look when it is a signature move of move-big.json, or when no other move has exactly its look: its forms (move-o1.json `forms`)
    /// where they are more than the plain hit, its forms and its steps (move-o1.json `steps`: the lunges, dips, fades and turns its script
    /// runs, read by tools/gen_move_o1.py) where its only form is `splat`, the plain hit, or `glow`, the stand-in a script that draws no
    /// picture of ours gets. A move another has the same look as SHARES a family look; a plain-hit move whose script runs no step of the
    /// bodies and move-big has no look for falls to the GENERIC hit. The lists are exact: a move that changes class (gains a look, loses
    /// one, or moves between own and family) fails the test until the lists here are changed with it.
    #[test]
    fn the_census_of_move_looks_is_exact() {
        use std::collections::HashMap;
        let o1: serde_json::Value = serde_json::from_str(include_str!("../move-o1.json")).unwrap();
        let big: serde_json::Value = serde_json::from_str(include_str!("../move-big.json")).unwrap();
        let moves = o1["moves"].as_object().unwrap();
        assert_eq!(moves.len(), 556);
        let words = |v: &serde_json::Value| -> Vec<String> { v.as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect() };
        let look = |m: &serde_json::Value| -> (Vec<String>, Vec<String>) { (words(&m["forms"]), words(&m["steps"])) };
        let (mut by_forms, mut by_look): (HashMap<Vec<String>, usize>, HashMap<(Vec<String>, Vec<String>), usize>) = (HashMap::new(), HashMap::new());
        for m in moves.values() {
            *by_forms.entry(words(&m["forms"])).or_default() += 1;
            *by_look.entry(look(m)).or_default() += 1;
        }
        let (mut own, mut family, mut generic) = (Vec::new(), Vec::new(), Vec::new());
        for (id, m) in moves {
            let name = id.strip_prefix("MOVE_").unwrap().to_string();
            let (forms, steps) = look(m);
            if big["moves"].get(id).is_some() {
                own.push(name);
            } else if forms == ["splat"] || forms == ["glow"] {
                // a move whose script draws no picture and plays screen tasks only (FLASH, HAZE, HARDEN, SURF's wave) is not a plain hit:
                // the screen task (data/move-screen-tasks.json) is its animation
                if steps.is_empty() && m["screen"].as_bool() != Some(true) {
                    generic.push(name);
                } else if by_look[&(forms, steps)] == 1 {
                    own.push(name);
                } else {
                    family.push(name);
                }
            } else if by_forms[&forms] == 1 {
                own.push(name);
            } else {
                family.push(name);
            }
        }
        generic.sort();
        own.sort();
        family.sort();
        println!("moves: {} own, {} family, {} generic hit: {generic:?}", own.len(), family.len(), generic.len());
        println!("own: {own:?}");
        println!("family: {family:?}");
        // Today's census (#698: FireRed's own animation scripts decide, no hand table gives a move a form). The generic hit is POUND, DOUBLE SLAP
        // (FireRed's scripts for them draw only the hit splat) and MIRROR MOVE (FireRed runs POUND's script for it); PURSUIT, DEFOG and DOUBLE HIT
        // have a look of their own since D-1164 (tools/build_move_parts.py OWN_FORMS), and so do CURSE, EXTRASENSORY, IRON DEFENSE and MAGNITUDE since D-1170 (PSYSHOCK follows them out of a shared look), and CONFUSION, FAKE OUT, FLASH, GROWTH, HARDEN, HAZE and PSYCHIC since the seven-move fix (FAKE OUT shares a look). Every other move draws a picture of its own
        // kind or plays a screen task, never the `glow` stand-in. Every move not in these two lists shares a family look.
        // BUG-08145ec0 (generic-move-looks): POUND, DOUBLE SLAP, MIRROR MOVE and POWER TRIP take a look by their type and category (tools/build_move_parts.py OWN_FORMS):
        // POUND shares the fist look of ten moves (family); the other three are their own.
        let generic_today: [&str; 0] = [];
        let own_today = [
            "ACID_ARMOR", "AEROBLAST", "ASSIST", "AXE_KICK", "BELCH", "BIND", "BLAST_BURN", "BLIZZARD", "BOOMBURST", "BOUNCE", "BRAVE_BIRD",
            "BURN_UP", "CIRCLE_THROW", "CLOSE_COMBAT", "CONFUSION", "CRABHAMMER", "CROSS_CHOP", "CURSE", "DEFOG", "DIG", "DIVE", "DOOM_DESIRE",
            "DOUBLE_EDGE", "DOUBLE_HIT", "DOUBLE_SLAP", "DRACO_METEOR", "DRAGON_ASCENT", "DRAGON_RUSH", "DREAM_EATER", "DYNAMIC_PUNCH", "EARTHQUAKE",
            "EGG_BOMB", "ERUPTION", "EXPLOSION", "EXTRASENSORY", "FAKE_OUT", "FEATHER_DANCE", "FIRE_BLAST", "FIRE_PUNCH", "FISSURE", "FLAIL",
            "FLARE_BLITZ", "FLASH", "FLY", "FOCUS_BLAST", "FOCUS_PUNCH", "FOLLOW_ME", "FRENZY_PLANT", "FUTURE_SIGHT", "GIGA_IMPACT", "GROWTH",
            "GUILLOTINE", "GUNK_SHOT", "HAMMER_ARM", "HARDEN", "HAZE", "HEADLONG_RUSH", "HEAD_SMASH", "HEAL_BELL", "HI_JUMP_KICK", "HORN_DRILL",
            "HURRICANE", "HYDRO_CANNON", "HYDRO_PUMP", "HYPER_BEAM", "HYPER_DRILL", "ICE_PUNCH", "INFERNO", "IRON_DEFENSE", "IRON_TAIL", "JUMP_KICK",
            "KINESIS", "LAST_RESORT", "LEAF_STORM", "LEECH_LIFE", "LOVELY_KISS", "LUSTER_PURGE", "MAGNITUDE", "MEGAHORN", "MEGA_KICK", "MEMENTO", "METRONOME",
            "MINIMIZE", "MIRROR_MOVE", "MIST_BALL", "ODOR_SLEUTH", "ORIGIN_PULSE", "OUTRAGE", "OVERHEAT", "PETAL_DANCE", "PLAY_ROUGH", "POISON_FANG",
            "POWDER_SNOW", "POWER_TRIP", "POWER_WHIP", "PRECIPICE_BLADES", "PRESENT", "PSYCHIC", "PSYCHO_BOOST", "PSYSTRIKE", "PURSUIT", "RAIN_DANCE",
            "REFRESH", "REVERSAL", "ROLLOUT", "SACRED_FIRE", "SELF_DESTRUCT", "SHEER_COLD", "SKULL_BASH", "SKY_ATTACK", "SMELLING_SALT", "SNATCH", "SOLAR_BEAM",
            "SPARK", "SPIT_UP", "SPLASH", "STONE_EDGE", "STRENGTH", "SUBMISSION", "SUBSTITUTE", "SUPERPOWER", "SWAGGER", "SWALLOW", "SWEET_KISS",
            "TAUNT", "TELEPORT", "THRASH", "THUNDER", "TRANSFORM", "TRI_ATTACK", "VOLT_TACKLE", "WATER_SPOUT", "WAVE_CRASH", "WEATHER_BALL",
            "WILL_O_WISP", "WITHDRAW", "WOOD_HAMMER", "WRAP", "ZAP_CANNON",
        ];
        assert_eq!(generic, generic_today, "the moves that fall to the generic hit");
        // reports/moves-140.md: the five most shared looks each call a FireRed animation in their own colour (tools/move_borrow.json), which moved some of them.
        // 1.4.0: 31 later moves call their own FireRed animation, so AROMATHERAPY, TWISTER, VITAL_THROW and WATER_PULSE share theirs with a later move now.
        // D-1280 (Q4): SHED TAIL is paired with SUBSTITUTE by hand, so the two share one look: SUBSTITUTE is a family move now.
        assert_eq!(own, own_today, "the moves with a look of their own");
        assert_eq!((own.len(), family.len(), generic.len()), (139, 417, 0));
    }
}
