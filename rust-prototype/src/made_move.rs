//! A move played as its own game made it (D-1522): the file Setup makes from that game (tools/letsgo/moves/made.py, the steps of
//! moves/FORM.md and each particle emitter's record) read, and what it shows at a frame: the camera, the sprites of its particles.
//! Plain numbers: places are metres in the world, a Pokemon's `Anchor` turns the game's own places (x, y up, z ahead) into them.
//! What of the game's move is not shown yet: the effect models, second and third pictures, child emitters, and Brilliant
//! Diamond's screen feedback and stencil.
use serde::Deserialize;
use std::collections::HashMap;

/// The file's lengths are the game's units, 100 to a metre.
pub const UNIT: f32 = 0.01;
/// The games' numbers for a Pokemon's attack clips (those their attack steps name).
const ATTACK_MOTIONS: std::ops::RangeInclusive<u32> = 30..=42;
/// The class clip of an attack motion number where the Pokemon has no row of its own: 30 and 32 to 37 are asked by moves that touch
/// (the physical clip, 3), 31 and 38 to 42 by moves that shoot, breathe or work on their user (the special clip, 6).
pub fn attack_split(number: u32) -> usize {
    if matches!(number, 30 | 32..=37) { 3 } else { 6 }
}
/// The games' number for a Pokemon's hurt clip.
const HURT_MOTION: u32 = 16;
/// The games' own name for clip 12 is MOTION_ATK_TOKUSHU1 (Brilliant Diamond's metadata; 16 is MOTION_DAMAGE and 30 up the attack
/// kinds, as the gate reads them): the body's special attack clip. FLATTER's target plays it and flaps, seen in the real game.
const SPECIAL_MOTION: u32 = 12;

/// The clip a made move asks of a body (`Made::clips`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Asked {
    #[default]
    Wait,
    Hurt,
    /// The body's own special attack clip, once.
    Special,
}
/// The games' number read as a Pokemon's run clip.
const RUN_MOTION: u32 = 8;
/// No emitter keeps more particles than this alive (a guard, not the game's).
const MOST: usize = 200;

/// A step's `turn`: what a `feedback` turns the picture by (one number), or a follower's own turn beside its model in degrees
/// (words 15 to 17 of Let's Go's 0x44).
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(untagged)]
pub enum Turned {
    One(f32),
    Three([f32; 3]),
}

impl Default for Turned {
    fn default() -> Self {
        Turned::One(0.)
    }
}

impl Turned {
    fn one(self) -> f32 {
        match self {
            Turned::One(v) => v,
            Turned::Three(_) => 0.,
        }
    }

    fn three(self) -> [f32; 3] {
        match self {
            Turned::One(_) => [0.; 3],
            Turned::Three(v) => v,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Step {
    pub at: f32,
    /// Set in play, on a child emitter's set: the frame its parent's particle bore it, from which its own movement keys count.
    #[serde(skip)]
    born_by: Option<f32>,
    /// Set in play beside it: the parent emitter's keyed turn at that frame, which the child's own place turns with.
    #[serde(skip)]
    born_turn: Option<[f32; 3]>,
    /// Brilliant Diamond's `deleteType` 1: the set is taken away whole when the step ends.
    pub delete: u32,
    /// Set in play: what the chances of this set's particles are mixed with at this use (`Stood::thrown_for`).
    #[serde(skip)]
    toss: u32,
    pub to: f32,
    /// A particle step that started earlier than it is shown: nothing of it is drawn before this frame.
    pub from: f32,
    /// The degrees of a `camera_pan` or a `camera_orbit`.
    pub angle: f32,
    /// The lens command's place before the camera (`particle_lens`): how far ahead, and its offset.
    pub length: f32,
    pub ofs: [f32; 3],
    #[serde(rename = "do")]
    pub what: String,
    pub who: usize,
    pub node: u32,
    /// `clip_slot`: the clip's slot in the model's own animation player (5 the attack, 8 the special attack).
    pub index: u32,
    pub pos: [f32; 3],
    pub look: [f32; 3],
    /// Let's Go: this place or camera is times the size of the body it stands on (`body_size`).
    pub by_size: u32,
    /// `particle_follow`: whose point the particle stands at when nothing else places it.
    pub whom: Option<u32>,
    /// Set as a particle is drawn: what its set's scale is times (its place's `by_size`; 0: nothing).
    #[serde(skip)]
    pub sized: f32,
    /// Set as a particle is drawn: the height in the world of the ground its foe stands on (`Emitter::ground`).
    #[serde(skip)]
    pub floor_at: f32,
    /// Set as a particle is drawn: how far (radians) a set that turns itself is laid over from upright onto its way.
    #[serde(skip)]
    pub lean: f32,
    pub fov: f32,
    pub handle: u32,
    pub file: String,
    /// `particle`: the frames its file has already run when it starts.
    pub ahead: f32,
    /// `particle`: how its file is drawn: 1 on the screen; 2 by what places it; 0 not said (the world).
    pub draw_type: u32,
    pub scale: Option<[f32; 3]>,
    pub variant: u32,
    /// The one side of the user this step plays for (0 the player's, 1 the foe's); none: both.
    pub user: Option<u32>,
    pub luminance: f32,
    pub threshold: f32,
    pub srate: f32,
    pub erate: f32,
    pub on: u32,
    pub relative: u32,
    /// `move_to`, `particle_place`, `model_place`: which of x, y and z the body or the set goes to (1) or keeps (0); not said, all three.
    pub axes: Option<[f32; 3]>,
    /// `particle_drift`: how far up the set's particles drift over the step's frames, in the move's centimetres.
    #[serde(default)]
    pub rise: f32,
    /// A `model` step the converter told the foe's size (`made.FITTED`): it stands `of_body` times as tall as the Pokemon it is
    /// placed at, `tall` being its own height in metres at the file's scale (0: as the file has it).
    #[serde(default)]
    pub of_body: f32,
    #[serde(default)]
    pub tall: f32,
    /// `camera_twist`: the camera's roll in degrees.
    pub twist: f32,
    pub rot: [f32; 3],
    pub visible: u32,
    /// How far `screen_correct` turns the screen's colours over (0 to 1).
    pub inversion: f32,
    /// A trainer's number (`trainer_seen`).
    pub trainer: u32,
    pub colour: [f32; 3],
    pub alpha: f32,
    pub colour_from: [f32; 3],
    pub colour_to: [f32; 3],
    pub power_from: f32,
    pub power_to: f32,
    pub toward: usize,
    /// `model_turn_to`: degrees added to the turn, and whether the model also tips up or down to the point.
    pub degrees: f32,
    pub vertical: u32,
    /// A special turn's spot (1: the middle of the other side).
    pub spot: u32,
    /// The effect model (its handle) a particle is sent to or goes with; -1 on a follow step: that one lets it go.
    pub model: i32,
    /// A Pokemon's clip by the game's number.
    pub motion: u32,
    pub offset: [f32; 3],
    /// A follow step: where the model's named point stands, a frame a place from the step's start (the last one stays).
    #[serde(deserialize_with = "points")]
    pub point: Vec<[f32; 3]>,
    /// Per cent of the way a travel goes (0: not said, all of it).
    pub rate: f32,
    /// How a change runs from `at` to `to`: 0 even, any other number eased (a camera's: `eased`).
    pub ease: u32,
    /// A Pokemon's clips run this many times as fast.
    pub speed: f32,
    /// `tint_particles`: back to no tint.
    pub reset: u32,
    /// The way a light travels (`model_light`).
    pub dir: [f32; 3],
    /// The motion a model is asked for (`model_state`), by name.
    pub state: String,
    /// A sound's event, as the move asks for it.
    pub cue: String,
    /// A sound's own waves (made by Setup from the game's banks; by path once read from a folder).
    pub waves: Vec<String>,
    /// Whom a sound is heard from: 0 the user, 1 the target; none where its file does not say.
    pub heard: Option<u8>,
    /// The radial blur's takes (`blur`).
    pub samples: i32,
    /// A particle that goes with a model (`particle_follow_model`): whether it takes the model's place, facing and size.
    pub on_pos: i32,
    pub on_turn: i32,
    pub on_scale: i32,
    /// The turn inside its model of the point a follow hangs on (x y z w), a frame a place from the step's start; none where the
    /// point never turns.
    pub point_turn: Vec<[f32; 4]>,
    /// The screen's feedback (`feedback`): how much of the last picture, its size, turn in degrees and colour.
    pub weight: f32,
    pub zoom: f32,
    pub turn: Turned,
    pub bright: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub hue: f32,
    /// A shake: how many swings over its frames (guessed from Let's Go's own: it gives about six frames a swing), and which
    /// way (bits: 1 up and down, 2 sideways, 4 along; guessed).
    pub dec: f32,
    pub axis: u32,
    /// A shaken model's or emitter's wave: where on it the shake begins and ends, in turns (`swung`).
    pub sdec: f32,
    pub edec: f32,
    /// `particle_length`: the length its card has as made, in the game's units (the file's 50 is 0.5 m).
    pub base: f32,
    /// `particle_to_point`: 1: the height is a trainer's waist's, whatever its point says.
    pub waist: u32,
    /// `particle_to_point`: how many frames it takes to get there (0: at once).
    pub frames: f32,
}

/// A step's `point`: a follow step's places, one a frame, or the one place a particle is sent to.
fn points<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<[f32; 3]>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Said {
        One([f32; 3]),
        Each(Vec<[f32; 3]>),
    }
    Ok(match Said::deserialize(from)? {
        Said::One(place) => vec![place],
        Said::Each(places) => places,
    })
}

/// The screen's feedback at a frame: `weight` of the last picture over the new one, that picture at `zoom` of its size, turned
/// `turn` degrees and its colour changed. The values are per frame of the game's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Feedback {
    pub weight: f32,
    pub zoom: f32,
    pub turn: f32,
    pub bright: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub hue: f32,
}

impl Feedback {
    /// Changes nothing and shows nothing of the last picture.
    pub const NEUTRAL: Feedback = Feedback { weight: 0., zoom: 1., turn: 0., bright: 1., contrast: 1., saturation: 1., hue: 0. };

    /// The values for a picture drawn `frames` of the game's after the last one, so that a trail is as long at any frame rate.
    pub fn over(self, frames: f32) -> Feedback {
        let p = |v: f32| if v > 0. { v.powf(frames) } else { 0. };
        Feedback { weight: p(self.weight), zoom: p(self.zoom), turn: self.turn * frames, bright: p(self.bright), contrast: p(self.contrast), saturation: p(self.saturation), hue: self.hue * frames }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Picture {
    pub file: String,
    pub across: u32,
    pub down: u32,
    pub frames: u32,
    /// Its values are not sRGB ones.
    #[serde(default)]
    pub linear: bool,
    /// A light picture of a coloured ramp: three mixes, and what is added in alpha (BUG-5e1a7c35).
    #[serde(default)]
    pub coloured: bool,
    /// Brilliant Diamond: the picture's across runs along the quad's length (a stretched particle; a reading).
    #[serde(default)]
    pub quarter: bool,
    /// Brilliant Diamond, with `quarter`: the cells count from the far end (a reading).
    #[serde(default)]
    pub reversed: bool,
    /// Brilliant Diamond: `held` (the cell `first` all its life), `random` (one cell a particle); else once through.
    #[serde(default)]
    pub play: String,
    #[serde(default)]
    pub first: u32,
    /// Let's Go, with `random`: the particle's one cell is among this many of the first; nought: among all.
    #[serde(default)]
    pub among: u32,
    /// Let's Go, with `clamp` (the table once, its last cell then held) or `loop` (round and round): the frames each cell stands.
    #[serde(default)]
    pub every: f32,
    /// Brilliant Diamond: the cell as a share of the sheet over a life, when that is not one straight rise; the share each
    /// particle starts from, between two; cells a second (frames at 30), when it goes by a rate.
    #[serde(default)]
    pub frames_at: Vec<[f32; 2]>,
    #[serde(default)]
    pub first_random: Option<[f32; 2]>,
    #[serde(default)]
    pub fps: f32,
    /// Its move's colours are screen values: the picture is taken as it is stored, whoever loads it first. Set as the move reads.
    #[serde(skip)]
    pub screen: bool,
    /// Let's Go, a mesh: the picture worn over this one, and both their wraps (`mirror`, `repeat`, `clamp`; across, down).
    #[serde(default)]
    pub second: Option<Box<Picture>>,
    /// Let's Go, a card laid apart: the picture worn over those two.
    #[serde(default)]
    pub third: Option<Box<Picture>>,
    /// Let's Go, a part that bends: what scales its shift, where that is not the second picture's alpha.
    #[serde(default)]
    pub scale: Option<Box<Picture>>,
    #[serde(default)]
    pub wrap: Vec<[String; 2]>,
    /// The second picture's: `add` or `subtract` where its alpha is not multiplied into the first's.
    #[serde(default)]
    pub join: String,
    /// The same of its colour.
    #[serde(default)]
    pub colour_join: String,
}

impl Picture {
    /// How the shader joins the second picture's alpha to the first's: 0 multiplied, 1 added, 2 taken away.
    pub fn joined(&self) -> f32 {
        Self::way(&self.join)
    }

    /// The same of its colour; 3: added with no clip (`sum`: the particle's colour is timed by what may pass one).
    pub fn joined_colour(&self) -> f32 {
        if self.colour_join == "sum" { 3. } else { Self::way(&self.colour_join) }
    }

    fn way(join: &str) -> f32 {
        match join {
            "add" => 1.,
            "subtract" => 2.,
            _ => 0.,
        }
    }

    /// The third picture's wraps, across and down (`wraps` says the first two).
    pub fn third_wraps(&self) -> [f32; 2] {
        let all = Picture { wrap: self.wrap.iter().skip(2).cloned().collect(), ..self.clone() }.wraps();
        [all[0], all[1]]
    }

    /// The two pictures' wraps as the shader counts them, across and down of the first, then of the second: 0 as the sampler
    /// has it, 1 mirrored, 2 repeated, 3 the edge drawn out.
    pub fn wraps(&self) -> [f32; 4] {
        std::array::from_fn(|i| match self.wrap.get(i / 2).map(|w| w[i % 2].as_str()) {
            Some("mirror") => 1.,
            Some("repeat") => 2.,
            Some("clamp") => 3.,
            _ => 0.,
        })
    }
}

/// How a particle's picture is laid on what is behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Blend {
    Over,
    #[default]
    Add,
    Subtract,
    Screen,
    Multiply,
    /// The colour times itself, over what is behind by one less alpha (`made_material::file_blend`, as is the one below).
    Squared,
    /// What is behind by one less alpha, less the colour by its alpha.
    Reverse,
}

/// A strip behind a particle: `life` its length as a share of the particle's life, `width` its width in the particle's sizes,
/// its colours along it (head to tail), whether its points stay where they were (`world`), whether it goes with its particle
/// (`dies`) and takes its colour (`inherit`).
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Trail {
    pub life: f32,
    pub width: f32,
    /// The share of `width` a particle's own strip may be narrower by, its own for its whole life (0: all alike).
    pub width_random: f32,
    /// "particles": one strip through the emitter's live particles in birth order, not one behind each.
    pub join: String,
    pub colour: Vec<[f32; 4]>,
    pub alpha: Vec<[f32; 2]>,
    pub world: bool,
    pub dies: bool,
    pub inherit: bool,
    /// How the picture lies: "across": u from side to side, v from head to tail. No word: u along, v across.
    pub lay: String,
    /// How the strip turns: "ribbon": by its program's formula. No word: flat to the eye.
    pub facing: String,
    /// Which end of the strip takes the picture's top row (its left column where it lies along): "tail"; no word: the head.
    pub first: String,
    /// The strip's colour and alpha over its particle's life: the whole strip at the particle's age.
    pub over_life: OverLife,
    /// How much of the picture the strip shows across it and down it, about its middle (none: the whole of it).
    pub scale: Option<[f32; 2]>,
}

/// Keys over a particle's life; none: white.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct OverLife {
    pub colour: Vec<[f32; 4]>,
    pub alpha: Vec<[f32; 2]>,
}

/// The points of a trail's strip.
const STRIP: usize = 12;

/// A child emitter's parent (its place in the file's list), the share of each of that one's particles' lives at which this one
/// starts from it, and what it takes over then (`rotation`, `colour`, `size`).
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct BornOf {
    pub emitter: usize,
    pub at: f32,
    /// Born only where its parent's particle ends on the parent's floor (`Emitter::floor`), at that moment.
    #[serde(default)]
    pub hit: bool,
    pub inherit: Vec<String>,
}

/// Let's Go's stop on a plane (`FCOL`): `at` record units over the battle floor (`world`) or over the emitter's own point; `kind`
/// 1 rests at the first hit, else `hits` of them (under nought: no end), each keeping `keep` of the upright way and `slide` of
/// the level.
#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct Ground {
    pub at: f32,
    pub keep: f32,
    pub hits: i32,
    pub slide: f32,
    pub kind: u8,
    pub world: bool,
}

/// An emitter's flicker of size and alpha (moves/FORM.md, `flicker`).
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Flicker {
    pub depth: f32,
    pub cycle: f32,
    pub chance: f32,
    pub start: f32,
    pub wave: String,
    pub size: bool,
    pub alpha: bool,
}

impl Flicker {
    /// The factor a particle of chance number `roll` shows at `age` frames.
    fn at(&self, age: f32, roll: f32) -> f32 {
        let part = ((age + self.start) / self.cycle.max(1e-4) + roll * self.chance).rem_euclid(1.);
        match self.wave.as_str() {
            "saw" => (1. - self.depth * part).abs(),
            "square" => if part < 0.5 { (1. - self.depth).abs() } else { 1. },
            _ => 1. - self.depth * (0.5 + 0.5 * (std::f32::consts::TAU * part).cos()),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Emitter {
    /// The height (record units, from its effect's root) of the level plane a particle ends on; none: it flies its whole life.
    pub floor: Option<f32>,
    /// Let's Go's stop on a plane (`FCOL`): a particle that comes down there bounces or rests on it, to the end of its life.
    pub ground: Option<Ground>,
    /// With `floor`, `[speed kept, life lost]`: a particle that comes down there hops once by that share of its speed, then lies,
    /// and each meeting with the floor takes that share of its life.
    pub bounce: Option<[f32; 2]>,
    /// Let's Go: stopped, the part's alpha falls to nothing over this many frames (none: what was born lives out its life).
    pub fade_out: Option<f32>,
    pub delay: f32,
    pub duration: f32,
    pub count: f32,
    pub every: f32,
    pub life: f32,
    pub life_random: f32,
    pub size: [f32; 3],
    pub size_random: [f32; 3],
    pub speed: f32,
    pub push: f32,
    pub direction: [f32; 3],
    pub radius: [f32; 3],
    pub position_random: f32,
    /// Brilliant Diamond: how far along each of the shape's own axes a particle is moved by chance, to either side, in the file's units.
    pub scatter: [f32; 3],
    /// The share of a particle's way that is straight out from the emitter's middle, and the share that is a way of its own.
    pub way_out: f32,
    pub way_random: f32,
    /// Let's Go: degrees by which the speed along `direction` is thrown about it (`spread_about`).
    pub spread: f32,
    pub turn_random: f32,
    pub follows: bool,
    /// How many times as often it fires where its set leaves it behind (0: by the set's speed).
    pub left_often: f32,
    /// With `follows`: it takes its set's place, not its turn or the set's size on its offset (the file's follow word 2).
    pub place_only: bool,
    pub blend: Blend,
    /// The colour is multiplied by this (0: not said).
    pub bright: f32,
    /// Added to a particle's speed each frame.
    pub fall: [f32; 3],
    /// Let's Go: the share of its way to its emitter's middle a particle covers each frame (0: none).
    pub converge: f32,
    /// Let's Go, a field magnet: [power, the point x, y, z, then 1 for each axis it pulls on] (power 0: none).
    pub magnet: [f32; 7],
    /// Let's Go: the emitter's own flicker (none: every particle stands whole).
    pub flicker: Option<Flicker>,
    /// The emitter's own program works the fall out, over the frames as a whole (`fall_whole`), not frame by frame.
    #[serde(default)]
    pub fall_whole: bool,
    /// A texel whose alpha is at most this is not drawn (the picture program's kill); 0: none.
    #[serde(default)]
    pub alpha_test: f32,
    /// The share of its speed a particle keeps each frame (0: not said, all of it).
    pub drag: f32,
    /// Where particles are born (moves/FORM.md, `shape`; empty: a filled ball), and radians of the round ones (0: all the way;
    /// on a sphere or ball the arc counts where `arc_from` is said).
    pub shape: String,
    pub arc: f32,
    /// The radian the arc starts at, from straight ahead (0: straight ahead).
    pub arc_from: f32,
    /// Brilliant Diamond's sphere and ball with an arc: it runs about the shape's own z (`birth_about_z`).
    pub arc_z: bool,
    /// Let's Go: a circle in this many equal parts, one particle to each in turn (0: each by chance).
    pub parts: u32,
    /// Let's Go: a particle's part of them: `chance`, `next` (each born takes the next); none: by its place in its burst.
    pub parts_pick: String,
    /// Let's Go: `chance`: each burst's parts are turned by a chance of their own.
    pub parts_start: String,
    /// Let's Go: each particle thrown up to this many radians either way along the circle.
    pub parts_scatter: f32,
    /// Let's Go: a line's own length and centre (-1: from the node on, 0: about it, 1: up to it); none: the radius says the line.
    pub line: Option<[f32; 2]>,
    /// Let's Go: the line in this many equal parts, each particle born taking the next one up (0: each by chance), or one by
    /// chance where `parts_pick` says `chance`.
    pub line_parts: u32,
    /// Let's Go: the share of a line's particles not born, by chance.
    pub line_less: f32,
    /// Let's Go: a ball in this many equal parts, one particle to each (0: each by chance).
    pub sphere_parts: u32,
    /// The `points` shape: where particles are born and the way they fly, [x, y, z, nx, ny, nz] each.
    pub points: Vec<[f32; 6]>,
    /// A donut: units from its ring to the skin of its tube.
    pub tube: f32,
    /// A cone: radians its sides lean from its axis (+z), units it is filled along the axis, the share of the radius in from
    /// the edge that is empty, and how the whole shape is turned (radians about x, y and z).
    pub angle: f32,
    pub length: f32,
    pub hollow: f32,
    pub tilt: [f32; 3],
    /// Radians a frame, the width of its random part, and the share of it kept each frame.
    pub spin: f32,
    pub spin_random: f32,
    /// Brilliant Diamond: the share of particles that is born and turns the other way.
    pub spin_flip: f32,
    pub spin_drag: f32,
    /// Let's Go, a mesh: radians a frame it turns about x and about y, each with the width of its random part.
    pub spin_across: Option<[[f32; 2]; 2]>,
    /// Brilliant Diamond: a turn over life by a curve, as shares of `spin` (of `spin_across`) at shares of the life, and the
    /// lower curve's where it is between two; none: by the number all its life.
    pub spin_keys: Vec<[f32; 2]>,
    pub spin_keys_low: Vec<[f32; 2]>,
    pub spin_across_keys: [Vec<[f32; 2]>; 2],
    pub spin_across_keys_low: [Vec<[f32; 2]>; 2],
    /// Let's Go: the program adds the second colour by the rim, `[from, to, power, strength]` (`rim_at`).
    pub lit_rim: Option<[f32; 4]>,
    /// Radians at birth, and the share they may fall short.
    pub rotation: f32,
    pub rotation_random: f32,
    /// Let's Go: `[times across, times down, across a frame, down a frame]` of the first two pictures (`laid`); empty: once, still.
    pub slide: Vec<[f32; 4]>,
    /// Let's Go, a mesh laid about its middle: where each of those two pictures starts to be read; empty: at the corner.
    pub slide_at: Vec<[f32; 2]>,
    /// Let's Go: a mesh's pictures' chance: each particle takes its own place that much either way.
    #[serde(default)]
    pub slide_chance: Vec<[f32; 2]>,
    /// Let's Go: the wearing program multiplies the picture by the point's alpha before it takes the wear off.
    #[serde(default)]
    pub erode_points: bool,
    /// The mesh's points' own colour is added to what the pictures made, not multiplied into it (`lg_program.adds_points`).
    #[serde(default)]
    pub points_added: bool,
    /// Let's Go: the emitter of this file whose turns by chance are this one's too (born together: our grouping).
    pub turns_with: Option<u32>,
    /// Let's Go: the emitter of this file whose chance numbers, all of them, are this one's (block byte 0x757, a reading).
    pub shares: Option<u32>,
    /// Let's Go, a card of two pictures kept apart: where each lies (`placed`); empty: the pictures of `slide`.
    pub places: Vec<Place>,
    /// Brilliant Diamond: `places`' steps are a life's, not a frame's.
    pub places_by_life: bool,
    /// Brilliant Diamond, a sheet of cells: `places` are laid on the place in the whole sheet, the cell already in it.
    pub places_on_sheet: bool,
    /// Let's Go, a shifting card: where its third picture lies (its first two lie by `slide`).
    pub mask: Option<Place>,
    /// Brilliant Diamond: particles a frame where it fires steadily, bursts after the first (`[frame, count]`), and whether it
    /// starts over.
    pub rate: f32,
    /// Brilliant Diamond: particles a unit of the emitter's own way, where it fires as it travels.
    pub per_unit: f32,
    /// Let's Go: the least and the most way counted in one frame (the file's units; no most: all of it).
    pub way: [f32; 2],
    /// Let's Go, born by way: the most particles it holds at once (0: not said). A full part ends its oldest and bears the new
    /// one: a reading from a public copy of the particle library, not Let's Go's own program.
    pub room: u32,
    pub more_bursts: Vec<[f32; 2]>,
    #[serde(rename = "loop")]
    pub again: bool,
    /// Brilliant Diamond: a looping system starts as if it had already played a loop (Unity's prewarm).
    pub prewarm: bool,
    /// Brilliant Diamond: the system's own limit of particles alive (0: none said, the guard `MOST`).
    pub most: u32,
    pub colour: Vec<[f32; 4]>,
    /// The other end the picture mixes towards where it is dark (Let's Go: mixed by the picture, a reading).
    pub colour_2: Vec<[f32; 4]>,
    /// Brilliant Diamond: its shader mixes the two colours by the picture, whatever the picture is.
    pub mix: bool,
    pub alpha: Vec<[f32; 2]>,
    pub grow: Vec<[f32; 4]>,
    /// A child emitter: whose particles bear it.
    pub born_of: Option<BornOf>,
    /// An `own` card's plane in the world, turned about z, then x, then y (Let's Go's world effects, the emitter's own turn).
    pub plane: Option<[f32; 3]>,
    /// The particle never dies; what runs over its life starts over each `life` frames.
    pub endless: bool,
    /// A strip drawn behind each particle along its own way.
    pub trail: Option<Trail>,
    pub picture: Option<Picture>,
    /// Brilliant Diamond: each particle is drawn as this mesh, `size` times, lying as the game made it.
    pub mesh: Option<MeshData>,
    /// Let's Go, a mesh: which of its pictures (0 the first, 1 the second) its own program reads at the mesh's second places.
    pub second_places: Vec<u32>,
    /// Brilliant Diamond, a mesh: which of its pictures are placed by the sphere map (0: the first).
    #[serde(default)]
    pub sphere: Vec<u32>,
    /// Brilliant Diamond, a mesh under the ice combiner: the rim's two edges, its power and its share (empty: none).
    #[serde(default)]
    pub ice: Vec<f32>,
    /// Brilliant Diamond: the picture is no colour but an offset map, and the particle bends what is behind it, this strongly
    /// across and down.
    pub bend: Option<[f32; 2]>,
    /// Let's Go's bending (`bend` then is the emitter's own strength): the strength over a life as keys of (share, value), how far it
    /// reaches (`bend_reach`, units of its world; 0: Brilliant Diamond's own sum) and whether the mask also scales the shift.
    pub bend_over: Vec<[f32; 2]>,
    pub bend_reach: f32,
    pub bend_masked: bool,
    /// Let's Go, 0x908 = 2: the worn picture only shifts where the first is read, this strongly (`bend_over` of it now).
    pub shift: Option<[f32; 2]>,
    /// Let's Go: the emitter's own movement, keys of (frame from its start, x, y, z).
    pub path: Vec<[f32; 4]>,
    /// Brilliant Diamond: a colour said as two, the other end of each of the keys above; each particle takes its own share
    /// between them for its whole life. `colour_pick`: each takes one colour of the keys instead of going through them.
    pub colour_low: Vec<[f32; 4]>,
    pub colour_2_low: Vec<[f32; 4]>,
    pub alpha_low: Vec<[f32; 2]>,
    /// The second colour's alpha over a life, and below, its other end.
    pub alpha_2: Vec<[f32; 2]>,
    pub alpha_2_low: Vec<[f32; 2]>,
    pub colour_pick: bool,
    /// Brilliant Diamond: the second colour's alpha multiplies the alpha too (`_AlphaExpression`).
    #[serde(default)]
    pub alpha_gain: bool,
    /// Twice what the picture's alpha and the particle's together have over one, texel by texel (`_AlphaExpression`).
    #[serde(default)]
    pub alpha_cut: bool,
    /// Brilliant Diamond: the alpha test of a part that shows nothing of what is behind: texels under it are not drawn.
    #[serde(default)]
    pub alpha_ref: Option<f32>,
    /// Under that test, blend one and zero: the colour stands as it is, not times its alpha.
    #[serde(default)]
    pub whole: bool,
    /// Its program puts one on the finished alpha: the part's own never thins it, not even for the test.
    #[serde(default)]
    pub one_alpha: bool,
    /// Brilliant Diamond: 1 or 4: the first colour's alpha wears the picture away, the second's multiplies what is left
    /// (`_AlphaExpression`); 0 none.
    #[serde(default)]
    pub alpha_erode: u8,
    /// Let's Go: the part fades by how squarely its face is to the eye, between these two numbers (`view_fade_at`).
    #[serde(default)]
    pub view_fade: Option<[f32; 2]>,
    /// Brilliant Diamond: the renderer's sorting number: of one file's parts the lower one is drawn over (0: none).
    #[serde(default)]
    pub order: i32,
    /// Brilliant Diamond: the picture's colour is raised to this before the two colours meet (`_TexRgbPowRef`; 0: not said).
    #[serde(default)]
    pub picture_power: f32,
    /// Let's Go: a mesh's light tables put together (moves/made.py, `light_picture`): read across by how its face stands to the
    /// light, red mixes the second colour into the first and green is added.
    #[serde(default)]
    pub light: Option<Picture>,
    /// Let's Go: a lit mesh's own highlight, added where the mesh's places say (PAY DAY's coin).
    #[serde(default)]
    pub shine: Option<Picture>,
    /// Let's Go: no depth test, so it is laid over whatever stands before it (moves/FORM.md, `through`).
    #[serde(default)]
    pub through: bool,
    /// Brilliant Diamond: a mesh that shows its inside alone, the faces toward the eye cut (moves/FORM.md, `inside`).
    pub inside: bool,
    /// Brilliant Diamond: a mesh that draws its near faces alone, the faces turned from the eye cut (moves/FORM.md, `near`).
    pub near: bool,
    /// Let's Go: how many units nearer the eye than it stands the particle is drawn (moves/FORM.md, `toward_eye`).
    pub toward_eye: f32,
    /// Brilliant Diamond: what the finished colour and alpha are multiplied by over a life (nothing: white).
    pub tint: Vec<[f32; 4]>,
    pub tint_low: Vec<[f32; 4]>,
    pub tint_alpha: Vec<[f32; 2]>,
    pub tint_alpha_low: Vec<[f32; 2]>,
    /// The picture's colour may be below nothing, stored as half of it about 128 (moves/FORM.md, `signed`).
    pub signed: bool,
    /// Brilliant Diamond's primitive words Plus and Minus: added to (or, under zero, taken from) the finished colour and alpha.
    pub plus_colour: Vec<[f32; 4]>,
    pub plus_colour_low: Vec<[f32; 4]>,
    pub plus_alpha: Vec<[f32; 2]>,
    pub plus_alpha_low: Vec<[f32; 2]>,
    /// Brilliant Diamond's blend pairs beyond the five words: the alpha taken for 1 (lying over, a solid thing), and a picture
    /// whose colour already carries its alpha.
    pub solid: bool,
    /// Its colour times its alpha takes the place of what is behind it, and no depth is written (DRAGON ASCENT's sky).
    #[serde(default)]
    pub cover: bool,
    /// A smoke's two colours mixed by its picture's red times this, held to one (0: none).
    #[serde(default)]
    pub tone: f32,
    /// `dissolve_tex01_col_multi`, drawn by the game's own sum: [share of the life, j, k, m], straight between.
    pub dissolve: Vec<[f32; 4]>,
    /// The first picture is a map that bends the lit mesh's normal (its stored values), and its highlight picture is kept to the
    /// outline: none where the eye meets the face squarely (`rim`: the two facings it steps between).
    #[serde(default)]
    pub normal: bool,
    #[serde(default)]
    pub rim: [f32; 2],
    pub premultiplied: bool,
    /// Brilliant Diamond: how the material puts the picture and the two colours together (moves/FORM.md, `combine`).
    pub combine: String,
    /// Brilliant Diamond, when not a billboard: `stretched`, `flat`, `upright`, `mesh`, `none`; the quad moved by these shares of
    /// its size; a stretched one's length in its own sizes and the frames of flight added to it.
    pub draw: String,
    /// Brilliant Diamond: "view" where its mesh is turned with the camera, as its renderer says; else it stands in the world.
    pub stands: String,
    pub pivot: [f32; 3],
    pub stretch: [f32; 2],
    /// Brilliant Diamond, a mesh: its start turn as (radians, share it may fall short) about x, y and z, Unity's values.
    pub turn3: Option<[[f32; 2]; 3]>,
    /// Brilliant Diamond: `drag` (the share of its speed kept a frame) is of what is laid on over its life too.
    pub damps_all: bool,
    /// Brilliant Diamond: units a frame along the emitter's axes and out from it, radians a frame about its axes, Unity's
    /// values; and the low end of the share of its speed a particle keeps.
    pub velocity: [f32; 3],
    pub radial: f32,
    pub orbit: [f32; 3],
    /// Let's Go: a spin field's speed outward from its axis, in the file's units a frame.
    pub orbit_out: f32,
    /// Brilliant Diamond: the share of its set's own step at its birth that a particle left in the world goes on by.
    pub carry: f32,
    pub speed_share: Option<f32>,
    /// Let's Go: the share of its whole first speed (the way out and the push) a particle may lose by chance.
    pub speed_random: f32,
    /// Brilliant Diamond: what its speed is times over its life [life share, times].
    pub speed_over: Vec<[f32; 2]>,
    /// Brilliant Diamond: what a particle's size is times by when in the emitter's run it is born [share of the run, times].
    pub size_birth: Vec<[f32; 2]>,
    /// Brilliant Diamond: where the start size is between two curves, the lower one's [share of the run, times]; each particle's
    /// own place between the two is its size's chance number.
    pub size_birth_low: Vec<[f32; 2]>,
    /// Let's Go: the emitter's own size keys [its frame, x, y, z]: a particle born at one has that size in place of `size`.
    pub size_over: Vec<[f32; 4]>,
    /// Let's Go, the emitter's other animation parts, keys by its frames since its effect began (moves/FORM.md, one line each).
    pub radius_over: Vec<[f32; 4]>,
    pub scale_over: Vec<[f32; 4]>,
    pub count_over: Vec<[f32; 2]>,
    pub out_over: Vec<[f32; 2]>,
    pub push_over: Vec<[f32; 2]>,
    pub own_colour: Vec<[f32; 4]>,
    pub own_alpha: Vec<[f32; 2]>,
    pub own_colour_2: Vec<[f32; 4]>,
    pub own_alpha_2: Vec<[f32; 2]>,
    pub tilt_over: Vec<[f32; 4]>,
    /// The card or mesh stands in its emitter's frame, and turns with `tilt_over`.
    pub tilt_frame: bool,
    pub fall_over: Vec<[f32; 4]>,
    pub life_over: Vec<[f32; 2]>,
    /// Let's Go: a speed out from the emitter's upright axis, a particle's own at birth.
    pub outward: f32,
    /// Let's Go: a card nearer the lens than these two numbers melts (`near_fade_at`).
    pub near_fade: Option<[f32; 2]>,
    /// Its particles thin where the solid scene is closer than this many cells behind them (Let's Go's mist).
    pub soft: Option<f32>,
    /// Brilliant Diamond: the field its particles drift by.
    pub noise: Option<Noise>,
}

/// Brilliant Diamond's drifting field (`NoiseModule`, moves/FORM.md, `noise`).
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Noise {
    /// Keys of (share of life, x, y, z): units a frame the field pushes along each axis.
    pub over: Vec<[f32; 4]>,
    /// Its cells a unit, and the cells a frame it moves through itself.
    pub frequency: f32,
    pub scroll: f32,
    /// [layers, strength of each next, fineness of each next].
    pub octaves: Option<[f32; 3]>,
}

impl Noise {
    /// The field at `p` (in its cells), each axis within -1 to 1 for one layer. Its shape is ours: a smooth value noise.
    fn at(&self, p: [f32; 3]) -> [f32; 3] {
        let [layers, weaker, finer] = self.octaves.unwrap_or([1., 0., 1.]);
        std::array::from_fn(|axis| (0..layers as u32).map(|k| weaker.powi(k as i32) * smooth_noise(p.map(|v| v * finer.powi(k as i32)), axis as u32 + 3 * k)).sum())
    }

    /// How far the field has carried a particle of `age` frames off the way `base` gives it, stepping frame by frame as it goes.
    fn drift(&self, age: f32, life: f32, own: [f32; 3], base: &dyn Fn(f32) -> [f32; 3]) -> [f32; 3] {
        let mut off = [0.; 3];
        let step = (age / 60.).max(1.);
        let mut done = 0.;
        while done < age {
            let dt = step.min(age - done);
            let middle = done + dt * 0.5;
            let (at, t) = (base(middle), (middle / life.max(1e-3)).min(1.));
            let way = self.at(std::array::from_fn(|a| (at[a] + off[a]) * self.frequency + own[a] + self.scroll * middle));
            for a in 0..3 {
                off[a] += way[a] * at_keys(&self.over, t, a + 1, 0.) * dt;
            }
            done += dt;
        }
        off
    }
}

/// Smooth noise of -1 to 1 over the whole cells: a chance at each corner, eased between them.
fn smooth_noise(p: [f32; 3], lane: u32) -> f32 {
    let low = p.map(f32::floor);
    let ease: [f32; 3] = std::array::from_fn(|a| {
        let f = p[a] - low[a];
        f * f * (3. - 2. * f)
    });
    (0..8).map(|corner| {
        let at: [u32; 3] = std::array::from_fn(|a| (low[a] as i32 + (corner >> a & 1)) as u32);
        let share: f32 = (0..3).map(|a| if corner >> a & 1 == 1 { ease[a] } else { 1. - ease[a] }).product();
        share * (roll(at[0], at[1], at[2], lane) * 2. - 1.)
    }).sum()
}

/// How a particle's picture and its two colours make its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Combine {
    /// The first colour where the picture is light, the second where it is dark.
    #[default]
    Mix,
    /// The first colour times the picture.
    Product,
    /// That plus the second colour.
    Add,
    /// `made_material::dissolved`: the two colours, the second along the noise's edge.
    Dissolve,
}

/// A mesh particle's mesh: points in the player's space, the picture's points from its top, triangles three numbers each.
#[derive(Debug, Clone, Deserialize)]
pub struct MeshData {
    pub pos: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    /// The points' second places in the pictures, where the file holds them and a picture is read there.
    #[serde(default)]
    pub uv2: Vec<[f32; 2]>,
    /// The points' own colour, where the file's program multiplies the picture by it.
    #[serde(default)]
    pub colour: Vec<[f32; 3]>,
    pub tris: Vec<u32>,
    /// The points' own alpha, where the file gives less than one anywhere.
    #[serde(default)]
    pub alpha: Vec<f32>,
}

#[derive(Debug, Clone, Deserialize)]
struct Move {
    /// "bdsp": its colour numbers are screen values.
    #[serde(default)]
    game: String,
    rate: f32,
    end: f32,
    steps: Vec<Step>,
    #[serde(default)]
    hits: Vec<[f32; 2]>,
}

#[derive(Debug, Clone, Deserialize)]
struct File {
    format: u32,
    #[serde(rename = "move")]
    made: Move,
    /// The moments an event's file names (the ball light: `unseen`, `appear`, ...), in its own frames.
    #[serde(default)]
    marks: HashMap<String, f32>,
    /// The camera baked for it, in the form of the battle's views.
    #[serde(default)]
    view: Option<crate::battle_waiting::Clip>,
    files: HashMap<String, Vec<Emitter>>,
    /// The effect model Setup made whole for each name a `model` step gives.
    #[serde(default)]
    models: HashMap<String, String>,
    /// Those of them that have an animation of their own.
    #[serde(default)]
    animated: Vec<String>,
    /// The motions, in the .glb's order, of each model that holds more than its own.
    #[serde(default)]
    states: HashMap<String, Vec<String>>,
    /// Of each .glb, the materials the game draws unshaded, by their names.
    #[serde(default)]
    looks: HashMap<String, HashMap<String, Look>>,
}

/// An effect model's material as the game draws it: unshaded, its own colour and picture, and `rim` added where the surface
/// turns from the eye (`inner`: where it faces it), falling off by `power`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Look {
    pub rim: [f32; 3],
    pub power: f32,
    #[serde(default)]
    pub inner: bool,
    /// Its alpha along the model's own clock, keys of (seconds, value).
    #[serde(default)]
    pub alpha: Vec<[f32; 2]>,
    /// Drawn with no depth test, over what stands before it.
    #[serde(default)]
    pub through: bool,
    /// The edge light's strength where it stands apart from `rim`, held under one (a part with a highlight table).
    #[serde(default)]
    pub rim_gain: Option<f32>,
    /// A part shaded and highlighted by its own tables, read against one light.
    #[serde(default)]
    pub lit: Option<LitBy>,
    /// The material's own program, which draws the part in place of the rest of this.
    #[serde(default)]
    pub program: Option<Program>,
}

/// An effect material's own fragment program as the maker read it (`moves/model_program.py`): its text, what it is fed and how
/// its part is laid on.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Program {
    /// `fn program(a: array<vec4<f32>, 8>) -> vec4<f32>`.
    pub shader: String,
    #[serde(default)]
    pub numbers: Vec<f32>,
    #[serde(default)]
    pub colours: Vec<[f32; 4]>,
    /// The pictures' files and how each lies past its edge, by handle.
    #[serde(default)]
    pub pictures: Vec<String>,
    #[serde(default)]
    pub wraps: Vec<[u8; 2]>,
    /// What each input of the program is worked from, by its place.
    #[serde(default)]
    pub inputs: HashMap<String, String>,
    /// The pictures, by handle, stored as screen values: the program reads them as light.
    #[serde(default)]
    pub screen: Vec<usize>,
    /// `solid`, `over` or `premultiplied`.
    pub blend: String,
    #[serde(default)]
    pub cull: u8,
    #[serde(default)]
    pub through: bool,
    /// The numbers the model's animation moves, by their place: keys of (seconds, value).
    #[serde(default)]
    pub tracks: HashMap<String, Vec<[f32; 2]>>,
    /// The colours it moves, by their place: keys of (seconds, r, g, b).
    #[serde(default)]
    pub colour_tracks: HashMap<String, Vec<[f32; 4]>>,
    /// The material writes depth (a blended part that does hides what lies behind it).
    #[serde(default)]
    pub depth: bool,
}

impl Program {
    /// The colours where the model's own animation stands; their alpha is the material's.
    pub fn colours_at(&self, secs: f32) -> Vec<[f32; 4]> {
        let mut out = self.colours.clone();
        for (place, keys) in &self.colour_tracks {
            if let Some(colour) = place.parse::<usize>().ok().and_then(|at| out.get_mut(at)) {
                *colour = [at_keys(keys, secs, 1, colour[0]), at_keys(keys, secs, 2, colour[1]), at_keys(keys, secs, 3, colour[2]), colour[3]];
            }
        }
        out
    }

    /// The numbers where the model's own animation stands.
    pub fn numbers_at(&self, secs: f32) -> Vec<f32> {
        let mut out = self.numbers.clone();
        for (place, keys) in &self.tracks {
            if let Some(n) = place.parse::<usize>().ok().and_then(|at| out.get_mut(at)) {
                *n = at_keys(keys, secs, 1, *n);
            }
        }
        out
    }
}

/// The shade and the highlight of an effect material (reports of its program): both tables are read by how squarely the surface
/// faces the light, `half` of that from none to one.
#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize)]
pub struct LitBy {
    pub shade: [f32; 3],
    pub shade_range: f32,
    /// Its table's picture; none: the shade is how squarely it faces the light itself.
    #[serde(default)]
    pub shade_table: Option<String>,
    pub glint: [f32; 3],
    pub glint_range: f32,
    pub glint_table: String,
    /// Added after all.
    #[serde(default)]
    pub last: [f32; 3],
    /// The gloss's picture, read at the first picture's places, and how sharp it is.
    #[serde(default)]
    pub gloss: Option<String>,
    #[serde(default)]
    pub gloss_power: f32,
}

impl Look {
    /// The alpha of the model where its own animation stands (`Model::secs`).
    pub fn alpha_at(&self, secs: f32) -> f32 {
        at_keys(&self.alpha, secs, 1, 1.)
    }
}

/// The look of the material a .glb calls `material`: the converter's own name for a see-through one carries `__blend` after
/// the game's.
pub fn look_in(looks: &HashMap<String, Look>, material: &str) -> Option<Look> {
    looks.get(material.strip_suffix("__blend").unwrap_or(material)).cloned()
}

/// RAPID SPIN's bands are born to frame 27 and live to 52, so they are drawn past the step's end: a reading (how long Diamond's own
/// last is not found).
const OUTLIVES: bool = true;

#[derive(Debug, Clone)]
pub struct Made {
    /// Its colour numbers are screen values (a Brilliant Diamond move).
    screen: bool,
    /// A Brilliant Diamond particle born in its step lives out its own life after it (`OUTLIVES`).
    outlives: bool,
    pub rate: f32,
    pub end: f32,
    steps: Vec<Step>,
    /// A chain attack's own frames of each hit (empty: the move is one piece).
    hits: Vec<[f32; 2]>,
    pub marks: HashMap<String, f32>,
    pub view: Option<crate::battle_waiting::Clip>,
    pub files: HashMap<String, Vec<Emitter>>,
    pub models: HashMap<String, String>,
    animated: Vec<String>,
    states: HashMap<String, Vec<String>>,
    looks: HashMap<String, HashMap<String, Look>>,
    /// The move as a foe plays it, where a step of it is for one side.
    foe: Option<Box<Made>>,
    /// A two-turn move's first turn, made from its own file; the rest of this is its strike.
    charge: Option<Box<Made>>,
    /// The cameras of a pair that are not played (`variant` 112 or 113).
    pair: Vec<Step>,
}

/// An effect model as it is drawn: whose step holds it, its file, and where, which way and how large it stands.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub handle: u32,
    pub file: String,
    pub pos: [f32; 3],
    /// Radians about x, y and z, turned y first, then x, then z (guessed: the order is not read).
    pub rot: [f32; 3],
    pub scale: [f32; 3],
    /// The motion of its .glb that plays (0: its own), and where that stands, in seconds since it began; `None`: it has none.
    pub clip: usize,
    pub secs: Option<f32>,
    /// The move's own light on it: the ways the main and the second light travel in the world (all nothing: that one is off).
    /// `None`: the scene's light, as on every model.
    pub light: Option<[[f32; 3]; 2]>,
    /// Its place is the lens's own, as a screen particle's is (x right, y up, z ahead of the camera), seen through the screen
    /// lens of 30 degrees whatever the shot's.
    pub lens: bool,
}

/// Where a Pokemon's point stands and which way its owner faces (radians about the up axis; 0 looks along +z).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    pub pos: [f32; 3],
    pub yaw: f32,
}

/// The points a move's place records took, each held as its point stood at the record's frame: a set stands where its place record
/// put it, and goes with the point only while a follow record is on for it (ew093's burst is placed at 92, the foe flinches at 128).
#[derive(Default)]
pub struct Stood {
    look: Option<(u32, u8)>,
    at: HashMap<(u32, usize, u32), Anchor>,
    /// Where the points of followed sets stood, frame by frame: a part born of such a set that its emitter does not carry stays
    /// where the point was at its birth.
    gone: HashMap<(usize, u32), Vec<(f32, Anchor)>>,
    /// The user's and the target's drawn height over the height Let's Go's battle draws them at (BUG-5e1a7ba6); none said: 1.
    beside: Option<[f32; 2]>,
    /// The set's own place moves this far a frame (metres), and what it has thrown stays where it was born (`left`).
    going: [f32; 3],
    /// What this use's chances are mixed with (`thrown_for`).
    toss: u32,
}

/// A set that leaves its particles behind fires once more often for each this many metres it goes a frame in its own size, 1 to
/// 10 times: at a ferry's speed they lay a screen apart, at a liner's creep ten times was a wall (a reading). A row may say its
/// own (`left_often`).
const LEFT_EACH: f32 = 0.1125;

impl Stood {
    pub fn left(mut self, going: [f32; 3]) -> Stood {
        self.going = going;
        self
    }

    pub fn beside(mut self, grown: [f32; 2]) -> Stood {
        self.beside = Some(grown);
        self
    }

    /// The throw of the use in hand: every chance its particles take is new at another use and the same through one (D-2327).
    /// None said (tests, a standing scene): the one throw.
    pub fn thrown_for(&mut self, serial: u32, turn: u32) {
        self.toss = serial.wrapping_mul(0x0100_0193).wrapping_add(turn).wrapping_mul(0x9E37_79B9);
    }

    pub fn grow(&mut self, grown: [f32; 2]) {
        self.beside = Some(grown);
    }

    /// Holds every place record reached by `frame` that is not held yet. `look`: the move's look and its turn; a new one starts afresh.
    pub fn take(&mut self, look: (u32, u8), made: &Made, frame: f32, anchor: impl Fn(usize, u32) -> Anchor) {
        if self.look != Some(look) {
            (self.look, self.at, self.gone) = (Some(look), HashMap::new(), HashMap::new());
        }
        for s in made.steps.iter().filter(|s| s.at <= frame && s.what.ends_with("_place")) {
            self.at.entry((s.at.to_bits(), s.who, s.node)).or_insert_with(|| anchor(s.who, s.node));
        }
        for f in made.steps.iter().filter(|f| f.what == "particle_follow" && f.on != 0 && f.at <= frame) {
            let points = made.steps.iter().filter(|s| s.handle == f.handle && s.what == "particle_place").map(|s| (s.who, s.node));
            for (who, node) in points.chain(f.whom.map(|w| ((w as usize).min(1), f.node))) {
                let held = self.gone.entry((who, node)).or_default();
                if held.last().is_none_or(|l| l.0 < frame) {
                    held.push((frame, anchor(who, node)));
                }
            }
        }
    }

    /// Where the point stood at `frame`, by what was held of it.
    fn then(&self, frame: f32, who: usize, node: u32) -> Option<Anchor> {
        self.gone.get(&(who, node))?.iter().rev().find(|h| h.0 <= frame).map(|h| h.1)
    }

    fn of(&self, s: &Step) -> Option<Anchor> {
        self.held_at(s.at, s.who, s.node)
    }

    /// The place a record of `frame` took for the Pokemon's point, if one did.
    pub fn held_at(&self, frame: f32, who: usize, node: u32) -> Option<Anchor> {
        self.at.get(&(frame.to_bits(), who, node)).copied()
    }
}

impl Anchor {
    /// A place the game gives beside this one, in the world.
    pub fn place(&self, local: [f32; 3]) -> [f32; 3] {
        let (s, c) = self.yaw.sin_cos();
        let [x, y, z] = local.map(|v| v * UNIT);
        [self.pos[0] + x * c + z * s, self.pos[1] + y, self.pos[2] - x * s + z * c]
    }
}

/// A point's way: `anchor(who, node | AHEAD)` is a metre ahead of the node, the way the node faces (the point itself
/// where a model names no way).
pub const AHEAD: u32 = 0x100;
/// A body's size: `anchor(who, SIZE).pos[1]` is what a length sized by that body is times.
pub const SIZE: u32 = 0x200;
/// Asked with `SIZE`: the Pokemon's battle size where the catalog holds one (`Catalog::battle_size`), for what a move sizes by the
/// body; the camera takes the drawn height.
pub const BATTLE: u32 = 0x400;
/// Asked with `SIZE`: what a camera's shot sized by the body is times (`made_play::shot_measure`).
pub const SHOT: u32 = 0x800;

/// The points on the ground under a Pokemon (`made_play::on_ground`).
fn on_ground_node(node: u32) -> bool {
    node == 0 || node == 16
}

pub fn body_size(anchor: &dyn Fn(usize, u32) -> Anchor, who: usize) -> f32 {
    anchor(who.min(1), SIZE).pos[1]
}

/// What a camera's sized shot is times.
pub fn shot_size(anchor: &dyn Fn(usize, u32) -> Anchor, who: usize) -> f32 {
    anchor(who.min(1), SIZE | SHOT).pos[1]
}

/// What a particle set or a model is times where the file sizes it by the body (`by_size`): the same figure as a sized shot's
/// (`made_play::shot_measure`), however large (D-2347: one figure for shot and effect puts Let's Go's SWORDS DANCE where it is).
fn effect_size(anchor: &dyn Fn(usize, u32) -> Anchor, who: usize) -> f32 {
    anchor(who.min(1), SIZE | BATTLE).pos[1]
}
/// The game's number for the mouth.
const MOUTH: u32 = 2;
/// A trainer's waist, in the game's units (Brilliant Diamond places the far point of the ball's light at 120).
const WAIST: f32 = 120.;

/// The camera of a move at one step: whom it is placed by, its own place and the place it looks at, and its lens (0: the battle's).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    pub who: usize,
    pub node: u32,
    pub eye: [f32; 3],
    pub look: [f32; 3],
    pub fov: f32,
    /// `eye` and `look` are offsets from the battle's own view, in that view's axes (x to its right, y up, z away from what it looks
    /// at); `who` and `node` say nothing.
    pub own: bool,
    /// The frame the shot was cut at (`Made::carried_along`).
    pub since: f32,
    /// The frame of this shot where a place record names the same Pokemon and point in it: the two hang on the one place taken
    /// then (D-2347, `made_play::hung`).
    pub twin: Option<f32>,
}

/// Let's Go's thin dark tint behind the Pokemon falls from the sky: SWORDS DANCE's red is near black at the top and leaves the walls
/// as they are (a reading of its frame: the command names one colour and nothing else). A black or a thick one lies flat.
fn falls(lets_go: bool, tint: [f32; 4]) -> bool {
    let most = tint[0].max(tint[1]).max(tint[2]);
    lets_go && tint[3] < 0.5 && most > 0. && most <= 0.1 + f32::EPSILON
}

/// Whether a move's model is ground the Pokemon are seen on, by its file's name (EARTHQUAKE's and FISSURE's floors, SEISMIC
/// TOSS's earth): the files have no word for it, so the name is our reading.
fn own_ground(file: &str) -> bool {
    file.contains("floor") || file.contains("earth")
}

/// How long ahead of its step a move's own ground is made ready (the film needed 5 pictures from asking to standing; 0.3 s is 9 at
/// 30 a second).
const STAGE_AHEAD_SECS: f32 = 0.3;

/// What a made move does to the screen and to its two Pokemon (the user 0, the target 1) at a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stage {
    /// The move hides the arena and shows ground of its own (`own_ground`): the arena is taken away, and no black veil is laid.
    pub own_stage: bool,
    /// The move has the background hidden: the arena is taken away, so none of its floor shows through the black (CELEBRATE).
    pub arena_gone: bool,
    /// The veil behind the Pokemon that stays while a fade lies over the whole view: without it daylight shows through the fade.
    pub under: [f32; 4],
    /// A colour over the view: behind the Pokemon, or over everything.
    pub tint: [f32; 4],
    pub on_backdrop: bool,
    /// The colour behind the Pokemon is strongest at the top of the view and gone at the arena's walls (`falls`).
    pub falls: bool,
    /// A colour on a Pokemon's model, and how much of it.
    pub wash: [[f32; 4]; 2],
    /// Metres from its place, in the world.
    pub offset: [[f32; 3]; 2],
    pub scale: [[f32; 3]; 2],
    pub visible: [bool; 2],
    /// Each Pokemon's turn from the way it faces, radians about x (lean), y and z.
    pub turn: [[f32; 3]; 2],
    /// Whether the trainers are seen.
    pub trainers: bool,
    /// Whether the trainers of the user's side and of the other are each seen.
    pub trainer_seen: [bool; 2],
    /// Whether the user's and the target's health boxes are seen, and the other Pokemon's.
    pub boxes: [bool; 2],
    pub other_boxes: bool,
    /// How many times as fast each Pokemon's clip runs (1: its own pace; 0: it stands frozen).
    pub speed: [f32; 2],
    /// Whether the Pokemon that are neither are seen.
    pub others: bool,
}

/// How far a Pokemon's own shake carries it, metres (the game's figure has no unit we know).
const SHAKE_M: f32 = 0.05;

/// The way a shake goes, from its axis bits (none: `none`).
fn swing(axis: u32, size: f32, none: [f32; 3]) -> [f32; 3] {
    if axis & 7 == 0 {
        return none.map(|v| v * size);
    }
    [2, 1, 4].map(|bit| if axis & bit != 0 { size } else { 0. })
}

/// A shaken model's or emitter's place off its own at `frame`, in the step's units. The size goes from `srate` to `erate`, and the
/// swing is a wave that goes from `sdec` to `edec` turns over the step (EGG BOMB's 0 to 0.5 is one arch, its lob; BONEMERANG's 0 to
/// 0.5 and 0.5 to 1 are its way out and back). A step that gives neither swings side to side every two frames (a reading).
fn swung(q: &Step, frame: f32) -> f32 {
    let k = ((frame - q.at) / (q.to - q.at).max(1.)).clamp(0., 1.);
    let wave = if q.sdec == 0. && q.edec == 0. {
        if ((frame - q.at) / 2.) as u32 % 2 == 0 { 1. } else { -1. }
    } else {
        (std::f32::consts::TAU * (q.sdec + (q.edec - q.sdec) * k)).sin()
    };
    (q.srate + (q.erate - q.srate) * k) * wave
}

/// The height, in the world, of a mesh's own triangles over the point (x, z): the highest of them; none beside it. `place`: a
/// point of the mesh into the world.
pub fn sheet_under(mesh: &MeshData, place: impl Fn([f32; 3]) -> [f32; 3], x: f32, z: f32) -> Option<f32> {
    let of = |i: u32| mesh.pos.get(i as usize).map(|p| place(*p));
    mesh.tris.chunks_exact(3).filter_map(|t| {
        let [a, b, c] = [of(t[0])?, of(t[1])?, of(t[2])?];
        let side = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
        if side.abs() < 1e-12 {
            return None;
        }
        let u = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / side;
        let v = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / side;
        let w = 1. - u - v;
        (u >= -1e-4 && v >= -1e-4 && w >= -1e-4).then(|| u * a[1] + v * b[1] + w * c[1])
    }).reduce(f32::max)
}

/// 1 or -1: which side of its swing a shake that began at `at` is on.
fn side_of(s: &Step, frame: f32) -> f32 {
    let period = if s.dec > 0. { ((s.to - s.at) / s.dec).max(2.) } else { 4. };
    if ((frame - s.at) * 2. / period) as u32 % 2 == 0 { 1. } else { -1. }
}

/// Between two cameras; `None` is the battle's own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub from: Option<Shot>,
    pub to: Option<Shot>,
    pub k: f32,
    pub ease: u32,
    /// The share of the way the step goes from the view that stands (Diamond's `rate` in 100, BUG-5e1a7c4e); 1: all of it.
    pub part: f32,
    /// The degrees the view before and the view now are turned (`camera_pan`, `camera_orbit`); a new view starts unturned.
    pub turn_from: [f32; 2],
    pub turn_to: [f32; 2],
    /// The Pokemon the view before and the view now look at (`camera_look_at`); a new view looks where it says.
    pub aim_from: Option<usize>,
    pub aim_to: Option<usize>,
    /// The metres the user stood up to when the view before and the view now were placed (`hop`): a view placed by its ground point
    /// is that much higher.
    pub lift: [f32; 2],
    /// The first frame of the step in hand (0 before any), and whether that step turns or aims the view that stands rather than
    /// placing one (`camera_pan`, `camera_orbit`, `camera_look_at`).
    pub since: f32,
    pub turns: bool,
    /// Whether the view before was placed at once on the step's own first frame (a cut): a glide then starts from it, not from the
    /// view last drawn, which never showed it.
    pub cut: bool,
}

impl Camera {
    /// The turn at share `k` of the way (the angle glides, not the places).
    pub fn turn(&self, k: f32) -> [f32; 2] {
        std::array::from_fn(|i| self.turn_from[i] + (self.turn_to[i] - self.turn_from[i]) * k)
    }
}

/// The look point on its way from the Pokemon the view before looked at (`from`; none: its own point) to the one now.
pub fn aimed_look(look: [f32; 3], from: Option<[f32; 3]>, to: Option<[f32; 3]>, k: f32) -> [f32; 3] {
    let (from, to) = (from.unwrap_or(look), to.unwrap_or(look));
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * k)
}

/// The view `eye`, `look` turned about the upright: by `pan` degrees the look point goes round the eye, toward the side `target` stands
/// on; by `orbit` degrees the eye goes round the look point (its sign as the file says it).
pub fn turned_view(eye: [f32; 3], look: [f32; 3], target: [f32; 3], [pan, orbit]: [f32; 2]) -> ([f32; 3], [f32; 3]) {
    // About y by `degrees`: ahead (+z) goes toward +x.
    let round = |v: [f32; 3], degrees: f32| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        [cos * v[0] + sin * v[2], v[1], cos * v[2] - sin * v[0]]
    };
    let from = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| a[i] - b[i]) };
    let to = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| a[i] + b[i]) };
    let (ahead, toward) = (from(look, eye), from(target, eye));
    let side = if ahead[2] * toward[0] - ahead[0] * toward[2] < 0. { -1. } else { 1. };
    let look = if pan != 0. { to(eye, round(ahead, pan * side)) } else { look };
    let eye = if orbit != 0. { to(look, round(from(eye, look), orbit)) } else { eye };
    (eye, look)
}

/// How far a step is along its way at share `k` of its time, by its ease number (design/move-easings-1231.md). 1 to 15 go in
/// threes, slow first, fast first, both ends, each three steeper: sine, square, cube, fourth, fifth power. 5, 7, 8, 9 and 11 are
/// measured on the games' own films; the rest is A READING by that order (no file names the numbers). 16 and up are not known: a
/// smooth step.
pub fn eased(ease: u32, k: f32) -> f32 {
    let slow = |k: f32| match (ease - 1) / 3 {
        0 => 1. - (k * std::f32::consts::FRAC_PI_2).cos(),
        family => k.powi(family as i32 + 1),
    };
    match ease {
        0 => k,
        1..=15 => match (ease - 1) % 3 {
            0 => slow(k),
            1 => 1. - slow(1. - k),
            _ if k < 0.5 => slow(2. * k) / 2.,
            _ => 1. - slow(2. - 2. * k) / 2.,
        },
        _ => k * k * (3. - 2. * k),
    }
}

/// How far step `s` is at `frame`, whose change runs over `over` frames from it: by its ease number; no time given, at once.
fn share(s: &Step, frame: f32, over: f32) -> f32 {
    if over > 0. { eased(s.ease, ((frame - s.at) / over).clamp(0., 1.)) } else { 1. }
}

/// One picture's own place on its card, as Let's Go's programs take it: how often it lies across and down, its slide a frame,
/// where it starts and how far either way of that chance puts it (one number a particle).
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default)]
pub struct Place {
    pub times: [f32; 2],
    pub slide: [f32; 2],
    pub at: [f32; 2],
    pub chance: [f32; 2],
    /// What `times` gains a frame, and by chance.
    pub times_step: [f32; 2],
    pub times_chance: [f32; 2],
    /// Radians: a frame, at start, by chance.
    pub turn: [f32; 3],
    /// How often the made picture holds the file's across and down: it lies about the first copy's middle.
    pub copies: [f32; 2],
}

impl Default for Place {
    fn default() -> Self {
        Place { times: [1.; 2], slide: [0.; 2], at: [0.; 2], chance: [0.; 2], times_step: [0.; 2], times_chance: [0.; 2], turn: [0.; 3], copies: [1.; 2] }
    }
}

/// How the three pictures of `places` lie at `age` frames on a card whose particle drew `chance` (0 to 1), as `laid` tells it, and
/// how far each is turned:
/// each about the card's middle, its place taken away. `wraps` (`Picture::wraps`): a mirrored or repeated picture's place is kept
/// within two pictures, a clamped one's runs out.
pub fn placed(places: &[Place], age: f32, chance: f32, wraps: [f32; 6]) -> ([[f32; 4]; 3], [f32; 3]) {
    let of = |k: usize| places.get(k).copied().unwrap_or_default();
    let lie = std::array::from_fn(|k| {
        let p = of(k);
        let times: [f32; 2] = std::array::from_fn(|a| p.times[a] + p.times_chance[a] * (1. + chance) + p.times_step[a] * age);
        let at: [f32; 2] = std::array::from_fn(|a| {
            let from = (0.5 - 0.5 * times[a] - (p.at[a] + p.chance[a] * (1. - 2. * chance) + p.slide[a] * age)) / p.copies[a];
            if wraps[2 * k + a] == 1. || wraps[2 * k + a] == 2. { from.rem_euclid(2.) } else { from }
        });
        [times[0], times[1], at[0], at[1]]
    });
    let turn = std::array::from_fn(|k| {
        let [frame, start, by_chance] = of(k).turn;
        (frame * age + start + by_chance * (1. + chance)).rem_euclid(std::f32::consts::TAU)
    });
    (lie, turn)
}

/// How the first two pictures of `slide` lie at `age` frames: `[times across, times down, slid across, slid down]`, the slide kept
/// within two pictures, so that a mirrored wrap comes round as well as a repeated one.
pub fn laid(slide: &[[f32; 4]], age: f32) -> [[f32; 4]; 2] {
    laid_from(slide, &[], [2.; 4], age)
}

/// `laid`, each picture read from its own start in `at`. `wraps` (as `Picture::wraps` gives them): a mirrored or repeated place
/// is kept within two pictures, a clamped one is left where it is (folded, a start of -0.7 read the full edge).
pub fn laid_from(slide: &[[f32; 4]], at: &[[f32; 2]], wraps: [f32; 4], age: f32) -> [[f32; 4]; 2] {
    std::array::from_fn(|i| {
        let [across, down, x, y] = slide.get(i).copied().unwrap_or([1., 1., 0., 0.]);
        let [from_x, from_y] = at.get(i).copied().unwrap_or([0.; 2]);
        let kept = |place: f32, wrap: f32| if wrap == 1. || wrap == 2. { place.rem_euclid(2.) } else { place };
        [across, down, kept(x * age + from_x, wraps[2 * i]), kept(y * age + from_y, wraps[2 * i + 1])]
    })
}

/// A fall's water box for its cards: [fall x0, x1, pool x0, x1], [z north, foot, south, 0], [level, high, 1, 0], where the zone is drawn.
/// With the last number 1 the box cuts, [x0, x1, -, -] and [z0, -, z1, -] (`ss_anne_scene::sheets_held`).
pub type Water = [[f32; 4]; 3];

/// One particle as it is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Sprite {
    /// The box of water a fall's card is held to (`made_material::water_share`), none for every other particle.
    pub water: Option<Water>,
    pub file: String,
    pub emitter: usize,
    pub pos: [f32; 3],
    /// Metres across and up.
    pub size: [f32; 2],
    /// A mesh's third size, along its own z.
    pub deep: f32,
    pub rgba: [f32; 4],
    /// The cell of the picture's sheet.
    pub cell: u32,
    /// The cell of the second picture's sheet, where a mesh wears one apart.
    pub worn_cell: u32,
    pub turn: f32,
    pub blend: Blend,
    /// The colour of the picture's dark parts, where it is another one.
    pub second: Option<[f32; 3]>,
    pub combine: Combine,
    /// Its colours are screen values: they are put together with the picture as they are said, then made linear light.
    pub screen: bool,
    /// A stretched particle: the way it flies in the world, one long (none: it stands still).
    pub along: Option<[f32; 3]>,
    /// For a part that lies along its flight: its emitter's own upright and z, turned as its flights are (`made_play::laid_along`).
    pub across: Option<[[f32; 3]; 2]>,
    /// A mesh with a whole start turn: radians about x, y and z (z, then x, then y), mirrored as its points are.
    pub turn3: Option<[f32; 3]>,
    /// Its alpha is cut texel by texel (`alpha_cut`).
    pub cut: bool,
    /// Its picture wears away (`alpha_erode`): how many times what is left is taken, and the alpha that then multiplies it.
    pub erode: Option<[f32; 2]>,
    /// Drawn with no depth test (`through`).
    pub through: bool,
    /// Where its particle file stands, where that file holds a stretched mesh: the place its parts are ordered at in the draw.
    pub file_place: Option<[f32; 3]>,
    /// Let's Go: the body its set is placed on (the `who` of the set's latest `particle_place`), and the set's turn (the frame its
    /// step starts, the step's place in the file). A part that tests no depth is painted by this turn (`lifts`). None: a set placed on
    /// no body, or before the lens.
    pub turn_of: Option<(usize, u32, u32)>,
    /// A mesh's fade by the view angle (`view_fade_at`), done by its program.
    pub view_fade: Option<[f32; 2]>,
    /// A bent part's strength now (`bend_share` of its life).
    pub bend: f32,
    /// Added to the finished colour (r, g, b) and alpha.
    pub plus: [f32; 4],
    /// Its places are the lens's own (x right, y up, z ahead of the camera), not the world's (`before_lens`), seen through the
    /// screen lens of 30 degrees whatever the shot's (a `view` card keeps its share by itself).
    pub lens: bool,
    /// A card of Brilliant Diamond's screen: its places and sizes are a view 200 cm tall, the middle at 0, not metres of a space.
    pub view: bool,
    /// A screen card while the move's stencil is on: behind the Pokemon, where the back colour lies.
    pub behind: bool,
    /// A trail: its points in the world from head to tail with their colours; `size[0]` is its width. Empty: a particle.
    pub strip: Vec<([f32; 3], [f32; 4])>,
    /// A strip whose points are not all as wide: each point's width (empty: all `size[0]`).
    pub strip_wide: Vec<f32>,
    /// A mesh whose pictures are laid more than once or slide: how each lies now (`laid`).
    pub lie: Option<[[f32; 4]; 2]>,
    /// A dissolve now: (j, k, m), the second colour's alpha, the particle's own.
    pub dissolve: Option<([f32; 3], f32, f32)>,
    /// A card laid apart: how its third picture lies, and how far each of the three is turned (radians).
    pub apart: Option<([f32; 4], [f32; 3])>,
}

impl Sprite {
    /// `rgba` as light: a screen value's colours decoded (values past 1 kept), alpha as it is.
    pub fn linear(&self) -> [f32; 4] {
        let [r, g, b, a] = self.rgba;
        let light = |v: f32| if self.screen { v.max(0.).powf(2.2) } else { v };
        [light(r), light(g), light(b), a]
    }
}

/// Let's Go: the share of its alpha a card keeps `far` units from the lens, none at the first number and whole from the second.
pub fn near_fade_at([from, to]: [f32; 2], far: f32) -> f32 {
    ((far - from) / (to - from).max(1e-6)).clamp(0., 1.)
}

/// What is left of a part whose face stands `facing` to the eye (1 square on, 0 edge on): a smooth step from the first number
/// to the second (`made_material` does the same for a mesh).
pub fn view_fade_at([first, second]: [f32; 2], facing: f32) -> f32 {
    let t = ((facing - first) / (second - first)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// The share of the second colour a program adds by the rim (`Emitter::lit_rim`: from, to, power, strength), `facing` being how
/// squarely the surface is to the eye: nothing face on, the whole strength edge on.
pub fn rim_at([from, to, power, strength]: [f32; 4], facing: f32) -> f32 {
    strength * (1. - view_fade_at([from, to], facing)).powf(power)
}

/// A number from 0 to 1 that is the same for the same particle every frame.
fn roll(a: u32, b: u32, c: u32, d: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77) ^ c.wrapping_mul(0xC2B2_AE3D) ^ d.wrapping_mul(0x27D4_EB2F);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x >> 8) as f32 / 16_777_216.
}

/// How far `age` frames carry a particle that keeps `keep` of its speed each frame: per unit of the speed it starts with, and per
/// unit added to its speed each frame.
fn travel(keep: f32, age: f32) -> (f32, f32) {
    if keep <= 0. || keep >= 1. {
        return (age, (age * (age - 1.) * 0.5).max(0.));
    }
    let run = (1. - keep.powf(age)) / (1. - keep);
    (run, (age - run) / (1. - keep))
}

/// The mean of the keys' value from 0 to share `t` (1 where there are no keys): straight from key to key.
fn mean_to(keys: &[[f32; 2]], t: f32) -> f32 {
    if keys.is_empty() {
        return 1.;
    }
    let t = t.clamp(0., 1.);
    if t <= 0. {
        return at_keys(keys, 0., 1, 1.);
    }
    let cuts = std::iter::once(0.).chain(keys.iter().map(|k| k[0]).filter(|at| *at > 0. && *at < t)).chain([t]).collect::<Vec<_>>();
    cuts.windows(2).map(|w| (w[1] - w[0]) * at_keys(keys, (w[0] + w[1]) * 0.5, 1, 1.)).sum::<f32>() / t
}

/// How far a fall said by the frame has taken a particle born at `born` (frames since its effect began) by `age`: frame by
/// frame, the speed keeping `keep` of itself (the drag); a part of a frame at the end straight between.
fn fallen_by(keys: &[[f32; 4]], keep: f32, born: f32, age: f32) -> [f32; 3] {
    let keep = if keep > 0. && keep < 1. { keep } else { 1. };
    let (mut speed, mut gone) = ([0f32; 3], [0f32; 3]);
    let (whole, part) = (age.max(0.).floor() as u32, age.max(0.).fract());
    for j in 0..=whole {
        let share = if j == whole { part } else { 1. };
        for a in 0..3 {
            gone[a] += speed[a] * share;
            speed[a] = speed[a] * keep + at_keys(keys, born + j as f32, a + 1, 0.);
        }
    }
    gone
}

/// How far a fall of 1 a frame has taken a particle of `age`: frame by frame (`travel`), or as a program that works it out
/// itself has it, over the frames as a whole.
fn fallen(keep: f32, age: f32, whole: bool) -> f32 {
    if !whole {
        travel(keep, age).1
    } else if keep <= 0. || keep >= 1. {
        age * age * 0.5
    } else {
        (age - (keep.powf(age) - 1.) / keep.ln()) / (1. - keep)
    }
}

/// The point of a `points` shape the particle of chance `r` (0 to 1) takes, and its way out; the middle where it has none.
fn point_of(points: &[[f32; 6]], r: f32) -> ([f32; 3], [f32; 3]) {
    let at = ((r * points.len() as f32) as usize).min(points.len().saturating_sub(1));
    let Some(p) = points.get(at) else { return ([0.; 3], [0.; 3]) };
    ([p[0], p[1], p[2]], [p[3], p[4], p[5]])
}

/// Which one born of its loop a particle is, from 0 up, by the number `births` gave it (`count` to a wave; a later burst's and
/// one born by rate or by the way gone count from their own first).
/// Where on a circle in equal parts the particle `index` stands, as a share of the circle. `turner` gives whose chances it takes.
fn part_turn(e: &Emitter, handle: u32, turner: impl Fn(u32) -> u32, index: u32) -> f32 {
    let count = (e.count.round() as u32).max(1);
    let by_chance = |d: u32, of: u32| roll(handle, turner(d), of, d);
    let part = match e.parts_pick.as_str() {
        "chance" => ((by_chance(45, index) * e.parts as f32) as u32).min(e.parts - 1),
        "next" => born_number(index, count) % e.parts,
        _ => index % e.parts,
    };
    let mut share = part as f32 / e.parts as f32;
    let start = e.parts_start == "chance";
    if start {
        // (one for the whole burst)
        share += by_chance(46, index - born_number(index, count) % count);
    }
    share += (by_chance(47, index) - 0.5) * 2. * e.parts_scatter / std::f32::consts::TAU;
    if start || e.parts_scatter != 0. { share.rem_euclid(1.) } else { share }
}

/// Where on a line in equal parts the particle born `born`th stands, as a share of the line: the next part up, or the one its
/// `chance` gives; a line of one part has it at its middle.
fn line_share(e: &Emitter, born: u32, chance: f32) -> f32 {
    if e.line_parts == 1 {
        return 0.5;
    }
    let part = if e.parts_pick == "chance" { ((chance * e.line_parts as f32) as u32).min(e.line_parts - 1) } else { born % e.line_parts };
    part as f32 / (e.line_parts - 1) as f32
}

fn born_number(index: u32, count: u32) -> u32 {
    let n = index % 100_000;
    match n {
        0..50_000 => n / 1009 * count + n % 1009,
        70_000.. => n - 70_000,
        _ => n % 1009,
    }
}

/// Which way the part of a ball's arc lies about straight ahead: 1 as a circle's and a disc's (the maker's reading of the arc's
/// middle), -1 the other half, should a film of the real game show the balls coming from behind (a reading either way).
const BALL_ARC_SIDE: f32 = 1.;

/// Where on an emitter's shape a particle is born, in shares of the radius per axis, and the way it flies from there. `r` are its
/// own numbers from 0 to 1.
fn birth(shape: &str, arc: f32, from: f32, hollow: f32, r: [f32; 4]) -> ([f32; 3], [f32; 3]) {
    let (up, turn) = (r[0] * 2. - 1., r[1]);
    let round = turn * std::f32::consts::TAU;
    let flat = (1. - up * up).max(0.).sqrt();
    let any = [flat * round.cos(), up, flat * round.sin()];
    let angle = from + turn * if arc > 0. { arc } else { std::f32::consts::TAU };
    let level = [angle.sin(), 0., angle.cos()];
    let side = |v: f32| v * 2. - 1.;
    let times = |v: [f32; 3], k: f32| v.map(|c| c * k);
    // A ball and a sphere are born within their arc where the file says where it starts (a start of 0 is not said).
    let ball = if arc > 0. && from != 0. { [flat * angle.sin(), up, BALL_ARC_SIDE * flat * angle.cos()] } else { any };
    match shape {
        "point" => ([0.; 3], any),
        "circle" => (level, level),
        // (a disc with a hole: evenly over the ring that is left)
        "disc" => (times(level, (hollow * hollow + (1. - hollow * hollow) * r[2]).sqrt()), level),
        "sphere" => (times(ball, shell(hollow, r[2])), ball),
        "hemisphere" => {
            let up = [any[0], any[1].abs(), any[2]];
            (times(up, shell(hollow, r[2])), up)
        }
        "cylinder" => ([level[0], side(r[3]), level[2]], level),
        "drum" => ([level[0] * r[2].sqrt(), side(r[3]), level[2] * r[2].sqrt()], level),
        "box" | "block" => ([side(r[1]), side(r[2]), side(r[3])], any),
        // Brilliant Diamond's box and edge: the way along the shape's own z, and y.
        "block_z" => ([side(r[1]), side(r[2]), side(r[3])], [0., 0., 1.]),
        "line_y" => ([side(r[2]), 0., 0.], [0., 1., 0.]),
        "line" => ([side(r[2]), 0., 0.], any),
        // Let's Go's: its length is along the emitter's own z.
        "line_z" => ([0., 0., side(r[2])], any),
        "ball" | "" => (times(ball, r[2].cbrt()), ball),
        _ => (times(any, r[2].cbrt()), any),
    }
}

/// Brilliant Diamond's sphere and ball with an arc, a READING of Unity's: the arc runs about the shape's own z from +x toward
/// +y (x turned over here, as every place is), ahead of the shape's turn.
fn birth_about_z(shape: &str, arc: f32, hollow: f32, r: [f32; 4]) -> ([f32; 3], [f32; 3]) {
    let up = r[0] * 2. - 1.;
    let flat = (1. - up * up).max(0.).sqrt();
    let (sin, cos) = (r[1] * arc).sin_cos();
    let way = [-flat * cos, flat * sin, up];
    let far = if shape == "sphere" { shell(hollow, r[2]) } else { r[2].cbrt() };
    (way.map(|c| c * far), way)
}

/// How far from the middle of a ball a particle is born, as a share of its radius: on its surface where nothing is said
/// (`hollow` 0 or 1), else anywhere in the shell from `hollow` out, evenly by volume.
fn shell(hollow: f32, chance: f32) -> f32 {
    if hollow <= 0. || hollow >= 1. {
        return 1.;
    }
    let inner = hollow * hollow * hollow;
    (inner + (1. - inner) * chance).cbrt()
}

/// Where in a donut's tube a particle is born (`tube` as a share of the ring's radius), and the way it flies: out of the tube.
fn donut(arc: f32, tube: f32, r: [f32; 4]) -> ([f32; 3], [f32; 3]) {
    let round = r[1] * if arc > 0. { arc } else { std::f32::consts::TAU };
    let (up, out) = (r[0] * std::f32::consts::TAU).sin_cos();
    let way = [round.sin() * out, up, round.cos() * out];
    let k = tube * r[2].sqrt();
    ([round.sin() + way[0] * k, up * k, round.cos() + way[2] * k], way)
}

/// Where in a cone's mouth a particle is born, in shares of the radius, and the way it flies: further from the middle leans
/// further out, the edge by the whole angle. The mouth faces +z.
fn cone(arc: f32, angle: f32, hollow: f32, r: [f32; 4]) -> ([f32; 3], [f32; 3]) {
    let turn = r[1] * if arc > 0. { arc } else { std::f32::consts::TAU };
    let inner = (hollow * hollow).min(1.);
    let out = (inner + (1. - inner) * r[2]).sqrt();
    let (sin, cos) = turn.sin_cos();
    let (lean_sin, lean_cos) = (angle * out).sin_cos();
    ([cos * out, sin * out, 0.], [cos * lean_sin, sin * lean_sin, lean_cos])
}

/// A way of length one inside the cap about `way`: its cosine uniform from 1 - `angle` / 90 to 1 (90 a half ball, 180 every way),
/// its turn about `way` by chance (the law of the engine's family, a reading). No way, none.
fn spread_about(way: [f32; 3], angle: f32, chance: [f32; 2]) -> [f32; 3] {
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let one = |v: [f32; 3]| {
        let long = v.iter().map(|a| a * a).sum::<f32>().sqrt();
        v.map(|a| if long > 0. { a / long } else { 0. })
    };
    let ahead = one(way);
    if ahead == [0.; 3] {
        return way;
    }
    let side = one(cross(ahead, if ahead[0].abs() < 0.9 { [1., 0., 0.] } else { [0., 1., 0.] }));
    let third = cross(ahead, side);
    let cos = 1. - chance[0] * (angle / 90.).min(2.);
    let sin = (1. - cos * cos).max(0.).sqrt();
    let (s, c) = (chance[1] * std::f32::consts::TAU).sin_cos();
    std::array::from_fn(|i| ahead[i] * cos + (side[i] * c + third[i] * s) * sin)
}

/// `v` turned about z, then x, then y (radians), as Unity turns a shape.
fn tilted(v: [f32; 3], [x, y, z]: [f32; 3]) -> [f32; 3] {
    let (s, c) = z.sin_cos();
    let v = [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]];
    let (s, c) = x.sin_cos();
    let v = [v[0], v[1] * c - v[2] * s, v[1] * s + v[2] * c];
    let (s, c) = y.sin_cos();
    [v[0] * c + v[2] * s, v[1], v[2] * c - v[0] * s]
}

/// `v` turned about x, then y, then z (radians): an emitter's keyed turn, in the order the maker says its fixed one in
/// (MEGAHORN's horn, BUG-5e1a7c1a: z first, it lay level).
fn turned_xyz(v: [f32; 3], [x, y, z]: [f32; 3]) -> [f32; 3] {
    tilted(tilted(tilted(v, [x, 0., 0.]), [0., y, 0.]), [0., 0., z])
}

/// The value of keys `[time, value..]` at `t`, held before the first and after the last.
fn at_keys<const N: usize>(keys: &[[f32; N]], t: f32, value: usize, none: f32) -> f32 {
    let Some(first) = keys.first() else { return none };
    if t <= first[0] {
        return first[value];
    }
    for pair in keys.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if t <= b[0] {
            let k = if b[0] > a[0] { (t - a[0]) / (b[0] - a[0]) } else { 1. };
            return a[value] + (b[value] - a[value]) * k;
        }
    }
    keys[keys.len() - 1][value]
}

/// A picture's lie [times across, times down, slid across, down] moved about the middle of what wears it, each way its edge is
/// drawn out (`clamped`): laid from the corner, a disc sat to one side of its card.
pub fn about_middle([x, y, across, down]: [f32; 4], clamped: [bool; 2]) -> [f32; 4] {
    [x, y, across + if clamped[0] { (1. - x) * 0.5 } else { 0. }, down + if clamped[1] { (1. - y) * 0.5 } else { 0. }]
}

/// Where a mesh ring's second picture lies: one that is clamped is laid about the ring's middle, as a bent part's mask is (from the
/// edge, a picture laid many times over shows its last column alone). `wraps`: as `Picture::wraps` gives them. `said`: the row's own
/// places (`slide_at`): a row that says where its reading starts has been laid about the middle by the converter, and is not moved again.
pub fn second_lie(slid: [f32; 4], wraps: [f32; 4], ring: bool, said: &[[f32; 2]]) -> [f32; 4] {
    if !ring || !said.is_empty() {
        return slid;
    }
    about_middle(slid, [wraps[2] == 3., wraps[3] == 3.])
}

/// The colour of a bent part with two colours: the scene `seen` through it and its picture's colour, taken from `second` to
/// `first` (`BEND_WGSL` does the same).
pub fn bend_colour(seen: [f32; 3], picture: [f32; 3], first: [f32; 3], second: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| second[i] + (seen[i] + picture[i]) * (first[i] - second[i]))
}

/// Where the second picture is read when the first shifts it (0x908 = 2): the map's red and green about their middles times the
/// emitter's strength, `share` of it now, in shares of the picture read (`made_material` does the same).
pub fn shifted([u, v]: [f32; 2], [red, green]: [f32; 2], own: [f32; 2], share: f32) -> [f32; 2] {
    [u + (red * 2. - 1.) * own[0] * share, v + (green * 2. - 1.) * own[1] * share]
}

/// A bent part's strength at share `t` of its life (its keys; none: whole).
pub fn bend_share(keys: &[[f32; 2]], t: f32) -> f32 {
    at_keys(keys, t, 1, 1.)
}

/// What is left of a part's alpha at `frame`: a part marked to fade at a stop (`fade_out` frames) is gone that long after its stop.
pub fn stop_fade(fade_out: Option<f32>, stopped: Option<f32>, frame: f32) -> f32 {
    match (fade_out, stopped) {
        (Some(over), Some(at)) if frame >= at => if over > 0. { (1. - (frame - at) / over).clamp(0., 1.) } else { 0. },
        _ => 1.,
    }
}

/// Where a bending part's mask is read: at the mesh's second places where its program reads the second picture there.
pub fn bend_mask_place(first: [f32; 2], second: [f32; 2], places: &[u32]) -> [f32; 2] {
    if places.contains(&1) { second } else { first }
}

/// What thins a bending mesh at a point: the point's own alpha where the mesh holds one, else a card's round falloff.
pub fn bend_edge(round: f32, point_alpha: Option<f32>) -> f32 {
    point_alpha.unwrap_or(round)
}

/// How far from a pixel the scene is read for a bent part, as shares of the picture's width and height (across to the right, down):
/// by the map's red and green about their middle. Let's Go (`reach` above 0): `reach x own x strength` units of its world at the
/// part's distance (`distance` in metres, 100 units each), times the map's alpha and the mask. Its program's sum; that green pushes
/// DOWN the picture is a reading. No reach: Brilliant Diamond's, a quarter of the picture at full strength (`mask`: its falloff).
/// The shader (`made_material::BEND_WGSL`) does the same.
pub fn bend_shift([red, green]: [f32; 2], own: [f32; 2], strength: f32, map_alpha: f32, mask: f32, reach: f32, distance: f32) -> [f32; 2] {
    if reach > 0. {
        let k = reach * strength * map_alpha * mask / (distance.max(0.01) * 100.);
        return [(red * 2. - 1.) * own[0] * k, (green * 2. - 1.) * own[1] * k];
    }
    let k = strength * mask * 0.25;
    [(red - 0.5) * own[0] * k, (green - 0.5) * own[1] * k]
}

/// Where an emitter's own movement has it `age` frames from its start: even between keys, the first before them and the
/// last after (a path marked to go round again is not: a reading).
fn along_path(path: &[[f32; 4]], age: f32) -> [f32; 3] {
    let place = |k: &[f32; 4]| [k[1], k[2], k[3]];
    let Some(after) = path.iter().position(|k| k[0] > age) else { return path.last().map_or([0.; 3], place) };
    if after == 0 {
        return place(&path[0]);
    }
    let (a, b) = (path[after - 1], path[after]);
    let k = (age - a[0]) / (b[0] - a[0]);
    std::array::from_fn(|i| a[i + 1] + (b[i + 1] - a[i + 1]) * k)
}

impl Emitter {
    /// How long one of its particles is drawn, in its lives.
    /// How long past its birth a particle is still looked for.
    fn keep(&self) -> f32 {
        if self.endless { f32::INFINITY } else { self.life_over.iter().fold(self.life, |most, k| most.max(k[1])) * self.stays() }
    }

    /// How long a particle born at `t`, the frames since its effect began, lives before its own chance.
    fn life_at(&self, t: f32) -> f32 {
        at_keys(&self.life_over, t, 1, self.life)
    }

    fn stays(&self) -> f32 {
        1. + self.trail.as_ref().filter(|t| !t.dies).map_or(0., |t| t.life)
    }
}

/// The particles fired by the way an emitter has gone, one each time it has gone another `1 / per_unit` units, as
/// (their number, when born). `at` gives where the emitter stands at a frame, `size` how large its set is made then: the way is
/// measured in the set's own space (BUG-5e1a7caf), so a set at twice its size has gone half as far.
#[allow(clippy::too_many_arguments)]
fn trail(e: &Emitter, start: f32, frame: f32, last: f32, at: &dyn Fn(f32) -> [f32; 3], size: &dyn Fn(f32) -> [f32; 3], keep: f32, pace: f32) -> Vec<(u32, f32)> {
    let mut out = Vec::new();
    let end = frame.min(last.max(start));
    let end = if e.again { end } else { end.min(start + e.duration) };
    if e.per_unit <= 0. || end <= start {
        return out;
    }
    let (mut before, mut was, mut gone, mut fired) = (start, at(start), 0., 0u32);
    while before < end {
        // A file that holds the way between two words counts it once a picture of the game (`pace` move frames, as the tables
        // go: BUG-5e1a7bf6), on the move's whole pictures; one not finished bears nothing yet (D-2367).
        let now = if e.way[1] > 0. { ((before / pace + 1e-4).floor() + 1.) * pace } else { (before + 1.).min(end) };
        if now > end {
            break;
        }
        let (there, large) = (at(now), size(now));
        let mut moved = (0..3).map(|i| ((there[i] - was[i]) / if large[i].abs() > 1e-4 { large[i] } else { 1. }).powi(2)).sum::<f32>().sqrt() / UNIT;
        // The file holds the way counted in a picture between two words (D-2332); what is born of it lies along the picture's whole way.
        // One that stands still counts its least (BUG-5e1a7caf).
        if e.way[1] > 0. {
            moved = moved.max(e.way[0]).min(e.way[1]);
        }
        let way = moved * e.per_unit;
        while (fired as f32) + 1. <= gone + way + 1e-3 && (fired as usize) < 10 * MOST {
            let born = before + (now - before) * ((fired as f32 + 1. - gone) / way).clamp(0., 1.);
            if frame - born < keep {
                out.push((90_000 + fired, born));
            }
            fired += 1;
        }
        (before, was, gone) = (now, there, gone + way);
    }
    // (a full part's new particle takes the oldest's place: the newest `room` are left)
    if e.room > 0 {
        out.retain(|&(n, _)| n - 90_000 + e.room >= fired);
    }
    out
}

/// The particles an emitter that starts at `start` has fired by `frame` and that may still live, as (their number, when born).
/// Nothing is fired after `last`.
/// The turn `turn` (what it makes of a vector) as the angles `[x, y, z]` a sprite hands on: turned about z, then x, then y
/// (`tilted`). Where x stands straight up or down, the whole turn about the upright is said by y.
fn euler_yxz(turn: impl Fn([f32; 3]) -> [f32; 3]) -> [f32; 3] {
    let [right, up, ahead] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]].map(turn);
    let x = (-ahead[1]).clamp(-1., 1.).asin();
    if ahead[1].abs() > 0.999_999 {
        return [x, (-right[2]).atan2(right[0]), 0.];
    }
    [x, ahead[0].atan2(ahead[2]), right[1].atan2(up[1])]
}

fn births(e: &Emitter, start: f32, frame: f32, last: f32, keep: f32) -> Vec<(u32, f32)> {
    let cycle = if e.again && e.duration > 0. { e.duration } else { f32::INFINITY };
    // (a prewarmed loop began a loop and a life before it was asked for)
    let start = if e.prewarm && cycle.is_finite() { start - e.duration - keep } else { start };
    let until = frame.min(last.max(start));
    let mut out = Vec::new();
    // A count said by the frame: each firing bears the whole numbers the running sum passes, from the first firing on.
    let keyed = !e.count_over.is_empty();
    let (mut sum, mut borne) = (0f64, 0u32);
    let mut c = if cycle.is_finite() && !keyed { ((frame - start - keep) / cycle).floor().max(1.) as u32 - 1 } else { 0 };
    loop {
        let base = if c == 0 { start } else { start + c as f32 * cycle };
        if base > until {
            break;
        }
        let mut fire = |index: u32, born: f32, count: u32| {
            if born <= until && frame - born < keep {
                // (the loop's count goes round before the number would pass what holds it: only loops long gone come round)
                out.extend((0..count).map(|i| ((c % 40_000) * 100_000 + index + i, born)));
            }
        };
        if e.count > 0. || keyed || (e.rate <= 0. && e.per_unit <= 0.) {
            let waves = if e.every > 0. { (e.duration.max(1.) / e.every).ceil() as u32 } else { 1 };
            for wave in 0..waves {
                let born = base + wave as f32 * e.every.max(0.);
                let count = if !keyed {
                    (e.count.round() as u32).max(1)
                } else if born > until {
                    0
                } else {
                    sum += f64::from(at_keys(&e.count_over, born - start + e.delay, 1, e.count).max(0.));
                    let count = (sum + 1e-4).floor() as u32 - borne;
                    borne += count;
                    count
                };
                fire(wave * 1009, born, count);
            }
        }
        for (b, [at, count]) in e.more_bursts.iter().enumerate() {
            fire(50_000 + b as u32 * 1009, base + at, count.round() as u32);
        }
        if e.rate > 0. {
            for k in 0..(e.duration * e.rate).ceil() as u32 {
                fire(70_000 + k, base + k as f32 / e.rate, 1);
            }
        }
        if !cycle.is_finite() {
            break;
        }
        c += 1;
    }
    out
}

impl Made {
    pub fn parse(text: &str) -> Result<Made, String> {
        let mut made = Made::parse_for(text, 0)?;
        let foe = Made::parse_for(text, 1)?;
        if foe.steps.iter().chain(&made.steps).any(|s| s.user.is_some()) {
            made.foe = Some(Box::new(foe));
        }
        Ok(made)
    }

    /// The files of the move's turns: its own, and the charging turn's where it has one (`move_look::hold_look_files` holds both).
    pub fn turns(&self) -> impl Iterator<Item = &Made> {
        [Some(self), self.charge.as_deref()].into_iter().flatten()
    }

    /// The file that plays a turn of the move: the charging turn of a two-turn move has its own, and keeps our look without one.
    pub fn turn(&self, charging: bool) -> Option<&Made> {
        if charging { self.charge.as_deref() } else { Some(self) }
    }

    /// The move as the battler who uses it plays it (FireRed's numbers: odd ones are the foe's).
    pub fn fog_drawn(&self, frame: f32) -> bool {
        // The scene's distance fog (`field_fog`: the last of its steps so far; the scene's own again from the move's end on).
        frame >= self.end || self.steps.iter().filter(|s| s.what == "field_fog" && s.at <= frame).last().is_none_or(|s| s.reset != 0 || s.visible != 0)
    }

    /// A move of Let's Go's own files (Brilliant Diamond's are read as its screen's).
    /// The picture from which a model that stood in the hidden user's place is gone: the one the user is back in (BUG-5e1a7c8e:
    /// WITHDRAW's shell and WARTORTLE stood in each other at the cut home, the file ending the shell two frames after). Never, for a
    /// model whose user does not come back while it stands, nor one the user does not place or the file runs on more than three
    /// frames past the return (BUG-5e1a7cb5: LEECH LIFE's fangs stand before the camera, in nobody's place).
    fn cut_home(&self, model: &Step) -> f32 {
        let placed = self.steps.iter().any(|p| p.what == "model_place" && p.handle == model.handle && p.who == 0);
        let user = |shown: bool| self.steps.iter().filter(move |v| v.what == "visible" && v.who == 0 && (v.visible != 0) == shown);
        user(true).filter(|b| placed && model.at < b.at && b.at <= model.to && model.to - b.at <= 3. && user(false).any(|h| h.at < b.at)).map(|b| b.at).fold(f32::INFINITY, f32::min)
    }

    pub fn lets_go(&self) -> bool {
        !self.screen
    }

    pub fn seen_by(&self, user: usize) -> &Made {
        self.foe.as_deref().filter(|_| user & 1 == 1).unwrap_or(self)
    }

    fn parse_for(text: &str, user: u32) -> Result<Made, String> {
        let file: File = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if file.format != 1 {
            return Err(format!("format {}", file.format));
        }
        let Move { game, rate, end, mut steps, hits } = file.made;
        if rate <= 0. || end <= 0. {
            return Err("no length".into());
        }
        // Of records of one frame with two numbers the lower one plays; of two cameras numbered 112 and 113 the nearer one, a
        // stand-in for a choice the files do not show (moves/FORM.md, `variant`). Of a model light's pair the higher one plays: 21
        // comes from nearer the eye than 20 in all five moves with a pair, and Let's Go's SHARPEN shows the camera's side lit (a reading).
        let far = |s: &Step| if matches!(s.what.as_str(), "camera_to" | "camera_spot") && matches!(s.variant, 112 | 113) { (0..3).map(|i| (s.pos[i] - s.look[i]).powi(2)).sum() } else { 0_f32 };
        let lowest: Vec<bool> = steps
            .iter()
            .map(|s| !steps.iter().any(|o| o.what == s.what && o.at == s.at && o.handle == s.handle && o.variant != s.variant && if s.what == "model_light" { o.variant > s.variant } else { (far(o), o.variant) < (far(s), s.variant) }))
            .collect();
        let pair: Vec<Step> = steps.iter().zip(&lowest).filter(|(s, kept)| !**kept && matches!(s.variant, 112 | 113)).map(|(s, _)| s.clone()).collect();
        let mut keep = lowest.into_iter();
        steps.retain(|_| keep.next() == Some(true));
        steps.retain(|s| s.user.is_none_or(|u| u == user));
        let (screen, mut files) = (game == "bdsp", file.files);
        // A child's own delay is not added: its particles are born at its share of its parent's life (BUG-5e1a7c92). Brilliant
        // Diamond's is left as read.
        for e in files.values_mut().flatten().filter(|e| !screen && e.born_of.is_some()) {
            e.delay = 0.;
        }
        for picture in files.values_mut().flatten().filter_map(|e| e.picture.as_mut()) {
            picture.screen = screen;
            for worn in [&mut picture.second, &mut picture.third].into_iter().flatten() {
                worn.screen = screen;
            }
            if let Some(scale) = picture.scale.as_mut() {
                scale.screen = screen;
            }
        }
        Ok(Made { pair, screen, outlives: OUTLIVES, rate, end, steps, hits, marks: file.marks, view: file.view, files, models: file.models, animated: file.animated, states: file.states, looks: file.looks, foe: None, charge: None })
    }

    /// The frames the look of the engine's hit number `turn` plays: the whole move, or a chain attack's window for that hit (the last
    /// window runs to the move's end, and hits past it play it again: a reading of SpecialChainAttakDefine).
    fn span(&self, turn: u8) -> (f32, f32) {
        if self.hits.is_empty() {
            return (0., self.end);
        }
        let i = usize::from(turn).min(self.hits.len() - 1);
        (self.hits[i][0], if i + 1 == self.hits.len() { self.end } else { self.hits[i][1] })
    }

    /// The move's frame `t` seconds into hit `turn`'s look.
    pub fn frame(&self, turn: u8, t: f32) -> f32 {
        self.span(turn).0 + t * self.rate
    }

    pub fn secs(&self, turn: u8) -> f32 {
        let (from, to) = self.span(turn);
        (to - from) / self.rate
    }

    /// When the move lands: the target's own hurt clip, else its first knock back, else its damage.
    pub fn hit_secs(&self, turn: u8) -> f32 {
        let (from, to) = self.span(turn);
        let first = |what: &str| self.steps.iter().find(|s| s.what == what && s.at >= from && s.at <= to).map(|s| s.at);
        let hurt = self.steps.iter().find(|s| s.what == "motion" && s.who == 1 && s.motion == HURT_MOTION && s.at >= from && s.at <= to).map(|s| s.at);
        hurt.or_else(|| first("knock_back")).or_else(|| first("damage")).map_or(self.secs(turn) * 0.6, |f| (f - from) / self.rate)
    }

    /// The clip the move last asked of the user and of the target at a frame of hit `turn`, as (which step, which clip): the game's
    /// clip 16 and a knock back are the hurt, clip 12 the special attack, clip 0 the wait. Other clips by number are not played.
    pub fn clips(&self, turn: u8, frame: f32) -> [Option<(usize, Asked)>; 2] {
        let (from, _) = self.span(turn);
        let mut out = [None; 2];
        for (n, s) in self.steps.iter().enumerate().filter(|(_, s)| s.at >= from && s.at <= frame) {
            let asked = match s.what.as_str() {
                "knock_back" => Asked::Hurt,
                "motion" if s.motion == HURT_MOTION => Asked::Hurt,
                "motion" if s.motion == SPECIAL_MOTION => Asked::Special,
                "motion" if s.motion == 0 => Asked::Wait,
                _ => continue,
            };
            out[s.who.min(1)] = Some((n, asked));
        }
        out
    }

    /// The run the move has asked of its user by a frame of hit `turn`, as (which step, seconds until the last of the user's moves
    /// from there ends). The game's motion 8 is read as the run: only Take Down asks it, ahead of its dash.
    pub fn run(&self, turn: u8, frame: f32) -> Option<(usize, f32)> {
        let (from, to) = self.span(turn);
        let (n, asked) = self.steps.iter().enumerate().rfind(|(_, s)| s.what == "motion" && s.who == 0 && s.motion == RUN_MOTION && s.at >= from && s.at <= frame)?;
        let end = self.steps.iter().filter(|s| s.what == "move_to" && s.who == 0 && s.at >= asked.at && s.at <= to).fold(asked.at, |end, s| end.max(s.to));
        Some((n, (end - asked.at) / self.rate))
    }

    /// Whether the move itself shows the target hurt, so the battle's own hurt clip stands down.
    pub fn hurts_target(&self, turn: u8) -> bool {
        let (from, to) = self.span(turn);
        self.steps.iter().any(|s| s.who == 1 && s.at >= from && s.at <= to && (s.what == "knock_back" || (s.what == "motion" && s.motion == HURT_MOTION)))
    }

    /// How far the target of `move_id` is pushed back at `frame`, in shares of its own size: 0 for a move not in `PUSHES`. Each
    /// `knock_back` on it is a hit: out almost at once, held, and a slide back to its place.
    pub fn push(&self, move_id: &str, turn: u8, frame: f32) -> f32 {
        let Some(&(_, far)) = PUSHES.iter().find(|p| p.0 == move_id) else { return 0. };
        let (from, to) = self.span(turn);
        let at = |s: f32| {
            let back = s - PUSH_OUT - PUSH_HELD;
            if s < 0. { 0. } else if s < PUSH_OUT { s / PUSH_OUT } else if back < 0. { 1. } else { (1. - back / PUSH_BACK).max(0.) }
        };
        let hits = self.steps.iter().filter(|s| s.who == 1 && s.what == "knock_back" && s.at >= from && s.at <= to);
        far * hits.map(|s| at((frame - s.at) / self.rate)).fold(0., f32::max)
    }

    /// When the battle's own hit comes (its sound, the blink, then the bar: FireRed's order), seconds into hit `turn`'s look: when
    /// the hit mark on the target has died. The mark is the last particle of the files that stand on the target by the hit and are
    /// named for a hit, or, with none so named, of all that stand on it; with no file on it, the hit itself. Never past the move's end.
    pub fn blink_secs(&self, turn: u8) -> f32 {
        let (from, to) = self.span(turn);
        let hit = from + self.hit_secs(turn) * self.rate;
        let on_target = |handle: u32| self.steps.iter().any(|p| (p.what == "particle_place" && p.who == 1 || p.what == "particle_spot" && p.spot == 1) && p.handle == handle && p.at <= hit);
        let marks: Vec<(bool, f32)> = self
            .steps
            .iter()
            .filter(|s| s.what == "particle" && s.at >= from && s.at <= hit && on_target(s.handle))
            .filter_map(|s| self.files.get(&s.file).map(|es| (s.file.contains("hit"), s.at + es.iter().map(|e| e.delay + e.duration + e.life).fold(0., f32::max))))
            .collect();
        let named = marks.iter().any(|m| m.0);
        let dead = marks.iter().filter(|m| m.0 || !named).map(|m| m.1).fold(hit, f32::max);
        (dead.min(to.max(hit)) - from) / self.rate
    }

    /// Whether the move's file places the camera anywhere (a `camera_reset` alone places nothing). One that never does is seen
    /// from the battle's home view for its length (D-1725).
    pub fn places_camera(&self) -> bool {
        self.steps.iter().any(|s| matches!(s.what.as_str(), "camera_to" | "camera_spot" | "camera_pos" | "camera_pan" | "camera_orbit" | "camera_look_at"))
    }

    /// Each camera the file places by a Pokemon or a standing place, with the other camera of its pair.
    pub fn cuts(&self) -> Vec<(Shot, Option<Shot>)> {
        let of = |s: &Step| match s.what.as_str() {
            "camera_to" => Some(Shot { who: s.who, node: if s.by_size != 0 { s.node | SIZE } else { s.node }, eye: s.pos, look: s.look, fov: s.fov, own: false, since: s.at, twin: self.twin(s) }),
            "camera_spot" => Some(Shot { who: s.spot.min(2) as usize, node: 0, eye: s.pos, look: s.look, fov: s.fov, own: false, since: s.at, twin: None }),
            _ => None,
        };
        self.steps.iter().filter_map(|s| Some((of(s)?, self.pair.iter().find(|o| o.what == s.what && o.at == s.at).and_then(&of)))).collect()
    }

    /// The frame of the shot `s` where a place record names the same Pokemon and point in it (`Shot::twin`).
    fn twin(&self, s: &Step) -> Option<f32> {
        self.steps.iter().any(|p| p.what.ends_with("_place") && (p.who, p.node, p.at) == (s.who, s.node, s.at)).then_some(s.at)
    }

    /// The metres along the ground from its spot to where the move has put `who` when the shot by it was cut: a shot with no
    /// place record of its own goes from there (BUG-5e1a7cb1; its height is `carried`'s). None for a point sized by a body,
    /// another body than the shot's, or one put back.
    pub fn carried_along(&self, shot: Option<Shot>, who: usize, node: u32, anchor: impl Fn(usize, u32) -> Anchor) -> [f32; 3] {
        let Some(shot) = shot.filter(|s| !s.own && s.twin.is_none() && s.who == who && who < 2) else { return [0.; 3] };
        if node & (SIZE | SHOT) != 0 {
            return [0.; 3];
        }
        let last = self.steps.iter().filter(|s| s.at <= shot.since && (s.what == "move_back_all" || s.who.min(1) == who && matches!(s.what.as_str(), "move_pos" | "move_to" | "move_back"))).max_by(|a, b| a.at.total_cmp(&b.at));
        if !last.is_some_and(|s| matches!(s.what.as_str(), "move_pos" | "move_to")) {
            return [0.; 3];
        }
        let by = self.stage(shot.since, anchor).offset[who];
        [by[0], 0., by[2]]
    }

    /// The metres the target stands raised at `frame` while the move lets it off the ground: a view or a model placed by it then is
    /// placed from where it has got to. A reading of Let's Go's film of SEISMIC TOSS, whose thrown foe is seen from above, on the
    /// globe: from the ground it was at the eye's height, and out of the picture.
    fn carried(&self, frame: f32) -> f32 {
        let off = self.steps.iter().filter(|s| s.what == "float" && s.who == 1 && s.at <= frame).last().is_some_and(|s| s.on != 0);
        if !off {
            return 0.;
        }
        self.stage(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).offset[1][1].max(0.)
    }

    /// The camera on the way of each step that moves it, a quarter at a time, the last a hair ahead of the step's end (where the
    /// next may already stand): a place beside, a pan, an orbit and a look make views no shot of `cuts` names. With each, how far
    /// along its step it is.
    pub fn camera_ways(&self) -> Vec<(Camera, f32)> {
        const MOVES: [&str; 6] = ["camera_to", "camera_spot", "camera_pos", "camera_pan", "camera_orbit", "camera_look_at"];
        self.steps.iter().filter(|s| MOVES.contains(&s.what.as_str()))
            .flat_map(|s| [0.25_f32, 0.5, 0.75, 1.].map(|k| (self.camera(if s.to > s.at { s.at + (s.to - s.at) * k.min(0.999) } else { s.at }), k)))
            .collect()
    }

    /// The camera at a frame: a step that takes no time is a cut.
    pub fn camera(&self, frame: f32) -> Camera {
        let mut now = Camera { from: None, to: None, k: 1., ease: 0, part: 1., turn_from: [0.; 2], turn_to: [0.; 2], aim_from: None, aim_to: None, lift: [0.; 2], since: 0., turns: false, cut: false };
        // (the first frame of the last step that placed the view at once)
        let mut cut_at = None;
        // (how high a user held in the air stood where a view of it was cut in)
        let mut aloft = None;
        for s in self.steps.iter().filter(|s| s.at <= frame) {
            let k = if s.to > s.at { ((frame - s.at) / (s.to - s.at)).clamp(0., 1.) } else { 1. };
            // A pan or an orbit turns whatever view stands, and holds until the next camera step.
            if let Some(i) = ["camera_pan", "camera_orbit"].iter().position(|w| s.what == *w) {
                let mut turn = now.turn_to;
                turn[i] += s.angle;
                now = Camera { from: now.to, to: now.to, k, ease: s.ease, part: 1., turn_from: now.turn_to, turn_to: turn, aim_from: now.aim_to, aim_to: now.aim_to, lift: [now.lift[1]; 2], since: s.at, turns: true, cut: false };
                continue;
            }
            if s.what == "camera_look_at" {
                now = Camera { from: now.to, to: now.to, k, ease: s.ease, part: 1., turn_from: now.turn_to, turn_to: now.turn_to, aim_from: now.aim_to, aim_to: Some(s.who.min(1)), lift: [now.lift[1]; 2], since: s.at, turns: true, cut: false };
                continue;
            }
            let to = match s.what.as_str() {
                "camera_to" => Some(Shot { who: s.who, node: if s.by_size != 0 { s.node | SIZE } else { s.node }, eye: s.pos, look: s.look, fov: s.fov, own: false, since: s.at, twin: self.twin(s) }),
                // From a standing place: the user's (0), the target's (1), between them (2), by the place's own node.
                "camera_spot" => Some(Shot { who: s.spot.min(2) as usize, node: 0, eye: s.pos, look: s.look, fov: s.fov, own: false, since: s.at, twin: None }),
                "camera_reset" => None,
                // Beside (or instead of) the camera before it. With none before it, a place beside is beside the battle's own (a
                // reading: the axes taken are the user's). A place instead of it stands by itself in Brilliant Diamond's files,
                // told from the field's middle as a particle set's is (BUG-5e1a7caa); Let's Go's says nothing we can place.
                "camera_pos" => match now.to {
                    None if self.screen && s.relative == 0 => Some(Shot { who: 2, node: 0, eye: s.pos, look: s.look, fov: s.fov, own: false, since: s.at, twin: None }),
                    Some(was) => {
                        let beside = |a: [f32; 3], b: [f32; 3]| if s.relative != 0 { std::array::from_fn(|i| a[i] + b[i]) } else { b };
                        Some(Shot { eye: beside(was.eye, s.pos), look: beside(was.look, s.look), fov: if s.fov > 0. { s.fov } else { was.fov }, ..was })
                    }
                    None if s.relative != 0 => Some(Shot { who: 0, node: 0, eye: s.pos, look: s.look, fov: s.fov, own: true, since: s.at, twin: None }),
                    None => continue,
                },
                _ => continue,
            };
            // (a record laid beside a shot keeps what the shot was told from, its height too: WITHDRAW's shell left by the top)
            let kept_shot = s.what == "camera_pos" && now.to.is_some_and(|was| !was.own);
            if s.to <= s.at && cut_at != Some(s.at) {
                aloft = None;
            }
            // (stood in the air by a `move_pos`, not raised by a `move_to`: SURF's and WITHDRAW's pictures count no such rise)
            let stood = self.steps.iter().filter(|f| matches!(f.what.as_str(), "move_pos" | "move_to" | "move_back") && f.who == 0 && f.at <= s.at).last().is_some_and(|f| f.what == "move_pos");
            let high = match to {
                Some(_) if kept_shot => now.lift[1],
                Some(t) if s.what == "camera_to" && t.who == 0 && matches!(t.node & !SIZE, 0 | 16) && !t.own => self.hop(s.at, t.look[1] < 0.),
                // A shot placed by a user held in the air counts its height at every point, taken where the view is cut in and
                // held while the body comes down (BUG-5e1a7bb2, FLY: Let's Go's horizon stands still through its sky shot).
                Some(t) if s.what == "camera_to" && t.who == 0 && !t.own && stood => *aloft.get_or_insert_with(|| self.stage(s.at, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).offset[0][1].max(0.)),
                Some(t) if s.what == "camera_to" && t.who == 1 && !t.own => self.carried(s.at),
                _ => 0.,
            };
            // (a cut stays whole whatever its rate says: a pick, not seen)
            let part = if self.screen && s.to > s.at && s.rate > 0. { s.rate / 100. } else { 1. };
            now = Camera { from: now.to, to, k, ease: s.ease, part, turn_from: now.turn_to, turn_to: [0.; 2], aim_from: now.aim_to, aim_to: None, lift: [now.lift[1], high], since: s.at, turns: false, cut: cut_at == Some(s.at) };
            if s.to <= s.at {
                cut_at = Some(s.at);
            }
        }
        now
    }

    /// The metres the user stands raised at `frame` by a `move_to` of its own height (never under the ground: a body that sinks takes
    /// no view with it). In a move that floats the user a view is counted from the ground, as told, unless it aims `under` its point:
    /// from the ground that looks into the floor, so it is told from the raised body (a reading: WITHDRAW, BUG-5e1a7c58).
    fn hop(&self, frame: f32, under: bool) -> f32 {
        if !under && self.steps.iter().any(|s| s.what == "float" && s.who == 0) {
            return 0.;
        }
        self.stage(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).offset[0][1].max(0.)
    }

    /// The screen's feedback at `frame`; None while it is off (or the move has none). A setting glides from what stood before it
    /// over its frames (a reading).
    pub fn feedback(&self, frame: f32) -> Option<Feedback> {
        let (mut on, mut now) = (false, Feedback::NEUTRAL);
        for s in self.steps.iter().filter(|s| s.at <= frame) {
            match s.what.as_str() {
                "feedback_on" => {
                    if !on || s.visible == 0 {
                        now = Feedback::NEUTRAL;
                    }
                    on = s.visible != 0;
                }
                "feedback" if on => {
                    let k = if s.to > s.at { ((frame - s.at) / (s.to - s.at)).clamp(0., 1.) } else { 1. };
                    let mix = |a: f32, b: f32| a + (b - a) * k;
                    now = Feedback {
                        weight: mix(now.weight, s.weight),
                        zoom: mix(now.zoom, s.zoom),
                        turn: mix(now.turn, s.turn.one()),
                        bright: mix(now.bright, s.bright),
                        contrast: mix(now.contrast, s.contrast),
                        saturation: mix(now.saturation, s.saturation),
                        hue: mix(now.hue, s.hue),
                    };
                }
                _ => {}
            }
        }
        on.then_some(now)
    }

    /// The screen's glow at `frame` as a move sets it: (how much of the move's setting stands over the game's own, its luminance,
    /// its threshold). A setting holds until the next one and glides over its frames; a reset glides back (a reading).
    pub fn glare(&self, frame: f32) -> Option<(f32, f32, f32)> {
        let (mut share, mut set) = (0., (0., 0.));
        for s in self.steps.iter().filter(|s| s.what == "glare" && s.at <= frame) {
            let k = if s.to > s.at { ((frame - s.at) / (s.to - s.at)).clamp(0., 1.) } else { 1. };
            if s.reset != 0 {
                share *= 1. - k;
            } else if share == 0. {
                (share, set) = (k, (s.luminance, s.threshold));
            } else {
                let mix = |a: f32, b: f32| a + (b - a) * k;
                (share, set) = (mix(share, 1.), (mix(set.0, s.luminance), mix(set.1, s.threshold)));
            }
        }
        (share > 0.).then_some((share, set.0, set.1))
    }
    /// How far the screen's colours are turned over at `frame` (`screen_correct`, while `screen_correct_on`).
    pub fn inversion(&self, frame: f32) -> f32 {
        let last = |what: &str| self.steps.iter().filter(|s| s.what == what && s.at <= frame).last();
        if last("screen_correct_on").is_none_or(|s| s.visible == 0) {
            return 0.;
        }
        last("screen_correct").map_or(0., |s| s.inversion.clamp(0., 1.))
    }

    /// The radial blur at `frame`: (the point it spreads from, across and down the picture; how strongly; over how many takes).
    /// None while it is off or does nothing. A setting glides from what stood before it over its frames (a reading, as is the
    /// file's point being counted from the bottom).
    pub fn blur(&self, frame: f32) -> Option<[f32; 4]> {
        let (mut on, mut now) = (false, [0.5, 0.5, 0., 0.]);
        for s in self.steps.iter().filter(|s| s.at <= frame) {
            match s.what.as_str() {
                "blur_on" => {
                    on = s.visible != 0;
                    now = [0.5, 0.5, 0., 0.];
                }
                "blur" if on => {
                    let k = if s.to > s.at { ((frame - s.at) / (s.to - s.at)).clamp(0., 1.) } else { 1. };
                    now = [s.pos[0], 1. - s.pos[1], now[2] + (s.weight - now[2]) * k, s.samples.max(1) as f32];
                }
                _ => {}
            }
        }
        (on && now[2] > 0.).then_some(now)
    }

    /// It has sound steps and not every one has its wave (made where Setup had no decoder or no bank): ours play for those looks.
    pub fn sounds_unmade(&self) -> bool {
        self.steps.iter().any(|s| s.what == "sound" && s.waves.is_empty())
    }

    /// The move's own sounds in hit `turn`'s look, as (seconds in, wave file, whom it is heard from); None unless it has some and every one is made
    /// (our own cues play then).
    pub fn own_sounds(&self, turn: u8) -> Option<Vec<(f32, String, Option<u8>)>> {
        let (from, to) = self.span(turn);
        let mut out = Vec::new();
        for s in self.steps.iter().filter(|s| s.what == "sound" && s.at >= from && s.at <= to) {
            if s.waves.is_empty() {
                return None;
            }
            out.extend(s.waves.iter().map(|w| ((s.at - from) / self.rate, w.clone(), s.heard)));
        }
        Some(out).filter(|o| !o.is_empty())
    }

    /// The game's log lines for hit `turn`'s own waves: the move's sound event, the wave's file and the frame it starts at.
    pub fn wave_lines(&self, move_id: &str, turn: u8) -> Vec<String> {
        let (from, to) = self.span(turn);
        let steps = self.steps.iter().filter(|s| s.what == "sound" && s.at >= from && s.at <= to);
        steps
            .flat_map(|s| {
                s.waves.iter().map(move |w| {
                    let file = w.rsplit(['/', '\\']).next().unwrap_or(w);
                    format!("[move-sound] {move_id}: event {} wave {file} at frame {} ({:.2} s in)", s.cue, s.at, (s.at - from) / self.rate)
                })
            })
            .collect()
    }

    /// The Pokemon's voice in hit `turn`'s look, as (seconds in, who: 0 the user, 1 the target).
    pub fn cries(&self, turn: u8) -> Vec<(f32, usize)> {
        let (from, to) = self.span(turn);
        self.steps.iter().filter(|s| s.what == "cry" && s.at >= from && s.at <= to).map(|s| ((s.at - from) / self.rate, s.who.min(1))).collect()
    }

    /// The attack motion number the user's attack step asks (BUG-5e1a7c36): which clip that is, the Pokemon's own row says (the
    /// importer's `motions`), else Let's Go's split of the numbers (`attack_split`). None: no such step, or Brilliant Diamond's file.
    pub fn attack_number(&self) -> Option<u32> {
        if self.screen {
            return None;
        }
        self.steps.iter().find(|s| s.what == "attack_motion" && s.who == 0 && ATTACK_MOTIONS.contains(&s.motion)).map(|s| s.motion)
    }

    /// When the user's own attack clip starts.
    pub fn attack_secs(&self, turn: u8) -> f32 {
        self.attack_step(turn).unwrap_or(0.)
    }

    /// The moment of hit `turn`'s step that asks the user's attack, seconds into the look; None where no step asks one.
    pub fn attack_step(&self, turn: u8) -> Option<f32> {
        let (from, to) = self.span(turn);
        let in_look = |s: &&Step| s.who == 0 && s.at >= from && s.at <= to;
        // Without an attack step, a clip asked by an attack's number (30 to 42, those the attack steps name) is the attack.
        let asked = self.steps.iter().filter(in_look).find(|s| s.what == "motion" && ATTACK_MOTIONS.contains(&s.motion));
        let slotted = self.steps.iter().filter(in_look).find(|s| s.what == "clip_slot");
        self.steps.iter().filter(in_look).find(|s| s.what == "attack_motion").or(slotted).or(asked).map(|s| (s.at - from) / self.rate)
    }

    /// Whether this turn names no clip for its user and is Let's Go's, which then plays none (COMET PUNCH's hop was hidden under a
    /// whole attack clip, BUG-c6de142b), or either spins it a whole turn or more about the upright, or asks it at its first frame
    /// for its idle: the user then keeps its idle. An attack's clip goes forward from the spot: turned with a spin it
    /// swung the body round it (RAPID SPIN, BUG-5e1a7bea), and DIG's Pokemon threw itself forward out of its own heap
    /// (BUG-5e1a7c27).
    pub fn keeps_its_user_idle(&self, turn: u8) -> bool {
        let (from, to) = self.span(turn);
        let own = |s: &&Step| s.who == 0 && s.at >= from && s.at <= to;
        let named = self.steps.iter().filter(own).any(|s| s.what == "attack_motion" || s.what == "clip_slot" || s.what == "motion" && ATTACK_MOTIONS.contains(&s.motion));
        let idles = |s: &Step| s.what == "motion" && s.motion == 0 && s.at <= from;
        !named && (!self.screen || self.steps.iter().filter(own).any(|s| idles(s) || s.what == "turn" && s.rot[1].abs() >= 360.))
    }

    /// A further clip the user is asked by an attack's number at another frame than its attack step's (PAYBACK's wind-up ahead of
    /// its strike, a second blow after one): when, and which of the model's clips. Only the first such is played.
    pub fn again_clip(&self, turn: u8) -> Option<(f32, usize)> {
        let (from, to) = self.span(turn);
        let own = |s: &&Step| s.who == 0 && s.at >= from && s.at <= to;
        let attack = self.steps.iter().filter(own).find(|s| s.what == "attack_motion")?;
        let step = self.steps.iter().filter(own).find(|s| s.what == "motion" && ATTACK_MOTIONS.contains(&s.motion) && s.at != attack.at)?;
        Some(((step.at - from) / self.rate, if step.motion == 30 { 3 } else { 6 }))
    }

    /// The first clip a body is asked by its slot in this turn: when, and which of the model's clips (3 attack, 6 special).
    pub fn slot_clip(&self, turn: u8, who: usize) -> Option<(f32, usize)> {
        let (from, to) = self.span(turn);
        // The target's clip may also be asked by an attack's number (the user's is `attack_secs`').
        let asks = |s: &&Step| s.what == "clip_slot" || (who == 1 && s.what == "motion" && ATTACK_MOTIONS.contains(&s.motion));
        let step = self.steps.iter().find(|s| asks(s) && s.who == who && s.at >= from && s.at <= to)?;
        let clip = match (step.what.as_str(), step.index, step.motion) {
            ("motion", _, 30) => 3,
            ("motion", ..) => 6,
            (_, 5, _) => 3,
            (_, 8, _) => 6,
            _ => return None,
        };
        Some(((step.at - from) / self.rate, clip))
    }

    fn shaking(&self, frame: f32) -> Option<&Step> {
        self.steps.iter().rev().find(|s| s.what == "camera_shake" && s.at <= frame && frame < s.to)
    }

    /// The camera's roll about its view axis at `frame`, in degrees: each `camera_twist` glides from what stood to its own
    /// figure over its frames, and `camera_reset` drops it (a reading: the glide is the record's length, and the sign).
    pub fn roll(&self, frame: f32) -> f32 {
        self.steps.iter().filter(|s| s.at <= frame).fold(0., |now, s| match s.what.as_str() {
            "camera_twist" => {
                let k = if s.to > s.at { ((frame - s.at) / (s.to - s.at)).clamp(0., 1.) } else { 1. };
                now + (s.twist - now) * eased(s.ease, k)
            }
            "camera_reset" => 0.,
            _ => now,
        })
    }

    /// Whether the move has the camera at a frame: a shot of its own, a roll, or a shake of the one that stands.
    pub fn holds_camera(&self, frame: f32) -> bool {
        let at = self.camera(frame);
        at.from.is_some() || at.to.is_some() || at.turn_from != [0.; 2] || at.turn_to != [0.; 2] || at.aim_from.is_some() || at.aim_to.is_some() || self.shake(frame) != 0. || self.roll(frame) != 0.
    }

    /// The camera shake's axis bits at a frame.
    pub fn shake_axis(&self, frame: f32) -> u32 {
        self.shaking(frame).map_or(0, |s| s.axis)
    }

    /// The frame from which the two bodies stand on one ground line: both lifted by a `move_pos` straight up or down in that
    /// frame, both let off the ground in it, the arena off by then.
    fn one_ground_line(&self) -> Option<f32> {
        let upright = |who: usize, at: f32| {
            self.steps.iter().any(|s| s.what == "move_pos" && s.who.min(1) == who && s.at == at && s.pos[0] == 0. && s.pos[2] == 0.)
                && self.steps.iter().any(|s| s.what == "float" && s.who.min(1) == who && s.at == at && s.on != 0)
        };
        let dark = |at: f32| self.steps.iter().rev().find(|s| s.what == "background" && s.at <= at).is_some_and(|s| s.visible == 0);
        self.steps.iter().find(|s| s.what == "move_pos" && upright(0, s.at) && upright(1, s.at) && dark(s.at)).map(|s| s.at)
    }

    /// The models of a move's own ground that begin within `STAGE_AHEAD_SECS`, as they will stand then, where the move hides the
    /// arena: made ready ahead of the dark (design/earthquake-dark-hold-1231.md A).
    pub fn stage_ahead(&self, frame: f32, stood: &Stood, anchor: impl Fn(usize, u32) -> Anchor) -> Vec<Model> {
        if !self.steps.iter().any(|s| s.what == "background" && s.visible == 0) {
            return Vec::new();
        }
        let ahead = STAGE_AHEAD_SECS * self.rate;
        self.steps.iter().filter(|s| s.what == "model" && own_ground(&s.file) && frame < s.at && frame >= (s.at - ahead).max(0.))
            .flat_map(|s| self.models_stood(s.at, stood, &anchor).into_iter().filter(|m| m.handle == s.handle)).collect()
    }

    /// Seconds of the move's own clock since the file last hid the arena; 0 where it has not, or has brought it back.
    pub fn secs_since_the_hide(&self, frame: f32) -> f32 {
        let hid = self.steps.iter().rev().find(|s| s.what == "background" && s.at <= frame).filter(|s| s.visible == 0);
        hid.map_or(0., |s| (frame - s.at) / self.rate)
    }

    /// Whether the arena is hidden now and the move puts ground of its own there before it brings the arena back.
    pub fn hidden_for_its_ground(&self, frame: f32) -> bool {
        let Some(hid) = self.steps.iter().rev().find(|s| s.what == "background" && s.at <= frame).filter(|s| s.visible == 0) else { return false };
        let back = self.steps.iter().find(|s| s.what == "background" && s.visible != 0 && s.at > hid.at).map_or(f32::MAX, |s| s.at);
        self.steps.iter().any(|s| s.what == "model" && own_ground(&s.file) && s.at < back && s.to >= hid.at)
    }

    /// The colour that covered the whole view as the file hid the arena (a `fade_out` that ran its full way), by `frame`.
    pub fn dark_at_the_hide(&self, frame: f32) -> Option<[f32; 4]> {
        let hid = self.steps.iter().rev().find(|s| s.what == "background" && s.at <= frame).filter(|s| s.visible == 0)?.at;
        let tint = self.stage(hid, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).tint;
        (tint[3] > 0.99).then_some(tint)
    }

    /// The screen and the two Pokemon at a frame. `anchor` as in `sprites`.
    pub fn stage(&self, frame: f32, anchor: impl Fn(usize, u32) -> Anchor) -> Stage {
        let mut out = Stage { own_stage: false, arena_gone: false, under: [0.; 4], tint: [0.; 4], on_backdrop: false, falls: false, wash: [[1., 1., 1., 0.]; 2], offset: [[0.; 3]; 2], scale: [[1.; 3]; 2], visible: [true; 2], speed: [1.; 2], turn: [[0.; 3]; 2], trainers: true, trainer_seen: [true; 2], boxes: [true; 2], other_boxes: true, others: true };
        let (mut back, mut back_on, mut fade) = ([0.; 4], true, [0.; 4]);
        // The colour a screen step names, at the thickest it runs: whether a tint falls from the sky goes by this, never by
        // where its ramp has got to (BUG-5e1a7c8e: a black-blue on its way to 0.7 was drawn on the sky alone until it passed 0.5).
        let mut named = [0.; 4];
        let mut arena = true;
        // Where the last screen ramp is bound, and by when: the file begins the next one a frame early (BUG-5e1a7c1a).
        let (mut bound, mut due) = ([0.; 4], 0.);
        // Let off the ground (`float`), a Pokemon moves in height too.
        let mut aloft = [false; 2];
        // Where each body stood when its last `move_pos` began: the frame and the offset.
        let mut began = [(f32::NAN, [0.; 3]); 2];
        // WATERFALL's ride (BUG-5e1a7c38): where the file lifts both bodies straight up or down in one frame, the arena off, the
        // two stand on one ground line, the user under the foe, and the user rises past it (Let's Go's film, 620.0 to 621.0). Our
        // two spots are 5.4 m apart, and the eye placed beside the foe had the user behind it. No other made move says both.
        let ride_from = self.one_ground_line();
        // A colour given in parts of 255 (Brilliant Diamond's fades) or of 1.
        let share = |v: f32| if v > 1. { v / 255. } else { v };
        for s in self.steps.iter().filter(|s| s.at <= frame) {
            let who = s.who.min(1);
            // Let's Go's screen colours lie back to back, each written to end a frame into the next one: it has its value by
            // the time the next takes over (BUG-5e1a7c1a: MEGAHORN's two whole blacks stopped at 0.9 and neither showed black).
            let to = if s.what == "screen_colour" && self.lets_go() && self.steps.iter().any(|n| n.what == "screen_colour" && n.at > s.at && n.at == s.to - 1.) { s.to - 1. } else { s.to };
            let k = if to > s.at { ((frame - s.at) / (to - s.at)).clamp(0., 1.) } else { 1. };
            // A body's step runs by its ease number, as a camera's does.
            let k = if matches!(s.what.as_str(), "scale" | "tint" | "turn" | "turn_to" | "turn_special" | "move_to" | "move_pos" | "move_back") { eased(s.ease, k) } else { k };
            let mix = |a: f32, b: f32| a + (b - a) * k;
            let mixed = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| mix(a[i], b[i])) };
            match s.what.as_str() {
                "screen_colour" => {
                    let to = [s.colour[0], s.colour[1], s.colour[2], s.alpha];
                    let from = if s.at < due { bound } else if back[3] > 0. { back } else { [to[0], to[1], to[2], 0.] };
                    (bound, due) = (to, s.to);
                    back = std::array::from_fn(|i| mix(from[i], to[i]));
                    named = [to[0], to[1], to[2], if k < 1. { from[3].max(to[3]) } else { to[3] }];
                }
                "screen_colour_on" => back_on = s.visible != 0,
                "background" => arena = s.visible != 0,
                "fade_out" => {
                    let [r, g, b] = s.colour.map(share);
                    fade = [r, g, b, share(s.alpha) * k];
                }
                "fade_in" => fade[3] *= 1. - k,
                "visible" | "away" => out.visible[who] = s.visible != 0,
                "visible_others" => out.others = s.visible != 0,
                "visible_all" => (out.visible, out.others) = ([s.visible != 0; 2], s.visible != 0),
                "motion_speed" => out.speed[who] = s.speed.max(0.),
                "trainers" => out.trainers = s.visible != 0,
                "trainers_other" => out.trainer_seen[1] = s.visible != 0 || frame >= self.end,
                "trainer_seen" => out.trainer_seen[(s.trainer & 1) as usize] = s.visible != 0 || frame >= self.end,
                "gauge" => out.boxes[who] = s.visible != 0,
                "gauges" => (out.boxes, out.other_boxes) = ([s.visible != 0; 2], s.visible != 0),
                // Degrees in the file; a relative turn goes on from where it stands. Which way each angle goes is not read.
                "turn" => {
                    let to = s.rot.map(f32::to_radians);
                    let to = if s.relative != 0 { std::array::from_fn(|i| out.turn[who][i] + to[i]) } else { to };
                    out.turn[who] = mixed(out.turn[who], to);
                }
                // To face the Pokemon the step names, from where the two stand (nothing to do where they stand across from each other).
                // (A special turn to spot 1 faces the other side's middle: in a single battle, the other Pokemon.)
                what @ ("turn_to" | "turn_special") if (what == "turn_to" && s.toward.min(1) != who) || (what == "turn_special" && matches!(s.spot, 1 | 2)) => {
                    let other = if what == "turn_to" { s.toward.min(1) } else { 1 - who };
                    let (from, to) = (anchor(who, 0), anchor(other, 0).pos);
                    // Where the two have got to by now.
                    let [x, z] = [0, 2].map(|i| to[i] + out.offset[other][i] - from.pos[i] - out.offset[who][i]);
                    // (A look on the user alone has both on one spot: it keeps facing as it does.)
                    let way = if x * x + z * z < 1e-6 { 0. } else { x.atan2(z) - from.yaw };
                    // The short way round from where it is turned now.
                    let [lean, now, roll] = out.turn[who];
                    let by = way - now;
                    out.turn[who] = mixed(out.turn[who], [lean, now + by.sin().atan2(by.cos()), roll]);
                }
                "scale" => out.scale[who] = mixed(out.scale[who], s.scale.unwrap_or([1.; 3])),
                "tint" => {
                    // (black with no power is the files' "nothing": a white flash goes out to it, a fade comes in from it)
                    let said = |colour: [f32; 3], power: f32| if colour == [0.; 3] && power == 0. { [1.; 3] } else { colour };
                    let [r, g, b] = mixed(said(s.colour_from, s.power_from), said(s.colour_to, s.power_to));
                    out.wash[who] = [r, g, b, mix(s.power_from, s.power_to)];
                }
                "move_to" | "move_pos" => {
                    let dest = if s.what == "move_to" { anchor(s.toward.min(1), s.node).place(s.offset) } else { anchor(who, 0).place(s.pos) };
                    let home = anchor(who, 0).pos;
                    let part = if s.rate > 0. { s.rate / 100. } else { 1. };
                    // Along the ground, unless it is let off it; a `move_to` over the ground point that says a height jumps there
                    // (a reading of Let's Go's film of WITHDRAW, whose user jumps with no `float`).
                    // (a `float` of the step's own frame holds for it, wherever it is listed there: WATERFALL lists its foe's rise
                    // ahead of the `float` that lets it, and neither body left the ground, BUG-5e1a7c38)
                    let lifted = aloft[who] || self.steps.iter().any(|f| f.what == "float" && f.who.min(1) == who && f.at == s.at && f.on != 0);
                    let up = if lifted { (dest[1] - home[1]) * part } else if s.what == "move_to" && on_ground_node(s.node) { s.offset[1] * UNIT * part } else { 0. };
                    let mut to = [(dest[0] - home[0]) * part, up, (dest[2] - home[2]) * part];
                    // A body moved toward itself goes that far from where it stands, not from its own spot (D-2350: TAIL WHIP's
                    // +30, +5, -35 ended 35 cm under the ground; a step after one to the foe goes on from there).
                    let own = s.what == "move_to" && s.toward.min(1) == who && s.node == 0;
                    if own {
                        let by = Anchor { pos: [0.; 3], yaw: anchor(who, 0).yaw }.place(s.offset);
                        let rises = lifted || on_ground_node(s.node);
                        to = std::array::from_fn(|i| out.offset[who][i] + if i != 1 || rises { by[i] * part } else { 0. });
                    }
                    // A spot from where the body stands (`relative`: FLY's one up and two back) is counted from its place at the step's
                    // start; two of one frame are two settings, not a sum (ROAR's sides).
                    let from_here = s.what == "move_pos" && s.relative != 0;
                    if s.what == "move_pos" {
                        if began[who].0 != s.at {
                            began[who] = (s.at, out.offset[who]);
                        }
                        if from_here {
                            let by = Anchor { pos: [0.; 3], yaw: anchor(who, 0).yaw }.place(s.pos);
                            to = std::array::from_fn(|i| began[who].1[i] + if i != 1 || lifted { by[i] * part } else { 0. });
                        }
                    }
                    // On the one ground line, the user's own spot is the foe's ground point.
                    // (a step from where the body stands has that line in it already)
                    if !own && !from_here && who == 0 && ride_from.is_some_and(|at| s.at >= at) && (s.what == "move_pos" || s.toward.min(1) == 0) {
                        let foe = anchor(1, 0).pos;
                        (to[0], to[2]) = (to[0] + foe[0] - home[0], to[2] + foe[2] - home[2]);
                    }
                    // An axis it does not go along keeps where the body has got to (another step may be moving it there).
                    let mut next = mixed(out.offset[who], to);
                    for (i, on) in s.axes.unwrap_or([1.; 3]).iter().enumerate() {
                        if *on == 0. {
                            next[i] = out.offset[who][i];
                        }
                    }
                    out.offset[who] = next;
                }
                // Put back on the ground, it stands on it at once.
                "float" => {
                    aloft[who] = s.on != 0;
                    if !aloft[who] {
                        out.offset[who][1] = 0.;
                    }
                }
                "move_back" => out.offset[who] = mixed(out.offset[who], [0.; 3]),
                "move_back_all" => out.offset = out.offset.map(|o| mixed(o, [0.; 3])),
                _ => {}
            }
        }
        for (n, s) in self.steps.iter().enumerate().filter(|(_, s)| s.what == "shake" && s.at <= frame) {
            let who = s.who.min(1);
            // A newer shake of the same axes ends this one at its own first frame (COMET PUNCH's hop is two halves that overlap);
            // shakes of other axes play together.
            if self.steps.iter().enumerate().any(|(m, p)| p.what == "shake" && p.who.min(1) == who && p.axis == s.axis && p.at <= frame && (p.at > s.at || p.at == s.at && m > n)) {
                continue;
            }
            // A wave that ends off its own place holds there (JUMP KICK's leap: a quarter turn up, the next shake brings it down)
            // until the body's next step of place; a step that puts it back brings it down over its own frames.
            let mut kept = 1.;
            if frame >= s.to {
                if s.to <= s.at || (s.sdec == 0. && s.edec == 0.) || swung(s, s.to).abs() < 1e-3 {
                    continue;
                }
                let next = self.steps.iter().filter(|p| p.at > s.at && p.at <= frame && (p.what == "move_back_all" || (p.who.min(1) == who && matches!(p.what.as_str(), "shake" | "move_back" | "move_to" | "move_pos")))).min_by(|a, b| a.at.total_cmp(&b.at));
                if let Some(p) = next {
                    if p.what == "shake" || p.to <= p.at || frame >= p.to {
                        continue;
                    }
                    kept = 1. - (frame - p.at) / (p.to - p.at);
                }
            }
            // A shake that gives its own wave is the body's motion (DOUBLE TEAM's darts and hops): by its axes and its sizes, and
            // its way down is a second hop, a body does not sink into its ground. One that gives none is the small jitter.
            let way = if s.sdec == 0. && s.edec == 0. {
                [SHAKE_M / UNIT * side_of(s, frame), 0., 0.]
            } else {
                let [x, y, z] = swing(s.axis, swung(s, frame.min(s.to)), [1., 0., 0.]);
                [x * kept, y.abs() * kept, z * kept]
            };
            let side = Anchor { pos: [0.; 3], yaw: anchor(who, 0).yaw }.place(way);
            out.offset[who] = std::array::from_fn(|i| out.offset[who][i] + side[i]);
        }
        out.own_stage = !arena && self.steps.iter().any(|s| s.what == "model" && s.at <= frame && frame < s.to && own_ground(&s.file));
        // The arena hidden: black behind the Pokemon, under the move's own screen colour. A move's own ground stands past them, so
        // the arena itself goes there (`battle_stage::move_stage`): the veil would black that ground out too.
        if !arena && !out.own_stage {
            let share = if back_on { back[3] } else { 0. };
            (back, back_on) = ([back[0] * share, back[1] * share, back[2] * share, 1.], true);
            named = [0.; 4];
        }
        out.arena_gone = !arena;
        let behind = if back_on && back[3] > 0. { back } else { [0.; 4] };
        (out.tint, out.on_backdrop) = if fade[3] > 0. { (fade, false) } else { (behind, behind[3] > 0.) };
        out.under = if fade[3] > 0. { behind } else { [0.; 4] };
        // (by the file's own numbers, ahead of what follows)
        out.falls = out.on_backdrop && falls(self.lets_go(), named);
        // Let's Go's numbers for a screen colour are light, not screen values (HARDEN's violet ground in a film of the game): the
        // veil below is written as a screen value.
        if !self.screen {
            if out.on_backdrop {
                out.tint[..3].iter_mut().for_each(|v| *v = screen_value(*v));
            }
            out.under[..3].iter_mut().for_each(|v| *v = screen_value(*v));
        }
        // Brilliant Diamond lays its veil over screen values; ours is laid over light: the alpha that leaves the same. A veil
        // near black (PSYCH UP's night blue, 0.05) keeps its colour, which adds next to nothing; a dark colour (ENDURE's red,
        // 0.2, BUG-5e1a7cb7) is also brought down so that over black it adds the file's alpha times its colour. A bright one
        // (a channel over a half) is as the file says it.
        if self.screen {
            for veil in [&mut out.tint, &mut out.under] {
                let most = veil[0].max(veil[1]).max(veil[2]);
                if most > 0.5 {
                    continue;
                }
                let named = veil[3].clamp(0., 1.);
                veil[3] = 1. - (1. - named).powf(2.2);
                if most > 0.1 && veil[3] > 0. {
                    let down = named / veil[3].powf(1. / 2.2);
                    veil[..3].iter_mut().for_each(|v| *v *= down);
                }
            }
        }
        out
    }

    /// How far the camera is shaken off its place at a frame, metres (its way: `shake_axis`).
    pub fn shake(&self, frame: f32) -> f32 {
        let Some(s) = self.shaking(frame) else { return 0. };
        let k = (frame - s.at) / (s.to - s.at).max(1.);
        let size = (s.srate + (s.erate - s.srate) * k) * UNIT;
        size * side_of(s, frame)
    }

    /// A place or a size of a particle step's handle at a frame: each step of that kind moves it from where it stood.
    fn along(&self, what: &str, handle: u32, frame: f32, value: impl Fn(&Step) -> [f32; 3], none: [f32; 3]) -> [f32; 3] {
        let mut now: Option<[f32; 3]> = None;
        for s in self.steps.iter().filter(|s| s.what == what && s.handle == handle && s.at <= frame) {
            let to = value(s);
            let from = now.unwrap_or(to);
            let k = share(s, frame, s.to - s.at);
            now = Some(std::array::from_fn(|i| from[i] + (to[i] - from[i]) * k));
        }
        now.unwrap_or(none)
    }

    /// What every particle's colour and alpha are multiplied by at a frame (`tint_particles`; all ones: nothing).
    fn particle_tint(&self, frame: f32) -> [f32; 4] {
        self.multiplied("tint_particles", None, frame)
    }

    /// What one set's particles are multiplied by at `frame`.
    pub fn set_colour(&self, handle: u32, frame: f32) -> [f32; 4] {
        if !self.lets_go() {
            return [1.; 4]; // (the step is empty in Brilliant Diamond's program, D-2340)
        }
        self.multiplied("particle_colour", Some(handle), frame)
    }

    fn multiplied(&self, what: &str, handle: Option<u32>, frame: f32) -> [f32; 4] {
        let mut now = [1.; 4];
        for s in self.steps.iter().filter(|s| s.what == what && handle.is_none_or(|h| s.handle == h) && s.at <= frame) {
            let to = if s.reset != 0 { [1.; 4] } else { [s.colour[0], s.colour[1], s.colour[2], s.alpha] };
            let k = share(s, frame, s.to - s.at);
            now = std::array::from_fn(|i| now[i] + (to[i] - now[i]) * k);
        }
        now
    }

    /// The materials of the model `glb` that are not drawn as any other model's, by their names (`look_in`).
    pub fn looks(&self, glb: &str) -> HashMap<String, Look> {
        self.looks.get(glb).cloned().unwrap_or_default()
    }

    /// The file tints both its bodies, each by its own word.
    pub fn tints_two(&self) -> bool {
        [0, 1].iter().all(|who| self.steps.iter().any(|s| s.what == "tint" && s.who == *who))
    }

    /// The files a look of this move draws: its particles' pictures (each once) and its models' .glb files. The battle asks for
    /// them when it sees the move among a battler's, so none is still loading when its step comes.
    pub fn files_drawn(&self) -> (Vec<&Picture>, Vec<&str>) {
        let pictures: std::collections::BTreeMap<&str, &Picture> = self.files.values().flatten().filter_map(|e| e.picture.as_ref()).map(|p| (p.file.as_str(), p)).collect();
        let mut models: Vec<&str> = self.models.values().map(String::as_str).collect();
        models.sort_unstable();
        models.dedup();
        (pictures.into_values().collect(), models)
    }

    /// The animations its models play, each once, as (the .glb, the animation's number in it): asked for with the models, or a model
    /// stands in its bind pose until its own is read (VINE WHIP's vine was a stiff stick and its coils passed unplayed).
    pub fn motions_drawn(&self) -> Vec<(&str, usize)> {
        let mut motions = std::collections::BTreeSet::new();
        for s in self.steps.iter().filter(|s| s.what == "model") {
            let Some(file) = self.models.get(&s.file).filter(|file| self.animated.contains(file)) else { continue };
            motions.insert((file.as_str(), 0));
            for p in self.steps.iter().filter(|p| self.lets_go() && p.what == "model_state" && p.handle == s.handle) {
                if let Some(index) = self.states.get(&s.file).and_then(|list| list.iter().position(|n| *n == p.state)) {
                    motions.insert((file.as_str(), index));
                }
            }
        }
        motions.into_iter().collect()
    }

    /// The table pictures its models' looks read, each once: asked for with the rest.
    pub fn tables_drawn(&self) -> Vec<&str> {
        let tables: std::collections::BTreeSet<&str> = self.looks.values().flat_map(HashMap::values).filter_map(|l| l.lit.as_ref())
            .flat_map(|l| l.shade_table.as_deref().into_iter().chain(l.gloss.as_deref()).chain([l.glint_table.as_str()])).collect();
        tables.into_iter().collect()
    }

    /// Those of them stored as screen values.
    pub fn screen_pictures(&self) -> std::collections::HashSet<&str> {
        self.looks.values().flat_map(HashMap::values).filter_map(|l| l.program.as_ref())
            .flat_map(|p| p.screen.iter().filter_map(|at| p.pictures.get(*at).map(String::as_str))).collect()
    }

    /// The pictures its models' own programs sample, each once with how it lies past its edge: asked for with the rest, or a model's
    /// sky and beam are drawn pictures late (SEISMIC TOSS's globe stood on bare black, its streak never came). Those among the tables
    /// are asked for there.
    pub fn program_pictures(&self) -> Vec<(&str, [u8; 2])> {
        let tables = self.tables_drawn();
        let found: std::collections::BTreeMap<&str, [u8; 2]> = self.looks.values().flat_map(HashMap::values).filter_map(|l| l.program.as_ref())
            .flat_map(|p| p.pictures.iter().enumerate().map(|(at, file)| (file.as_str(), p.wraps.get(at).copied().unwrap_or([0, 0]))))
            .filter(|(file, _)| !tables.contains(file)).collect();
        found.into_iter().collect()
    }

    /// Those of them that are a gloss: pictures of colours.
    pub fn glosses(&self) -> Vec<&str> {
        self.looks.values().flat_map(HashMap::values).filter_map(|l| l.lit.as_ref()?.gloss.as_deref()).collect()
    }

    /// Whose shadow the move has taken away at a frame: the user's, the target's (`shadow_visible`).
    pub fn shadows_off(&self, frame: f32) -> [bool; 2] {
        let mut off = [false; 2];
        for s in self.steps.iter().filter(|s| s.what == "shadow_visible" && s.at <= frame) {
            off[s.who.min(1)] = s.visible == 0;
        }
        off
    }

    /// The lights the move has on a model at a frame (see `Model::light`), placed as the move's shot is: turned as the user faces,
    /// x on the side of the row the camera stands on (the turn-over `shot_pose` gives a shot on the user). The file gives the way only:
    /// that it is the way the light travels, and that of two at one frame the second is a fill, are readings.
    fn light(&self, handle: u32, frame: f32, yaw: f32) -> Option<[[f32; 3]; 2]> {
        let (mut lights, mut set_at, mut n) = ([[0.; 3]; 2], f32::NEG_INFINITY, 0);
        let (sin, cos) = yaw.sin_cos();
        // A light on a track that holds no model lights every model of the move (SHARPEN's cube); one on a model's track, that one.
        let loose = |h: u32| !self.steps.iter().any(|m| m.what == "model" && m.handle == h);
        for s in self.steps.iter().filter(|s| s.what == "model_light" && (s.handle == handle || loose(s.handle)) && s.at <= frame) {
            if s.at != set_at {
                (lights, set_at, n) = ([[0.; 3]; 2], s.at, 0);
            }
            let length = s.dir.iter().map(|v| v * v).sum::<f32>().sqrt();
            if n < 2 && length > 0. {
                let [x, y, z] = s.dir.map(|v| v / length);
                lights[n] = [-x * cos + z * sin, y, z * cos + x * sin];
            }
            n += 1;
        }
        (lights != [[0.; 3]; 2]).then_some(lights)
    }

    /// The effect models standing at a frame. `anchor` as in `sprites`. One Setup did not make whole is not drawn.
    pub fn models(&self, frame: f32, anchor: impl Fn(usize, u32) -> Anchor) -> Vec<Model> {
        self.models_stood(frame, &Stood::default(), anchor)
    }

    /// The frames at which model steps begin within `secs` after `frame`.
    pub fn model_begins(&self, frame: f32, secs: f32) -> Vec<f32> {
        let mut out: Vec<f32> = self.steps.iter().filter(|s| s.what == "model" && s.at > frame && s.at <= frame + secs * self.rate).map(|s| s.at).collect();
        out.sort_by(f32::total_cmp);
        out.dedup();
        out
    }

    /// `models`, each placed one where its record's point was held (`stood`).
    pub fn models_stood(&self, frame: f32, stood: &Stood, anchor: impl Fn(usize, u32) -> Anchor) -> Vec<Model> {
        let mut out = Vec::new();
        for s in self.steps.iter().filter(|s| s.what == "model" && s.at <= frame && frame <= s.to.max(s.at) && frame < self.cut_home(s)) {
            let Some(file) = self.models.get(&s.file) else { continue };
            let held = |what: &'static str| self.steps.iter().rev().find(move |p| p.what == what && p.handle == s.handle && p.at <= frame);
            if held("model_visible").is_some_and(|p| p.visible == 0) {
                continue;
            }
            // The motion it was last asked for, by name: one of the .glb's, or the model's own name for its own.
            let (mut clip, mut began) = (0, s.at);
            let own = s.file.rsplit('/').next().and_then(|n| n.split('.').next()).unwrap_or_default();
            // (empty in Brilliant Diamond's program: a model runs on from when it was switched on, D-2340)
            for p in self.steps.iter().filter(|p| self.lets_go() && p.what == "model_state" && p.handle == s.handle && p.at <= frame) {
                let named = self.states.get(&s.file).and_then(|list| list.iter().position(|n| *n == p.state));
                if let Some(index) = named.or_else(|| (p.state == own).then_some(0)) {
                    (clip, began) = (index, p.at);
                }
            }
            // LEECH LIFE's fangs (BUG-5e1a7c57): a model nothing places, followed by particles drawn on the screen, is on it too.
            let lens = !self.steps.iter().any(|p| p.handle == s.handle && matches!(p.what.as_str(), "model_place" | "model_spot" | "model_follow"))
                && self.steps.iter().any(|p| p.what == "particle_follow_model" && p.model == s.handle as i32 && self.steps.iter().any(|q| q.what == "particle" && q.handle == p.handle && q.draw_type == 1));
            let middle = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
            let (pos, mut yaw) = if lens { self.placed("model", s.handle, frame, &Stood::default(), &middle) } else { self.placed("model", s.handle, frame, stood, &anchor) };
            // Turned to face a Pokemon: the way is taken once, from where the model stood at that step, and stands in place of
            // the facing of its place.
            let mut tip = 0.;
            if let Some(p) = held("model_turn_to") {
                let from = self.placed("model", s.handle, p.at, stood, &anchor).0;
                let at = anchor(p.toward.min(1), p.node).pos;
                let way: [f32; 3] = std::array::from_fn(|i| at[i] - from[i]);
                yaw = way[0].atan2(way[2]) + p.degrees.to_radians();
                if p.vertical != 0 {
                    tip = (-way[1]).atan2(way[0].hypot(way[2]));
                }
            }
            // A turn that is relative adds to the one before it.
            let mut turn = [0.; 3];
            for p in self.steps.iter().filter(|p| p.what == "model_turn" && p.handle == s.handle && p.at <= frame) {
                let k = share(p, frame, p.to - p.at);
                turn = std::array::from_fn(|i| {
                    let to = if p.relative != 0 { turn[i] + p.rot[i] } else { p.rot[i] };
                    turn[i] + (to - turn[i]) * k
                });
            }
            let [x, y, z] = turn.map(f32::to_radians);
            let (pos, fit) = self.drawn(s, pos, yaw, frame, &anchor);
            out.push(Model {
                handle: s.handle,
                file: file.clone(),
                lens,
                pos,
                rot: [tip + x, yaw + y, z],
                scale: {
                    let size = self.sized_by("model_place", s.handle, frame, stood, &anchor);
                    self.along("model_scale", s.handle, frame, |p| p.scale.unwrap_or([1.; 3]), [1.; 3]).map(|v| v * size * fit)
                },
                clip,
                light: self.light(s.handle, frame, anchor(0, 0).yaw),
                secs: self.animated.contains(file).then(|| (frame - began) / self.rate * self.along("model_speed", s.handle, frame, |p| [p.speed; 3], [1.; 3])[0]),
            });
        }
        out
    }

    /// Where the model of the step `s` is drawn from its place `pos` (faced `yaw`): shaken, sized by its foe and lifted with it;
    /// and how many times its own size the foe's made it (1: none).
    fn drawn(&self, s: &Step, mut pos: [f32; 3], yaw: f32, frame: f32, anchor: &dyn Fn(usize, u32) -> Anchor) -> ([f32; 3], f32) {
        // A shaken model goes from side to side of its place, as a shaken particle does. A swing timed by the file keeps one
        // facing all along, the foe's (BUG-5e1a7c98; A READING, by Let's Go's BONEMERANG: out at the right, back at the left over
        // the user, while its places are told by the foe and then by the user).
        for q in self.steps.iter().filter(|q| q.what == "model_shake" && q.handle == s.handle && q.at <= frame && frame < q.to) {
            let facing = if q.sdec != 0. || q.edec != 0. { anchor(1, 0).yaw } else { yaw };
            pos = Anchor { pos, yaw: facing }.place(swing(q.axis, swung(q, frame), [1., 0., 0.]));
        }
        let placed = self.steps.iter().rev().find(|p| p.what == "model_place" && p.handle == s.handle && p.at <= frame);
        // A model sized by its foe: it and its way about its place's point, in the foe's measure (as the camera is).
        let mut fit = 1.;
        if let Some(p) = placed.filter(|_| s.tall > 0.) {
            fit = s.of_body * body_size(anchor, p.who) / s.tall;
            let base = anchor(p.who.min(1), p.node).pos;
            pos = std::array::from_fn(|i| base[i] + (pos[i] - base[i]) * fit);
        }
        if let Some(p) = placed.filter(|p| p.who == 1) {
            pos[1] += self.carried(p.at);
        }
        (pos, fit)
    }

    /// A leader as a follower meets it at `frame`: where it is DRAWN, its facing, and the times its own size it is drawn at.
    fn led(&self, handle: u32, frame: f32, stood: &Stood, anchor: &dyn Fn(usize, u32) -> Anchor) -> ([f32; 3], f32, f32) {
        let (pos, yaw) = self.placed("model", handle, frame, stood, anchor);
        let Some(s) = self.steps.iter().rev().find(|s| s.what == "model" && s.handle == handle && s.at <= frame) else { return (pos, yaw, 1.) };
        let (pos, fit) = self.drawn(s, pos, yaw, frame, anchor);
        (pos, yaw, fit * self.sized_by("model_place", handle, frame, stood, anchor))
    }

    /// Where a particle's or a model's handle stands at a frame: each step that places or moves it takes it from where it stood.
    /// A place beside a Pokemon, or a position: relative, on from where it stands; else in the field, whose origin is taken for
    /// the middle between the two and whose +z for the way the user faces (guessed: neither game's field is read).
    fn placed(&self, kind: &str, handle: u32, frame: f32, stood: &Stood, anchor: &dyn Fn(usize, u32) -> Anchor) -> ([f32; 3], f32) {
        let (user, target) = (anchor(0, 0), anchor(1, 0));
        let field = Anchor { pos: std::array::from_fn(|i| (user.pos[i] + target.pos[i]) * 0.5), yaw: user.yaw };
        let (mut now, mut yaw): (Option<[f32; 3]>, f32) = (None, user.yaw);
        // A follow record that is on lets the set go with its point.
        let follows = self.steps.iter().rev().find(|p| p.handle == handle && p.at <= frame && p.what.strip_prefix(kind) == Some("_follow")).is_some_and(|p| p.on != 0);
        for s in self.steps.iter().filter(|s| s.handle == handle && s.at <= frame) {
            let to = match s.what.strip_prefix(kind) {
                Some("_place") => {
                    let beside = if follows { stood.then(frame, s.who, s.node) } else { stood.of(s) }.unwrap_or_else(|| anchor(s.who, s.node));
                    // By the user and then by the foe on one frame: the first says the facing, the second the place (BUG-5e1a7c43:
                    // SURF's drain).
                    let second = s.who == 1 && s.to <= s.at && self.steps.iter().take_while(|p| !std::ptr::eq(*p, s)).any(|p| p.what == s.what && p.handle == s.handle && p.at == s.at && p.who == 0 && p.to <= p.at);
                    if !second {
                        yaw = beside.yaw;
                    }
                    let size = self.measure(s, stood, anchor);
                    let to = beside.place(s.pos.map(|v| v * size));
                    // An axis the step switches off (`axes`, Diamond's enableElem) keeps the set's place on it: with none before, the
                    // battle's middle across and along, the ground under the body in height (EARTH POWER's rocks stay down).
                    match s.axes {
                        Some(axes) => {
                            let kept = now.unwrap_or([field.pos[0], anchor(s.who, 0).pos[1], field.pos[2]]);
                            std::array::from_fn(|i| if axes[i] == 0. { kept[i] } else { to[i] })
                        }
                        None => to,
                    }
                }
                Some("_move") if s.relative != 0 => Anchor { pos: now.unwrap_or(user.pos), yaw }.place(s.pos),
                Some("_move") => field.place(s.pos),
                // To a point told from a Pokemon (the ball light's far point, beside and behind it).
                // A standing spot: the user's on the ground, the target's, or between them (facing as the user does).
                Some("_spot") => {
                    let beside = if s.spot == 2 { Anchor { pos: field.pos, yaw: user.yaw } } else { anchor(s.spot.min(1) as usize, 0) };
                    yaw = beside.yaw;
                    beside.place(s.pos)
                }
                Some("_to_point") => {
                    let beside = anchor(s.who.min(1), 0);
                    yaw = beside.yaw;
                    let Some(&[x, y, z]) = s.point.first() else { continue };
                    beside.place([x, if s.waist != 0 { WAIST } else { y }, z])
                }
                // A model that goes with a Pokemon's point: there while it is on. Let go (`on` 0: no arm), it stays.
                Some("_follow") if kind == "model" && s.on != 0 => {
                    let beside = self.moved(anchor, s.who, s.node, frame);
                    yaw = beside.yaw;
                    beside.place(s.offset)
                }
                Some("_follow") if kind == "particle" && s.on != 0 && self.only_follows(handle) => {
                    let Some(whom) = s.whom else { continue };
                    let whom = (whom as usize).min(1);
                    let mut beside = self.moved(anchor, whom, s.node, frame);
                    // (where the point stood then, lifted as far as the move lifts the Pokemon's feet, BUG-5e1a7c38)
                    if let Some(held) = stood.then(frame, whom, s.node) {
                        let live = anchor(whom, s.node);
                        beside = Anchor { pos: std::array::from_fn(|i| held.pos[i] + beside.pos[i] - live.pos[i]), yaw: held.yaw };
                    }
                    yaw = beside.yaw;
                    beside.place(s.offset)
                }
                // To a model: where that one stands at this frame (its node is not read).
                Some("_to_model") => self.placed("model", s.model as u32, s.at, stood, anchor).0,
                // Let go by its model: it stays where it was with that one then.
                Some("_follow_model") if s.model < 0 => {
                    let before = self.steps.iter().take_while(|p| !std::ptr::eq(*p, s));
                    let Some(p) = before.filter(|p| p.what == s.what && p.handle == handle && p.model >= 0 && p.on_pos != 0).last() else { continue };
                    let (at, facing, grown) = self.led(p.model as u32, s.at, stood, anchor);
                    Anchor { pos: at, yaw: facing }.place(self.beside(p, s.at, s.at, grown))
                }
                _ => continue,
            };
            let from = now.unwrap_or(to);
            // A particle sent to a point says its own time on the way; any other change runs over its step.
            let over = if s.what.ends_with("_to_point") { s.frames } else { s.to - s.at };
            let k = share(s, frame, over);
            now = Some(std::array::from_fn(|i| from[i] + (to[i] - from[i]) * k));
        }
        // A particle or a model that goes with a model stands where that one does at every frame, `offset` beside it, from its step on.
        if let Some(p) = self.followed(kind, handle, frame).filter(|p| p.on_pos != 0) {
            let (at, facing, grown) = self.led(p.model as u32, frame, stood, anchor);
            return (Anchor { pos: at, yaw: facing }.place(self.beside(p, frame, frame, grown)), if p.on_turn != 0 { facing } else { yaw });
        }
        (now.unwrap_or(user.pos), yaw)
    }

    /// A Pokemon's point for what follows it at `frame`. Its feet (node 0) are no bone of its model: where the move has carried
    /// the Pokemon by then is added.
    fn moved(&self, anchor: &dyn Fn(usize, u32) -> Anchor, who: usize, node: u32, frame: f32) -> Anchor {
        let mut at = anchor(who, node);
        if node == 0 && who < 2 {
            let by = self.stage(frame, anchor).offset[who];
            at.pos = std::array::from_fn(|i| at.pos[i] + by[i]);
        }
        at
    }

    /// Where a follower stands from its model at `frame`: its step's offset and, where it names a point of the model, that
    /// point, as large as the model is then drawn.
    fn beside(&self, p: &Step, frame: f32, scaled: f32, grown: f32) -> [f32; 3] {
        let Some(point) = p.point.get((frame - p.at).max(0.) as usize).or(p.point.last()) else { return p.offset };
        let size = self.along("model_scale", p.model as u32, scaled, |q| q.scale.unwrap_or([1.; 3]), [1.; 3]);
        std::array::from_fn(|a| p.offset[a] + point[a] * size[a] * grown)
    }

    /// The step by which the particle or model `handle` goes with a model at `frame`.
    fn followed(&self, kind: &str, handle: u32, frame: f32) -> Option<&Step> {
        let what = if kind == "particle" { "particle_follow_model" } else { "model_follow_model" };
        self.steps.iter().rev().find(|p| p.what == what && p.handle == handle && p.at <= frame).filter(|p| p.model >= 0 && !(kind == "model" && p.model as u32 == handle))
    }

    /// The lens command on a particle's handle by `frame` (it stays before the lens from its start on: a reading).
    fn lens_step(&self, handle: u32, frame: f32) -> Option<&Step> {
        self.steps.iter().rev().find(|p| p.what == "particle_lens" && p.handle == handle && p.at <= frame)
    }

    /// Whether no Pokemon's point and no model places the particle handle of `s`.
    fn unplaced(&self, s: &Step) -> bool {
        !self.steps.iter().any(|p| p.handle == s.handle && matches!(p.what.as_str(), "particle_place" | "particle_spot" | "particle_follow_model"))
    }

    /// Whether the step's file says it is drawn on the screen: type 1, or 2 with nothing placing it.
    fn on_screen(&self, s: &Step) -> bool {
        s.draw_type == 1 || s.draw_type == 2 && self.unplaced(s)
    }

    /// Whether a particle step's effect stands in the lens's own space: the lens command's, a screen kind (`on_screen`), or with no
    /// such word a camera file's (`_cam`) that no Pokemon's point places.
    fn before_lens(&self, s: &Step, frame: f32) -> bool {
        self.lens_step(s.handle, frame).is_some() || self.on_screen(s) || s.file.contains("_cam") && self.unplaced(s)
    }

    /// The effect with its emitters stopped from `frame` on: nothing is born after it, what was born lives out (each step is marked
    /// `on`: a move file's own stop takes its followers with it).
    pub fn stopped_at(&self, frame: f32) -> Made {
        let mut out = self.clone();
        let stops: Vec<Step> = out.steps.iter().filter(|s| s.what == "particle").map(|s| Step { what: "particle_stop".into(), handle: s.handle, at: frame, to: frame, on: 1, ..Step::default() }).collect();
        out.steps.extend(stops);
        out
    }

    /// The frame from which the move's weather stands (`weather` step), if it says one.
    pub fn weather_at(&self) -> Option<f32> {
        self.steps.iter().find(|s| s.what == "weather").map(|s| s.at)
    }

    /// Every particle alive at a frame. `anchor` gives a Pokemon's point (the user 0, the target 1; the game's node number).
    pub fn sprites(&self, frame: f32, anchor: impl Fn(usize, u32) -> Anchor) -> Vec<Sprite> {
        self.sprites_stood(frame, &Stood::default(), anchor)
    }

    /// `sprites`, each placed set where its record's point was held (`stood`).
    pub fn sprites_stood(&self, frame: f32, stood: &Stood, anchor: impl Fn(usize, u32) -> Anchor) -> Vec<Sprite> {
        let mut out = Vec::new();
        for (step, s) in self.steps.iter().enumerate().filter(|(_, s)| s.what == "particle" && s.at <= frame && s.from <= frame && (frame <= s.to.max(s.at) || self.outlives && !self.lets_go() && s.delete == 0)) {
            let Some(emitters) = self.files.get(&s.file) else { continue };
            let s = &Step { sized: self.sized_by("particle_place", s.handle, frame, stood, &anchor), floor_at: anchor(1, 0).pos[1], toss: stood.toss, ..s.clone() };
            // A Let's Go set told to turn itself lays its own up along the way it flies (SPIKE CANNON's spike: a cone with its tip
            // up, 100 behind its set's point, flies level, point first in Let's Go).
            let way = self.way_of(s, frame, stood, &anchor).filter(|_| self.lets_go() && !self.before_lens(s, frame));
            let s = &Step { lean: way.map_or(0., |[x, y, z]| std::f32::consts::FRAC_PI_2 - y.atan2(x.hypot(z))), ..s.clone() };
            let lens = self.before_lens(s, frame);
            let middle = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
            let origin = |f: f32| {
                let (mut world, facing) = if lens { self.placed("particle", s.handle, f, &Stood::default(), &middle) } else { self.placed("particle", s.handle, f, stood, &anchor) };
                // A carried particle's own place before the camera (x right, y up, z ahead), in the move's centimetres.
                if let Some(c) = self.lens_step(s.handle, f) {
                    let base = [c.ofs[0] / 100., c.ofs[1] / 100., (c.length - c.ofs[2]) / 100.];
                    world = std::array::from_fn(|i| world[i] + base[i]);
                }
                let held = |what: &'static str| self.steps.iter().rev().find(move |p| p.what == what && p.handle == s.handle && p.at <= f);
                // Turned to a Pokemon, it faces that one's point from where it stands; otherwise it keeps the way of its place,
                // turned by its latest turn.
                let turn = held("particle_turn");
                let toward = held("particle_turn_to").filter(|p| turn.is_none_or(|t| p.at >= t.at));
                let yaw = match toward {
                    Some(p) => {
                        let at = anchor(p.toward.min(1), 0).pos;
                        (at[0] - world[0]).atan2(at[2] - world[2])
                    }
                    None => facing + turn.map_or(0., |p| p.rot[1].to_radians()) + self.turn_offset(s.handle, f)[1] + self.follow_turn(s.handle, f)[1],
                };
                // A shaking emitter goes from side to side.
                if let Some(q) = held("particle_shake").filter(|q| f < q.to) {
                    world = Anchor { pos: world, yaw }.place(swing(q.axis, swung(q, f), [1., 0., 0.]));
                }
                // Told to turn itself, it faces the way it is travelling (a reading of what "auto rotate" means).
                if let Some([x, _, z]) = self.way_of(s, f, stood, &anchor) {
                    if x * x + z * z > 1e-8 {
                        return (world, x.atan2(z));
                    }
                }
                (world, yaw)
            };
            // Stopped, it fires no more; what is in the air lives on, and what hangs on the set ends with the move's own stop (a
            // reading of Let's Go's film of TAKE DOWN: its comet is not seen after).
            // A part its file marks to fade at a stop (`fade_out`) is not cut with the followers: it fades (BUG-5e1a7ca7, `stop_fade`).
            let stop = self.steps.iter().find(|p| p.what == "particle_stop" && p.handle == s.handle && p.at >= s.at);
            let last = stop.map_or(s.to, |p| p.at.min(s.to));
            let taken = stop.is_some_and(|p| p.on == 0 && p.at <= frame && p.at < s.to);
            let turned = (!lens).then(|| self.turned(s, emitters, frame, &anchor)).flatten();
            let emitters = turned.as_deref().unwrap_or(emitters.as_slice());
            // A set that goes and leaves its particles: none follows it, and each was born where the set was then.
            let going = stood.going;
            let often = (going.iter().map(|v| v * v).sum::<f32>().sqrt() / LEFT_EACH).clamp(1., 10.);
            let behind_it = (going != [0.; 3]).then(|| emitters.iter().map(|e| Emitter { follows: false, every: e.every / if e.left_often > 0. { e.left_often } else { often }, ..e.clone() }).collect::<Vec<_>>());
            let emitters = behind_it.as_deref().unwrap_or(emitters);
            let origin = |f: f32| {
                let (at, yaw) = origin(f);
                (std::array::from_fn(|a| at[a] + going[a] * (f - frame)), yaw)
            };
            let first = out.len();
            for (n, e) in emitters.iter().enumerate() {
                // Past its step only what was born in it lives on, and nothing that was meant to stand as long as the step did.
                if last < s.to && last <= s.at + e.delay || taken && e.fade_out.is_none() && self.goes_with(s, e, frame) || frame > s.to.max(s.at) && (e.life * (1. - e.life_random) > self.end || s.to <= s.at + e.delay) {
                    continue;
                }
                self.emit(frame, s, n, emitters, &origin, last.min(s.to.max(s.at)), &mut out);
            }
            // Brilliant Diamond's black card before the lens is not drawn: laid whole it hid the field, which in the game is made
            // out through the darkest of the move (the `screen_colour` beside it is the darkening). A reading.
            if self.screen && self.lens_step(s.handle, frame).is_some() {
                let drawn = out.split_off(first);
                out.extend(drawn.into_iter().filter(|one| !(one.blend == Blend::Over && one.rgba[..3] == [0.; 3])));
            }
            // Brilliant Diamond's screen is its own view; Let's Go's places are the lens's centimetres already.
            let view = self.screen && self.on_screen(s) && self.lens_step(s.handle, frame).is_none();
            // The latest stencil command by now.
            // (the particle step's own draw type says where a card of the screen stands, D-2340: the `stencil` step is empty there)
            let behind = view && s.draw_type == 2;
            out[first..].iter_mut().for_each(|one| (one.lens, one.view, one.behind) = (lens, view, behind));
            let body = self.steps.iter().rev().find(|p| p.what == "particle_place" && p.handle == s.handle && p.at <= frame).filter(|_| self.lets_go() && !lens);
            if let Some(body) = body {
                out[first..].iter_mut().for_each(|one| one.turn_of = Some((body.who, s.at.max(0.) as u32, step as u32)));
            }
            // A tube aimed at a target has its own place far up the beam, behind the lens in a shot at the target: the parts of its
            // file are ordered in the draw from where the file stands.
            if !lens && emitters.iter().any(|e| e.mesh.is_some() && e.draw == "stretched") {
                let place = self.placed("particle", s.handle, frame, stood, &anchor).0;
                out[first..].iter_mut().for_each(|one| one.file_place = Some(place));
            }
            // The cards of one file that test no depth are painted in the order the file lists them, as its tubes are (BUG-5e1a7bf6:
            // SUPERPOWER's shards lay over the ball listed after them by chance): each is ordered from the file's place.
            let card = |e: &Emitter| e.through && e.mesh.is_none() && e.draw != "none";
            if !lens && !self.screen && emitters.iter().filter(|e| card(e)).count() > 1 {
                let place = self.placed("particle", s.handle, frame, stood, &anchor).0;
                out[first..].iter_mut().filter(|one| one.strip.is_empty() && card(&emitters[one.emitter])).for_each(|one| one.file_place = Some(place));
            }
            self.reach(s.handle, frame, &anchor, &mut out[first..]);
            self.drift(s.handle, frame, &mut out[first..]);
        }
        out
    }

    /// A set whose particles drift up (`particle_drift`, STEALTH ROCK's rocks): all of them, by the share of the step's frames gone by.
    fn drift(&self, handle: u32, frame: f32, sprites: &mut [Sprite]) {
        let up: f32 = self.steps.iter().filter(|p| p.what == "particle_drift" && p.handle == handle && frame >= p.at).map(|p| p.rise * share(p, frame, p.to - p.at)).sum();
        for one in sprites {
            one.pos[1] += up / 100.;
        }
    }

    /// What a handle's scale is times at `frame`: the size of the body its latest place stands on, where that place says so.
    fn sized_by(&self, place: &str, handle: u32, frame: f32, stood: &Stood, anchor: &dyn Fn(usize, u32) -> Anchor) -> f32 {
        let latest = self.steps.iter().rev().find(|p| p.what == place && p.handle == handle && p.at <= frame);
        latest.map_or(1., |p| self.measure(p, stood, anchor))
    }

    /// What a place record's set or model and its offset are times. By its body where the file says so (`effect_size`); else, in a
    /// Let's Go file, by how much larger we draw the body than Let's Go's battle does, its metres being for that one (BUG-5e1a7ba6).
    fn measure(&self, p: &Step, stood: &Stood, anchor: &dyn Fn(usize, u32) -> Anchor) -> f32 {
        if p.by_size != 0 {
            effect_size(anchor, p.who)
        } else {
            stood.beside.filter(|_| self.lets_go()).map_or(1., |b| b[p.who.min(1)])
        }
    }

    /// Whether nothing but a follow record says where the particle handle stands.
    fn only_follows(&self, handle: u32) -> bool {
        !self.steps.iter().any(|p| p.handle == handle && matches!(p.what.as_str(), "particle_place" | "particle_spot" | "particle_move" | "particle_to_point" | "particle_to_model" | "particle_follow_model"))
    }

    /// A particle whose length is stretched to a Pokemon's point (`particle_length`): its card starts where its place is, lies
    /// toward that point and is at the step's end as long as the way there. Before the step it keeps its own length.
    fn reach(&self, handle: u32, frame: f32, anchor: &dyn Fn(usize, u32) -> Anchor, sprites: &mut [Sprite]) {
        let Some(p) = self.steps.iter().rev().find(|p| p.what == "particle_length" && p.handle == handle && p.base > 0.) else { return };
        let to = anchor(p.who.min(1), p.node).pos;
        let k = if p.to > p.at { ((frame - p.at) / (p.to - p.at)).clamp(0., 1.) } else if frame >= p.at { 1. } else { 0. };
        for one in sprites {
            let way: [f32; 3] = std::array::from_fn(|i| to[i] - one.pos[i]);
            let far = way.iter().map(|v| v * v).sum::<f32>().sqrt();
            if far < 1e-4 {
                continue;
            }
            let long = one.size[1] * (1. + (far / (p.base * UNIT) - 1.) * k);
            let way = way.map(|v| v / far);
            (one.size[1], one.along, one.turn) = (long, Some(way), 0.);
            one.pos = std::array::from_fn(|i| one.pos[i] + way[i] * long * 0.5);
        }
    }

    /// The emitters of a particle file that hangs on a mouth, their push turned with it: what a file pushes up leaves the
    /// mouth the way it faces (as the real game shows FLAMETHROWER). None where the file hangs elsewhere or the mouth says no
    /// way. (The other points are not turned: their own axes are not read.)
    fn turned(&self, s: &Step, emitters: &[Emitter], frame: f32, anchor: &dyn Fn(usize, u32) -> Anchor) -> Option<Vec<Emitter>> {
        let place = self.steps.iter().rev().find(|p| p.what == "particle_place" && p.handle == s.handle && p.at <= frame).filter(|p| p.node == MOUTH)?;
        let (at, ahead) = (anchor(place.who, MOUTH), anchor(place.who, MOUTH | AHEAD).pos);
        let d: [f32; 3] = std::array::from_fn(|i| ahead[i] - at.pos[i]);
        let long = d.iter().map(|v| v * v).sum::<f32>().sqrt();
        if long < 1e-4 {
            return None;
        }
        // In the emitter's own frame (`Anchor::place` turned back).
        let (sin, cos) = at.yaw.sin_cos();
        let [x, y, z] = d.map(|v| v / long);
        let way = [x * cos - z * sin, y, x * sin + z * cos];
        // The shortest turn from straight up to that way.
        let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let axis = cross([0., 1., 0.], way);
        let turn = |v: [f32; 3]| {
            if way[1] < -0.999 {
                return [v[0], -v[1], -v[2]];
            }
            let once = cross(axis, v);
            let twice = cross(axis, once);
            std::array::from_fn(|i| v[i] + once[i] + twice[i] / (1. + way[1]))
        };
        // Only what its file pushes up or down is turned: a file that pushes forward (a gas cloud) faces its way already.
        Some(emitters.iter().map(|e| if e.direction[2].abs() > e.direction[1].abs() { e.clone() } else { Emitter { direction: turn(e.direction), ..e.clone() } }).collect())
    }

    /// A particle set's scale at `frame`: each of its scale steps eases to its three numbers, or, its word `relative` set, to those
    /// times the scale that stands as it starts (a reading, BUG-5e1a7bfe: DARK PULSE's pool goes 0.5, then twice to 2.5 times that).
    fn set_scale(&self, handle: u32, frame: f32) -> [f32; 3] {
        let steps: Vec<&Step> = self.steps.iter().filter(|s| s.what == "particle_scale" && s.handle == handle && s.at <= frame).collect();
        Self::scaled(&steps, frame).unwrap_or([1.; 3])
    }

    /// The scale steps `steps` of one set, as they stand at `frame`.
    fn scaled(steps: &[&Step], frame: f32) -> Option<[f32; 3]> {
        let mut now: Option<[f32; 3]> = None;
        for (n, s) in steps.iter().enumerate() {
            let said = s.scale.unwrap_or([1.; 3]);
            let stood = if s.relative != 0 { Self::scaled(&steps[..n], s.at) } else { None };
            let to = stood.map_or(said, |was| std::array::from_fn(|i| was[i] * said[i]));
            let from = now.unwrap_or(to);
            let k = share(s, frame, s.to - s.at);
            now = Some(std::array::from_fn(|i| from[i] + (to[i] - from[i]) * k));
        }
        now
    }

    /// How large an emitter is made at a frame (`now`: the frame being drawn).
    fn emitter_scale(&self, s: &Step, when: f32, now: f32) -> [f32; 3] {
        let own = self.set_scale(s.handle, when);
        let sized = if s.sized > 0. { s.sized } else { 1. };
        let own = own.map(|v| v * sized);
        match self.followed("particle", s.handle, now).filter(|p| p.on_scale != 0) {
            Some(p) => {
                let model = self.along("model_scale", p.model as u32, now, |p| p.scale.unwrap_or([1.; 3]), [1.; 3]);
                std::array::from_fn(|a| own[a] * model[a])
            }
            None => own,
        }
    }

    fn goes_with(&self, _: &Step, e: &Emitter, _: f32) -> bool {
        e.follows
    }

    /// Whether the particle's turn and its offset about its set's middle go on with the set: not one that takes the place alone
    /// (BUG-5e1a7c94: by the parts' own programs those stay as born, the middle and the size are those of now).
    fn turns_with_set(e: &Emitter) -> bool {
        e.follows && !e.place_only
    }

    /// Where a particle of `e` born at `born` (its own numbers `r`) is at frame `when`, in the world. `now`: the frame drawn.
    #[allow(clippy::too_many_arguments)]
    fn flight(&self, s: &Step, e: &Emitter, r: &dyn Fn(u32) -> f32, born: f32, origin: &dyn Fn(f32) -> ([f32; 3], f32), when: f32, now: f32) -> [f32; 3] {
        match e.ground {
            Some(g) => self.grounded(s, e, r, born, origin, when, now, g),
            None => self.unstopped(s, e, r, born, origin, when, now),
        }
    }

    /// `flight` with no ground to stop it.
    #[allow(clippy::too_many_arguments)]
    fn unstopped(&self, s: &Step, e: &Emitter, r: &dyn Fn(u32) -> f32, born: f32, origin: &dyn Fn(f32) -> ([f32; 3], f32), when: f32, now: f32) -> [f32; 3] {
        let from = if self.goes_with(s, e, now) { when } else { born };
        let as_of = if Self::turns_with_set(e) { when } else { born };
        let (world, yaw) = (origin(from).0, origin(as_of).1);
        let mut at = Anchor { pos: world, yaw }.place(tilted(self.flown(s, e, r, born, when, when, now), self.leant(s, as_of)));
        if e.carry != 0. && !self.goes_with(s, e, now) {
            // (the set's own step at the birth, as speed the part's drag takes as any)
            let (here, before) = (origin(born).0, origin(born - 1.).0);
            let gone = e.carry * travel(e.drag, (when - born).max(0.)).0;
            at = std::array::from_fn(|a| at[a] + (here[a] - before[a]) * gone);
        }
        at
    }

    /// `flight` over Let's Go's plane (`Ground`): a hit is the first whole frame at or under it after being over it. At the hit
    /// where its hits run out, or any hit of kind 1, the particle rests on the plane where it hit; before that it bounces, its
    /// last frame's upright part turned over times `keep` and its level parts times `slide`, then on with its drag and pull.
    #[allow(clippy::too_many_arguments)]
    fn grounded(&self, s: &Step, e: &Emitter, r: &dyn Fn(u32) -> f32, born: f32, origin: &dyn Fn(f32) -> ([f32; 3], f32), when: f32, now: f32, g: Ground) -> [f32; 3] {
        let follows = self.goes_with(s, e, now);
        let plane = |w: f32| {
            let from = if follows { w } else { born };
            let base = if g.world { s.floor_at } else { origin(from).0[1] };
            base + g.at * self.emitter_scale(s, from, now)[1] * UNIT
        };
        let age = (when - born).max(0.);
        let (mut over, mut last) = (false, None);
        for k in 0..=age.floor() as u32 {
            let w = born + k as f32;
            let (at, level) = (self.unstopped(s, e, r, born, origin, w, now), plane(w));
            if over && at[1] <= level {
                let was: [f32; 3] = last.unwrap_or(at);
                let way: [f32; 3] = std::array::from_fn(|a| at[a] - was[a]);
                return self.after_hit(s, e, born, origin, g, follows, [at[0], level, at[2]], way, age - k as f32, now);
            }
            over |= at[1] > level;
            last = Some(at);
        }
        let mut at = self.unstopped(s, e, r, born, origin, when, now);
        if over {
            at[1] = at[1].max(plane(when));
        }
        at
    }

    /// Where a particle that hit the plane at `hit` going `way` (a frame) is `left` frames on.
    #[allow(clippy::too_many_arguments)]
    fn after_hit(&self, s: &Step, e: &Emitter, born: f32, origin: &dyn Fn(f32) -> ([f32; 3], f32), g: Ground, follows: bool, hit: [f32; 3], way: [f32; 3], left: f32, now: f32) -> [f32; 3] {
        let spent = |hits: i32| g.kind == 1 || (g.hits >= 0 && hits >= g.hits);
        if spent(1) {
            return hit;
        }
        // The pull in the world, a frame: the emitter's fall turned as its set is.
        let from = if Self::turns_with_set(e) { now } else { born };
        let scale = self.emitter_scale(s, from, now);
        let pull = Anchor { pos: [0.; 3], yaw: origin(from).1 }.place(tilted(std::array::from_fn(|a| scale[a] * e.fall[a]), self.leant(s, from)));
        let drag = if e.drag > 0. && e.drag < 1. { e.drag } else { 1. };
        let bounced = |v: [f32; 3]| [v[0] * g.slide, -v[1] * g.keep, v[2] * g.slide];
        let (mut at, mut v, mut hits) = (hit, bounced(way), 1);
        for _ in 0..left.floor() as u32 {
            at = std::array::from_fn(|a| at[a] + v[a]);
            if at[1] <= hit[1] && v[1] <= 0. {
                hits += 1;
                at[1] = hit[1];
                if spent(hits) {
                    return at;
                }
                v = bounced(v);
            } else {
                v = std::array::from_fn(|a| v[a] * drag + pull[a]);
            }
        }
        let frac = left - left.floor();
        [at[0] + v[0] * frac, (at[1] + v[1] * frac).max(hit[1]), at[2] + v[2] * frac]
    }

    /// The own turn (radians) of a set that goes with a model by its turn: added where a `particle_turn` of the set is.
    fn follow_turn(&self, handle: u32, frame: f32) -> [f32; 3] {
        self.followed("particle", handle, frame).filter(|p| p.on_turn != 0).map_or([0.; 3], |p| p.turn.three().map(f32::to_radians))
    }

    /// A card's or mesh's turn with that of the joint its set hangs on at `frame` put on top, where the follow takes the turn
    /// (BUG-5e1a7c98). The joint's is told in its model, which stands faced `yaw`.
    fn jointed(&self, handle: u32, frame: f32, yaw: f32, turn3: [f32; 3]) -> [f32; 3] {
        let held = self.followed("particle", handle, frame).filter(|p| p.on_turn != 0 && !p.point_turn.is_empty());
        let Some(p) = held else { return turn3 };
        let at = (frame - p.at).clamp(0., (p.point_turn.len() - 1) as f32);
        let (a, b) = (p.point_turn[at.floor() as usize], p.point_turn[at.ceil() as usize]);
        // (the nearer of the two ways round, and a unit turn again after the mix)
        let near = if (0..4).map(|i| a[i] * b[i]).sum::<f32>() < 0. { -1. } else { 1. };
        let mixed: [f32; 4] = std::array::from_fn(|i| a[i] + (near * b[i] - a[i]) * at.fract());
        let length = mixed.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        let [x, y, z, w] = mixed.map(|v| v / length);
        let cross = |u: [f32; 3], v: [f32; 3]| [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        euler_yxz(|v| {
            let v = tilted(tilted(v, turn3), [0., -yaw, 0.]);
            let half = cross([x, y, z], v).map(|c| 2. * c);
            let more = cross([x, y, z], half);
            tilted(std::array::from_fn(|i| v[i] + w * half[i] + more[i]), [0., yaw, 0.])
        })
    }

    /// The way a set told to turn itself is travelling at `f`: none where it is not told to, or stands. A Let's Go set that has
    /// arrived keeps the way it came.
    fn way_of(&self, s: &Step, f: f32, stood: &Stood, anchor: &impl Fn(usize, u32) -> Anchor) -> Option<[f32; 3]> {
        self.steps.iter().rev().find(|p| p.what == "particle_auto_turn" && p.handle == s.handle && p.at <= f).filter(|p| p.on != 0)?;
        let mut at = f;
        loop {
            let was = self.placed("particle", s.handle, at - 1., stood, anchor).0;
            let now = self.placed("particle", s.handle, at, stood, anchor).0;
            let way: [f32; 3] = std::array::from_fn(|a| now[a] - was[a]);
            if way.iter().map(|v| v * v).sum::<f32>() > 1e-8 {
                return Some(way);
            }
            at -= 1.;
            if !self.lets_go() || at <= s.at {
                return None;
            }
        }
    }

    /// `set_roll`, with the lean of a set laid along its way.
    fn leant(&self, s: &Step, frame: f32) -> [f32; 3] {
        let [x, y, z] = self.set_roll(s.handle, frame);
        [x + s.lean, y, z]
    }

    /// The turn about x and z (radians) a set's latest turn command gives it by `frame`, and its own turn beside the model it
    /// goes with; its turn about the upright is the way it faces (`sprites`).
    fn set_roll(&self, handle: u32, frame: f32) -> [f32; 3] {
        let turn = self.steps.iter().rev().find(|p| p.what == "particle_turn" && p.handle == handle && p.at <= frame);
        let [x, y, z] = turn.map_or([0.; 3], |p| [p.rot[0].to_radians(), 0., p.rot[2].to_radians()]);
        let [more_x, _, more_z] = self.turn_offset(handle, frame);
        let [own_x, _, own_z] = self.follow_turn(handle, frame);
        [x + more_x + own_x, y, z + more_z + own_z]
    }

    /// The turn (radians) added to a set's own by `frame`: each offset command goes from the offset before it, over its span, to
    /// its own, or on by its own where it is relative, as the set's turns are (a reading).
    fn turn_offset(&self, handle: u32, frame: f32) -> [f32; 3] {
        self.steps.iter().filter(|p| p.what == "particle_turn_offset" && p.handle == handle && p.at <= frame).fold([0.; 3], |was, p| {
            let k = share(p, frame, p.to - p.at);
            std::array::from_fn(|i| was[i] + (p.rot[i].to_radians() - if p.relative != 0 { 0. } else { was[i] }) * k)
        })
    }

    /// The same, from its emitter's point and in the emitter's own units.
    /// `stood`: the frame the emitter stands at (its keyed turn and its own travel) for a part that goes with it; `when` but for the
    /// way a part lies along, which is its own step in the emitter's axes as they are now, the emitter's travel never in it.
    #[allow(clippy::too_many_arguments)]
    fn free(&self, s: &Step, e: &Emitter, r: &dyn Fn(u32) -> f32, born: f32, when: f32, stood: f32, now: f32) -> [f32; 3] {
        let follows = self.goes_with(s, e, now);
        let turns = Self::turns_with_set(e);
        let scale = self.emitter_scale(s, if turns { when } else { born }, now);
        // (the set's middle moves as large as the set is now, for one that goes with it)
        let middle = self.emitter_scale(s, if follows { when } else { born }, now);
        let age = when - born;
        // The emitter's own keys count from the effect's start; its place, turn and scale go on for a particle that goes with it.
        let since = |f: f32| f - (s.at - s.ahead);
        let stands = since(if turns { when } else { born });
        // Where it is born and the way out of the emitter, the same all its life.
        let own = [r(1), r(2), r(3), r(10)];
        let (from, way) = if e.shape == "points" { point_of(&e.points, own[0]) } else if e.shape == "cone" { cone(e.arc, e.angle, e.hollow, own) } else if e.shape == "donut" { donut(e.arc, e.tube / e.radius[0].max(1e-3), own) } else if e.arc_z { birth_about_z(&e.shape, e.arc, e.hollow, own) } else { birth(&e.shape, e.arc, e.arc_from, e.hollow, own) };
        // Where on the shape, and its speed out of it, turn with the shape.
        let mut start: [f32; 3] = std::array::from_fn(|a| (from[a] * e.radius[a] + way[a] * e.length * r(11)) * at_keys(&e.radius_over, since(born), a + 1, 1.) + (2. * r(4 + a as u32) - 1.) * e.scatter[a]);
        // Let's Go's line has its own length and centre, along the emitter's z.
        if let Some([length, centre]) = e.line.filter(|_| e.shape == "line_z") {
            start = std::array::from_fn(|a| if a == 2 { length * (own[2] - (1. + centre) * 0.5) } else { 0. } + way[a] * e.length * r(11));
        }
        let (speed_now, push_now) = (at_keys(&e.out_over, since(born), 1, e.speed), at_keys(&e.push_over, since(born), 1, e.push));
        let mut out_of: [f32; 3] = way.map(|w| w * speed_now);
        // The way out from the emitter's own axis, level before the tilt: a particle's own direction about it.
        let wide = (way[0] * way[0] + way[2] * way[2]).sqrt().max(1e-6);
        let mut outward = [way[0] / wide, 0., way[2] / wide].map(|v| v * e.outward);
        let tilt: [f32; 3] = std::array::from_fn(|a| at_keys(&e.tilt_over, since(if follows { stood } else { born }), a + 1, e.tilt[a]));
        // (a fixed tilt the maker has put in `tilted`'s order; keys are as the file says them)
        let turn = if e.tilt_over.is_empty() { tilted } else { turned_xyz };
        if tilt != [0.; 3] {
            (start, out_of, outward) = (turn(start, tilt), turn(out_of, tilt), turn(outward, tilt));
        }
        let direction = if e.tilt_over.is_empty() { e.direction } else { turned_xyz(e.direction, tilt) };
        let direction = if e.spread > 0. { spread_about(direction, e.spread, [r(28), r(29)]) } else { direction };
        // The share of its speed this particle keeps, and the way straight out from the emitter.
        let keeps = e.speed_share.map_or(1., |low| low + (1. - low) * r(15));
        let kept = 1. - e.speed_random * r(22);
        let outward = outward.map(|v| v * kept);
        let from_middle = if start == [0.; 3] { way } else { start };
        let far = from_middle.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        // Unity's axes are mirrored as the game's points are: x turns over, and with it the turns about y and z.
        let (velocity, orbit) = ([-e.velocity[0], e.velocity[1], e.velocity[2]], [e.orbit[0], -e.orbit[1], -e.orbit[2]]);
        let (run, fell) = (travel(e.drag, age).0, fallen(e.drag, age, e.fall_whole));
        // (a speed limit takes its share off what is laid on over the life as well)
        let laid = if e.damps_all { run } else { age };
        // A speed that changes over the life: the way gone is by the mean of what it has been times.
        let lives = e.life_at(since(born)) * (1. - e.life_random * r(0));
        let pace = mean_to(&e.speed_over, age / lives.max(1e-3));
        let (run, laid) = (run * pace, laid * pace);
        // Where the emitter itself has moved to: by the particle's birth, or by now where the particle goes with it.
        // (a child's keys count from the frame its parent's particle bore it, BUG-5e1a7c2f)
        let moved = along_path(&e.path, if follows { stood } else { born } - s.born_by.unwrap_or(s.at + e.delay));
        let moved = s.born_turn.map_or(moved, |turn| turned_xyz(moved, turn));
        // Blended toward a way of the particle's own, then toward straight out from the emitter's middle through where it was born.
        let toward = |from: [f32; 3], to: [f32; 3], share: f32| -> [f32; 3] { std::array::from_fn(|a| from[a] + (to[a] * e.speed - from[a]) * share) };
        if e.way_random > 0. {
            let (up, round) = (r(26) * 2. - 1., r(27) * std::f32::consts::TAU);
            let flat = (1. - up * up).max(0.).sqrt();
            out_of = toward(out_of, [flat * round.cos(), up, flat * round.sin()], e.way_random.min(1.));
        }
        if e.way_out > 0. {
            let born_at: [f32; 3] = std::array::from_fn(|a| start[a] + moved[a]);
            let long = born_at.iter().map(|v| v * v).sum::<f32>().sqrt();
            if long > 1e-6 {
                out_of = toward(out_of, born_at.map(|v| v / long), e.way_out.min(1.));
            }
        }
        let mut own: [f32; 3] = std::array::from_fn(|a| {
            let speed = (out_of[a] * keeps + direction[a] * push_now) * kept + outward[a];
            start[a] + (r(4 + a as u32) - 0.5) * e.position_random + speed * run + velocity[a] * keeps * laid + from_middle[a] / far * e.radial * laid
        });
        // A spin field of Let's Go's (BUG-5e1a7c81, design/aurora-strands-design-1231.md): it turns the place alone, never the speed.
        let spun = self.lets_go() && orbit != [0.; 3];
        if e.magnet[0] != 0. || spun {
            // Frame by frame: the way by the speed, then the speed by its drag, its fall and the pull toward the point, then the
            // place turned about the spin's axis and moved outward from it.
            let [power, x, y, z, on @ ..] = e.magnet;
            let mut place: [f32; 3] = std::array::from_fn(|a| start[a] + (r(4 + a as u32) - 0.5) * e.position_random);
            let mut speed: [f32; 3] = std::array::from_fn(|a| (out_of[a] * keeps + direction[a] * push_now) * kept + outward[a]);
            let (drag, age) = (if e.drag > 0. { e.drag } else { 1. }, age.max(0.));
            for step in 0..age.ceil() as u32 {
                let share = (age - step as f32).min(1.);
                for a in 0..3 {
                    place[a] += speed[a] * share;
                    speed[a] = speed[a] * drag + e.fall[a];
                    if on[a] != 0. && power != 0. {
                        speed[a] += ([x, y, z][a] - place[a] - speed[a]) * power;
                    }
                }
                if spun {
                    place = tilted(place, orbit.map(|v| v * share));
                    let axis: [bool; 3] = std::array::from_fn(|a| orbit[a] != 0.);
                    let far = (0..3).filter(|a| !axis[*a]).map(|a| place[a] * place[a]).sum::<f32>().sqrt();
                    if far > 1e-6 {
                        let by = (far + e.orbit_out * share) / far;
                        place = std::array::from_fn(|a| if axis[a] { place[a] } else { place[a] * by });
                    }
                }
            }
            // (the pull is the whole of the flight: what else was laid on above is kept out)
            own = place;
        }
        // Brilliant Diamond's `orbit` is Unity's velocity about the axis: it turns whatever flight stands.
        if orbit != [0.; 3] && !spun {
            own = tilted(own, orbit.map(|v| v * age));
        }
        if e.converge > 0. {
            let left = (1. - e.converge.min(1.)).powf(age.max(0.));
            own = own.map(|v| v * left);
        }
        // The drifting field, read along the particle's way; each particle reads it at a place of its own (ours).
        let drift = e.noise.as_ref().map_or([0.; 3], |n| {
            n.drift(age, lives, [r(23), r(24), r(25)].map(|v| v * 64.), &|a| {
                let gone = travel(e.drag, a).0;
                std::array::from_fn(|i| start[i] + (out_of[i] * keeps + direction[i] * push_now) * kept * gone + velocity[i] * keeps * a)
            })
        });
        let fall = if e.magnet[0] != 0. || spun { [0.; 3] } else if e.fall_over.is_empty() { e.fall.map(|f| f * fell) } else { fallen_by(&e.fall_over, e.drag, since(born), age) };
        // (the emitter's own scale spreads what stands about it, not the emitter itself)
        std::array::from_fn(|a| middle[a] * moved[a] + scale[a] * at_keys(&e.scale_over, stands, a + 1, 1.) * (own[a] + fall[a] + drift[a]))
    }

    /// Where a particle of `e` is at `when` (`free`), stood on the floor it bounces on: hopping after it came down, then lying.
    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::too_many_arguments)]
    fn flown(&self, s: &Step, e: &Emitter, r: &dyn Fn(u32) -> f32, born: f32, when: f32, stood: f32, now: f32) -> [f32; 3] {
        let mut at = self.free(s, e, r, born, when, stood, now);
        if e.bounce.is_some() {
            let life = e.life * (1. - e.life_random * r(0));
            if let Some((hit, hop, floor)) = self.landed(s, e, r, born, now, life) {
                let u = when - born - hit;
                if u >= 0. {
                    at[1] = floor + if u < hop.1 { (hop.0 * u * (1. - u / hop.1)).max(0.) } else { 0. };
                }
            }
        }
        at
    }

    /// Of a particle that comes down on its floor: the age it does, its hop's (speed upward a frame, frames), and the floor.
    #[allow(clippy::too_many_arguments)]
    fn landed(&self, s: &Step, e: &Emitter, r: &dyn Fn(u32) -> f32, born: f32, now: f32, life: f32) -> Option<(f32, (f32, f32), f32)> {
        let hit = self.lands(s, e, r, born, now, life)?;
        let (height, follows) = (e.floor?, self.goes_with(s, e, now));
        let floor = height * self.emitter_scale(s, if follows { born + hit } else { born }, now)[1];
        let up = e.bounce.map_or(0., |[kept, _]| {
            let y = |age: f32| self.free(s, e, r, born, born + age, born + age, now)[1];
            kept * (y((hit - 1.).max(0.)) - y(hit)).max(0.)
        });
        let down = -e.fall[1] * self.emitter_scale(s, born, now)[1];
        let frames = if down > 0. { 2. * up / down } else { 0. };
        Some((hit, (up, frames), floor))
    }

    /// The age at which a particle that came down on its floor is gone: at once, or (`bounce`) when its meetings with the floor
    /// have taken its life: one as it comes down, one after its hop, then one every frame it lies.
    #[allow(clippy::too_many_arguments)]
    fn gone_at(&self, s: &Step, e: &Emitter, r: &dyn Fn(u32) -> f32, born: f32, now: f32, life: f32) -> Option<f32> {
        let (hit, hop, _) = self.landed(s, e, r, born, now, life)?;
        let Some([_, loss]) = e.bounce else { return Some(hit) };
        let taken = loss * life;
        let end = life - taken;
        let second = hit + hop.1;
        if hit >= end || second >= end {
            return Some(hit.max(end));
        }
        Some(second + (end - taken - second).max(0.) / (1. + taken))
    }

    #[allow(clippy::too_many_arguments)]
    fn emit(&self, frame: f32, s: &Step, n: usize, emitters: &[Emitter], origin: &dyn Fn(f32) -> ([f32; 3], f32), last: f32, out: &mut Vec<Sprite>) {
        let e = &emitters[n];
        let mut alive = 0;
        // The space Let's Go measures a way in: the set's own. Diamond's rate by distance is the world's.
        let own = |f: f32| if self.lets_go() { self.emitter_scale(s, f, frame) } else { [1.; 3] };
        // A child is born from its parent's particles, and a child of a child from its own parent's (two generations); any other
        // fires of itself.
        let above = |p: &Emitter| p.born_of.as_ref().and_then(|g| Some((g.clone(), emitters.get(g.emitter)?)));
        let born_of = e.born_of.as_ref().and_then(|of| Some((of, emitters.get(of.emitter)?)))
            .filter(|(of, parent)| of.emitter != n && above(parent).is_none_or(|(g, grand)| g.emitter != n && g.emitter != of.emitter && grand.born_of.is_none()));
        let Some((of, parent)) = born_of else {
            let mut fired = births(e, s.at - s.ahead + e.delay, frame, last, e.keep());
            fired.extend(trail(e, s.at - s.ahead + e.delay, frame, last, &|f| origin(f).0, &own, e.keep(), (self.rate / 30.).max(1.)));
            self.particles(frame, s, n, e, fired, origin, &|_| ([1.; 4], 0., 1.), &mut alive, out);
            return;
        };
        // The parent's particles, those gone too for as long as a child of theirs may still be seen.
        let Some((g, grand)) = above(parent) else {
            let keep = parent.life + e.life + e.duration;
            let mut held = births(parent, s.at - s.ahead + parent.delay, frame, last, keep);
            held.extend(trail(parent, s.at - s.ahead + parent.delay, frame, last, &|f| origin(f).0, &own, keep, (self.rate / 30.).max(1.)));
            self.bear(frame, s, n, e, of, parent, held, origin, &mut alive, out);
            return;
        };
        // A child of a child: its parent's particles are born from each of the grandparent's, where that one then is.
        let keep = grand.life + parent.life + parent.duration + e.life + e.duration;
        let mut first = births(grand, s.at - s.ahead + grand.delay, frame, last, keep);
        first.extend(trail(grand, s.at - s.ahead + grand.delay, frame, last, &|f| origin(f).0, &own, keep, (self.rate / 30.).max(1.)));
        for (index, born) in first {
            let gr = |d: u32| roll(s.handle ^ s.toss, grand.shares.unwrap_or(g.emitter as u32), index, d);
            let life = grand.life_at(born - (s.at - s.ahead)) * (1. - grand.life_random * gr(0));
            let (start, end) = (born + life * g.at + parent.delay, born + life);
            let until = if g.at < 1. { end } else { f32::INFINITY };
            if life <= 0. || start > frame || start > until {
                continue;
            }
            let at = |when: f32| self.flight(s, grand, &gr, born, origin, when, frame);
            let there = |when: f32| (at(when.min(end)), origin(when.min(end)).1);
            let by_parent;
            let s = if parent.path.is_empty() {
                s
            } else {
                let born_turn = (!grand.tilt_over.is_empty()).then(|| std::array::from_fn(|a| at_keys(&grand.tilt_over, start - (s.at - s.ahead), a + 1, 0.)));
                by_parent = Step { born_by: Some(start), born_turn, ..s.clone() };
                &by_parent
            };
            let mut held = births(parent, start, frame, until, keep);
            held.extend(trail(parent, start, frame, until, &at, &own, keep, (self.rate / 30.).max(1.)));
            for particle in &mut held {
                particle.0 = particle.0.wrapping_add(index.wrapping_mul(1_000_003));
            }
            self.bear(frame, s, n, e, of, parent, held, &there, &mut alive, out);
        }
    }

    /// The age at which a particle of `e` born at `born` comes down on its floor, if it does within its life: the first frame it
    /// is at or under the plane after being over it.
    #[allow(clippy::too_many_arguments)]
    fn lands(&self, s: &Step, e: &Emitter, r: &dyn Fn(u32) -> f32, born: f32, frame: f32, life: f32) -> Option<f32> {
        let (height, follows) = (e.floor?, self.goes_with(s, e, frame));
        let mut over = false;
        for k in 0..=life.ceil() as u32 {
            let age = (k as f32).min(life);
            // (the particle's own place about its emitter, and the floor as large as that is made then)
            let floor = height * self.emitter_scale(s, if follows { born + age } else { born }, frame)[1];
            let y = self.free(s, e, r, born, born + age, born + age, frame)[1];
            if over && y <= floor {
                return Some(age);
            }
            over |= y > floor;
        }
        None
    }

    /// The particles of emitter `n` born from the parent's particles `held`, which fly from `origin`.
    #[allow(clippy::too_many_arguments)]
    fn bear(&self, frame: f32, s: &Step, n: usize, e: &Emitter, of: &BornOf, parent: &Emitter, held: Vec<(u32, f32)>, origin: &dyn Fn(f32) -> ([f32; 3], f32), alive: &mut usize, out: &mut Vec<Sprite>) {
        for (index, born) in held {
            let pr = |d: u32| roll(s.handle ^ s.toss, parent.shares.unwrap_or(of.emitter as u32), index, d);
            let life = parent.life_at(born - (s.at - s.ahead)) * (1. - parent.life_random * pr(0));
            let hit = self.lands(s, parent, &pr, born, frame, life);
            if of.hit && hit.is_none() {
                continue;
            }
            let gone = hit.unwrap_or(life);
            let (start, end) = (born + gone * of.at + e.delay, born + gone);
            if life <= 0. || start > frame {
                continue;
            }
            // Born with its parent's particle it stops with it; born at its death it runs its own time.
            let until = if of.at < 1. { end } else { f32::INFINITY };
            if start > until {
                continue;
            }
            let at = |when: f32| self.flight(s, parent, &pr, born, origin, when, frame);
            let there = |when: f32| (at(when.min(end)), origin(when.min(end)).1);
            let own = |f: f32| if self.lets_go() { self.emitter_scale(s, f, frame) } else { [1.; 3] };
            let mut fired = births(e, start, frame, until, e.keep());
            fired.extend(trail(e, start, frame, until, &at, &own, e.keep(), (self.rate / 30.).max(1.)));
            for particle in &mut fired {
                particle.0 = particle.0.wrapping_add(index.wrapping_mul(1_000_003));
            }
            let takes = |what: &str| of.inherit.iter().any(|t| t == what);
            // What the parent's particle is like as a child's is born.
            let taken = |when: f32| {
                let t = ((when - born) / life).clamp(0., 1.);
                let bright = if parent.bright > 0. { parent.bright } else { 1. };
                let colour = if takes("colour") {
                    let [r, g, b] = [1, 2, 3].map(|a| at_keys(&parent.colour, t, a, 1.) * at_keys(&parent.tint, t, a, 1.) * bright);
                    [r, g, b, at_keys(&parent.alpha, t, 1, 1.) * at_keys(&parent.tint_alpha, t, 1, 1.)]
                } else {
                    [1.; 4]
                };
                let turn = if takes("rotation") {
                    let spin = parent.spin + (pr(11) - 0.5) * parent.spin_random;
                    parent.turn_random * (pr(9) - 0.5) + parent.rotation * (1. - parent.rotation_random * pr(12)) + spin * travel(parent.spin_drag, when - born).0
                } else {
                    0.
                };
                // (that particle's own size, its chance and all)
                let size = if takes("size") { at_keys(&parent.grow, t, 1, 1.) * (1. - parent.size_random[0] * pr(7)) } else { 1. };
                (colour, turn, size)
            };
            let by_parent;
            let of_its_own = if e.path.is_empty() {
                s
            } else {
                let born_turn = (!parent.tilt_over.is_empty()).then(|| std::array::from_fn(|a| at_keys(&parent.tilt_over, start - (s.at - s.ahead), a + 1, 0.)));
                by_parent = Step { born_by: Some(start), born_turn, ..s.clone() };
                &by_parent
            };
            self.particles(frame, of_its_own, n, e, fired, &there, &taken, alive, out);
        }
    }

    /// The particles of emitter `n` born at `fired`, as they are drawn; `taken` gives what one born at a frame takes over from a
    /// parent (its colour to multiply by, its turn to add).
    #[allow(clippy::too_many_arguments)]
    fn particles(&self, frame: f32, s: &Step, n: usize, e: &Emitter, fired: Vec<(u32, f32)>, origin: &dyn Fn(f32) -> ([f32; 3], f32), taken: &dyn Fn(f32) -> ([f32; 4], f32, f32), alive: &mut usize, out: &mut Vec<Sprite>) {
        let follows = self.goes_with(s, e, frame);
        let turns = Self::turns_with_set(e);
        let stopped = self.steps.iter().find(|p| p.what == "particle_stop" && p.handle == s.handle && p.at >= s.at).map(|p| p.at);
        // A part its file marks to fade at a stop
        let faded = stop_fade(e.fade_out, stopped, frame);
        if faded <= 0. {
            return;
        }
        // Every particle is as large as its set is made now, whether it goes with its emitter or not (Let's Go's programs size both
        // by one number of the emitter at the frame drawn); one that does not go keeps only the place it was born at.
        let now = self.emitter_scale(s, frame, frame);
        // Over the guard's count the emitter is thinned over all its ages: cut at the count, the oldest alone were kept, and no
        // particle was seen young.
        let since = |f: f32| f - (s.at - s.ahead);
        let living = fired.iter().filter(|(index, born)| e.endless || frame - born < e.life_at(since(*born)) * (1. - e.life_random * roll(s.handle ^ s.toss, e.shares.unwrap_or(n as u32), *index, 0)) * e.stays()).count();
        // The emitter's own colours and alphas, as they are now: every living particle takes them.
        let own_colour: [f32; 3] = std::array::from_fn(|i| at_keys(&e.own_colour, since(frame), i + 1, 1.));
        let own_colour_2: [f32; 3] = std::array::from_fn(|i| at_keys(&e.own_colour_2, since(frame), i + 1, 1.));
        let (own_alpha, own_alpha_2) = (at_keys(&e.own_alpha, since(frame), 1, 1.), at_keys(&e.own_alpha_2, since(frame), 1, 1.));
        // (Let's Go says no limit of its own: its count is drawn whole, TOXIC's 300 droplets, up to the bound on births)
        let most = if e.most > 0 { e.most as usize } else if self.lets_go() { 10 * MOST } else { MOST };
        let share = most as f32 / living.max(most) as f32;
        // The points of a line through the particles: (birth, place, colour, width), and a particle of it to be drawn as.
        let (mut line, mut as_one) = (Vec::new(), None);
        for (index, born) in fired {
            // (the second chance is the turn about the shape: in equal parts, each particle takes the next)
            // (9, 11, 12, 16 to 18 and 20 are the turns: a part born with another takes that one's)
            let turner = |d: u32| e.turns_with.filter(|_| matches!(d, 9 | 11 | 12 | 16..=18 | 20)).or(e.shares).unwrap_or(n as u32);
            // (a ball's parts stand on an even spiral: the height by the part's number, the turn by the golden share; the engine's own
            // table of points is not in the files, a reading)
            // (and in equal parts by a table, `points`: the particle takes its own point of it)
            let ball = (e.sphere_parts > 0 && matches!(e.shape.as_str(), "sphere" | "points")).then(|| if e.parts_pick == "chance" {
                ((roll(s.handle ^ s.toss, turner(45), index, 45) * e.sphere_parts as f32) as u32).min(e.sphere_parts - 1)
            } else {
                index % e.sphere_parts
            });
            let r = |d: u32| match ball {
                Some(k) if d == 1 => (k as f32 + 0.5) / e.sphere_parts as f32,
                Some(k) if d == 2 => (k as f32 * 0.618_034).fract(),
                _ if d == 2 && e.parts > 0 => part_turn(e, s.handle ^ s.toss, turner, index),
                _ if d == 3 && e.line_parts > 0 && e.line.is_some() => line_share(e, born_number(index, (e.count.round() as u32).max(1)), roll(s.handle ^ s.toss, turner(45), index, 45)),
                _ => roll(s.handle ^ s.toss, turner(d), index, d),
            };
            let life = e.life_at(since(born)) * (1. - e.life_random * r(0));
            let age = frame - born;
            // A trail that does not go with its particle is seen until its tail reaches the particle's end.
            if life <= 0. || (!e.endless && age >= life * e.stays()) || *alive >= most || (share < 1. && r(15) >= share) || (e.line_less > 0. && r(48) < e.line_less) {
                continue;
            }
            // (a particle that came down on its floor is gone; its colour and size over life stay counted by its whole life)
            if self.gone_at(s, e, &r, born, frame, life).is_some_and(|gone| age >= gone) {
                continue;
            }
            *alive += 1;
            // (what a particle shows over its life is read by the whole steps it has lived, so that the first picture of it, which
            // falls up to a step after its birth, shows its birth: a large one is seen at its size. A reading of the engine's steps)
            // (Let's Go draws 30 pictures a second and counts its moves in 60ths: a particle there has lived whole pictures, two frames
            // each. BUG-5e1a7bf6: read by frames, SUPERPOWER's ring showed a hard green that stands in none of the game's pictures)
            let pace = self.rate / 30.;   // frames to one picture
            let lived = if pace > 1. { ((frame / pace).floor() * pace - born).max(0.) } else { age.floor() };
            let t = if e.endless { (lived / life).fract() } else { (lived / life).min(1.) };
            let run = (born - (s.at - s.ahead + e.delay)) / e.duration.max(1.);
            let born_in = if e.again { run.rem_euclid(1.) } else { run };
            let born_size = at_keys(&e.size_birth, born_in, 1, 1.);
            let born_size = if e.size_birth_low.is_empty() {
                born_size
            } else {
                let low = at_keys(&e.size_birth_low, born_in, 1, 1.);
                low + (born_size - low) * r(7)
            };
            let (over, turned, sized) = taken(born);
            let place = |age: f32| self.flight(s, e, &r, born, origin, born + age, frame);
            let pos = place(age);
            // The way it flies, from a frame of its own path about its emitter: a beam flies 0.00002 m a frame only to say its way, less than the
            // sway of the node it goes with, and lost in a battle's own numbers (its stage stands 4000 m off).
            let flight: Option<([f32; 3], f32)> = (e.draw == "stretched" || e.draw == "heading" || e.draw == "along" || e.stands == "way").then(|| {
                // (a part that lies along its step takes the emitter as it stands now at both ends: its travel is no way of the part's)
                let own = e.draw == "along" || e.draw == "stretched";
                let one = |age: f32| self.flown(s, e, &r, born, born + age, if own { frame } else { born + age }, frame);
                let step = |from: f32, to: f32| (one(from), one(to));
                let (mut a, mut b) = step((age - 1.).max(0.), age.max(1.));
                // (a mesh that has stopped stands on as it set out)
                if e.stands == "way" && (0..3).all(|i| (b[i] - a[i]).abs() < 1e-3) {
                    (a, b) = step(0., 1.);
                }
                let yaw = origin(if turns { frame } else { born }).1;
                let roll = self.leant(s, if turns { frame } else { born });
                let way = Anchor { pos: [0.; 3], yaw }.place(tilted(std::array::from_fn(|i| b[i] - a[i]), roll));
                let far = way.iter().map(|v| v * v).sum::<f32>().sqrt();
                (far > 1e-8).then(|| (way.map(|v| v / far), far))
            }).flatten();
            // Let's Go's program lays such a part across the emitter's own upright, not the world's (BUG-5e1a7bfd).
            let across = (e.draw == "along").then(|| {
                let stands = since(if turns { frame } else { born });
                let tilt: [f32; 3] = std::array::from_fn(|a| at_keys(&e.tilt_over, stands, a + 1, e.tilt[a]));
                let yaw = origin(if turns { frame } else { born }).1;
                let roll = self.leant(s, if turns { frame } else { born });
                [[0., 1., 0.], [0., 0., 1.]].map(|axis| {
                    let turned = if e.tilt_over.is_empty() { tilted(axis, tilt) } else { turned_xyz(axis, tilt) };
                    let way = Anchor { pos: [0.; 3], yaw }.place(tilted(turned, roll));
                    let far = way.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
                    way.map(|v| v / far)
                })
            });
            let born_as: [f32; 3] = std::array::from_fn(|a| at_keys(&e.size_over, born - (s.at - s.ahead), a + 1, e.size[a]));
            let flickered = e.flicker.as_ref().map_or(1., |f| f.at(age, r(43)));
            let swells = if e.flicker.as_ref().is_some_and(|f| f.size) { flickered } else { 1. };
            let grown_at = |a: usize, t: f32| born_as[a] * (1. - e.size_random[a] * r(7)) * at_keys(&e.grow, t, a + 1, 1.) * born_size * now[a] * UNIT * sized * swells;
            let grown = |a: usize| grown_at(a, t);
            let bright = if e.bright > 0. { e.bright } else { 1. };
            // Where in its keys a particle reads its colours, and its share between the two ends of a colour said as two.
            let (at, share) = (if e.colour_pick { r(14) } else { t }, r(13));
            let between = |low: f32, high: f32| low + (high - low) * share;
            let colour = |keys: &[[f32; 4]], low: &[[f32; 4]], a: usize| {
                let high = at_keys(keys, at, a, 1.);
                if low.is_empty() { high } else { between(at_keys(low, at, a, 1.), high) }
            };
            let alpha = |keys: &[[f32; 2]], low: &[[f32; 2]]| {
                let high = at_keys(keys, t, 1, 1.);
                if low.is_empty() { high } else { between(at_keys(low, t, 1, 1.), high) }
            };
            let second_alpha = || alpha(&e.alpha_2, &e.alpha_2_low) * own_alpha_2;
            let gain = || if e.alpha_gain { second_alpha() } else { 1. };
            let tinted_by: [f32; 3] = std::array::from_fn(|i| colour(&e.tint, &e.tint_low, i + 1));
            let own: [f32; 3] = std::array::from_fn(|i| colour(&e.colour, &e.colour_low, i + 1) * bright * tinted_by[i] * own_colour[i]);
            let mut rgba = [own[0] * over[0], own[1] * over[1], own[2] * over[2], if e.solid && (e.alpha_ref.is_none() || e.one_alpha) { 1. } else { alpha(&e.alpha, &e.alpha_low) * own_alpha * alpha(&e.tint_alpha, &e.tint_alpha_low) * gain() } * over[3]];
            let mut plus = [0.; 4];
            if !e.plus_colour.is_empty() {
                plus[..3].copy_from_slice(&std::array::from_fn::<f32, 3, _>(|i| colour(&e.plus_colour, &e.plus_colour_low, i + 1)));
            }
            if !e.plus_alpha.is_empty() {
                plus[3] = alpha(&e.plus_alpha, &e.plus_alpha_low) * over[3];
            }
            // A wearing picture: the particle's own alpha says how much is worn; every fade multiplies what is left.
            // (an iced mesh wears nothing: the pair carries its second colour's own alpha beside a 0)
            let iced = e.ice.len() == 4;
            let erode = if iced { Some([0., second_alpha()]) } else { (e.alpha_erode > 0 && !e.solid).then(|| {
                let worn = alpha(&e.alpha, &e.alpha_low) * own_alpha;
                let fade = second_alpha() * alpha(&e.tint_alpha, &e.tint_alpha_low) * over[3];
                rgba[3] = worn;
                [f32::from(e.alpha_erode), fade]
            }) };
            // The cell a sheet shows now, by its own words and the particle's `chance` number.
            let cell_by = |p: &Picture, chance: u32| -> u32 {
                let cells = (p.across * p.down).max(1);
                // A quarter-turned sheet's cells count from the far end (a reading).
                let counted = |cell: u32| if p.reversed { cells - 1 - cell } else { cell };
                let any = (r(chance) * cells as f32) as u32 % cells;
                let from = p.first_random.map(|[low, high]| low + (high - low) * r(chance));
                counted(if p.fps > 0. {
                    ((from.unwrap_or(0.) * cells as f32) + age * p.fps / 30.) as u32 % cells
                } else if p.every > 0. && matches!(p.play.as_str(), "clamp" | "loop") {
                    let steps = p.frames.max(1);
                    let at = (age.max(0.) / p.every) as u32;
                    if p.play == "loop" { (at + (from.unwrap_or(0.) * steps as f32) as u32) % steps % cells } else { at.min(steps - 1) % cells }
                } else if !p.frames_at.is_empty() || from.is_some() {
                    let at = if p.frames_at.is_empty() { t } else { at_keys(&p.frames_at, t, 1, 0.) };
                    ((from.unwrap_or(0.) + at.clamp(0., 0.9999)) * cells as f32) as u32 % cells
                } else {
                    match p.play.as_str() {
                        "held" => p.first % cells,
                        "random" if p.among > 0 => (r(chance) * p.among as f32) as u32 % p.among.min(cells),
                        "random" => any,
                        _ if p.frames > 1 => ((t * p.frames as f32) as u32).min(p.frames - 1) % cells,
                        _ => any,
                    }
                })
            };
            let cell = e.picture.as_ref().map_or(0, |p| cell_by(p, 8));
            // (a worn sheet goes by its own words, with a chance number of its own, else it shows the first's cell)
            let worn_cell = e.picture.as_ref().and_then(|p| p.second.as_deref()).map_or(0, |q| {
                if q.fps > 0. || q.every > 0. || !q.frames_at.is_empty() || q.first_random.is_some() || !q.play.is_empty() {
                    cell_by(q, 42)
                } else {
                    cell % (q.across * q.down).max(1)
                }
            });
            // A turn by a curve has gone the curve's mean so far of what its number would have (BUG-5e1a7c35).
            let lived_share = age / life;
            let turned_at = |keys: &[[f32; 2]], low: &[[f32; 2]]| if low.is_empty() { mean_to(keys, lived_share) } else { let l = mean_to(low, lived_share); l + (mean_to(keys, lived_share) - l) * r(44) };
            let spin = (e.spin + (r(11) - 0.5) * e.spin_random) * turned_at(&e.spin_keys, &e.spin_keys_low);
            let way = if r(31) < e.spin_flip { -1. } else { 1. };
            let turn = e.turn_random * (r(9) - 0.5) + way * (e.rotation * (1. - e.rotation_random * r(12)) + spin * travel(e.spin_drag, age).0) + turned;
            // A card stretched along its flight stands by that flight: only a half turn at birth turns it, end for end.
            let turn = if e.draw != "stretched" { turn } else if e.rotation.cos() < -0.999 { std::f32::consts::PI } else { 0. };
            // The material's word says whether the second colour is used; without it, a mask picture's or a mixing material's.
            let (combine, used) = match e.combine.as_str() {
                // A lit mesh: its light tables mix its two colours, whatever its picture's word says.
                _ if e.light.is_some() && e.mesh.is_some() => (Combine::Mix, true),
                // The ice combiner mixes its two colours whatever the word says.
                _ if iced => (Combine::Mix, true),
                "dissolve" if !e.dissolve.is_empty() => (Combine::Dissolve, true),
                "add" => (Combine::Add, true),
                "mix" => (Combine::Mix, true),
                "colour" | "picture" => (Combine::Product, false),
                // No word: a Let's Go file made earlier. Its second colour is used whatever its picture is stored as (`linear` says
                // how the picture's numbers are stored, nothing else). Brilliant Diamond's files say their word.
                _ => (Combine::Mix, e.mix || !self.screen || e.picture.as_ref().is_some_and(|p| p.linear)),
            };
            // (a rim the program lights takes the second colour whatever the combine's word says, and the body is the first alone)
            let used = used || e.lit_rim.is_some();
            let second = (used && !e.colour_2.is_empty())
                .then(|| std::array::from_fn(|i| colour(&e.colour_2, &e.colour_2_low, i + 1) * bright * tinted_by[i] * over[i] * own_colour_2[i]))
                .filter(|c: &[f32; 3]| iced || combine != Combine::Add || c.iter().any(|a| *a > 0.02));
            // Nothing to add leaves the first colour times the picture. Two colours that are one stay a mix: that one colour,
            // whatever the picture's own (times the picture, a bolt of THUNDERBOLT's was black where its picture is).
            let combine = if combine == Combine::Add && second.is_none() { Combine::Product } else { combine };
        let (all, set) = (self.particle_tint(frame), self.set_colour(s.handle, frame));
        let tint: [f32; 4] = std::array::from_fn(|i| all[i] * set[i]);
        let mut rgba: [f32; 4] = std::array::from_fn(|i| rgba[i] * tint[i]);
        let second = second.map(|c| std::array::from_fn(|i| c[i] * tint[i]));
        // A colour that takes nothing from its pictures (`combine` colour, `_ColorTextureExpression` 0) is mixed with itself, so no picture's
        // own colour has a say: times the picture, TAKE DOWN's comet was black where its grey pictures are dark (BUG-5e1a7be6).
        let (second, combine) = if e.combine == "colour" && combine == Combine::Product && e.lit_rim.is_none() { (Some([rgba[0], rgba[1], rgba[2]]), Combine::Mix) } else { (second, combine) };
        // (a wearing picture's fades multiply what is left of it, not how much is worn)
        let erode = match erode {
            Some([way, left]) if !iced => Some([way, left * faded]),
            other => {
                rgba[3] *= faded;
                plus[3] *= faded;
                other
            }
        };
        if e.draw == "none" && e.trail.is_none() {
            continue;
        }
        // A stretched particle is its own length long and as much more as it flies in the frames the file says.
        let long = if e.draw == "stretched" {
            let [length, frames] = if e.stretch == [0.; 2] { [1., 0.] } else { e.stretch };
            grown(1) * length + flight.map_or(0., |f| f.1) * frames
        } else {
            grown(1)
        };
        let turn3 = (e.turn3.is_some() || e.spin_across.is_some()).then(|| {
            let [x, y]: [f32; 2] = std::array::from_fn(|a| {
                let born = e.turn3.map_or(0., |t| t[a][0] * (1. - t[a][1] * r(16 + a as u32)));
                born + e.spin_across.map_or(0., |s| (s[a][0] + (r(19 + a as u32) - 0.5) * s[a][1]) * travel(e.spin_drag, age).0 * turned_at(&e.spin_across_keys[a], &e.spin_across_keys_low[a]))
            });
            [x, -y, -turn]
        });
        // A stretched mesh lies along its flight, and the emitter's turn is in the way it flies. Its own are left: the chance turn
        // and the spin about its length, and a half turn about x, which lays it end for end.
        let turn3 = if (e.draw == "stretched" || e.draw == "along") && e.mesh.is_some() {
            turn3.map(|_| {
                let born = e.turn3.filter(|t| t[1][1] != 0.).map_or(0., |t| t[1][0] * (1. - t[1][1] * r(17)));
                let spin = e.spin_across.map_or(0., |s| (s[1][0] + (r(20) - 0.5) * s[1][1]) * travel(e.spin_drag, age).0 * turned_at(&e.spin_across_keys[1], &e.spin_across_keys_low[1]));
                let end = if e.turn3.is_some_and(|t| t[0][0].cos() < -0.999) { std::f32::consts::PI } else { 0. };
                [end, -(born + spin), 0.]
            })
        } else {
            turn3
        };
        // The emitter's turn by the frame, for a card or mesh that stands in its frame.
        let stands = since(if turns { frame } else { born });
        let turned_by = (e.tilt_frame && !e.tilt_over.is_empty()).then(|| -> [f32; 3] { std::array::from_fn(|a| at_keys(&e.tilt_over, stands, a + 1, 0.)) });
        let plane = if e.tilt_over.is_empty() { e.plane } else { turned_by.filter(|_| e.mesh.is_none()) };
        // A part in its emitter's own plane stands as that emitter does in the world: the row's heading is turned about the upright
        // ahead of everything else (a card with no turn of the emitter's keeps its own in that plane, a mesh about the upright).
        // A card born turned (its `turn3`): the corner turns about y, then z (with the card's own turn), then x, inside the
        // emitter's plane and the set's turn; a flat card lies first as a flat one does.
        let born_card = e.mesh.is_none().then_some(e.turn3).flatten().zip(turn3).filter(|_| e.draw == "own" || e.draw == "flat").map(|(t, [x, ny, _])| {
            let z = t[2][0] * (1. - t[2][1] * r(18)) + turn;
            move |v: [f32; 3]| tilted(tilted(tilted(v, [0., -ny, 0.]), [0., 0., z]), [x, 0., 0.])
        });
        // A flat mesh born turned holds that turn over its lay, its spin about the upright: WRAP's tubes, turned a quarter, stand
        // on their axes again and their swirls run round level (BUG-5e1a7c59: laid alone, they hung as upright arcs). Its turn
        // about x is its own, ahead of the turn by chance about the upright: after it, a tube came up in any direction.
        // One modelled in the upright plane is laid down born turned or not: WITHDRAW's ring stood round the shell (stand byte 4).
        let upright = e.mesh.as_ref().is_some_and(|m| {
            let (low, high) = m.pos.iter().fold((f32::MAX, f32::MIN), |(low, high), p| (low.min(p[2]), high.max(p[2])));
            !m.pos.is_empty() && high - low < 1e-3
        });
        let born_mesh = (e.draw == "flat" && e.mesh.is_some()).then(|| if upright { turn3.or(Some([0.; 3])) } else { e.turn3.and(turn3) }).flatten().map(|[x, ny, _]| {
            // One born by chance about z as well is turned about y (its spin with it), then z, then x (BUG-5e1a7c94: SKY
            // ATTACK's rings tip up to 41 degrees; by the ring's vertex program).
            let about_z = e.turn3.filter(|t| t[2][1] != 0.).map(|t| t[2][0] * (1. - t[2][1] * r(18)));
            move |v: [f32; 3]| {
                let laid = tilted(v, [-std::f32::consts::FRAC_PI_2, 0., 0.]);
                match about_z {
                    Some(z) => tilted(tilted(tilted(laid, [0., turn - ny, 0.]), [0., 0., z]), [x, 0., 0.]),
                    None => tilted(tilted(tilted(laid, [x, 0., 0.]), [0., -ny, 0.]), [0., turn, 0.]),
                }
            }
        });
        // A mesh lying flat in a set tipped out of the level rings the set's own z, the line its beam runs along, and then takes
        // the set's turn (SOLAR BEAM's rings round the foe: level they showed edge on, about the set's upright they lay along the
        // beam, BUG-5e1a7bf7; a reading from that one move, the only one with such a part).
        let tipped = e.draw == "flat" && e.mesh.is_some() && {
            let [x, _, z] = self.leant(s, if turns { frame } else { born });
            x != 0. || z != 0.
        };
        // A flat card of a set laid along its way stands with it (SPIKE CANNON's arcs and star ring, BUG-5e1a7cc0).
        let stood_up = e.draw == "flat" && e.mesh.is_none() && s.lean != 0.;
        let turn3 = if stood_up {
            let at = if turns { frame } else { born };
            let [x, y, z] = self.leant(s, at);
            let outer = [x, y + origin(at).1, z];
            let lies = |v: [f32; 3]| match &born_card {
                Some(born) => born(tilted(v, [-std::f32::consts::FRAC_PI_2, 0., 0.])),
                None => tilted(tilted(v, [0., 0., turn]), [-std::f32::consts::FRAC_PI_2, 0., 0.]),
            };
            Some(euler_yxz(|v| tilted(lies(v), outer)))
        } else if e.draw == "flat" && !tipped {
            born_card.map(|born| euler_yxz(|v| born(tilted(v, [-std::f32::consts::FRAC_PI_2, 0., 0.])))).or_else(|| born_mesh.map(euler_yxz))
        } else if e.draw == "own" || tipped {
            let yaw = origin(if turns { frame } else { born }).1;
            let still = if e.mesh.is_some() { [0., turn, 0.] } else { plane.map_or([0., 0., turn], |p| [p[0], p[1], turn + p[2]]) };
            // A flat mesh lies level of its own: its turn and its spin are about its upright, ahead of the set's tip (BUG-5e1a7bf7).
            let lies = tipped.then(|| turn3.map_or(still, |[x, ny, _]| [x, ny + turn, 0.])).filter(|o| *o != [0.; 3]);
            let [mut x, mut y, mut z] = if born_card.is_some() { plane.unwrap_or_default() } else if tipped { [0.; 3] } else { turn3.unwrap_or(still) };
            // (a mesh's angles are told with y and z turned over)
            if let Some([tx, ty, tz]) = turned_by.filter(|_| e.mesh.is_some()) {
                (x, y, z) = (x + tx, y - ty, z - tz);
            }
            // (and the set's own roll, which its place above took too)
            let [roll_x, _, roll_z] = self.leant(s, if turns { frame } else { born });
            let outer = [x + roll_x, y + yaw, z + roll_z];
            // (its spin is about its own upright, ahead of the quarter turn that stands it on the set's z)
            let ringed = |o: [f32; 3]| euler_yxz(|v| tilted(tilted(tilted(v, o), [-std::f32::consts::FRAC_PI_2, 0., 0.]), outer));
            Some(born_card.map_or_else(|| if tipped { ringed(lies.unwrap_or_default()) } else { outer }, |born| euler_yxz(|v| tilted(born(v), outer))))
        } else {
            // Brilliant Diamond's mesh in its emitter's frame takes what a clip has turned that by since rest (its resting turn is
            // in `turn3` already): the angles added, which is the file's own order (a mesh's turn is composed y, x, z).
            match turned_by.filter(|_| self.screen && e.mesh.is_some()) {
                Some(now) => {
                    let [tx, ty, tz]: [f32; 3] = std::array::from_fn(|a| now[a] - e.tilt[a]);
                    let [x, y, z] = turn3.unwrap_or_default();
                    Some([x + tx, y - ty, z - tz])
                }
                None => turn3,
            }
        };
        // What lies in a frame of its own takes the joint's turn: that of the set's time, as its place is (at birth for one that
        // keeps its turn).
        let turn3 = if e.draw == "own" || e.draw == "flat" {
            let at = if Self::turns_with_set(e) { frame } else { born };
            turn3.map(|t| self.jointed(s.handle, at, origin(at).1, t))
        } else {
            turn3
        };
        // A card faces the eye: it takes the fade's value there, once. A mesh's program fades it point by point.
        let mut rgba = rgba;
        if let Some(fade) = e.view_fade.filter(|_| e.mesh.is_none() && e.draw.is_empty()) {
            rgba[3] *= view_fade_at(fade, 1.);
        }
        if e.flicker.as_ref().is_some_and(|f| f.alpha) {
            rgba[3] *= flickered;
        }
        let view_fade = e.view_fade.filter(|_| e.mesh.is_some());
        // A dissolve's two alphas are inside its sum, the particle's own apart from them: every fade is that one's.
        let dissolve = (combine == Combine::Dissolve).then(|| {
            let own = alpha(&e.tint_alpha, &e.tint_alpha_low) * over[3] * tint[3] * faded;
            rgba[3] = alpha(&e.alpha, &e.alpha_low);
            ([1, 2, 3].map(|a| at_keys(&e.dissolve, t, a, 1.)), alpha(&e.alpha_2, &e.alpha_2_low), own)
        });
        let masked = e.picture.as_ref().is_some_and(|p| p.third.is_some()) && e.places.is_empty();
        let mut apart = (!e.places.is_empty() || masked).then(|| {
            let wraps = e.picture.as_ref().map_or([0.; 6], |p| {
                let ([a, b, c, d], [x, y]) = (p.wraps(), p.third_wraps());
                [a, b, c, d, x, y]
            });
            match masked {
                true => placed(&[Place::default(), Place::default(), e.mask.unwrap_or_default()], age, r(30), wraps),
                false => placed(&e.places, if e.places_by_life { t } else { age }, r(30), wraps),
            }
        });
        // A third picture that is a sheet lies in the cell of its particle's life.
        if let (Some((lie, _)), Some(p)) = (apart.as_mut(), e.picture.as_ref().and_then(|p| p.third.as_ref())) {
            let cells = p.across * p.down;
            if cells > 1 {
                let cell = ((t * cells as f32) as u32).min(cells - 1);
                let [across, down] = [p.across as f32, p.down as f32];
                let [sx, sy, ox, oy] = lie[2];
                lie[2] = [sx / across, sy / down, (ox + (cell % p.across) as f32) / across, (oy + (cell / p.across) as f32) / down];
            }
        }
        let sprite = Sprite { strip_wide: Vec::new(), dissolve, water: None, plus, apart: apart.map(|(lie, turn)| (lie[2], turn)), view_fade, bend: bend_share(&e.bend_over, t), file: s.file.clone(), emitter: n, pos, size: [grown(0), long], deep: grown(2), rgba, cell, worn_cell, turn, blend: e.blend, second, combine, screen: self.screen, along: flight.map(|f| f.0), across, turn3, cut: e.alpha_cut, erode, through: e.through, file_place: None, turn_of: None, lens: false, view: false, behind: false, strip: Vec::new(), lie: (!e.slide.is_empty() || !e.slide_at.is_empty() || !e.slide_chance.is_empty() || !e.places.is_empty() || e.picture.as_ref().is_some_and(|p| p.second.is_some())).then(|| apart.filter(|_| !masked).map_or_else(|| {
            // Each particle's own chance place, by the number `placed` takes for a card's.
            let at: [[f32; 2]; 2] = std::array::from_fn(|i| {
                let [from, chance] = [&e.slide_at, &e.slide_chance].map(|v| v.get(i).copied().unwrap_or([0.; 2]));
                std::array::from_fn(|n| from[n] - chance[n] * (1. - 2. * r(30)))
            });
            laid_from(&e.slide, &at, e.picture.as_ref().map_or([2.; 4], |p| p.wraps()), age)
        }, |(lie, _)| [lie[0], lie[1]])) };
        if let Some(trail) = e.trail.as_ref().filter(|t| t.join == "particles") {
            line.push((born, sprite.pos, if trail.inherit { sprite.rgba } else { [1.; 4] }, sprite.size[0] * trail.width));
            as_one = Some(sprite.clone());
        } else if let Some(trail) = &e.trail {
            // Back along its own way to where it was that long ago, and no further than its birth.
            let strip: Vec<([f32; 3], [f32; 4])> = (0..STRIP)
                .map(|k| {
                    let u = k as f32 / (STRIP - 1) as f32;
                    let when = (frame - u * trail.life * life).min(born + life).max(born);
                    let mut point = place(when - born);
                    if !trail.world {
                        // Its points go with the emitter.
                        let from = if follows { when } else { born };
                        let (was, is) = (origin(from).0, origin(if follows { frame } else { born }).0);
                        point = std::array::from_fn(|a| point[a] + is[a] - was[a]);
                    }
                    let aged = (if pace > 1. { lived } else { age } / life.max(f32::EPSILON)).clamp(0., 1.);
                    let colour = |a: usize| at_keys(&trail.colour, u, a, 1.) * at_keys(&trail.over_life.colour, aged, a, 1.);
                    (point, [colour(1), colour(2), colour(3), at_keys(&trail.alpha, u, 1, 1.) * at_keys(&trail.over_life.alpha, aged, 1, 1.)])
                })
                .collect();
            let wide = sprite.size[0] * trail.width * (1. - trail.width_random * r(41));
            // The strip's program takes a width for each point (FOUND, BUG-5e1a7bf6). A READING: the game writes there the width
            // its particle had when it was at that point, so a growing particle's strip is narrower at the foot than at the head.
            let grows = e.grow.windows(2).any(|k| k[0][1] != k[1][1]);
            let strip_wide: Vec<f32> = (0..STRIP).filter(|_| grows).map(|k| {
                let u = k as f32 / (STRIP - 1) as f32;
                let when = (frame - u * trail.life * life).min(born + life).max(born);
                let then = (t - (frame - when) / life.max(f32::EPSILON)).clamp(0., 1.);
                grown_at(0, then) * trail.width * (1. - trail.width_random * r(41))
            }).collect();
            // The strip's points hold its own keys; where it takes its particle's colour, the sprite keeps it, so that a picture mixing two
            // colours mixes the particle's two and not the second with white (BUG-5e1a7bf6: a black first colour made black needles).
            let rgba = if trail.inherit { sprite.rgba } else { [1.; 4] };
            out.push(Sprite { strip, strip_wide, size: [wide, wide], rgba, along: None, across: None, turn3: None, cut: false, erode: None, dissolve: None, ..sprite.clone() });
        }
        // Past its life only a trail that stays is left.
        if e.draw != "none" && (e.endless || age < life) {
            out.push(sprite);
        }
        }
        if let Some(one) = as_one.filter(|_| line.len() > 1) {
            line.sort_by(|a, b| a.0.total_cmp(&b.0));
            let strip: Vec<_> = line.iter().map(|p| (p.1, p.2)).collect();
            let strip_wide: Vec<f32> = line.iter().map(|p| p.3).collect();
            out.push(Sprite { pos: strip[0].0, strip, strip_wide, rgba: [1.; 4], along: None, across: None, turn3: None, cut: false, erode: None, dissolve: None, ..one });
        }
    }
}

/// Let's Go's own sequences of the status conditions (es001 to es007, made under those names), each with the name the battle asks
/// its look by. No file of a curse or a nightmare was found: those keep our look.
const STATUS_FILES: [(&str, &str); 7] = [
    ("es001", "B_ANIM_STATUS_SLP"),
    ("es002", "B_ANIM_STATUS_PSN"),
    ("es003", "B_ANIM_STATUS_BRN"),
    ("es004", "B_ANIM_STATUS_FRZ"),
    ("es005", "B_ANIM_STATUS_PRZ"),
    ("es006", "B_ANIM_STATUS_CONFUSION"),
    ("es007", "B_ANIM_STATUS_INFATUATION"),
];

/// Let's Go's own effects of a stat's change, one each for every stat, under the name every stat look of that way plays
/// (`stat_way`).
const STAT_FILES: [(&str, &str); 2] = [("es008", "STAT_UP"), ("es009", "STAT_DOWN")];

/// A stat change plays its game's own effect in place of FireRed's stripes: one switch for a rise, one for a fall (off, that
/// way's stripes are back).
const STAT_CHANGE_OWN: [bool; 2] = [true; 2];

/// The name of `STAT_FILES` a stat look's id plays; None for any other id.
fn stat_way(id: &str) -> Option<&'static str> {
    stat_way_under(id, STAT_CHANGE_OWN)
}

/// `stat_way` under the switches `own` (a rise, a fall).
fn stat_way_under(id: &str, own: [bool; 2]) -> Option<&'static str> {
    let down = id.starts_with("STAT_DOWN");
    (crate::move_looks::is_stat_look(id) && own[usize::from(down)]).then_some(if down { "STAT_DOWN" } else { "STAT_UP" })
}

/// Brilliant Diamond's weather sequences, under the names FireRed asks its turn ends by (and the end's, which FireRed has none
/// for).
const WEATHER_FILES: [(&str, &str); 5] = [
    ("et000", "B_ANIM_WEATHER_END"),
    ("et001", "B_ANIM_RAIN_CONTINUES"),
    ("et002", "B_ANIM_HAIL_CONTINUES"),
    ("et003", "B_ANIM_SANDSTORM_CONTINUES"),
    ("et004", "B_ANIM_SUN_CONTINUES"),
];

/// The names the weathers' lines at a turn's end ask by: the same files as their starts, as FireRed's table has them there.
const WEATHER_TURN_ENDS: [(&str, &str); 4] = [
    ("B_ANIM_RAIN_CONTINUES", "B_ANIM_RAIN_TURN_END"),
    ("B_ANIM_HAIL_CONTINUES", "B_ANIM_HAIL_TURN_END"),
    ("B_ANIM_SANDSTORM_CONTINUES", "B_ANIM_SANDSTORM_TURN_END"),
    ("B_ANIM_SUN_CONTINUES", "B_ANIM_SUN_TURN_END"),
];

/// The name a turn's end asks the weather of the start's name `start` by.
pub fn weather_turn_end(start: &str) -> Option<&'static str> {
    WEATHER_TURN_ENDS.iter().find(|(name, _)| *name == start).map(|&(_, end)| end)
}

/// Let's Go's own sequences of the ball's light: the two send-outs at a battle's start, the one in mid battle, the recall at a
/// switch and the return at a faint. Each is played under its own name.
const EVENT_FILES: [&str; 7] = ["ee410", "ee420", "ee630", "ee610", "ee620", "ee002", "es010"];

/// The files Setup made under `made`, each as (the name it is played by, its file's stem): a status's sequence (`STATUS_FILES`)
/// and `<number>.json` under the game's name for that number. Which are made is Setup's to say; a file under a number no shipped
/// move has is left alone.
fn made_files(made: &std::path::Path) -> Vec<(&'static str, String)> {
    let Ok(entries) = std::fs::read_dir(made) else { return Vec::new() };
    let stems: Vec<String> = entries.filter_map(|e| Some(e.ok()?.file_name().to_str()?.strip_suffix(".json")?.to_string())).collect();
    let mut out: Vec<(&'static str, String)> = STATUS_FILES.iter().filter(|(stem, _)| stems.iter().any(|s| s == stem)).map(|&(stem, name)| (name, stem.to_string())).collect();
    out.extend(STAT_FILES.iter().filter(|(stem, _)| stems.iter().any(|s| s == stem)).map(|&(stem, name)| (name, stem.to_string())));
    out.extend(WEATHER_FILES.iter().filter(|(stem, _)| stems.iter().any(|s| s == stem)).map(|&(stem, name)| (name, stem.to_string())));
    out.extend(WEATHER_FILES.iter().filter(|(stem, _)| stems.iter().any(|s| s == stem)).filter_map(|&(stem, name)| Some((weather_turn_end(name)?, stem.to_string()))));
    out.extend(EVENT_FILES.iter().filter(|name| stems.iter().any(|s| s == *name)).map(|&name| (name, name.to_string())));
    let numbers: Vec<u32> = stems.iter().filter_map(|s| s.parse().ok()).collect();
    if !numbers.is_empty() {
        // FireRed's numbers and, above them, the added moves' (core::Data::source).
        let ids = crate::core::Data::source().ids;
        let names: HashMap<u32, &'static str> = crate::move_looks::looks().moves.keys().filter_map(|name| Some((u32::from(*ids.get(name)?), name.as_str()))).collect();
        out.extend(numbers.into_iter().filter_map(|n| Some((*names.get(&n)?, n.to_string()))));
    }
    out
}

/// The standing effect of each weather, by its name (weather.json).
static WEATHER: std::sync::OnceLock<HashMap<String, Made>> = std::sync::OnceLock::new();

/// The weather's standing effect, if Setup made it.
pub fn weather(name: &str) -> Option<&'static Made> {
    WEATHER.get().and_then(|w| w.get(name))
}

static MADE: std::sync::OnceLock<HashMap<&'static str, Made>> = std::sync::OnceLock::new();

/// The made moves of an asset folder; a file that is not there or does not read leaves its move with our look, the latter said.
pub fn read(assets: &std::path::Path) -> HashMap<&'static str, Made> {
    let mut out = HashMap::new();
    for (name, stem) in made_files(&assets.join("letsgo_effects/made")) {
        if let Some(mut made) = read_one(assets, name, &stem) {
            made.charge = read_one(assets, name, &format!("{stem}_charge")).map(Box::new);
            out.insert(name, made);
        }
    }
    out
}

/// One made file of the folder, its sounds' paths made whole; none: not there, or it does not read (said).
fn read_one(assets: &std::path::Path, name: &str, stem: &str) -> Option<Made> {
    let path = assets.join(format!("letsgo_effects/made/{stem}.json"));
    let text = std::fs::read_to_string(&path).ok()?;
    let mut made = Made::parse(&text).map_err(|e| eprintln!("{}: not read: {e}", path.display())).ok()?;
    as_fire_red_has_it(name, &mut made);
    for step in &mut made.steps {
        for wave in &mut step.waves {
            *wave = assets.join("letsgo_effects").join(wave.as_str()).to_string_lossy().into_owned();
        }
        // A file that is not there would leave its step silent: the step counts as not made, and ours play.
        if !step.waves.iter().all(|w| std::path::Path::new(w).is_file()) {
            step.waves.clear();
        }
    }
    if made.sounds_unmade() {
        eprintln!("{name}: its own sounds are not made; this game's play (Setup's next effects import makes them)");
    }
    Some(made)
}

/// A weather keeps its file's dark at its start. At a turn's end it keeps to FireRed's script where Brilliant Diamond's file
/// does otherwise: `General_Sandstorm` darkens nothing, `General_Sun` blends the field 6 of 16 toward white (rain and hail darken,
/// and fade back). No weather takes the health boxes away.
fn as_fire_red_has_it(name: &str, made: &mut Made) {
    let end = WEATHER_TURN_ENDS.iter().any(|&(_, n)| n == name);
    if !end && !WEATHER_TURN_ENDS.iter().any(|&(n, _)| n == name) {
        return;
    }
    made.steps.retain(|s| s.what != "gauges" && !(name == "B_ANIM_SANDSTORM_TURN_END" && s.what.starts_with("screen_colour")));
    if name == "B_ANIM_SUN_TURN_END" {
        // FireRed's 6 of 16 is on the screen's values, our veil is laid over light: the alpha that leaves a mid grey the same.
        let grey = 0.5f32.powf(2.2);
        let white = ((0.5f32 + 0.5 * 6. / 16.).powf(2.2) - grey) / (1. - grey);
        for step in made.steps.iter_mut().filter(|s| s.what == "screen_colour") {
            step.colour = [1.; 3];
            step.alpha = if step.alpha > 0. { white } else { 0. };
        }
    }
}

/// Takes the folder's made moves for the run (main, before anything draws).
pub fn install(assets: &std::path::Path) {
    let _ = WEATHER.set(std::fs::read_to_string(assets.join("letsgo_effects/weather.json")).map(|t| crate::world_effects::parse(&t)).unwrap_or_default());
    let _ = MADE.set(read(assets));
}

/// The made move a look plays, if Setup made it.
pub fn plays(move_id: &str, charging: bool) -> Option<&'static Made> {
    MADE.get().and_then(|m| made_for(m, move_id)).and_then(|m| m.turn(charging))
}

/// The made file `move_id` plays of `made`: its own, else the one of the move its look is borrowed from (an added move that
/// Setup made no file for).
fn made_for<'a>(made: &'a HashMap<&'static str, Made>, move_id: &str) -> Option<&'a Made> {
    if let Some(way) = stat_way(move_id) {
        return made.get(way);
    }
    made.get(move_id).or_else(|| made.get(crate::move_looks::looks().moves.get(move_id)?.like.as_str()))
}

/// The moves whose target is pushed back and returns, each with how far as a share of its size (D-1682, "Copy it"): seen in footage of the
/// real games, reports\move-references-1224.md (JUMP KICK about 0.4 of the body's width; DOUBLE KICK a quarter of that on each hit; TAKE DOWN
/// a stagger). MEGA KICK, BODY SLAM and HEADBUTT show none there. A move comes in only when footage shows its push.
pub const PUSHES: [(&str, f32); 4] = [("MOVE_COMET_PUNCH", 0.4), ("MOVE_JUMP_KICK", 0.4), ("MOVE_DOUBLE_KICK", 0.1), ("MOVE_TAKE_DOWN", 0.15)];
/// Seconds of a push: out (within 2 frames of 60), held, and the slide back.
const PUSH_OUT: f32 = 2. / 60.;
const PUSH_HELD: f32 = 0.3;
const PUSH_BACK: f32 = 0.18;

/// A value of light (0 to 1) as the screen value that shows it (sRGB).
fn screen_value(v: f32) -> f32 {
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1. / 2.4) - 0.055 }
}

#[cfg(test)]
#[path = "flat_mesh_turn_test.rs"]
mod flat_mesh_turn_test;

#[cfg(test)]
#[path = "follower_drawn_test.rs"]
mod follower_drawn_test;

#[cfg(test)]
#[path = "mesh_start_tests.rs"]
mod mesh_start_tests;

#[cfg(test)]
mod tests {
    /// BUG-5e1a7c38 (design/waterfall-black-design-1231.md): 127's own rows, `endless` as the reader gives it. The rock and the three
    /// sheets of water are fired once at step 25 with a life of 100 and stand to the white of a set that runs to 160.
    #[test]
    fn waterfall_s_water_stands_to_the_white() {
        let m = Made::parse(r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":221,"steps":[{"at": 25, "to": 160, "do": "particle", "handle": 13, "file": "ew127_waterfall.ptcl"},{"at": 25, "to": 25, "do": "particle_place", "handle": 13, "who": 1, "node": 0, "pos": [0.0, -100.0, 10.0], "rate": 100, "ease": 0},{"at": 25, "to": 25, "do": "particle_scale", "handle": 13, "scale": [1.5, 1.2, 1.2], "relative": 0, "ease": 0}]},"files":{"ew127_waterfall.ptcl":[{"name": "wall", "delay": 0, "duration": 1, "count": 1.0, "every": 100, "life": 100, "life_random": 0.0, "size": [15.0, 15.0, 5.0], "size_random": [0.0, 0.0, 0.0], "speed": 0.0, "push": 0.0, "direction": [0.0, 1.0, 0.0], "radius": [1.0, 1.0, 1.0], "position_random": 0.0, "follows": true, "draw": "own", "blend": "over", "bright": 1.6, "shape": "point", "slide": [[3.0, 8.0, 0.0, 0.0], [2.0, 1.0, 0.0, 0.0]], "fade_out": 1, "alpha": [[0.0, 1.0]], "alpha_2": [[0.0, 1.0]], "grow": [[0.0, 1.0, 1.0, 1.0]], "colour": [[0.0, 0.5794, 0.8175, 1.0]], "mesh": {"pos": [[44.0961, -100.0, -1.0698], [44.0961, 100.0, -1.0698], [41.5735, -100.0, -5.2785], [41.5735, 100.0, -5.2785], [38.6505, -100.0, -9.2196], [38.6505, 100.0, -9.2196], [35.3553, -100.0, -12.8553], [35.3553, 100.0, -12.8553], [31.7197, -100.0, -16.1505], [31.7197, 100.0, -16.1505], [27.7785, -100.0, -19.0735], [27.7785, 100.0, -19.0735], [23.5698, -100.0, -21.596], [23.5698, 100.0, -21.596], [19.1342, -100.0, -23.694], [19.1342, 100.0, -23.694], [14.5142, -100.0, -25.347], [14.5142, 100.0, -25.347], [9.7545, -100.0, -26.5392], [9.7545, 100.0, -26.5392], [4.9009, -100.0, -27.2592], [4.9009, 100.0, -27.2592], [0.0, -100.0, -27.5], [0.0, 100.0, -27.5], [-4.9008, -100.0, -27.2592], [-4.9008, 100.0, -27.2592], [-9.7545, -100.0, -26.5393], [-9.7545, 100.0, -26.5393], [-14.5142, -100.0, -25.347], [-14.5142, 100.0, -25.347], [-19.1342, -100.0, -23.694], [-19.1342, 100.0, -23.694], [-23.5698, -100.0, -21.5961], [-23.5698, 100.0, -21.5961], [-27.7785, -100.0, -19.0735], [-27.7785, 100.0, -19.0735], [-31.7196, -100.0, -16.1505], [-31.7196, 100.0, -16.1505], [-35.3553, -100.0, -12.8553], [-35.3553, 100.0, -12.8553], [-38.6505, -100.0, -9.2197], [-38.6505, 100.0, -9.2197], [-41.5735, -100.0, -5.2785], [-41.5735, 100.0, -5.2785], [-44.0961, -100.0, -1.0698], [-44.0961, 100.0, -1.0698]], "uv": [[-0.01, 0.9997], [-0.01, 0.0], [0.0358, 0.9997], [0.0358, 0.0], [0.0817, 0.9997], [0.0817, 0.0], [0.1276, 0.9997], [0.1276, 0.0], [0.1734, 0.9997], [0.1734, 0.0], [0.2193, 0.9997], [0.2193, 0.0], [0.2652, 0.9997], [0.2652, 0.0], [0.3111, 0.9997], [0.3111, 0.0], [0.3569, 0.9997], [0.3569, 0.0], [0.4028, 0.9997], [0.4028, 0.0], [0.4487, 0.9997], [0.4487, 0.0], [0.4946, 0.9997], [0.4946, 0.0], [0.5404, 0.9997], [0.5404, 0.0], [0.5863, 0.9997], [0.5863, 0.0], [0.6322, 0.9997], [0.6322, 0.0], [0.678, 0.9997], [0.678, 0.0], [0.7239, 0.9997], [0.7239, 0.0], [0.7698, 0.9997], [0.7698, 0.0], [0.8156, 0.9997], [0.8156, 0.0], [0.8615, 0.9997], [0.8615, 0.0], [0.9074, 0.9997], [0.9074, 0.0], [0.9533, 0.9997], [0.9533, 0.0], [0.9991, 0.9997], [0.9991, 0.0]], "tris": [0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4, 4, 5, 6, 5, 7, 6, 6, 7, 8, 7, 9, 8, 8, 9, 10, 9, 11, 10, 10, 11, 12, 11, 13, 12, 12, 13, 14, 13, 15, 14, 14, 15, 16, 15, 17, 16, 16, 17, 18, 17, 19, 18, 18, 19, 20, 19, 21, 20, 20, 21, 22, 21, 23, 22, 22, 23, 24, 23, 25, 24, 24, 25, 26, 25, 27, 26, 26, 27, 28, 27, 29, 28, 28, 29, 30, 29, 31, 30, 30, 31, 32, 31, 33, 32, 32, 33, 34, 33, 35, 34, 34, 35, 36, 35, 37, 36, 36, 37, 38, 37, 39, 38, 38, 39, 40, 39, 41, 40, 40, 41, 42, 41, 43, 42, 42, 43, 44, 43, 45, 44], "colour": [[0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0]]}, "path": [[0, 0.0, 0.0, 50.0]], "picture": {"file": "made/pictures/fxpt_3_rock601_u-o.png", "across": 1, "down": 1, "frames": 2, "tiles": true, "second": {"file": "made/pictures/fxpt_cmn_lt001_m.png", "across": 1, "down": 1, "frames": 2, "linear": true}, "wrap": [["repeat", "repeat"], ["clamp", "clamp"]], "linear": true}, "slide_at": [[-1.0, -3.5], [-1.1, 0.0]], "light": {"file": "made/pictures/light-54a11a1a.png", "across": 1, "down": 1, "frames": 1, "linear": true}, "endless": true},
{"name": "base_Color", "delay": 0, "duration": 1, "count": 1.0, "every": 100, "life": 100, "life_random": 0.0, "size": [600.0, 2000.0, 500.0], "size_random": [0.0, 0.0, 0.0], "speed": 0.0, "push": 0.0, "direction": [0.0, 1.0, 0.0], "radius": [1.0, 1.0, 1.0], "position_random": 0.0, "follows": true, "draw": "own", "blend": "over", "bright": 1.5, "shape": "point", "fade_out": 1, "alpha": [[0.0, 1.0]], "alpha_2": [[0.0, 1.0]], "grow": [[0.0, 1.0, 1.0, 1.0]], "colour": [[0.0, 0.0714, 0.7143, 1.0]], "colour_2": [[0.0, 0.0, 0.3889, 1.0]], "combine": "mix", "mix": true, "places": [{"slide": [-0.1, 0.0], "chance": [1.0, 1.0], "turn": [0.0, 1.5708, 0.0], "times": [6.0, 3.0]}, {"slide": [0.0, 0.02], "chance": [1.0, 1.0], "times": [3.0, 1.0]}, {"slide": [0.0, 0.04], "chance": [0.0, 1.0], "times": [1.0, 2.0]}], "picture": {"file": "made/pictures/fxpt_3_flow011_m-o.png", "across": 1, "down": 1, "frames": 2, "wrap": [["repeat", "repeat"], ["repeat", "repeat"], ["mirror", "mirror"]], "second": {"file": "made/pictures/fxpt_3_flow009_m-o.png", "across": 1, "down": 1, "frames": 2, "linear": true}, "third": {"file": "made/pictures/fxpt_3_blur202_a.png", "across": 1, "down": 1, "frames": 2, "linear": true}, "linear": true}, "endless": true},
{"name": "shibuki", "delay": 0, "duration": 1, "count": 1.0, "every": 100, "life": 100, "life_random": 0.0, "size": [700.0, 2000.0, 500.0], "size_random": [0.0, 0.0, 0.0], "speed": 0.0, "push": 0.0, "direction": [0.0, 1.0, 0.0], "radius": [1.0, 1.0, 1.0], "position_random": 0.0, "follows": true, "draw": "own", "blend": "over", "shape": "point", "fade_out": 1, "alpha": [[0.0, 0.15]], "alpha_2": [[0.0, 1.0]], "grow": [[0.0, 1.0, 1.0, 1.0]], "colour": [[0.0, 0.6111, 1.0, 1.0]], "combine": "mix", "places": [{"slide": [-0.002, 0.04], "chance": [1.0, 1.0], "times": [2.0, 3.0], "copies": [2, 1]}, {"slide": [0.0, 0.1], "chance": [0.0, 1.0]}], "picture": {"file": "made/pictures/fxpt_3_flow001_m-r1-o.png", "across": 1, "down": 1, "frames": 2, "wrap": [["repeat", "repeat"], ["repeat", "repeat"]], "second": {"file": "made/pictures/fxpt_3_blur202_a.png", "across": 1, "down": 1, "frames": 2, "colour_join": "add", "linear": true}, "linear": true}, "endless": true},
{"name": "highlight", "delay": 0, "duration": 1, "count": 1.0, "every": 100, "life": 100, "life_random": 0.0, "size": [600.0, 2000.0, 500.0], "size_random": [0.0, 0.0, 0.0], "speed": 0.0, "push": 0.0, "direction": [0.0, 1.0, 0.0], "radius": [1.0, 1.0, 1.0], "position_random": 0.0, "follows": true, "draw": "own", "blend": "add", "shape": "point", "fade_out": 1, "alpha": [[0.0, 1.0]], "alpha_2": [[0.0, 1.0]], "grow": [[0.0, 1.0, 1.0, 1.0]], "colour": [[0.0, 0.6111, 1.0, 1.0]], "combine": "mix", "places": [{"slide": [0.002, 0.05], "times": [2.0, 4.0]}, {"slide": [0.005, 0.08], "chance": [1.0, 1.0], "times": [2.0, 10.0]}, {}], "picture": {"file": "made/pictures/fxpt_3_flow012_m.png", "across": 1, "down": 1, "frames": 2, "wrap": [["repeat", "repeat"], ["mirror", "mirror"], ["mirror", "mirror"]], "second": {"file": "made/pictures/fxpt_3_flow004_m.png", "across": 1, "down": 1, "frames": 2, "colour_join": "add", "join": "add", "linear": true}, "third": {"file": "made/pictures/fxpt_3_blur202_a.png", "across": 1, "down": 1, "frames": 2, "linear": true}, "linear": true}, "endless": true},
{"name": "tubu", "delay": 0, "duration": 1, "count": 10.0, "every": 1, "life": 16, "life_random": 0.5, "size": [50.0, 50.0, 50.0], "size_random": [0.9, 0.9, 0.9], "speed": 5.0, "push": 10.0, "direction": [0.0, -1.0, 1.0], "radius": [150.0, 1.0, 800.0], "position_random": 0.0, "follows": true, "fall": [0.0, -2.0, 0.0], "blend": "over", "shape": "box", "fade_out": 0, "alpha": [[0.0, 1.0]], "colour_2": [[0.0, 0.257, 0.824, 1.0], [0.3, 0.0586, 0.3165, 0.7381], [0.82, 0.011, 0.568, 1.0]], "alpha_2": [[0.0, 1.0]], "grow": [[0.0, 0.15, 0.15, 0.15], [0.34, 0.45, 0.45, 0.45], [1.0, 0.18, 0.18, 0.18]], "colour": [[0.0, 1.0, 1.0, 1.0]], "combine": "add", "alpha_cut": true, "fall_whole": true, "loop": true, "path": [[0, 0.0, 200.0, 0.0]], "tilt": [1.5708, 0.0, 0.0], "picture": {"file": "made/pictures/fxpt_2_bubble004_m-r-x45848fe9.png", "across": 8, "down": 1, "frames": 8, "linear": true}}]}}"#).expect("127's waterfall reads");
        let held = |frame: f32| {
            let mut of = [0; 4];
            m.sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).iter().filter(|s| s.emitter < 4).for_each(|s| of[s.emitter] += 1);
            of
        };
        for frame in [30., 124., 126., 144., 153.] {
            assert_eq!(held(frame), [1; 4], "wall, base_Color, shibuki, highlight at {frame}");
        }
        assert_eq!(held(161.), [0; 4], "they end with their set");
    }

    /// The same rule on a second move: FISSURE's dome (90's `base_dome`, its mesh left out) is one, born once, for as long as its set.
    #[test]
    fn fissure_s_dome_stands_as_one() {
        let m = Made::parse(r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":221,"steps":[{"at": 37, "to": 203, "do": "particle", "handle": 21, "file": "ew090_bg_dome.ptcl"},{"at": 37, "to": 37, "do": "particle_scale", "handle": 21, "scale": [50.0, 50.0, 50.0], "relative": 0, "ease": 0}]},"files":{"ew090_bg_dome.ptcl":[{"name": "base_dome", "delay": 0, "duration": 10, "count": 1.0, "every": 10, "life": 100, "life_random": 0.0, "size": [1.0, 1.0, 1.0], "size_random": [0.0, 0.0, 0.0], "speed": 0.0, "push": 0.0, "direction": [0.0, 1.0, 0.0], "radius": [1.0, 1.0, 1.0], "position_random": 0.0, "follows": true, "draw": "upright", "blend": "over", "solid": true, "shape": "point", "slide": [[1.0, 1.0, 0.0, 0.0], [1.5, 1.5, 0.0, 0.0]], "fade_out": 15, "alpha": [[0.0, 1.0]], "alpha_2": [[0.0, 1.0]], "grow": [[0.0, 1.0, 1.0, 1.0]], "colour": [[0.0, 0.0238, 0.0069, 0.0051]], "combine": "mix", "picture": {"file": "made/pictures/fxpt_cmn_white001_m.png", "across": 1, "down": 1, "frames": 2, "tiles": true, "second": {"file": "made/pictures/fxpt_0_mask003_m-o.png", "across": 1, "down": 1, "frames": 2, "linear": true}, "wrap": [["repeat", "repeat"], ["repeat", "mirror"]], "linear": true}, "slide_at": [[0.0, 0.0], [-0.25, -1.25]], "endless": true}]}}"#).expect("90's dome reads");
        let held = m.sprites(150., |_, _| Anchor { pos: [0.; 3], yaw: 0. }).len();
        assert_eq!(held, 1);
    }

    /// BUG-5e1a7c36 (design/explosion-clouds-design-1231.md section 4): 153's own `smoke_any` row and set. The part goes on to its step's
    /// end: three dozen clouds on the half disc before the user, not one dozen.
    #[test]
    fn explosion_s_smoke_goes_on_to_its_step_s_end() {
        let m = Made::parse(r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":340,"steps":[{"at": 157, "to": 272, "do": "particle", "handle": 5, "file": "ew153_df_hit_under.ptcl"},{"at": 157, "to": 157, "do": "particle_place", "handle": 5, "who": 0, "node": 0, "pos": [0.0, 2.0, 0.0], "rate": 100, "ease": 0},{"at": 157, "to": 157, "do": "particle_scale", "handle": 5, "scale": [1.6, 1.6, 1.6], "relative": 0, "ease": 0},{"at": 157, "to": 157, "do": "particle_turn", "handle": 5, "rot": [0.0, 0.0, 0.0], "relative": 1, "ease": 0},{"at": 203, "to": 242, "do": "particle_scale", "handle": 5, "scale": [1.1, 1.1, 1.1], "relative": 1, "ease": 0},{"at": 241, "to": 272, "do": "particle_scale", "handle": 5, "scale": [1.3, 1.3, 1.3], "relative": 1, "ease": 0}]},"files":{"ew153_df_hit_under.ptcl":[{"name": "smoke_any", "delay": 24, "duration": 5, "count": 5.0, "every": 5, "life": 48, "life_random": 0.5, "size": [60.0, 60.0, 60.0], "size_random": [0.3, 0.3, 0.3], "speed": 0.0, "push": 0.25, "direction": [0.0, 1.0, 0.0], "radius": [6.5, 6.5, 6.5], "position_random": 0.0, "follows": true, "fall": [0.0, 0.125, 0.0], "drag": 0.975, "blend": "over", "shape": "disc", "arc": 3.1416, "arc_from": -1.5708, "spread": 3.0, "outward": 0.5, "turn_random": 6.2832, "colour": [[0.04, 1.0, 0.407, 0.0], [0.11, 0.464, 0.007, 0.0], [0.25, 0.011, 0.0, 0.0]], "alpha": [[0.0, 0.0], [0.1, 1.0], [0.58, 1.0], [1.0, 0.0]], "alpha_2": [[0.0, 1.0]], "grow": [[0.0, 0.96, 0.96, 0.96], [0.38, 2.54, 2.54, 2.54], [1.0, 3.92, 3.92, 3.92]], "colour_2": [[0.0, 0.912, 0.025, 0.0]], "combine": "mix", "mix": true, "radius_over": [[0.0, 2.0, 2.0, 2.0], [30.0, 40.0, 40.0, 40.0], [60.0, 50.0, 50.0, 50.0]], "loop": true, "path": [[0, 0.0, -10.0, 0.0]], "soft": 0.3, "picture": {"file": "made/pictures/fxpt_2_smoke002_m.png", "across": 8, "down": 2, "frames": 16, "linear": true}}]}}"#).expect("153's smoke reads");
        let at = |frame: f32| m.sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. });
        let young = at(190.);
        assert_eq!(young.len(), 10, "born at 181 and 186");
        assert!(young.iter().all(|s| s.pos[0].hypot(s.pos[2]) < 5.2 && s.pos[2] > -0.01), "{:?}", young.iter().map(|s| s.pos).collect::<Vec<_>>());
        assert!(at(223.).len() >= 30, "{}", at(223.).len());
        // (the last is born at 271 and lives 48 frames at most)
        assert!(at(321.).is_empty(), "{}", at(321.).len());
    }

    /// BUG-5e1a7c1a: MEGAHORN's screen goes black, half back, black, half back, each command a frame into the next: both blacks are
    /// whole, and a fade the next one cuts off far from its end is left where it stands.
    #[test]
    fn a_screen_colour_has_its_value_when_the_next_takes_over() {
        let anchor = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
        let step = |at: u32, to: u32, alpha: f32| format!(r#"{{"at":{at},"to":{to},"do":"screen_colour","colour":[0,0,0],"alpha":{alpha}}}"#);
        let made = |steps: Vec<String>| Made::parse(&format!(r#"{{"format":1,"move":{{"game":"letsgo","rate":60,"end":200,"steps":[{{"at":0,"to":0,"do":"screen_colour_on","visible":1}},{}]}},"files":{{}}}}"#, steps.join(","))).expect("reads");
        let m = made(vec![step(108, 113, 1.), step(112, 117, 0.5), step(118, 123, 1.), step(122, 127, 0.5)]);
        for (frame, alpha) in [(112., 1.), (117., 0.5), (122., 1.), (127., 0.5)] {
            assert!((m.stage(frame, anchor).tint[3] - alpha).abs() < 1e-4, "{frame}: {}", m.stage(frame, anchor).tint[3]);
        }
        let cut = made(vec![step(0, 70, 1.), step(10, 20, 1.)]);
        assert!(cut.stage(9., anchor).tint[3] < 0.2);
    }

    #[test]
    fn a_lit_mesh_with_a_normal_map_says_so() {
        let e: super::Emitter = serde_json::from_str(r#"{"normal":true,"rim":[0,1]}"#).expect("reads");
        assert!(e.normal && e.rim == [0., 1.]);
    }

    #[test]
    fn a_smokes_tone_is_read() {
        let e: super::Emitter = serde_json::from_str(r#"{"tone":10}"#).expect("reads");
        assert_eq!(e.tone, 10.);
    }

    #[test]
    fn a_ribbon_runs_through_the_emitters_particles_in_birth_order() {
        let of = |trail: &str| brilliant(&format!(r#"{{"count":1,"every":2,"duration":6,"life":20,"size":[1,1,1],"size_random":[0.6,0,0],"direction":[0,1,0],"push":0.5,"draw":"none"{trail}}}"#));
        let made = of(r#","trail":{"life":1,"width":1,"join":"particles","inherit":true}"#);
        let sprites = made.sprites(8., anchor);
        assert_eq!(sprites.len(), 1, "one strip for the emitter");
        let strip = &sprites[0];
        assert!(strip.strip.len() > 2 && strip.strip_wide.len() == strip.strip.len(), "{:?}", strip.strip_wide);
        // the oldest first: it has flown the furthest
        assert!(strip.strip.windows(2).all(|p| p[0].0[1] > p[1].0[1]), "{:?}", strip.strip.iter().map(|p| p.0[1]).collect::<Vec<_>>());
        assert!(strip.strip_wide.iter().any(|w| (w - strip.strip_wide[0]).abs() > 1e-4), "each as wide as its own particle");
        assert!(of(r#","trail":{"life":1,"width":1,"join":"particles"}"#).sprites(1., anchor).is_empty(), "one particle makes no line");
    }

    /// BUG-5e1a7bf6: the strip's own program takes a width for each point. A READING, said by no program: the game writes there
    /// the width the particle had when it was at that point. SUPERPOWER's Electric_Cylinder at age 16: 12 cm at the foot, 60 at
    /// the head; a strip whose particle does not grow keeps its one width.
    #[test]
    fn a_strip_s_points_are_as_wide_as_the_particle_was_there() {
        let of = |grow: &str| brilliant(&format!(r#"{{"count":1,"life":16,"size":[60,60,60]{grow},"direction":[0,0,1],"push":0.5,"draw":"none",
            "trail":{{"life":1,"width":1,"world":true,"dies":true,"inherit":true}}}}"#));
        let strip = of(r#","grow":[[0,0.2,0.2,0.2],[1,1,1,1]]"#).sprites(15.999, anchor).remove(0);
        let wide: Vec<f32> = strip.strip_wide.iter().map(|w| w / super::UNIT).collect();
        assert_eq!(wide.len(), strip.strip.len());
        assert!((wide[0] - 60.).abs() < 0.1 && (wide[wide.len() - 1] - 12.).abs() < 0.1, "head to foot: {wide:?}");
        assert!(wide.windows(2).all(|w| w[0] > w[1]), "{wide:?}");
        let still = of("").sprites(15.999, anchor).remove(0);
        assert!(still.strip_wide.is_empty() && (still.size[0] / super::UNIT - 60.).abs() < 0.1, "{:?}", still.strip_wide);
    }

    #[test]
    fn a_trails_width_between_two_is_each_particles_own() {
        let of = |random: &str| brilliant(&format!(r#"{{"count":2,"life":20,"size":[1,1,1],"trail":{{"life":0.5,"width":0.75,"world":true{random}}}}}"#));
        let widths = |made: &super::Made, frame: f32| made.sprites(frame, anchor).iter().filter(|s| !s.strip.is_empty()).map(|s| s.size[0] / super::UNIT).collect::<Vec<_>>();
        let uneven = of(r#","width_random":0.3333"#);
        let early = widths(&uneven, 4.);
        assert_eq!(early.len(), 2);
        assert!(early.iter().all(|w| (0.49..=0.76).contains(w)) && (early[0] - early[1]).abs() > 1e-4, "{early:?}");
        assert_eq!(widths(&uneven, 12.), early, "each its own for its whole life");
        assert!(widths(&of(""), 4.).iter().map(|w| (w - 0.75).abs() < 1e-4).eq([true, true]));
    }

    /// BUG-5e1a7c17: PERISH SONG's black card before the lens hid the field wholly for a second; its darkening is the
    /// move's `screen_colour`, under which trees and both Pokemon are still made out.
    #[test]
    fn brilliant_diamonds_black_card_before_the_lens_is_not_drawn() {
        let of = |game: &str, red: f32| {
            let text = r#"{"format":1,"move":{"game":"GAME","rate":30,"end":60,"steps":[{"at":0,"to":9,"do":"particle_lens","handle":0,"length":17},{"at":0,"to":9,"do":"particle","handle":0,"file":"f"}]},"files":{"f":[{"count":1,"every":30,"duration":30,"life":30,"size":[16,9,1],"blend":"over","colour":[[0,RED,0,0]],"alpha":[[0,1]]}]}}"#;
            let made = Made::parse(&text.replace("GAME", game).replace("RED", &red.to_string())).expect("the made-up move reads");
            made.sprites(5., anchor).len()
        };
        assert_eq!(of("bdsp", 0.), 0, "the black card");
        assert_eq!(of("bdsp", 1.), 1, "a card with a colour of its own stays");
        assert_eq!(of("letsgo", 0.), 1, "Let's Go's cards stay");
    }

    #[test]
    fn a_cover_is_read_and_is_no_solid() {
        let e: super::Emitter = serde_json::from_str(r#"{"cover":true}"#).expect("reads");
        assert!(e.cover && !e.solid);
    }

    #[test]
    fn a_mesh_whose_points_colour_is_added_says_so() {
        let e: super::Emitter = serde_json::from_str(r#"{"points_added":true}"#).expect("reads");
        assert!(e.points_added);
        assert!(!serde_json::from_str::<super::Emitter>("{}").expect("reads").points_added);
    }

    use super::*;

    #[test]
    fn a_pictures_wraps_reach_the_shader_in_its_own_order() {
        let p: Picture = serde_json::from_str(r#"{"file":"a.png","across":1,"down":1,"frames":1,"wrap":[["repeat","mirror"],["clamp","repeat"]],
            "second":{"file":"b.png","across":1,"down":1,"frames":1}}"#).unwrap();
        assert_eq!(p.wraps(), [2., 1., 3., 2.]);
        assert_eq!(p.second.as_ref().map(|s| s.file.as_str()), Some("b.png"));
        assert_eq!(p.second.unwrap().wraps(), [0.; 4]);
    }

    #[test]
    fn a_picture_that_slides_lies_as_often_as_it_says_and_moves_by_its_age() {
        // Two pictures, each [times across, times down, across a frame, down a frame]: the second slides up and back.
        let slide = [[1., 3., 0., 0.], [2., 1., -0.005, -0.025]];
        let [first, second] = laid(&slide, 60.);
        assert_eq!(first, [1., 3., 0., 0.]);
        assert_eq!([second[0], second[1]], [2., 1.]);
        // the slide is kept within two pictures, so a mirrored wrap comes round as well as a repeated one
        assert!((second[2] - 1.7).abs() < 1e-4 && (second[3] - 0.5).abs() < 1e-4, "{second:?}");
        // nothing said: once, standing
        assert_eq!(laid(&[], 9.), [[1., 1., 0., 0.]; 2]);
    }

    #[test]
    fn of_the_two_cameras_numbered_112_and_113_the_nearer_one_plays() {
        let made = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":100,"steps":[
                {"at":21,"to":27,"do":"camera_to","who":1,"node":5,"pos":[280,80,400],"look":[0,30,0],"variant":112},
                {"at":21,"to":27,"do":"camera_to","who":1,"node":5,"pos":[180,80,260],"look":[0,30,0],"variant":113}]},"files":{}}"#,
        )
        .unwrap();
        assert_eq!(made.steps.iter().map(|s| s.variant).collect::<Vec<_>>(), [113]);
    }

    #[test]
    fn the_screens_glow_holds_until_the_next_setting_and_a_reset_gives_it_back() {
        let made = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":100,"steps":[
                {"at":10,"to":20,"do":"glare","luminance":20,"threshold":0.8},
                {"at":50,"to":60,"do":"glare","reset":1}]},"files":{}}"#,
        )
        .unwrap();
        assert_eq!(made.glare(9.), None);
        assert_eq!(made.glare(15.), Some((0.5, 20., 0.8)));
        assert_eq!(made.glare(40.), Some((1., 20., 0.8)));
        assert_eq!(made.glare(55.), Some((0.5, 20., 0.8)));
        assert_eq!(made.glare(60.), None);
    }

    #[test]
    fn a_step_said_for_one_side_plays_only_when_that_side_uses_the_move() {
        let made = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":100,"steps":[
                {"at":0,"to":90,"do":"particle","handle":1,"file":"plain.ptcl","user":0},
                {"at":0,"to":90,"do":"particle","handle":1,"file":"mirrored.ptcl","user":1},
                {"at":0,"to":90,"do":"particle","handle":2,"file":"both.ptcl"}]},"files":{}}"#,
        )
        .unwrap();
        let files = |m: &Made| m.steps.iter().map(|s| s.file.clone()).collect::<Vec<_>>();
        assert_eq!(files(made.seen_by(0)), ["plain.ptcl", "both.ptcl"]);
        assert_eq!(files(made.seen_by(3)), ["mirrored.ptcl", "both.ptcl"]);
        assert_eq!(files(made.seen_by(2)), files(&made));
    }

    fn made() -> Made {
        Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":120,"steps":[
                {"at":0,"to":0,"do":"camera_to","who":0,"node":2,"pos":[100,60,300],"look":[0,25,0]},
                {"at":10,"to":20,"do":"camera_to","who":1,"node":5,"pos":[200,60,300],"look":[0,25,0],"variant":112},
                {"at":10,"to":20,"do":"camera_to","who":1,"node":5,"pos":[900,900,900],"look":[0,0,0],"variant":113},
                {"at":10,"to":90,"do":"particle","handle":1,"file":"made.ptcl"},
                {"at":10,"to":10,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]},
                {"at":20,"to":40,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,200]},
                {"at":10,"to":10,"do":"particle_scale","handle":1,"scale":[2,2,2]},
                {"at":50,"to":50,"do":"knock_back","who":1},
                {"at":60,"to":70,"do":"camera_shake","srate":20,"erate":0},
                {"at":100,"to":100,"do":"camera_reset"}]},
              "files":{"made.ptcl":[{"delay":0,"duration":10,"count":3,"every":5,"life":20,"size":[50,40,50],"follows":true,
                  "alpha":[[0,1],[1,0]],"picture":{"file":"pictures/p.png","across":4,"down":1,"frames":4}}]}}"#,
        )
        .expect("the made-up move reads")
    }

    fn anchor(who: usize, _node: u32) -> Anchor {
        if who == 0 { Anchor { pos: [0., 1., 1.], yaw: std::f32::consts::PI } } else { Anchor { pos: [0., 1., -2.], yaw: 0. } }
    }

    #[test]
    fn a_move_that_only_hands_the_camera_back_places_no_camera_of_its_own() {
        // BONE CLUB and PAY DAY's kind of file against one with a shot of its own.
        let made = |steps: &str| Made::parse(&format!(r#"{{"format":1,"move":{{"rate":60,"end":30,"steps":[{steps}]}},"files":{{}}}}"#)).expect("reads");
        assert!(!made(r#"{"at":0,"to":0,"do":"camera_reset"},{"at":10,"to":20,"do":"camera_shake","srate":3,"erate":0}"#).places_camera());
        assert!(made(r#"{"at":0,"to":0,"do":"camera_to","who":0,"node":5,"pos":[100,20,250],"look":[0,0,0]},{"at":20,"to":20,"do":"camera_reset"}"#).places_camera());
    }

    #[test]
    fn a_folder_gives_the_moves_it_holds_and_a_broken_file_is_left_out() {
        let dir = std::env::temp_dir().join(format!("made-move-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("letsgo_effects/made")).expect("folder");
        std::fs::write(dir.join("letsgo_effects/made/26.json"), r#"{"format":1,"move":{"rate":60,"end":30,"steps":[]},"files":{}}"#).expect("file");
        std::fs::write(dir.join("letsgo_effects/made/53.json"), "{").expect("file");
        let found = read(&dir);
        std::fs::remove_dir_all(&dir).expect("gone");
        assert_eq!(found.keys().copied().collect::<Vec<_>>(), ["MOVE_JUMP_KICK"]);
    }

    /// Every move Setup made is played, under its own name, an added move's too; a file of no move's number is left alone.
    #[test]
    fn every_move_setup_made_is_taken_under_its_name() {
        let dir = std::env::temp_dir().join(format!("made-numbers-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("letsgo_effects/made")).expect("folder");
        let one = r#"{"format":1,"move":{"rate":60,"end":1,"steps":[]},"files":{}}"#;
        for name in ["26.json", "45.json", "814.json", "9999.json", "list.json"] {
            std::fs::write(dir.join("letsgo_effects/made").join(name), one).expect("file");
        }
        let found = read(&dir);
        std::fs::remove_dir_all(&dir).expect("gone");
        let mut names: Vec<_> = found.keys().copied().collect();
        names.sort_unstable();
        assert_eq!(names, ["MOVE_DUAL_WINGBEAT", "MOVE_GROWL", "MOVE_JUMP_KICK"]);
    }

    #[test]
    fn an_added_move_with_no_file_plays_the_file_of_the_move_it_borrows_from() {
        let one = |end: u32| Made::parse(&format!(r#"{{"format":1,"move":{{"rate":60,"end":{end},"steps":[]}},"files":{{}}}}"#)).expect("made");
        let mut made = HashMap::from([("MOVE_THUNDER_WAVE", one(30))]);
        let played = |made: &HashMap<&'static str, Made>, id: &str| made_for(made, id).map(|m| std::ptr::eq(m, &made["MOVE_THUNDER_WAVE"]));
        assert_eq!(played(&made, "MOVE_NUZZLE"), Some(true));
        assert!(made_for(&made, "MOVE_POUND").is_none(), "a FireRed move borrows from none");
        made.insert("MOVE_NUZZLE", one(40));
        assert_eq!(played(&made, "MOVE_NUZZLE"), Some(false), "its own file comes first");
    }

    /// The ball light's five files are played under their own sequence names, and a folder without them gives none.
    #[test]
    fn the_ball_lights_files_are_taken_under_their_own_names() {
        let dir = std::env::temp_dir().join(format!("made-events-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("letsgo_effects/made")).expect("folder");
        assert!(read(&dir).is_empty(), "no file, no look");
        let one = r#"{"format":1,"move":{"rate":60,"end":1,"steps":[]},"files":{}}"#;
        for name in ["ee002", "es010", "ee410", "ee420", "ee430", "ee610", "ee620", "ee630"] {
            std::fs::write(dir.join(format!("letsgo_effects/made/{name}.json")), one).expect("file");
        }
        let found = read(&dir);
        std::fs::remove_dir_all(&dir).expect("gone");
        let mut names: Vec<_> = found.keys().copied().collect();
        names.sort_unstable();
        assert_eq!(names, ["ee002", "ee410", "ee420", "ee610", "ee620", "ee630", "es010"]);
    }

    /// The recall's light in the numbers of its design: the beam's root stands beside and behind the Pokemon at a trainer's waist,
    /// the beam reaches its middle (node 15), and the swirl goes from there to the root.
    fn ball_light() -> Made {
        Made::parse(
            r#"{"format":1,"marks":{"unseen":36},"view":{"name":"ee610","fps":60,"avoid":[],"fov":[0.5],"position":[[0,1,5]],"rotation":[[0,0,0,1]]},
              "move":{"rate":60,"end":87,"steps":[
                {"at":11,"to":55,"do":"particle","handle":1,"file":"line"},
                {"at":11,"to":55,"do":"particle_to_point","handle":1,"point":[250,0,-500],"waist":1,"frames":0},
                {"at":12,"to":22,"do":"particle_length","handle":1,"who":0,"node":15,"base":50},
                {"at":37,"to":84,"do":"particle","handle":2,"file":"swirl"},
                {"at":37,"to":37,"do":"particle_place","handle":2,"who":0,"node":15,"pos":[0,0,0]},
                {"at":39,"to":84,"do":"particle_to_point","handle":2,"point":[250,0,-500],"waist":1,"frames":12},
                {"at":21,"to":35,"do":"scale","who":0,"scale":[0.01,0.01,0.01]},
                {"at":36,"to":36,"do":"visible","who":0,"visible":0}]},
              "files":{"line":[{"count":1,"every":100,"duration":1,"life":100,"size":[40,50,70],"draw":"flat","follows":true}],
                       "swirl":[{"count":1,"every":100,"duration":1,"life":100,"size":[40,50,70],"follows":true}]}}"#,
        )
        .expect("the made-up light reads")
    }

    fn subject(who: usize, node: u32) -> Anchor {
        let height = if node == 15 { 0.6 } else { 0. };
        Anchor { pos: [0., height, if who == 0 { 0. } else { 6. }], yaw: 0. }
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.001)
    }

    #[test]
    fn the_beam_starts_beside_the_trainer_and_reaches_the_pokemons_middle() {
        let m = ball_light();
        let root = |s: &Sprite| -> [f32; 3] { let way = s.along.expect("it points at the Pokemon"); std::array::from_fn(|i| s.pos[i] - way[i] * s.size[1] * 0.5) };
        let first = m.sprites(11., subject)[0].clone();
        assert!(near(root(&first), [2.5, 1.2, -5.0]) && (first.size[1] - 0.5).abs() < 0.001, "{first:?}");
        let full = m.sprites(22., subject)[0].clone();
        assert!(near(root(&full), [2.5, 1.2, -5.0]) && (full.size[1] - 5.62).abs() < 0.05 && (full.size[0] - 0.4).abs() < 0.001, "{full:?}");
        assert!(near(std::array::from_fn(|i| full.pos[i] + full.along.expect("way")[i] * full.size[1] * 0.5), [0., 0.6, 0.]), "its end is on the middle: {full:?}");
    }

    #[test]
    fn the_swirl_goes_from_the_pokemons_middle_to_the_beams_root() {
        let m = ball_light();
        let swirl = |frame: f32| m.sprites(frame, subject).into_iter().find(|s| s.file == "swirl").expect("the swirl lives").pos;
        assert!(near(swirl(39.), [0., 0.6, 0.]), "{:?}", swirl(39.));
        assert!(near(swirl(84.), [2.5, 1.2, -5.0]) && near(swirl(51.), [2.5, 1.2, -5.0]), "there after its 12 frames: {:?}", swirl(51.));
    }

    #[test]
    fn the_pokemon_shrinks_and_is_gone_and_the_file_says_its_marks_and_view() {
        let m = ball_light();
        let scale = m.stage(28., subject).scale[0][0];
        assert!(scale > 0.01 && scale < 1., "{scale}");
        assert!(!m.stage(36., subject).visible[0] && m.stage(20., subject).visible[0]);
        assert_eq!(m.marks.get("unseen"), Some(&36.));
        assert_eq!(m.view.as_ref().map(|v| (v.name.as_str(), v.position.len())), Some(("ee610", 1)));
    }

    #[test]
    fn a_two_turn_move_plays_its_own_file_on_each_turn_and_stays_away_between() {
        let dir = std::env::temp_dir().join(format!("made-turns-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("letsgo_effects/made")).expect("folder");
        let file = |end: u32, steps: &str| format!(r#"{{"format":1,"move":{{"rate":60,"end":{end},"steps":[{steps}]}},"files":{{}}}}"#);
        let away = r#"{"at":0,"to":0,"do":"away","who":0,"visible":0},{"at":22,"to":22,"do":"away","who":0,"visible":1}"#;
        std::fs::write(dir.join("letsgo_effects/made/19.json"), file(230, away)).expect("file");
        std::fs::write(dir.join("letsgo_effects/made/19_charge.json"), file(61, "")).expect("file");
        std::fs::write(dir.join("letsgo_effects/made/26.json"), file(30, "")).expect("file");
        let found = read(&dir);
        std::fs::remove_dir_all(&dir).expect("gone");
        let fly = &found["MOVE_FLY"];
        assert_eq!((fly.turn(true).map(|m| m.end), fly.turn(false).map(|m| m.end)), (Some(61.), Some(230.)));
        assert!(found["MOVE_JUMP_KICK"].turn(true).is_none());
        assert_eq!((fly.stage(10., anchor).visible, fly.stage(22., anchor).visible), ([false, true], [true, true]));
    }

    #[test]
    fn a_two_turn_move_s_files_are_those_of_both_its_turns() {
        // SKY ATTACK: its charge turn names a model its strike does not; the battle held the strike's files alone and the look of
        // the charge waited for that model for good.
        let dir = std::env::temp_dir().join(format!("made-held-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("letsgo_effects/made")).expect("folder");
        std::fs::write(dir.join("letsgo_effects/made/143.json"), r#"{"format":1,"move":{"rate":60,"end":200,"steps":[]},"files":{}}"#).expect("file");
        std::fs::write(dir.join("letsgo_effects/made/143_charge.json"), r#"{"format":1,"move":{"rate":60,"end":90,"steps":[{"at":0,"to":9,"do":"model","handle":1,"file":"wing"}]},"files":{},"models":{"wing":"models/ew143_0_at_wing01.glb"}}"#).expect("file");
        let found = read(&dir);
        std::fs::remove_dir_all(&dir).expect("gone");
        let held: Vec<&str> = found["MOVE_SKY_ATTACK"].turns().flat_map(|m| m.files_drawn().1).collect();
        assert_eq!(held, ["models/ew143_0_at_wing01.glb"]);
    }

    /// A status condition's own made file, named by its sequence, is played under the name the battle asks by; a sequence
    /// number with no status is left alone.
    #[test]
    fn a_statuss_made_file_is_taken_under_the_statuss_name() {
        let dir = std::env::temp_dir().join(format!("made-statuses-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("letsgo_effects/made")).expect("folder");
        let one = r#"{"format":1,"move":{"rate":60,"end":1,"steps":[]},"files":{}}"#;
        // (es008 and es009 are a stat's rise and fall: es012 is a number the battle asks nothing of)
        for n in (1..=7).chain([12]) {
            std::fs::write(dir.join(format!("letsgo_effects/made/es{n:03}.json")), one).expect("file");
        }
        let found = read(&dir);
        std::fs::remove_dir_all(&dir).expect("gone");
        let mut names: Vec<_> = found.keys().copied().collect();
        names.sort_unstable();
        let mut want = ["SLP", "PSN", "BRN", "FRZ", "PRZ", "CONFUSION", "INFATUATION"].map(|s| format!("B_ANIM_STATUS_{s}"));
        want.sort();
        assert_eq!(names, want);
    }

    /// Let's Go's own effects of a stat's change, es008 (a rise) and es009 (a fall), are one each for every stat: every stat
    /// look of that way plays it, one stage or two, and a folder without them leaves the look ours.
    #[test]
    fn a_stat_changes_own_effect_is_taken_for_every_stat_of_its_way() {
        assert_eq!([stat_way_under("STAT_UP_ATK", [false, true]), stat_way_under("STAT_DOWN_ATK", [false, true])], [None, Some("STAT_DOWN")], "rises off alone");
        assert_eq!([stat_way_under("STAT_UP_ATK", [true, false]), stat_way_under("STAT_DOWN2_DEF", [true, false])], [Some("STAT_UP"), None], "falls off alone");
        let dir = std::env::temp_dir().join(format!("made-stats-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("letsgo_effects/made")).expect("folder");
        let one = |end: u32| format!(r#"{{"format":1,"move":{{"rate":60,"end":{end},"steps":[]}},"files":{{}}}}"#);
        let none = read(&dir);
        std::fs::write(dir.join("letsgo_effects/made/es008.json"), one(61)).expect("file");
        std::fs::write(dir.join("letsgo_effects/made/es009.json"), one(91)).expect("file");
        let found = read(&dir);
        std::fs::remove_dir_all(&dir).expect("gone");
        let end = |id: &str| made_for(&found, id).map(|m| m.secs(0));
        assert_eq!(end("STAT_UP_ATK"), Some(61. / 60.), "a rise");
        assert_eq!(end("STAT_UP2_SPE"), end("STAT_UP_ATK"));
        assert_eq!(end("STAT_UP_ALL"), end("STAT_UP_ATK"));
        assert_eq!(end("STAT_DOWN_EVA"), Some(91. / 60.), "a fall");
        assert_eq!(end("STAT_DOWN2_DEF"), end("STAT_DOWN_EVA"));
        assert!(made_for(&none, "STAT_DOWN_EVA").is_none());
    }

    /// Brilliant Diamond's weather sequences are played under the names the battle asks by.
    #[test]
    fn a_weathers_made_file_is_taken_under_the_name_the_battle_asks_by() {
        let dir = std::env::temp_dir().join(format!("made-weathers-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("letsgo_effects/made")).expect("folder");
        let one = r#"{"format":1,"move":{"rate":60,"end":1,"steps":[]},"files":{}}"#;
        for n in 0..5 {
            std::fs::write(dir.join(format!("letsgo_effects/made/et{n:03}.json")), one).expect("file");
        }
        let found = read(&dir);
        std::fs::remove_dir_all(&dir).expect("gone");
        let mut names: Vec<_> = found.keys().copied().collect();
        names.sort_unstable();
        // (each weather also under its turn's end, BUG-5e1a7cab)
        assert_eq!(names, ["B_ANIM_HAIL_CONTINUES", "B_ANIM_HAIL_TURN_END", "B_ANIM_RAIN_CONTINUES", "B_ANIM_RAIN_TURN_END", "B_ANIM_SANDSTORM_CONTINUES", "B_ANIM_SANDSTORM_TURN_END", "B_ANIM_SUN_CONTINUES", "B_ANIM_SUN_TURN_END", "B_ANIM_WEATHER_END"]);
    }

    /// A move that brings its own sounds gives each at its step's time, by the folder they lie in; one that lacks a wave
    /// for any of them gives none, so that ours plays. A wave is made when its file is in the folder: the files are written
    /// here since the reader began asking for them (before, the names alone did).
    #[test]
    fn a_move_brings_its_own_sounds_only_when_every_one_is_made() {
        let dir = std::env::temp_dir().join(format!("made-sounds-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("letsgo_effects/made/sounds")).expect("folder");
        for n in 1..=3 {
            std::fs::write(dir.join(format!("letsgo_effects/made/sounds/lg-{n}.wav")), b"wave").expect("file");
        }
        std::fs::write(dir.join("letsgo_effects/made/26.json"), r#"{"format":1,"move":{"rate":60,"end":60,"steps":[
            {"at":0,"to":0,"do":"sound","cue":"a","waves":["made/sounds/lg-1.wav"]},
            {"at":30,"to":30,"do":"sound","cue":"b","heard":1,"waves":["made/sounds/lg-2.wav","made/sounds/lg-3.wav"]}]},"files":{}}"#).expect("file");
        std::fs::write(dir.join("letsgo_effects/made/53.json"), r#"{"format":1,"move":{"rate":60,"end":60,"steps":[
            {"at":0,"to":0,"do":"sound","cue":"a","waves":["made/sounds/lg-1.wav"]},{"at":30,"to":30,"do":"sound","cue":"b"}]},"files":{}}"#).expect("file");
        let found = read(&dir);
        std::fs::remove_dir_all(&dir).expect("gone");
        let wave = |n: u32| dir.join("letsgo_effects").join(format!("made/sounds/lg-{n}.wav")).to_string_lossy().into_owned();
        assert_eq!(found["MOVE_JUMP_KICK"].own_sounds(0), Some(vec![(0., wave(1), None), (0.5, wave(2), Some(1)), (0.5, wave(3), Some(1))]));
        assert_eq!(found["MOVE_FLAMETHROWER"].own_sounds(0), None);
        assert_eq!(found["MOVE_JUMP_KICK"].wave_lines("MOVE_JUMP_KICK", 0)[1], "[move-sound] MOVE_JUMP_KICK: event b wave lg-2.wav at frame 30 (0.50 s in)");
        // Said once, as the folder is read: the one that lacks a wave, not the whole one.
        assert!(found["MOVE_FLAMETHROWER"].sounds_unmade() && !found["MOVE_JUMP_KICK"].sounds_unmade() && !made().sounds_unmade());
        assert_eq!(made().own_sounds(0), None, "a move with no sound of its own");
    }

    /// A wave the made file names that is not in the folder is no wave: the step counts as not made and our sounds play,
    /// where the move's own step would have been silent.
    #[test]
    fn a_wave_whose_file_is_not_there_leaves_the_move_with_our_sounds() {
        let dir = std::env::temp_dir().join(format!("made-wave-gone-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("letsgo_effects/made/sounds")).expect("folder");
        std::fs::write(dir.join("letsgo_effects/made/sounds/lg-1.wav"), b"wave").expect("file");
        std::fs::write(dir.join("letsgo_effects/made/26.json"), r#"{"format":1,"move":{"rate":60,"end":60,"steps":[
            {"at":0,"to":0,"do":"sound","cue":"a","waves":["made/sounds/lg-1.wav"]},
            {"at":30,"to":30,"do":"sound","cue":"b","waves":["made/sounds/lg-2.wav"]}]},"files":{}}"#).expect("file");
        let found = read(&dir);
        std::fs::remove_dir_all(&dir).expect("gone");
        assert_eq!(found["MOVE_JUMP_KICK"].own_sounds(0), None);
        assert!(found["MOVE_JUMP_KICK"].sounds_unmade());
    }

    /// The screen's feedback: nothing before it is on, a setting reached over its frames, gone when off, fresh when on again; a
    /// move without the steps has none at any frame.
    #[test]
    fn the_screens_feedback_is_on_between_its_switches_and_glides_to_each_setting() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":90,"steps":[
                {"at":2,"to":2,"do":"feedback_on","visible":1},
                {"at":5,"to":8,"do":"feedback","weight":0.5,"zoom":0.9,"turn":2,"bright":1,"contrast":1,"saturation":1,"hue":0},
                {"at":20,"to":20,"do":"feedback_on","visible":0},
                {"at":30,"to":30,"do":"feedback_on","visible":1}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        assert_eq!(m.feedback(1.), None);
        assert_eq!(m.feedback(3.), Some(Feedback::NEUTRAL));
        let half = m.feedback(6.5).expect("on");
        assert!((half.weight - 0.25).abs() < 1e-6 && (half.zoom - 0.95).abs() < 1e-6 && (half.turn - 1.).abs() < 1e-6, "{half:?}");
        assert_eq!(m.feedback(10.).map(|f| f.weight), Some(0.5));
        assert_eq!(m.feedback(25.), None);
        assert_eq!(m.feedback(40.), Some(Feedback::NEUTRAL));
        assert!((0..120).all(|f| made().feedback(f as f32).is_none()));
    }

    /// Two pictures of half a game frame leave what one of a whole frame does; neutral values stay neutral at any rate.
    #[test]
    fn the_feedback_lasts_as_long_at_any_frame_rate() {
        let fb = Feedback { weight: 0.5, zoom: 0.9, turn: 2., ..Feedback::NEUTRAL };
        let half = fb.over(0.5);
        assert!((half.weight * half.weight - 0.5).abs() < 1e-6 && (half.zoom * half.zoom - 0.9).abs() < 1e-6 && half.turn == 1.);
        let still = Feedback::NEUTRAL.over(0.5);
        assert_eq!((still.zoom, still.turn, still.bright, still.contrast, still.saturation, still.hue, still.weight), (1., 0., 1., 1., 1., 0., 0.));
    }

    /// D-1682: a JUMP KICK's target is out of its place at the hit and back at it at the end; a MEGA KICK's never leaves it.
    #[test]
    fn a_jump_kick_pushes_its_target_back_and_a_mega_kick_does_not() {
        let text = r#"{"format":1,"move":{"rate":60,"end":90,"steps":[{"at":9,"to":9,"do":"knock_back","who":1}]},"files":{}}"#;
        let made = Made::parse(text).expect("the made-up move reads");
        let far = |id: &str, frame: f32| made.push(id, 0, frame);
        assert_eq!(far("MOVE_JUMP_KICK", 8.), 0., "not before the hit");
        assert_eq!(far("MOVE_JUMP_KICK", 12.), 0.4, "at the hit");
        assert_eq!(far("MOVE_JUMP_KICK", 26.), 0.4, "held");
        assert_eq!(far("MOVE_JUMP_KICK", 45.), 0., "back in its place");
        assert_eq!(far("MOVE_DOUBLE_KICK", 12.), 0.1);
        assert_eq!(far("MOVE_COMET_PUNCH", 14.), 0.4, "the punch and its burst stand clear of the body thrown back");
        assert!((0..90).all(|f| far("MOVE_MEGA_KICK", f as f32) == 0.), "MEGA KICK shows no push");
    }

    /// The battle's hit waits for the hit mark, for every move: with a mark, its last particle's end; with other files on the
    /// target too, the one named for the hit decides (THUNDERBOLT's beams outlive the move); with none, the hit itself.
    #[test]
    fn the_battle_s_hit_comes_when_the_hit_mark_on_the_target_has_died() {
        let at = |steps: &str| {
            let text = r#"{"format":1,"move":{"rate":60,"end":90,"steps":[STEPS]},"files":{"a_hit.ptcl":[{"delay":0,"duration":1,"life":8},{"delay":2,"duration":2,"life":24}],"beam.ptcl":[{"delay":0,"duration":100,"life":100}]}}"#;
            let frames = Made::parse(&text.replace("STEPS", steps)).expect("the made-up move reads").blink_secs(0) * 60.;
            (frames * 10.).round() / 10.
        };
        let back = r#"{"at":12,"to":12,"do":"knock_back","who":1}"#;
        let file = |handle: u32, name: &str, who: u32| format!(r#"{{"at":10,"to":47,"do":"particle","handle":{handle},"file":"{name}"}},{{"at":10,"to":10,"do":"particle_place","handle":{handle},"who":{who},"node":5,"pos":[0,0,0]}}"#);
        assert_eq!(at(&format!("{back},{}", file(0, "a_hit.ptcl", 1))), 38., "the mark: from frame 10, 28 frames long");
        assert_eq!(at(&format!("{back},{},{}", file(0, "a_hit.ptcl", 1), file(1, "beam.ptcl", 1))), 38., "a beam on the target is not the mark");
        assert_eq!(at(&format!("{back},{}", file(1, "beam.ptcl", 1))), 90., "no file named for the hit: what stands on it, never past the move's end");
        assert_eq!(at(&format!("{back},{}", file(0, "a_hit.ptcl", 0))), 12., "a file on the user is no mark: the hit itself");
        assert_eq!(at(r#"{"at":30,"to":30,"do":"motion","who":1,"motion":16}"#), 30., "no knock back and no file: the target's hurt is the hit, and it blinks there");
    }

    #[test]
    fn a_camera_twist_rolls_there_over_its_frames_and_back() {
        let made = |steps: &str| Made::parse(&format!(r#"{{"format":1,"move":{{"rate":60,"end":130,"steps":[{steps}]}},"files":{{}}}}"#)).expect("reads");
        let m = made(r#"{"at":45,"to":112,"do":"camera_twist","twist":-10},{"at":120,"to":120,"do":"camera_twist","twist":0}"#);
        for (frame, degrees) in [(44., 0.), (45., 0.), (78., -10. * 33. / 67.), (112., -10.), (119., -10.), (120., 0.)] {
            assert!((m.roll(frame) - degrees).abs() < 1e-4, "frame {frame}: {}", m.roll(frame));
        }
        assert!(m.holds_camera(78.) && !m.holds_camera(44.) && !m.places_camera());
        let dropped = made(r#"{"at":0,"to":0,"do":"camera_twist","twist":-10},{"at":20,"to":20,"do":"camera_reset"}"#);
        assert_eq!((dropped.roll(10.), dropped.roll(20.)), (-10., 0.));
    }

    #[test]
    fn a_move_is_as_long_as_its_frames_and_lands_at_its_knock_back() {
        let m = made();
        assert!((m.secs(0) - 2.).abs() < 1e-4 && (m.hit_secs(0) - 50. / 60.).abs() < 1e-4);
    }

    #[test]
    fn a_camera_that_takes_no_time_cuts_one_that_takes_time_goes_there_and_the_lower_of_two_plays() {
        let m = made();
        let first = m.camera(0.);
        assert_eq!((first.k, first.from, first.to.map(|s| s.eye)), (1., None, Some([100., 60., 300.])));
        let half = m.camera(15.);
        assert_eq!((half.k, half.from.map(|s| s.eye), half.to.map(|s| (s.who, s.eye))), (0.5, Some([100., 60., 300.]), Some((1, [200., 60., 300.]))));
        assert_eq!(m.camera(110.).to, None);
    }

    #[test]
    fn a_place_beside_a_pokemon_is_turned_the_way_it_faces() {
        let p = anchor(0, 0).place([100., 50., 300.]);
        for (got, want) in p.iter().zip([-1., 1.5, -2.]) {
            assert!((got - want).abs() < 1e-4, "{p:?}");
        }
    }

    #[test]
    fn particles_are_born_in_waves_follow_their_emitter_grow_old_and_die() {
        let m = made();
        assert!(m.sprites(9., anchor).is_empty());
        let born = m.sprites(10., anchor);
        assert_eq!(born.len(), 3);
        assert!((born[0].pos[2] - 1.).abs() < 1e-4 && born[0].size[0] == 1. && (born[0].size[1] - 0.8).abs() < 1e-4, "{born:?}");
        assert_eq!((born[0].rgba[3], born[0].cell), (1., 0));
        // Half a life on: both waves, the emitter 2 m ahead of the user (towards -z), the older half faded and on its third cell.
        let later = m.sprites(20., anchor);
        assert_eq!(later.len(), 6);
        assert_eq!((later[0].rgba[3], later[0].cell), (0.5, 2));
        assert!((m.sprites(25., anchor).first().expect("alive").pos[2] - 0.5).abs() < 1e-4);
        assert!(m.sprites(35., anchor).is_empty());
        assert!(m.sprites(95., anchor).is_empty());
    }

    #[test]
    fn a_picture_is_laid_on_as_its_emitter_says_and_its_colour_brightened() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":30,"do":"particle","handle":1,"file":"made.ptcl"}]},
              "files":{"made.ptcl":[
                  {"count":1,"life":20,"size":[50,50,50],"blend":"over","bright":2.0,"colour":[[0,0.5,0.25,1]],"alpha":[[0,0.5]],
                   "picture":{"file":"made/pictures/p.png","across":1,"down":1,"frames":1,"linear":true}},
                  {"count":1,"life":20,"size":[50,50,50],"blend":"subtract"},
                  {"count":1,"life":20,"size":[50,50,50]}]}}"#,
        )
        .expect("the made-up move reads");
        let born = m.sprites(0., anchor);
        assert_eq!(born.iter().map(|s| s.blend).collect::<Vec<_>>(), [Blend::Over, Blend::Subtract, Blend::Add]);
        assert_eq!(born[0].rgba, [1., 0.5, 2., 0.5]);
        assert_eq!(born[2].rgba, [1.; 4]);
        assert!(m.files["made.ptcl"][0].picture.as_ref().expect("its picture").linear);
    }

    #[test]
    fn a_particle_step_that_has_already_run_has_its_older_particles_from_its_first_frame() {
        // AURORA BEAM's beam starts 80 frames into its file; here 8, over waves every 5 frames.
        let made = |ahead: &str| Made::parse(&format!(
            r#"{{"format":1,"move":{{"rate":60,"end":120,"steps":[{{"at":10,"to":90,"do":"particle","handle":1,"file":"made.ptcl"{ahead}}}]}},
              "files":{{"made.ptcl":[{{"duration":10,"count":3,"every":5,"life":20,"size":[50,50,50]}}]}}}}"#)).expect("the made-up move reads");
        assert_eq!(made("").sprites(10., anchor).len(), 3);
        assert_eq!(made(r#","ahead":8"#).sprites(10., anchor).len(), 6);
        assert!(made(r#","ahead":8"#).sprites(9., anchor).is_empty(), "nothing before the step's own start");
    }

    #[test]
    fn a_card_keeps_a_chance_share_of_its_whole_first_speed_where_its_emitter_says_so() {
        // BILL's smoke: a line's push along its way, a share of 0.8 by chance. Without the number every card goes all of it.
        let of = |more: &str| lone(&format!(r#"{{"count":24,"life":100,"size":[5,5,5],"push":10,"direction":[1,0,0]{more}}}"#)).sprites(10., anchor);
        let (full, shared) = (of(""), of(r#","speed_random":0.8"#));
        let from = anchor(0, 0).pos;
        let went = |cards: &[Sprite]| -> Vec<f32> { cards.iter().map(|c| (c.pos[0] - from[0]).abs()).collect() };
        let (full, shared) = (went(&full), went(&shared));
        assert_eq!((full.len(), shared.len()), (24, 24));
        let whole = full[0];
        assert!(whole > 0. && full.iter().all(|&w| (w - whole).abs() < 1e-4), "{full:?}");
        assert!(shared.iter().all(|&w| w >= 0.2 * whole - 1e-4 && w <= whole + 1e-4), "{shared:?}");
        assert!(shared.iter().any(|&w| w < 0.5 * whole) && shared.iter().any(|&w| w > 0.7 * whole), "{shared:?}");
    }

    #[test]
    fn a_card_melts_as_it_nears_the_lens_between_its_emitters_two_numbers() {
        // Let's Go's ground smoke: gone at 0.3 m from the lens, whole from 1 m on.
        for (far, share) in [(0.1, 0.), (0.3, 0.), (0.65, 0.5), (1., 1.), (4., 1.)] {
            assert!((near_fade_at([0.3, 1.], far) - share).abs() < 1e-4, "{far}");
        }
    }

    #[test]
    fn a_card_moves_out_from_its_emitters_upright_axis_at_its_outward_speed_under_its_drag() {
        // BILL's scene: the burst's ground smoke, 7 a frame out, a drag of 0.97: 10.2 frames' way by the twelfth.
        let of = |more: &str, frame: f32| {
            let m = Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":60,"end":200,"steps":[{{"at":0,"to":100,"do":"particle","handle":1,"file":"f"}}]}},"files":{{"f":[{{"count":1,"life":100,"size":[5,5,5],"shape":"circle","radius":[10,10,10],"drag":0.97{more}}}]}}}}"#
            ))
            .expect("the made-up move reads");
            m.sprites(frame, anchor)[0].pos
        };
        let out = |p: [f32; 3]| (p[0] * p[0] + (p[2] - 1.) * (p[2] - 1.)).sqrt();
        let run = (1. - 0.97f32.powf(12.)) / 0.03;
        let (born, later) = (of(r#","outward":7"#, 0.), of(r#","outward":7"#, 12.));
        assert!((out(later) - out(born) - 0.07 * run).abs() < 0.02, "{born:?} {later:?}");
        assert!((later[1] - born[1]).abs() < 1e-4, "outward is level: {born:?} {later:?}");
        assert!((out(of("", 12.)) - out(of("", 0.))).abs() < 1e-4, "no number, no way out");
    }

    /// CRUNCH's burst: five spikes born in equal parts on a circle that stands upright, facing the target's front.
    #[test]
    fn a_lets_go_particle_flies_out_from_its_emitters_axis() {
        // (the push is told along z: CRUNCH's particle_auto_turn lays its upward push along the way, the circle's axis; this
        // made-up move has no such step, and a push left upward skews the fan)
        let m = lone(r#"{"count":5,"life":50,"size":[5,5,5],"shape":"circle","parts":5,"radius":[60,10,10],"speed":0.005,"push":0.05,"direction":[0,0,1],"outward":0.15,"draw":"stretched","tilt":[1.5708,0,0]}"#);
        let ways: Vec<[f32; 3]> = m.sprites(2., anchor).iter().map(|s| s.along.expect("flies")).collect();
        assert_eq!(ways.len(), 5);
        // The emitter's axis, up before the tilt, lies along z after it.
        for w in &ways {
            assert!(w[2].abs() < 0.35, "{w:?}");
        }
        let mut turns: Vec<f32> = ways.iter().map(|w| w[1].atan2(w[0]).to_degrees().rem_euclid(360.)).collect();
        turns.sort_by(f32::total_cmp);
        for i in 0..5 {
            let apart = (turns[(i + 1) % 5] - turns[i]).rem_euclid(360.);
            assert!((apart - 72.).abs() < 1., "{turns:?}");
        }
    }

    /// The sprites of one set at the origin heading `yaw`, ten frames in.
    fn set_at(emitters: &str, yaw: f32) -> Vec<Sprite> {
        let text = r#"{"format":1,"move":{"rate":30,"end":100,"steps":[{"at":0,"to":50,"do":"particle","handle":1,"file":"f"},
            {"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}]},"files":{"f":[EMITTERS]}}"#;
        Made::parse(&text.replace("EMITTERS", emitters)).expect("the made-up move reads").sprites(10., |_, _| Anchor { pos: [0.; 3], yaw })
    }

    const GLOW: &str = r#"{"count":1,"life":120,"size":[100,500,100],"draw":"own","pivot":[0,0.4,0],"turn3":[[1.5708,0],[1.5708,0],[0,0]]}"#;

    /// PSYBEAM's glow (BUG-5e1a7bfd, design part D): born a quarter about x and a quarter about y, it lies along the beam.
    #[test]
    fn a_card_in_its_emitters_plane_is_laid_by_its_turn_at_birth() {
        let corners = |emitter: &str| -> [[f32; 2]; 3] {
            let s = set_at(emitter, 0.).remove(0);
            let (turn, [w, l]) = (s.turn3.expect("laid in its plane"), s.size);
            let at = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| a[i] + b[i]) };
            let middle = at(s.pos, tilted([0., 0.4 * l, 0.], turn));
            let all: Vec<[f32; 3]> = [[-0.5, -0.5], [0.5, -0.5], [-0.5, 0.5], [0.5, 0.5]].iter().map(|[a, b]| at(middle, tilted([a * w, b * l, 0.], turn))).collect();
            std::array::from_fn(|k| [all.iter().map(|c| c[k]).fold(f32::MAX, f32::min), all.iter().map(|c| c[k]).fold(f32::MIN, f32::max)])
        };
        let near = |a: [[f32; 2]; 3], b: [[f32; 2]; 3]| (0..3).all(|k| (0..2).all(|n| (a[k][n] - b[k][n]).abs() < 1e-3));
        let turned = corners(GLOW);
        assert!(near(turned, [[0., 0.], [-0.5, 0.5], [-0.5, 4.5]]), "{turned:?}");
        let upright = corners(&GLOW.replace(r#","turn3":[[1.5708,0],[1.5708,0],[0,0]]"#, ""));
        assert!(near(upright, [[-0.5, 0.5], [-0.5, 4.5], [0., 0.]]), "{upright:?}");
    }

    #[test]
    fn a_cards_turn_goes_about_y_then_z_then_x() {
        let s = set_at(&GLOW.replace("[[1.5708,0],[1.5708,0],[0,0]]", "[[0.3,0],[0.5,0],[0.7,0]]"), 0.).remove(0);
        let turn = s.turn3.expect("laid in its plane");
        let (a, c, b) = (0.3_f32, 0.5_f32, 0.7_f32);
        let up = [-b.sin(), a.cos() * b.cos(), a.sin() * b.cos()];
        let across = [c.cos() * b.cos(), b.sin() * c.cos() * a.cos() + a.sin() * c.sin(), a.sin() * c.cos() * b.sin() - a.cos() * c.sin()];
        let (y, x) = (tilted([0., 1., 0.], turn), tilted([1., 0., 0.], turn));
        assert!((0..3).all(|i| (y[i] - up[i]).abs() < 1e-4 && (x[i] - across[i]).abs() < 1e-4), "{y:?} {x:?}");
    }

    /// PSYBEAM's three tubes are born at the set's own point and stay on it: where they part, the rule that orders them
    /// (`made_play::tied_order`) no longer reaches them (BUG-5e1a7bfd).
    #[test]
    fn the_tubes_of_a_beam_stand_at_one_place() {
        let tube = |size: &str, blend: &str| format!(r#"{{"count":1,"life":120,"size":{size},"draw":"own","follows":true,"blend":"{blend}","turn3":[[1.5708,0],[0,0],[0,0]],"mesh":{{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}}}}"#);
        let tubes = set_at(&[tube("[1,1,1]", "over"), tube("[0.5,1,0.5]", "over"), tube("[0.5,1,0.5]", "add")].join(","), 0.3);
        assert_eq!(tubes.len(), 3);
        assert!(tubes.iter().all(|s| s.pos == tubes[0].pos && s.file_place.is_none()));
    }

    /// The beam's thin white lines: a card in its emitter's plane, laid once, lies level along the beam (BUG-5e1a7bfd, its strokes).
    #[test]
    fn a_thin_card_in_its_emitters_plane_lies_along_its_row() {
        for yaw in [0., std::f32::consts::FRAC_PI_2, std::f32::consts::PI] {
            let line = set_at(r#"{"count":1,"life":20,"size":[2,70,2],"draw":"own","plane":[1.5708,0,0]}"#, yaw);
            let long = tilted([0., 1., 0.], line[0].turn3.expect("laid in its plane"));
            assert!(long[1].abs() < 0.01 && (long[0] * yaw.sin() + long[2] * yaw.cos()).abs() > 0.99, "{long:?} at {yaw}");
        }
    }

    #[test]
    fn a_card_and_a_mesh_laid_by_a_quarter_about_x_lie_on_one_axis() {
        let card = r#"{"count":1,"life":120,"size":[100,500,100],"draw":"own","turn3":[[1.5708,0],[0,0],[0,0]]}"#;
        let mesh = r#"{"count":1,"life":120,"size":[1,1,1],"draw":"own","turn3":[[1.5708,0],[0,0],[0,0]],"mesh":{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}}"#;
        for yaw in [0., -std::f32::consts::FRAC_PI_2] {
            let long: Vec<[f32; 3]> = set_at(&format!("{card},{mesh}"), yaw).iter().map(|s| tilted([0., 1., 0.], s.turn3.expect("laid"))).collect();
            assert_eq!(long.len(), 2);
            assert!((0..3).all(|i| (long[0][i] - long[1][i]).abs() < 1e-4) && long[0][1].abs() < 1e-3, "{long:?}");
        }
    }

    /// JUMP KICK's rays (BUG-5e1a7be5): the file's ball in equal parts, twenty streaks to every side, not by chance.
    #[test]
    fn a_ball_in_equal_parts_spreads_its_births_evenly() {
        let m = lone(r#"{"count":20,"life":30,"size":[5,5,5],"shape":"sphere","sphere_parts":20,"radius":[10,10,10],"speed":5,"draw":"stretched"}"#);
        let unit = |v: [f32; 3]| { let n = v.iter().map(|c| c * c).sum::<f32>().sqrt(); v.map(|c| c / n) };
        let ways: Vec<[f32; 3]> = m.sprites(2., anchor).iter().map(|s| unit(s.along.expect("flies"))).collect();
        assert_eq!(ways.len(), 20);
        for (i, a) in ways.iter().enumerate() {
            for b in &ways[i + 1..] {
                let cos: f32 = (0..3).map(|k| a[k] * b[k]).sum();
                assert!(cos < 0.3f32.cos(), "{a:?} {b:?}");
            }
        }
        let sum: f32 = (0..3).map(|k| ways.iter().map(|w| w[k]).sum::<f32>().powi(2)).sum::<f32>().sqrt();
        assert!(sum < 2., "{ways:?}");
    }

    /// How far the births of forty lie apart on each axis.
    fn born_over(emitter: &str) -> [f32; 3] {
        let at: Vec<[f32; 3]> = lone(emitter).sprites(0., anchor).iter().map(|s| s.pos).collect();
        assert_eq!(at.len(), 40);
        std::array::from_fn(|a| at.iter().map(|p| p[a]).fold(f32::MIN, f32::max) - at.iter().map(|p| p[a]).fold(f32::MAX, f32::min))
    }

    #[test]
    fn a_lets_go_line_under_a_quarter_turn_about_x_bears_up_and_down() {
        // The stat rise's rings: its line's length is on z, and the file's quarter turn stands it upright.
        let over = born_over(r#"{"count":40,"life":50,"size":[5,5,5],"shape":"line_z","radius":[1,1,354],"line":[130,0],"tilt":[-1.5708,0,0]}"#);
        assert!(over[1] > 1. && over[1] < 1.31 && over[0] < 0.02 && over[2] < 0.02, "{over:?}"); // metres
    }

    /// Where the births of forty lie on the upright, from the lowest to the highest, the node at nothing.
    fn born_between(line: &str) -> [f32; 2] {
        let emitter = format!(r#"{{"count":40,"life":50,"size":[5,5,5],"shape":"line_z","radius":[1,1,354]{line},"tilt":[-1.5708,0,0]}}"#);
        let at: Vec<f32> = lone(&emitter).sprites(0., anchor).iter().map(|s| s.pos[1]).collect();
        let node = anchor(0, 2).pos[1];
        [at.iter().copied().fold(f32::MAX, f32::min) - node, at.iter().copied().fold(f32::MIN, f32::max) - node]
    }

    /// Centre -1: the line begins at the node and goes up by its own length; 0: it lies about the node; 1: it ends there. The
    /// radius (354) is not the line's.
    #[test]
    fn a_lets_go_line_lies_from_its_centre_by_its_own_length() {
        for (centre, from, to) in [(-1, 0., 1.3), (0, -0.65, 0.65), (1, -1.3, 0.)] {
            let [low, high] = born_between(&format!(r#","line":[130,{centre}]"#));
            assert!((low - from).abs() < 0.15 && (high - to).abs() < 0.15 && low > from - 0.01 && high < to + 0.01, "{centre}: {low} {high}");
        }
        let [low, high] = born_between(""); // none said: the radius, as before
        assert!(high - low > 6., "{low} {high}");
    }

    /// SUPERPOWER's bolts (BUG-5e1a7bf6): a circle whose parts are taken by chance bears its count alone, each at one of the parts;
    /// each burst may be turned by a chance of its own, and each particle thrown a little either way along the circle.
    #[test]
    fn a_circles_parts_by_chance_bear_the_count_at_spots_by_chance() {
        let at = |more: &str| -> Vec<f32> {
            let m = lone(&format!(r#"{{"count":3,"every":8,"duration":30,"life":16,"size":[1,1,1],"shape":"circle","radius":[100,100,100],"parts":3,"parts_pick":"chance"{more}}}"#));
            let centre = anchor(0, 2).pos;
            m.sprites(9., anchor).iter().map(|s| (s.pos[0] - centre[0]).atan2(s.pos[2] - centre[2]).to_degrees().rem_euclid(360.)).collect()
        };
        // the way from `a` to the nearest whole third of the circle past `from`, degrees
        let off = |a: f32, from: f32| { let d = (a - from).rem_euclid(120.); d.min(120. - d) };
        let still = at("");
        assert_eq!(still.len(), 6, "two bursts of three, not of nine: {still:?}");
        assert!(still.iter().all(|a| off(*a, still[0]) < 0.1), "each on one of three spots: {still:?}");
        let turned = at(r#","parts_start":"chance""#);
        assert!(turned[..3].iter().all(|a| off(*a, turned[0]) < 0.1) && turned[3..].iter().all(|a| off(*a, turned[3]) < 0.1), "one burst turns as one: {turned:?}");
        assert!(off(turned[0], turned[3]) > 0.5, "and each burst by its own chance: {turned:?}");
        let thrown = at(r#","parts_scatter":0.7854"#);
        assert!(thrown.iter().all(|a| off(*a, still[0]) <= 45.1), "within 45 degrees of a part: {thrown:?}");
        assert!(thrown.iter().any(|a| off(*a, still[0]) > 1.), "not all on one: {thrown:?}");
    }

    /// Parts taken in turn: each born takes the next, across the bursts.
    #[test]
    fn a_circles_parts_in_turn_are_taken_by_each_born_after_the_last() {
        let turns = |fields: &str| -> Vec<f32> {
            let m = lone(&format!(r#"{{"every":8,"duration":30,"life":40,"size":[1,1,1],"shape":"circle","radius":[100,100,100],"parts":3{fields}}}"#));
            let centre = anchor(0, 2).pos;
            m.sprites(17., anchor).iter().map(|s| (s.pos[0] - centre[0]).atan2(s.pos[2] - centre[2]).to_degrees().rem_euclid(360.)).collect()
        };
        let next = turns(r#","count":1,"parts_pick":"next""#);
        let step = |a: f32, b: f32| (b - a).rem_euclid(360.);
        assert_eq!(next.len(), 3, "{next:?}");
        assert!((step(next[0], next[1]) - 120.).abs() < 0.1 && (step(next[1], next[2]) - 120.).abs() < 0.1, "{next:?}");
        let all = turns(r#","count":9"#);
        assert_eq!(all.len(), 27);
        // (none said: by its place in its burst, as before; which spot a burst starts at goes with the birth numbers)
        for burst in all.chunks(9) {
            assert!(burst.iter().enumerate().all(|(i, a)| { let off = (step(burst[0], *a) - 120. * (i % 3) as f32).rem_euclid(360.); off.min(360. - off) < 0.1 }), "three at each, round by thirds: {burst:?}");
        }
    }

    /// The stat rise's rings stand in equal parts, each born one the next one up.
    #[test]
    fn a_line_in_equal_parts_bears_each_particle_at_the_next_part() {
        let heights = |parts: u32| -> Vec<f32> {
            let emitter = format!(r#"{{"count":2,"every":6,"duration":30,"life":60,"size":[1,1,1],"shape":"line_z","line":[130,-1],"line_parts":{parts},"tilt":[-1.5708,0,0]}}"#);
            let node = anchor(0, 2).pos[1];
            let born = lone(&emitter).sprites(31., anchor);
            let upright = anchor(0, 2).pos;
            assert!(born.iter().all(|s| (s.pos[0] - upright[0]).abs() < 1e-3 && (s.pos[2] - upright[2]).abs() < 1e-3), "off the node's upright");
            let mut up: Vec<f32> = born.iter().map(|s| s.pos[1] - node).collect();
            up.sort_by(f32::total_cmp);
            up
        };
        let up = heights(15);
        assert_eq!(up.len(), 10);
        for (k, y) in up.iter().enumerate() {
            assert!((y - k as f32 * 1.3 / 14.).abs() < 1e-3, "{k}: {up:?}");
        }
        // Four parts: the fifth born stands at the first's height, and so on round.
        let up = heights(4);
        assert_eq!(up.iter().filter(|y| y.abs() < 1e-3).count(), 3, "{up:?}");
        assert_eq!(born_number(2 * 1009 + 1, 2), 5);
        assert_eq!(born_number(70_003, 2), 3);
    }

    /// SOLAR BEAM's sparks (BUG-5e1a7bf7, D-2342): one born at every part stands there; a line of one part has its one at the
    /// middle; a part may be taken by chance, and a share of the line's particles is then not born.
    #[test]
    fn a_line_s_particles_stand_at_its_parts_in_turn_by_chance_or_at_the_middle() {
        let heights = |line: &str| -> Vec<f32> {
            let emitter = format!(r#"{{"every":100,"duration":1,"life":60,"size":[1,1,1],"shape":"line_z","line":[130,-1],"tilt":[-1.5708,0,0],{line}}}"#);
            let node = anchor(0, 2).pos[1];
            let mut up: Vec<f32> = lone(&emitter).sprites(31., anchor).iter().map(|s| s.pos[1] - node).collect();
            up.sort_by(f32::total_cmp);
            up
        };
        let every = heights(r#""count":15,"line_parts":15"#);
        assert_eq!(every.len(), 15);
        assert!(every.iter().enumerate().all(|(k, y)| (y - k as f32 * 1.3 / 14.).abs() < 1e-3), "{every:?}");
        let one = heights(r#""count":1,"line_parts":1"#);
        assert!(one.len() == 1 && (one[0] - 0.65).abs() < 1e-3, "{one:?}");
        let chance = heights(r#""count":100,"line_parts":5,"parts_pick":"chance""#);
        assert!(chance.iter().all(|y| (0..5).any(|k| (y - k as f32 * 1.3 / 4.).abs() < 1e-3)), "{chance:?}");
        assert!((0..5).all(|k| chance.iter().any(|y| (y - k as f32 * 1.3 / 4.).abs() < 1e-3)), "{chance:?}");
        let less = heights(r#""count":100,"line_parts":100,"line_less":0.5"#).len();
        assert!((30..=70).contains(&less), "{less}");
    }

    /// The stat fall's ring as the maker writes it: its emitter turned over, each part born under the last.
    #[test]
    fn a_line_whose_emitter_is_turned_over_bears_each_part_under_the_last() {
        let emitter = r#"{"count":2,"every":6,"duration":30,"life":60,"size":[1,1,1],"shape":"line_z","line":[100,-1],"line_parts":10,"tilt":[1.5708,3.1416,0]}"#;
        let node = anchor(0, 2).pos[1];
        let born = lone(emitter).sprites(31., anchor);
        let mut down: Vec<f32> = born.iter().map(|s| node - s.pos[1]).collect();
        down.sort_by(f32::total_cmp);
        assert_eq!(down.len(), 10);
        for (k, y) in down.iter().enumerate() {
            assert!((y - k as f32 / 9.).abs() < 1e-3, "{k}: {down:?}");
        }
    }

    /// HARDEN's stars are 1.84 times as large at birth and shrink at once: the first picture of one, up to a whole step of the
    /// game's after it was born, shows it as it was born.
    #[test]
    fn a_particles_first_picture_shows_it_as_it_was_born() {
        let made = lone(r#"{"count":1,"life":20,"size":[10,10,10],"grow":[[0,2,2,2],[0.25,1,1,1]]}"#);
        let wide = |frame: f32| made.sprites(frame, anchor)[0].size[0];
        assert_eq!(wide(0.9), wide(0.));
        assert!(wide(1.) < wide(0.), "{} {}", wide(1.), wide(0.));
    }

    #[test]
    fn a_brilliant_diamond_scatter_spreads_each_axis_by_its_own_number() {
        let over = born_over(r#"{"count":40,"life":50,"size":[5,5,5],"shape":"point","scatter":[5,0,50]}"#);
        assert!(over[0] > 0.05 && over[0] <= 0.10 && over[1] < 0.001 && over[2] > 0.5 && over[2] <= 1.0, "{over:?}"); // metres
    }

    #[test]
    fn a_brilliant_diamond_scatter_turns_with_its_shape() {
        let over = born_over(r#"{"count":40,"life":50,"size":[5,5,5],"shape":"point","scatter":[0,0,50],"tilt":[-1.5708,0,0]}"#);
        assert!(over[1] > 0.5 && over[2] < 0.01, "{over:?}"); // metres
    }

    #[test]
    fn rapid_spins_upper_bands_are_born_at_one_point() {
        let at: Vec<[f32; 3]> = lone(r#"{"count":40,"life":50,"size":[5,5,5],"shape":"sphere","radius":[0.0001,0.0001,0.0001],"scatter":[5,5,5],"path":[[0,0,22.7,0]]}"#)
            .sprites(0., anchor)
            .iter()
            .map(|s| s.pos)
            .collect();
        let under = anchor(0, 0).pos;
        for p in &at {
            let off = [p[0] - under[0], p[1] - under[1] - 0.227, p[2] - under[2]];
            assert!(off.iter().map(|v| v * v).sum::<f32>().sqrt() < 0.09, "{off:?}");
        }
    }

    #[test]
    fn lets_gos_position_random_plays_as_it_did() {
        let over = born_over(r#"{"count":40,"life":50,"size":[5,5,5],"shape":"point","position_random":300}"#);
        assert!(over.iter().all(|&v| v > 2. && v <= 3.), "{over:?}"); // metres
    }

    /// Forty particles' places `at` frames on, from the emitter's own middle.
    fn from_the_middle(emitter: &str, at: f32) -> Vec<[f32; 3]> {
        let under = anchor(0, 0).pos;
        lone(emitter).sprites(at, anchor).iter().map(|s| std::array::from_fn(|a| s.pos[a] - under[a])).collect()
    }

    fn long(v: &[f32; 3]) -> f32 {
        v.iter().map(|c| c * c).sum::<f32>().sqrt()
    }

    #[test]
    fn a_filled_sphere_bears_from_all_of_it_and_a_bare_one_from_its_skin() {
        let ball = from_the_middle(r#"{"count":40,"life":50,"size":[5,5,5],"shape":"ball","radius":[100,100,100]}"#, 0.);
        assert!(ball.iter().any(|p| long(p) < 0.5), "{ball:?}"); // metres
        let skin = from_the_middle(r#"{"count":40,"life":50,"size":[5,5,5],"shape":"sphere","radius":[100,100,100]}"#, 0.);
        assert!(skin.iter().all(|p| (long(p) - 1.).abs() < 0.01), "{skin:?}");
        let shell = from_the_middle(r#"{"count":40,"life":50,"size":[5,5,5],"shape":"sphere","hollow":0.75,"radius":[100,100,100]}"#, 0.);
        assert!(shell.iter().all(|p| long(p) > 0.74 && long(p) < 1.01) && shell.iter().any(|p| long(p) < 0.95), "{shell:?}");
        let ring = from_the_middle(r#"{"count":40,"life":50,"size":[5,5,5],"shape":"disc","hollow":0.75,"radius":[100,100,100]}"#, 0.);
        assert!(ring.iter().all(|p| long(p) > 0.74 && long(p) < 1.01), "{ring:?}");
    }

    #[test]
    fn an_edges_particles_go_up_and_a_boxs_ahead() {
        let edge = r#"{"count":40,"life":50,"size":[5,5,5],"shape":"line_y","radius":[100,0,0],"speed":10}"#;
        let ahead = r#"{"count":40,"life":50,"size":[5,5,5],"shape":"block_z","radius":[100,0,0],"speed":10}"#;
        for (emitter, axis) in [(edge, 1), (ahead, 2)] {
            let (born, later) = (from_the_middle(emitter, 0.), from_the_middle(emitter, 10.));
            for (a, b) in born.iter().zip(&later) {
                let way: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
                assert!(long(&way) > 0.5 && (way[axis].abs() - long(&way)).abs() < 0.01, "{way:?}");
            }
        }
    }

    #[test]
    fn a_way_taken_straight_out_leaves_through_the_birth_place() {
        let cone = r#"{"count":40,"life":50,"size":[5,5,5],"shape":"cone","angle":0.0,"radius":[10,10,10],"speed":10,"way_out":1,"path":[[0,100,0,0]]}"#;
        for (a, b) in from_the_middle(cone, 0.).iter().zip(&from_the_middle(cone, 10.)) {
            let way: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
            let along: f32 = (0..3).map(|i| way[i] * a[i]).sum::<f32>() / (long(&way) * long(a));
            assert!(long(&way) > 0.5 && along > 0.999, "{a:?} {way:?}");
        }
    }

    #[test]
    fn a_way_of_its_own_parts_each_particle_from_the_rest() {
        let cone = r#"{"count":40,"life":50,"size":[5,5,5],"shape":"cone","angle":0.0,"radius":[1,1,1],"speed":10,"way_random":1}"#;
        let later = from_the_middle(cone, 10.);
        assert!(later.iter().any(|p| p[0] > 0.3) && later.iter().any(|p| p[0] < -0.3) && later.iter().any(|p| p[2] < -0.3), "{later:?}");
    }

    #[test]
    fn brilliant_diamonds_line_lies_along_x_as_before() {
        let over = born_over(r#"{"count":40,"life":50,"size":[5,5,5],"shape":"line","radius":[180,0,0]}"#);
        assert!(over[0] > 3. && over[1] < 0.01 && over[2] < 0.01, "{over:?}"); // metres
    }

    #[test]
    fn a_particle_keeps_a_share_of_its_speed_and_falls_as_its_emitter_says() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":200,"steps":[{"at":0,"to":100,"do":"particle","handle":1,"file":"made.ptcl"}]},
              "files":{"made.ptcl":[
                  {"count":1,"life":100,"size":[50,50,50],"push":10,"direction":[0,0,1],"drag":0.5},
                  {"count":1,"life":100,"size":[50,50,50],"fall":[0,-2,0]},
                  {"count":1,"life":100,"size":[50,50,50],"fall":[0,-2,0],"drag":0.5}]}}"#,
        )
        .expect("the made-up move reads");
        let near = |got: f32, want: f32| assert!((got - want).abs() < 1e-4, "{got} {want}");
        // The user faces towards -z: 10 + 5 units forward after two frames.
        near(m.sprites(2., anchor)[0].pos[2], 1. - 0.15);
        // Nothing, then 2, then 4 units a frame down.
        near(m.sprites(3., anchor)[1].pos[1], 1. - 0.06);
        near(m.sprites(2., anchor)[2].pos[1], 1. - 0.02);
    }

    #[test]
    fn particles_are_born_on_their_emitters_shape_and_fly_out_of_it() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":200,"steps":[{"at":0,"to":100,"do":"particle","handle":1,"file":"made.ptcl"}]},
              "files":{"made.ptcl":[
                  {"count":16,"life":100,"size":[50,50,50],"shape":"circle","radius":[10,10,10],"speed":5},
                  {"count":16,"life":100,"size":[50,50,50],"shape":"cylinder","radius":[10,50,10],"speed":5},
                  {"count":16,"life":100,"size":[50,50,50],"shape":"point","radius":[10,10,10]},
                  {"count":16,"life":100,"size":[50,50,50],"shape":"disc","radius":[10,10,10]},
                  {"count":16,"life":100,"size":[50,50,50],"shape":"circle","radius":[10,10,10],"arc":1.0}]}}"#,
        )
        .expect("the made-up move reads");
        let from = anchor(0, 0);
        let of = |frame: f32, n: usize| -> Vec<[f32; 3]> {
            m.sprites(frame, anchor).iter().filter(|s| s.emitter == n).map(|s| std::array::from_fn(|a| s.pos[a] - from.pos[a])).collect()
        };
        let out = |p: &[f32; 3]| p[0].hypot(p[2]);
        assert!(of(2., 0).iter().all(|p| p[1].abs() < 1e-4 && (out(p) - 0.2).abs() < 1e-4), "{:?}", of(2., 0));
        assert!(of(2., 1).iter().all(|p| p[1].abs() <= 0.5 && (out(p) - 0.2).abs() < 1e-4) && of(2., 1).iter().any(|p| p[1].abs() > 0.1));
        assert!(of(0., 2).iter().all(|p| out(p) < 1e-4 && p[1].abs() < 1e-4));
        assert!(of(0., 3).iter().all(|p| p[1].abs() < 1e-4 && out(p) <= 0.1001) && of(0., 3).iter().any(|p| out(p) < 0.08));
        // An arc of one radian from straight ahead (the user's ahead is -z), towards its -x.
        assert!(of(0., 4).iter().all(|p| p[2] < -0.05 && p[0] <= 1e-4), "{:?}", of(0., 4));
    }

    /// A move whose one particle file holds `emitter`, started on the user at frame 0.
    /// `converge`: each frame a particle covers that share of its way to its emitter's middle (PSYCHIC's ball_fly flies in).
    /// SUPERPOWER's chips swell and shrink (BUG-5e1a7bf6): the word's three waves, on size, on alpha, and each particle on its own beat.
    #[test]
    fn a_size_flicker_swells_and_shrinks_each_particle() {
        let of = |more: &str, wave: &str| lone(&format!(r#"{{"count":1,"life":30,"size":[10,10,10],"flicker":{{"depth":0.8,"cycle":6,"chance":0,"start":0,"wave":"{wave}"{more}}}}}"#));
        let whole = lone(r#"{"count":1,"life":30,"size":[10,10,10]}"#).sprites(0., anchor)[0].size[0];
        let size = |m: &Made, frame: f32| m.sprites(frame, anchor)[0].size[0] / whole * 10.;
        let near = |m: &Made, frame: f32, want: f32| assert!((size(m, frame) - want).abs() < 0.01, "{} at {frame} for {want}", size(m, frame));
        let cosine = of(r#","size":true"#, "cosine");
        for (frame, want) in [(0., 2.), (1.5, 6.), (3., 10.), (6., 2.)] {
            near(&cosine, frame, want);
        }
        let saw = of(r#","size":true"#, "saw");
        near(&saw, 0., 10.);
        near(&saw, 3., 6.);
        let square = of(r#","size":true"#, "square");
        near(&square, 1., 2.);
        near(&square, 4., 10.);
        let (plain, faint) = (of("", "cosine"), of(r#","alpha":true"#, "cosine"));
        near(&faint, 0., 10.);
        assert!((faint.sprites(0., anchor)[0].rgba[3] / plain.sprites(0., anchor)[0].rgba[3] - 0.2).abs() < 0.01);
        let two = lone(r#"{"count":2,"life":30,"size":[10,10,10],"flicker":{"depth":0.8,"cycle":6,"chance":1,"start":0,"wave":"cosine","size":true}}"#).sprites(1., anchor);
        assert!((two[0].size[0] - two[1].size[0]).abs() > 1e-4, "each on its own beat");
    }

    #[test]
    fn a_converging_particle_is_drawn_to_its_emitters_middle() {
        let m = lone(r#"{"count":1,"life":50,"size":[5,5,5],"shape":"ball","radius":[100,100,100],"converge":0.1}"#);
        let centre = anchor(0, 2).pos;
        let far = |frame: f32| {
            let pos = m.sprites(frame, anchor)[0].pos;
            (0..3).map(|a| (pos[a] - centre[a]).powi(2)).sum::<f32>().sqrt()
        };
        assert!(far(0.) > 0.1, "born out from the middle: {}", far(0.));
        assert!((far(10.) / far(0.) - 0.9f32.powi(10)).abs() < 1e-3, "{} {}", far(10.), far(0.));
    }

    /// TOXIC's drops (BUG-ad706e76): a field magnet brings particles born high above its point down to it, where without it they hang.
    #[test]
    fn a_magnet_draws_a_particle_down_to_its_point() {
        let far = |emitter: &str, frame: f32| {
            let m = lone(emitter);
            let (centre, pos) = (anchor(0, 2).pos, m.sprites(frame, anchor)[0].pos);
            (0..3).map(|a| (pos[a] - centre[a]).powi(2)).sum::<f32>().sqrt()
        };
        let still = r#"{"count":1,"life":80,"size":[5,5,5],"shape":"ball","radius":[100,100,100],"drag":0.98,"magnet":[0.0035,0,0,0,1,1,1]}"#;
        assert!(far(still, 27.) < far(still, 0.) * 0.2, "{} {}", far(still, 27.), far(still, 0.));
        let loose = r#"{"count":1,"life":80,"size":[5,5,5],"shape":"ball","radius":[100,100,100],"drag":0.98}"#;
        assert!((far(loose, 27.) - far(loose, 0.)).abs() < 1e-3, "without it nothing moves them");
    }

    #[test]
    fn a_moves_model_animations_are_asked_for_as_the_battle_opens() {
        let made = |animated: &str| Made::parse(&format!(r#"{{"format":1,"move":{{"rate":60,"end":100,"steps":[{{"at":0,"to":90,"do":"model","handle":1,"file":"a.gfbmdl"}},{{"at":30,"do":"model_state","handle":1,"state":"swing"}},{{"at":50,"do":"model_state","handle":1,"state":"a"}}]}},"files":{{}},"models":{{"a.gfbmdl":"models/a.glb"}},{animated}"states":{{"a.gfbmdl":["a","swing"]}}}}"#)).expect("a made-up move");
        assert_eq!(made(r#""animated":["models/a.glb"],"#).motions_drawn(), [("models/a.glb", 0), ("models/a.glb", 1)]);
        assert!(made("").motions_drawn().is_empty(), "a model with no animation of its own asks for none");
    }

    /// BUG-5e1a7bf6 (SUPERPOWER's lightning): a second sheet showed the first's cell; it plays by its own words and its own chance.
    #[test]
    fn a_worn_sheet_plays_by_its_own_words() {
        let sheet = |file: &str, more: &str| format!(r#""file":"{file}","across":8,"down":1,"frames":8{more}"#);
        let loops = r#","play":"loop","every":4,"first_random":[0,1]"#;
        let of = |second: &str, frame: f32| lone(&format!(r#"{{"count":64,"life":32,"size":[1,1,1],"picture":{{{},"second":{{{}}}}}}}"#, sheet("p", loops), sheet("q", second))).sprites(frame, anchor);
        let (early, late) = (of(loops, 2.), of(loops, 6.));
        assert_eq!(early.len(), 64);
        assert!(early.iter().filter(|s| s.worn_cell != s.cell).count() > 32);
        assert!(early.iter().zip(&late).all(|(a, b)| b.worn_cell == (a.worn_cell + 1) % 8));
        assert!(of(r#","play":"held","first":5"#, 2.).iter().all(|s| s.worn_cell == 5));
    }

    #[test]
    fn a_worn_sheets_cell_goes_by_its_own_keys_or_the_firsts() {
        let of = |keys: &str| {
            let m = lone(&format!(r#"{{"count":1,"life":40,"size":[5,5,5],"picture":{{"file":"p","across":1,"down":8,"frames":8,"second":{{"file":"q","across":1,"down":8,"frames":6{keys}}}}}}}"#));
            m.sprites(20., anchor)[0].clone()
        };
        let own = of(r#","frames_at":[[0,0.3125],[0.4999,0.3125],[0.5,0.6875],[1,0.6875]]"#);
        assert_eq!((own.cell, own.worn_cell), (4, 5));
        assert_eq!(of("").worn_cell, 4);
    }

    /// BUG-5e1a7c42 (the flying fist of FIRE PUNCH and ICE PUNCH an empty outline): a sheet that plays no table shows the cell
    /// its file says, one held or one by chance among the first so many, never any of them.
    #[test]
    fn a_sheet_that_plays_no_table_shows_the_cell_its_file_says() {
        let cells = |more: &str| -> std::collections::BTreeSet<u32> {
            let m = lone(&format!(r#"{{"count":60,"life":40,"size":[5,5,5],"picture":{{"file":"p","across":4,"down":1,"frames":1{more}}}}}"#));
            m.sprites(5., anchor).iter().map(|s| s.cell).collect()
        };
        assert_eq!(Vec::from_iter(cells(r#","play":"held","first":0"#)), [0]);
        assert_eq!(Vec::from_iter(cells(r#","play":"random","among":2"#)), [0, 1]);
        assert_eq!(Vec::from_iter(cells(r#","play":"random","among":4"#)), [0, 1, 2, 3]);
    }

    /// PatternAnimType 2 and 3: the table's entries each `every` frames, then the last held or from the first again.
    #[test]
    fn a_looping_sheet_runs_its_table_by_the_files_frames_a_cell() {
        let cell = |play: &str, frame: f32| {
            let m = lone(&format!(r#"{{"count":1,"life":40,"size":[5,5,5],"picture":{{"file":"p","across":4,"down":1,"frames":4,"play":"{play}","every":2}}}}"#));
            m.sprites(frame, anchor)[0].cell
        };
        assert_eq!([1., 3., 9., 20.].map(|f| cell("clamp", f)), [0, 1, 3, 3]);
        assert_eq!([1., 3., 9., 20.].map(|f| cell("loop", f)), [0, 1, 0, 2]);
    }

    #[test]
    fn a_third_picture_that_is_a_sheet_lies_in_the_cell_of_its_life() {
        let of = |frame: f32| {
            let m = lone(r#"{"count":1,"life":40,"size":[5,5,5],"picture":{"file":"p","across":1,"down":1,"frames":1,"second":{"file":"q","across":1,"down":1,"frames":1},"third":{"file":"r","across":1,"down":8,"frames":8,"join":"add"}}}"#);
            m.sprites(frame, anchor)[0].apart.expect("the third's own place").0
        };
        assert_eq!((of(0.), of(20.), of(39.)), ([1., 0.125, 0., 0.], [1., 0.125, 0., 0.5], [1., 0.125, 0., 0.875]));
    }

    #[test]
    fn a_shifting_cards_third_picture_lies_by_its_mask_and_the_first_two_as_they_did() {
        let m = lone(r#"{"count":1,"life":50,"size":[5,5,5],"slide":[[2,2,0,0],[1,1,0,0]],"shift":[0.1,0.1],"mask":{"times":[2,2]},"picture":{"file":"p","across":1,"down":1,"frames":1,"second":{"file":"q","across":1,"down":1,"frames":1},"third":{"file":"r","across":1,"down":1,"frames":1,"join":"add"}}}"#);
        let born = &m.sprites(1., anchor)[0];
        assert_eq!(born.lie.expect("laid")[0], [2., 2., 0., 0.]);
        let (third, turns) = born.apart.expect("the mask");
        assert_eq!((third, turns), ([2., 2., -0.5, -0.5], [0.; 3]));
    }

    #[test]
    fn an_emitter_says_where_each_of_its_two_pictures_lies() {
        let m = lone(r#"{"count":1,"life":50,"size":[5,5,5],"places":[{"slide":[0,-0.036],"chance":[1,1]},{"times":[2,1]}]}"#);
        let of = &m.files["f"][0].places;
        assert_eq!((of[0].times, of[0].slide, of[0].chance, of[1].times, of[1].at), ([1., 1.], [0., -0.036], [1., 1.], [2., 1.], [0., 0.]));
    }

    #[test]
    fn a_picture_is_laid_about_the_cards_middle_and_its_place_and_slide_are_taken_away() {
        let one = Place { times: [2., 2.], slide: [0.1, 0.1], at: [0.25, 0.25], chance: [0.; 2], ..Default::default() };
        let [first, second, _] = placed(&[one], 3., 0.5, [3.; 6]).0;
        let at = -0.5 - 0.55;
        assert!(first.iter().zip([2., 2., at, at]).all(|(a, b)| (a - b).abs() < 1e-5), "{first:?}");
        assert_eq!(second, [1., 1., 0., 0.], "a picture with no place lies once");
        // Mirrored and repeated ones come round; a clamped one runs out.
        assert!((placed(&[one], 3., 0.5, [1.; 6]).0[0][2] - (at + 2.)).abs() < 1e-5);
    }

    #[test]
    fn a_picture_turns_and_its_times_change_with_age() {
        let one = Place { turn: [0.1, std::f32::consts::FRAC_PI_2, 0.], times_step: [0.5, 0.], ..Default::default() };
        let (lie, turn) = placed(&[Place::default(), Place::default(), one], 2., 0.5, [3.; 6]);
        assert!((turn[2] - (std::f32::consts::FRAC_PI_2 + 0.2)).abs() < 1e-5 && turn[0] == 0., "{turn:?}");
        assert!((lie[2][0] - 2.).abs() < 1e-5 && (lie[2][2] + 0.5).abs() < 1e-5, "{:?}", lie[2]);
        assert_eq!(lie[0], [1., 1., 0., 0.]);
    }

    #[test]
    fn each_particle_has_its_own_chance_place_and_keeps_it() {
        let m = lone(r#"{"count":2,"life":50,"size":[5,5,5],"places":[{"chance":[1,1]},{}],"picture":{"file":"p","across":1,"down":1,"frames":1,"wrap":[["clamp","clamp"],["clamp","clamp"]]}}"#);
        let at = |frame: f32| m.sprites(frame, anchor).iter().map(|s| s.lie.expect("laid")[0][2]).collect::<Vec<_>>();
        let (born, later) = (at(1.), at(20.));
        assert_eq!(born.len(), 2);
        assert_ne!(born[0], born[1]);
        assert!(born.iter().all(|a| a.abs() <= 1.), "{born:?}");
        assert_eq!(born, later);
    }

    /// Brilliant Diamond's scroll is a life's: the same step goes a sixtieth as far a frame in a life of sixty frames.
    #[test]
    fn a_place_by_life_slides_by_the_share_of_its_life() {
        let down = |by_life: bool| {
            let m = lone(&format!(r#"{{"count":1,"life":60,"size":[5,5,5],"places":[{{"slide":[0,3]}}],"places_by_life":{by_life},"picture":{{"file":"p","across":1,"down":1,"frames":1,"wrap":[["clamp","clamp"],["clamp","clamp"]]}}}}"#));
            m.sprites(20., anchor)[0].lie.expect("laid")[0][3]
        };
        assert!(down(true) < 0. && (down(false) / down(true) - 60.).abs() < 0.01, "{} {}", down(false), down(true));
    }

    /// RAPID SPIN's streaks (BUG-5e1a7bea): a strip two and a half pictures long in its life runs off its end, a whole picture by two
    /// fifths of the life.
    #[test]
    fn a_strip_s_picture_runs_off_its_end_over_its_life() {
        let one = Place { times: [1.5, 1.], at: [0.77, 0.], slide: [-2.5, 0.], ..Default::default() };
        let from = |t: f32| placed(&[one], t, 0.5, [2.; 6]).0[0][2];
        let (born, later) = (from(0.), from(0.4));
        assert!((later - born - 1.).abs() < 1e-5 && (0. ..2.).contains(&born) && (0. ..2.).contains(&later), "{born} {later}");
    }

    /// A guard: a Brilliant Diamond mesh is pushed and laid as a card is (no check of the mesh stands in the way).
    #[test]
    fn a_mesh_with_places_and_a_shift_lies_by_them() {
        let m = lone(r#"{"count":1,"life":60,"size":[1,1,1],"mesh":{"pos":[[0,0,0],[100,0,0],[0,100,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]},"shift":[0.2,0.1],"places":[{"slide":[0,3]},{},{"at":[0,0.5]}],"places_by_life":true,"picture":{"file":"p","across":1,"down":1,"frames":1,"second":{"file":"m","across":1,"down":1,"frames":1},"third":{"file":"t","across":1,"down":1,"frames":1}}}"#);
        let sprite = m.sprites(20., anchor).remove(0);
        assert!(sprite.lie.is_some() && sprite.apart.is_some(), "laid");
    }

    /// CRUNCH's upper teeth: one picture twice across, its place half a picture on, mirrored: ten teeth, not five.
    #[test]
    fn a_one_picture_card_lies_as_its_set_says() {
        let m = lone(r#"{"count":1,"life":50,"size":[5,5,5],"places":[{"at":[0.5,0],"times":[2,1]}],"picture":{"file":"p","across":1,"down":1,"frames":1,"wrap":[["mirror","mirror"]]}}"#);
        let lie = m.sprites(1., anchor)[0].lie.expect("laid")[0];
        assert_eq!(lie[0], 2.);
        // The picture read across the card, mirrored: the same value the same distance either side of the middle.
        let read = |u: f32| 1. - ((u * lie[0] + lie[2]).rem_euclid(2.) - 1.).abs();
        assert_eq!((read(0.), read(0.5), read(1.)), (1., 0., 1.));
        assert!((read(0.15) - 0.7).abs() < 0.001 && (read(0.85) - 0.7).abs() < 0.001);
    }

    /// Let's Go's word at 0x978 (`spread`, degrees): the speed along the direction is thrown about it, inside a cap.
    #[test]
    fn a_speed_with_a_spread_is_thrown_inside_its_cap() {
        let ways = |more: &str| {
            let at = |push: &str| lone(&format!(r#"{{"count":40,"life":50,"size":[5,5,5],{push}{more}}}"#)).sprites(10., anchor);
            let from = at(r#""push":0,"direction":[0,0,1]"#)[0].pos;
            let gone = |push: &str| -> Vec<[f32; 3]> { at(push).iter().map(|s| std::array::from_fn(|i| s.pos[i] - from[i])).collect() };
            let long = |v: &[f32; 3]| v.iter().map(|a| a * a).sum::<f32>().sqrt();
            // The axis is the way with no spread: with one, every particle of a set is thrown, the first one too.
            let axis = lone(&format!(r#"{{"count":40,"life":50,"size":[5,5,5],"push":0.5,"direction":[0,0,1]}}"#)).sprites(10., anchor)[0].pos;
            let ahead: [f32; 3] = std::array::from_fn(|i| axis[i] - from[i]);
            let ahead = (ahead.map(|a| a / long(&ahead)), long(&ahead));
            (gone(r#""push":0.5,"direction":[0,0,0.001]"#), ahead, long)
        };
        let angle = |v: &[f32; 3], to: &[f32; 3]| {
            let long = v.iter().map(|a| a * a).sum::<f32>().sqrt();
            ((v[0] * to[0] + v[1] * to[1] + v[2] * to[2]) / long).clamp(-1., 1.).acos().to_degrees()
        };
        let (thrown, (ahead, whole), long) = ways(r#","spread":70"#);
        assert_eq!(thrown.len(), 40);
        for (i, v) in thrown.iter().enumerate() {
            assert!((long(v) - whole).abs() < whole * 0.01, "`push` whole, whatever the direction's own length: {} of {whole}", long(v));
            assert!(angle(v, &ahead) < 78., "{}", angle(v, &ahead));
            assert!(thrown[..i].iter().all(|w| (0..3).any(|a| (v[a] - w[a]).abs() > whole * 1e-3)), "none is another's: {v:?}");
        }
        assert!(thrown.iter().filter(|v| angle(v, &ahead) > 20.).count() >= 32);
        let mean: [f32; 3] = std::array::from_fn(|a| thrown.iter().map(|v| v[a]).sum::<f32>() / 40.);
        assert!(angle(&mean, &ahead) < 20., "{}", angle(&mean, &ahead));
        let (all, (ahead, _), _) = ways(r#","spread":180"#);
        assert!(all.iter().any(|v| angle(v, &ahead) > 90.) && all.iter().any(|v| angle(v, &ahead) < 90.));
        let (none, (ahead, whole), long) = ways("");
        assert!(none.iter().all(|v| angle(v, &ahead) < 0.1 && long(v) < whole * 0.01), "no word, as before");
    }

    fn lone(emitter: &str) -> Made {
        Made::parse(&format!(
            r#"{{"format":1,"move":{{"rate":30,"end":100,"steps":[{{"at":0,"to":50,"do":"particle","handle":1,"file":"f"}},
              {{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}}]}},"files":{{"f":[{emitter}]}}}}"#
        ))
        .expect("the made-up move reads")
    }

    #[test]
    fn a_twice_drawn_picture_is_laid_about_its_first_copys_middle() {
        // The faint's smoke: a quarter drawn twice each way, a tenth of it across the card. The game reads 0.225 to 0.325 of
        // the doubled picture (the soft rim of its disc); about the doubled picture's middle it was the solid 0.45 to 0.55.
        let place = |copies: &str| serde_json::from_str::<Place>(&format!(r#"{{"times":[0.1,0.1]{copies}}}"#)).expect("a place");
        let read = |p: Place| {
            let [[times, _, from, _], ..] = placed(&[p], 0., 0., [1.; 6]).0;
            [from.rem_euclid(1.), from.rem_euclid(1.) + times]
        };
        let [a, b] = read(place(r#","copies":[2,2]"#));
        assert!((a - 0.225).abs() < 1e-4 && (b - 0.325).abs() < 1e-4, "{a} {b}");
        let [a, b] = read(place(""));
        assert!((a - 0.45).abs() < 1e-4 && (b - 0.55).abs() < 1e-4, "once, about the middle: {a} {b}");
    }

    #[test]
    fn hardens_ground_turns_as_violet_as_in_lets_go() {
        // Read in a film of the game: the arena's floor, grey 79, stands at (79, 71, 104) as the screen colour goes from black at a
        // half to violet at nothing. The file's numbers taken for screen values leave it (69, 68, 84).
        let text = r#"{"format":1,"move":{"rate":60,"end":130,"game":"lgpe","steps":[{"at":0,"to":0,"do":"screen_colour_on","visible":1},
            {"at":60,"to":63,"do":"screen_colour","colour":[0,0,0],"alpha":0.5},{"at":64,"to":77,"do":"screen_colour","colour":[0.2,0,0.8],"alpha":0}]},"files":{}}"#;
        let made = Made::parse(text).expect("the made-up move reads");
        let floor = |frame: f32| {
            let t = made.stage(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).tint;
            let light = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
            [0, 1, 2].map(|i| screen_value(light(79. / 255.) * (1. - t[3]) + light(t[i]) * t[3]) * 255.)
        };
        for (frame, game) in [(63., [58., 59., 58.]), (70., [79., 71., 104.])] {
            let ours = floor(frame);
            assert!((0..3).all(|i| (ours[i] - game[i]).abs() < 8.), "frame {frame}: {ours:?}, the game {game:?}");
        }
    }

    #[test]
    fn a_diamond_black_veil_of_a_half_halves_the_screen_value() {
        // The game multiplies screen values: 0.6 under a half black shows 0.30. Ours lays the veil over light, so it asks for more.
        let under = |game: &str| {
            let text = r#"{"format":1,"move":{"rate":30,"end":100,"game":"GAME","steps":[
                {"at":0,"to":0,"do":"screen_colour_on","visible":1},{"at":2,"to":6,"do":"screen_colour","colour":[0,0,0],"alpha":0.5}]},"files":{}}"#;
            let a = Made::parse(&text.replace("GAME", game)).expect("the made-up move reads").stage(10., |_, _| Anchor { pos: [0.; 3], yaw: 0. }).tint[3];
            (0.6f32.powf(2.2) * (1. - a)).powf(1. / 2.2)
        };
        assert!((under("bdsp") - 0.3).abs() < 1e-3, "{}", under("bdsp"));
        assert!((under("lgpe") - 0.438).abs() < 2e-3, "Let's Go draws in light: {}", under("lgpe"));
    }

    #[test]
    fn the_added_fins_alpha_falls_from_core_to_rim() {
        // A picture doubled down the fin and laid 1.2 times about its middle: the core is read near the doubled picture's
        // middle, the rim past its end. (The ramp is made up: brightest in the middle, gone toward the ends.)
        let [first, _] = laid_from(&[[1.2, 1.2, 0., 0.]], &[[-0.1, -0.05]], [2.; 4], 0.);
        let alpha = |t: f32| (1.2 - 3.2 * (t.rem_euclid(1.) - 0.5).abs()).clamp(0., 1.);
        let read = |v: f32| alpha(v * first[1] + first[3]);
        assert!(read(0.5) > 0.8 && read(1.) < 0.1, "{} {}", read(0.5), read(1.));
        // and a particle of an emitter that says so lies from there
        let m = lone(r#"{"count":1,"life":50,"size":[5,5,5],"slide":[[1.2,1.2,0,0]],"slide_at":[[-0.1,-0.05],[0,0]]}"#);
        let lie = m.sprites(1., |_, _| Anchor { pos: [0.; 3], yaw: 0. }).remove(0).lie.expect("a lie");
        assert!((lie[0][2] - 1.9).abs() < 1e-4 && (lie[0][3] - 1.95).abs() < 1e-4, "{lie:?}");
    }

    #[test]
    fn parts_born_together_turn_together() {
        let part = |more: &str| format!(r#"{{"count":3,"life":50,"size":[5,5,5],"turn_random":6.2832{more}}}"#);
        let turns = |more: &str| {
            let m = lone(&format!("{},{}", part(""), part(more)));
            let of = m.sprites(1., |_, _| Anchor { pos: [0.; 3], yaw: 0. });
            [0, 1].map(|n| of.iter().filter(|s| s.emitter == n).map(|s| s.turn).collect::<Vec<f32>>())
        };
        let [first, second] = turns(r#","turns_with":0"#);
        assert_eq!((first.len(), &first), (3, &second));
        let [first, second] = turns("");
        assert_ne!(first, second);
    }

    #[test]
    fn a_row_that_shares_its_sets_chance_numbers_is_born_where_the_first_is() {
        let part = |more: &str| format!(r#"{{"count":3,"life":50,"size":[5,5,5],"shape":"sphere","radius":[30,30,30]{more}}}"#);
        let places = |more: &str| {
            let m = lone(&format!("{},{}", part(""), part(more)));
            let of = m.sprites(1., |_, _| Anchor { pos: [0.; 3], yaw: 0. });
            [0, 1].map(|n| of.iter().filter(|s| s.emitter == n).map(|s| s.pos).collect::<Vec<[f32; 3]>>())
        };
        let [first, second] = places(r#","shares":0"#);
        assert_eq!((first.len(), &first), (3, &second));
        let [first, second] = places("");
        assert_ne!(first, second);
    }

    #[test]
    fn a_fall_the_program_works_out_is_over_the_frames_as_a_whole() {
        // The vertex programs' own sum: g t^2/2, and with drag d: g (t - (d^t - 1) / ln d) / (1 - d).
        for (drag, age, frame_by_frame, whole) in [(0., 10., 45., 50.), (0.5, 4., 4.25, 5.294_92)] {
            let y = |more: &str| {
                let m = lone(&format!(r#"{{"count":1,"life":50,"size":[5,5,5],"fall":[0,-100,0],"drag":{drag}{more}}}"#));
                m.sprites(age, |_, _| Anchor { pos: [0.; 3], yaw: 0. })[0].pos[1]
            };
            let (stepped, smooth) = (y(""), y(r#","fall_whole":true"#));
            assert!((smooth / stepped - whole / frame_by_frame).abs() < 1e-3, "drag {drag}: {stepped} {smooth}");
        }
    }

    #[test]
    fn a_random_turn_at_birth_lies_either_way_of_the_born_angle() {
        // The programs' own words (ew106's kirakira): angle = born + (chance - 0.5) * random.
        let m = lone(r#"{"count":200,"life":50,"size":[5,5,5],"rotation":0.785,"turn_random":0.5}"#);
        let turns: Vec<f32> = m.sprites(1., |_, _| Anchor { pos: [0.; 3], yaw: 0. }).iter().map(|s| s.turn - 0.785).collect();
        let (low, high) = turns.iter().fold((1f32, -1f32), |(l, h), &x| (l.min(x), h.max(x)));
        assert_eq!(turns.len(), 200);
        assert!((-0.2501..-0.15).contains(&low) && (0.15..0.2501).contains(&high), "{low} {high}");
    }

    #[test]
    fn an_arc_starts_where_its_file_says_on_both_sides_of_ahead() {
        // BILL's smoke (sita): a quarter circle about straight ahead, 45 degrees to each side.
        let m = lone(r#"{"count":200,"life":50,"size":[5,5,5],"shape":"circle","radius":[100,100,100],"arc":1.5708,"arc_from":-0.7854,"follows":true}"#);
        let at: Vec<[f32; 3]> = m.sprites(1., |_, _| Anchor { pos: [0.; 3], yaw: 0. }).iter().map(|s| s.pos).collect();
        let share: Vec<f32> = at.iter().map(|p| p[0] / p[0].hypot(p[2])).collect();
        let (low, high) = share.iter().fold((1f32, -1f32), |(l, h), &x| (l.min(x), h.max(x)));
        assert_eq!(at.len(), 200);
        // (200 cards by chance do not reach the two edges themselves: within 45 degrees, and well out to both)
        assert!((-0.7072..-0.64).contains(&low) && (0.64..0.7072).contains(&high), "{low} {high}");
    }

    /// The births of `emitter`'s particles one frame in, the Pokemon at the middle of the world facing ahead (+z).
    fn born_round(emitter: &str, frame: f32) -> Vec<[f32; 3]> {
        lone(emitter).sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).iter().map(|s| s.pos).collect()
    }

    fn spread(at: &[[f32; 3]], axis: usize) -> (f32, f32) {
        at.iter().fold((0f32, 0f32), |(low, high), p| (low.min(p[axis]), high.max(p[axis])))
    }

    /// PSYCHIC's balls: a half turn about straight ahead. Born in a whole ball, half stood inside the foe and up to 3.6 m behind it.
    #[test]
    fn a_ball_with_an_arc_is_born_within_it() {
        let at = born_round(r#"{"count":200,"life":50,"size":[5,5,5],"shape":"ball","radius":[100,100,100],"arc":3.1416,"arc_from":-1.5708,"follows":true}"#, 1.);
        assert_eq!(at.len(), 200);
        assert!(at.iter().all(|p| p[2] >= -0.001), "a card behind: {:?}", spread(&at, 2));
        for axis in [0, 1] {
            let (low, high) = spread(&at, axis);
            assert!(low < -0.3 && high > 0.3, "{axis}: {low} {high}");
        }
        assert!(at.iter().any(|p| p.iter().map(|v| v * v).sum::<f32>().sqrt() < 0.5), "the ball is filled");
    }

    #[test]
    fn a_sphere_with_an_arc_is_born_within_it() {
        let at = born_round(r#"{"count":200,"life":50,"size":[5,5,5],"shape":"sphere","radius":[100,100,100],"arc":3.1416,"arc_from":-1.5708,"follows":true}"#, 1.);
        assert!(at.iter().all(|p| p[2] >= -0.001), "a card behind: {:?}", spread(&at, 2));
        assert!(at.iter().all(|p| (p.iter().map(|v| v * v).sum::<f32>().sqrt() - 1.).abs() < 0.001), "on the skin");
    }

    /// BUG-5e1a7c55, PERISH SONG's notes (onpu01): Brilliant Diamond's sphere 0.9 by 4.5 by 0.9 m, turned a quarter about x, arc
    /// 180. A READING of Unity's sphere: the arc runs about the shape's own z from +x toward +y, ahead of the shape's turn, so the
    /// half kept is y over 0, which the turn lays ahead. Dropped, half the notes were born behind the user.
    #[test]
    fn a_diamond_spheres_arc_runs_about_its_own_z_ahead_of_its_turn() {
        let at = born_round(r#"{"count":36,"life":50,"size":[5,5,5],"shape":"sphere","radius":[90,450,90],"arc":3.1416,"arc_z":true,"tilt":[1.5708,0,0],"hollow":0.85,"follows":true}"#, 1.);
        assert_eq!(at.len(), 36);
        assert!(at.iter().all(|p| p[2] >= -0.001), "a note behind: {:?}", spread(&at, 2));
        assert!(spread(&at, 2).1 > 2. && spread(&at, 2).1 <= 4.501, "{:?}", spread(&at, 2));
        for axis in [0, 1] {
            let (low, high) = spread(&at, axis);
            assert!(low >= -0.901 && low < -0.3 && high <= 0.901 && high > 0.3, "{axis}: {low} {high}");
        }
        // (its other part, onp1, has no turn: the half over its own middle)
        let at = born_round(r#"{"count":100,"life":50,"size":[5,5,5],"shape":"sphere","radius":[200,133,200],"arc":3.1416,"arc_z":true,"follows":true}"#, 1.);
        assert!(at.iter().all(|p| p[1] >= -0.001) && spread(&at, 2).0 < -0.5 && spread(&at, 2).1 > 0.5, "{:?} {:?}", spread(&at, 1), spread(&at, 2));
    }

    #[test]
    fn a_three_quarter_ball_leaves_the_quarter_behind_empty() {
        let at = born_round(r#"{"count":400,"life":50,"size":[5,5,5],"shape":"ball","radius":[100,100,100],"arc":4.7124,"arc_from":-2.3562,"follows":true}"#, 1.);
        assert!(!at.iter().any(|p| p[2] < 0. && p[0].abs() < -p[2] - 0.001), "a card in the quarter behind");
        assert!(at.iter().any(|p| p[2] > p[0].abs()) && at.iter().any(|p| p[0] > p[2].abs()) && at.iter().any(|p| p[0] < -p[2].abs()));
    }

    #[test]
    fn a_half_ball_drawn_to_its_middle_stays_on_its_side() {
        let emitter = r#"{"count":10,"life":32,"size":[5,5,5],"shape":"ball","radius":[180,180,180],"arc":3.1416,"arc_from":-1.5708,"converge":0.0915,"follows":true}"#;
        let far = |at: &[[f32; 3]]| at.iter().map(|p| p.iter().map(|v| v * v).sum::<f32>().sqrt()).sum::<f32>();
        let at = [0., 8., 20.].map(|frame| born_round(emitter, frame));
        assert!(at.iter().all(|a| a.len() == 10 && a.iter().all(|p| p[2] >= -0.001)));
        assert!(far(&at[2]) < far(&at[1]));
    }

    /// A ball with no arc is born where it always was: these are its places for these chances.
    #[test]
    fn a_whole_ball_keeps_every_place() {
        for (r, place) in [([0.5, 0.25, 1., 0.], [0., 0., 1.]), ([0.5, 0.5, 0.125, 0.], [-0.5, 0., 0.]), ([0.75, 0., 1., 0.], [0.866_025, 0.5, 0.])] {
            let at = birth("ball", 0., 0., 0., r).0;
            assert!((0..3).all(|a| (at[a] - place[a]).abs() < 1e-5), "{r:?}: {at:?}");
        }
    }

    /// An arc with no start said (PSYCHIC's lines and twelve more) is not read against anything for a ball: it stays whole.
    #[test]
    fn a_balls_arc_with_no_start_stays_whole() {
        let at = born_round(r#"{"count":200,"life":50,"size":[5,5,5],"shape":"ball","radius":[100,100,100],"arc":3.1416,"follows":true}"#, 1.);
        assert!(spread(&at, 2).0 < -0.3);
    }

    #[test]
    fn a_push_on_the_mouth_leaves_it_the_way_it_faces() {
        // FLAMETHROWER's fire: pushed up in its file, it leaves the mouth along the mouth's facing, not up into the air.
        let m = lone(r#"{"count":1,"life":50,"size":[5,5,5],"direction":[0,1,0],"push":10,"follows":true}"#);
        let mouth = |_: usize, node: u32| Anchor { pos: if node & AHEAD != 0 { [0., 1., 1.] } else { [0., 1., 0.] }, yaw: 0. };
        let at = m.sprites(10., mouth).remove(0).pos;
        assert!((at[1] - 1.).abs() < 0.01 && at[2] > 0.9, "{at:?}");
        // Turned with its side too: the mouth of one who looks the other way.
        let back = |_: usize, node: u32| Anchor { pos: if node & AHEAD != 0 { [0., 1., -1.] } else { [0., 1., 0.] }, yaw: std::f32::consts::PI };
        let at = m.sprites(10., back).remove(0).pos;
        assert!((at[1] - 1.).abs() < 0.01 && at[2] < -0.9, "{at:?}");
    }

    #[test]
    fn a_forward_push_on_the_mouth_still_goes_forward() {
        // SMOG, POISON GAS, SMOKESCREEN: their files push the cloud forward already. Turned with the upward ones it was pushed
        // down into the ground at the user's feet.
        let m = lone(r#"{"count":1,"life":50,"size":[5,5,5],"direction":[0,0,1],"push":10,"follows":true}"#);
        let mouth = |_: usize, node: u32| Anchor { pos: if node & AHEAD != 0 { [0., 1., 1.] } else { [0., 1., 0.] }, yaw: 0. };
        let at = m.sprites(10., mouth).remove(0).pos;
        assert!((at[1] - 1.).abs() < 0.01 && at[2] > 0.9, "{at:?}");
    }

    #[test]
    fn particles_of_a_donut_are_born_in_the_tube_round_its_ring() {
        let m = lone(r#"{"count":40,"life":50,"size":[5,5,5],"shape":"donut","radius":[100,100,100],"tube":25,"speed":10}"#);
        let from = anchor(0, 0);
        let at: Vec<[f32; 3]> = m.sprites(0., anchor).iter().map(|s| std::array::from_fn(|a| s.pos[a] - from.pos[a])).collect();
        let out = |p: &[f32; 3]| p[0].hypot(p[2]);
        assert!(at.iter().all(|p| (out(p) - 1.).hypot(p[1]) <= 0.2501), "{at:?}");
        assert!(at.iter().any(|p| p[1].abs() > 0.05) && at.iter().any(|p| out(p) < 0.95) && at.iter().any(|p| out(p) > 1.05), "{at:?}");
    }

    /// EARTHQUAKE's stones: born at the points of its crack's mesh, with no way of their own, and thrown up by the emitter's push.
    #[test]
    fn stones_born_on_a_mesh_rise_from_its_points_to_the_end_of_the_move() {
        let m = lone(r#"{"count":15,"life":90,"size":[1,1,1],"shape":"points","radius":[1,1,1],"speed":0,"push":3,"direction":[0,1,0],"points":[[100,0,0,0,0,0],[-100,0,0,0,0,0]]}"#);
        for frame in 0..=100 {
            assert!(m.sprites(frame as f32, anchor).iter().all(|s| s.pos.iter().all(|v| v.is_finite())), "frame {frame}");
        }
        let (born, risen) = (m.sprites(0., anchor), m.sprites(10., anchor));
        let from = anchor(0, 0).pos;
        assert!(born.len() == 15 && born.iter().all(|s| ((s.pos[0] - from[0]).abs() - 1.).abs() < 1e-3), "at the two points");
        assert!(risen.iter().zip(&born).all(|(now, then)| now.pos[1] > then.pos[1]), "each up from where it was born");
    }

    #[test]
    fn particles_of_a_points_shape_are_born_at_its_points_and_fly_out_along_their_ways() {
        let m = lone(r#"{"count":40,"life":50,"size":[5,5,5],"shape":"points","radius":[1,1,1],"speed":10,"points":[[100,0,0,1,0,0],[-100,0,0,-1,0,0]]}"#);
        let from = anchor(0, 0);
        let out = |frame: f32| m.sprites(frame, anchor).iter().map(|s| (s.pos[0] - from.pos[0]).abs()).collect::<Vec<f32>>();
        let born = out(0.);
        assert!(born.len() == 40 && born.iter().all(|x| (x - 1.).abs() < 1e-3), "{born:?}");
        let flown = out(10.);
        assert!(flown.iter().all(|x| (x - 2.).abs() < 1e-3), "each flies on out along its own way: {flown:?}");
    }

    #[test]
    fn particles_of_a_cone_are_born_in_its_mouth_and_lean_out_of_it_as_the_shape_is_turned() {
        let made = |emitter: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":100,"steps":[{{"at":0,"to":50,"do":"particle","handle":1,"file":"f"}},
                  {{"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,0]}}]}},"files":{{"f":[{emitter}]}}}}"#
            ))
            .expect("the made-up move reads")
        };
        // Target at z -2, facing +z. All from the edge of a 1 m mouth, the sides leaning 45 degrees.
        let m = made(r#"{"count":20,"life":50,"size":[5,5,5],"shape":"cone","radius":[100,100,100],"angle":0.785398,"hollow":1,"speed":10}"#);
        for s in m.sprites(10., anchor) {
            let (x, y, z) = (s.pos[0], s.pos[1] - 1., s.pos[2] + 2.);
            let out = (x * x + y * y).sqrt();
            assert!((z - 0.707).abs() < 1e-2 && (out - 1.707).abs() < 1e-2, "{:?}", s.pos);
        }
        // Turned to point up.
        let up = made(r#"{"count":3,"life":50,"size":[5,5,5],"shape":"cone","speed":10,"tilt":[-1.570796,0,0]}"#);
        assert!(up.sprites(10., anchor).iter().all(|s| (s.pos[1] - 2.).abs() < 1e-3 && (s.pos[2] + 2.).abs() < 1e-3));
    }

    #[test]
    fn a_particle_turns_as_its_emitter_says() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":200,"steps":[{"at":0,"to":100,"do":"particle","handle":1,"file":"made.ptcl"}]},
              "files":{"made.ptcl":[
                  {"count":1,"life":100,"size":[50,50,50],"spin":0.1,"spin_drag":0.5},
                  {"count":1,"life":100,"size":[50,50,50],"rotation":1.0,"spin":0.1}]}}"#,
        )
        .expect("the made-up move reads");
        let turned = m.sprites(2., anchor);
        assert!((turned[0].turn - 0.15).abs() < 1e-4 && (turned[1].turn - 1.2).abs() < 1e-4, "{turned:?}");
    }

    #[test]
    fn a_brilliant_diamond_emitter_fires_steadily_again_and_in_later_bursts() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":200,"steps":[{"at":0,"to":100,"do":"particle","handle":1,"file":"made.ptcl"}]},
              "files":{"made.ptcl":[
                  {"duration":10,"rate":0.5,"life":100,"size":[50,50,50]},
                  {"duration":10,"count":1,"life":4,"size":[50,50,50],"loop":true},
                  {"duration":10,"count":2,"more_bursts":[[5,3]],"life":100,"size":[50,50,50]}]}}"#,
        )
        .expect("the made-up move reads");
        let of = |frame: f32, n: usize| m.sprites(frame, anchor).iter().filter(|s| s.emitter == n).count();
        assert_eq!((of(6., 0), of(50., 0)), (4, 5));
        assert_eq!((of(22., 1), of(26., 1)), (1, 0));
        assert_eq!((of(4., 2), of(5., 2)), (2, 5));
    }

    /// BUG-5e1a7be6, D-2332: TAKE DOWN's hoops were a dense coil: the file caps the way counted in a frame, and the frame is
    /// the game's picture, two of the move's (as its tables', BUG-5e1a7bf6): counted by the move's frame they came out about
    /// ten where Let's Go shows three or four. 60 units a picture for 3 pictures, one each 3 units with at most 5 a picture:
    /// five, not sixty, spread along the whole way.
    #[test]
    fn the_way_counted_in_a_frame_is_held_between_the_files_two_words() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":100,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"},
                {"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,0]},
                {"at":10,"to":16,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,180]}]},
              "files":{"f":[{"duration":60,"life":100,"size":[5,5,5],"per_unit":0.33333334,"way":[0,5]}]}}"#,
        )
        .expect("the made-up move reads");
        let mut at: Vec<f32> = m.sprites(40., anchor).iter().map(|s| s.pos[2]).collect();
        at.sort_by(f32::total_cmp);
        assert_eq!(at.len(), 5, "{at:?}");
        assert!(at[4] - at[0] > 1.4, "along the whole of the 1.8 m: {at:?}");
    }

    /// BUG-5e1a7be6, D-2367 (design/hoops-picture-design-1231.md): a picture not finished bears nothing yet, so no particle comes
    /// early and none slides along the way between one picture and the next.
    #[test]
    fn a_picture_not_finished_bears_nothing_by_the_way() {
        let m = held_way(60, 10, 16, 180, r#","way":[0,5]"#, "0,\"to\":60");
        let of = |frame: f32| -> Vec<f32> {
            let mut at: Vec<f32> = m.sprites(frame, anchor).iter().map(|s| s.pos[2]).collect();
            at.sort_by(f32::total_cmp);
            at
        };
        assert_eq!([11., 12., 13., 14., 15., 16.].map(|f| of(f).len()), [0, 1, 1, 3, 3, 5]);
        assert_eq!((of(13.), of(15.)), (of(12.), of(14.)));
    }

    /// TAKE DOWN's own numbers: a set that starts at an odd frame counts on the game's pictures, not from its own start.
    #[test]
    fn the_way_is_counted_on_the_games_pictures_from_an_odd_start() {
        let m = held_way(60, 35, 57, 600, r#","way":[0,5]"#, "33,\"to\":62");
        assert_eq!(m.sprites(60., anchor).len(), 20);
    }

    /// BUG-5e1a7caf (c), a reading from a public copy of the particle library, not Let's Go's program: when a part born by way is
    /// full the oldest ends and the new one is born. LEECH SEED's trail has room for 3, QUIVER DANCE's for 5.
    #[test]
    fn a_full_part_ends_its_oldest_and_bears_the_new_one() {
        let places = |room: &str| -> Vec<f32> {
            let m = held_way(60, 10, 16, 180, &format!(r#","way":[0,5]{room}"#), "0,\"to\":60");
            let mut at: Vec<f32> = m.sprites(40., anchor).iter().map(|s| s.pos[2]).collect();
            at.sort_by(f32::total_cmp);
            at
        };
        let all = places("");
        for room in [3, 5] {
            assert!(all.len() > room, "{all:?}");
            assert_eq!(places(&format!(r#","room":{room}"#)), all[all.len() - room..], "the newest, furthest along its way");
        }
        assert_eq!(places(r#","room":100"#), all);
    }

    /// A part with no most is as it was, and a move of thirty frames a second steps one frame.
    #[test]
    fn a_part_with_no_most_and_a_move_of_thirty_count_by_the_frame() {
        assert_eq!(held_way(60, 10, 16, 180, "", "0,\"to\":60").sprites(40., anchor).len(), 60);
        assert_eq!(held_way(30, 10, 16, 180, r#","way":[0,5]"#, "0,\"to\":60").sprites(40., anchor).len(), 10);
    }

    /// An emitter (`span`: its step's frames) moved `far` units from `from` to `to`, a particle each 3 units of the way.
    fn held_way(rate: u32, from: u32, to: u32, far: u32, way: &str, span: &str) -> Made {
        let text = r#"{"format":1,"move":{"rate":RATE,"end":100,"steps":[{"at":SPAN,"do":"particle","handle":1,"file":"f"},
            {"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,0]},
            {"at":FROM,"to":TILL,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,FAR]}]},
          "files":{"f":[{"duration":60,"life":100,"size":[5,5,5],"per_unit":0.33333334WAY}]}}"#;
        let text = text.replace("RATE", &rate.to_string()).replace("SPAN", span).replace("FROM", &from.to_string());
        Made::parse(&text.replace("TILL", &to.to_string()).replace("FAR", &far.to_string()).replace("WAY", way)).expect("the made-up move reads")
    }

    /// BUG-5e1a7caf (design/hoops-picture-design-1231.md 7.1): Let's Go measures the way in the set's own space, so a set drawn at
    /// twice its size counts half of it. 180 units, one each 10: nine at scale 2, eighteen at 1. Diamond's is the world's.
    #[test]
    fn lets_gos_way_is_measured_in_the_sets_own_scale() {
        let of = |game: &str, scale: u32| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"game":"{game}","rate":60,"end":100,"steps":[{{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}},
                {{"at":0,"to":0,"do":"particle_scale","handle":1,"scale":[{scale},{scale},{scale}]}},
                {{"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,0]}},
                {{"at":10,"to":16,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,180]}}]}},
              "files":{{"f":[{{"duration":60,"life":100,"size":[5,5,5],"per_unit":0.1}}]}}}}"#
            ))
            .expect("the made-up move reads")
            .sprites(40., anchor)
            .len()
        };
        assert_eq!([of("letsgo", 1), of("letsgo", 2), of("bdsp", 2)], [18, 9, 18]);
    }

    /// BUG-5e1a7caf (design/hoops-picture-design-1231.md 7.2): a part with a least way counts it while it stands, once a
    /// picture. Least 2, one each 4 units: one every second picture, ten by frame 40.
    #[test]
    fn a_part_that_stands_bears_its_least_way() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":100,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"},
                {"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,0]}]},
              "files":{"f":[{"duration":60,"life":100,"size":[5,5,5],"per_unit":0.25,"way":[2,5]}]}}"#,
        )
        .expect("the made-up move reads");
        assert_eq!(m.sprites(40., anchor).len(), 10);
    }

    #[test]
    fn an_emitter_that_fires_as_it_travels_leaves_a_particle_every_so_far() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":100,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"},
                {"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,0]},
                {"at":10,"to":30,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,200]}]},
              "files":{"f":[{"duration":60,"life":100,"size":[5,5,5],"per_unit":0.02}]}}"#,
        )
        .expect("the made-up move reads");
        assert!(m.sprites(10., anchor).is_empty());
        // It goes 2 m, a particle each half metre, each left where the emitter was.
        let mut at: Vec<f32> = m.sprites(40., anchor).iter().map(|s| s.pos[2]).collect();
        at.sort_by(f32::total_cmp);
        assert_eq!(at.len(), 4, "{at:?}");
        assert!(at.iter().zip([-1.5, -1., -0.5, 0.]).all(|(a, b)| (a - b).abs() < 1e-4), "{at:?}");
    }

    #[test]
    fn a_stopped_particle_fires_no_more_and_what_it_fired_lives_on() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":100,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"},
                {"at":10,"to":10,"do":"particle_stop","handle":1}]},
              "files":{"f":[{"count":1,"every":4,"duration":60,"life":20,"size":[5,5,5]},{"delay":15,"count":1,"life":20,"size":[5,5,5]}]}}"#,
        )
        .expect("the made-up move reads");
        // Born at 0, 4 and 8; the one that would start at 15 never does.
        assert_eq!(m.sprites(18., anchor).len(), 3);
        assert_eq!(m.sprites(25., anchor).len(), 1);
        assert!(m.sprites(30., anchor).is_empty());
    }

    /// A card that stands in its emitter's plane leans as that emitter is turned (the S.S. ANNE's three sheets lean against her plates).
    #[test]
    fn an_own_card_leans_as_its_emitter_is_turned() {
        let card = |plane: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":100,"steps":[{{"at":0,"to":50,"do":"particle","handle":1,"file":"f"}},
                  {{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}}]}},
                  "files":{{"f":[{{"count":1,"life":60,"size":[1,1,1],"draw":"own","plane":{plane}}}]}}}}"#
            ))
            .expect("the made-up move reads")
            .sprites(2., |_, _| Anchor { pos: [0.; 3], yaw: 0. })[0]
                .turn3
                .expect("a card of its own plane")
        };
        for (plane, want) in [("[-0.6109,0,0]", [-0.6109, 0., 0.]), ("[0.6632,1.5708,0]", [0.6632, 1.5708, 0.])] {
            let got = card(plane);
            assert!((0..3).all(|a| (got[a] - want[a]).abs() < 1e-4), "{got:?} for {plane}");
            // the card's up, turned about x and then y as the player draws it
            let [x, y] = [got[0], got[1]];
            let up = [x.sin() * y.sin(), x.cos(), x.sin() * y.cos()];
            assert!(if y == 0. { up[2] < -0.5 } else { up[0] > 0.5 }, "out from her, or astern: {up:?}");
        }
    }

    #[test]
    fn an_endless_particle_is_still_there_long_after_its_life() {
        let made = |endless: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":10000,"steps":[{{"at":0,"to":9000,"do":"particle","handle":1,"file":"f"}},
                  {{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}}]}},
                  "files":{{"f":[{{"count":1,"duration":1,"every":30,"life":100,"size":[1,1,1],"speed":1,"direction":[1,0,0]{endless}}}]}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let here = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
        let stays = made(r#","endless":true"#);
        let (early, late) = (stays.sprites(5., here), stays.sprites(5000., here));
        assert!(early.len() == 1 && late.len() == 1, "{} and {}", early.len(), late.len());
        let out = |p: [f32; 3]| p.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!(out(late[0].pos) > 100. * out(early[0].pos), "not born again: {:?} and {:?}", early[0].pos, late[0].pos);
        assert!(made("").sprites(5000., here).is_empty());
    }

    /// TAKE DOWN's comet is stopped as its user arrives, and Let's Go's film shows none of it after: what hangs on a stopped set ends
    /// with it. What was left in the air lives on, and an effect ended from outside (a weather's) lets all of it live out.
    #[test]
    fn a_stopped_sets_followers_end_with_it() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":100,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"},
                {"at":10,"to":10,"do":"particle_stop","handle":1}]},
              "files":{"f":[{"count":1,"life":100,"size":[5,5,5],"follows":true},{"count":1,"life":100,"size":[5,5,5]}]}}"#,
        )
        .expect("the made-up move reads");
        assert_eq!(m.sprites(9., anchor).len(), 2);
        assert_eq!(m.sprites(10., anchor).iter().map(|s| s.emitter).collect::<Vec<_>>(), [1]);
        let ended = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":100,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},
              "files":{"f":[{"count":1,"life":100,"size":[5,5,5],"follows":true}]}}"#,
        )
        .expect("the made-up move reads")
        .stopped_at(10.);
        assert_eq!(ended.sprites(20., anchor).len(), 1);
    }

    /// BUG-5e1a7ca7: SKY ATTACK's pale rim follows its set and its file marks it to fade at a stop; it went out in one picture.
    #[test]
    fn a_follower_marked_to_fade_at_a_stop_fades_and_does_not_go_at_once() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":100,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"},
                {"at":10,"to":10,"do":"particle_stop","handle":1}]},
              "files":{"f":[{"count":1,"every":4,"duration":60,"life":100,"size":[5,5,5],"follows":true,"fade_out":20}]}}"#,
        )
        .expect("the made-up move reads");
        let alphas = |frame: f32| m.sprites(frame, anchor).iter().map(|s| s.rgba[3]).collect::<Vec<_>>();
        let (before, half) = (alphas(9.), alphas(20.));
        assert_eq!((before.len(), half.len()), (3, 3), "born at 0, 4 and 8, and no more after the stop");
        assert!(half.iter().zip(&before).all(|(a, b)| (a - b / 2.).abs() < 0.02), "half way through its fade: {half:?} of {before:?}");
        assert!(alphas(31.).is_empty(), "gone when its fade is over");
    }

    /// BUG-5e1a7c59: a ball's part may be taken by chance: WRAP's three marks a burst do not stand at the first three parts.
    #[test]
    fn a_ball_s_part_is_taken_by_chance_where_said() {
        let at = |more: &str| lone(&format!(r#"{{"count":3,"life":30,"size":[1,1,1],"shape":"sphere","sphere_parts":16,"radius":[100,100,100]{more}}}"#))
            .sprites(1., |_, _| Anchor { pos: [0.; 3], yaw: 0. }).iter().map(|s| s.pos).collect::<Vec<_>>();
        let (turn, chance) = (at(""), at(r#","parts_pick":"chance""#));
        assert_eq!((turn.len(), chance.len()), (3, 3));
        assert!(turn != chance, "{turn:?}");
    }

    /// TAKE DOWN's `aura_org` as made (one every 4 frames, 20 frames of life, held on the set), run to its step's end: without the
    /// move's stop it goes on the whole step, with the stop at 88 it is gone from there.
    #[test]
    fn take_downs_comet_fires_on_until_its_stop_and_to_the_end_of_its_step() {
        let of = |stop: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":60,"end":150,"steps":[{{"at":75,"to":124,"do":"particle","handle":3,"file":"f"}}{stop}]}},
                  "files":{{"f":[{{"count":1,"every":4,"duration":4,"loop":true,"life":20,"size":[1,1,1],"follows":true}}]}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let count = |m: &Made, f: f32| m.sprites(f, anchor).len();
        let (all, stopped) = (of(""), of(r#",{"at":88,"to":88,"do":"particle_stop","handle":3}"#));
        assert_eq!([75., 87., 123.].map(|f| count(&all, f)), [1, 4, 5]);
        assert_eq!([87., 88., 123.].map(|f| count(&stopped, f)), [4, 0, 0]);
    }

    /// A Diamond step ends at 10 with a particle of 30 frames' life in the air and one meant to stand for good.
    #[test]
    fn a_diamond_particle_may_live_out_past_its_step() {
        let mut m = Made::parse(
            r#"{"format":1,"move":{"game":"bdsp","rate":30,"end":40,"steps":[{"at":0,"to":10,"do":"particle","handle":1,"file":"f"}]},
              "files":{"f":[{"count":1,"life":30,"size":[5,5,5]},{"count":1,"life":3000000,"size":[5,5,5]}]}}"#,
        )
        .expect("the made-up move reads");
        m.outlives = false;
        assert_eq!(m.sprites(20., anchor).len(), 0);
        m.outlives = true;
        assert_eq!(m.sprites(20., anchor).iter().map(|s| s.emitter).collect::<Vec<_>>(), [0]);
        assert_eq!(m.sprites(31., anchor).len(), 0);
        // (BUG-5e1a7bea: RAPID SPIN's whirl lives 38 to 55 in a move of 54: what may end inside it lives on)
        let mut chance = Made::parse(
            r#"{"format":1,"move":{"game":"bdsp","rate":30,"end":40,"steps":[{"at":0,"to":10,"do":"particle","handle":1,"file":"f"}]},
              "files":{"f":[{"count":1,"life":41,"life_random":0.3,"size":[5,5,5]},{"count":1,"life":41,"size":[5,5,5]}]}}"#,
        )
        .expect("the made-up move reads");
        chance.outlives = true;
        assert_eq!(chance.sprites(20., anchor).iter().map(|s| s.emitter).collect::<Vec<_>>(), [0]);
    }

    /// design/flame-wheel-hub-white-1231.md 2a (BUG-5e1a7c56, D-2371): a set whose step says `delete` is gone after the step's end,
    /// a follower and a particle in the world alike; without the word it lives out.
    #[test]
    fn a_diamond_set_to_be_deleted_ends_with_its_step() {
        for follows in ["true", "false"] {
            let of = |word: &str| {
                let mut m = Made::parse(&format!(
                    r#"{{"format":1,"move":{{"game":"bdsp","rate":30,"end":40,"steps":[{{"at":0,"to":10,"do":"particle","handle":1,"file":"f"{word}}}]}},
                      "files":{{"f":[{{"count":1,"start":5,"life":20,"size":[5,5,5],"follows":{follows}}}]}}}}"#
                ))
                .expect("the made-up move reads");
                m.outlives = true;
                m
            };
            let (kept, deleted) = (of(""), of(r#","delete":1"#));
            assert_eq!([10., 15.].map(|f| kept.sprites(f, anchor).len()), [1, 1], "follows {follows}");
            assert_eq!([10., 15.].map(|f| deleted.sprites(f, anchor).len()), [1, 0], "follows {follows}");
        }
    }

    /// A set turned about z rolls with it what stands off its point (a path, a shape) and a card of its own plane: CRUNCH's rows of
    /// teeth slope. About the upright it goes on turning as before.
    #[test]
    fn a_set_rolled_about_z_rolls_its_row_and_path() {
        let made = |step: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":100,"steps":[{{"at":0,"to":50,"do":"particle","handle":1,"file":"f"}},
                  {{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}}{step}]}},
                  "files":{{"f":[{{"count":1,"life":60,"size":[1,1,1],"draw":"own","path":[[0,0,100,0]]}}]}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let flat = made("").sprites(2., anchor)[0].clone();
        assert!(flat.pos[0].abs() < 1e-4 && (flat.pos[1] - 2.).abs() < 1e-4, "{:?}", flat.pos);
        let rolled = made(r#",{"at":0,"to":0,"do":"particle_turn","handle":1,"rot":[0,0,90]}"#).sprites(2., anchor)[0].clone();
        // the metre that stood above the point lies beside it (the user faces the other way, which mirrors x)
        assert!((rolled.pos[0] - 1.).abs() < 1e-4 && (rolled.pos[1] - 1.).abs() < 1e-4, "{:?}", rolled.pos);
        assert!((rolled.turn3.expect("a card of its own plane")[2] - std::f32::consts::FRAC_PI_2).abs() < 1e-4, "{:?}", rolled.turn3);
    }

    /// A set's turn offset stands apart from its turn and is added to it, reached over the step's span (a reading).
    #[test]
    fn a_set_s_turn_offset_adds_to_its_turn_over_the_step_s_span() {
        let made = |step: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":100,"steps":[{{"at":0,"to":50,"do":"particle","handle":1,"file":"f"}},
                  {{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}}{step}]}},
                  "files":{{"f":[{{"count":1,"life":60,"size":[1,1,1],"draw":"own","follows":true,"path":[[0,0,100,0]]}}]}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let turn = r#",{"at":0,"to":0,"do":"particle_turn","handle":1,"rot":[0,0,30]}"#;
        let offset = r#",{"at":0,"to":10,"do":"particle_turn_offset","handle":1,"rot":[0,0,60]}"#;
        let roll = |step: &str, frame: f32| made(step).sprites(frame, anchor)[0].turn3.expect("a card of its own plane")[2];
        assert!((roll(&format!("{turn}{offset}"), 20.) - std::f32::consts::FRAC_PI_2).abs() < 1e-4, "30 and 60 together");
        assert!((roll(offset, 5.) - 30f32.to_radians()).abs() < 1e-4, "half way at half its span");
        let on = r#",{"at":10,"to":20,"do":"particle_turn_offset","handle":1,"rot":[0,0,2],"relative":1}"#;
        assert!((roll(&format!("{offset}{on}"), 20.) - 62f32.to_radians()).abs() < 1e-4, "MORNING SUN: on from where it stands");
    }

    #[test]
    fn a_step_can_make_particles_follow_turn_and_shake_them() {
        let emitter = r#"{"count":1,"life":100,"size":[50,50,50],"push":10,"direction":[0,0,1]}"#;
        let made = |step: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":200,"steps":[{{"at":0,"to":100,"do":"particle","handle":1,"file":"f"}},
                  {{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}},{step}
                  {{"at":10,"to":10,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,0]}}]}},"files":{{"f":[{emitter}]}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let at = |m: &Made, frame: f32| m.sprites(frame, anchor)[0].pos;
        let plain = made("");
        let follow = made(r#"{"at":0,"to":0,"do":"particle_follow","handle":1,"on":1,"node":2},"#);
        // The emitter goes from the user (z 1, facing -z) to the target (z -2, facing +z): a particle that was born stays, 2 m out
        // from the user. A follow record carries the SET, not a born part whose emitter leaves it (`follows` unsaid: left).
        assert!((at(&plain, 20.)[2] + 1.).abs() < 1e-4 && at(&plain, 20.)[0].abs() < 1e-4);
        assert!((at(&follow, 20.)[2] + 1.).abs() < 1e-4, "{:?}", at(&follow, 20.));
        let turned = made(r#"{"at":0,"to":0,"do":"particle_turn","handle":1,"rot":[0,180,0]},"#);
        assert!((at(&turned, 2.)[2] - 1.2).abs() < 1e-4, "{:?}", at(&turned, 2.));
        let shaken = made(r#"{"at":0,"to":8,"do":"particle_shake","handle":1,"srate":10,"erate":10},"#);
        // Born while the emitter is off to one side, a particle stays there; one that follows is back once the shake ends.
        assert!((at(&shaken, 0.)[0].abs() - 0.1).abs() < 1e-4 && (at(&shaken, 9.)[0].abs() - 0.1).abs() < 1e-4, "{:?}", at(&shaken, 9.));
        let both = made(r#"{"at":0,"to":8,"do":"particle_shake","handle":1,"srate":10,"erate":10},{"at":0,"to":0,"do":"particle_follow","handle":1,"on":1,"node":2},"#);
        assert!((at(&both, 9.)[0].abs() - 0.1).abs() < 1e-4, "born off to one side it stays there, followed set or not: {:?}", at(&both, 9.));
    }

    /// BUG-5e1a7c4a: the model steps that begin within the next fifth of a second, by the frame each begins at.
    #[test]
    fn a_model_about_to_begin_is_said_ahead_of_its_step() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":90,"steps":[{"at":20,"to":85,"do":"model","handle":50,"file":"whip"}]},
              "files":{},"models":{"whip":"models/whip.glb"}}"#,
        )
        .expect("the made-up move reads");
        assert!(m.model_begins(7., 0.2).is_empty());
        assert_eq!(m.model_begins(8., 0.2), vec![20.]);
        assert!(m.model_begins(20., 0.2).is_empty(), "its step has come");
    }

    #[test]
    fn a_shaken_effect_model_goes_from_side_to_side_by_the_files_amplitude_over_its_frames() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":60,"steps":[
                {"at":0,"to":60,"do":"model","handle":3,"file":"made.gfbmdl"},
                {"at":0,"to":0,"do":"model_place","handle":3,"who":1,"node":5,"pos":[0,0,0]},
                {"at":10,"to":20,"do":"model_shake","handle":3,"srate":100,"erate":100,"axis":0},
                {"at":10,"to":20,"do":"model_shake","handle":3,"srate":50,"erate":50,"axis":1}]},
              "files":{},"models":{"made.gfbmdl":"models/made.glb"}}"#,
        )
        .expect("the made-up move reads");
        let at = |frame: f32| m.models(frame, anchor)[0].pos;
        let still = at(9.);
        // Both at once: 1 m to one side (axis 0) and half a metre up (axis 1), turned over every two frames, then back in place.
        let off = |p: [f32; 3]| [p[0] - still[0], p[1] - still[1], p[2] - still[2]];
        let (first, next) = (off(at(10.)), off(at(12.)));
        assert!((first[0].abs() - 1.).abs() < 1e-4 && (first[1] - 0.5).abs() < 1e-4, "{first:?}");
        assert!((next[0] + first[0]).abs() < 1e-4 && (next[1] + 0.5).abs() < 1e-4, "{next:?}");
        assert!(off(at(20.)).iter().all(|v| v.abs() < 1e-4), "{:?}", off(at(20.)));
    }

    /// BUG-c6de142b, DOUBLE TEAM: its user's shake (80 cm, both across and up, nine turns) was played as a 5 cm jitter.
    #[test]
    fn a_bodys_shake_with_its_own_wave_darts_and_hops() {
        let anchor = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
        let m = Made::parse(r#"{"format":1,"move":{"rate":60,"end":120,"steps":[{"at":0,"to":80,"do":"shake","who":0,"srate":80,"erate":80,"sdec":0,"edec":4,"axis":3}]},"files":{}}"#).expect("reads");
        // (a quarter of a turn is 5 frames: the far side of the swing, then three quarters: the other side)
        let (one, two) = (m.stage(5., anchor).offset[0], m.stage(15., anchor).offset[0]);
        assert!((one[0].abs() - 0.8).abs() < 1e-3 && (one[0] + two[0]).abs() < 1e-3, "side to side: {one:?} {two:?}");
        assert!((one[1] - 0.8).abs() < 1e-3 && (two[1] - 0.8).abs() < 1e-3, "up, both ways: {one:?} {two:?}");
        assert!(m.stage(80., anchor).offset[0].iter().all(|v| v.abs() < 1e-3), "a whole number of turns ends at home");
    }

    /// BUG-5e1a7c55: JUMP KICK's leap is a shake of a quarter turn, up; its user fell back to the ground between the leap and the kick.
    #[test]
    fn a_shake_that_ends_off_its_place_holds_until_the_next_step_of_place() {
        let anchor = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
        let m = Made::parse(r#"{"format":1,"move":{"rate":60,"end":200,"steps":[
            {"at":0,"to":24,"do":"shake","who":0,"srate":800,"erate":800,"sdec":0,"edec":0.25,"axis":1},
            {"at":120,"to":130,"do":"move_back","who":0}]},"files":{}}"#).expect("reads");
        let up = |f: f32| m.stage(f, anchor).offset[0][1];
        let top = up(23.99);
        assert!(top > 1. && (up(50.) - top).abs() < 0.05 && (up(119.) - top).abs() < 0.05, "held: {top} {} {}", up(50.), up(119.));
        assert!(up(125.) < top && up(125.) > 0., "brought down over the step's frames: {}", up(125.));
        assert!(up(130.).abs() < 1e-3, "home");
    }

    /// BUG-c6de142b (D-2315): COMET PUNCH's hop is two quarter waves that overlap a frame; added up they threw the user 39 cm up and left
    /// it hanging. A newer shake of the same axes ends the older one.
    #[test]
    fn a_newer_shake_of_the_same_axes_ends_the_older_one() {
        let anchor = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
        let move_of = |steps: &str| Made::parse(&format!(r#"{{"format":1,"move":{{"rate":60,"end":60,"steps":[{steps}]}},"files":{{}}}}"#)).expect("reads");
        let hop = move_of(r#"{"at":8,"to":13,"do":"shake","who":0,"srate":20,"erate":20,"sdec":0,"edec":0.25,"axis":1},
            {"at":12,"to":17,"do":"shake","who":0,"srate":20,"erate":20,"sdec":0.25,"edec":0.5,"axis":1}"#);
        let up = |f: f32| hop.stage(f, anchor).offset[0][1];
        for (frame, want) in [(10., 0.1176), (12., 0.2), (14.5, 0.1414), (17., 0.), (20., 0.)] {
            assert!((up(frame) - want).abs() < 1e-3, "frame {frame}: {}", up(frame));
        }
        assert!((0..240).all(|f| up(f as f32 * 0.25) <= 0.2001), "one hop, never more");
        let once = r#"{"at":10,"to":20,"do":"shake","who":0,"srate":30,"erate":100,"sdec":0,"edec":0.5,"axis":1}"#;
        let (one, two) = (move_of(once), move_of(&format!("{once},{once}")));
        assert!((one.stage(15., anchor).offset[0][1] - two.stage(15., anchor).offset[0][1]).abs() < 1e-4, "written twice, counted once");
        // SPLASH: a hop and a drift of other axes play together.
        let splash = move_of(r#"{"at":16,"to":41,"do":"shake","who":0,"srate":60,"erate":60,"sdec":0,"edec":0.5,"axis":1},
            {"at":16,"to":41,"do":"shake","who":0,"srate":30,"erate":30,"sdec":0,"edec":0.25,"axis":0}"#);
        let at = splash.stage(28.5, anchor).offset[0];
        assert!((at[1] - 0.6).abs() < 1e-3 && (at[0].abs() - 0.212).abs() < 1e-3, "{at:?}");
    }

    /// BUG-5e1a7c20: EGG BOMB's egg flew by turns high and under the ground. Its file's shake is one half wave (`sdec` 0 to `edec` 0.5)
    /// whose size grows: the egg's lob, one flight, not a jitter about the straight way.
    #[test]
    fn egg_bombs_egg_flies_one_arch_to_the_foe() {
        let move_of = |shake: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":60,"end":90,"steps":[
                    {{"at":34,"to":71,"do":"model","handle":1,"file":"egg.gfbmdl"}},
                    {{"at":34,"to":34,"do":"model_place","handle":1,"who":0,"node":5,"pos":[0,0,0]}},
                    {{"at":36,"to":73,"do":"model_place","handle":1,"who":1,"node":15,"pos":[0,0,0]}}{shake}]}},
                  "files":{{}},"models":{{"egg.gfbmdl":"models/egg.glb"}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let lobbed = move_of(r#",{"at":34,"to":73,"do":"model_shake","handle":1,"srate":0,"erate":100,"sdec":0,"edec":0.5,"axis":1}"#);
        let straight = move_of("");
        // (30 pictures a second)
        let frames: Vec<f32> = (17..=35).map(|n| (n * 2) as f32).collect();
        let at = |m: &Made, f: f32| m.models(f, anchor)[0].pos;
        let way = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt();
        let step = way(at(&straight, 34.), at(&straight, 71.)) / 17.;
        let mut highest = 0f32;
        for pair in frames.windows(2) {
            let moved = way(at(&lobbed, pair[0]), at(&lobbed, pair[1]));
            assert!(moved < 2. * step + 0.25, "frame {}: {moved} m in one picture", pair[1]);
        }
        for &f in &frames {
            let over = at(&lobbed, f)[1] - at(&straight, f)[1];
            assert!(over > -1e-3, "frame {f}: {over} m under its way");
            highest = highest.max(over);
        }
        assert!(highest > 0.4, "no arch: {highest}");
    }

    /// BUG-c6de142b, FLAME WHEEL's `fire_plus`: the keys at the particle's age, both alphas inside the sum, its own apart.
    #[test]
    fn a_dissolving_particle_carries_its_keys_and_both_alphas() {
        let m = brilliant(r#"{"count":1,"life":20,"size":[1,1,1],"combine":"dissolve","dissolve":[[0,0.9,1.84,1],[1,0.85,0.42,1]],
            "colour":[[0,1,0.5,0.2]],"alpha":[[0,0.42]],"colour_2":[[0,0.29,0.2,0.14]],"alpha_2":[[0,10]]}"#);
        let one = m.sprites(10., |_, _| Anchor { pos: [0.; 3], yaw: 0. }).remove(0);
        assert_eq!(one.combine, Combine::Dissolve);
        let ([j, k, m], second, own) = one.dissolve.expect("a dissolve");
        assert!((j - 0.875).abs() < 1e-3 && (k - 1.13).abs() < 1e-3 && m == 1. && second == 10. && own == 1., "{j} {k} {m} {second} {own}");
        assert!((one.rgba[3] - 0.42).abs() < 0.01 && one.second.is_some(), "{:?}", one.rgba);
    }

    #[test]
    fn a_colour_change_of_one_set_multiplies_that_set_alone() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":60,"steps":[{"at":10,"to":20,"do":"particle_colour","handle":2,"colour":[0,0,0],"alpha":0,"reset":0}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        assert_eq!(m.set_colour(2, 5.), [1.; 4]);
        assert_eq!(m.set_colour(2, 15.), [0.5; 4]);
        assert_eq!(m.set_colour(2, 30.), [0.; 4]);
        assert_eq!(m.set_colour(3, 30.), [1.; 4], "another set keeps its own");
    }

    #[test]
    fn the_other_sides_trainer_is_put_out_of_sight_alone_and_comes_back() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":90,"steps":[{"at":21,"to":21,"do":"trainers_other","visible":0},{"at":60,"to":60,"do":"trainers_other","visible":1}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        let seen = |frame: f32| m.stage(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. });
        assert!(seen(30.).trainers && seen(30.).trainer_seen == [true, false]);
        assert!(seen(10.).trainer_seen == [true, true] && seen(70.).trainer_seen == [true, true]);
        // One trainer by its number (0 and 2 are the user's side), shown again at the move's end where the file does not.
        let m = Made::parse(r#"{"format":1,"move":{"rate":30,"end":90,"steps":[{"at":0,"to":0,"do":"trainer_seen","trainer":2,"visible":0}]},"files":{}}"#)
            .expect("the made-up move reads");
        let seen = |frame: f32| m.stage(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).trainer_seen;
        assert_eq!((seen(30.), seen(90.)), ([false, true], [true, true]));
    }

    #[test]
    fn the_battles_fog_is_not_drawn_while_a_move_puts_it_out_of_sight() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":90,"steps":[{"at":33,"to":33,"do":"field_fog","visible":0,"reset":0},{"at":39,"to":39,"do":"field_fog","visible":0,"reset":1},{"at":50,"to":50,"do":"field_fog","visible":0}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        assert!(m.fog_drawn(10.) && !m.fog_drawn(35.) && m.fog_drawn(45.) && !m.fog_drawn(60.));
        // At the move's end the fog is the scene's own again, whatever the file leaves.
        assert!(m.fog_drawn(90.));
    }

    /// The made-up points: the foe's (and the user's) point stands at z 0 up to `moves` and 0.2 m off from then on.
    fn flinching(frame: f32, moves: f32) -> impl Fn(usize, u32) -> Anchor {
        move |_, _| Anchor { pos: [0., 0., if frame >= moves { 0.2 } else { 0. }], yaw: 0. }
    }

    /// Where the set of handle 2 stands at each of `frames`, the player holding the place records' points as it goes.
    fn stands(steps: &str, moves: f32, frames: &[f32]) -> Vec<[f32; 3]> {
        let text = format!(r#"{{"format":1,"move":{{"rate":60,"end":200,"steps":[{steps}]}},"files":{{}}}}"#);
        let (m, mut stood) = (Made::parse(&text).expect("the made-up move reads"), Stood::default());
        let mut at = Vec::new();
        for f in 0..=frames.iter().fold(0_f32, |a, &b| a.max(b)) as u32 {
            let f = f as f32;
            stood.take((1, 0), &m, f, flinching(f, moves));
            if frames.contains(&f) {
                at.push(m.placed("particle", 2, f, &stood, &flinching(f, moves)).0);
            }
        }
        at
    }

    #[test]
    fn a_placed_set_stays_where_its_point_stood() {
        let at = stands(r#"{"at":10,"to":10,"do":"particle_place","handle":2,"who":1,"node":5,"pos":[0,0,0]}"#, 20., &[10., 25.]);
        assert_eq!(at[0], at[1], "placed at 10, the point 0.2 m off from 20: {at:?}");
    }

    #[test]
    fn a_followed_set_goes_with_its_point() {
        let steps = r#"{"at":10,"to":10,"do":"particle_place","handle":2,"who":1,"node":5,"pos":[0,0,0]},{"at":10,"to":10,"do":"particle_follow","handle":2,"on":1,"who":1,"node":5}"#;
        let at = stands(steps, 20., &[10., 25.]);
        assert!((at[1][2] - at[0][2] - 0.2).abs() < 1e-4, "{at:?}");
    }

    /// The particles' places at `frame`, the player having held the points frame by frame on the way.
    fn watched(m: &Made, frame: f32, moves: f32) -> Vec<[f32; 3]> {
        let mut stood = Stood::default();
        for f in 0..=frame as u32 {
            stood.take((1, 0), m, f as f32, flinching(f as f32, moves));
        }
        m.sprites_stood(frame, &stood, flinching(frame, moves)).iter().map(|s| s.pos).collect()
    }

    /// BUG-5e1a7c58: WITHDRAW's shot is told from where the raised body stands; the record beside it that narrows the lens keeps
    /// that height.
    #[test]
    fn a_step_beside_a_raised_shot_keeps_its_height() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":135,"steps":[
                {"at":22,"to":22,"do":"float","who":0,"on":1},
                {"at":22,"to":44,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,150,0]},
                {"at":44,"to":82,"do":"camera_to","who":0,"node":0,"pos":[50,0,450],"look":[0,-100,0],"by_size":1},
                {"at":45,"to":61,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,0,0]},
                {"at":60,"to":60,"do":"visible","who":0,"on":0},
                {"at":71,"to":133,"do":"camera_pos","relative":1,"pos":[0,0,0],"look":[0,0,0],"fov":29.2}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        for frame in [100., 132.] {
            let lift = m.camera(frame).lift;
            assert!((lift[0] - 1.5).abs() < 0.05 && (lift[1] - 1.5).abs() < 0.05, "frame {frame}: {lift:?}");
        }
    }

    /// Under a follow record the SET goes with its point; a part already born goes with the set only where its emitter carries it
    /// (byte 0x753 = 0, `follows`). AGILITY's child lines hold 1: they stay where the body passed.
    #[test]
    fn a_followed_sets_part_stays_where_born_unless_its_emitter_carries_it() {
        let made = |follows: bool| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":60,"end":200,"steps":[{{"at":10,"to":80,"do":"particle","handle":2,"file":"f"}},
                  {{"at":10,"to":10,"do":"particle_place","handle":2,"who":0,"node":15,"pos":[0,0,0]}},
                  {{"at":10,"to":10,"do":"particle_follow","handle":2,"on":1,"who":0,"node":15}}]}},
                  "files":{{"f":[{{"count":1,"life":60,"size":[1,1,1],"follows":{follows}}}]}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let at = |follows: bool, frame: f32| watched(&made(follows), frame, 20.)[0];
        assert_eq!(at(false, 25.), at(false, 15.), "left where born while the set goes with its point");
        assert!((at(true, 25.)[2] - at(true, 15.)[2] - 0.2).abs() < 1e-4, "carried: {:?}", at(true, 25.));
    }

    /// Row 97's own steps (ew097.bseq): the lines' sets placed on the user's point 15 and given a follow record in their place
    /// frame (40), the user darting in those frames: the carried main line rides, the child lines stay in the band where born.
    #[test]
    fn agilitys_child_lines_stay_where_the_body_passed() {
        let text = r#"{"format":1,"move":{"rate":60,"end":200,"steps":[{"at":40,"to":100,"do":"particle","handle":2,"file":"f"},
          {"at":40,"to":40,"do":"particle_place","handle":2,"who":0,"node":15,"pos":[0,0,0]},
          {"at":40,"to":40,"do":"particle_follow","handle":2,"on":1,"who":0,"node":15,"offset":[0,20,0]}]},
          "files":{"f":[{"count":1,"life":60,"size":[1,1,1],"follows":true},{"count":1,"life":60,"size":[1,1,1],"follows":false}]}}"#;
        let m = Made::parse(text).expect("the made-up move reads");
        let at = |frame: f32| watched(&m, frame, 45.);
        let (born, darted) = (at(42.), at(52.));
        assert_eq!(born.len(), 2, "{born:?}");
        assert!((darted[0][2] - born[0][2] - 0.2).abs() < 1e-4, "the main line rides: {darted:?}");
        assert_eq!(darted[1], born[1], "the child line stays where the body passed: {darted:?}");
    }

    /// A place record over frames (four of Let's Go's are long ones) travels to its point as it stood in its first frame, then stays.
    #[test]
    fn a_place_step_over_frames_travels_then_stays() {
        let steps = r#"{"at":0,"to":0,"do":"particle_place","handle":2,"who":0,"node":5,"pos":[0,0,0]},{"at":10,"to":30,"do":"particle_place","handle":2,"who":1,"node":6,"pos":[0,0,100]}"#;
        let at = stands(steps, 20., &[10., 20., 30., 60.]);
        assert!((at[1][2] - (at[0][2] + at[2][2]) / 2.).abs() < 1e-4, "half way at 20: {at:?}");
        assert_eq!(at[2], at[3], "{at:?}");
        assert!(at[2][2] < 1.1, "the point's later place is not taken: {at:?}");
    }

    /// Row 93's own frames (ew093.bseq): the burst placed at 92 on the foe's point 5, the particle born at 122, the foe's hurt motion
    /// from 128 throwing that point 9 cm back.
    #[test]
    fn confusions_burst_stays_before_the_foe_through_its_hurt_motion() {
        let steps = r#"{"at":92,"to":92,"do":"particle_place","handle":2,"who":1,"node":5,"pos":[0,0,0]}"#;
        let at = stands(steps, 128., &[122., 130.]);
        assert_eq!(at[0], at[1], "{at:?}");
    }

    #[test]
    fn a_particle_at_a_standing_spot_is_on_the_users_the_targets_or_between_them() {
        let at = |spot: u32| {
            let text = format!(r#"{{"format":1,"move":{{"rate":30,"end":60,"steps":[{{"at":0,"to":0,"do":"particle_spot","handle":2,"spot":{spot},"pos":[0,100,200]}}]}},"files":{{}}}}"#);
            Made::parse(&text).expect("the made-up move reads").placed("particle", 2, 5., &Stood::default(), &anchor).0
        };
        // The height over the spot's point, and ahead the way the one it is measured from faces (between them: as the user does).
        for (spot, want) in [(0, [0., 2., -1.]), (1, [0., 2., 0.]), (2, [0., 2., -2.5])] {
            let got = at(spot);
            assert!((0..3).all(|i| (got[i] - want[i]).abs() < 1e-4), "{spot}: {got:?}");
        }
    }

    /// LEECH LIFE: the fangs' model has a place of no Pokemon's, and the flash that follows it is drawn on the screen.
    #[test]
    fn a_model_a_screen_particle_follows_is_before_the_lens() {
        let of = |steps: &str| {
            let text = format!(r#"{{"format":1,"move":{{"rate":60,"end":90,"steps":[{{"at":30,"to":60,"do":"model","handle":9,"file":"tooth"}},{{"at":30,"to":30,"do":"model_move","handle":9,"pos":[0,0,10.6]}}{steps}]}},"files":{{}},"models":{{"tooth":"models/tooth.glb"}}}}"#);
            Made::parse(&text).expect("the made-up move reads").models(40., anchor).remove(0)
        };
        let followed = of(r#",{"at":57,"to":80,"do":"particle","handle":1,"file":"f","draw_type":1},{"at":57,"to":57,"do":"particle_follow_model","handle":1,"model":9,"on_pos":1,"offset":[0,0,0]}"#);
        assert!(followed.lens);
        assert!((0..3).all(|i| (followed.pos[i] - [0., 0., 0.106][i]).abs() < 1e-5), "{:?}", followed.pos);
        assert!(!of("").lens, "with no screen particle on it, it stands in the world");
    }

    #[test]
    fn an_effect_model_stands_where_its_steps_place_it_grows_turns_and_goes() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":90,"steps":[
                {"at":10,"to":60,"do":"model","handle":3,"file":"made.gfbmdl"},
                {"at":10,"to":60,"do":"model","handle":4,"file":"none.gfbmdl"},
                {"at":10,"to":10,"do":"model_place","handle":3,"who":1,"node":5,"pos":[0,400,0]},
                {"at":10,"to":10,"do":"model_scale","handle":3,"scale":[0.5,0.5,0.5]},
                {"at":10,"to":10,"do":"model_turn","handle":3,"rot":[0,90,0]},
                {"at":20,"to":40,"do":"model_place","handle":3,"who":1,"node":5,"pos":[0,0,0]},
                {"at":20,"to":20,"do":"model_turn","handle":3,"rot":[0,90,0],"relative":1},
                {"at":50,"to":50,"do":"model_visible","handle":3,"visible":0}]},
              "files":{},"models":{"made.gfbmdl":"models/made.glb"},"animated":["models/made.glb"]}"#,
        )
        .expect("the made-up move reads");
        assert!(m.models(9., anchor).is_empty());
        let at = |frame: f32| m.models(frame, anchor);
        // Only the model Setup made: it starts 4 m over the target's point, half as large, a quarter turned.
        assert_eq!(at(10.).len(), 1);
        let one = &at(10.)[0];
        assert_eq!((one.handle, one.file.as_str(), one.scale), (3, "models/made.glb", [0.5; 3]));
        assert_eq!((one.secs, at(40.)[0].secs), (Some(0.), Some(0.5)));
        assert!((one.pos[1] - 5.).abs() < 1e-4 && (one.rot[1] - std::f32::consts::FRAC_PI_2).abs() < 1e-4, "{one:?}");
        assert!((at(30.)[0].pos[1] - 3.).abs() < 1e-4);
        assert!((at(45.)[0].rot[1] - std::f32::consts::PI).abs() < 1e-4);
        assert!(at(50.).is_empty());
    }

    /// JUMP KICK's foot (D-2060): on a foe 0.3 m tall it and its height above the foe's point are under a third of the file's, on one
    /// its file's size fits (0.922 m) they are the file's.
    #[test]
    fn a_model_sized_by_its_foe_keeps_its_share_of_the_foes_height() {
        let made = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":90,"steps":[
                {"at":10,"to":60,"do":"model","handle":3,"file":"made.gfbmdl","of_body":1.8,"tall":1.66},
                {"at":10,"to":10,"do":"model_place","handle":3,"who":1,"node":5,"pos":[0,50,0]},
                {"at":10,"to":10,"do":"model_scale","handle":3,"scale":[0.7,0.7,0.7]}]},
              "files":{},"models":{"made.gfbmdl":"models/made.glb"}}"#,
        )
        .expect("the made-up move reads");
        let at = |tall: f32| {
            made.models(20., move |who, node| if node & SIZE != 0 { Anchor { pos: [0., tall, 0.], yaw: 0. } } else { let _ = who; Anchor { pos: [0., 0.2, -2.], yaw: 0. } }).remove(0)
        };
        let (small, fits) = (at(0.3), at(1.66 / 1.8));
        assert!((fits.scale[0] - 0.7).abs() < 1e-4 && (fits.pos[1] - 0.7).abs() < 1e-4, "{fits:?}");
        let k = 1.8 * 0.3 / 1.66;
        assert!((small.scale[0] - 0.7 * k).abs() < 1e-4 && (small.pos[1] - (0.2 + 0.5 * k)).abs() < 1e-4, "{small:?}");
    }

    /// A needle sent from the user's mouth to the target's body points at the body all the way (it turned to the target's own
    /// facing, back at the user, the frame it set off).
    #[test]
    fn a_model_told_to_face_a_pokemon_points_at_it_from_where_it_stood() {
        let points = |who: usize, node: u32| match (who, node) {
            (0, 2) => Anchor { pos: [0., 1., 1.], yaw: std::f32::consts::PI },
            (1, 5) => Anchor { pos: [0., 0.4, -2.], yaw: 0. },
            _ => anchor(who, node),
        };
        let forward = |turn: &str, frame: f32| {
            let m = Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":60,"end":30,"steps":[
                    {{"at":0,"to":30,"do":"model","handle":1,"file":"made.gfbmdl"}},
                    {{"at":0,"to":0,"do":"model_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}},
                    {turn}
                    {{"at":2,"to":19,"do":"model_place","handle":1,"who":1,"node":5,"pos":[0,0,0]}}]}},
                  "files":{{}},"models":{{"made.gfbmdl":"models/made.glb"}}}}"#
            ))
            .expect("the made-up move reads");
            let [x, y, _] = m.models(frame, points)[0].rot;
            [x.cos() * y.sin(), -x.sin(), x.cos() * y.cos()]
        };
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 0.01);
        let turned = |vertical: u32, degrees: f32| format!(r#"{{"at":0,"to":0,"do":"model_turn_to","handle":1,"toward":1,"node":5,"degrees":{degrees},"vertical":{vertical}}},"#);
        for frame in [0., 10., 19.] {
            assert!(near(forward(&turned(1, 0.), frame), [0., -0.196, -0.981]), "{frame}: {:?}", forward(&turned(1, 0.), frame));
            assert!(near(forward(&turned(0, 0.), frame), [0., 0., -1.]));
            assert!(near(forward(&turned(0, 180.), frame), [0., 0., 1.]));
        }
        assert!(near(forward("", 10.), [0., 0., 1.]));
    }

    #[test]
    fn a_camera_step_beside_the_one_before_moves_it_and_changes_its_lens() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":60,"steps":[
                {"at":0,"to":0,"do":"camera_to","who":1,"node":5,"pos":[100,0,0],"look":[0,10,0]},
                {"at":10,"to":10,"do":"camera_pos","pos":[0,50,0],"look":[0,0,0],"fov":40,"relative":1}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        let shot = m.camera(10.).to.expect("a camera");
        assert_eq!((shot.who, shot.eye, shot.look, shot.fov), (1, [100., 50., 0.], [0., 10., 0.], 40.));
    }

    /// BUG-5e1a7caa: Brilliant Diamond's place of the camera with no shot ahead of it stands by itself, a view of the field told
    /// from its middle, until the next camera word (SUNNY DAY, SANDSTORM: the far, high view of a weather).
    #[test]
    fn a_camera_place_with_no_shot_ahead_of_it_stands_by_itself() {
        let text = r#"{"format":1,"move":{"game":"bdsp","rate":30,"end":90,"steps":[{"at":0,"to":0,"do":"camera_reset"},
            {"at":0,"to":0,"do":"camera_pos","pos":[550,250,650],"look":[0,100,0],"fov":30,"relative":0},
            {"at":0,"to":0,"do":"camera_pos","pos":[680,300,730],"look":[0,100,0],"fov":30,"relative":0},
            {"at":70,"to":70,"do":"camera_reset"}]},"files":{}}"#;
        let m = Made::parse(text).expect("the made-up move reads");
        let shot = m.camera(10.).to.expect("a camera");
        assert_eq!((shot.who, shot.own, shot.eye, shot.look, shot.fov), (2, false, [680., 300., 730.], [0., 100., 0.], 30.));
        assert_eq!(m.camera(10.).lift, [0.; 2]);
        assert_eq!(m.camera(80.).to, None);
    }

    /// With no shot of its own yet, a place beside the camera is beside the battle's own: the step's offsets, and the battle's
    /// own again at the reset.
    #[test]
    fn a_camera_step_beside_the_battles_own_moves_that_one() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":60,"steps":[
                {"at":0,"to":10,"do":"camera_pos","pos":[0,50,80],"look":[0,-10,0],"fov":30,"relative":1},
                {"at":20,"to":30,"do":"camera_reset"}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        let shot = m.camera(10.).to.expect("a camera");
        assert_eq!((shot.own, shot.eye, shot.look, shot.fov), (true, [0., 50., 80.], [0., -10., 0.], 30.));
        assert!((m.camera(5.).k - 0.5).abs() < 1e-4 && m.holds_camera(5.));
        assert_eq!(m.camera(40.).to, None);
    }

    /// SHARPEN's file shrinks PORYGON into the ball by ease 9: a body's step runs by its ease number as a camera's does (8 fast first,
    /// 7 slow first).
    #[test]
    fn a_bodys_scale_step_runs_by_its_ease_number() {
        let m = Made::parse(r#"{"format":1,"move":{"rate":30,"end":80,"steps":[{"at":4,"to":70,"do":"scale","who":0,"scale":[0.1,0.1,0.1],"ease":8}]},"files":{}}"#)
            .expect("the made-up move reads");
        assert!(m.stage(20., anchor).scale[0][0] < 0.5, "the even share would be 0.78");
        assert!(m.stage(70., anchor).scale[0].iter().all(|v| (v - 0.1).abs() < 1e-6), "there at the step's end");
    }

    #[test]
    fn a_bodys_move_and_turn_run_by_their_ease_numbers() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":40,"steps":[{"at":0,"to":10,"do":"move_pos","who":0,"pos":[0,0,100],"rate":100,"ease":7},
                {"at":0,"to":10,"do":"turn","who":1,"rot":[0,90,0],"ease":7}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        let (half, whole) = (m.stage(5., anchor), m.stage(10., anchor));
        assert!(whole.offset[0][2].abs() > 0.1 && (half.offset[0][2] - whole.offset[0][2] * 0.125).abs() < 1e-4);
        assert!((half.turn[1][1] - whole.turn[1][1] * 0.125).abs() < 1e-4);
    }

    #[test]
    fn a_bodys_tint_runs_by_its_ease_number() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":40,"steps":[{"at":0,"to":10,"do":"tint","who":0,"colour_from":[1,1,1],"power_from":0,"colour_to":[0,0,0],"power_to":0.8,"ease":8}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        assert!((m.stage(5., anchor).wash[0][3] - 0.7).abs() < 1e-4);
    }

    #[test]
    fn a_thin_dark_tint_of_lets_go_falls_from_the_sky_and_a_black_one_lies_flat() {
        let made = |game: &str, colour: &str| {
            let json = r#"{"format":1,"move":{"game":"GAME","rate":60,"end":20,"steps":[{"at":0,"to":0,"do":"screen_colour_on","visible":1},
                {"at":0,"to":10,"do":"screen_colour","colour":[COLOUR],"alpha":0.4}]},"files":{}}"#;
            Made::parse(&json.replace("GAME", game).replace("COLOUR", colour)).expect("the made-up tint reads").stage(10., anchor)
        };
        assert!(made("letsgo", "0.1,0,0").falls, "SWORDS DANCE's dark red");
        assert!(!made("letsgo", "0,0,0").falls, "a black");
        assert!(!made("bdsp", "0.1,0,0").falls, "Brilliant Diamond's");
        assert!(!made("letsgo", "0.5,0.3,0.3").falls, "a bright colour");
    }

    /// BUG-5e1a7c8e, WITHDRAW's steps: a dark tint on its way to 0.7 lies flat from its first picture, and the shell is gone in the
    /// picture its user is back.
    #[test]
    fn a_thick_dark_tint_never_falls_on_its_way_and_a_shell_is_gone_when_its_user_is_back() {
        let m = Made::parse(
            r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":135,"steps":[
                {"at":0,"to":0,"do":"screen_colour_on","visible":1},
                {"at":13,"to":37,"do":"screen_colour","colour":[0,0,0.1],"alpha":0.7},
                {"at":20,"to":135,"do":"model","handle":0,"file":"shell"},
                {"at":20,"to":20,"do":"model_place","handle":0,"who":0},
                {"at":60,"to":60,"do":"visible","who":0,"visible":0},
                {"at":133,"to":133,"do":"visible","who":0,"visible":1}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        for frame in [14., 20., 29., 33., 40.] {
            let stage = m.stage(frame, anchor);
            assert!(stage.on_backdrop && !stage.falls, "{frame}: {:?}", stage.tint);
        }
        let shell = m.steps.iter().find(|s| s.what == "model").expect("the shell");
        assert_eq!(m.cut_home(shell), 133.);
    }

    /// BUG-5e1a7cb5: LEECH LIFE's fangs (placed by nobody), a model placed by the foe and one the file runs on past the user's
    /// return all play on. Only one that stood by the user and ends just after it is gone.
    #[test]
    fn a_model_that_stands_in_nobody_s_place_plays_on_when_the_user_is_back() {
        let home = |placed: &str, to: u32| {
            let json = r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":200,"steps":[
                {"at":30,"to":TO,"do":"model","handle":0,"file":"fangs"},PLACED
                {"at":24,"to":24,"do":"visible","who":0,"visible":0},
                {"at":86,"to":86,"do":"visible","who":0,"visible":1}]},"files":{}}"#;
            let m = Made::parse(&json.replace("TO", &to.to_string()).replace("PLACED", placed)).expect("the made-up move reads");
            let model = m.steps.iter().find(|s| s.what == "model").expect("the model");
            m.cut_home(model)
        };
        let by = |who: u32| format!(r#"{{"at":30,"to":30,"do":"model_place","handle":0,"who":{who}}},"#);
        assert_eq!(home("", 129), f32::INFINITY, "placed by nobody");
        assert_eq!(home(&by(1), 88), f32::INFINITY, "placed by the foe");
        assert_eq!(home(&by(0), 90), f32::INFINITY, "the user's, four frames past the return");
        assert_eq!(home(&by(0), 89), 86., "the user's, three frames past it");
    }

    #[test]
    fn a_move_darkens_the_screen_fades_it_and_hides_moves_and_washes_its_pokemon() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":60,"steps":[
                {"at":0,"to":0,"do":"screen_colour_on","visible":1},
                {"at":0,"to":10,"do":"scale","who":0,"scale":[0.5,0.5,0.5]},
                {"at":0,"to":10,"do":"tint","who":1,"colour_from":[1,1,1],"power_from":0,"colour_to":[1,0.5,0],"power_to":0.8},
                {"at":2,"to":6,"do":"screen_colour","colour":[0,0,0],"alpha":0.5},
                {"at":7,"to":7,"do":"visible","who":0,"visible":0},
                {"at":7,"to":7,"do":"visible_others","visible":0},
                {"at":40,"to":40,"do":"visible_others","visible":1},
                {"at":10,"to":14,"do":"fade_out","colour":[255,0,51],"alpha":102},
                {"at":10,"to":20,"do":"move_to","who":0,"toward":1,"node":0,"offset":[0,0,0],"rate":100},
                {"at":16,"to":20,"do":"fade_in","type":0},
                {"at":30,"to":30,"do":"screen_colour_on","visible":0},
                {"at":30,"to":30,"do":"attack_motion","who":0,"motion":41},
                {"at":30,"to":30,"do":"move_back","who":0},
                {"at":40,"to":40,"do":"visible","who":0,"visible":1},
                {"at":40,"to":48,"do":"shake","who":1,"srate":800,"erate":800}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        let at = |f: f32| m.stage(f, anchor);
        assert_eq!((at(4.).tint, at(4.).on_backdrop), ([0., 0., 0., 0.25], true));
        assert_eq!((at(14.).tint, at(14.).on_backdrop), ([1., 0., 0.2, 0.4], false));
        assert_eq!((at(20.).tint[3], at(20.).on_backdrop), (0.5, true));
        assert_eq!(at(30.).tint[3], 0.);
        assert_eq!((at(6.).visible, at(7.).visible, at(40.).visible), ([true, true], [false, true], [true, true]));
        assert_eq!((at(6.).others, at(7.).others, at(40.).others), (true, false, true));
        assert_eq!(at(5.).scale[0], [0.75; 3]);
        assert_eq!(at(10.).wash[1], [1., 0.5, 0., 0.8]);
        assert!((at(15.).offset[0][2] + 1.5).abs() < 1e-4 && at(15.).offset[0][1] == 0. && at(30.).offset[0] == [0.; 3]);
        assert!((at(40.).offset[1][0].abs() - 0.05).abs() < 1e-4 && at(48.).offset[1] == [0.; 3]);
        assert!((m.attack_secs(0) - 0.5).abs() < 1e-4);
    }

    #[test]
    fn a_move_sets_the_pace_of_a_pokemons_clip() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":60,"steps":[
                {"at":10,"to":10,"do":"motion_speed","who":0,"speed":0.25},
                {"at":20,"to":20,"do":"motion_speed","who":1,"speed":0},
                {"at":30,"to":30,"do":"motion_speed","who":0,"speed":1}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        assert_eq!(m.stage(0., anchor).speed, [1., 1.]);
        assert_eq!(m.stage(20., anchor).speed, [0.25, 0.]);
        assert_eq!(m.stage(30., anchor).speed, [1., 0.]);
    }

    #[test]
    fn a_position_step_moves_a_handle_on_from_where_it_stands_or_to_a_spot_in_the_field() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":60,"steps":[
                {"at":0,"to":50,"do":"model","handle":1,"file":"m"},
                {"at":0,"to":0,"do":"model_place","handle":1,"who":1,"node":2,"pos":[0,0,0]},
                {"at":10,"to":20,"do":"model_move","handle":1,"pos":[0,100,50],"relative":1},
                {"at":30,"to":30,"do":"model_move","handle":1,"pos":[0,0,100]}]},"files":{},"models":{"m":"models/m.glb"}}"#,
        )
        .expect("the made-up move reads");
        let at = |frame: f32| m.models(frame, anchor)[0].pos;
        assert_eq!(at(0.), [0., 1., -2.]);
        assert_eq!(at(15.), [0., 1.5, -1.75]);
        assert_eq!(at(20.), [0., 2., -1.5]);
        // The field's middle is z -0.5 and the user faces -z.
        assert!(at(30.).iter().zip([0., 1., -1.5]).all(|(a, b)| (a - b).abs() < 1e-5), "{:?}", at(30.));
    }

    #[test]
    fn a_move_turns_a_pokemon_and_hides_the_trainers() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":90,"steps":[
                {"at":0,"to":10,"do":"turn","who":0,"rot":[0,90,0]},
                {"at":20,"to":20,"do":"turn","who":0,"rot":[0,90,10],"relative":1},
                {"at":25,"to":25,"do":"trainers","visible":0},
                {"at":30,"to":30,"do":"turn","who":0,"rot":[0,0,0]},
                {"at":40,"to":40,"do":"trainers","visible":1}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        let near = |got: [f32; 3], degrees: [f32; 3]| assert!(got.iter().zip(degrees).all(|(a, b)| (a - b.to_radians()).abs() < 1e-5), "{got:?}");
        near(m.stage(5., anchor).turn[0], [0., 45., 0.]);
        near(m.stage(20., anchor).turn[0], [0., 180., 10.]);
        near(m.stage(20., anchor).turn[1], [0., 0., 0.]);
        near(m.stage(35., anchor).turn[0], [0., 0., 0.]);
        assert!(m.stage(20., anchor).trainers && !m.stage(30., anchor).trainers && m.stage(40., anchor).trainers);
    }

    #[test]
    fn a_move_hides_the_health_boxes_one_side_or_all() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":90,"steps":[
                {"at":10,"to":10,"do":"gauges","visible":0},
                {"at":20,"to":20,"do":"gauge","who":1,"visible":1},
                {"at":30,"to":30,"do":"gauges","visible":1},
                {"at":40,"to":40,"do":"gauge","who":0,"visible":0}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        let seen = |f| {
            let s = m.stage(f, anchor);
            (s.boxes, s.other_boxes)
        };
        assert_eq!(seen(0.), ([true, true], true));
        assert_eq!(seen(10.), ([false, false], false));
        assert_eq!(seen(20.), ([false, true], false));
        assert_eq!(seen(30.), ([true, true], true));
        assert_eq!(seen(40.), ([false, true], true));
    }

    #[test]
    fn a_move_plays_the_pokemons_hurt_and_wait_clips_at_its_own_frames() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":90,"steps":[
                {"at":9,"to":9,"do":"motion","who":1,"motion":16},
                {"at":12,"to":12,"do":"knock_back","who":1},
                {"at":30,"to":30,"do":"motion","who":1,"motion":0},
                {"at":40,"to":40,"do":"motion","who":0,"motion":7},
                {"at":60,"to":60,"do":"knock_back","who":1}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        // (which step it was, so a second hurt plays again; hurt or not)
        assert_eq!(m.clips(0, 5.), [None, None]);
        assert_eq!(m.clips(0, 10.)[1], Some((0, Asked::Hurt)));
        assert_eq!(m.clips(0, 20.)[1], Some((1, Asked::Hurt)));
        assert_eq!(m.clips(0, 35.)[1], Some((2, Asked::Wait)));
        assert_eq!(m.clips(0, 70.), [None, Some((4, Asked::Hurt))]);
        assert!(m.hurts_target(0));
        // The move lands at the target's own hurt clip.
        assert!((m.hit_secs(0) - 0.3).abs() < 1e-5);
        let none = Made::parse(r#"{"format":1,"move":{"rate":30,"end":90,"steps":[]},"files":{}}"#).expect("reads");
        assert!(!none.hurts_target(0));
    }

    /// Clip 12 is the body's special attack: FLATTER asks it of the target at frame 7, MIRROR COAT of the user.
    #[test]
    fn a_move_asks_clip_twelve_of_its_user_or_its_target() {
        for (who, at) in [(0usize, 29.), (1, 7.)] {
            let m = Made::parse(&format!(r#"{{"format":1,"move":{{"rate":30,"end":90,"steps":[{{"at":{at},"to":{at},"do":"motion","who":{who},"motion":12}}]}},"files":{{}}}}"#)).expect("reads");
            assert_eq!(m.clips(0, at - 1.), [None, None], "{who}");
            assert_eq!(m.clips(0, at)[who], Some((0, Asked::Special)), "{who}");
            assert!(!m.hurts_target(0));
        }
    }

    /// The user's motion 8 (Take Down's, ahead of its dash) is its run, until its last move from there ends. That 8 is the run is a
    /// reading of the number.
    #[test]
    fn the_users_motion_8_runs_it_until_its_dash_is_over() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":130,"steps":[
                {"at":6,"to":6,"do":"motion","who":0,"motion":8},
                {"at":9,"to":23,"do":"move_to","who":0},
                {"at":30,"to":48,"do":"move_to","who":0},
                {"at":50,"to":60,"do":"move_to","who":1},
                {"at":90,"to":90,"do":"motion","who":1,"motion":8}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        assert_eq!(m.run(0, 3.), None);
        // (which step, and for how many seconds)
        assert_eq!(m.run(0, 6.), Some((0, 0.7)));
        assert_eq!(m.run(0, 100.), Some((0, 0.7)));
        // It is no hurt and no wait.
        assert_eq!(m.clips(0, 100.), [None, None]);
    }

    /// BUG (films-tailwhip-rattata-125.jpg, D-2350): TAIL WHIP's up, up and down sum to nothing, each from where the body is.
    #[test]
    fn a_body_moved_toward_itself_goes_from_where_it_stands() {
        let m = Made::parse(r#"{"format":1,"move":{"rate":60,"end":90,"steps":[
            {"at":6,"to":20,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,30,0]},
            {"at":21,"to":27,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,5,0]},
            {"at":34,"to":50,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,-35,0]}]},"files":{}}"#)
            .expect("the made-up move reads");
        let anchor = |who: usize, _: u32| Anchor { pos: [0., 0., if who == 0 { 1. } else { -2. }], yaw: 0. };
        for frame in 0..90 {
            let up = m.stage(frame as f32, anchor).offset[0][1];
            assert!((-1e-4..=0.3501).contains(&up), "frame {frame}: {up}");
        }
        assert!((m.stage(30., anchor).offset[0][1] - 0.35).abs() < 1e-4);
        assert!(m.stage(60., anchor).offset[0][1].abs() < 1e-4);
    }

    /// BUG-5e1a7bb2 (design/move-easings-1231.md), FLY: the step at 44 is one metre up and two back from where he hangs at six, not a
    /// drop to one metre: he rises fast, hangs, and falls with the file's own `move_to` at 99; the sky shot keeps its height.
    #[test]
    fn a_spot_from_where_the_body_stands_is_counted_from_there() {
        let m = Made::parse(r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":188,"steps":[
            {"at":0,"to":0,"do":"move_pos","who":0,"pos":[0,600,0]},
            {"at":0,"to":0,"do":"float","who":0,"on":1},
            {"at":22,"to":22,"do":"camera_to","who":0,"node":15,"pos":[80,-150,500],"look":[0,-150,0],"fov":30,"rate":100,"by_size":1},
            {"at":22,"to":45,"do":"camera_to","who":0,"node":15,"pos":[80,-50,500],"look":[0,0,0],"fov":30,"rate":120,"ease":8,"by_size":1},
            {"at":44,"to":108,"do":"move_pos","who":0,"pos":[0,100,-200],"relative":1,"ease":11},
            {"at":45,"to":82,"do":"camera_to","who":0,"node":15,"pos":[300,-50,500],"look":[0,0,0],"fov":30,"rate":100,"ease":8,"by_size":1},
            {"at":99,"to":127,"do":"move_to","who":0,"toward":1,"node":0,"offset":[0,0,-400],"rate":80,"ease":0,"axes":[0,1,1]}]},"files":{}}"#)
            .expect("the made-up move reads");
        let anchor = |who: usize, _: u32| Anchor { pos: [0., 0., if who == 0 { 1. } else { -2. }], yaw: 0. };
        let y = |frame: f32| m.stage(frame, anchor).offset[0][1];
        for (frame, high) in [(44., 6.), (60., 6.68), (80., 6.96), (98., 7.)] {
            assert!((y(frame) - high).abs() < 0.02, "{frame}: {} for {high}", y(frame));
        }
        assert!((22..=98).all(|f| y(f as f32) > 5.99), "never under its six on the way");
        assert!((y(113.) - 3.5).abs() < 0.05, "then the file's own fall, half way: {}", y(113.));
        for frame in [30., 50., 80.] {
            assert!((m.camera(frame).lift[1] - 6.).abs() < 0.05, "{frame}: {:?}", m.camera(frame).lift);
        }
    }

    /// AGILITY's swings go each from where the body is and add to nothing; two of one frame are two settings (ROAR's sides) and are
    /// not added: the later one plays.
    #[test]
    fn spots_from_the_body_follow_one_another_and_two_of_one_frame_are_not_added() {
        let m = Made::parse(r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":200,"steps":[
            {"at":40,"to":49,"do":"move_pos","who":0,"pos":[50,0,0],"relative":1},
            {"at":50,"to":61,"do":"move_pos","who":0,"pos":[-100,0,0],"relative":1},
            {"at":62,"to":69,"do":"move_pos","who":0,"pos":[100,0,0],"relative":1},
            {"at":70,"to":77,"do":"move_pos","who":0,"pos":[-50,0,0],"relative":1},
            {"at":104,"to":125,"do":"move_pos","who":1,"pos":[-1500,0,900],"relative":1,"ease":9},
            {"at":104,"to":125,"do":"move_pos","who":1,"pos":[1500,0,-900],"relative":1,"ease":9}]},"files":{}}"#)
            .expect("the made-up move reads");
        let anchor = |who: usize, _: u32| Anchor { pos: [0., 0., if who == 0 { 1. } else { -2. }], yaw: 0. };
        for (frame, x) in [(49., 0.5), (61., -0.5), (69., 0.5), (77., 0.)] {
            let at = m.stage(frame, anchor).offset[0][0];
            assert!((at - x).abs() < 1e-3, "{frame}: {at} for {x}");
        }
        assert!((40..=80).all(|f| m.stage(f as f32, anchor).offset[0][0].abs() < 0.501));
        let foe = m.stage(125., anchor).offset[1];
        assert!((foe[0] - 15.).abs() < 1e-3 && (foe[2] + 9.).abs() < 1e-3, "the later one, not their sum: {foe:?}");
    }

    /// BODY SLAM's steps: up, onto the foe, and up again from there (D-2350).
    #[test]
    fn a_step_of_its_own_after_one_to_the_foe_goes_on_from_the_foe() {
        let m = Made::parse(r#"{"format":1,"move":{"rate":60,"end":181,"steps":[
            {"at":34,"to":34,"do":"float","who":0,"on":1},
            {"at":34,"to":49,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,800,0]},
            {"at":51,"to":77,"do":"move_to","who":0,"toward":1,"node":0,"offset":[0,0,0]},
            {"at":132,"to":146,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,400,0]},
            {"at":181,"to":181,"do":"move_back","who":0}]},"files":{}}"#)
            .expect("the made-up move reads");
        let anchor = |who: usize, _: u32| Anchor { pos: [0., 0., if who == 0 { 1. } else { -2. }], yaw: 0. };
        assert!((m.stage(49., anchor).offset[0][1] - 8.).abs() < 1e-3);
        let at = m.stage(146., anchor).offset[0];
        assert!((at[1] - 4.).abs() < 1e-3 && (at[2] + 3.).abs() < 1e-3, "over the foe, {at:?}");
        assert_eq!(m.stage(181., anchor).offset[0], [0.; 3]);
    }

    #[test]
    fn two_moves_of_one_body_each_go_along_their_own_axes() {
        // A jump: one step along the ground, one up, at once. The second leaves the first's way alone.
        let m = Made::parse(r#"{"format":1,"move":{"rate":30,"end":90,"steps":[{"at":0,"to":0,"do":"float","who":0,"on":1},
            {"at":10,"to":20,"do":"move_to","who":0,"toward":1,"node":0,"offset":[0,0,0],"rate":100,"axes":[1,0,1]},
            {"at":10,"to":20,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,100,0],"rate":100,"axes":[0,1,0]}]},"files":{}}"#)
            .expect("the made-up move reads");
        let anchor = |who: usize, _: u32| Anchor { pos: [0., 0., if who == 0 { 1. } else { -2. }], yaw: 0. };
        let at = m.stage(30., anchor).offset[0];
        assert!(at[1] > 0.5 && (at[2] + 3.).abs() < 1e-4, "{at:?}");
    }

    #[test]
    fn a_turn_to_face_runs_by_its_steps_ease() {
        let m = Made::parse(r#"{"format":1,"move":{"rate":30,"end":90,"steps":[{"at":10,"to":20,"do":"turn_to","who":0,"toward":1,"ease":7}]},"files":{}}"#)
            .expect("the made-up move reads");
        let aside = |who: usize, _: u32| {
            if who == 0 { Anchor { pos: [0., 1., 1.], yaw: std::f32::consts::PI } } else { Anchor { pos: [3., 1., -2.], yaw: 0. } }
        };
        // Ease 7 runs slow first: half way through its time it has turned an eighth of the way, not half of it.
        assert!((m.stage(15., aside).turn[0][1] + std::f32::consts::FRAC_PI_4 / 8.).abs() < 1e-5);
    }

    #[test]
    fn a_pokemon_turns_to_face_the_one_its_step_names_from_where_it_stands() {
        let m = Made::parse(r#"{"format":1,"move":{"rate":30,"end":90,"steps":[{"at":10,"to":20,"do":"turn_to","who":0,"toward":1}]},"files":{}}"#)
            .expect("the made-up move reads");
        // Across from each other, as in a single battle, it already faces the other.
        assert!(m.stage(30., anchor).turn[0][1].abs() < 1e-5);
        // A target off to one side, as in a double battle: the user turns an eighth of a round its way, over the step's frames.
        let aside = |who: usize, _: u32| {
            if who == 0 { Anchor { pos: [0., 1., 1.], yaw: std::f32::consts::PI } } else { Anchor { pos: [3., 1., -2.], yaw: 0. } }
        };
        let eighth = std::f32::consts::FRAC_PI_4;
        assert!((m.stage(15., aside).turn[0][1] + eighth / 2.).abs() < 1e-5);
        assert!((m.stage(30., aside).turn[0][1] + eighth).abs() < 1e-5);
        assert_eq!(m.stage(30., aside).turn[1], [0.; 3]);
        // A look on the user alone has both on one spot: it keeps facing as it does.
        let itself = |_: usize, _: u32| Anchor { pos: [0., 1., 1.], yaw: std::f32::consts::PI };
        assert!(m.stage(30., itself).turn[0][1].abs() < 1e-5);
        // It faces where the other is by then: one that has run past it is behind, and it turns right round.
        let past = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":90,"steps":[
                {"at":0,"to":0,"do":"turn","who":0,"rot":[0,90,0]},
                {"at":5,"to":5,"do":"move_pos","who":1,"pos":[0,0,600]},
                {"at":10,"to":10,"do":"turn_to","who":0,"toward":1}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        let turned = past.stage(30., anchor).turn[0][1];
        assert!((turned.abs() - std::f32::consts::PI).abs() < 1e-4, "{turned}");
    }

    /// A turn to the special spot 1 is a turn to the other side, the user's and the target's alike; another spot is not known.
    #[test]
    fn a_special_turn_to_spot_one_faces_the_other_side() {
        let aside = |who: usize, _: u32| {
            if who == 0 { Anchor { pos: [0., 1., 1.], yaw: std::f32::consts::PI } } else { Anchor { pos: [3., 1., -2.], yaw: 0. } }
        };
        let turn = |who: u32, spot: u32| {
            let text = format!(r#"{{"format":1,"move":{{"rate":30,"end":90,"steps":[{{"at":0,"to":0,"do":"turn_special","who":{who},"spot":{spot}}}]}},"files":{{}}}}"#);
            Made::parse(&text).expect("the made-up move reads").stage(30., aside).turn[who as usize][1]
        };
        assert!((turn(0, 1) + std::f32::consts::FRAC_PI_4).abs() < 1e-5);
        assert!((turn(1, 1) + std::f32::consts::FRAC_PI_4).abs() < 1e-5);
        // Spot 2 is between the two (as a camera's and a particle's spot 2 are): the way to it is the way to the other. ICY WIND,
        // BOOMBURST and VENOM DRENCH ask it. Spot 0, the body's own place, turns nothing.
        assert!((turn(0, 2) - turn(0, 1)).abs() < 1e-5);
        assert!(turn(0, 0).abs() < 1e-5);
    }

    /// STEALTH ROCK's rocks: told to drift 50 up from frame 20 to 40, each particle is that far higher by the end and half as far half way.
    #[test]
    fn a_set_told_to_drift_takes_its_particles_up_over_the_steps_frames() {
        let made = |step: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":200,"steps":[{{"at":0,"to":100,"do":"particle","handle":1,"file":"f"}},{step}
                  {{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}}]}},
                  "files":{{"f":[{{"count":1,"every":10,"duration":1,"life":100,"size":[50,50,50]}}]}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let anchor = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
        let (still, drifting) = (made(""), made(r#"{"at":20,"to":40,"do":"particle_drift","handle":1,"rise":50},"#));
        let up = |frame: f32| drifting.sprites(frame, anchor)[0].pos[1] - still.sprites(frame, anchor)[0].pos[1];
        assert!(up(10.).abs() < 1e-6 && (up(30.) - 0.25).abs() < 1e-5 && (up(60.) - 0.5).abs() < 1e-5, "{} {} {}", up(10.), up(30.), up(60.));
        let fast = made(r#"{"at":20,"to":40,"do":"particle_drift","handle":1,"rise":50,"ease":8},"#);
        let up = |frame: f32| fast.sprites(frame, anchor)[0].pos[1] - still.sprites(frame, anchor)[0].pos[1];
        assert!((up(30.) - 0.4375).abs() < 1e-5, "by its ease number: {}", up(30.));
    }

    /// SPIKE CANNON's spike (spike-cannon-spike-on-end): a cone with its tip up, its place 100 under its set, and the set told
    /// to turn itself. Let's Go's lies level, point first: the set lays its own up along its way, and keeps it once there.
    #[test]
    fn a_lets_go_set_told_to_turn_itself_lays_its_up_along_its_way() {
        let m = Made::parse(
            r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":200,"steps":[{"at":0,"to":100,"do":"particle","handle":1,"file":"f"},
              {"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]},
              {"at":0,"to":16,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,0]},
              {"at":0,"to":0,"do":"particle_auto_turn","handle":1,"on":1}]},
              "files":{"f":[{"count":1,"every":100,"duration":1,"life":100,"size":[1,1,1],"draw":"own","follows":true,"path":[[0,0,-100,0]],"turn3":[[0,0],[3.1416,0],[0,0]],"mesh":{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}}]}}"#,
        )
        .expect("the made-up move reads");
        // The user stands at z 1 and the target at z -2, both 1 m up: the way is level, toward -z.
        for frame in [8., 40.] {
            let s = m.sprites(frame, anchor).remove(0);
            let [x, y, z] = s.turn3.expect("a mesh turned as its set is");
            let tip = tilted(tilted(tilted([0., 1., 0.], [0., 0., z]), [x, 0., 0.]), [0., y, 0.]);
            assert!(tip[2] < -0.99, "at {frame}: the tip points along the way: {tip:?}");
            assert!((s.pos[1] - 1.).abs() < 1e-3, "at {frame}: its place is behind the set, not under it: {:?}", s.pos);
        }
        assert!((m.sprites(40., anchor)[0].pos[2] - -1.).abs() < 1e-3, "a metre short of the target, its tip on it");
    }

    /// SPIKE CANNON's arcs and star ring (BUG-5e1a7cc0): flat cards in the set that is laid along its way stand with it, facing
    /// along the flight; left level they showed as nothing.
    #[test]
    fn a_flat_card_of_a_set_laid_along_its_way_stands_with_it() {
        let m = Made::parse(
            r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":200,"steps":[{"at":0,"to":100,"do":"particle","handle":1,"file":"f"},
              {"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]},
              {"at":0,"to":16,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,0]},
              {"at":0,"to":0,"do":"particle_auto_turn","handle":1,"on":1}]},
              "files":{"f":[{"count":1,"every":100,"duration":1,"life":100,"size":[100,100,100],"draw":"flat","follows":true}]}}"#,
        )
        .expect("the made-up move reads");
        let s = m.sprites(8., anchor).remove(0);
        let [x, y, z] = s.turn3.expect("a card turned as its set is");
        let faces = tilted(tilted(tilted([0., 0., 1.], [0., 0., z]), [x, 0., 0.]), [0., y, 0.]);
        assert!(faces[2].abs() > 0.99, "the card faces along the way, not up: {faces:?}");
    }

    /// An emitter told to turn itself faces the way it is travelling, so what it pushes out goes that way; standing, it keeps its place's way.
    #[test]
    fn a_particle_told_to_turn_itself_faces_the_way_it_travels() {
        let made = |step: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":200,"steps":[{{"at":0,"to":100,"do":"particle","handle":1,"file":"f"}},
                  {{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}},{step}
                  {{"at":0,"to":40,"do":"particle_move","handle":1,"pos":[400,0,0],"relative":0}}]}},
                  "files":{{"f":[{{"count":1,"every":10,"duration":40,"life":100,"size":[50,50,50],"push":10,"direction":[0,1,0],"follows":true}}]}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let plain = made("").sprites(20., anchor)[0].pos;
        let turning = made(r#"{"at":0,"to":0,"do":"particle_auto_turn","handle":1,"on":1},"#).sprites(20., anchor)[0].pos;
        // The emitter travels sideways (the field is turned as the user is, so its +x is the world's -x): what it pushes up goes that way,
        // no longer up.
        assert!(turning[0] < plain[0] - 0.5 && turning[1] < plain[1] - 0.5, "{plain:?} {turning:?}");
    }

    /// DRAGON PULSE's last burst goes with a model that has no place of its own, only the target's point to go with: it was drawn
    /// on the user.
    #[test]
    fn a_model_that_goes_with_a_pokemons_point_stands_there_and_stays_when_let_go() {
        let made = |who: usize, node: u32, down: f32| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":60,"end":250,"steps":[
                {{"at":113,"to":250,"do":"model","handle":0,"file":"m"}},
                {{"at":113,"to":113,"do":"model_follow","handle":0,"on":1,"who":{who},"node":{node},"offset":[0,{down},0]}},
                {{"at":116,"to":116,"do":"model_follow","handle":0,"on":0,"who":{who},"node":{node},"offset":[0,{down},0]}},
                {{"at":191,"to":250,"do":"particle","handle":6,"file":"f"}},
                {{"at":191,"to":250,"do":"particle_follow_model","handle":6,"model":0,"on_pos":1,"offset":[0,0,0]}}]}},
              "files":{{"f":[{{"count":1,"every":10,"duration":40,"life":100,"size":[50,50,50],"follows":true}}]}},"models":{{"m":"m.glb"}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 0.001);
        let points = |who: usize, _: u32| if who == 0 { Anchor { pos: [0., 0., 1.], yaw: 0. } } else { Anchor { pos: [0., 0.5, -2.], yaw: 0. } };
        let on_target = made(1, 5, 0.);
        assert!(near(on_target.models(120., points)[0].pos, [0., 0.5, -2.]));
        assert!(near(on_target.sprites(200., points)[0].pos, [0., 0.5, -2.]));
        let under = made(0, 0, -3.5);
        assert!(near(under.models(120., points)[0].pos, [0., -3.5 * UNIT, 1.]));
    }

    /// A particle system sent to an effect model stands where that model stands at that frame, and stays there.
    #[test]
    fn a_particle_sent_to_a_model_stands_where_the_model_does() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":200,"steps":[
                {"at":0,"to":100,"do":"model","handle":19,"file":"m"},
                {"at":0,"to":0,"do":"model_place","handle":19,"who":1,"node":2,"pos":[0,0,0]},
                {"at":0,"to":100,"do":"particle","handle":1,"file":"f"},
                {"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]},
                {"at":10,"to":10,"do":"particle_to_model","handle":1,"model":19},
                {"at":20,"to":20,"do":"model_move","handle":19,"pos":[900,0,0],"relative":0}]},
              "files":{"f":[{"count":1,"every":10,"duration":40,"life":100,"size":[50,50,50],"follows":true}]},"models":{"m":"m.glb"}}"#,
        )
        .expect("the made-up move reads");
        let at = |f: f32| m.sprites(f, anchor)[0].pos;
        assert!((at(5.)[2] - 1.).abs() < 1e-4, "at the user first");
        assert!((at(15.)[2] + 2.).abs() < 1e-4 && (at(30.)[2] + 2.).abs() < 1e-4 && at(30.)[0].abs() < 1e-4, "{:?}", at(30.));
    }

    /// A particle that goes with a model is at the model's place as the model moves, `offset` beside it, and grows with it where
    /// its step says so; without the place bit it stays where it was put.
    #[test]
    fn a_particle_that_goes_with_a_model_moves_and_grows_with_it() {
        let made = |on_pos: i32, on_scale: i32| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":200,"steps":[
                {{"at":0,"to":100,"do":"model","handle":19,"file":"m"}},
                {{"at":0,"to":0,"do":"model_place","handle":19,"who":1,"node":2,"pos":[0,0,0]}},
                {{"at":0,"to":0,"do":"model_scale","handle":19,"scale":[2,2,2]}},
                {{"at":0,"to":100,"do":"particle","handle":1,"file":"f"}},
                {{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}},
                {{"at":0,"to":100,"do":"particle_follow_model","handle":1,"model":19,"on_pos":{on_pos},"on_turn":0,"on_scale":{on_scale},"offset":[0,0,0]}},
                {{"at":20,"to":20,"do":"model_move","handle":19,"pos":[900,0,0],"relative":0}}]}},
              "files":{{"f":[{{"count":1,"every":10,"duration":40,"life":100,"size":[50,50,50],"follows":true}}]}},"models":{{"m":"m.glb"}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let (with, without) = (made(1, 1), made(0, 0));
        let at = |m: &Made, f: f32| m.sprites(f, anchor)[0].clone();
        assert!((at(&with, 5.).pos[2] + 2.).abs() < 1e-4, "at the model from the first frame");
        assert!((at(&with, 30.).pos[0] - at(&without, 30.).pos[0]).abs() > 1., "it has gone where the model went");
        assert!((at(&without, 30.).pos[2] - 1.).abs() < 1e-4, "stays at the user");
        assert!((at(&with, 30.).size[0] - 2. * at(&without, 30.).size[0]).abs() < 1e-4);
    }

    /// SOLAR BEAM's beam goes with a point that is not drawn, 40 degrees tipped and 10 to one side of it (words 15 to 17 of its
    /// follow record): the player took the point's place and facing alone, and the beam left level (BUG-5e1a7bf7).
    /// BUG-5e1a7c94: a part with the follow word 2 goes with its set's middle and takes its size of now; its turn and its offset
    /// about the middle stay as born (by the parts' own programs). It was played as word 0.
    #[test]
    fn a_part_that_takes_the_place_alone_keeps_its_turn_and_offset_as_born() {
        let made = |more: &str, push: u8, changed: bool| {
            let then = if changed {
                r#",{"at":10,"to":10,"do":"particle_scale","handle":1,"scale":[3,3,3]},{"at":10,"to":10,"do":"particle_turn","handle":1,"rot":[90,0,0]},{"at":10,"to":10,"do":"particle_move","handle":1,"pos":[300,0,0],"relative":1}"#
            } else {
                ""
            };
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":100,"steps":[
                {{"at":0,"to":100,"do":"particle","handle":1,"file":"f"}},
                {{"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,0]}}{then}]}},
              "files":{{"f":[{{"count":1,"every":100,"duration":1,"life":60,"size":[50,50,50],"follows":true,"direction":[0,0,1],"push":{push},"draw":"own","plane":[0.3,0,0]{more}}}]}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let one = |more: &str, changed: bool| made(more, 5, changed).sprites(20., anchor)[0].clone();
        let alone = r#","place_only":true"#;
        let (born, now) = (one(alone, false), one(alone, true));
        // (a part with no speed of its own stands at its set's middle)
        let middle = |changed: bool| made("", 0, changed).sprites(20., anchor)[0].pos;
        let moved: [f32; 3] = std::array::from_fn(|a| now.pos[a] - born.pos[a]);
        let set: [f32; 3] = std::array::from_fn(|a| middle(true)[a] - middle(false)[a]);
        assert!(set.iter().map(|v| v.abs()).sum::<f32>() > 1., "the set moved: {set:?}");
        assert!((0..3).all(|a| (moved[a] - set[a]).abs() < 1e-4), "its middle with the set, its offset as born: {moved:?} {set:?}");
        assert!((now.size[0] - 3. * born.size[0]).abs() < 1e-5, "as large as the set is now");
        assert_eq!(now.turn3, born.turn3, "turned as born");
        let all = one("", true);
        assert!((0..3).any(|a| (all.pos[a] - now.pos[a]).abs() > 0.05) && all.turn3 != born.turn3, "word 0 takes both");
    }

    /// BUG-5e1a7c98: a card born on a joint that gives its turn lies as the joint does then (BONEMERANG's rings tumble with the
    /// bone); they lay as the model faced. The joint's turn is told in the model, so it turns with the model's facing.
    #[test]
    fn a_card_takes_the_turn_of_the_joint_it_hangs_on() {
        let quarter = std::f32::consts::FRAC_1_SQRT_2;
        let long = |on_turn: i32, joint: bool, yaw: f32| {
            let point_turn = if joint { format!(r#","point_turn":[[{quarter},0,0,{quarter}]]"#) } else { String::new() };
            let made = Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":100,"steps":[
                {{"at":0,"to":100,"do":"model","handle":19,"file":"m"}},
                {{"at":0,"to":0,"do":"model_place","handle":19,"who":0,"node":2,"pos":[0,0,0]}},
                {{"at":0,"to":100,"do":"particle","handle":1,"file":"f"}},
                {{"at":0,"to":100,"do":"particle_follow_model","handle":1,"model":19,"on_pos":1,"on_turn":{on_turn},"offset":[0,0,0]{point_turn}}}]}},
              "files":{{"f":[{{"count":1,"every":100,"duration":1,"life":60,"size":[50,50,50],"follows":true,"draw":"own","plane":[0.3,0,0]}}]}},"models":{{"m":"m.glb"}}}}"#
            ))
            .expect("the made-up move reads");
            let turn = made.sprites(5., |_, _| Anchor { pos: [0.; 3], yaw }).remove(0).turn3.expect("a card of its own plane");
            tilted([0., 1., 0.], turn)
        };
        for yaw in [0., 1.2] {
            let (level, turned) = (long(1, false, yaw), long(1, true, yaw));
            // a quarter about the model's x, the model faced `yaw`
            let back = tilted(level, [0., -yaw, 0.]);
            let want = tilted([back[0], -back[2], back[1]], [0., yaw, 0.]);
            assert!((0..3).all(|a| (turned[a] - want[a]).abs() < 1e-4), "yaw {yaw}: {turned:?}, wanted {want:?} of {level:?}");
            assert_eq!(long(0, true, yaw), long(0, false, yaw), "a follow that takes no turn takes none of the joint's");
        }
    }

    #[test]
    fn a_followers_own_turn_tips_its_set() {
        let made = |on_turn: i32, follow: &str, turn: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":100,"steps":[
                {{"at":0,"to":100,"do":"model","handle":19,"file":"m"}},
                {{"at":0,"to":0,"do":"model_place","handle":19,"who":0,"node":2,"pos":[0,0,0]}},
                {{"at":0,"to":100,"do":"particle","handle":1,"file":"f"}},
                {{"at":0,"to":100,"do":"particle_follow_model","handle":1,"model":19,"on_pos":1,"on_turn":{on_turn},"offset":[0,0,0]{follow}}}{turn}]}},
              "files":{{"f":[{{"count":1,"every":100,"duration":1,"life":60,"size":[50,50,50],"follows":true,"path":[[0,0,0,300]]}}]}},"models":{{"m":"m.glb"}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let by = r#","turn":[40,-10,0]"#;
        let told = r#",{"at":0,"to":0,"do":"particle_turn","handle":1,"rot":[40,-10,0]}"#;
        let at = |m: &Made| m.sprites(5., anchor)[0].pos;
        let (own, as_told, level) = (at(&made(1, by, "")), at(&made(1, "", told)), at(&made(1, "", "")));
        assert!((0..3).all(|i| (own[i] - as_told[i]).abs() < 1e-4), "{own:?} {as_told:?}");
        assert!(own[1] < level[1] - 1., "{own:?} under {level:?}");
        assert_eq!(at(&made(0, by, "")), at(&made(0, "", "")), "a follow that takes no turn takes none of its own either");
    }

    /// A mesh lying flat in a set tipped out of the level tips with it: SOLAR BEAM's rings round the foe lay level and showed edge
    /// on (BUG-5e1a7bf7).
    #[test]
    fn a_flat_mesh_tips_with_its_set() {
        let made = |turn: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":100,"steps":[
                {{"at":0,"to":100,"do":"particle","handle":1,"file":"f"}},
                {{"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,0]}}{turn}]}},
              "files":{{"f":[{{"count":1,"every":100,"duration":1,"life":60,"size":[100,100,100],"draw":"flat",
                "mesh":{{"pos":[[50,0,0],[0,0,50],[-50,0,0],[0,0,-50]],"uv":[[0,0],[1,0],[1,1],[0,1]],"tris":[0,1,2,0,2,3]}}}}]}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let level = made("").sprites(2., anchor)[0].clone();
        assert!(level.turn3.is_none_or(|[x, _, z]| x == 0. && z == 0.), "{:?}", level.turn3);
        let tipped = made(r#",{"at":0,"to":0,"do":"particle_turn","handle":1,"rot":[135,0,0]}"#).sprites(2., anchor)[0].clone();
        // (the mesh lies level in its file; a quarter turn stands it on the set's z, and the set's 135 takes it from there)
        let [x, _, z] = tipped.turn3.expect("the set's turn");
        assert!((x - 45f32.to_radians()).abs() < 1e-4 && z.abs() < 1e-4, "{:?}", tipped.turn3);
    }

    /// SOLAR BEAM's two rings after the hit (BUG-5e1a7bf7): spinning, each about its own upright, they lie one inside the other
    /// on their set's slant; spun about the way they faced, each tipped its own way and they crossed.
    #[test]
    fn spinning_flat_meshes_of_a_tipped_set_lie_in_one_plane() {
        let made = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":100,"steps":[
            {"at":0,"to":100,"do":"particle","handle":1,"file":"f"},
            {"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,0]},
            {"at":0,"to":0,"do":"particle_turn","handle":1,"rot":[135,0,0]}]},
          "files":{"f":[{"count":1,"every":4,"duration":6,"life":60,"size":[100,100,100],"draw":"flat","spin":0.1222,"turn3":[[0,0],[0,0],[0,0]],
            "mesh":{"pos":[[50,0,0],[0,0,50],[-50,0,0],[0,0,-50]],"uv":[[0,0],[1,0],[1,1],[0,1]],"tris":[0,1,2,0,2,3]}}]}}"#,
        )
        .expect("the made-up move reads");
        let faces: Vec<[f32; 3]> = made.sprites(20., anchor).iter().map(|s| {
            let [x, y, z] = s.turn3.expect("the set's turn");
            tilted(tilted(tilted([0., 1., 0.], [0., 0., z]), [x, 0., 0.]), [0., y, 0.])
        }).collect();
        assert!(faces.len() == 2 && (0..3).all(|i| (faces[0][i] - faces[1][i]).abs() < 1e-3), "the rings face {faces:?}");
        // and round the beam, which runs along the set's own z: their axis is that line
        let beam = tilted([0., 0., 1.], [135f32.to_radians(), 0., 0.]);
        assert!((0..3).map(|i| faces[0][i] * beam[i]).sum::<f32>().abs() > 0.999, "the rings face {faces:?}, the beam runs {beam:?}");
    }

    /// WITHDRAW's ring (BUG-5e1a7c8d): a flat mesh modelled in the upright plane, stand byte 4, not born turned, lies flat; one
    /// modelled in the ground's plane lies as it is.
    #[test]
    fn a_flat_mesh_modelled_upright_is_laid_down_born_turned_or_not() {
        let made = |pos: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":100,"steps":[
                {{"at":0,"to":100,"do":"particle","handle":1,"file":"f"}},
                {{"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,0]}}]}},
              "files":{{"f":[{{"count":1,"every":100,"duration":1,"life":60,"size":[100,100,100],"draw":"flat",
                "mesh":{{"pos":{pos},"uv":[[0,0],[1,0],[1,1],[0,1]],"tris":[0,1,2,0,2,3]}}}}]}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let [x, y, z] = made("[[50,0,0],[0,50,0],[-50,0,0],[0,-50,0]]").sprites(2., anchor)[0].turn3.expect("laid");
        let face = tilted(tilted(tilted([0., 0., 1.], [0., 0., z]), [x, 0., 0.]), [0., y, 0.]);
        assert!(face[1].abs() > 0.999, "the ring faces {face:?}");
        let level = made("[[50,0,0],[0,0,50],[-50,0,0],[0,0,-50]]").sprites(2., anchor)[0].turn3;
        assert!(level.is_none_or(|[x, _, z]| x == 0. && z == 0.), "{level:?}");
    }

    /// WRAP's swirls (BUG-5e1a7c59): a flat mesh born a quarter turned about x stands on its own axis, level, not laid on edge.
    #[test]
    fn a_flat_mesh_born_turned_holds_its_turn_over_its_lay() {
        let made = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":100,"steps":[
            {"at":0,"to":100,"do":"particle","handle":1,"file":"f"},
            {"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,0]}]},
          "files":{"f":[{"count":1,"every":100,"duration":1,"life":60,"size":[100,100,100],"draw":"flat","turn3":[[1.5708,0],[0,0],[0,0]],
            "mesh":{"pos":[[50,0,0],[0,100,50],[-50,0,0],[0,100,-50]],"uv":[[0,0],[1,0],[1,1],[0,1]],"tris":[0,1,2,0,2,3]}}]}}"#,
        )
        .expect("the made-up move reads");
        let [x, y, z] = made.sprites(2., anchor)[0].turn3.expect("its own turn over the lay");
        let up = tilted(tilted(tilted([0., 1., 0.], [0., 0., z]), [x, 0., 0.]), [0., y, 0.]);
        assert!(up[1] > 0.999, "the mesh's axis points {up:?}");
    }

    /// WRAP's rolls (BUG-5e1a7c59): born turned a quarter about x and by any chance about the upright, every one stands level,
    /// and a ring turned a little about x stays within that of level.
    #[test]
    fn a_flat_mesh_turned_by_chance_about_the_upright_stays_level() {
        let up_of = |turn3: &str, axis: [f32; 3]| -> Vec<f32> {
            let made = Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":100,"steps":[
                {{"at":0,"to":100,"do":"particle","handle":1,"file":"f"}},
                {{"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,0]}}]}},
              "files":{{"f":[{{"count":12,"every":100,"duration":1,"life":60,"size":[100,100,100],"draw":"flat","turn3":{turn3},
                "mesh":{{"pos":[[50,0,0],[0,100,50],[-50,0,0],[0,100,-50]],"uv":[[0,0],[1,0],[1,1],[0,1]],"tris":[0,1,2,0,2,3]}}}}]}}}}"#
            ))
            .expect("the made-up move reads");
            made.sprites(2., anchor).iter().map(|s| {
                let [x, y, z] = s.turn3.expect("its own turn over the lay");
                tilted(tilted(tilted(axis, [0., 0., z]), [x, 0., 0.]), [0., y, 0.])[1]
            }).collect()
        };
        let rolls = up_of("[[1.5708,0],[3.1416,2],[0,0]]", [0., 1., 0.]);
        assert!(rolls.len() == 12 && rolls.iter().all(|up| *up > 0.999), "the rolls' axes point {rolls:?}");
        let rings = up_of("[[0.3054,2],[3.1416,2],[0,0]]", [0., 0., 1.]);
        assert!(rings.iter().all(|up| *up > 0.3054f32.cos() - 0.001), "the rings' faces point {rings:?}");
    }

    /// A particle its model lets go (no model: -1) stays where that one stood then, while the model goes on.
    #[test]
    fn a_particle_its_model_lets_go_stays_where_it_was() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":200,"steps":[
                {"at":0,"to":100,"do":"model","handle":19,"file":"m"},
                {"at":0,"to":0,"do":"model_place","handle":19,"who":1,"node":2,"pos":[0,0,0]},
                {"at":0,"to":100,"do":"particle","handle":1,"file":"f"},
                {"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]},
                {"at":0,"to":100,"do":"particle_follow_model","handle":1,"model":19,"on_pos":1,"offset":[0,0,0]},
                {"at":10,"to":10,"do":"particle_follow_model","handle":1,"model":-1,"on_pos":1,"offset":[0,0,0]},
                {"at":20,"to":20,"do":"model_move","handle":19,"pos":[900,0,0],"relative":0}]},
              "files":{"f":[{"count":1,"every":10,"duration":40,"life":100,"size":[50,50,50],"follows":true}]},"models":{}}"#,
        )
        .expect("the made-up move reads");
        let at = |f: f32| m.sprites(f, anchor)[0].pos;
        assert!((at(5.)[2] + 2.).abs() < 1e-4, "with the model, which is not drawn: {:?}", at(5.));
        assert!((at(30.)[2] + 2.).abs() < 1e-4 && at(30.)[0].abs() < 1e-4, "{:?}", at(30.));
    }

    /// A particle that follows a named point of a model stands where the point does: a place a frame from its step, as large as
    /// the model is made.
    #[test]
    fn a_particle_follows_the_point_of_the_model_it_names() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":200,"steps":[
                {"at":0,"to":100,"do":"model","handle":19,"file":"m"},
                {"at":0,"to":0,"do":"model_place","handle":19,"who":1,"node":2,"pos":[0,0,0]},
                {"at":0,"to":0,"do":"model_scale","handle":19,"scale":[2,2,2]},
                {"at":0,"to":100,"do":"particle","handle":1,"file":"f"},
                {"at":0,"to":100,"do":"particle_follow_model","handle":1,"model":19,"on_pos":1,"offset":[0,0,0],
                 "point":[[0,100,0],[0,200,0]]}]},
              "files":{"f":[{"count":1,"every":10,"duration":40,"life":100,"size":[50,50,50],"follows":true}]},"models":{}}"#,
        )
        .expect("the made-up move reads");
        let up = |f: f32| m.sprites(f, anchor)[0].pos[1] - anchor(1, 0).pos[1];
        assert!((up(0.) - 2.).abs() < 1e-4 && (up(30.) - 4.).abs() < 1e-4, "{} {}", up(0.), up(30.));
    }

    /// A shake with no shot of the move's own still holds the camera, so that it is seen.
    #[test]
    fn a_shake_with_no_shot_of_the_moves_own_still_holds_the_camera() {
        let m = Made::parse(r#"{"format":1,"move":{"rate":30,"end":40,"steps":[{"at":10,"to":20,"do":"camera_shake","srate":800,"erate":800}]},"files":{}}"#);
        let m = m.expect("the made-up move reads");
        assert!(!m.holds_camera(5.) && (10..20).any(|f| m.holds_camera(f as f32 + 0.25)) && !m.holds_camera(30.));
    }

    /// A move's place is taken in height only while the Pokemon is let off the ground, and it is back on it when that ends.
    #[test]
    fn a_pokemon_let_off_the_ground_is_moved_in_height() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":100,"steps":[
                {"at":0,"to":10,"do":"move_pos","who":0,"pos":[0,100,0]},
                {"at":20,"to":20,"do":"float","who":0,"on":1},
                {"at":30,"to":40,"do":"move_pos","who":0,"pos":[0,100,0]},
                {"at":50,"to":50,"do":"float","who":0,"on":0}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        let at = |f: f32| m.stage(f, anchor).offset[0];
        assert_eq!(at(15.)[1], 0., "on the ground");
        assert!(at(45.)[1] > 0., "in the air: {:?}", at(45.));
        assert_eq!(at(55.)[1], 0.);
    }

    /// WITHDRAW's own steps (BUG-5e1a7c58): the user is floated 150 cm up and the view placed there by its ground point aims 100 cm
    /// under that point: from the ground it looked into the floor and lost the shell. It is counted from where the body stands at the
    /// cut and does not come down with it. A view that aims over the point (SURF's) and a body that sinks move none.
    #[test]
    fn a_view_that_aims_under_a_raised_user_s_point_is_counted_from_where_it_is_raised() {
        let of = |up: f32, look: f32| {
            let text = format!(
                r#"{{"format":1,"move":{{"rate":60,"end":135,"steps":[
                    {{"at":22,"to":22,"do":"float","who":0,"on":1}},
                    {{"at":22,"to":44,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,{up},0]}},
                    {{"at":44,"to":82,"do":"camera_to","who":0,"node":0,"pos":[50,0,450],"look":[0,{look},0],"by_size":1}},
                    {{"at":45,"to":61,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,0,0]}}]}},"files":{{}}}}"#
            );
            Made::parse(&text).expect("the made-up move reads")
        };
        let lift = |up: f32, look: f32, at: f32| of(up, look).camera(at).lift[1];
        assert!((lift(150., -100., 50.) - 1.5).abs() < 0.05, "{}", lift(150., -100., 50.));
        assert_eq!(lift(150., -100., 50.), lift(150., -100., 100.), "the view does not ride the body down");
        assert_eq!(lift(150., 90., 50.), 0., "aimed over the point: from the ground, as told");
        assert_eq!(lift(-100., -100., 50.), 0., "a body that sinks takes no view with it");
    }

    /// BUG-5e1a7c38: WATERFALL's frame 25 lists the foe's `move_pos` up ahead of its `float`, and the foe stayed on the ground.
    #[test]
    fn a_float_of_the_same_frame_lifts_a_move_listed_ahead_of_it() {
        let m = Made::parse(r#"{"format":1,"move":{"rate":30,"end":40,"steps":[{"at":10,"to":10,"do":"move_pos","who":1,"pos":[0,500,0]},
            {"at":10,"to":10,"do":"float","who":1,"on":1},{"at":20,"to":20,"do":"move_pos","who":0,"pos":[0,500,0]},
            {"at":30,"to":30,"do":"float","who":0,"on":1}]},"files":{}}"#).expect("reads");
        let stand = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
        let stage = m.stage(35., stand);
        assert!(stage.offset[1][1] > 1., "the foe rose: {:?}", stage.offset[1]);
        assert_eq!(stage.offset[0][1], 0., "a later float does not reach back");
    }

    /// BUG-5e1a7c38: in WATERFALL's black scene the user rises from under the foe, on the foe's ground point, and goes home at
    /// the end; a move that lifts one body only leaves each on its own spot.
    #[test]
    fn a_move_that_lifts_both_bodies_in_the_dark_stands_the_user_under_the_foe() {
        let made = |steps: &str| Made::parse(&format!(r#"{{"format":1,"move":{{"rate":30,"end":200,"steps":[{steps}]}},"files":{{}}}}"#)).expect("reads");
        let stand = |who: usize, _: u32| Anchor { pos: [0., 0., [1.6, -3.8][who.min(1)]], yaw: 0. };
        let m = made(
            r#"{"at":25,"to":25,"do":"move_pos","who":0,"pos":[0,-200,0]},{"at":25,"to":25,"do":"float","who":0,"on":1},
            {"at":25,"to":25,"do":"move_pos","who":1,"pos":[0,500,0]},{"at":25,"to":25,"do":"float","who":1,"on":1},
            {"at":25,"to":25,"do":"background","visible":0},
            {"at":26,"to":122,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,1400,0]},
            {"at":154,"to":154,"do":"move_back","who":0},{"at":154,"to":154,"do":"float","who":0,"on":0}"#,
        );
        for frame in [25., 60., 122.] {
            let [x, _, z] = m.stage(frame, stand).offset[0];
            assert!(x.abs() < 1e-4 && (z + 5.4).abs() < 1e-4, "on the foe's ground point at {frame}: {x} {z}");
        }
        assert!(m.stage(25., stand).offset[0][1] < -1.9 && m.stage(122., stand).offset[0][1] > 10., "under the foe, then past it");
        assert!(m.stage(25., stand).offset[1][2].abs() < 1e-4, "the foe keeps its spot");
        assert_eq!(m.stage(160., stand).offset[0], [0.; 3], "home again");
        let one = made(r#"{"at":25,"to":25,"do":"move_pos","who":0,"pos":[0,-200,0]},{"at":25,"to":25,"do":"float","who":0,"on":1},{"at":25,"to":25,"do":"background","visible":0}"#);
        assert!(one.stage(30., stand).offset[0][2].abs() < 1e-4, "one body lifted stays on its own spot");
    }

    /// A user that jumps over something with no `float`, and the view placed at the top of the jump is that much higher.
    #[test]
    fn a_move_to_that_says_a_height_jumps_there_and_the_view_goes_with_it() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":90,"steps":[
                {"at":0,"to":0,"do":"camera_to","who":0,"node":0,"pos":[120,100,500],"look":[0,80,0],"by_size":1},
                {"at":10,"to":20,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,150,0]},
                {"at":20,"to":40,"do":"camera_to","who":0,"node":0,"pos":[50,0,450],"look":[0,-100,0],"by_size":1},
                {"at":21,"to":31,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,-150,0]},
                {"at":50,"to":50,"do":"move_back","who":0}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        assert!((m.stage(20., anchor).offset[0][1] - 1.5).abs() < 1e-4, "{:?}", m.stage(20., anchor).offset[0]);
        let at = m.camera(35.);
        assert!(at.lift[0] == 0. && (at.lift[1] - 1.5).abs() < 0.05, "{:?}", at.lift);
    }

    /// SEISMIC TOSS: the foe is thrown up and let off the ground; the view and the globe placed by it then rise with it, and come
    /// down when it is put back.
    #[test]
    fn a_view_and_a_model_by_a_target_let_off_the_ground_are_placed_from_where_it_is() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":150,"steps":[
                {"at":41,"to":52,"do":"move_to","who":1,"toward":1,"node":0,"offset":[0,350,0],"rate":100},
                {"at":53,"to":53,"do":"float","who":1,"on":1},
                {"at":53,"to":53,"do":"camera_to","who":1,"node":4,"pos":[0,300,1],"look":[0,0,0]},
                {"at":53,"to":132,"do":"model","handle":50,"file":"made.gfbmdl"},
                {"at":53,"to":53,"do":"model_place","handle":50,"who":1,"pos":[0,0,0]},
                {"at":91,"to":132,"do":"camera_to","who":1,"node":0,"pos":[0,50,1],"look":[0,0,0]},
                {"at":115,"to":115,"do":"move_back","who":1},
                {"at":133,"to":133,"do":"float","who":1},
                {"at":133,"to":133,"do":"camera_to","who":1,"node":4,"pos":[350,0,350],"look":[0,0,0]},
                {"at":135,"to":150,"do":"model","handle":51,"file":"made.gfbmdl"},
                {"at":135,"to":135,"do":"model_place","handle":51,"who":1,"pos":[0,0,0]}]},
              "files":{},"models":{"made.gfbmdl":"models/made.glb"}}"#,
        )
        .expect("the made-up move reads");
        assert!((m.camera(60.).lift[1] - 3.5).abs() < 0.05, "{:?}", m.camera(60.).lift);
        assert_eq!(m.camera(140.).lift[1], 0., "set down on the ground again");
        let high = |frame: f32| m.models(frame, anchor)[0].pos[1];
        assert!((high(60.) - high(140.) - 3.5).abs() < 0.05, "{} {}", high(60.), high(140.));
        // The shot of 91 keeps the height it began at though the unseen foe is put back at 115, and the globe stays up with it.
        assert!((m.camera(120.).lift[1] - 3.5).abs() < 0.05, "{:?}", m.camera(120.).lift);
        assert!((high(120.) - high(140.) - 3.5).abs() < 0.05, "{} {}", high(120.), high(140.));
    }

    /// WATERFALL says the same words as SEISMIC TOSS, and its eye rises with the foe it lifts, though its two bodies stand on one
    /// ground line (BUG-5e1a7c38, D-2341): on the ground, the eye saw the foe at the picture's top.
    #[test]
    fn a_move_of_one_ground_line_lifts_its_view_with_the_foe() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":60,"steps":[
                {"at":2,"to":2,"do":"background","visible":0},
                {"at":25,"to":25,"do":"move_pos","who":0,"pos":[0,500,0]},
                {"at":25,"to":25,"do":"move_pos","who":1,"pos":[0,500,0]},
                {"at":25,"to":25,"do":"float","who":0,"on":1},
                {"at":25,"to":25,"do":"float","who":1,"on":1},
                {"at":25,"to":40,"do":"camera_to","who":1,"node":4,"pos":[0,300,300],"look":[0,0,0]}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        assert!((m.camera(30.).lift[1] - 5.).abs() < 0.05, "{:?}", m.camera(30.).lift);
    }

    /// Diamond's enableElem on a set's place: EARTH POWER's rocks take the foe's place across and along, not its height.
    #[test]
    fn a_particle_place_with_an_axis_off_keeps_that_axis() {
        let at = |axes: &str| {
            let m = Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":60,"steps":[{{"at":0,"to":30,"do":"particle","handle":1,"file":"f"}},
                  {{"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":3,"pos":[0,0,0]{axes}}}]}},
                  "files":{{"f":[{{"count":1,"life":20,"size":[10,10,10]}}]}}}}"#
            ))
            .expect("the made-up move reads");
            m.sprites(0., |who, node| Anchor { pos: [who as f32 * 2., if node == 3 { 0.6 } else { 0. }, who as f32 * 4.], yaw: 0. })[0].pos
        };
        let (kept, whole) = (at(r#","axes":[1,0,1]"#), at(""));
        assert!((kept[0] - 2.).abs() < 1e-4 && kept[1].abs() < 1e-4 && (kept[2] - 4.).abs() < 1e-4, "{kept:?}");
        assert!((whole[1] - 0.6).abs() < 1e-4, "{whole:?}");
    }

    /// SEISMIC TOSS's landing ring, on the made row's own numbers: born pale blue 2.1 m across, orange a fifth of its life on.
    #[test]
    fn seismic_toss_s_ring_is_born_pale_and_turns_orange() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":60,"steps":[
                {"at":0,"to":30,"do":"particle","handle":1,"file":"made.ptcl"},
                {"at":0,"to":0,"do":"particle_scale","handle":1,"scale":[1.4,1.4,1.4]}]},
              "files":{"made.ptcl":[{"delay":4,"duration":2,"count":1,"every":2,"life":24,"size":[250,250,250],"draw":"flat","blend":"add","shape":"point",
                  "colour":[[0.05,0.036,0.737,1.0],[0.21,1.0,0.525,0.0],[0.68,1.0,0.0,0.0]],"grow":[[0,0.6,0.6,0.6],[0.35,1.5,1.5,1.5],[1,2.35,2.35,2.35]]}]}}"#,
        )
        .expect("the made-up move reads");
        // (the ring is born at its delay and has lived whole pictures, two frames of the move each: it is asked at even ages, and
        // the colour and size at those ages are the row's own)
        let ring = |lived: f32| m.sprites(4. + lived, anchor).first().map(|s| (s.rgba, s.size[0])).expect("alive");
        let near = |a: [f32; 4], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 0.02);
        assert!(near(ring(0.).0, [0.036, 0.737, 1.0]), "{:?}", ring(0.));
        // (6 frames of 24: past orange's key at 0.21 and 0.04 of the 0.47 on to red at 0.68)
        assert!(near(ring(6.).0, [1.0, 0.480, 0.0]), "{:?}", ring(6.));
        assert!((ring(0.).1 - 2.1).abs() < 0.02, "{}", ring(0.).1);
        // (8 frames of 24 on the row's way from 0.6 to 1.5 at 0.35: 1.457, 2.43 times the birth's)
        assert!((ring(8.).1 / ring(0.).1 - 2.43).abs() < 0.03, "{}", ring(8.).1);
    }

    /// The radial blur is there between its switches, from the point the step names (counted from the top here); the arena hidden
    /// is black behind the Pokemon until it is shown again.
    #[test]
    fn a_move_blurs_the_picture_and_hides_the_arena_between_its_steps() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":60,"steps":[
                {"at":2,"to":2,"do":"blur_on","visible":1},
                {"at":4,"to":8,"do":"blur","pos":[0.5,0.25,0],"weight":0.1,"samples":3},
                {"at":10,"to":10,"do":"background","visible":0},
                {"at":20,"to":20,"do":"blur_on","visible":0},
                {"at":30,"to":30,"do":"background","visible":1}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        assert_eq!((m.blur(1.), m.blur(3.), m.blur(25.)), (None, None, None));
        let half = m.blur(6.).expect("on");
        assert!((half[1] - 0.75).abs() < 1e-6 && (half[2] - 0.05).abs() < 1e-6 && half[3] == 3., "{half:?}");
        let at = |f: f32| m.stage(f, anchor);
        assert_eq!((at(12.).tint, at(12.).on_backdrop), ([0., 0., 0., 1.], true));
        assert_eq!(at(35.).tint[3], 0.);
    }

    /// A model asked for another of its motions by name plays it from that frame; a name it does not hold changes nothing.
    #[test]
    fn a_model_plays_the_motion_the_move_names() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":60,"steps":[
                {"at":0,"to":60,"do":"model","handle":3,"file":"made/hand.gfbmdl"},
                {"at":15,"to":15,"do":"model_state","handle":3,"state":"hand_open"},
                {"at":30,"to":30,"do":"model_state","handle":3,"state":"hand_none"},
                {"at":45,"to":45,"do":"model_state","handle":3,"state":"hand"}]},
              "files":{},"models":{"made/hand.gfbmdl":"models/hand.glb"},"animated":["models/hand.glb"],
              "states":{"made/hand.gfbmdl":["Play","hand_open"]}}"#,
        )
        .expect("the made-up move reads");
        let at = |f: f32| m.models(f, anchor).remove(0);
        assert_eq!((at(3.).clip, at(3.).secs), (0, Some(0.1)));
        assert_eq!((at(36.).clip, at(36.).secs), (1, Some(0.7)));
        assert_eq!((at(48.).clip, at(48.).secs), (0, Some(0.1)));
    }

    /// GUILLOTINE: the claws are unseen until the frame that shows them and names their state, and that state starts there.
    #[test]
    fn a_model_unseen_until_its_state_is_asked_is_not_drawn_sooner() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":220,"steps":[
                {"at":55,"to":205,"do":"model","handle":4,"file":"made/x.gfbmdl"},
                {"at":55,"to":55,"do":"model_visible","handle":4,"visible":0},
                {"at":91,"to":91,"do":"model_visible","handle":4,"visible":1},
                {"at":91,"to":91,"do":"model_clip","handle":4,"file":"x.gfbanmcfg"},
                {"at":91,"to":91,"do":"model_state","handle":4,"state":"x_open"}]},
              "files":{},"models":{"made/x.gfbmdl":"models/x.glb"},"animated":["models/x.glb"],
              "states":{"made/x.gfbmdl":["x_close","x_open"]}}"#,
        )
        .expect("the made-up move reads");
        assert!(m.models(60., anchor).is_empty());
        let shown = m.models(97., anchor).remove(0);
        assert_eq!((shown.clip, shown.secs), (1, Some(0.1)));
    }

    /// The move's tint multiplies every particle from its frame, glides over the step's frames and ends at a reset.
    #[test]
    fn the_moves_tint_multiplies_its_particles() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":60,"steps":[
                {"at":10,"to":20,"do":"tint_particles","colour":[1,0.5,0],"alpha":0},
                {"at":40,"to":40,"do":"tint_particles","colour":[0,0,0],"alpha":0,"reset":1}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        assert_eq!(m.particle_tint(5.), [1.; 4]);
        assert_eq!(m.particle_tint(15.), [1., 0.75, 0.5, 0.5]);
        assert_eq!(m.particle_tint(30.), [1., 0.5, 0., 0.]);
        assert_eq!(m.particle_tint(45.), [1.; 4]);
    }

    /// Every picture and model a move draws is named once, whatever draws it, and a move with neither asks for nothing.
    #[test]
    fn a_moves_files_are_each_named_once() {
        let emitter = r#"{"count":1,"life":1,"picture":{"file":"pictures/a.png","across":1,"down":1,"frames":1}}"#;
        let made = |files: String, models: &str| {
            let text = format!(r#"{{"format":1,"move":{{"rate":30,"end":10,"steps":[]}},"files":{{{files}}},"models":{{{models}}}}}"#);
            Made::parse(&text).expect("the made-up move reads")
        };
        let m = made(format!(r#""one.ptcl":[{emitter},{emitter}],"two.ptcl":[{emitter},{{"count":1,"life":1}}]"#), r#""a.gfbmdl":"models/a.glb","b.gfbmdl":"models/a.glb""#);
        let (pictures, models) = m.files_drawn();
        assert_eq!((pictures.iter().map(|p| p.file.as_str()).collect::<Vec<_>>(), models), (vec!["pictures/a.png"], vec!["models/a.glb"]));
        let none = made(String::new(), "");
        assert_eq!((none.files_drawn().0.len(), none.files_drawn().1.len()), (0, 0));
    }

    #[test]
    fn a_fading_sheet_is_as_clear_as_its_own_clock_says() {
        let text = r#"{"format":1,"move":{"rate":60,"end":111,"steps":[{"at":31,"to":111,"do":"model","handle":8,"file":"a.gfbmdl"},{"at":31,"do":"model_speed","handle":8,"speed":0.7}]},"files":{},"models":{"a.gfbmdl":"models/a.glb"},"animated":["models/a.glb"],"looks":{"models/a.glb":{"sheet":{"rim":[0,0,0],"power":1,"through":true,"alpha":[[0,0.06],[0.117,1],[0.333,1],[0.517,0]]}}}}"#;
        let m = Made::parse(text).expect("the made-up move reads");
        let anchor = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
        let look = look_in(&m.looks("models/a.glb"), "sheet").expect("its look");
        assert!(look.through);
        let at = |f: f32| look.alpha_at(m.models(f, anchor)[0].secs.expect("a clock"));
        assert_eq!((at(45.), at(90.)), (1., 0.));
    }

    #[test]
    fn an_effect_models_material_is_drawn_by_the_look_the_move_holds() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":10,"steps":[]},"files":{},"looks":{"models/a.glb":{"glowing":{"rim":[1,2,0],"power":3}}}}"#,
        )
        .expect("the made-up move reads");
        let look = Some(Look { rim: [1., 2., 0.], power: 3., ..Look::default() });
        let looks = m.looks("models/a.glb");
        assert_eq!((look_in(&looks, "glowing"), look_in(&looks, "glowing__blend"), look_in(&looks, "plain")), (look.clone(), look, None));
        assert!(m.looks("models/b.glb").is_empty());
    }

    /// Let's Go's distortion: the scene is read `25 x own x strength / distance in units` of the picture away, the way the map's
    /// red and green lean from their middle.
    #[test]
    fn a_bent_parts_shift_is_its_files_arithmetic() {
        let near = |a: [f32; 2], b: [f32; 2]| assert!((a[0] - b[0]).abs() < 2e-4 && (a[1] - b[1]).abs() < 2e-4, "{a:?} for {b:?}");
        near(bend_shift([1., 0.5], [2.1, 2.1], 1., 1., 1., 25., 3.29), [0.1596, 0.]);
        near(bend_shift([0.75, 0.75], [2.1, 2.1], 0.38, 1., 1., 25., 3.29), [0.0303, 0.0303]);
        near(bend_shift([1., 0.5], [2.1, 2.1], 1., 1., 0., 25., 3.29), [0., 0.]);
        near(bend_shift([1., 0.5], [2.1, 2.1], 1., 1., 1., 25., 6.58), [0.0798, 0.]);
        // No reach (Brilliant Diamond's): its own sum, about the map's middle, a quarter of the picture at full strength.
        near(bend_shift([1., 0.5], [0.2, 0.1], 1., 1., 1., 0., 3.29), [0.025, 0.]);
    }

    /// HYPER BEAM's mask is laid 16 to 9 across its card, about the card's middle: a round disc as wide as the card is high.
    #[test]
    fn a_mesh_rings_second_picture_laid_many_times_over_is_read_about_its_middle() {
        // Twenty times across, clamped: laid from the edge the whole ring reads the picture's last column.
        let slid = [20., 1., 0., 0.];
        let [across, down, x, y] = second_lie(slid, [3., 3., 3., 3.], true, &[]);
        assert!((across * 0.5 + x - 0.5).abs() < 1e-6 && (down * 0.5 + y - 0.5).abs() < 1e-6, "{across} {x} {down} {y}");
        assert_eq!(second_lie(slid, [3., 3., 2., 3.], true, &[]), slid, "a repeating one lies as it says");
        assert_eq!(second_lie(slid, [3., 3., 3., 3.], false, &[]), slid, "a card keeps its own lie");
        // SOLAR BEAM's rings (BUG-5e1a7bf7): moved twice, the second picture's band fell off the first's and no ring was drawn.
        let own = [[0., -0.5], [0., -0.5]];
        assert_eq!(second_lie([1., 2., 0., -0.5], [2., 3., 2., 3.], true, &own), [1., 2., 0., -0.5], "the row has placed it");
    }

    #[test]
    fn a_bent_parts_clamped_mask_lies_about_its_cards_middle() {
        let [x, y, across, down] = about_middle([1.7778, 1., 0., 0.], [true, true]);
        assert!((x - 1.7778).abs() < 1e-4 && y == 1. && (across + 0.3889).abs() < 1e-4 && down == 0.);
        assert!((0.5 * x + across - 0.5).abs() < 1e-4, "the card's middle reads the mask's middle");
        assert_eq!(about_middle([2., 3., 0.5, 0.], [false, false]), [2., 3., 0.5, 0.], "a repeating one lies as it says");
    }

    /// AQUA JET's glass: the scene and its picture's colour, taken from the second colour to the first.
    #[test]
    fn a_bent_parts_two_colours_are_mixed_over_the_scene_and_its_picture() {
        let out = bend_colour([0.2, 0.4, 0.6], [0.1; 3], [0.676, 1., 1.], [0., 0., 0.187]);
        for (got, want) in out.into_iter().zip([0.203, 0.5, 0.756]) {
            assert!((got - want).abs() < 2e-3, "{out:?}");
        }
    }

    /// SLEEP POWDER's puff: what is seen is read where the first picture's red and green, about their middles, push it.
    #[test]
    fn a_shifting_picture_moves_the_place_the_second_is_read_at() {
        let [x, y] = shifted([0.5, 0.5], [0.75, 1.], [0.1, 0.05], 0.5);
        assert!((x - 0.525).abs() < 1e-6 && (y - 0.525).abs() < 1e-6, "{x} {y}");
        assert_eq!(shifted([0.2, 0.3], [0.5, 0.5], [2., 2.], 1.), [0.2, 0.3], "the middle of the map shifts nothing");
    }

    #[test]
    fn a_bent_parts_strength_goes_by_its_own_keys_over_its_life() {
        let rise = [[0., 0.05], [0.9, 1.]];
        assert!((bend_share(&rise, 0.45) - 0.525).abs() < 1e-5 && bend_share(&rise, 0.95) == 1.);
        let and_back = [[0., 0.], [0.12, 1.], [0.56, 1.], [1., 0.]];
        assert!((bend_share(&and_back, 0.78) - 0.5).abs() < 1e-5);
        assert_eq!(bend_share(&[], 0.5), 1., "no keys: whole");
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
                {"count":1,"life":20,"size":[1,1,1],"bend":[2.1,2.1],"bend_over":[[0,0.05],[0.9,1]],"bend_reach":25,"bend_masked":true}]}}"#,
        )
        .expect("the made-up move reads");
        let e = &m.files["f"][0];
        assert_eq!((e.bend, e.bend_over.as_slice(), e.bend_reach, e.bend_masked), (Some([2.1, 2.1]), &[[0., 0.05], [0.9, 1.]][..], 25., true));
        // (at 60 a second a particle lives whole pictures, two frames each: BUG-5e1a7bf6)
        assert!((m.sprites(10., anchor)[0].bend - 0.578).abs() < 1e-3, "half of its 20 frames");
    }

    #[test]
    fn a_part_lit_by_its_tables_says_them_and_asks_for_them() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":10,"steps":[]},"files":{},"looks":{"models/a.glb":{"m":{"rim":[1,0,0],"power":2,"rim_gain":3,
               "lit":{"shade":[0.5,0.5,0.5],"shade_range":1.081,"shade_table":"pictures/lit_lt.png","glint":[1,1,1],"glint_range":1.226,"glint_table":"pictures/lit_ht.png"}}}}}"#,
        )
        .expect("the made-up move reads");
        let look = look_in(&m.looks("models/a.glb"), "m").unwrap();
        let lit = look.lit.unwrap();
        assert_eq!((look.rim_gain, lit.shade_range, lit.glint_range, lit.last), (Some(3.), 1.081, 1.226, [0.; 3]));
        assert_eq!(m.tables_drawn(), ["pictures/lit_ht.png", "pictures/lit_lt.png"]);
    }

    #[test]
    fn a_program_row_names_its_screen_pictures_by_handle() {
        let made = Made::parse(r#"{"format":1,"move":{"rate":30,"end":1,"steps":[]},"files":{},"looks":{"models/a.glb":{
            "claw":{"rim":[0,0,0],"power":1,"program":{"shader":"","pictures":["pictures/flow.png","pictures/claw.png"],"screen":[1],"blend":"solid"}}}}}"#).expect("the made-up move reads");
        assert_eq!(made.screen_pictures().into_iter().collect::<Vec<_>>(), ["pictures/claw.png"]);
    }

    /// SEISMIC TOSS's sky and beam are drawn by programs: their pictures are asked for with the rest, the tables once.
    #[test]
    fn a_move_names_the_pictures_its_models_programs_sample() {
        let made = Made::parse(r#"{"format":1,"move":{"rate":60,"end":60,"steps":[]},"files":{},"looks":{"models/a.glb":{
            "space":{"rim":[0,0,0],"power":1,"program":{"shader":"","pictures":["pictures/sky.png","pictures/dots.png"],"wraps":[[1,1],[0,2]],"blend":"over"}},
            "globe":{"rim":[0,0,0],"power":1,"lit":{"shade":[1,1,1],"shade_range":1,"glint":[1,1,1],"glint_range":1,"glint_table":"pictures/lit_ht.png"},"program":{"shader":"","pictures":["pictures/lit_ht.png","pictures/sky.png"],"wraps":[[1,1],[1,1]],"blend":"over"}}}}}"#).expect("reads");
        assert_eq!(made.program_pictures(), [("pictures/dots.png", [0, 2]), ("pictures/sky.png", [1, 1])]);
        assert!(made.screen_pictures().is_empty(), "a row that names none has none");
    }

    #[test]
    fn an_emitter_that_bends_what_is_behind_it_says_how_strongly() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":10,"steps":[]},"files":{"f":[{"count":1,"life":1,"bend":[0.2,0.1]},{"count":1,"life":1}]}}"#,
        )
        .expect("the made-up move reads");
        assert_eq!((m.files["f"][0].bend, m.files["f"][1].bend), (Some([0.2, 0.1]), None));
    }

    #[test]
    fn a_relative_scale_step_is_times_the_scale_that_stands() {
        let made = |steps: &str| Made::parse(&format!(r#"{{"format":1,"move":{{"rate":60,"end":60,"steps":[{steps}]}},"files":{{}}}}"#)).expect("reads");
        let two = |word: u32| made(&format!(r#"{{"at":10,"do":"particle_scale","handle":1,"scale":[0.5,0.5,0.5],"relative":1}},
            {{"at":26,"to":41,"do":"particle_scale","handle":1,"scale":[2,2.5,2],"relative":{word}}}"#));
        let m = two(1);
        assert_eq!(m.set_scale(1, 20.), [0.5; 3], "a first step multiplies one");
        assert_eq!(m.set_scale(1, 33.5), [0.75, 0.875, 0.75]);
        assert_eq!(m.set_scale(1, 50.), [1., 1.25, 1.]);
        assert_eq!(two(0).set_scale(1, 50.), [2., 2.5, 2.], "without the word it is the scale itself");
        assert_eq!(made(r#"{"at":0,"do":"particle_scale","handle":1,"scale":[1.5,1.5,1.5],"relative":1}"#).set_scale(1, 5.), [1.5; 3]);
        let eased = made(r#"{"at":0,"do":"particle_scale","handle":1,"scale":[2,2,2]},{"at":10,"to":20,"do":"particle_scale","handle":1,"scale":[4,4,4]},
            {"at":10,"do":"particle_scale","handle":1,"scale":[1.5,1.5,1.5],"relative":1}"#);
        assert_eq!(eased.set_scale(1, 30.), [3.; 3], "times what stood as it started, not the ramp's end");
    }

    #[test]
    fn a_particle_left_where_it_was_born_is_as_large_as_its_set_is_now() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":60,"steps":[
                {"at":0,"to":60,"do":"particle","handle":1,"file":"f"},
                {"at":0,"to":0,"do":"particle_scale","handle":1,"scale":[1,1,1]},
                {"at":0,"to":20,"do":"particle_scale","handle":1,"scale":[3,3,3]}]},
              "files":{"f":[{"count":1,"life":60,"duration":1,"size":[100,100,100]},
                            {"count":1,"life":60,"duration":1,"size":[100,100,100],"follows":true}]}}"#,
        )
        .expect("the made-up move reads");
        let size: Vec<f32> = m.sprites(20., anchor).iter().map(|p| p.size[0]).collect();
        assert_eq!(size, vec![3., 3.]);
    }

    /// BUG-5e1a7bfe: the black cards of DARK PULSE's pool do not follow, and stayed at the half scale of their birth.
    #[test]
    fn a_part_that_does_not_follow_is_as_large_as_its_set_is_now() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":60,"steps":[
                {"at":0,"to":60,"do":"particle","handle":1,"file":"f"},
                {"at":0,"to":0,"do":"particle_scale","handle":1,"scale":[0.5,0.5,0.5]},
                {"at":26,"to":41,"do":"particle_scale","handle":1,"scale":[1,1,1]}]},
              "files":{"f":[{"count":1,"delay":10,"life":60,"duration":1,"size":[100,100,100],"shape":"circle","radius":[100,0,100]}]}}"#,
        )
        .expect("the made-up move reads");
        let (at_26, at_41) = (m.sprites(26., anchor)[0].clone(), m.sprites(41., anchor)[0].clone());
        assert!((at_41.size[0] - 2. * at_26.size[0]).abs() < 1e-4, "{} {}", at_26.size[0], at_41.size[0]);
        assert_eq!(at_26.pos, at_41.pos, "it stands where it was born");
    }

    /// DARK PULSE's `ring_long`: a card born at step 10, of 280, is drawn at step 41 at the pool's full scale, not at 0.5.
    #[test]
    fn dark_pulses_black_blobs_grow_with_the_pool() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":70,"steps":[
                {"at":10,"to":70,"do":"particle","handle":1,"file":"f"},
                {"at":10,"to":10,"do":"particle_scale","handle":1,"scale":[0.5,0.5,0.5]},
                {"at":26,"to":41,"do":"particle_scale","handle":1,"scale":[1,1,1]}]},
              "files":{"f":[{"count":1,"every":5,"duration":1,"life":45,"size":[280,280,280]}]}}"#,
        )
        .expect("the made-up move reads");
        assert!((m.sprites(41., anchor)[0].size[0] - 2.8).abs() < 1e-3, "{}", m.sprites(41., anchor)[0].size[0]);
    }

    /// Its pool's rising pieces (`line01_nor`) follow, and were sized by the frame's set before rule P too: the two rules apart.
    #[test]
    fn a_part_that_follows_is_sized_by_the_frame_too() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":60,"steps":[
                {"at":0,"to":60,"do":"particle","handle":1,"file":"f"},
                {"at":0,"to":0,"do":"particle_scale","handle":1,"scale":[0.5,0.5,0.5]},
                {"at":26,"to":41,"do":"particle_scale","handle":1,"scale":[1,1,1]}]},
              "files":{"f":[{"count":1,"delay":10,"life":60,"duration":1,"size":[100,100,100],"follows":true}]}}"#,
        )
        .expect("the made-up move reads");
        let width = |frame: f32| m.sprites(frame, anchor)[0].size[0];
        assert!((width(41.) - 2. * width(26.)).abs() < 1e-4, "{} {}", width(26.), width(41.));
    }

    #[test]
    fn a_mesh_particles_mesh_is_read_with_its_emitter() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":10,"steps":[]},"files":{"f":[
                {"count":1,"life":1,"mesh":{"pos":[[1,0,0],[0,0,1],[0,0,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}},{"count":1,"life":1}]}}"#,
        )
        .expect("the made-up move reads");
        let mesh = m.files["f"][0].mesh.as_ref().expect("its mesh");
        assert_eq!((mesh.pos.len(), mesh.uv[1], mesh.tris.as_slice()), (3, [1., 0.], &[0, 1, 2][..]));
        assert!(m.files["f"][1].mesh.is_none());
    }

    #[test]
    fn an_emitter_that_moves_of_itself_leaves_each_particle_where_it_then_was() {
        let m = lone(r#"{"count":1,"every":10,"duration":30,"life":100,"size":[5,5,5],"path":[[0,0,400,0],[20,0,0,0]]}"#);
        let high = |f: f32| m.sprites(f, anchor).iter().map(|s| s.pos[1]).fold(f32::MIN, f32::max) - m.sprites(f, anchor).iter().map(|s| s.pos[1]).fold(f32::MAX, f32::min);
        // Born at 0, 10 and 20: four metres above the last one, then two.
        assert!((high(10.) - 2.).abs() < 1e-3 && (high(25.) - 4.).abs() < 1e-3, "{} {}", high(10.), high(25.));
    }

    #[test]
    fn a_models_own_motion_plays_as_fast_as_its_step_says() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":200,"steps":[
                {"at":0,"to":100,"do":"model","handle":19,"file":"m"},
                {"at":0,"to":0,"do":"model_speed","handle":19,"speed":2}]},
              "files":{},"models":{"m":"models/m.glb"},"animated":["models/m.glb"]}"#,
        )
        .expect("the made-up move reads");
        assert_eq!(m.models(30., anchor)[0].secs, Some(2.));
    }

    /// A shadow is gone from the step that takes it to the one that gives it back, the user's and the target's apart.
    #[test]
    fn a_move_takes_a_shadow_away_and_gives_it_back() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":60,"steps":[
                {"at":10,"to":10,"do":"shadow_visible","who":1,"visible":0},
                {"at":40,"to":40,"do":"shadow_visible","who":1,"visible":1}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        assert_eq!((m.shadows_off(5.), m.shadows_off(20.), m.shadows_off(45.)), ([false; 2], [false, true], [false; 2]));
    }

    /// The sources the player is made of, each without its tests: a step it takes is named in one of them.
    fn player_sources() -> String {
        [include_str!("made_move.rs"), include_str!("made_play.rs"), include_str!("made_light.rs"), include_str!("move_screen.rs"), include_str!("move_look.rs"), include_str!("feedback.rs"), include_str!("battle_director.rs")]
            .map(|text| text.split("#[cfg(test)]").next().unwrap_or_default())
            .concat()
    }

    /// What the player would not take of the made file `path` of a made folder `effects`: (the causes, each once; the files it
    /// is and names). Only names and paths are returned: nothing of the move read is held past the call.
    fn faults_of(effects: &std::path::Path, path: &std::path::Path, sources: &str) -> (std::collections::BTreeSet<String>, Vec<std::path::PathBuf>) {
        let (mut faults, mut used) = (std::collections::BTreeSet::new(), vec![path.to_path_buf()]);
        let made = match std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|t| Made::parse(&t)) {
            Ok(made) => made,
            Err(e) => {
                faults.insert(format!("does not read: {e}"));
                return (faults, used);
            }
        };
        for s in &made.steps {
            if !sources.contains(&format!("\"{}\"", s.what)) {
                faults.insert(format!("a step the player does not name: {}", s.what));
            }
            if s.at < 0. || s.at > made.end || s.to < s.at {
                faults.insert(format!("a step out of the move's length: {}", s.what));
            }
            if s.what == "particle" && !made.files.contains_key(&s.file) {
                faults.insert("a particle file that is not in the made file".to_string());
            }
            if s.what == "model" && !made.models.contains_key(&s.file) {
                faults.insert("a model step with no model made".to_string());
            }
            if s.what == "sound" && s.waves.is_empty() {
                faults.insert("a sound with no wave".to_string());
            }
            used.extend(s.waves.iter().map(|w| effects.join(w)));
        }
        let (pictures, models) = made.files_drawn();
        used.extend(pictures.iter().map(|p| p.file.as_str()).chain(models).map(|f| effects.join(f)));
        for file in used.iter().filter(|f| !f.is_file()) {
            let kind = file.extension().map_or_else(String::new, |x| x.to_string_lossy().into_owned());
            faults.insert(format!("a {kind} file named and not there"));
        }
        (faults, used)
    }

    /// Every made file in a folder FR3D_MADE_MOVES names (`<it>/letsgo_effects/made`, a run of Setup's stages on the player's own
    /// files with every gated move; skipped without it) is one the player takes: it reads; each step is named by the player and
    /// lies within the move; every picture, model and sound it names is in the folder. One line a failed move with its causes,
    /// then the moves by cause.
    #[test]
    fn every_made_move_of_a_named_folder_is_one_the_player_takes() {
        let Some(root) = std::env::var_os("FR3D_MADE_MOVES") else { return };
        let effects = std::path::PathBuf::from(root).join("letsgo_effects");
        let sources = player_sources();
        let mut made: Vec<(u32, std::path::PathBuf)> = std::fs::read_dir(effects.join("made"))
            .expect("the made folder")
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .filter_map(|p| Some((p.file_stem()?.to_str()?.trim_end_matches("_charge").parse().ok()?, p)))
            .collect();
        made.sort();
        let (mut used, mut by_cause, mut failed) = (std::collections::BTreeSet::new(), std::collections::BTreeMap::new(), 0);
        for (number, path) in &made {
            let (faults, files) = faults_of(&effects, path, &sources);
            used.extend(files);
            if !faults.is_empty() {
                failed += 1;
                println!("move {number}: {}", faults.iter().map(String::as_str).collect::<Vec<_>>().join("; "));
                for cause in faults {
                    *by_cause.entry(cause).or_insert(0) += 1;
                }
            }
        }
        let bytes: u64 = used.iter().filter_map(|f| std::fs::metadata(f).ok()).map(|m| m.len()).sum();
        println!("{} made moves, {failed} fail; the {} files they are and name: {:.1} MB", made.len(), used.len(), bytes as f64 / 1e6);
        for (cause, moves) in &by_cause {
            println!("{moves} moves: {cause}");
        }
        assert!(!made.is_empty() && failed == 0, "{failed} of {} made moves fail", made.len());
    }

    /// The faults of a made-up made file are named, each once, and a whole one has none.
    #[test]
    fn the_folder_check_names_each_fault_of_a_made_file() {
        let effects = std::env::temp_dir().join(format!("fr3d-made-check-{}", std::process::id()));
        std::fs::create_dir_all(effects.join("made")).expect("a folder of the test's own");
        let check = |name: &str, steps: &str| {
            let path = effects.join("made").join(name);
            std::fs::write(&path, format!(r#"{{"format":1,"move":{{"rate":30,"end":60,"steps":[{steps}]}},"files":{{}}}}"#)).expect("written");
            faults_of(&effects, &path, &player_sources()).0.into_iter().collect::<Vec<_>>()
        };
        assert_eq!(check("1.json", r#"{"at":1,"to":1,"do":"knock_back","who":1}"#), Vec::<String>::new());
        let bad = r#"{"at":1,"to":1,"do":"no_such_step"},{"at":90,"to":90,"do":"knock_back"},{"at":2,"to":2,"do":"sound"},{"at":3,"to":3,"do":"sound","waves":["made/none.wav"]}"#;
        assert_eq!(check("2.json", bad), ["a sound with no wave", "a step out of the move's length: knock_back", "a step the player does not name: no_such_step", "a wav file named and not there"]);
        let _ = std::fs::remove_dir_all(&effects);
    }

    /// A model takes the light the move names from that frame, two of one frame being the main and the second; all nothing puts
    /// it back under the scene's.
    #[test]
    fn a_model_takes_the_moves_light() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":60,"steps":[
                {"at":0,"to":60,"do":"model","handle":3,"file":"made/coin.gfbmdl"},
                {"at":10,"to":10,"do":"model_light","handle":3,"dir":[0,-2,0]},
                {"at":10,"to":10,"do":"model_light","handle":3,"dir":[0,3,0]},
                {"at":40,"to":40,"do":"model_light","handle":3,"dir":[0,0,0]}]},
              "files":{},"models":{"made/coin.gfbmdl":"models/coin.glb"}}"#,
        )
        .expect("the made-up move reads");
        let at = |f: f32| m.models(f, anchor).remove(0).light;
        assert_eq!(at(5.), None);
        assert_eq!(at(20.), Some([[0., -1., 0.], [0., 1., 0.]]));
        assert_eq!(at(45.), None);
    }

    /// The light of the first model of a made-up move at frame 40, the user turned `yaw`: its steps beside one model on track 10.
    fn first_light(steps: &str, yaw: f32) -> [f32; 3] {
        let text = r#"{"format":1,"move":{"rate":30,"end":90,"steps":[{"at":0,"to":90,"do":"model","handle":10,"file":"made/coin.gfbmdl"},STEPS]},"files":{},"models":{"made/coin.gfbmdl":"models/coin.glb"}}"#;
        let made = Made::parse(&text.replace("STEPS", steps)).expect("the made-up move reads");
        made.models(40., |_, _| Anchor { pos: [0.; 3], yaw })[0].light.expect("a light is on")[0]
    }


    #[test]
    fn the_height_of_a_sheet_under_a_point_is_its_own_mesh_s() {
        let mesh: super::MeshData = serde_json::from_str(r#"{"pos":[[-1,0.4,-1],[1,0.6,-1],[1,0.6,1],[-1,0.4,1]],"uv":[[0,0],[1,0],[1,1],[0,1]],"tris":[0,1,2,0,2,3]}"#).unwrap();
        let close = |h: Option<f32>, y: f32| assert!((h.expect("a triangle over it") - y).abs() < 1e-5, "{h:?}");
        close(super::sheet_under(&mesh, |p| p, 0., 0.), 0.5);
        close(super::sheet_under(&mesh, |p| p, 0.5, -0.5), 0.55);
        assert_eq!(super::sheet_under(&mesh, |p| p, 1.5, 0.), None);
        // Moved to (10, 1, 20), twice as large and turned a quarter about the upright.
        let place = |[x, y, z]: [f32; 3]| [10. + 2. * z, 1. + 2. * y, 20. - 2. * x];
        close(super::sheet_under(&mesh, place, 10., 20.), 2.);
        close(super::sheet_under(&mesh, place, 10., 19.), 2.1);
    }

    #[test]
    fn a_move_of_one_track_cuts_to_the_foe_alone() {
        let ten = r#"{"at":185,"to":185,"do":"camera_to","who":1,"pos":[350,200,500],"look":[0,60,0],"fov":40,"rate":100,"variant":10}"#;
        let others = r#",{"at":185,"to":185,"do":"camera_spot","spot":2,"pos":[600,250,900],"look":[0,60,100],"fov":40,"variant":13},{"at":185,"to":185,"do":"camera_pos","pos":[0,50,0],"fov":36,"relative":1,"variant":112}"#;
        let of = |steps: String| super::Made::parse(&format!(r#"{{"format":1,"move":{{"rate":60,"end":200,"steps":[{steps}]}},"files":{{}}}}"#)).expect("the made-up move reads");
        let made = of(ten.to_string());
        let shot = made.camera(186.).to.expect("a shot");
        assert_eq!((shot.who, shot.eye), (1, [350., 200., 500.]));
        assert!(made.cuts().iter().all(|(s, o)| s.who != 2 && o.is_none_or(|o| o.who != 2)));
        assert_eq!(of(format!("{ten}{others}")).camera(186.).to.map(|s| s.who), Some(2), "with the farther tracks left in, the shot between the two stands last");
    }

    #[test]
    fn of_two_model_lights_of_one_frame_the_one_numbered_21_plays() {
        let pair = r#"{"at":30,"to":30,"do":"model_light","handle":11,"dir":[-0.3,-0.5,0.6],"variant":20},{"at":30,"to":30,"do":"model_light","handle":11,"dir":[-0.3,-0.5,-0.6],"variant":21}"#;
        let way = first_light(pair, 0.);
        assert!(near(way, [0.3586, -0.5976, -0.7171]), "{way:?}");
    }

    #[test]
    fn a_model_lights_way_has_its_x_on_the_shots_side_of_the_row() {
        let light = r#"{"at":30,"to":30,"do":"model_light","handle":11,"dir":[1,0,0]}"#;
        assert!(near(first_light(light, 0.), [-1., 0., 0.]), "{:?}", first_light(light, 0.));
        let quarter = std::f32::consts::FRAC_PI_2;
        let at = Anchor { pos: [0.; 3], yaw: quarter }.place([-1., 0., 0.]);
        let long = at.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!(near(first_light(light, quarter), at.map(|v| v / long)), "{:?}", first_light(light, quarter));
    }

    #[test]
    fn a_programs_colour_follows_its_models_animation() {
        let program: Program = serde_json::from_str(r#"{"shader":"","blend":"over","colours":[[0,0,0,1]],"colour_tracks":{"0":[[0,0,0,0],[0.26666668,1,1,1]]}}"#).expect("reads");
        assert_eq!(program.colours_at(8. / 60.), [[0.5, 0.5, 0.5, 1.]]);
    }

    #[test]
    fn a_light_on_a_track_with_no_model_lights_the_moves_models_and_one_on_a_models_track_that_model_alone() {
        let made = |light: u32| {
            let json = r#"{"format":1,"move":{"rate":30,"end":60,"steps":[
                {"at":0,"to":60,"do":"model","handle":10,"file":"made/coin.gfbmdl"},{"at":0,"to":60,"do":"model","handle":15,"file":"made/coin.gfbmdl"},
                {"at":0,"to":0,"do":"model_light","handle":LIGHT,"dir":[0,-1,0]}]},"files":{},"models":{"made/coin.gfbmdl":"models/coin.glb"}}"#;
            let m = Made::parse(&json.replace("LIGHT", &light.to_string())).expect("the made-up move reads");
            m.models(5., anchor).into_iter().map(|x| x.light.is_some()).collect::<Vec<_>>()
        };
        assert_eq!(made(11), [true, true]);
        assert_eq!(made(15), [false, true]);
    }

    /// The user asked for an attack's clip by its number (30 to 42) attacks then; an attack step, where there is one, says when.
    #[test]
    fn the_users_clip_by_an_attacks_number_is_its_attack() {
        let secs = |steps: &str| Made::parse(&format!(r#"{{"format":1,"move":{{"rate":30,"end":90,"steps":[{steps}]}},"files":{{}}}}"#)).expect("reads").attack_secs(0);
        assert_eq!(secs(r#"{"at":60,"to":60,"do":"motion","who":0,"motion":31}"#), 2.);
        assert_eq!(secs(r#"{"at":30,"to":30,"do":"attack_motion","who":0,"motion":31},{"at":60,"to":60,"do":"motion","who":0,"motion":31}"#), 1.);
        assert_eq!(secs(r#"{"at":60,"to":60,"do":"motion","who":1,"motion":31},{"at":60,"to":60,"do":"motion","who":0,"motion":8}"#), 0.);
    }

    /// Every Pokemon hidden or shown at once: the two of the move and the others.
    #[test]
    fn all_the_pokemon_are_hidden_and_shown_at_once() {
        let m = Made::parse(r#"{"format":1,"move":{"rate":30,"end":90,"steps":[{"at":10,"to":10,"do":"visible_all","visible":0},{"at":20,"to":20,"do":"visible_all","visible":1}]},"files":{}}"#)
            .expect("the made-up move reads");
        let at = |f: f32| {
            let stage = m.stage(f, anchor);
            (stage.visible, stage.others)
        };
        assert_eq!((at(5.), at(15.), at(25.)), (([true; 2], true), ([false; 2], false), ([true; 2], true)));
    }

    #[test]
    fn a_particle_turned_to_a_pokemon_fires_toward_it() {
        let made = |step: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":200,"steps":[{{"at":0,"to":100,"do":"particle","handle":1,"file":"f"}},
                  {{"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":2,"pos":[0,0,0]}},
                  {{"at":0,"to":0,"do":"particle_turn","handle":1,"rot":[0,180,0]}},{step}
                  {{"at":90,"to":90,"do":"sound"}}]}},"files":{{"f":[{{"count":1,"life":100,"size":[50,50,50],"push":10,"direction":[0,0,1]}}]}}}}"#
            ))
            .expect("the made-up move reads")
        };
        // The target stands at z -2 facing +z, the user at z 1. Turned half round the particle leaves it going -z; turned to the
        // user afterwards, it goes +z.
        let away = made("");
        let to_user = made(r#"{"at":0,"to":0,"do":"particle_turn_to","handle":1,"toward":0},"#);
        assert!(away.sprites(5., anchor)[0].pos[2] < -2.);
        let at = to_user.sprites(5., anchor)[0].pos;
        assert!(at[2] > -2. && at[0].abs() < 1e-4, "{at:?}");
    }

    /// TAUNT and four more ask the target for a clip by an attack's number: it plays its own attack (30, the reading) or its
    /// special one (the others). The user's own such clip is its attack, timed by `attack_secs`.
    #[test]
    fn the_targets_clip_by_an_attacks_number_is_its_own_attack() {
        let of = |who: usize, motion: u32| {
            let text = r#"{"format":1,"move":{"rate":30,"end":90,"steps":[{"at":30,"to":30,"do":"motion","who":WHO,"motion":N}]},"files":{}}"#;
            Made::parse(&text.replace("WHO", &who.to_string()).replace('N', &motion.to_string())).expect("reads").slot_clip(0, who)
        };
        assert_eq!(of(1, 31), Some((1., 6)));
        assert_eq!(of(1, 30), Some((1., 3)));
        assert_eq!(of(1, 16), None, "its hurt is played by another rule");
        assert_eq!(of(0, 31), None, "the user's is its attack");
    }

    #[test]
    fn without_a_row_the_step_s_number_splits_between_the_two_class_clips() {
        let of = |game: &str, motion: u32| {
            let text = r#"{"format":1,"move":{"game":"GAME","rate":60,"end":200,"steps":[{"at":90,"to":90,"do":"attack_motion","who":0,"motion":N}]},"files":{}}"#;
            Made::parse(&text.replace("GAME", game).replace('N', &motion.to_string())).expect("reads").attack_number()
        };
        assert_eq!(of("letsgo", 38), Some(38), "EXPLOSION's");
        assert_eq!(of("letsgo", 16), None, "no attack motion");
        assert_eq!(of("bdsp", 38), None, "Brilliant Diamond's file");
        assert_eq!([30, 32, 37].map(super::attack_split), [3, 3, 3]);
        assert_eq!([31, 38, 41].map(super::attack_split), [6, 6, 6]);
    }

    #[test]
    fn a_motion_by_its_slot_starts_that_bodys_attack_or_special_clip_at_its_frame() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":90,"steps":[
                {"at":12,"to":12,"do":"clip_slot","who":0,"index":5},{"at":39,"to":39,"do":"clip_slot","who":1,"index":8}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        assert!((m.attack_secs(0) - 12. / 30.).abs() < 1e-5);
        assert_eq!(m.slot_clip(0, 0).map(|(_, clip)| clip), Some(3));
        let (secs, clip) = m.slot_clip(0, 1).expect("the target's");
        assert!((secs - 39. / 30.).abs() < 1e-5 && clip == 6, "{secs} {clip}");
        let plain = Made::parse(r#"{"format":1,"move":{"rate":30,"end":90,"steps":[]},"files":{}}"#).expect("reads");
        assert!(plain.slot_clip(0, 0).is_none());
    }

    #[test]
    fn each_hit_of_a_chain_attack_plays_its_own_window() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":90,"hits":[[0,39],[40,69]],"steps":[
                {"at":6,"to":6,"do":"attack_motion","who":0},{"at":9,"to":9,"do":"knock_back","who":1},
                {"at":45,"to":45,"do":"attack_motion","who":0},{"at":55,"to":55,"do":"knock_back","who":1}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-5, "{a} {b}");
        // The first hit: its window. The last one defined runs to the move's end, and a later hit plays it again.
        for (turn, from, secs, hit, attack) in [(0, 0., 39., 9., 6.), (1, 40., 50., 15., 5.), (2, 40., 50., 15., 5.)] {
            near(m.frame(turn, 0.), from);
            near(m.secs(turn), secs / 30.);
            near(m.hit_secs(turn), hit / 30.);
            near(m.attack_secs(turn), attack / 30.);
        }
        let plain = Made::parse(r#"{"format":1,"move":{"rate":30,"end":90,"steps":[]},"files":{}}"#).expect("reads");
        near(plain.frame(2, 1.), 30.);
        near(plain.secs(2), 3.);
    }

    #[test]
    fn a_camera_eases_where_its_step_says_and_a_shake_swings_as_often_as_it_says() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":60,"steps":[
                {"at":0,"to":10,"do":"camera_to","pos":[1,0,0],"look":[0,0,0]},
                {"at":20,"to":30,"do":"camera_to","pos":[2,0,0],"look":[0,0,0],"ease":7},
                {"at":0,"to":40,"do":"camera_shake","srate":10,"erate":10,"dec":5,"axis":2}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        assert_eq!((m.camera(5.).ease, m.camera(25.).ease), (0, 7));
        assert!(m.shake(1.) > 0. && m.shake(3.) > 0. && m.shake(5.) < 0. && m.shake(9.) > 0.);
        assert_eq!((m.shake_axis(5.), m.shake_axis(50.)), (2, 0));
    }

    /// BUG-5e1a7bb2, section 2 (design/move-easings-1231.md): 1 to 15 in threes (slow first, fast first, both ends), each three
    /// steeper: sine, square, cube, fourth, fifth. 16 and up are not known and keep the smooth step.
    #[test]
    fn a_steps_ease_number_gives_its_curve() {
        let half = std::f32::consts::FRAC_PI_2;
        let near = |ease: u32, k: f32, done: f32| assert!((super::eased(ease, k) - done).abs() < 1e-5, "ease {ease} at {k}: {}", super::eased(ease, k));
        near(0, 0.25, 0.25);
        near(1, 0.25, 1. - (0.25 * half).cos());
        near(2, 0.25, 0.382_683_4);
        near(2, 0.5, std::f32::consts::FRAC_1_SQRT_2);
        near(3, 0.25, 0.146_446_6);
        for (ease, quarter, middle) in [(4, 0.0625, 0.25), (5, 0.4375, 0.75), (6, 0.125, 0.5), (7, 0.015625, 0.125), (8, 0.578125, 0.875),
            (9, 0.0625, 0.5), (10, 0.00390625, 0.0625), (11, 0.683_593_75, 0.9375), (12, 0.03125, 0.5), (13, 0.0009765625, 0.03125),
            (14, 0.762_695_3, 0.96875), (15, 0.015625, 0.5), (17, 0.15625, 0.5), (29, 0.15625, 0.5)]
        {
            near(ease, 0.25, quarter);
            near(ease, 0.5, middle);
        }
        for ease in 0..=30 {
            near(ease, 0., 0.);
            near(ease, 1., 1.);
        }
    }

    #[test]
    fn hyper_beams_lens_has_left_the_smoke_by_the_time_it_fills_the_target() {
        // Its two camera steps round the hit (Let's Go's waza 63), in Let's Go's own units about the target's point.
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":440,"steps":[
                {"at":260,"to":338,"do":"camera_to","pos":[120,20,340],"look":[0,10,40]},
                {"at":339,"to":440,"do":"camera_to","pos":[240,30,600],"look":[0,15,0],"ease":8}]},"files":{}}"#,
        )
        .expect("the made-up move reads");
        let lens = |frame: f32| {
            let c = m.camera(frame);
            let (from, to, k) = (c.from.expect("a shot before").eye, c.to.expect("a shot").eye, super::eased(c.ease, c.k));
            (0..3).map(|i| (from[i] + (to[i] - from[i]) * k).powi(2)).sum::<f32>().sqrt() / 100.
        };
        assert!((lens(355.) - 4.76).abs() < 0.01, "{}", lens(355.));
        assert!((lens(376.) - 5.74).abs() < 0.01, "{}", lens(376.));
        assert!((lens(440.) - 6.47).abs() < 0.01, "{}", lens(440.));
    }

    /// A particle that flies along +x at a tenth of a metre a frame, and its child emitter.
    fn parent_and(child: &str) -> Made {
        let text = r#"{"format":1,"move":{"rate":60,"end":90,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
            {"count":1,"life":20,"push":10,"direction":[1,0,0],"size":[1,1,1],"colour":[[0,1,0,0]]},CHILD]}}"#;
        Made::parse(&text.replace("CHILD", child)).expect("the made-up move reads")
    }

    /// Where the child's particles are along x at a frame, in order.
    fn trail_at(m: &Made, frame: f32) -> Vec<f32> {
        let mut out: Vec<f32> = m.sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).iter().filter(|s| s.emitter == 1).map(|s| (s.pos[0] * 100.).round() / 100.).collect();
        out.sort_by(f32::total_cmp);
        out
    }

    #[test]
    fn a_child_emitter_is_born_where_its_parent_particle_is_as_it_goes() {
        let m = parent_and(r#"{"born_of":{"emitter":0,"at":0},"count":1,"every":5,"duration":20,"life":30,"size":[1,1,1]}"#);
        assert_eq!(trail_at(&m, 15.), [0., 0.5, 1., 1.5]);
        // Its particles outlive the parent's, which is gone at 20 and bears no more.
        assert_eq!(trail_at(&m, 25.), [0., 0.5, 1., 1.5]);
    }

    #[test]
    fn a_child_of_a_child_is_born_where_its_own_parents_particles_are() {
        let m = parent_and(r#"{"born_of":{"emitter":0,"at":0},"count":1,"every":5,"duration":20,"life":30,"size":[1,1,1]},{"born_of":{"emitter":1,"at":0},"count":1,"every":50,"duration":20,"life":30,"size":[1,1,1]}"#);
        let mut at: Vec<f32> = m.sprites(15., |_, _| Anchor { pos: [0.; 3], yaw: 0. }).iter().filter(|s| s.emitter == 2).map(|s| (s.pos[0] * 100.).round() / 100.).collect();
        at.sort_by(f32::total_cmp);
        assert_eq!(at, [0., 0.5, 1., 1.5]);
    }

    #[test]
    fn a_damped_particle_loses_its_share_of_the_speed_laid_on_over_its_life_too() {
        let at = |damped: &str| {
            let m = lone(&format!(r#"{{"count":1,"life":50,"size":[1,1,1],"velocity":[0,10,0],"drag":0.5{damped}}}"#));
            m.sprites(3., anchor)[0].pos[1]
        };
        // (the user stands 1 up: the rest is how far it has gone)
        assert!((at("") - 1.3).abs() < 1e-4, "{}", at(""));
        assert!((at(r#","damps_all":true"#) - 1.175).abs() < 1e-4, "{}", at(r#","damps_all":true"#));
    }

    #[test]
    fn a_noise_field_strays_each_particle_from_its_straight_way_and_no_farther_than_its_strength_carries() {
        // PRESENT's sparks: Brilliant Diamond's noise module. Two born at one place with one speed take two ways.
        let at = |more: &str| {
            let m = brilliant(&format!(r#"{{"count":2,"life":50,"size":[1,1,1],"velocity":[0,10,0]{more}}}"#));
            m.sprites(20., anchor).iter().map(|s| s.pos).collect::<Vec<_>>()
        };
        let straight = at("");
        assert_eq!(straight[0], straight[1], "nothing else parts them");
        assert_eq!(at(r#","noise":{"over":[[0,0,0,0]],"frequency":0.05}"#), straight, "a field of no strength moves nothing");
        let strayed = at(r#","noise":{"over":[[0,5,5,5]],"frequency":0.05}"#);
        let off = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt();
        for p in &strayed {
            let far = off(*p, straight[0]);
            assert!(far > 0.02, "it strays: {far} m");
            assert!(far <= 3f32.sqrt() * 5. * 20. * UNIT + 1e-4, "no farther than the strength carries in its age: {far} m");
        }
        assert!(off(strayed[0], strayed[1]) > 0.01, "each its own way: {strayed:?}");
    }

    #[test]
    fn a_particle_that_comes_down_on_its_floor_is_gone_and_its_child_is_born_there() {
        let text = r#"{"format":1,"move":{"rate":60,"end":90,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
            {"count":1,"life":20,"push":10,"direction":[0,-1,0],"floor":-50,"size":[1,1,1],"colour":[[0,1,0,0]]},
            {"born_of":{"emitter":0,"at":1,"hit":true},"count":1,"every":50,"duration":20,"life":30,"size":[1,1,1]}]}}"#;
        let m = Made::parse(text).expect("the made-up move reads");
        let of = |frame: f32, n: usize| -> Vec<f32> {
            m.sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).iter().filter(|s| s.emitter == n).map(|s| (s.pos[1] * 100.).round() / 100.).collect()
        };
        assert_eq!(of(4., 0), [-0.4]);
        assert!(of(6., 0).is_empty(), "gone at the floor");
        assert!(of(4., 1).is_empty(), "no child before the hit");
        assert_eq!(of(8., 1), [-0.5]);
    }

    /// HAIL while it stands: its stones hop on the ground and lie there for a while (Brilliant Diamond's collision: an eighth of
    /// the speed kept, a tenth of the life lost each time). Flown on through the ground, almost none was in any picture.
    /// BUG-5e1a7c35 (EARTH POWER's rocks stood apart, all one way): a mesh that stands along its flight is told the way it left the ring.
    #[test]
    fn a_mesh_that_stands_along_its_flight_is_told_its_way_also_once_it_has_stopped() {
        let made = Made::parse(r#"{"format":1,"move":{"rate":30,"end":90,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
            {"count":4,"parts":4,"duration":1,"life":60,"speed":10,"drag":0.5,"shape":"circle","radius":[100,100,100],"size":[1,1,1],"draw":"mesh","stands":"way",
             "mesh":{"pos":[[0,0,0],[1,0,0],[0,0,1]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}}]}}"#).expect("reads");
        for frame in [3., 50.] {
            let rocks = made.sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. });
            assert_eq!(rocks.len(), 4);
            for rock in rocks {
                let (way, out) = (rock.along.expect("its way"), [rock.pos[0], rock.pos[2]]);
                let far = (out[0] * out[0] + out[1] * out[1]).sqrt();
                assert!((way[0] * out[0] + way[2] * out[1]) / far > 0.999, "straight out from the ring's middle at {frame}: {way:?} {out:?}");
            }
        }
    }

    /// BUG-5e1a7c33 (PAY DAY's coins hang in the air): a particle pulled down comes down, and its file's ground holds it.
    #[test]
    fn a_pulled_particle_comes_down_and_rests_on_its_ground() {
        let made = |ground: &str| Made::parse(&format!(r#"{{"format":1,"move":{{"rate":60,"end":90,"steps":[{{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}}]}},"files":{{"f":[
            {{"count":1,"life":60,"push":5,"direction":[0,1,0],"fall":[0,-0.5,0]{ground},"size":[1,1,1]}}]}}}}"#)).expect("reads");
        // (the target's feet are the battle floor, the user's middle 0.3 m up)
        let y = |m: &Made, frame: f32| m.sprites(frame, |who, _| Anchor { pos: [0., if who == 1 { 0. } else { 0.3 }, 0.], yaw: 0. })[0].pos[1];
        let held = made(r#","ground":{"at":0,"keep":1,"hits":1,"slide":1,"world":true}"#);
        assert!(y(&held, 10.) > 0.3, "up first: {}", y(&held, 10.));
        assert_eq!([y(&held, 40.), y(&held, 55.)], [0., 0.], "then on the ground, and it lies there");
        assert!(y(&made(""), 55.) < 0., "with no ground said it falls on through");
        // PAY DAY's coins by their own rows (METAPOD: its middle 0.3 m up): no higher than the rows carry them, and all lie at the end
        let coins = Made::parse(r#"{"format":1,"move":{"rate":60,"end":200,"steps":[{"at":0,"to":100,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
            {"count":30,"duration":2,"every":22,"life":100,"speed":7.5,"push":5,"direction":[0,1,0],"radius":[3.22,3.22,3.22],"shape":"ball","arc":4.1888,"arc_from":-2.0944,
             "tilt":[-1.5708,0,0],"fall":[0,-0.15,0],"drag":0.95,"ground":{"at":0,"keep":1,"hits":1,"slide":1,"world":true},"size":[0.5,0.5,0.5]}]}}"#).expect("reads");
        let heights = |frame: f32| -> Vec<f32> { coins.sprites(frame, |_, node| Anchor { pos: [0., if node == 0 { 0. } else { 0.3 }, 0.], yaw: 0. }).iter().map(|s| s.pos[1]).collect() };
        let most = (1..100).flat_map(|f| heights(f as f32)).fold(0., f32::max);
        assert!(most > 0.6 && most < 2.2, "they spray up and come down: {most}");
        // Two thrown nearly straight up meet the floor only near frame 104, after their life: by the row, 248 units up at most
        // (12.5 a frame, drag 0.95) and 3 a frame down (the damped pull), so at 95 they are still coming down; none hangs.
        let at95 = heights(95.);
        assert!(at95.len() >= 30 && at95.iter().all(|&y| y >= 0.) && at95.iter().filter(|&&y| y == 0.).count() >= at95.len() - 2, "all but the two highest lie on the ground: {at95:?}");
        assert!(at95.iter().zip(heights(99.)).all(|(&was, now)| if was == 0. { now == 0. } else { now < was }), "what lies stays, what is up still comes down: {at95:?} {:?}", heights(99.));
        // (the design's pay_days_coins_lie_on_the_floor_to_the_end: a coin once on the floor never moves again)
        // At 80 a coin is down where its throw's upright share is at most 0.55 ((5 + 7.5 u) x 19.7 + 3.2 u <= the pull's 181
        // units), which of a ball within its arc is two in three: 20 of 30 expected.
        let places = |frame: f32| -> Vec<[f32; 3]> { coins.sprites(frame, |_, node| Anchor { pos: [0., if node == 0 { 0. } else { 0.3 }, 0.], yaw: 0. }).iter().map(|s| s.pos).collect() };
        let (at80, later) = (places(80.), places(95.));
        let down = at80.iter().filter(|p| p[1] == 0.).count();
        assert!((15..=25).contains(&down) && at80.iter().zip(&later).filter(|(p, _)| p[1] == 0.).all(|(p, q)| p == q), "they lie still: {down} {at80:?} {later:?}");
    }

    /// A particle thrown up from 0.3 m over a floor at nought, over Let's Go's plane `ground`; its height at `frame`.
    fn over_ground(ground: &str, frame: f32) -> f32 {
        let m = Made::parse(&format!(r#"{{"format":1,"move":{{"rate":60,"end":300,"steps":[{{"at":0,"to":300,"do":"particle","handle":1,"file":"f"}}]}},"files":{{"f":[
            {{"count":1,"life":200,"push":5,"direction":[0,1,0],"fall":[0,-0.5,0],"ground":{ground},"size":[1,1,1]}}]}}}}"#)).expect("reads");
        m.sprites(frame, |who, _| Anchor { pos: [0., if who == 1 { 0. } else { 0.3 }, 0.], yaw: 0. })[0].pos[1]
    }

    #[test]
    fn a_ground_with_two_hits_bounces_once() {
        let two = r#"{"at":0,"keep":0.5,"hits":2,"slide":1,"world":true}"#;
        let heights: Vec<f32> = (0..150).map(|f| over_ground(two, f as f32)).collect();
        let first = heights.iter().position(|&y| y == 0.).expect("comes down");
        let top = heights[first..].iter().copied().fold(0., f32::max);
        assert!(top > 0.02 && top < heights[..first].iter().copied().fold(0., f32::max), "it rises again, lower: {top}");
        assert_eq!(heights[120..], [0.; 30], "and rests at the second hit");
        let stuck = r#"{"at":0,"keep":0.5,"hits":2,"slide":1,"kind":1,"world":true}"#;
        assert!((first..150).all(|f| over_ground(stuck, f as f32) == 0.), "kind 1 rests at the first");
    }

    #[test]
    fn a_ground_of_the_world_is_the_floor_not_the_emitters_point() {
        let floor = r#"{"at":0,"keep":1,"hits":1,"slide":1,"world":true}"#;
        assert_eq!(over_ground(floor, 150.), 0., "on the battle floor");
        let own = r#"{"at":0,"keep":1,"hits":1,"slide":1,"world":false}"#;
        assert_eq!(over_ground(own, 150.), 0.3, "at the emitter's own height");
    }

    #[test]
    fn a_particle_that_keeps_part_of_its_life_on_its_floor_hops_and_lies_there() {
        let text = r#"{"format":1,"move":{"rate":60,"end":90,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
            {"count":1,"life":40,"push":10,"direction":[0,-1,0],"fall":[0,-1,0],"floor":-50,"bounce":[0.5,0.1],"size":[1,1,1]}]}}"#;
        let m = Made::parse(text).expect("the made-up move reads");
        let of = |frame: f32| -> Vec<f32> {
            m.sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).iter().map(|s| (s.pos[1] * 100.).round() / 100.).collect()
        };
        for frame in 0..21 {
            assert!(of(frame as f32).iter().all(|&y| y >= -0.5), "never through the floor: {frame} {:?}", of(frame as f32));
        }
        assert!(of(12.)[0] > -0.3, "up again after it came down: {:?}", of(12.));
        assert_eq!(of(21.), [-0.5], "then it lies there");
        assert!(of(25.).is_empty(), "and its life is taken by lying: {:?}", of(25.));
    }

    #[test]
    fn a_child_emitter_starts_at_its_share_of_the_parents_life() {
        let m = parent_and(r#"{"born_of":{"emitter":0,"at":1},"count":1,"every":50,"duration":20,"life":30,"size":[1,1,1]}"#);
        assert!(trail_at(&m, 19.).is_empty());
        assert_eq!(trail_at(&m, 30.), [2.]);
    }

    /// Two emitters of one set at rate 60, the second born of the first where its words say so.
    fn of_two(parent: &str, child: &str) -> Made {
        let text = r#"{"format":1,"move":{"rate":60,"end":90,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[PARENT,CHILD]}}"#;
        Made::parse(&text.replace("PARENT", parent).replace("CHILD", child)).expect("the made-up move reads")
    }

    fn born_of(m: &Made, frame: f32, emitter: usize) -> Vec<Sprite> {
        m.sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).into_iter().filter(|s| s.emitter == emitter).collect()
    }

    #[test]
    fn a_child_that_fires_once_bears_one_particle_to_each_of_its_parents() {
        let parent = r#"{"count":1,"every":2,"duration":6,"life":32,"size":[1,1,1]}"#;
        let m = of_two(parent, r#"{"born_of":{"emitter":0,"at":0.1},"count":1,"every":2,"duration":2,"life":16,"size":[1,1,1]}"#);
        assert_eq!(born_of(&m, 12., 1).len(), 3);
        // (as long as its parent's life, which is what the maker wrote before: twelve)
        let long = of_two(parent, r#"{"born_of":{"emitter":0,"at":0.1},"count":1,"every":2,"duration":32,"life":16,"size":[1,1,1]}"#);
        assert_eq!(born_of(&long, 12., 1).len(), 12);
    }

    #[test]
    fn a_child_born_at_its_parents_death_that_fires_once_fires_once() {
        let m = of_two(r#"{"count":1,"every":2,"duration":6,"life":10,"size":[1,1,1]}"#, r#"{"born_of":{"emitter":0,"at":1},"count":1,"every":4,"duration":2,"life":30,"size":[1,1,1]}"#);
        assert_eq!(born_of(&m, 25., 1).len(), 3);
    }

    /// BUG-5e1a7c92: a child's own delay is not added to its share of the parent's life: MEGAHORN's flash came 16 frames late,
    /// and a child whose delay ran past its parent's life was never born.
    #[test]
    fn a_childs_own_delay_is_not_added_to_its_share() {
        let parent = r#"{"count":1,"every":50,"duration":1,"life":16,"size":[1,1,1]}"#;
        let child = r#"{"born_of":{"emitter":0,"at":0.6},"delay":15,"count":1,"every":50,"duration":2,"life":16,"size":[1,1,1]}"#;
        let m = of_two(parent, child);
        assert!(born_of(&m, 9., 1).is_empty());
        assert_eq!(born_of(&m, 11., 1).len(), 1);
    }

    /// BUG-5e1a7c2f: FIRE SPIN's glow is hung over its band by keys counted from the set's start.
    #[test]
    fn a_childs_own_movement_counts_from_the_childs_start() {
        let m = of_two(r#"{"count":1,"every":20,"duration":22,"life":40,"size":[1,1,1]}"#,
            r#"{"born_of":{"emitter":0,"at":0},"count":1,"every":2,"duration":2,"life":30,"size":[1,1,1],"follows":false,"path":[[0,0,5,0],[12,0,80,0]]}"#);
        let over = born_of(&m, 25., 1).iter().map(|s| s.pos[1]).collect::<Vec<_>>();
        assert_eq!(over.len(), 2);
        assert!(over.iter().all(|y| (y - 0.05).abs() < 1e-4), "{over:?}");
    }

    #[test]
    fn an_emitters_own_movement_counts_from_its_sets_start() {
        let m = of_two(r#"{"count":1,"every":6,"duration":8,"delay":4,"life":30,"size":[1,1,1],"follows":false,"path":[[0,0,5,0],[12,0,80,0]]}"#,
            r#"{"born_of":{"emitter":0,"at":0},"count":0,"life":1,"size":[1,1,1]}"#);
        let y = born_of(&m, 12., 0).iter().map(|s| s.pos[1]).collect::<Vec<_>>();
        assert!(y.iter().any(|y| (y - 0.425).abs() < 1e-3), "born at 10, six frames after the delay: {y:?}");
    }

    /// The widths of the parents' particles and of their children's, each set in order.
    fn widths_taken(chance: f32) -> (Vec<f32>, Vec<f32>) {
        let parent = format!(r#"{{"count":4,"duration":1,"life":30,"size":[10,10,10],"size_random":[{chance},{chance},{chance}]}}"#);
        let m = of_two(&parent, r#"{"born_of":{"emitter":0,"at":0,"inherit":["size"]},"count":1,"every":2,"duration":2,"life":20,"size":[12,12,12]}"#);
        let widths = |emitter| {
            let mut w = born_of(&m, 1., emitter).iter().map(|s| s.size[0]).collect::<Vec<_>>();
            w.sort_by(f32::total_cmp);
            w
        };
        (widths(0), widths(1))
    }

    #[test]
    fn a_child_that_takes_its_parents_size_takes_that_particles_own() {
        let (parents, children) = widths_taken(0.5);
        assert_eq!((parents.len(), children.len()), (4, 4));
        assert!(parents.first() < parents.last(), "they differ: {parents:?}");
        for (p, c) in parents.iter().zip(&children) {
            assert!((c / p - 1.2).abs() < 1e-3, "{parents:?} {children:?}");
        }
    }

    #[test]
    fn a_child_of_a_parent_with_no_chance_size_is_as_today() {
        let (_, children) = widths_taken(0.);
        assert!(children.iter().all(|c| (c - 12. * UNIT).abs() < 1e-5), "{children:?}");
    }

    /// The turn about x (radians, turned back into the row's own sign) of each particle of a turning mesh at a frame.
    fn turned(more: &str, count: u32, frame: f32) -> Vec<f32> {
        let m = brilliant(&format!(r#"{{"count":{count},"duration":1,"life":60,"size":[1,1,1],"draw":"mesh","turn3":[[-2.9671,0],[0,0],[0,0]],"spin_across":[[0.0582,0],[0,0]]{more},"mesh":{{"pos":[[0,0,0],[1,0,0],[0,0,1]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}}}}"#));
        m.sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).iter().map(|s| s.turn3.expect("a turn")[0]).collect()
    }

    const QUARTER: &str = r#","spin_across_keys":[[[0,1],[0.25,0]],[]]"#;

    /// BUG-5e1a7c35: EARTH POWER's slabs turn for a quarter of their life and stand.
    #[test]
    fn a_turn_whose_curve_ends_at_a_quarter_of_the_life_turns_no_further() {
        for frame in [15., 30., 59.] {
            let x = turned(QUARTER, 1, frame)[0];
            assert!((x + 2.5306).abs() < 1e-3, "at {frame}: {x}");
        }
    }

    #[test]
    fn a_turn_with_no_keys_turns_all_its_life() {
        assert!((turned("", 1, 15.)[0] + 2.094).abs() < 1e-3);
    }

    #[test]
    fn a_turn_about_z_by_a_curve_is_the_sum_of_its_curve() {
        let turn = |frame: f32| brilliant(r#"{"count":1,"life":60,"size":[1,1,1],"spin":0.1,"spin_keys":[[0,1],[1,0]]}"#)
            .sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. })[0].turn;
        assert!((turn(59.) - turn(0.) - 3.).abs() < 0.01, "{}", turn(59.) - turn(0.));
    }

    #[test]
    fn a_turn_between_two_curves_is_each_particles_own() {
        let two = r#","spin_across_keys":[[[0,1],[0.25,0]],[]],"spin_across_keys_low":[[[0,0.5],[0.25,0]],[]]"#;
        let turns = turned(two, 16, 59.);
        assert_eq!(turns.len(), 16);
        assert!(turns.iter().all(|x| (-2.9671 + 0.217..=-2.9671 + 0.438).contains(x)), "{turns:?}");
        assert!(turns.iter().any(|x| (x - turns[0]).abs() > 0.01), "{turns:?}");
    }

    /// BUG-5e1a7c2f: the ring's white-hot edge.
    #[test]
    fn the_rim_is_nothing_face_on_and_its_whole_strength_edge_on() {
        let rim = [0., 1., 1., 2.5];
        assert_eq!([rim_at(rim, 1.), rim_at(rim, 0.), rim_at(rim, 0.5)], [0., 2.5, 1.25]);
        assert_eq!(rim_at([0., 1., 2., 2.5], 0.5), 0.625);
    }

    #[test]
    fn a_child_emitter_takes_its_parents_colour_where_it_says_so() {
        let of = |child: &str| parent_and(child).sprites(5., anchor).into_iter().find(|s| s.emitter == 1).expect("a child").rgba;
        assert_eq!(of(r#"{"born_of":{"emitter":0,"inherit":["colour"]},"count":1,"life":30,"size":[1,1,1]}"#)[..3], [1., 0., 0.]);
        assert_eq!(of(r#"{"born_of":{"emitter":0},"count":1,"life":30,"size":[1,1,1]}"#)[..3], [1., 1., 1.]);
    }

    #[test]
    fn a_brilliant_diamond_colour_is_a_screen_value() {
        let of = |game: &str| {
            let text = r#"{"format":1,"move":{"game":"GAME","rate":30,"end":30,"steps":[{"at":0,"to":30,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
                {"count":1,"life":20,"colour":[[0,1,0.5,0]],"tint_alpha":[[0,0.5]]}]}}"#;
            Made::parse(&text.replace("GAME", game)).expect("the made-up move reads").sprites(0., anchor)[0].linear()
        };
        let [r, g, b, a] = of("bdsp");
        assert!((r - 1.).abs() < 1e-4 && (g - 0.214).abs() < 0.01 && b == 0. && a == 0.5, "{r} {g} {b} {a}");
        assert_eq!(of("lgpe"), [1., 0.5, 0., 0.5]);
    }

    #[test]
    fn a_colour_that_takes_nothing_from_its_pictures_is_the_same_under_any_picture() {
        // TAKE DOWN's comet (BUG-5e1a7be6): three grey pictures over a mesh whose points are cream and salmon. The kind `colour` takes no
        // colour from them, so both of the two colours are the particle's own: times the picture the comet was black where they are.
        let m = Made::parse(
            r#"{"format":1,"move":{"game":"letsgo","rate":30,"end":30,"steps":[{"at":0,"to":30,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
                {"count":1,"life":20,"combine":"colour","blend":"over","colour":[[0,1,1,1]],"mesh":{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2],"colour":[[1,0,0],[1,1,1],[1,1,1]]},"picture":{"file":"p","across":1,"down":1,"frames":1,"linear":true}},
                {"count":1,"life":20,"combine":"colour","colour":[[0,0.5,0.25,1]],"colour_2":[[0,1,0,0]],"picture":{"file":"p","across":1,"down":1,"frames":1}}]}}"#,
        )
        .expect("the made-up move reads");
        for born in m.sprites(0., anchor) {
            assert_eq!(born.combine, Combine::Mix);
            assert_eq!(born.second, Some([born.rgba[0], born.rgba[1], born.rgba[2]]));
        }
    }

    #[test]
    fn a_user_its_move_spins_around_plays_no_clip_of_its_own() {
        // RAPID SPIN (BUG-5e1a7bea): four turns and no clip named. The player gave GENGAR its physical attack's clip, whose body goes
        // 0.94 m forward: turning, it swung round the spot and left its column of bands.
        let spins = |steps: &str| {
            let text = r#"{"format":1,"move":{"game":"bdsp","rate":30,"end":54,"steps":[STEPS]},"files":{}}"#;
            Made::parse(&text.replace("STEPS", steps)).expect("the made-up move reads").keeps_its_user_idle(0)
        };
        // DIG's charge (BUG-5e1a7c27): idle asked at the first frame and no clip named; a later return to idle is after an attack.
        let asked = r#"{"at":0,"to":0,"do":"motion","who":0,"motion":0}"#;
        assert!(spins(asked));
        assert!(!spins(&format!(r#"{asked},{{"at":20,"to":20,"do":"attack_motion","who":0,"motion":31}}"#)));
        assert!(!spins(r#"{"at":20,"to":20,"do":"motion","who":0,"motion":0}"#));
        let turn = r#"{"at":0,"to":35,"do":"turn","who":0,"rot":[0,-1440,0],"relative":1}"#;
        assert!(spins(turn));
        // A clip the file names for it is played, turning or not.
        for named in [r#"{"at":9,"to":9,"do":"attack_motion","who":0}"#, r#"{"at":9,"to":9,"do":"motion","who":0,"motion":31}"#] {
            assert!(!spins(&format!("{turn},{named}")), "{named}");
        }
        // Less than a whole turn, another's turn, or no turn: as before.
        assert!(!spins(&turn.replace("-1440", "30")));
        assert!(!spins(&turn.replace("\"who\":0", "\"who\":1")));
        assert!(!spins(r#"{"at":0,"to":9,"do":"damage","who":1}"#));
    }

    #[test]
    fn a_lets_go_move_that_names_no_clip_leaves_its_user_in_its_idle() {
        // COMET PUNCH (BUG-c6de142b): two waved shakes and a step back, no clip: the player gave it the physical attack's.
        let kept = |game: &str, steps: &str| {
            let text = r#"{"format":1,"move":{"game":"GAME","rate":60,"end":49,"steps":[STEPS]},"files":{}}"#;
            Made::parse(&text.replace("GAME", game).replace("STEPS", steps)).expect("the made-up move reads").keeps_its_user_idle(0)
        };
        let hop = r#"{"at":8,"to":13,"do":"shake","who":0}"#;
        assert!(kept("letsgo", hop));
        assert!(!kept("bdsp", hop));
        for named in [r#"{"at":9,"to":9,"do":"attack_motion","who":0}"#, r#"{"at":9,"to":9,"do":"motion","who":0,"motion":31}"#, r#"{"at":9,"to":9,"do":"clip_slot","who":0}"#] {
            assert!(!kept("letsgo", &format!("{hop},{named}")), "{named}");
        }
        // The rule stops only the attack clip the player adds: a motion the row names for its user is still asked. TAKE DOWN's run
        // (8), MIRROR COAT's special (12), SELF-DESTRUCT's hurt (16). DIG's, idle at its first frame, stands as it did.
        let asks = |motion: u32| {
            let text = r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":49,"steps":[{"at":8,"to":8,"do":"motion","who":0,"motion":N}]},"files":{}}"#;
            Made::parse(&text.replace("N}]", &format!("{motion}}}]"))).expect("the made-up move reads")
        };
        for motion in [8, 12, 16] {
            assert!(asks(motion).keeps_its_user_idle(0), "{motion}");
        }
        assert!(asks(8).run(0, 10.).is_some());
        assert!(matches!(asks(12).clips(0, 10.)[0], Some((_, Asked::Special))));
        assert!(matches!(asks(16).clips(0, 10.)[0], Some((_, Asked::Hurt))));
        assert!(kept("letsgo", r#"{"at":0,"to":0,"do":"motion","who":0,"motion":0}"#));
    }

    #[test]
    fn the_second_colour_is_added_or_left_out_as_the_material_says() {
        let m = Made::parse(
            r#"{"format":1,"move":{"game":"bdsp","rate":30,"end":30,"steps":[{"at":0,"to":30,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
                {"count":1,"life":20,"combine":"add","colour":[[0,1,1,0]],"colour_2":[[0,1,1,0]],"picture":{"file":"p","across":1,"down":1,"frames":1}},
                {"count":1,"life":20,"combine":"picture","mix":true,"colour":[[0,1,1,0]],"colour_2":[[0,1,0,0]],"picture":{"file":"p","across":1,"down":1,"frames":1,"linear":true}},
                {"count":1,"life":20,"combine":"mix","colour":[[0,1,1,0]],"colour_2":[[0,1,0,0]],"colour_2_low":[[0,0,0,0]],"picture":{"file":"p","across":1,"down":1,"frames":1}}]}}"#,
        )
        .expect("the made-up move reads");
        let born = m.sprites(0., anchor);
        // Its pictures are taken as stored, by whoever loads them first.
        assert!(m.files_drawn().0.iter().all(|p| p.screen));
        assert_eq!((born[0].second, born[0].combine), (Some([1., 1., 0.]), Combine::Add));
        assert_eq!((born[1].second, born[1].combine), (None, Combine::Product));
        // A colour said as two: between them, the particle's own.
        let [x, y, z] = born[2].second.expect("mixed");
        assert!((0. ..=1.).contains(&x) && y == 0. && z == 0. && born[2].combine == Combine::Mix);
    }

    fn brilliant(emitter: &str) -> Made {
        let text = r#"{"format":1,"move":{"game":"bdsp","rate":30,"end":60,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[EMITTER]}}"#;
        Made::parse(&text.replace("EMITTER", emitter)).expect("the made-up move reads")
    }

    /// A part drawn in its emitter's own plane stands as its emitter does: where the battle's row is turned in the world (yaw), so
    /// is the plane. A card carries its own turn in that plane; a mesh turns about the upright.
    #[test]
    fn a_part_in_its_emitters_plane_is_turned_with_the_row() {
        let text = |more: &str| format!(r#"{{"format":1,"move":{{"rate":60,"end":60,"steps":[{{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}}]}},"files":{{"f":[
            {{"count":1,"life":60,"size":[1,1,1],"draw":"own"{more}}}]}}}}"#);
        let turned = |more: &str, yaw: f32| Made::parse(&text(more)).expect("reads").sprites(10., |_, _| Anchor { pos: [0.; 3], yaw }).remove(0).turn3;
        let quarter = std::f32::consts::FRAC_PI_2;
        assert_eq!(turned("", quarter), Some([0., quarter, 0.]), "a card");
        assert_eq!(turned("", 0.), Some([0.; 3]), "a row that is not turned lays it as before");
        let mesh = r#","mesh":{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}"#;
        assert_eq!(turned(mesh, quarter), Some([0., quarter, 0.]), "a mesh");
    }

    #[test]
    fn a_lets_go_emitter_draws_the_count_its_file_gives() {
        let text = r#"{"format":1,"move":{"game":"lgpe","rate":60,"end":90,"steps":[{"at":0,"to":90,"do":"particle","handle":1,"file":"f"}]},
            "files":{"f":[{"count":10,"every":1,"duration":30,"life":40,"size":[1,1,1]}]}}"#;
        assert_eq!(Made::parse(text).expect("the made-up move reads").sprites(35., anchor).len(), 300);
    }

    #[test]
    fn an_emitter_over_the_guards_count_is_thinned_over_all_its_ages() {
        // The ice grains of a mist ask about a thousand alive; a particle's size here says how old it is.
        let made = brilliant(r#"{"count":50,"every":1,"duration":60,"life":20,"size":[1,1,1],"grow":[[0,0,0,0],[1,1,1,1]]}"#);
        let sizes: Vec<f32> = made.sprites(40., anchor).iter().map(|s| s.size[1]).collect();
        let most = sizes.iter().cloned().fold(0., f32::max);
        assert!(sizes.len() <= MOST && sizes.len() >= MOST * 3 / 4, "{}", sizes.len());
        assert!(sizes.iter().any(|s| *s < most * 0.2) && sizes.iter().any(|s| *s > most * 0.8), "young and old are both seen");
    }

    #[test]
    fn a_coin_tumbles_about_x_and_y_as_it_flies() {
        // PAY DAY's coin file spins it on all three axes; only z was played, so every coin lay flat.
        let text = r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
            {"count":1,"life":60,"size":[1,1,1],"draw":"own","spin_across":[[0.1,0],[0.05,0]]}]}}"#;
        let made = Made::parse(text).expect("the made-up move reads");
        // (on a row that is not turned: the row's heading is added about the upright)
        let at = |frame| made.sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. })[0].turn3.expect("a whole turn");
        assert!((at(20.)[0] - 2.).abs() < 0.15 && (at(20.)[1] + 1.).abs() < 0.1, "{:?}", at(20.));
    }

    /// The guard of D-1668's steps 1 to 3: a Let's Go file that says its words is played by them.
    #[test]
    fn a_lets_go_particle_takes_its_files_word() {
        let lets_go = |emitter: &str| {
            let text = r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":200,"steps":[{"at":0,"to":200,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[EMITTER]}}"#;
            Made::parse(&text.replace("EMITTER", emitter)).expect("the made-up move reads")
        };
        let at = |m: &Made, frame: f32| m.sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. })[0].clone();
        let two = r#"{"count":1,"life":100,"size":[1,1,1],"colour":[[0,1,0,0]],"colour_2":[[0,0,0,1]],"combine":"WORD"}"#;
        assert_eq!(at(&lets_go(&two.replace("WORD", "picture")), 1.).second, None);
        assert_eq!(at(&lets_go(&two.replace("WORD", "add")), 1.).combine, Combine::Add);
        // a lit mesh: its light tables mix the two colours, whatever its picture's word says
        let rock = two.replace("\"WORD\"", r#""picture","mesh":{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]},"light":{"file":"l","across":1,"down":1,"frames":1,"linear":true}"#);
        assert_eq!(at(&lets_go(&rock), 1.).second, Some([0., 0., 1.]));
        let gain = r#"{"count":1,"life":100,"size":[1,1,1],"alpha_2":[[0.22,1],[1,0]],"alpha_gain":GAIN}"#;
        let [with, without] = ["true", "false"].map(|g| at(&lets_go(&gain.replace("GAIN", g)), 61.).rgba[3]);
        assert!((with / without - 0.5).abs() < 0.05, "{with} {without}");
    }

    /// HYPER BEAM's beam on a battle's stage, 4000 m off: a flight of 0.00004 m a frame says its way there too, and the beam is as long and as deep as its file says.
    #[test]
    fn a_beam_on_the_far_stage_lies_along_its_slow_flight_at_its_own_length() {
        let text = r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"},{"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":5,"rate":100}]},"files":{"f":[
            {"count":1,"life":60,"size":[1,3,2],"grow":[[0,1,1,1],[1,1,10,1]],"draw":"stretched","shape":"point","push":0.005,"direction":[0,0,1],"follows":true}]}}"#;
        let made = Made::parse(text).expect("the made-up move reads");
        for frame in [10f32, 25., 40.] {
            let s = made.sprites(frame, |_, _| Anchor { pos: [4001.5, 0.8, 4003.25], yaw: 0. }).remove(0);
            let along = s.along.expect("it says a way");
            assert!(along[2] > 0.999, "{frame}: {along:?}");
            assert!((s.deep / s.size[0] - 2.).abs() < 1e-3 && s.size[1] / s.size[0] > 3.5, "{frame}: {:?} {}", s.size, s.deep);
        }
    }

    /// SUPERPOWER's shards lay over its ball by chance (BUG-5e1a7bf6): cards of one file that test no depth are painted in the file's order,
    /// so each holds the file's place; a card that tests depth, a file's only such card and a strip keep their own.
    #[test]
    fn cards_of_one_file_that_test_no_depth_hold_the_files_place() {
        let card = |through: bool, z: f32| format!(r#"{{"count":1,"life":60,"size":[1,1,1],"through":{through},"pos":[0,0,{z}]}}"#);
        let trail = r#"{"count":1,"life":60,"size":[1,1,1],"through":true,"draw":"none","trail":{"life":1,"width":1}}"#;
        let at = |_: usize, _: u32| Anchor { pos: [1., 2., 3.], yaw: 0. };
        let places = |rows: &str| {
            let text = format!(r#"{{"format":1,"move":{{"rate":30,"end":100,"steps":[{{"at":0,"to":50,"do":"particle","handle":1,"file":"f"}},
                {{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}}]}},"files":{{"f":[{rows}]}}}}"#);
            Made::parse(&text).expect("the made-up move reads").sprites(10., at).iter().map(|s| (s.emitter, s.file_place)).collect::<Vec<_>>()
        };
        let here = places(&[card(true, 0.), card(false, 5.), card(true, -5.)].join(","));
        assert!(here.iter().any(|p| p.0 == 0 && p.1.is_some()) && here.iter().any(|p| p.0 == 2 && p.1 == here[0].1), "{here:?}");
        assert!(here.iter().any(|p| p.0 == 1 && p.1.is_none()), "{here:?}");
        assert!(places(&[card(true, 0.), card(false, 5.)].join(",")).iter().all(|p| p.1.is_none()), "alone");
        assert!(places(&[card(true, 0.), trail.to_string()].join(",")).iter().all(|p| p.1.is_none()), "a strip is no card");
    }

    /// The strip's points hold its own keys and its sprite the particle's two colours, as the strip's program has it (BUG-5e1a7bf6: a
    /// black first colour painted the whole strip black).
    #[test]
    fn a_strip_wears_its_emitters_two_colours() {
        let m = lone(r#"{"count":1,"life":16,"size":[60,60,60],"colour":[[0,0,0,0]],"colour_2":[[0,1,1,1]],"combine":"mix","mix":true,"draw":"none",
            "trail":{"life":1,"width":1,"colour":[[0,1,1,1]],"alpha":[[0,1]],"inherit":true}}"#);
        let sprites = m.sprites(8., anchor);
        assert_eq!(sprites.len(), 1, "a strip emitter that draws no card gives its strip alone");
        let s = &sprites[0];
        assert!(!s.strip.is_empty() && s.rgba[..3] == [0.; 3] && s.second == Some([1.; 3]), "{:?} {:?}", s.rgba, s.second);
        assert!(s.strip.iter().all(|(_, c)| c[..3] == [1.; 3]), "{:?}", s.strip[0]);
    }

    /// HYPER BEAM's hit tubes stand 9.75 m up their beam from where their file stands: the order of the draw is taken at the file's.
    #[test]
    fn the_parts_of_a_file_with_a_stretched_mesh_carry_the_files_place() {
        let tube = r#"{"count":1,"life":20,"size":[1,1,1],"draw":"stretched","shape":"point","push":975,"direction":[0,0,1],"mesh":{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}}"#;
        let card = r#"{"count":1,"life":20,"size":[1,1,1],"shape":"point"}"#;
        let at = |_: usize, _: u32| Anchor { pos: [1., 2., 3.], yaw: 0. };
        let sprites = brilliant(&format!("{tube},{card}")).sprites(1., at);
        assert!(sprites.len() == 2 && sprites.iter().all(|s| s.file_place == Some([1., 2., 3.])), "{:?}", sprites.iter().map(|s| s.file_place).collect::<Vec<_>>());
        assert!(sprites[0].pos[2] - 3. > 9., "{:?}", sprites[0].pos);
        // A file with no stretched mesh keeps each part's own place.
        assert!(brilliant(card).sprites(1., at).iter().all(|s| s.file_place.is_none()));
    }

    #[test]
    fn a_stretched_particle_lies_along_its_flight() {
        let m = brilliant(r#"{"count":1,"life":20,"size":[2,5,5],"draw":"stretched","velocity":[-3,0,0]}"#);
        let s = &m.sprites(4., |_, _| Anchor { pos: [0.; 3], yaw: 0. })[0];
        let along = s.along.expect("it flies");
        assert!((along[0] - 1.).abs() < 1e-4 && along[1].abs() < 1e-4 && along[2].abs() < 1e-4, "{along:?}");
        assert!((s.size[0] - 0.02).abs() < 1e-5 && (s.size[1] - 0.05).abs() < 1e-5, "{:?}", s.size);
        let m = brilliant(r#"{"count":1,"life":20,"size":[2,5,5],"draw":"none"}"#);
        assert!(m.sprites(4., anchor).is_empty());
    }

    #[test]
    fn a_mesh_particle_stands_as_its_start_turn_says() {
        let m = brilliant(r#"{"count":1,"life":20,"size":[1,1,1],"rotation":1.5708,"turn3":[[0,0],[0,0],[1.5708,0]]}"#);
        let turn = m.sprites(0., anchor)[0].turn3.expect("a whole turn");
        let x = tilted([1., 0., 0.], turn);
        assert!(x[0].abs() < 1e-3 && (x[1].abs() - 1.).abs() < 1e-3 && x[2].abs() < 1e-3, "{x:?}");
    }

    /// BUG-5e1a7ba6: a Let's Go mesh born half turned about z is turned by its `rotation`; the z pair of `turn3` is a card's, so the
    /// row without `rotation` (as the maker wrote it) stands the mesh upright.
    #[test]
    fn a_lets_go_mesh_born_half_turned_hangs_the_other_way() {
        let up = |row: &str| tilted([0., 1., 0.], brilliant(row).sprites(0., anchor)[0].turn3.expect("a whole turn"))[1];
        assert!(up(r#"{"count":1,"life":20,"size":[1,1,1],"rotation":3.1416,"turn3":[[0,0],[0,0],[3.1416,0]]}"#) < -0.999);
        assert!(up(r#"{"count":1,"life":20,"size":[1,1,1],"turn3":[[0,0],[0,0],[3.1416,3.1416]]}"#) > 0.999);
    }

    /// One `brilliant` emitter whose step never ends.
    fn standing(emitter: &str) -> Made {
        let text = r#"{"format":1,"move":{"game":"bdsp","rate":30,"end":1e9,"steps":[{"at":0,"to":1e9,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[EMITTER]}}"#;
        Made::parse(&text.replace("EMITTER", emitter)).expect("the made-up move reads")
    }

    fn alive(made: &Made, frame: f32) -> usize {
        made.sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).len()
    }

    const RAIN: &str = r#""count":6,"every":1,"duration":2,"life":60,"loop":true,"size":[1,1,1]"#;

    /// An emitter keeps the system's own limit where its file says one, and the guard where it does not.
    #[test]
    fn an_emitter_with_no_limit_of_its_own_keeps_the_guard() {
        // (over its limit an emitter is thinned over all ages, so a full one stands a little under it)
        for (limit, kept) in [("", MOST), (r#","most":100"#, 100)] {
            let n = alive(&standing(&format!("{{{RAIN}{limit}}}")), 90.);
            assert!(n <= kept && n >= kept * 3 / 4, "{limit}: {n}");
        }
        assert_eq!(alive(&standing(&format!(r#"{{{RAIN},"most":1000}}"#)), 90.), 360);
    }

    /// Unity's prewarm: a looping system starts as if it had already played a loop.
    #[test]
    fn a_prewarmed_loop_is_full_at_its_first_frame() {
        assert_eq!(alive(&standing(&format!(r#"{{{RAIN},"most":1000,"prewarm":true}}"#)), 0.), 360);
        assert_eq!(alive(&standing(&format!(r#"{{{RAIN},"most":1000}}"#)), 0.), 6);
    }

    /// The loop's count is in every particle's number: an hour of a two-frame loop must not pass what the number holds.
    #[test]
    fn a_short_loop_still_bears_after_an_hour() {
        let made = standing(&format!(r#"{{{RAIN},"most":1000}}"#));
        assert_eq!((alive(&made, 108_000.), alive(&made, 90.)), (360, 360));
    }

    /// Unity's speed modifier slows the whole flight, a particle's own velocity with it.
    #[test]
    fn a_share_of_speed_slows_a_particles_own_velocity() {
        let made = brilliant(r#"{"count":20,"life":40,"size":[1,1,1],"velocity":[0,-10,0],"speed_share":0.5}"#);
        let falls: Vec<f32> = made.sprites(10., |_, _| Anchor { pos: [0.; 3], yaw: 0. }).iter().map(|s| -s.pos[1]).collect();
        assert!(falls.len() == 20 && falls.iter().all(|f| (0.499..=1.001).contains(f)), "{falls:?}");
        assert!(falls.iter().any(|f| (f - falls[0]).abs() > 0.05), "not all alike: {falls:?}");
    }

    #[test]
    fn a_particle_goes_round_its_emitters_axis() {
        // Born at the middle and going up; a quarter turn about x has it along z.
        let m = brilliant(r#"{"count":1,"life":40,"size":[1,1,1],"velocity":[0,10,0],"orbit":[0.15708,0,0]}"#);
        let p = m.sprites(10., |_, _| Anchor { pos: [0.; 3], yaw: 0. })[0].pos;
        assert!(p[1].abs() < 1e-3 && (p[2].abs() - 1.).abs() < 1e-3, "{p:?}");
    }

    /// BUG-5e1a7c81 (AURORA BEAM, design/aurora-strands-design-1231.md): a Let's Go part with a spin field is flown picture by
    /// picture: the magnet changes its speed, the spin turns its place alone and moves it out from the axis, so its strands cross and
    /// stay apart. A part born 10 off the axis, 10 a frame along it: how far off the axis at ages 15, 30 and 45.
    #[test]
    fn a_lets_go_spin_field_turns_the_place_and_not_the_speed() {
        let of = |more: &str| lone(&format!(r#"{{"count":1,"life":90,"size":[1,1,1],"shape":"points","points":[[10,0,0,0,0,0]],"radius":[1,1,1],"direction":[0,0,1],"push":10,"magnet":[0.01,0,0,0,1,1,0],"orbit":[0,0,0.08727]{more}}}"#));
        let off = |m: &Made, age: f32| { let p = m.sprites(age, |_, _| Anchor { pos: [0.; 3], yaw: 0. })[0].pos; 100. * (p[0] * p[0] + p[1] * p[1]).sqrt() };
        for (more, far) in [(r#","orbit_out":0.1"#, [5.3, 11.3, 7.6]), ("", [4.3, 9.1, 4.8])] {
            let m = of(more);
            let got = [15., 30., 45.].map(|age| off(&m, age));
            assert!(got.iter().zip(far).all(|(a, b)| (a - b).abs() < 0.1), "{more}: {got:?}");
        }
        let mut out = of(r#","orbit_out":0.1"#);
        out.steps[0].to = 60.;      // a Let's Go step past its end draws nothing: the set stands over every age asked
        assert!((1..=60).all(|age| off(&out, age as f32) > 4.9), "never under 5");
    }

    /// BUG-5e1a7c56 (design/flame-wheel-middle-1231.md): a part left in the world takes its share of its set's own speed at birth.
    #[test]
    fn a_world_part_takes_its_share_of_its_sets_speed() {
        let x = |carry: &str, frame: f32| {
            let m = Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":30,"end":100,"steps":[{{"at":0,"to":50,"do":"particle","handle":1,"file":"f"}},
                  {{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}},
                  {{"at":0,"to":40,"do":"particle_move","handle":1,"pos":[400,0,0],"relative":0}}]}},
                  "files":{{"f":[{{"count":1,"life":60,"delay":5,"size":[1,1,1]{carry}}}]}}}}"#))
                .expect("the made-up move reads");
            m.sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. })[0].pos[0].abs()
        };
        let behind = x(r#","carry":1"#, 10.);
        assert!((behind - x("", 10.) - 0.5).abs() < 1e-3, "{behind} {}", x("", 10.));
        assert!((x(r#","carry":0.2"#, 10.) - x("", 10.) - 0.1).abs() < 1e-3);
        assert!((x(r#","carry":1,"follows":true"#, 10.) - x(r#","follows":true"#, 10.)).abs() < 1e-3, "a part that goes with its set takes none");
    }

    /// The strip is laid with its emitter's second colour and combine, as the head is (Let's Go's program adds it to the picture).
    #[test]
    fn a_trail_keeps_its_emitters_second_colour() {
        let made = brilliant(r#"{"count":1,"life":20,"size":[1,1,1],"direction":[0,0,1],"push":0.5,"combine":"add","colour_2":[[0,0.2,0.1,0]],"trail":{"life":0.5,"width":2,"world":true,"lay":"across","facing":"ribbon"}}"#);
        let drawn = made.sprites(16., anchor);
        let strip = drawn.iter().find(|s| !s.strip.is_empty()).expect("the trail");
        assert!(strip.second.is_some() && strip.combine == Combine::Add, "{:?} {:?}", strip.second, strip.combine);
        let trail = made.files["f"][0].trail.as_ref().expect("read");
        assert_eq!((trail.lay.as_str(), trail.facing.as_str()), ("across", "ribbon"));
    }

    /// The trail's own colour over its particle's life, over the colour along it: a fade in and out of the whole strip.
    /// BUG-5e1a7bf6 (SUPERPOWER's ring, green for two frames): Let's Go's tables over a particle's life stand by whole pictures of
    /// two frames; its way goes by every frame, and Brilliant Diamond's tables by its own steps.
    #[test]
    fn a_lets_go_particles_tables_go_by_the_games_pictures() {
        let of = |game: &str, rate: u32, more: &str| Made::parse(&format!(r#"{{"format":1,"move":{{"game":"{game}","rate":{rate},"end":100,"steps":[{{"at":2,"to":50,"do":"particle","handle":1,"file":"f"}},
            {{"at":2,"to":2,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}}]}},"files":{{"f":[{{"count":1,"delay":4,"duration":2,"every":22,"life":8,"size":[1,1,1]{more},"colour":[[0.12,0.197,1,1],[0.35,0.177,1,0.066],[0.67,0.01,0.202,1]],"alpha":[[0,0],[0.18,1],[0.63,1],[1,0]]}}]}}}}"#)).expect("the made-up move reads");
        let ring = of("letsgo", 60, "");
        let shown = |frame: f32| ring.sprites(frame, anchor)[0].rgba;
        let near = |frame: f32, want: [f32; 4]| assert!(shown(frame).iter().zip(want).all(|(a, b)| (a - b).abs() < 0.01), "{:?} at {frame} for {want:?}", shown(frame));
        for frame in [8., 9.] { near(frame, [0.186, 1., 0.472, 1.]); }
        for frame in [10., 11.] { near(frame, [0.099, 0.626, 0.504, 1.]); }
        for frame in [12., 13.] { near(frame, [0.01, 0.202, 1., 0.68]); }
        assert!(shown(6.)[3] < 0.01 && shown(7.)[3] < 0.01);
        assert!((24..56).map(|q| shown(q as f32 / 4.)).all(|c| c[3] < 0.01 || !(c[1] > 0.9 && c[2] < 0.3)), "no hard green");
        // (a guard: the way goes by every frame, and at 30 a second the tables go by the frame as before)
        let flies = of("letsgo", 60, r#","speed":5,"direction":[0,1,0]"#);
        let at = |frame: f32| flies.sprites(frame, anchor)[0].pos;
        assert!(at(8.) != at(9.), "{:?}", at(8.));
        let other = of("bdsp", 30, "");
        for (frame, want) in [(10., [0.099, 0.626, 0.504]), (10.5, [0.099, 0.626, 0.504]), (11., [0.034, 0.314, 0.869])] {
            let c = other.sprites(frame, anchor)[0].rgba;
            assert!(c[..3].iter().zip(want).all(|(a, b)| (a - b).abs() < 0.01), "{c:?} at {frame}");
        }
    }

    #[test]
    fn a_strips_colours_over_its_life_go_by_the_games_pictures() {
        let made = Made::parse(r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":100,"steps":[{"at":0,"to":50,"do":"particle","handle":1,"file":"f"},
            {"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}]},"files":{"f":[{"count":1,"life":8,"size":[1,1,1],"direction":[0,0,1],"push":0.5,"draw":"none","trail":{"life":0.5,"width":2,"world":true,"over_life":{"colour":[[0,0,0,0],[0.25,0,0,0],[0.5,1,1,1]]}}}]}}"#).expect("the made-up move reads");
        let worn = |frame: f32| made.sprites(frame, anchor).into_iter().find(|s| !s.strip.is_empty()).expect("its strip").strip[0].1[0];
        assert!(worn(3.) < 0.01, "{}", worn(3.));
        assert!(worn(5.) > 0.99, "{}", worn(5.));
    }

    #[test]
    fn a_trails_colour_over_life_is_the_whole_strips_at_the_particles_age() {
        let made = brilliant(r#"{"count":1,"life":20,"size":[1,1,1],"direction":[0,0,1],"push":0.5,"trail":{"life":0.5,"width":2,"world":true,"alpha":[[0,1],[1,0]],"over_life":{"alpha":[[0,0],[0.5,1],[1,0]]}}}"#);
        for (frame, head) in [(5., 0.5), (10., 1.)] {
            let drawn = made.sprites(frame, anchor);
            let strip = &drawn.iter().find(|s| !s.strip.is_empty()).expect("the trail").strip;
            assert!((strip[0].1[3] - head).abs() < 1e-3 && strip[11].1[3].abs() < 1e-3, "frame {frame}: {:?} {:?}", strip[0].1, strip[11].1);
        }
    }

    #[test]
    fn a_trail_runs_back_along_the_particles_own_way() {
        let of = |more: &str, frame: f32| brilliant(&format!(r#"{{"count":1,"life":20,"size":[1,1,1],"direction":[0,0,1],"push":0.5{more}}}"#)).sprites(frame, anchor);
        let trail = r#","trail":{"life":0.5,"width":2,"world":true,"dies":true,"inherit":true}"#;
        let drawn = of(trail, 16.);
        assert_eq!((drawn.len(), drawn[0].strip.len(), drawn[1].strip.len()), (2, 12, 0));
        // From where the particle is now back to where it was half its life (ten frames) ago, twice as wide as it is.
        assert_eq!((drawn[0].strip[0].0, drawn[0].strip[11].0), (of("", 16.)[0].pos, of("", 6.)[0].pos));
        assert!((drawn[0].size[0] - 2. * drawn[1].size[0]).abs() < 1e-5);
        // Not yet as long as that: it starts where the particle was born.
        assert_eq!(of(trail, 4.)[0].strip[11].0, of("", 0.)[0].pos);
        let alone = of(&format!(r#","draw":"none"{trail}"#), 16.);
        assert_eq!((alone.len(), alone[0].strip.len()), (1, 12));
        // One that does not die with its particle goes on until its tail has reached the particle's end.
        let stays = r#","trail":{"life":0.5,"width":2,"world":true}"#;
        assert_eq!((of(stays, 24.).len(), of(stays, 30.).len(), of(trail, 24.).len()), (1, 0, 0));
    }

    #[test]
    fn a_primitive_word_of_plus_or_minus_is_handed_on_beside_the_colour_it_leaves_alone() {
        let of = |more: &str| brilliant(&format!(r#"{{"count":1,"life":20,"size":[1,1,1],"colour":[[0,0.5,0.5,0.5]],"alpha":[[0,0.25]]{more}}}"#)).sprites(0., anchor)[0].clone();
        let added = of(r#","plus_colour":[[0,-1,-0.5,0]],"plus_alpha":[[0,0.5]]"#);
        assert_eq!((added.plus, added.rgba), ([-1., -0.5, 0., 0.5], [0.5, 0.5, 0.5, 0.25]));
        assert_eq!(of("").plus, [0.; 4]);
    }

    /// BUG-5e1a7c4e: Diamond's alpha test takes the part's own alpha with its pictures' (read in `beam_core`'s program), so a
    /// solid part under one thins away as it ages. One whose program puts one more on the finished alpha never does.
    #[test]
    fn a_solid_part_under_an_alpha_test_hands_its_own_alpha_to_the_test() {
        let of = |more: &str| brilliant(&format!(r#"{{"count":1,"life":20,"size":[1,1,1],"alpha":[[0,0.25]],"solid":true{more}}}"#)).sprites(0., anchor)[0].rgba[3];
        assert_eq!((of(r#","alpha_ref":0.5"#), of(""), of(r#","alpha_ref":0.5,"one_alpha":true"#)), (0.25, 1., 1.));
    }

    #[test]
    fn a_solid_picture_is_drawn_with_no_see_through() {
        let of = |solid: &str| brilliant(&format!(r#"{{"count":1,"life":20,"size":[1,1,1],"alpha":[[0,0.25]]{solid}}}"#)).sprites(0., anchor)[0].rgba[3];
        assert_eq!((of(r#","solid":true"#), of("")), (1., 0.25));
    }

    #[test]
    fn a_sheets_cell_follows_its_curve_and_its_own_first_frame() {
        let of = |more: &str, frame: f32| brilliant(&format!(r#"{{"count":1,"life":20,"size":[1,1,1],"picture":{{"file":"p","across":8,"down":1,"frames":8{more}}}}}"#)).sprites(frame, anchor)[0].cell;
        let falls = r#","frames_at":[[0,1],[1,0]]"#;
        assert_eq!((of(falls, 0.), of(falls, 19.)), (7, 0));
        // By a frame rate: a cell every two frames at 15 a second.
        assert_eq!((of(r#","fps":15"#, 0.), of(r#","fps":15"#, 6.), of(r#","fps":15"#, 18.)), (0, 3, 1));
        let own = of(r#","first_random":[0.5,0.5]"#, 0.);
        assert_eq!(own, 4);
    }

    /// A quarter-turned sheet (a stretched particle) counts its cells from the far end: a falling curve shows the whole flame first.
    #[test]
    fn a_quarter_sheets_cells_count_from_its_far_end() {
        let of = |more: &str, frame: f32| brilliant(&format!(r#"{{"count":1,"life":20,"size":[1,1,1],"picture":{{"file":"p","across":8,"down":1,"frames":8,"frames_at":[[0,1],[1,0]]{more}}}}}"#)).sprites(frame, anchor)[0].cell;
        assert_eq!((of("", 0.), of("", 19.)), (7, 0));
        assert_eq!((of(r#","reversed":true"#, 0.), of(r#","reversed":true"#, 19.)), (0, 7));
    }

    /// `_AlphaExpression` ComboAMulA0MulA1: the second colour's alpha multiplies the alpha too.
    #[test]
    fn a_second_alpha_over_one_makes_a_faint_picture_solid() {
        let of = |more: &str| brilliant(&format!(r#"{{"count":1,"life":20,"size":[1,1,1],"alpha":[[0,0.2]],"alpha_2":[[0,4]]{more}}}"#)).sprites(0., anchor)[0].rgba[3];
        assert!((of("") - 0.2).abs() < 1e-6, "not asked: the second alpha is not used");
        assert!((of(r#","alpha_gain":true"#) - 0.8).abs() < 1e-6);
    }

    /// BUG-5e1a7c4e: `opq_cly_prim`'s shell round GIGA IMPACT's target shows its far side alone.
    #[test]
    fn an_emitter_read_as_inside_says_so() {
        let of = |more: &str| brilliant(&format!(r#"{{"count":1,"life":20,"size":[1,1,1]{more}}}"#)).files["f"][0].inside;
        assert_eq!((of(""), of(r#","inside":true"#)), (false, true));
    }

    /// `_AlphaExpression` ComboAMinusOneMinusA0MulTwo: the sprite says so, and the particle's own shader cuts it texel by texel.
    /// Let's Go's emitters with no depth test are laid over everything: the sprite says so.
    #[test]
    fn a_through_emitters_sprites_say_so() {
        let of = |more: &str| brilliant(&format!(r#"{{"count":1,"life":20,"size":[1,1,1],"alpha":[[0,0.5]]{more}}}"#)).sprites(0., anchor)[0].through;
        assert_eq!((of(""), of(r#","through":true"#)), (false, true));
    }

    /// `_AlphaExpression` 3 and 4: the first colour's alpha wears the picture away and the second's fades what is left, so the two are
    /// handed on apart, with how many times the rest is taken (1, or 4).
    #[test]
    fn an_eroding_emitters_sprites_hand_the_two_alphas_apart() {
        let of = |more: &str| brilliant(&format!(r#"{{"count":1,"life":20,"size":[1,1,1],"alpha":[[0,0.25]],"alpha_2":[[0,0.5]]{more}}}"#)).sprites(0., anchor)[0].clone();
        assert_eq!(of("").erode, None);
        let eroded = of(r#","alpha_erode":4"#);
        assert_eq!(eroded.erode, Some([4., 0.5]));
        assert!((eroded.rgba[3] - 0.25).abs() < 1e-6, "{:?}", eroded.rgba);
    }

    /// `view_fade`: a part fades by how squarely its face is to the eye; a card faces it, so it takes the value there.
    #[test]
    fn a_card_that_fades_with_the_view_angle_is_as_thin_as_facing_the_eye_makes_it() {
        let of = |more: &str| brilliant(&format!(r#"{{"count":1,"life":20,"size":[1,1,1],"alpha":[[0,0.8]]{more}}}"#)).sprites(0., anchor)[0].rgba[3];
        assert!((of("") - 0.8).abs() < 1e-6);
        assert!((of(r#","view_fade":[0,2]"#) - 0.4).abs() < 1e-6, "half way between 0 and 2: {}", of(r#","view_fade":[0,2]"#));
        assert!(of(r#","view_fade":[1,0]"#).abs() < 1e-6, "a rim part is gone where it faces the eye");
    }

    /// The file's own sum, at the three pairs HYPER BEAM's parts hold: facing the eye (1), half way, at the rim (0).
    #[test]
    fn the_view_fade_is_a_smooth_step_between_the_two_numbers() {
        let at = |pair: [f32; 2]| [1., 0.5, 0.].map(|d| view_fade_at(pair, d));
        for (pair, want) in [([0., 2.], [0.5, 0.15625, 0.]), ([1., 0.], [0., 0.5, 1.])] {
            assert!(at(pair).iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-5), "{pair:?} {:?}", at(pair));
        }
        assert_eq!((view_fade_at([1., 0.3], 1.), view_fade_at([1., 0.3], 0.3)), (0., 1.));
    }

    /// A card stretched along its flight takes no turn of its own but the half turn at birth, which lays its picture end for end.
    #[test]
    fn a_stretched_card_takes_the_half_turn_and_no_other_turn() {
        let of = |more: &str| brilliant(&format!(r#"{{"count":1,"life":20,"size":[1,1,1],"draw":"stretched"{more}}}"#)).sprites(0., anchor)[0].turn;
        assert_eq!(of(""), 0.);
        assert_eq!(of(r#","turn_random":6.2832"#), 0.);
        assert!((of(r#","rotation":3.1416"#) - std::f32::consts::PI).abs() < 1e-3);
    }

    /// `camera_pan` turns the view where it stands, toward the side its target is on; `camera_orbit` takes the eye round what it looks at.
    #[test]
    fn a_pan_turns_the_view_where_it_stands() {
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-3);
        let (eye, look) = turned_view([0.; 3], [0., 0., 10.], [5., 0., 10.], [7., 0.]);
        assert!(eye == [0.; 3] && near(look, [1.2187, 0., 9.9255]), "{look:?}");
        assert!(near(turned_view([0.; 3], [0., 0., 10.], [5., 0., 10.], [3.5, 0.]).1, [0.6105, 0., 9.9813]));
        assert!(near(turned_view([0.; 3], [0., 0., 10.], [-5., 0., 10.], [7., 0.]).1, [-1.2187, 0., 9.9255]), "the other side");
    }

    #[test]
    fn an_orbit_goes_round_what_it_looks_at() {
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-2);
        let (eye, look) = turned_view([300., 0., 0.], [0.; 3], [0.; 3], [0., -80.]);
        assert!(look == [0.; 3] && near(eye, [52.09, 0., 295.44]), "{eye:?}");
        let (eye, _) = turned_view([0., 120., -450.], [0., -10., 0.], [0.; 3], [0., -180.]);
        assert!(near(eye, [0., 120., 450.]), "{eye:?}");
    }

    #[test]
    fn a_move_with_a_pan_alone_places_its_camera() {
        let m = Made::parse(r#"{"format":1,"move":{"rate":30,"end":120,"steps":[{"at":41,"to":59,"do":"camera_pan","angle":7},{"at":79,"to":110,"do":"camera_reset"}]},"files":{}}"#)
            .expect("the made-up move reads");
        assert!(m.places_camera() && m.holds_camera(50.) && !m.holds_camera(10.));
        let (at, after) = (m.camera(59.), m.camera(110.));
        assert_eq!((at.turn_from, at.turn_to, after.turn_from, after.turn_to), ([0.; 2], [7., 0.], [7., 0.], [0.; 2]));
        assert!(m.camera(80.).turn(0.)[0] > 0., "the reset glides back from the pan");
    }

    /// `camera_look_at`: the place stays; the look point glides to the Pokemon's middle.
    #[test]
    fn a_look_at_turns_to_the_pokemon_and_keeps_its_place() {
        let (look, middle) = ([200., 100., 0.], [-150., 50., 0.]);
        assert_eq!(aimed_look(look, None, Some(middle), 1.), middle);
        assert_eq!(aimed_look(look, None, Some(middle), 0.5), [25., 75., 0.]);
        assert_eq!(aimed_look(look, Some(middle), None, 1.), look, "the next camera step takes it back");
        let m = Made::parse(r#"{"format":1,"move":{"rate":30,"end":60,"steps":[{"at":0,"to":10,"do":"camera_look_at","who":1},{"at":20,"to":20,"do":"camera_reset"}]},"files":{}}"#)
            .expect("the made-up move reads");
        assert!(m.places_camera() && m.holds_camera(5.));
        assert_eq!((m.camera(10.).aim_to, m.camera(20.).aim_to, m.camera(20.).aim_from), (Some(1), None, Some(1)));
    }

    /// The lens command (`particle_lens`) puts its particle before the lens at (ofs x, ofs y, length less ofs z); another handle's stays in the world.
    #[test]
    fn a_lens_command_puts_its_particle_before_the_lens() {
        let of = |length: f32, ofs: &str, handle: u32| {
            let text = format!(
                r#"{{"format":1,"move":{{"rate":30,"end":60,"steps":[{{"at":0,"to":60,"do":"particle","handle":{handle},"file":"f"}},
                  {{"at":0,"to":60,"do":"particle_lens","handle":9,"length":{length},"ofs":{ofs}}}]}},"files":{{"f":[{{"count":1,"life":20,"size":[1,1,1]}}]}}}}"#
            );
            let s = Made::parse(&text).expect("the made-up move reads").sprites(0., anchor).remove(0);
            (s.lens, s.pos)
        };
        // Computed places: compared within a hundredth of a millimetre, never to the last digit.
        for (got, want) in [(of(30., "[0,-3,0]", 9), [0., -0.03, 0.3]), (of(0., "[0,0,-100]", 9), [0., 0., 1.])] {
            assert!(got.0 && (0..3).all(|i| (got.1[i] - want[i]).abs() < 1e-5), "{got:?} {want:?}");
        }
        assert!(!of(30., "[0,-3,0]", 1).0);
    }

    /// A camera file's particle that no Pokemon places stands in the lens's own space: so far ahead of the camera, wherever the Pokemon are.
    #[test]
    fn a_camera_files_particle_stands_before_the_lens() {
        let of = |file: &str, how: &str| {
            let text = format!(
                r#"{{"format":1,"move":{{"rate":30,"end":60,"steps":[{{"at":0,"to":60,"do":"particle","handle":1,"file":"{file}"}},
                  {{"at":0,"to":0,"do":"{how}","handle":1,"who":1,"node":2,"pos":[0,0,16],"relative":1}}]}},"files":{{"{file}":[{{"count":1,"life":20,"size":[1,1,1]}}]}}}}"#
            );
            let s = Made::parse(&text).expect("the made-up move reads").sprites(0., anchor).remove(0);
            (s.lens, s.pos)
        };
        assert_eq!(of("ew000_cam.ptcl", "particle_move"), (true, [0., 0., 0.16]));
        assert_eq!(of("ew000_cam_line.ptcl", "particle_move"), (true, [0., 0., 0.16]));
        assert!(!of("ew000_hit.ptcl", "particle_move").0);
        assert!(!of("ew000_cam.ptcl", "particle_place").0);
    }

    /// A particle its file draws on the screen stands before the lens whatever its name; type 2 only where nothing places it.
    #[test]
    fn a_screen_particle_stands_before_the_lens_by_its_files_word() {
        let of = |game: &str, kind: u32, file: &str, how: &str| {
            let text = format!(
                r#"{{"format":1,"move":{{"game":"{game}","rate":30,"end":60,"steps":[{{"at":0,"to":60,"do":"particle","handle":1,"file":"{file}","draw_type":{kind}}},
                  {{"at":0,"to":0,"do":"{how}","handle":1,"who":1,"node":2,"pos":[0,0,20],"relative":1}}]}},"files":{{"{file}":[{{"count":1,"life":20,"size":[1,1,1]}}]}}}}"#
            );
            let s = Made::parse(&text).expect("the made-up move reads").sprites(0., anchor).remove(0);
            (s.lens, s.view, s.pos)
        };
        assert!(matches!(of("bdsp", 1, "ew000_screen_pink.ptcl", "particle_scale"), (true, true, _)));
        assert!(matches!(of("bdsp", 2, "ew000_screen_wh.ptcl", "particle_scale"), (true, true, _)));
        assert!(matches!(of("bdsp", 2, "ew000_hit.ptcl", "particle_place"), (false, false, _)));
        assert!(matches!(of("bdsp", 0, "ew000_hit.ptcl", "particle_move"), (false, false, _)));
        // Let's Go's own places are the lens's centimetres: before the lens, and no view of 200.
        let (lens, view, pos) = of("letsgo", 1, "ew153_gamen_bom.ptcl", "particle_move");
        // (centimetres to metres leaves the last bit of the 0.2)
        assert!(lens && !view && pos.iter().zip([0., 0., 0.2]).all(|(a, b)| (a - b).abs() < 1e-6), "{pos:?}");
    }

    /// While the stencil is on a screen card is behind the Pokemon, and over them again once it is off.
    /// BUG-5e1a7ba7: FireRed's sandstorm darkens nothing; rain's line darkens and comes back over the file's own frames; no
    /// weather's line takes the health boxes away.
    #[test]
    fn a_weathers_turn_line_darkens_only_where_fire_reds_script_does() {
        let text = r#"{"format":1,"move":{"game":"bdsp","rate":30,"end":80,"steps":[{"at":0,"to":0,"do":"screen_colour_on","visible":1},
            {"at":0,"to":9,"do":"screen_colour","colour":[0,0,0],"alpha":0.6},{"at":0,"to":0,"do":"gauges","visible":0},
            {"at":70,"to":80,"do":"screen_colour","colour":[0,0,0],"alpha":0.0}]},"files":{}}"#;
        let read = |name: &str| {
            let mut made = Made::parse(text).expect("reads");
            as_fire_red_has_it(name, &mut made);
            let anchor = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
            [40., 75.].map(|f| made.stage(f, anchor).tint[3]).into_iter().chain([f32::from(u8::from(made.stage(40., anchor).other_boxes))]).collect::<Vec<_>>()
        };
        let rain = read("B_ANIM_RAIN_TURN_END");
        // The file's 0.6 and half-way 0.3 are the game's screen values: this black veil is laid in light so that it leaves them.
        let laid = |a: f32| 1. - (1. - a).powf(2.2);
        assert!((rain[0] - laid(0.6)).abs() < 1e-4 && (rain[1] - laid(0.3)).abs() < 1e-4 && rain[2] == 1., "{rain:?}");
        assert_eq!(read("B_ANIM_SANDSTORM_TURN_END"), [0., 0., 1.]);
        // (its start keeps the file's dark, BUG-5e1a7cab)
        assert!((read("B_ANIM_SANDSTORM_CONTINUES")[0] - laid(0.6)).abs() < 1e-4);
        assert_eq!(read("MOVE_SANDSTORM")[2], 0., "a move keeps its own file");
    }

    /// D-2340: the particle step's own draw type says where a screen card stands (1 over the Pokemon, 2 behind them); the
    /// `stencil` step is empty in Brilliant Diamond's program (the game's own, design/diamond-empty-steps-design-1231.md).
    #[test]
    fn a_screen_card_stands_by_its_draw_type_not_by_the_stencil() {
        let card = |kind: u32, stencil: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"game":"bdsp","rate":30,"end":90,"steps":[{stencil}{{"at":0,"to":80,"do":"particle","handle":1,"file":"f","draw_type":{kind}}}]}},
                "files":{{"f":[{{"count":1,"life":90,"size":[1,1,1]}}]}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let on = r#"{"at":0,"to":0,"do":"stencil","on":1},"#;
        assert!(!card(1, on).sprites(10., anchor)[0].behind, "type 1 is over them");
        assert!(card(2, "").sprites(10., anchor)[0].behind, "type 2 is behind them");
    }

    /// `particle_colour` is empty in Brilliant Diamond's program: TRICK's light was halved by it.
    #[test]
    fn a_sets_colour_step_does_nothing_in_a_diamond_move() {
        let made = |game: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"game":"{game}","rate":30,"end":60,"steps":[{{"at":6,"to":18,"do":"particle_colour","handle":2,"colour":[1,1,1],"alpha":0.5,"reset":0}}]}},"files":{{}}}}"#
            ))
            .expect("the made-up move reads")
        };
        assert_eq!(made("bdsp").set_colour(2, 30.), [1.; 4]);
        assert_eq!(made("lgpe").set_colour(2, 30.)[3], 0.5);
    }

    /// `model_state` is empty there too: BATON PASS's hand started its motion over at 9.
    #[test]
    fn a_models_state_does_not_start_a_diamond_models_motion_over() {
        let made = |game: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"game":"{game}","rate":30,"end":90,"steps":[{{"at":0,"to":90,"do":"model","handle":3,"file":"made/hand.gfbmdl"}},
                {{"at":0,"to":0,"do":"model_place","handle":3,"who":0,"node":2,"pos":[0,0,0]}},{{"at":9,"to":9,"do":"model_state","handle":3,"state":"hand"}}]}},
                "files":{{}},"models":{{"made/hand.gfbmdl":"models/hand.glb"}},"animated":["models/hand.glb"]}}"#
            ))
            .expect("the made-up move reads")
        };
        let at = |game: &str| made(game).models_stood(9., &Stood::default(), anchor)[0].secs.expect("it has a motion");
        assert!((at("bdsp") - 0.3).abs() < 1e-4, "it has run nine frames: {}", at("bdsp"));
        assert!(at("lgpe").abs() < 1e-4, "Let's Go's own starts it over");
    }

    #[test]
    fn a_share_of_the_particles_turns_the_other_way() {
        let turns = |flip: &str| {
            let m = brilliant(&format!(r#"{{"count":20,"life":40,"size":[1,1,1],"spin":0.1{flip}}}"#));
            m.sprites(10., anchor).iter().map(|s| s.turn).collect::<Vec<_>>()
        };
        assert!(turns("").iter().all(|t| *t > 0.));
        let both = turns(r#","spin_flip":0.5"#);
        assert!(both.iter().any(|t| *t > 0.) && both.iter().any(|t| *t < 0.), "{both:?}");
    }

    #[test]
    fn a_particles_size_is_by_when_it_was_born() {
        let m = brilliant(r#"{"count":1,"every":1,"duration":20,"life":60,"size":[10,10,10],"size_birth":[[0,0.5],[1,1]]}"#);
        let mut sizes: Vec<f32> = m.sprites(20., anchor).iter().map(|s| s.size[0]).collect();
        sizes.sort_by(f32::total_cmp);
        assert!(sizes.len() > 1 && sizes[0] < sizes[sizes.len() - 1] * 0.7, "{sizes:?}");
    }

    /// How far from their emitter's middle the particles stand along the ground, in metres, nearest first.
    fn out_along_the_ground(made: &Made, frame: f32) -> Vec<f32> {
        let mut far: Vec<f32> = made.sprites(frame, nought).iter().map(|s| (s.pos[0].powi(2) + s.pos[2].powi(2)).sqrt()).collect();
        far.sort_by(f32::total_cmp);
        far
    }

    fn nought(_who: usize, _node: u32) -> Anchor {
        Anchor { pos: [0.; 3], yaw: 0. }
    }

    fn close(a: &[f32], b: &[f32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3)
    }

    #[test]
    fn a_late_emitter_stands_where_its_place_keys_say_at_that_frame() {
        let m = brilliant(r#"{"count":1,"delay":10,"duration":1,"life":30,"size":[1,1,1],"path":[[-10,0,0,0],[10,0,0,200]]}"#);
        assert!(close(&out_along_the_ground(&m, 10.), &[1.]), "{:?}", out_along_the_ground(&m, 10.));
    }

    #[test]
    fn a_particle_is_born_on_its_shape_as_large_as_that_is_then() {
        let m = brilliant(r#"{"shape":"circle","radius":[10,10,10],"count":1,"every":10,"duration":21,"life":100,"size":[1,1,1],"follows":true,"radius_over":[[0,1,1,1],[20,5,5,5]]}"#);
        assert!(close(&out_along_the_ground(&m, 20.), &[0.1, 0.3, 0.5]), "{:?}", out_along_the_ground(&m, 20.));
        assert!(close(&out_along_the_ground(&m, 40.), &[0.1, 0.3, 0.5]), "born there, it stays: {:?}", out_along_the_ground(&m, 40.));
    }

    /// `brilliant` with a step long enough to be asked at the frames past its second (no particle of ours is drawn past its step).
    fn brilliant_long(emitter: &str) -> Made {
        let text = r#"{"format":1,"move":{"game":"bdsp","rate":30,"end":240,"steps":[{"at":0,"to":240,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[EMITTER]}}"#;
        Made::parse(&text.replace("EMITTER", emitter)).expect("the made-up move reads")
    }

    #[test]
    fn an_emitters_scale_spreads_its_particles_and_leaves_their_size() {
        let of = |more: &str| brilliant(&format!(r#"{{"shape":"circle","radius":[8,8,8],"speed":1,"count":6,"duration":1,"life":40,"size":[50,50,50]{more}}}"#));
        let (plain, spread) = (of(r#","follows":true"#), of(r#","follows":true,"scale_over":[[0,1,1,1],[10,3,3,3]]"#));
        assert!(close(&out_along_the_ground(&spread, 10.), &[0.54; 6]), "{:?}", out_along_the_ground(&spread, 10.));
        assert_eq!(spread.sprites(10., nought)[0].size, plain.sprites(10., nought)[0].size);
        let left = of(r#","scale_over":[[0,1,1,1],[10,3,3,3]]"#);
        assert!(close(&out_along_the_ground(&left, 10.), &[0.18; 6]), "left where born: {:?}", out_along_the_ground(&left, 10.));
    }

    #[test]
    fn an_emitters_scale_does_not_move_the_emitter() {
        let m = brilliant(r#"{"shape":"circle","radius":[8,8,8],"count":4,"duration":1,"life":40,"size":[1,1,1],"follows":true,"path":[[0,0,100,0]],"scale_over":[[0,3,3,3]]}"#);
        assert!(m.sprites(10., nought).iter().all(|s| (s.pos[1] - 1.).abs() < 1e-3), "{:?}", m.sprites(10., nought)[0].pos);
    }

    #[test]
    fn a_count_by_the_frame_fires_as_many_as_it_says_then() {
        let m = brilliant(r#"{"count":8,"every":4,"duration":4,"loop":true,"life":4,"size":[1,1,1],"count_over":[[0,0],[12,8],[48,0]]}"#);
        assert_eq!([0., 12., 52., 400.].map(|f| m.sprites(f, nought).len()), [0, 8, 0, 0]);
        let half = brilliant(r#"{"count":8,"every":1,"duration":20,"life":100,"size":[1,1,1],"count_over":[[0,0.5]]}"#);
        assert_eq!(half.sprites(19., nought).len(), 10);
    }

    #[test]
    fn an_emitters_alpha_fades_every_living_particle_at_once() {
        let m = brilliant_long(r#"{"count":1,"every":20,"duration":21,"life":160,"size":[1,1,1],"own_alpha":[[0,1],[110,1],[130,0]]}"#);
        let seen = |frame: f32| m.sprites(frame, nought).iter().map(|s| s.rgba[3]).collect::<Vec<_>>();
        assert!(close(&seen(120.), &[0.5, 0.5]), "{:?}", seen(120.));
        assert!(seen(130.).iter().all(|a| *a == 0.), "{:?}", seen(130.));
    }

    #[test]
    fn an_emitters_colour_multiplies_the_particles_own() {
        let m = brilliant(r#"{"count":1,"life":40,"size":[1,1,1],"colour":[[0,1,0.5,1]],"own_colour":[[0,0,1,1],[10,1,1,1]]}"#);
        let of = |frame: f32| m.sprites(frame, nought)[0].rgba;
        assert!(close(&of(0.)[..3], &[0., 0.5, 1.]) && close(&of(10.)[..3], &[1., 0.5, 1.]), "{:?} {:?}", of(0.), of(10.));
    }

    #[test]
    fn a_speed_by_the_frame_is_the_particles_at_its_birth() {
        let out = brilliant(r#"{"shape":"circle","radius":[1,1,1],"speed":5,"count":1,"every":10,"duration":11,"life":100,"size":[1,1,1],"out_over":[[0,1.5],[10,0]]}"#);
        assert!(close(&out_along_the_ground(&out, 20.), &[0.01, 0.31]), "{:?}", out_along_the_ground(&out, 20.));
        let pushed = brilliant(r#"{"push":5,"direction":[0,0,1],"count":1,"every":10,"duration":11,"life":100,"size":[1,1,1],"push_over":[[0,2],[10,0]]}"#);
        assert!(close(&out_along_the_ground(&pushed, 20.), &[0., 0.4]), "{:?}", out_along_the_ground(&pushed, 20.));
    }

    #[test]
    fn an_emitters_turn_by_the_frame_turns_its_births() {
        let m = brilliant_long(r#"{"shape":"circle","radius":[70,70,70],"parts":1,"count":1,"every":90,"duration":91,"life":200,"size":[1,1,1],"tilt_over":[[0,0,0,0],[90,0,3.14159265,0]]}"#);
        let at = m.sprites(90., nought);
        assert_eq!(at.len(), 2);
        assert!((at[0].pos[0] + at[1].pos[0]).abs() < 1e-3 && (at[0].pos[2] + at[1].pos[2]).abs() < 1e-3 && at[0].pos != at[1].pos, "{:?} {:?}", at[0].pos, at[1].pos);
    }

    #[test]
    fn a_card_in_its_emitters_frame_turns_with_it() {
        let m = brilliant(r#"{"draw":"own","count":1,"life":100,"size":[1,1,1],"follows":true,"tilt_frame":true,"tilt_over":[[24,0,0.8727,1.5708],[52,0,0,0]],"turn3":[[0,0],[0,0],[0,0]],"mesh":{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}}"#);
        let of = |frame: f32| m.sprites(frame, nought)[0].turn3.expect("turned");
        assert!(close(&of(10.), &of(24.)), "the first key held");
        let by: [f32; 3] = std::array::from_fn(|a| of(24.)[a] - of(52.)[a]);
        assert!(close(&by, &[0., -0.8727, -1.5708]), "{by:?}");
    }

    /// BUG-5e1a7ca4 (CROSS CHOP's hands, and the other meshes a clip turns): Brilliant Diamond's mesh that stands in its emitter's
    /// frame turns with `tilt_over`, about three axes as about one. The maker says y and z turned over, a mesh's turn is told in
    /// the file's own sense.
    #[test]
    fn a_brilliant_diamond_mesh_turns_as_its_clip_says() {
        let m = brilliant(r#"{"draw":"mesh","count":1,"life":100,"size":[1,1,1],"follows":true,"tilt_frame":true,"tilt_over":[[0,-0.7854,-1.5708,-0.6283]],"mesh":{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}}"#);
        let turned = m.sprites(10., nought)[0].turn3.expect("turned");
        assert!(close(&turned, &[-0.7854, 1.5708, 0.6283]), "{turned:?}");
    }

    #[test]
    fn a_fall_by_the_frame_is_summed_frame_by_frame() {
        let of = |more: &str, frame: f32| brilliant(&format!(r#"{{"count":1,"life":60,"size":[1,1,1],"drag":0.95{more}}}"#)).sprites(frame, nought)[0].pos[1];
        let late = r#","fall_over":[[18,0,0,0],[124,0,-0.08,0]]"#;
        assert!((of(late, 18.) - of("", 18.)).abs() < 1e-5, "not fallen yet");
        assert!(of(late, 50.) < of("", 50.) - 0.01, "then it falls");
        let (one, fall) = (of(r#","fall_over":[[0,0,-0.075,0]]"#, 30.), of(r#","fall":[0,-0.075,0]"#, 30.));
        assert!((one - fall).abs() < 1e-4, "{one} {fall}");
    }

    #[test]
    fn a_life_by_the_frame_is_the_particles_at_its_birth() {
        let m = brilliant(r#"{"count":1,"every":54,"duration":55,"life":70,"size":[1,1,1],"life_over":[[0,30],[54,4]]}"#);
        assert_eq!([40., 56., 58.].map(|f| m.sprites(f, nought).len()), [0, 1, 0]);
    }

    /// SOLAR BEAM's rings at the foe: the emitter's own size keys, by its frame, stand for its size at each birth.
    #[test]
    fn a_particles_size_is_the_emitters_own_at_its_birth() {
        let m = brilliant(r#"{"count":1,"delay":4,"every":4,"duration":6,"life":60,"size":[10,1,10],"size_over":[[4,6,1,6],[10,15,1,15]]}"#);
        let mut wide: Vec<f32> = m.sprites(20., anchor).iter().map(|s| s.size[0]).collect();
        wide.sort_by(f32::total_cmp);
        assert_eq!(wide.len(), 2);
        assert!((wide[1] / wide[0] - 2.).abs() < 1e-3, "born at 4 and 8: 6 and 12: {wide:?}");
    }

    #[test]
    fn a_speed_that_dies_over_a_life_takes_a_particle_less_far() {
        let far = |over: &str| brilliant(&format!(r#"{{"count":1,"life":40,"size":[1,1,1],"velocity":[0,-10,0]{over}}}"#)).sprites(20., anchor)[0].pos[1];
        let (whole, slowing) = (far(""), far(r#","speed_over":[[0,1],[1,0]]"#));
        let start = brilliant(r#"{"count":1,"life":40,"size":[1,1,1]}"#).sprites(20., anchor)[0].pos[1];
        assert!(((slowing - start) - (whole - start) * 0.75).abs() < 1e-3, "{whole} {slowing} {start}");
    }

    #[test]
    fn a_cut_emitters_sprites_say_their_alpha_is_cut() {
        let of = |more: &str| brilliant(&format!(r#"{{"count":1,"life":20,"size":[1,1,1],"alpha":[[0,0.5]]{more}}}"#)).sprites(0., anchor)[0].cut;
        assert_eq!((of(""), of(r#","alpha_cut":true"#)), (false, true));
    }

    #[test]
    fn a_mask_pictures_particle_mixes_its_two_colours_however_its_picture_is_stored() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":30,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
                {"count":1,"life":20,"bright":2,"colour":[[0,1,1,0]],"colour_2":[[0,0.5,0,0]],"picture":{"file":"p","across":1,"down":1,"frames":1,"linear":true}},
                {"count":1,"life":20,"colour":[[0,1,1,0]],"colour_2":[[0,1,1,0]],"picture":{"file":"p","across":1,"down":1,"frames":1,"linear":true}},
                {"count":1,"life":20,"colour":[[0,1,1,0]],"colour_2":[[0,1,0,0]],"picture":{"file":"p","across":1,"down":1,"frames":1}},
                {"count":1,"life":20,"colour":[[0,1,1,0]],"colour_2":[[0,1,0,0]],"mix":true,"picture":{"file":"p","across":1,"down":1,"frames":1}}]}}"#,
        )
        .expect("the made-up move reads");
        let born = m.sprites(0., anchor);
        // (The third now takes it too: a Let's Go file with two colours mixes them however its picture is stored; `linear` says only how
        // the picture's numbers are stored. design-two-colour-effects-1223.)
        assert_eq!(born.iter().map(|s| s.second).collect::<Vec<_>>(), [Some([1., 0., 0.]), Some([1., 1., 0.]), Some([1., 0., 0.]), Some([1., 0., 0.])]);
        assert_eq!(born[2].combine, Combine::Mix);
    }

    #[test]
    fn a_lets_go_particle_with_two_colours_mixes_them_however_its_picture_is_stored() {
        let two = |game: &str, more: &str| {
            let text = r#"{"format":1,"move":{GAME"rate":60,"end":60,"steps":[{"at":0,"to":30,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
                {"count":1,"life":20,"colour":[[0,1,1,0]],MORE"picture":{"file":"p","across":1,"down":1,"frames":1}}]}}"#;
            Made::parse(&text.replace("GAME", game).replace("MORE", more)).expect("the made-up move reads").sprites(0., anchor)[0].second
        };
        let second = r#""colour_2":[[0,1,0,0]],"#;
        assert_eq!(two("", second), Some([1., 0., 0.]));
        assert_eq!(two(r#""game":"bdsp","#, second), None);      // Brilliant Diamond says its word: without one nothing is assumed
        assert_eq!(two("", ""), None);
        // A move mixed already (EMBER's, FLAMETHROWER's and WATER GUN's kind: two colours, a picture whose values are not sRGB ones) is
        // drawn the same with the word as without it.
        let drawn = |word: &str| {
            let text = r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":30,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
                {"count":1,"life":20,WORD"colour":[[0,1,1,0]],"colour_2":[[0,1,0,0]],"picture":{"file":"p","across":1,"down":1,"frames":1,"linear":true}}]}}"#;
            let born = Made::parse(&text.replace("WORD", word)).expect("the made-up move reads").sprites(0., anchor);
            (born[0].rgba, born[0].second, born[0].combine)
        };
        assert_eq!(drawn(""), drawn(r#""combine":"mix","#));
    }

    #[test]
    fn a_shake_goes_up_and_down_and_dies_away() {
        let m = made();
        assert_eq!(m.shake(59.), 0.);
        assert!(m.shake(60.) > 0.19 && m.shake(62.) < 0. && m.shake(68.).abs() < 0.05);
    }

    /// HAIL's pieces: pale ice, the white line picture added by the second colour's own alpha, never whole over black.
    #[test]
    fn an_iced_mesh_keeps_its_second_colour_and_that_colours_alpha() {
        let s = brilliant(r#"{"count":1,"life":20,"size":[1,1,1],"combine":"picture","ice":[1,0,2,1],"colour":[[0,0.9,1,1]],"colour_2":[[0,0.4,0.7,1]],"alpha_2":[[0,0.5]]}"#).sprites(0., anchor)[0].clone();
        assert_eq!(s.second, Some([0.4, 0.7, 1.]));
        assert_eq!(s.erode, Some([0., 0.5]));
    }

    /// THUNDERBOLT's black strand: an emitter that mixes two equal colours is that colour, not the colour times the picture.
    #[test]
    fn a_mix_of_one_colour_is_still_a_mix() {
        let one = brilliant(r#"{"count":1,"life":20,"size":[1,1,1],"combine":"mix","mix":true,"colour":[[0,1,1,0]],"colour_2":[[0,1,1,0]]}"#).sprites(0., anchor)[0].clone();
        assert_eq!((one.second, one.combine), (Some([1., 1., 0.]), Combine::Mix));
        let none = brilliant(r#"{"count":1,"life":20,"size":[1,1,1],"combine":"add","colour":[[0,1,1,0]],"colour_2":[[0,0,0,0]]}"#).sprites(0., anchor)[0].clone();
        assert_eq!((none.second, none.combine), (None, Combine::Product), "nothing to add");
    }
}

#[cfg(test)]
mod by_size_tests {
    use super::*;

    /// A target 0.5 m high (the size is asked as node 0x200) whose point 5 is at (0, 1, 6), the user at the origin.
    fn anchor(who: usize, node: u32) -> Anchor {
        match (who, node) {
            (_, n) if n & 0x200 != 0 => Anchor { pos: [0., 0.5, 0.], yaw: 0. },
            (1, 5) => Anchor { pos: [0., 1., 6.], yaw: 0. },
            _ => Anchor { pos: [0.; 3], yaw: 0. },
        }
    }

    fn made(steps: &str) -> Made {
        let text = format!(
            r#"{{"format":1,"move":{{"rate":60,"end":60,"steps":[{{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}},{steps}]}},"files":{{"f":[{{"count":1,"every":100,"duration":1,"life":100,"size":[100,100,100]}}]}}}}"#
        );
        Made::parse(&text).expect("the made-up move reads")
    }

    /// BUG-5e1a7bb2 (design/move-easings-1231.md): a set's and a model's own steps run by their ease numbers too, not evenly. Each
    /// goes from 0 (or 1) over frames 0 to 20 by ease 8; half way it is seven eighths there.
    #[test]
    fn a_sets_and_a_models_own_steps_run_by_their_ease_numbers() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":40,"steps":[
                {"at":0,"to":40,"do":"particle","handle":1,"file":"f"},
                {"at":0,"to":40,"do":"model","handle":2,"file":"m"},
                {"at":0,"to":0,"do":"particle_spot","handle":1,"spot":0,"pos":[0,0,0]},
                {"at":0,"to":20,"do":"particle_spot","handle":1,"spot":0,"pos":[0,800,0],"ease":8},
                {"at":0,"to":0,"do":"particle_scale","handle":1,"scale":[1,1,1]},
                {"at":0,"to":20,"do":"particle_scale","handle":1,"scale":[3,3,3],"ease":8},
                {"at":0,"to":20,"do":"particle_turn_offset","handle":1,"rot":[0,80,0],"ease":8},
                {"at":0,"to":20,"do":"particle_colour","handle":1,"colour":[0,0,0],"alpha":0,"ease":8},
                {"at":0,"to":0,"do":"model_scale","handle":2,"scale":[1,1,1]},
                {"at":0,"to":20,"do":"model_scale","handle":2,"scale":[3,3,3],"ease":8},
                {"at":0,"to":20,"do":"model_turn","handle":2,"rot":[0,80,0],"ease":8}]},
              "files":{"f":[{"count":1,"every":10,"duration":1,"life":100,"size":[50,50,50]}]},"models":{"m":"m.glb"}}"#,
        )
        .expect("the made-up move reads");
        let near = |a: f32, b: f32, what: &str| assert!((a - b).abs() < 1e-4, "{what}: {a} is not {b}");
        let at = |frame| m.placed("particle", 1, frame, &Stood::default(), &anchor).0[1];
        near(at(10.) - at(0.), (at(20.) - at(0.)) * 0.875, "the set's place");
        near(m.set_scale(1, 10.)[0], 2.75, "the set's scale");
        near(m.turn_offset(1, 10.)[1], 70f32.to_radians(), "the set's turn");
        near(m.multiplied("particle_colour", Some(1), 10.)[3], 0.125, "the set's colour");
        near(m.along("model_scale", 2, 10., |p| p.scale.unwrap_or([1.; 3]), [1.; 3])[0], 2.75, "the model's scale");
        near(m.models(10., anchor)[0].rot[1] - m.models(0., anchor)[0].rot[1], 70f32.to_radians(), "the model's turn");
    }

    /// BUG-5e1a7ba6: the stat fall's set on SNORLAX, drawn 1.35 times Let's Go's, and on RATTATA, 0.93 times.
    #[test]
    fn a_set_hung_on_a_body_keeps_its_share_of_a_tall_body_and_of_a_small_one() {
        let m = made(r#"{"at":0,"to":0,"do":"particle_scale","handle":1,"scale":[0.9,0.9,0.9]},{"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":15,"pos":[0,20,0]}"#);
        for (grown, point) in [(1.35, 0.90), (0.93, 0.19)] {
            let body = move |_: usize, node: u32| Anchor { pos: [0., if node == 15 { point } else { 0. }, 0.], yaw: 0. };
            let of = |b: f32| m.sprites_stood(10., &Stood::default().beside([1., b]), body).remove(0);
            let (one, two) = (of(1.), of(grown));
            assert!((two.size[0] / one.size[0] - grown).abs() < 1e-3, "{:?} {:?}", one.size, two.size);
            assert!((two.pos[1] - (point + 0.2 * grown)).abs() < 1e-3, "{:?}", two.pos);
        }
    }

    #[test]
    fn a_set_sized_by_its_body_takes_no_second_measure() {
        let m = made(r#"{"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":5,"pos":[0,0,0],"by_size":1}"#);
        let body = |_: usize, n: u32| Anchor { pos: [0., if n & 0x200 != 0 { 0.81 } else { 0. }, 0.], yaw: 0. };
        let of = |b: f32| m.sprites_stood(10., &Stood::default().beside([1., b]), body).remove(0).size[0];
        assert!((of(1.35) - of(1.)).abs() < 1e-6);
    }

    #[test]
    fn a_brilliant_diamond_set_keeps_its_own_metres() {
        let text = r#"{"format":1,"move":{"game":"bdsp","rate":60,"end":60,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"},{"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":5,"pos":[0,0,0]}]},"files":{"f":[{"count":1,"every":100,"duration":1,"life":100,"size":[100,100,100]}]}}"#;
        let m = Made::parse(text).expect("reads");
        let of = |b: f32| m.sprites_stood(10., &Stood::default().beside([1., b]), anchor).remove(0).size[0];
        assert!((of(1.35) - of(1.)).abs() < 1e-6);
    }

    #[test]
    fn a_model_hung_on_a_body_keeps_its_share_of_the_body() {
        let m = Made::parse(r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":60,"do":"model","handle":3,"file":"m"},{"at":0,"to":0,"do":"model_place","handle":3,"who":1,"node":5,"pos":[0,60,0]}]},"files":{},"models":{"m":"models/m.glb"}}"#).expect("reads");
        let at = |b: f32| m.models_stood(10., &Stood::default().beside([1., b]), anchor).remove(0);
        let (one, two) = (at(1.), at(1.35));
        assert!((two.scale[0] / one.scale[0] - 1.35).abs() < 1e-3, "{:?}", two.scale);
        assert!((two.pos[1] - (1. + 0.6 * 1.35)).abs() < 1e-3, "{:?}", two.pos);
    }

    #[test]
    fn the_stat_falls_cone_clears_a_wide_body_and_keeps_to_a_small_one() {
        let dir = std::env::temp_dir().join(format!("made-fall-size-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("letsgo_effects/made")).expect("folder");
        let fall = r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"},{"at":0,"to":0,"do":"particle_scale","handle":1,"scale":[0.9,1.0,0.9]},{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":15,"pos":[0,20,0]}]},"files":{"f":[{"count":1,"every":100,"duration":1,"life":100,"size":[80,80,80],"shape":"points","radius":[1,1,1],"points":[[0,-60,0,0,0,0]]}]}}"#;
        std::fs::write(dir.join("letsgo_effects/made/es009.json"), fall).expect("file");
        let found = read(&dir);
        std::fs::remove_dir_all(&dir).expect("gone");
        let born = |grown: f32, point: f32| {
            let body = move |_: usize, node: u32| Anchor { pos: [0., if node == 15 { point } else { 0. }, 0.], yaw: 0. };
            made_for(&found, "STAT_DOWN_DEF").expect("the fall").sprites_stood(10., &Stood::default().beside([grown, 1.]), body).remove(0)
        };
        let (tall, small) = (born(1.35, 0.90), born(0.93, 0.19));
        assert!((tall.size[0] / small.size[0] - 1.35 / 0.93).abs() < 1e-3, "{:?} {:?}", tall.size, small.size);
        assert!((tall.pos[1] - (0.90 - 0.4 * 1.35)).abs() < 0.02 && (small.pos[1] - (0.19 - 0.4 * 0.93)).abs() < 0.02, "{} {}", tall.pos[1], small.pos[1]);
    }

    #[test]
    fn a_part_on_a_small_body_is_small() {
        let of = |flag: u32| {
            made(&format!(r#"{{"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":5,"pos":[0,0,200],"by_size":{flag}}}"#)).sprites(10., anchor).remove(0)
        };
        let (plain, sized) = (of(0), of(1));
        assert!((sized.size[0] - plain.size[0] * 0.5).abs() < 1e-4, "{} of {}", sized.size[0], plain.size[0]);
        assert!((plain.pos[2] - 8.).abs() < 1e-4 && (sized.pos[2] - 7.).abs() < 1e-4, "{} {}", plain.pos[2], sized.pos[2]);
    }

    /// DIG's heap (BUG-5e1a7c27) is as large as its digger: CLEFAIRY's, GOLEM's and RHYDON's battle sizes are 0.74, 1.30 and 1.46.
    /// At size 1 the heap is 1.03 m across (a ring of radius 0.30 m of rocks 0.43 m wide), so theirs are 0.76, 1.34 and 1.50 m.
    #[test]
    fn digs_earth_follows_a_large_body_as_well_as_a_small_one() {
        let heap = |file: &str, battle: f32| {
            let m = Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":60,"end":60,"steps":[{{"at":0,"to":60,"do":"particle","handle":1,"file":"{file}"}},
                {{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":16,"pos":[0,0,0],"by_size":1}},
                {{"at":0,"to":0,"do":"particle_scale","handle":1,"scale":[2,2,2]}}]}},
                "files":{{"{file}":[{{"count":1,"every":100,"duration":1,"life":100,"size":[20,20,20]}}]}}}}"#
            ))
            .expect("the made-up move reads");
            m.sprites(10., move |who, node| if node & SIZE != 0 { Anchor { pos: [0., battle, 0.], yaw: 0. } } else { anchor(who, node) }).remove(0).size[0]
        };
        let one = heap("ew091_in_ground.ptcl", 1.);
        for battle in [0.74_f32, 1.30, 1.46] {
            let across = 1.03 * heap("ew091_in_ground.ptcl", battle) / one;
            assert!((across - 1.03 * battle).abs() < 1e-3, "{battle}: {across} m");
        }
    }

    /// BUG-5e1a7bb2, FLY: a shot placed by a user held in the air counts its height at every point, taken where the view is cut in
    /// and held while the body comes down (Let's Go's horizon stands still through its sky shot, lookup 277).
    #[test]
    fn a_view_of_a_user_held_aloft_stands_at_its_height() {
        let of = |float: u32| Made::parse(&format!(
            r#"{{"format":1,"move":{{"game":"letsgo","rate":60,"end":200,"steps":[{{"at":0,"to":0,"do":"move_pos","who":0,"pos":[0,600,0]}},
            {{"at":0,"to":0,"do":"float","who":0,"on":{float}}},{{"at":22,"to":22,"do":"camera_to","who":0,"node":15,"pos":[80,-150,500],"look":[0,-150,0]}},
            {{"at":22,"to":45,"do":"camera_to","who":0,"node":15,"pos":[80,-50,500],"look":[0,0,0]}},{{"at":44,"to":108,"do":"move_pos","who":0,"pos":[0,100,-200]}},
            {{"at":70,"to":114,"do":"camera_to","who":0,"node":15,"pos":[400,-50,200],"look":[0,0,0]}}]}},"files":{{}}}}"#
        )).expect("reads");
        for frame in [30., 50., 80., 120.] {
            let lift = of(1).camera(frame).lift[1];
            assert!((lift - 6.).abs() < 0.05, "frame {frame}: {lift}");
        }
        // SURF's rise is a `move_to`: not counted; nor is a height the user has come home from.
        let other = |up: &str| Made::parse(&format!(
            r#"{{"format":1,"move":{{"game":"letsgo","rate":60,"end":200,"steps":[{up},{{"at":0,"to":0,"do":"float","who":0,"on":1}},
            {{"at":171,"to":171,"do":"camera_to","who":0,"node":15,"pos":[80,-150,500],"look":[0,-150,0]}}]}},"files":{{}}}}"#
        )).expect("reads");
        assert_eq!(other(r#"{"at":40,"to":95,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,150,-400]}"#).camera(175.).lift[1], 0.);
        assert_eq!(other(r#"{"at":0,"to":0,"do":"move_pos","who":0,"pos":[0,600,0]},{"at":100,"to":100,"do":"move_back","who":0}"#).camera(175.).lift[1], 0.);
    }

    /// BUG-5e1a7bb2 (D-2347): what the file sizes by the body takes the shot's own measure, however large, its offset too.
    #[test]
    fn a_large_body_enlarges_a_sized_part() {
        let of = |measure: f32, flag: u32| {
            made(&format!(r#"{{"at":0,"to":0,"do":"particle_place","handle":1,"who":1,"node":5,"pos":[0,0,200],"by_size":{flag}}}"#))
                .sprites(10., move |who, node| if node & SIZE != 0 { Anchor { pos: [0., measure, 0.], yaw: 0. } } else { anchor(who, node) })
                .remove(0)
        };
        let plain = of(1.5, 0);
        for measure in [1.75_f32, 1.30, 0.53] {
            let sized = of(measure, 1);
            assert!((sized.size[0] - plain.size[0] * measure).abs() < 1e-4, "{measure}: {} of {}", sized.size[0], plain.size[0]);
            assert!((sized.pos[2] - (6. + 2. * measure)).abs() < 1e-4, "{measure}: {}", sized.pos[2]);
        }
    }

    /// A stat change's parts are drawn with no depth test only where their own file says so: what is behind the body stays behind it.
    #[test]
    fn a_stat_change_is_drawn_by_its_files_own_depth_test() {
        let dir = std::env::temp_dir().join(format!("made-rise-depth-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("letsgo_effects/made")).expect("folder");
        let pokemon = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
        for through in [false, true] {
            let rise = r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"},{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":5,"pos":[0,0,0]}]},"files":{"f":[{"count":1,"every":100,"duration":1,"life":100,"size":[100,100,100],"through":THROUGH}]}}"#;
            std::fs::write(dir.join("letsgo_effects/made/es008.json"), rise.replace("THROUGH", if through { "true" } else { "false" })).expect("file");
            let found = read(&dir);
            assert_eq!(made_for(&found, "STAT_UP_ATK").expect("the rise").sprites(10., pokemon)[0].through, through);
        }
        std::fs::remove_dir_all(&dir).expect("gone");
    }

    /// A stat's rise is born on its Pokemon: the folder's own file, taken for a rise's look, gives a particle at the place
    /// of the Pokemon it is placed on; without the file, nothing.
    #[test]
    fn a_stat_rise_is_born_on_its_pokemon() {
        let dir = std::env::temp_dir().join(format!("made-rise-born-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("letsgo_effects/made")).expect("folder");
        let rise = r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"},{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":5,"pos":[0,0,0]}]},"files":{"f":[{"count":1,"every":100,"duration":1,"life":100,"size":[100,100,100]}]}}"#;
        std::fs::write(dir.join("letsgo_effects/made/es008.json"), rise).expect("file");
        let found = read(&dir);
        std::fs::remove_dir_all(&dir).expect("gone");
        let pokemon = |who: usize, _: u32| Anchor { pos: if who == 0 { [3., 1., 5.] } else { [0.; 3] }, yaw: 0. };
        let born = made_for(&found, "STAT_UP_ATK").expect("the rise").sprites(10., pokemon);
        assert_eq!(born.len(), 1);
        assert_eq!(born[0].pos, [3., 1., 5.]);
    }

    #[test]
    fn a_followed_particle_stands_at_its_pokemons_point() {
        let at = made(r#"{"at":0,"to":60,"do":"particle_follow","handle":1,"on":1,"whom":1,"node":5,"offset":[0,0,0]}"#).sprites(10., anchor).remove(0).pos;
        assert!((at[1] - 1.).abs() < 1e-4 && (at[2] - 6.).abs() < 1e-4, "{at:?}");
    }

    /// WATERFALL (BUG-5e1a7c38): the splash follows the user's feet and the user rides 14 m up; ours left it where the user had stood.
    #[test]
    fn what_follows_a_pokemons_feet_goes_up_with_it() {
        // (WATERFALL's own file lets the user off the ground first: without that a `move_to` stays on it)
        let moved = r#"{"at":0,"to":0,"do":"float","who":0,"on":1},{"at":0,"to":10,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,1400,0]},"#;
        let follow = r#"{"at":0,"to":60,"do":"particle_follow","handle":1,"on":1,"whom":0,"node":0,"offset":[0,20,0]}"#;
        // WATERFALL's splash: the part its emitter carries goes with the point; one it leaves stays where it was born (15), up there.
        let splash = |carried: bool| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":60,"end":60,"steps":[{{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}},{moved}{follow}]}},"files":{{"f":[{{"count":1,"every":100,"duration":1,"delay":15,"life":100,"size":[100,100,100],"follows":{carried}}}]}}}}"#
            ))
            .expect("the made-up move reads")
        };
        for carried in [true, false] {
            let (m, mut stood) = (splash(carried), Stood::default());
            (0..=20).for_each(|f| stood.take((1, 0), &m, f as f32, anchor));
            let at = m.sprites_stood(20., &stood, anchor).remove(0).pos;
            assert!((at[1] - 14.2).abs() < 1e-3, "carried {carried}: {at:?}");
        }
    }

    /// FLY, DIG and JUMP KICK follow no feet: a point a bone names already moves with the model, so nothing is added to it.
    #[test]
    fn what_follows_a_named_point_is_not_moved_twice() {
        // (WATERFALL's own file lets the user off the ground first: without that a `move_to` stays on it)
        let moved = r#"{"at":0,"to":0,"do":"float","who":0,"on":1},{"at":0,"to":10,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,1400,0]},"#;
        let follow = r#"{"at":0,"to":60,"do":"particle_follow","handle":1,"on":1,"whom":0,"node":5,"offset":[0,0,0]}"#;
        let at = made(&format!("{moved}{follow}")).sprites(20., anchor).remove(0).pos;
        assert!(at[1].abs() < 1e-3, "{at:?}");
    }

    /// EARTHQUAKE brings the ground it plays on: the black that stands for a hidden arena would cover that ground past the target.
    #[test]
    fn a_fade_over_a_hidden_background_keeps_the_veil_behind() {
        let json = r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":80,"steps":[{"at":0,"to":0,"do":"screen_colour_on","visible":1},
            {"at":2,"to":6,"do":"screen_colour","colour":[0,0,0],"alpha":1.0},{"at":10,"to":14,"do":"fade_out","colour":[0,0,0],"alpha":255},
            {"at":30,"to":40,"do":"fade_in","type":0}]},"files":{}}"#;
        let made = Made::parse(json).expect("the made-up move reads");
        for frame in [11., 20., 35.] {
            let at = made.stage(frame, anchor);
            assert_eq!(at.under, [0., 0., 0., 1.], "frame {frame}: {at:?}");
            assert!(!at.on_backdrop && at.tint[3] > 0., "the fade is over the whole view: {at:?}");
        }
        let after = made.stage(50., anchor);
        assert!(after.on_backdrop && after.under[3] == 0., "{after:?}");
    }

    #[test]
    fn a_move_with_ground_of_its_own_lays_no_black_over_it() {
        let made = |file: &str| {
            let json = r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":40,"steps":[{"at":10,"to":30,"do":"background","visible":0},
                {"at":30,"to":30,"do":"background","visible":1},{"at":10,"to":30,"do":"model","handle":1,"file":"FILE"}]},"files":{}}"#;
            Made::parse(&json.replace("FILE", file)).expect("the made-up move reads")
        };
        let own = made("ew089_floor.gfbmdl").stage(20., anchor);
        assert!(own.own_stage && own.tint[3] == 0., "{own:?}");
        let boxed = made("ew606_box01.gfbmdl").stage(20., anchor);
        assert!(!boxed.own_stage && boxed.tint == [0., 0., 0., 1.], "a move with no ground keeps the black: {boxed:?}");
        assert!(boxed.arena_gone && own.arena_gone, "the arena goes with the background, a floor of the move's own or not: {boxed:?}");
        assert!(!made("ew089_floor.gfbmdl").stage(35., anchor).own_stage, "the arena is back");
    }
}

#[cfg(test)]
mod model_follows_model_tests {
    use super::*;

    /// ASSURANCE's hands go with a model that is not drawn: they stand beside it at every frame, and turned as it is.
    #[test]
    fn a_model_that_goes_with_a_model_stands_beside_it() {
        let made = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":100,"steps":[
                {"at":0,"to":100,"do":"model","handle":50,"file":"l"},
                {"at":0,"to":0,"do":"model_place","handle":50,"who":1,"node":2,"pos":[0,0,0]},
                {"at":0,"to":100,"do":"model","handle":1,"file":"h"},
                {"at":0,"to":100,"do":"model_follow_model","handle":1,"model":50,"on_pos":1,"on_turn":1,"offset":[0,0,0]},
                {"at":20,"to":20,"do":"model_move","handle":50,"pos":[900,0,0],"relative":0}]},
              "files":{},"models":{"h":"h.glb"}}"#,
        )
        .expect("the made-up move reads");
        let anchor = |who: usize, _: u32| Anchor { pos: [0., 0., if who == 0 { 1. } else { -2. }], yaw: who as f32 };
        let at = |f: f32| made.models(f, anchor)[0].clone();
        assert!((at(5.).pos[2] + 2.).abs() < 1e-4, "where the other stands: {:?}", at(5.).pos);
        let led = made.placed("model", 50, 30., &Stood::default(), &anchor).0;
        assert!((at(30.).pos[0] - led[0]).abs() < 1e-4 && led[0].abs() > 1., "and where it goes: {:?}", at(30.).pos);
    }
}

#[cfg(test)]
mod screen_correction_tests {
    use super::*;

    /// THROAT CHOP's screen is turned over from the frame its correction is shown to the frame it is hidden.
    #[test]
    fn the_screen_is_turned_over_only_while_the_correction_is_on() {
        let made = Made::parse(
            r#"{"format":1,"move":{"rate":30,"end":100,"steps":[
                {"at":28,"to":28,"do":"screen_correct_on","visible":1},
                {"at":28,"to":28,"do":"screen_correct","inversion":1},
                {"at":49,"to":49,"do":"screen_correct_on","visible":0}]},"files":{},"models":{}}"#,
        )
        .expect("the made-up move reads");
        assert_eq!([0., 28., 48., 49.].map(|f| made.inversion(f)), [0., 1., 1., 0.]);
    }
}

#[cfg(test)]
mod further_clip_tests {
    use super::*;

    /// The user asked by an attack's number beside its attack step plays that clip too, at its own frame.
    #[test]
    fn a_users_further_clip_is_asked_at_its_own_frame() {
        let of = |steps: &str| {
            let text = format!(r#"{{"format":1,"move":{{"game":"bdsp","rate":30,"end":100,"steps":[{steps}]}},"files":{{}}}}"#);
            Made::parse(&text).expect("the made-up move reads").again_clip(0)
        };
        let attack = r#"{"at":42,"to":42,"do":"attack_motion","who":0,"motion":30}"#;
        assert_eq!(of(&format!(r#"{{"at":3,"to":3,"do":"motion","who":0,"motion":30}},{attack}"#)), Some((0.1, 3)));
        assert_eq!(of(&format!(r#"{attack},{{"at":60,"to":60,"do":"motion","who":0,"motion":32}}"#)), Some((2., 6)));
        assert_eq!(of(&format!(r#"{attack},{{"at":42,"to":42,"do":"motion","who":0,"motion":30}}"#)), None);
        assert_eq!(of(r#"{"at":3,"to":3,"do":"motion","who":0,"motion":30}"#), None);
    }
}

#[cfg(test)]
mod child_past_its_step_tests {
    use super::*;

    /// A step ends at 10 with a particle of 30 frames in the air: the child that one bears half way through its life is part of
    /// what lives on, and is seen until it is gone.
    #[test]
    fn a_child_of_a_particle_born_in_its_step_lives_past_the_step() {
        let mut made = Made::parse(
            r#"{"format":1,"move":{"game":"bdsp","rate":30,"end":100,"steps":[{"at":0,"to":10,"do":"particle","handle":1,"file":"f"}]},
              "files":{"f":[{"count":1,"life":30,"size":[5,5,5]},{"count":1,"life":30,"size":[5,5,5],"born_of":{"emitter":0,"at":0.5,"inherit":[]}}]}}"#,
        )
        .expect("the made-up move reads");
        let seen = |made: &Made, frame: f32| made.sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).iter().map(|s| s.emitter).collect::<Vec<_>>();
        assert_eq!(seen(&made, 20.), [0, 1]);
        assert_eq!(seen(&made, 40.), [1], "the parent is gone, its child not yet");
        assert_eq!(seen(&made, 46.), [0usize; 0]);
        made.outlives = false;
        assert_eq!(seen(&made, 20.), [0usize; 0]);
    }

    /// Let's Go's particles end with their step: only Brilliant Diamond's live on.
    #[test]
    fn a_lets_go_particle_does_not_outlive_its_step() {
        let made = Made::parse(
            r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":100,"steps":[{"at":0,"to":10,"do":"particle","handle":1,"file":"f"}]},
              "files":{"f":[{"count":1,"life":30,"size":[5,5,5]}]}}"#,
        )
        .expect("the made-up move reads");
        let seen = |frame: f32| made.sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).len();
        assert_eq!((seen(10.), seen(11.), seen(20.)), (1, 0, 0));
    }
}

#[cfg(test)]
mod stop_fade_tests {
    use super::{Anchor, Made};

    #[test]
    fn a_part_marked_to_fade_is_gone_thirty_frames_after_its_stop() {
        let of = |fade: &str| {
            Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":60,"end":200,"steps":[{{"at":0,"to":200,"do":"particle","handle":1,"file":"f"}},
                    {{"at":20,"to":20,"do":"particle_stop","handle":1}}]}},
                  "files":{{"f":[{{"count":1,"life":180,"size":[5,5,5]{fade}}}]}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let anchor = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
        let fading = of(r#","fade_out":30"#);
        assert_eq!(fading.sprites(20., anchor)[0].rgba[3], 1.);
        assert!((fading.sprites(35., anchor)[0].rgba[3] - 0.5).abs() < 0.01);
        assert!(fading.sprites(50., anchor).is_empty());
        let unmarked = of("");
        assert_eq!(unmarked.sprites(50., anchor).iter().map(|s| s.rgba[3]).collect::<Vec<_>>(), [1.]);
    }
}

#[cfg(test)]
mod carried_shot_tests {
    use super::{Anchor, Made, SIZE};

    /// BUG-5e1a7cb1: a shot by a body the move has put elsewhere, with no place record of its own, was aimed from the body's
    /// empty spot. It goes from where the body is, along the ground.
    #[test]
    fn a_shot_by_a_moved_body_goes_with_it_along_the_ground() {
        let anchor = |who: usize, _: u32| Anchor { pos: if who == 1 { [0., 0., 10.] } else { [0.; 3] }, yaw: 0. };
        let of = |more: &str| {
            let text = format!(r#"{{"format":1,"move":{{"game":"bdsp","rate":30,"end":100,"steps":[{{"at":0,"to":0,"do":"float","who":1,"on":1}},{{"at":5,"to":5,"do":"move_pos","who":1,"pos":[300,200,0],"rate":100}}{more},{{"at":20,"to":20,"do":"camera_to","who":1,"node":6,"pos":[50,0,450],"look":[0,0,0]}}]}},"files":{{}}}}"#);
            Made::parse(&text).expect("the made-up move reads")
        };
        let m = of("");
        let (shot, stage) = (m.camera(20.).to, m.stage(20., anchor).offset[1]);
        assert!(stage[0].abs() > 1. && stage[1].abs() > 1., "the body is away from its spot and up: {stage:?}");
        assert_eq!(m.carried_along(shot, 1, 6, anchor), [stage[0], 0., stage[2]]);
        assert_eq!(m.carried_along(shot, 0, 6, anchor), [0.; 3], "the other body's point is its own");
        assert_eq!(m.carried_along(shot, 1, 6 | SIZE, anchor), [0.; 3]);
        let back = of(r#",{"at":10,"to":10,"do":"move_back","who":1}"#);
        assert_eq!(back.carried_along(back.camera(20.).to, 1, 6, anchor), [0.; 3], "put back");
        let placed = of(r#",{"at":20,"to":20,"do":"particle_place","handle":1,"who":1,"node":6,"pos":[0,0,0]}"#);
        assert_eq!(placed.carried_along(placed.camera(20.).to, 1, 6, anchor), [0.; 3], "a shot with a place record keeps that place");
    }
}

#[cfg(test)]
mod dim_veil_tests {
    use super::{Anchor, Made};

    #[test]
    fn diamonds_near_black_veil_is_as_dark_over_light_as_over_screen_values() {
        let of = |colour: &str| {
            let text = format!(r#"{{"format":1,"move":{{"game":"bdsp","rate":30,"end":100,"steps":[{{"at":0,"to":0,"do":"screen_colour","colour":{colour},"alpha":0.7}}]}},"files":{{}}}}"#);
            Made::parse(&text).expect("the made-up move reads").stage(10., |_, _| Anchor { pos: [0.; 3], yaw: 0. }).tint[3]
        };
        assert!((of("[0.0,0.0,0.05]") - (1. - 0.3_f32.powf(2.2))).abs() < 1e-4, "night blue: {}", of("[0.0,0.0,0.05]"));
        assert!((of("[1.0,0.2,0.0]") - 0.7).abs() < 1e-4, "a bright one is as it was");
    }

    /// ENDURE's dark red (BUG-5e1a7cb7): the lawn keeps 0.60 of its green in Diamond's film, ours kept 0.79. The alpha leaves
    /// the same share as over screen values, and over black the veil adds the file's alpha times its colour.
    #[test]
    fn diamonds_coloured_veil_keeps_and_adds_what_it_does_over_screen_values() {
        let of = |colour: &str, alpha: f32| {
            let text = format!(r#"{{"format":1,"move":{{"game":"bdsp","rate":30,"end":100,"steps":[{{"at":0,"to":0,"do":"screen_colour","colour":{colour},"alpha":{alpha}}}]}},"files":{{}}}}"#);
            Made::parse(&text).expect("the made-up move reads").stage(10., |_, _| Anchor { pos: [0.; 3], yaw: 0. }).tint
        };
        let red = of("[0.2,0.0,0.0]", 0.4);
        assert!((red[3] - (1. - 0.6_f32.powf(2.2))).abs() < 1e-4, "kept: {red:?}");
        assert!((red[0] * red[3].powf(1. / 2.2) - 0.08).abs() < 1e-4, "added: {red:?}");
        assert_eq!([red[1], red[2]], [0., 0.]);
        // a veil near black keeps its colour as the file says it
        assert!((of("[0.0,0.0,0.05]", 0.7)[2] - 0.05).abs() < 1e-6);
    }
}

#[cfg(test)]
mod program_tests {
    #[test]
    fn a_looks_program_is_read() {
        let text = r#"{"rim":[0,0,0],"power":1,"program":{"shader":"x","numbers":[1,2],"blend":"over","pictures":["p.png"],"wraps":[[1,0]],"inputs":{"3":"uv0"},"tracks":{"1":[[0,2],[1,4]]}}}"#;
        let look: super::Look = serde_json::from_str(text).expect("reads");
        let program = look.program.expect("its program");
        assert_eq!((program.pictures.len(), program.inputs["3"].as_str(), program.cull), (1, "uv0", 0));
        assert_eq!(program.numbers_at(0.5), vec![1., 3.]);
        assert_eq!(serde_json::from_str::<super::Look>(r#"{"rim":[0,0,0],"power":1}"#).expect("one without").program, None);
    }
}

#[cfg(test)]
mod use_throw_tests {
    use super::*;

    /// BUG-5e1a7c36: EXPLOSION threw its clouds the same at every use, one unlucky throw with the left of the foot bare.
    #[test]
    fn two_uses_throw_apart_and_one_use_holds_its_throw() {
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":30,"do":"particle","handle":1,"file":"w"}]},
              "files":{"w":[{"count":20,"life":50,"size":[10,10,10],"size_random":[0.5,0.5,0.5],"shape":"sphere","radius":[100,100,100],"draw":"flat","blend":"add"}]}}"#,
        )
        .expect("the made-up move reads");
        let at = |serial: Option<u32>, frame: f32| {
            let mut stood = Stood::default();
            if let Some(serial) = serial {
                stood.thrown_for(serial, 0);
            }
            m.sprites_stood(frame, &stood, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).into_iter().map(|s| (s.pos, s.size[0])).collect::<Vec<_>>()
        };
        let (first, second) = (at(Some(1), 10.), at(Some(2), 10.));
        assert_eq!((first.len(), second.len()), (20, 20), "as many at every use");
        assert_ne!(first, second, "another use, another throw");
        assert_eq!(first, at(Some(1), 10.), "one use, one throw");
        assert_eq!(first.iter().map(|p| p.1).collect::<Vec<_>>(), at(Some(1), 20.).iter().map(|p| p.1).collect::<Vec<_>>(), "each particle its own through the use");
        assert_eq!(at(None, 10.), at(None, 10.), "none said: the one throw");
    }
}

#[cfg(test)]
mod overlapped_ramp_tests {
    use super::*;

    /// BUG-5e1a7c1a: MEGAHORN's file asks for full black and begins the way back a frame ahead of the ramp's end (108 to 113, then
    /// 112 to 117), so ours never passed 0.9 and the field went black once. A ramp a later one overlaps has its end's value there.
    #[test]
    fn a_ramp_the_next_one_overlaps_still_reaches_its_value() {
        let veil = |steps: &str, frame: f32| {
            let made = Made::parse(&format!(
                r#"{{"format":1,"move":{{"game":"letsgo","rate":60,"end":200,"steps":[{{"at":0,"to":0,"do":"screen_colour_on","visible":1}},{steps}]}},"files":{{}}}}"#
            ))
            .expect("reads");
            made.stage(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).tint[3]
        };
        let dark = |at: u32, to: u32, alpha: f32| format!(r#"{{"at":{at},"to":{to},"do":"screen_colour","colour":[0,0.01,0],"alpha":{alpha}}}"#);
        let both = [dark(12, 57, 0.5), dark(108, 113, 1.), dark(112, 117, 0.5), dark(118, 123, 1.), dark(122, 127, 0.5)].join(",");
        let full = veil(&dark(108, 113, 1.), 113.);
        for frame in [112., 122.] {
            assert!((veil(&both, frame) - full).abs() < 1e-4, "frame {frame}: {} of {full}", veil(&both, frame));
        }
        assert!(veil(&both, 117.) < full - 0.1, "and goes back");
    }
}

#[cfg(test)]
mod lifted_foe_view_tests {
    use super::*;

    /// BUG-5e1a7c38: WATERFALL sets the foe 5 m up and tells its view from the foe; ours looked at the foe's home point under it,
    /// and neither Pokemon was ever seen in the fall.
    #[test]
    fn a_view_told_from_a_foe_set_off_its_ground_stands_with_it() {
        let made = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":174,"steps":[
                {"at":25,"to":25,"do":"move_pos","who":1,"pos":[0,500,0]},{"at":25,"to":25,"do":"float","who":1,"on":1},
                {"at":25,"to":25,"do":"camera_to","who":1,"node":0,"pos":[200,-400,400],"look":[0,-600,0],"fov":45},
                {"at":26,"to":101,"do":"camera_to","who":1,"node":5,"pos":[100,-150,250],"look":[0,0,0],"fov":50},
                {"at":154,"to":154,"do":"move_back","who":1},{"at":154,"to":154,"do":"float","who":1,"on":0},
                {"at":155,"to":155,"do":"camera_to","who":1,"node":5,"pos":[100,0,250],"look":[0,0,0],"fov":50}]},"files":{}}"#,
        )
        .expect("reads");
        assert!((made.camera(25.).lift[1] - 5.).abs() < 1e-3, "{:?}", made.camera(25.).lift);
        let at = made.camera(60.);
        assert!((at.lift[0] - 5.).abs() < 1e-3 && (at.lift[1] - 5.).abs() < 1e-3, "{:?}", at.lift);
        assert_eq!(made.camera(160.).lift[1], 0., "home again, the view too");
    }
}

#[cfg(test)]
mod placed_twice_tests {
    use super::*;

    /// BUG-5e1a7c43: SURF's drain is placed twice on one frame, by the user and then by the foe, and its sheet lies to one side of its
    /// middle: faced as the foe faces, it ran back to the user. It stands by the foe and faces as the user does.
    #[test]
    fn a_part_placed_by_the_user_then_the_foe_on_one_frame_faces_as_the_user() {
        let made = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":90,"steps":[{"at":10,"to":80,"do":"particle","handle":20,"file":"f"},
                {"at":10,"to":10,"do":"particle_place","handle":20,"who":0,"node":0,"pos":[0,5,0]},
                {"at":10,"to":10,"do":"particle_place","handle":20,"who":1,"node":0,"pos":[0,5,450]}]},"files":{}}"#,
        )
        .expect("reads");
        let stand = |who: usize, _: u32| Anchor { pos: [0., 0., [1.6, -3.8][who.min(1)]], yaw: [std::f32::consts::PI, 0.][who.min(1)] };
        let (at, yaw) = made.placed("particle", 20, 20., &Stood::default(), &stand);
        assert!((at[2] - 0.7).abs() < 1e-3, "4.5 m before the foe: {at:?}");
        assert!((yaw - std::f32::consts::PI).abs() < 1e-3, "faces the foe: {yaw}");
    }
}

#[cfg(test)]
mod along_own_step_tests {
    use super::*;

    fn nought(_who: usize, _node: u32) -> Anchor {
        Anchor { pos: [0.; 3], yaw: 0. }
    }

    /// One `draw` part that goes with its emitter, pushed forward by next to nothing, with `words` of its own.
    fn part(draw: &str, words: &str) -> Made {
        Made::parse(&format!(
            r#"{{"format":1,"move":{{"game":"letsgo","rate":60,"end":200,"steps":[{{"at":0,"to":100,"do":"particle","handle":1,"file":"f"}},
              {{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":0,"pos":[0,0,0]}}]}},
              "files":{{"f":[{{"draw":"{draw}","count":1,"every":100,"duration":1,"life":100,"size":[1,1,1],"follows":true,"push":0.001,"direction":[0,0,1]{words}}}]}}}}"#
        ))
        .expect("the made-up move reads")
    }

    fn way(made: &Made, frame: f32) -> [f32; 3] {
        let sprites = made.sprites(frame, nought);
        let way = sprites[0].along.expect("it lies along a way");
        let far = way.iter().map(|v| v * v).sum::<f32>().sqrt();
        way.map(|v| v / far)
    }

    fn near(a: [f32; 3], b: [f32; 3], by: f32) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < by)
    }

    /// BUG-5e1a7c1a: MEGAHORN's horn pointed down, along the way its emitter travels, which is never its own.
    #[test]
    fn the_emitters_travel_is_not_the_way() {
        for draw in ["along", "stretched"] {
            let got = way(&part(draw, r#","path":[[0,0,60,40],[20,0,0,-10]]"#), 10.);
            assert!(near(got, [0., 0., 1.], 0.01), "{draw}: {got:?}");
        }
    }

    /// The emitter's keyed turn is about x, then y, then z: z first, the horn lay level.
    #[test]
    fn keys_turn_about_x_y_z() {
        let got = way(&part("along", r#","tilt_over":[[0,0,0.8727,1.5708]]"#), 10.);
        assert!(near(got, [0., 0.766, 0.643], 0.01), "{got:?}");
    }

    /// The horn's own row (224.json), by the ages of the four real pictures.
    #[test]
    fn megahorns_horn_points_up_then_at_the_foe() {
        let horn = part("along", r#","tilt_over":[[24,0,0.8727,1.5708],[33,0,0.733,1.3265],[43,0,0.4363,0.7854],[52,0,0,0]],"path":[[24,0,60.9,40],[50,0,0,-10],[70,0,0,-20.1]]"#);
        for (age, want) in [(10., [0., 0.766, 0.643]), (33., [0.162, 0.649, 0.743]), (43., [0.299, 0.299, 0.906]), (60., [0., 0., 1.])] {
            let got = way(&horn, age);
            assert!(near(got, want, 0.01), "age {age}: {got:?}, not {want:?}");
        }
    }

    /// A child stands where its parent's turned emitter says: the flash and the ring at the horn's tip.
    #[test]
    fn a_child_stands_on_its_parents_turned_axes() {
        let made = Made::parse(
            r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":200,"steps":[{"at":0,"to":100,"do":"particle","handle":1,"file":"f"},
              {"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":0,"pos":[0,0,0]}]},
              "files":{"f":[{"count":1,"every":100,"duration":1,"life":100,"size":[1,1,1],"follows":true,"tilt_over":[[0,0,0.8727,1.5708]]},
                {"count":1,"every":100,"duration":1,"life":50,"size":[1,1,1],"born_of":{"emitter":0,"at":0.1,"inherit":[]},"path":[[0,0,0,35]]}]}}"#,
        )
        .expect("the made-up move reads");
        let sprites = made.sprites(20., nought);
        let of = |n: usize| sprites.iter().find(|s| s.emitter == n).expect("both are drawn").pos;
        let got: [f32; 3] = std::array::from_fn(|i| of(1)[i] - of(0)[i]);
        assert!(near(got, [0., 0.268, 0.225], 0.005), "{got:?}");
    }
}

#[cfg(test)]
mod born_between_two_sizes_tests {
    use super::*;

    /// BUG-5e1a7bea: RAPID SPIN's ribbons were all one size; Diamond's file says each between two curves.
    #[test]
    fn a_particle_born_between_two_size_curves_keeps_its_own_size() {
        let text = |low: &str| format!(r#"{{"format":1,"move":{{"rate":30,"end":60,"steps":[{{"at":0,"to":30,"do":"particle","handle":1,"file":"w"}}]}},
            "files":{{"w":[{{"count":8,"life":50,"size":[100,100,100],"size_birth":[[0,1],[1,1]]{low},"shape":"point","draw":"flat","blend":"add"}}]}}}}"#);
        let sizes = |low: &str, frame: f32| Made::parse(&text(low)).expect("the made-up move reads").sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. }).into_iter().map(|s| s.size[0]).collect::<Vec<_>>();
        let whole = sizes("", 4.)[0];
        let between = sizes(r#","size_birth_low":[[0,0.6],[1,0.6]]"#, 4.);
        assert!(between.iter().all(|s| *s >= 0.6 * whole - 1e-4 && *s <= whole + 1e-4), "{between:?}");
        assert!(between.iter().any(|s| (s - between[0]).abs() > 0.01 * whole), "each its own: {between:?}");
        assert_eq!(between, sizes(r#","size_birth_low":[[0,0.6],[1,0.6]]"#, 20.), "and keeps it");
    }

    /// BUG-5e1a7bb5: a set that leaves its particles fires oftener by its speed (0.1125 m a frame in its own size for each
    /// time, 1 to 10): the SEAGALLOP's ten times stays, the S.S. ANNE's is once; a row may say its own.
    #[test]
    fn a_set_left_behind_fires_oftener_by_its_speed() {
        let of = |going: f32, more: &str| {
            let made = Made::parse(&format!(r#"{{"format":1,"move":{{"rate":60,"end":1000,"steps":[{{"at":0,"to":900,"do":"particle","handle":1,"file":"f"}}]}},"files":{{"f":[{{"count":1,"every":30,"duration":900,"life":600,"size":[10,10,10]{more}}}]}}}}"#)).expect("reads");
            made.sprites_stood(299., &Stood::default().left([going, 0., 0.]), |_, _| Anchor { pos: [0.; 3], yaw: 0. }).len()
        };
        assert_eq!((of(1.125, ""), of(0.041, ""), of(0.041, r#","left_often":10"#)), (100, 10, 100));
    }

}

#[cfg(test)]
#[path = "made_move_weather_test.rs"]
mod weather_test;
