//! 0.11.0 "a look for every move", step L4's game half (ML-7, ML-12, ML-13, ML-15): FireRed's own SCREEN TASKS, each as our own
//! 3D thing, by rule for every move. data/move-screen-tasks.json (tools/move_tasks.py) lists, per move and per turn (and for the
//! status conditions' own rows), the tasks of FireRed's animation script with their frames (60 a second from the start of the
//! turn's animation) and their arguments as FireRed's C code reads them. Each turn is read ONCE into a prepared form (typed tasks,
//! the leave and return events, the slides, the backdrop commands and the whole turn's tints as per-frame series); `evaluate` then
//! asks it what shows at a frame without reading or allocating anything:
//!   * the MODEL moves (never the screen): a shake (mon_shake), a body movement (body_move), a battler's own move (battler_move),
//!     and a battler that really leaves and returns (battler_hide and battler_show): a `Pose` per side, exactly `Pose::REST`
//!     again once the tasks are over;
//!   * a tint of the view: a colour_wash on the background tints the backdrop behind the battlers and never the Pokemon (FireRed's
//!     background palette), screen_flash, invert and screen_overlay tint the whole view; and a tint of ONE model (a colour_wash whose
//!     target is a battler), all under the photosensitivity bound below;
//!   * the stage's ground (ground_shake) and the camera (screen_shake, only where FireRed shakes the whole screen), in the stage's
//!     own measure (`Ctx::ground_px`, `Ctx::view_px`);
//!   * a type-coloured backdrop behind the two models (background, bg_slide).
//! alpha_blend is FireRed's blend of its effect-sprite layer: the kit's parts carry their own alpha, so it is NOT ours (counted).
//! THE BOUND (a ruling, photosensitivity, no option turns it off): any tint of the view or of a model changes direction (brighter
//! to darker or back) at most three times in any one second. A strobe (FireRed's invert flips fifteen times a second), a flash or
//! a wash cycle is played as ONE swell over its own length (ease in, hold, ease out), tasks that chain are merged into one swell
//! before the bound is applied (bursts closer than MERGE_GAP frames are one), and no swell is shorter than MIN_SWELL frames:
//! so two legal washes cannot add up to a strobe. A pixel of FireRed's 64-pixel Pokemon picture is a 64th of the model's height.
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

const FILE: &str = include_str!(concat!(env!("FR3D_DATA_DIR"), "/move-screen-tasks.json"));
pub const FRAMES_PER_SEC: f32 = 60.0;
/// A task whose data states no length plays this many frames.
const DEFAULT_FRAMES: f32 = 30.0;
/// How long a backdrop takes to fade in and out (the background fade of FireRed's `fadetobg`, 16 steps and one more).
const BACKDROP_FADE: f32 = 17.0;
/// How long a battler takes to leave or return.
const LEAVE_FRAMES: f32 = 10.0;
/// The brightest a backdrop veil's colour channel is (the veil is drawn at 55 percent of it).
pub const VEIL_BRIGHTEST: f32 = 0.8;
/// The most a tint covers the view (a colour wash is a veil, never a wall).
const TINT_MAX: f32 = 0.55;
/// A swell lasts at least this many frames, and bursts of tint closer than this many frames are one burst (so the bound of three
/// direction changes in a second holds: at most two swells can touch any one second).
pub const MIN_SWELL: usize = 20;
pub const MERGE_GAP: usize = 30;
/// The longest ease in or out of a swell, in frames (a quarter of a second at 60 a second: FireRed's blends ease in over 15 to 20).
const EASE_MAX: f32 = 16.;

/// What one Pokemon looks like at a frame, in the stage's own directions: `offset` metres (x across the stage, y up, z along
/// the line between the two), `scale` multiplies its own size, `roll` and `yaw` turn it (radians), `visible` is 0 (gone) to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub offset: [f32; 3],
    pub scale: [f32; 3],
    pub roll: f32,
    pub yaw: f32,
    pub visible: f32,
}
impl Pose {
    pub const REST: Pose = Pose { offset: [0.; 3], scale: [1.; 3], roll: 0., yaw: 0., visible: 1. };
    /// A Pokemon that has really left (away from the stage: FLY, DIG, DIVE, BOUNCE).
    pub const GONE: Pose = Pose { offset: [0.; 3], scale: [1.; 3], roll: 0., yaw: 0., visible: 0. };
}
impl Default for Pose {
    fn default() -> Self {
        Pose::REST
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrop {
    pub rgb: [f32; 3],
    pub alpha: f32,
    /// How far the backdrop's stripes have slid (stage metres).
    pub slide: f32,
}

/// How many battlers a battle has at most (a double battle: two a side).
pub const SIDES: usize = 4;

/// Everything the tasks show at one frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Out {
    pub pose: [Pose; SIDES],
    /// A tint of the view: colour and opacity (0 for none).
    pub tint: [f32; 4],
    /// Whether that tint is FireRed's blend of the background palette alone, which tints the backdrop and not the Pokemon: it is drawn
    /// behind the battlers. Otherwise (a flash, an invert, an overlay: the whole screen) it is drawn over the whole view.
    pub tint_on_backdrop: bool,
    /// A second veil behind the battlers, under a tint of the whole view (a made move's).
    pub under: [f32; 4],
    /// That tint is strongest at the top of the view and gone at the arena's walls (a made move's).
    pub tint_falls: bool,
    /// A colour wash on a battler tints THAT model: colour and weight per side (0 for none).
    pub battler_tint: [[f32; 4]; SIDES],
    /// How much of each of its own colours a Pokemon gives up to a made move's colour (0 none): the colour it is multiplied by.
    pub battler_shade: [[f32; 3]; SIDES],
    /// The camera's own shake, metres.
    pub camera: [f32; 3],
    /// The stage ground's shake, metres.
    pub ground: [f32; 3],
    pub backdrop: Option<Backdrop>,
    /// Which battlers' health boxes are not seen.
    pub boxes_hidden: [bool; SIDES],
}
impl Out {
    pub const REST: Out = Out { pose: [Pose::REST; SIDES], tint: [0.; 4], tint_on_backdrop: false, under: [0.; 4], tint_falls: false, battler_tint: [[0.; 4]; SIDES], battler_shade: [[0.; 3]; SIDES], camera: [0.; 3], ground: [0.; 3], backdrop: None, boxes_hidden: [false; SIDES] };
}

/// Who plays and where: the two sides' heights (metres), the unit direction from each side's Pokemon to the other, and the stage's
/// measures: the metres one pixel of FireRed's screen is on the stage's ground (`ground_px`) and at the camera's distance (`view_px`).
#[derive(Clone, Copy, Debug)]
pub struct Ctx {
    pub attacker: usize,
    pub target: usize,
    pub heights: [f32; SIDES],
    pub toward: [[f32; 3]; SIDES],
    pub ground_px: f32,
    pub view_px: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    MonShake,
    GroundShake,
    ScreenShake,
    ColourWash,
    AlphaBlend,
    Invert,
    ScreenFlash,
    Background,
    BgSlide,
    BattlerHide,
    BattlerShow,
    BattlerMove,
    BodyMove,
    ScreenOverlay,
    /// A kind this player does not know: a test fails on it (it is never silently dropped).
    Unknown,
}
impl Kind {
    fn of(s: &str) -> Kind {
        match s {
            "mon_shake" => Kind::MonShake,
            "ground_shake" => Kind::GroundShake,
            "screen_shake" => Kind::ScreenShake,
            "colour_wash" => Kind::ColourWash,
            "alpha_blend" => Kind::AlphaBlend,
            "invert" => Kind::Invert,
            "screen_flash" => Kind::ScreenFlash,
            "background" => Kind::Background,
            "bg_slide" => Kind::BgSlide,
            "battler_hide" => Kind::BattlerHide,
            "battler_show" => Kind::BattlerShow,
            "battler_move" => Kind::BattlerMove,
            "body_move" => Kind::BodyMove,
            "screen_overlay" => Kind::ScreenOverlay,
            _ => Kind::Unknown,
        }
    }
}
/// The body movements this player APPROXIMATES on purpose, each with the reason: they play the one bounded squash and stretch of the
/// model (the fallback of `body_move`), not FireRed's own picture. A `how` in no list fails the test; one put here says why.
pub const APPROXIMATED_ON_PURPOSE: &[(&str, &str)] = &[
    ("punch_with_trace", "FireRed leaves a coloured after-image trail of the attacker's sprite as it punches: a sprite-copy trace that has no model equivalent; the punch's lunge is the look's own body row, and the model squashes and stretches in step"),
    ("memento_shadow_scanlines", "FireRed draws the Pokemon as a dark silhouette cut into scanlines: a per-line sprite effect; the model squashes and stretches for its length (the darkening is the colour wash the same script carries)"),
    ("elevation_bend", "FireRed bends the sprite's rows to lift it off the ground and put it back (RAPID SPIN): a per-row deform; the model squashes and stretches for its length"),
];
/// The kinds this player draws nothing for ON PURPOSE, each with the reason (the test lets nothing else go undrawn).
pub const SKIPPED_ON_PURPOSE: [(&str, &str); 1] =
    [("alpha_blend", "FireRed's blend of its effect-sprite layer over the backdrop: the kit's parts carry their own alpha (counted as not ours)")];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Who {
    Attacker,
    Target,
    Both,
    Other,
}
impl Who {
    fn of(s: &str) -> Who {
        match s {
            "attacker" => Who::Attacker,
            "target" => Who::Target,
            "all_battlers" | "all_but_attacker" => Who::Both,
            _ => Who::Other,
        }
    }
    fn applies(self, ctx: &Ctx, side: usize) -> bool {
        match self {
            Who::Attacker => ctx.attacker == side,
            Who::Target => ctx.target == side,
            Who::Both => true,
            Who::Other => false,
        }
    }
}

struct Task {
    frame: f32,
    frames: f32,
    kind: Kind,
    kind_name: String,
    who: Who,
    how: String,
    mode: String,
    axis: String,
    action: String,
    bg: String,
    task: String,
    what: String,
    exact: bool,
    a: Args,
    rgb: Option<[f32; 3]>,
    first: Option<([f32; 3], f32)>,
    second: Option<([f32; 3], f32)>,
    palettes: Vec<String>,
}
/// The numbers of a task's arguments (the data's `args` and its own fields), read once.
#[derive(Default)]
struct Args {
    x: Option<f32>,
    y: Option<f32>,
    delay: Option<f32>,
    count: Option<f32>,
    amount: Option<f32>,
    width: Option<f32>,
    height: Option<f32>,
    loops: Option<f32>,
    duration: Option<f32>,
    pause: Option<f32>,
    frames_each_way: Option<f32>,
    pixels_per_frame: Option<f32>,
    x_scale_delta: Option<f32>,
    y_scale_delta: Option<f32>,
    angle_per_step: Option<f32>,
    steps: Option<f32>,
    amplitude: Option<f32>,
    rocks: Option<f32>,
    hops: Option<f32>,
    squishes: Option<f32>,
    start: Option<f32>,
    end: Option<f32>,
    blends: Option<f32>,
    weight: Option<f32>,
    x_per_frame_256ths: Option<f32>,
}

struct Turn {
    turn: Option<u32>,
    length: f32,
    /// The frame by which every blend of the view is back to none: the last of the tint's swells and the backdrop's fade back out
    /// (FireRed's script waits for its restore: a look never ends with the screen still washed).
    tail: f32,
    tasks: Vec<Task>,
    /// Indices of the hide and show tasks, by frame.
    leave: Vec<usize>,
    /// Indices of the slides, by frame.
    slides: Vec<usize>,
    /// Indices of the backdrop commands, by frame.
    backdrops: Vec<usize>,
    /// The turn's tints, per frame at 60 a second, already under the bound: the view's, the attacker's model's, the target's.
    tint: [Vec<[f32; 4]>; 3],
    /// Per frame, whether the view's tint is on the backdrop alone (`backdrop_only`).
    on_backdrop: Vec<bool>,
}

fn num(v: &Value, key: &str) -> Option<f32> {
    v.get(key).and_then(Value::as_f64).map(|x| x as f32)
}
fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}
fn rgb_of(v: &Value) -> Option<[f32; 3]> {
    v.get("rgb").and_then(Value::as_array).map(|a| [0, 1, 2].map(|i| a.get(i).and_then(Value::as_f64).unwrap_or(0.) as f32 / 255.))
}

fn read_task(x: &Value) -> Task {
    let arg = |k: &str| x.get("args").and_then(|a| a.get(k)).and_then(Value::as_f64).map(|v| v as f32);
    let pick = |k: &str| num(x, k).or_else(|| arg(k));
    let kind_name = text(x, "kind");
    let frames = num(x, "frames").filter(|f| *f > 0.).unwrap_or(DEFAULT_FRAMES);
    Task {
        frame: num(x, "frame").unwrap_or(0.),
        frames,
        kind: Kind::of(&kind_name),
        kind_name,
        who: Who::of(&text(x, "who")),
        how: text(x, "how"),
        mode: text(x, "mode"),
        axis: text(x, "axis"),
        action: text(x, "action"),
        bg: text(x, "bg"),
        task: text(x, "task"),
        what: text(x, "what"),
        exact: x.get("exact").and_then(Value::as_bool) != Some(false),
        a: Args {
            x: pick("x"),
            y: pick("y"),
            delay: pick("delay"),
            count: pick("count"),
            amount: pick("amount"),
            width: pick("width"),
            height: pick("height"),
            loops: pick("loops"),
            duration: pick("duration"),
            pause: pick("pause"),
            frames_each_way: pick("frames_each_way"),
            pixels_per_frame: pick("pixels_per_frame"),
            x_scale_delta: pick("x_scale_delta"),
            y_scale_delta: pick("y_scale_delta"),
            angle_per_step: pick("angle_per_step"),
            steps: pick("steps"),
            amplitude: pick("amplitude"),
            rocks: pick("rocks"),
            hops: pick("hops"),
            squishes: pick("squishes"),
            start: pick("start"),
            end: pick("end"),
            blends: pick("blends"),
            weight: pick("weight"),
            x_per_frame_256ths: pick("x_per_frame_256ths"),
        },
        rgb: rgb_of(x),
        first: x.get("first").map(|f| (rgb_of(f).unwrap_or([1.; 3]), num(f, "weight").unwrap_or(8.))),
        second: x.get("second").map(|f| (rgb_of(f).unwrap_or([1.; 3]), num(f, "weight").unwrap_or(8.))),
        palettes: x.get("palettes").and_then(Value::as_array).map(|a| a.iter().filter_map(|p| p.as_str().map(str::to_string)).collect()).unwrap_or_default(),
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// A tint's raw value (colour, opacity) of one task at `df` frames in, and who it is on: (view, attacker's model, target's model).
fn raw_tint(t: &Task, df: f32) -> Option<([f32; 3], f32, [bool; 3])> {
    if df < 0. || df > t.frames {
        return None;
    }
    let u = (df / t.frames).clamp(0., 1.);
    match t.kind {
        Kind::ColourWash => {
            let (colour, weight) = if let (Some((ca, wa)), Some((cb, wb))) = (t.first, t.second) {
                let (c, w) = if u < 0.5 { (ca, wa) } else { (cb, wb) };
                (c, w / 16. * (std::f32::consts::PI * (u * 2.).fract()).sin())
            } else if let (Some(s), Some(e)) = (t.a.start, t.a.end) {
                let blends = t.a.blends.unwrap_or(1.).max(1.);
                let cyc = (u * blends).fract();
                let wave = if blends > 1. || t.task.contains("Cycle") { (std::f32::consts::PI * cyc).sin() } else { u };
                (t.rgb.unwrap_or([1.; 3]), (s + (e - s) * wave) / 16.)
            } else {
                (t.rgb.unwrap_or([1.; 3]), t.a.weight.unwrap_or(8.) / 16. * (std::f32::consts::PI * u).sin())
            };
            Some((colour, weight.clamp(0., 1.), wash_targets(t)))
        }
        Kind::ScreenFlash => {
            let white = !t.mode.contains("fade") || t.a.end.unwrap_or(16.) >= t.a.start.unwrap_or(0.);
            let a = if t.mode == "hardware_fade" {
                let (s, e) = (t.a.start.unwrap_or(0.), t.a.end.unwrap_or(16.));
                (s + (e - s) * smooth(u)) / 16.
            } else {
                (std::f32::consts::PI * u).sin()
            };
            let c = if white { 1. } else { 0. };
            Some(([c; 3], a.clamp(0., 1.) * 0.85 / TINT_MAX, [true, false, false]))
        }
        // FireRed's invert flips the picture's colours every few frames: here one flash over the task's own length.
        Kind::Invert => Some(([1.; 3], 0.5 / TINT_MAX, [true, false, false])),
        Kind::ScreenOverlay => {
            let dark = t.what.contains("darkens") || t.what.contains("black");
            if t.what.contains("taken away") {
                return None;
            }
            let (c, a) = if dark { ([0.; 3], 0.4) } else { ([1.; 3], 0.16) };
            Some((c, a * (std::f32::consts::PI * u).sin() / TINT_MAX, [true, false, false]))
        }
        _ => None,
    }
}

/// Which of (view, attacker's model, target's model) a colour wash is on: by the palettes the data names, or by the exclude mode
/// ("all but the attacker", "everything" ...) of the tasks that blend all but some. A wash on a battler tints THAT model; only a wash
/// on the background or the whole screen tints the view.
fn wash_targets(t: &Task) -> [bool; 3] {
    let mut r = [false; 3];
    if !t.palettes.is_empty() {
        for n in &t.palettes {
            match n.as_str() {
                "attacker" => r[1] = true,
                "target" => r[2] = true,
                "background" | "anim_bg_1" | "anim_bg_2" => r[0] = true,
                _ => {}
            }
        }
        return r;
    }
    if t.mode.starts_with("all but") || t.mode == "everything" {
        r = [!t.mode.contains("the background"), true, true];
        if t.mode.contains("the attacker") && !t.mode.contains("attacker's partner") {
            r[1] = false;
        }
        if t.mode.contains("the target") && !t.mode.contains("target's partner") {
            r[2] = false;
        }
        return r;
    }
    [true, false, false]
}

/// The bound: one swell for each burst of raw tint. Bursts closer than MERGE_GAP frames are one (also after a short burst has been
/// stretched to MIN_SWELL), the swell eases in over a third of its length, holds the burst's strongest opacity and eases out over a
/// third; its colour is the burst's own, averaged by opacity. Nothing but a rise, a hold and a fall: one change of direction.
fn swell(raw: &[([f32; 3], f32)]) -> Vec<[f32; 4]> {
    let n = raw.len();
    let mut out = vec![[0.; 4]; n + MIN_SWELL];
    let mut bursts: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < n {
        if raw[i].1 > 0.002 {
            let s = i;
            while i + 1 < n && raw[i + 1].1 > 0.002 {
                i += 1;
            }
            bursts.push((s, i));
        }
        i += 1;
    }
    // Merge, stretch, merge again until nothing changes.
    loop {
        let mut changed = false;
        let mut merged: Vec<(usize, usize)> = Vec::new();
        for (s, e) in bursts.drain(..) {
            let e = e.max(s + MIN_SWELL - 1);
            if let Some(last) = merged.last_mut() {
                if s < last.1 + 1 + MERGE_GAP {
                    last.1 = last.1.max(e);
                    changed = true;
                    continue;
                }
            }
            merged.push((s, e));
        }
        bursts = merged;
        if !changed {
            break;
        }
    }
    for (s, e) in bursts {
        let (mut peak, mut sum, mut w) = (0f32, [0f32; 3], 0f32);
        for f in s..=e.min(n - 1) {
            let (c, a) = raw[f];
            peak = peak.max(a);
            for k in 0..3 {
                sum[k] += c[k] * a;
            }
            w += a;
        }
        let colour = if w > 0. { [sum[0] / w, sum[1] / w, sum[2] / w] } else { [1.; 3] };
        let len = (e - s + 1) as f32;
        // The ease is a third of a short swell, and no more than EASE_MAX frames of a long one (a held blend fades in and out at
        // about the script's own speed, with its hold between).
        let ease = (len / 3.).min(EASE_MAX);
        for f in s..=e {
            let p = (f - s) as f32 + 0.5;
            let k = smooth(p / ease).min(smooth((len - p) / ease));
            if f < out.len() {
                out[f] = [colour[0], colour[1], colour[2], (peak * TINT_MAX * k).min(TINT_MAX)];
            }
        }
    }
    out
}

fn prepare(t: &Value) -> Turn {
    let tasks: Vec<Task> = t["tasks"].as_array().into_iter().flatten().map(read_task).collect();
    let length = t["length"]["frame"].as_f64().unwrap_or(0.) as f32;
    let by_frame = |keep: &dyn Fn(&Task) -> bool| -> Vec<usize> {
        let mut v: Vec<usize> = (0..tasks.len()).filter(|i| keep(&tasks[*i])).collect();
        v.sort_by(|a, b| tasks[*a].frame.total_cmp(&tasks[*b].frame));
        v
    };
    let leave = by_frame(&|x| matches!(x.kind, Kind::BattlerHide | Kind::BattlerShow));
    let slides = by_frame(&|x| x.kind == Kind::BodyMove && is_slide(&x.how));
    let backdrops = by_frame(&|x| x.kind == Kind::Background);
    let end = tasks.iter().map(|x| x.frame + x.frames).fold(length, f32::max).ceil() as usize + 1;
    let mut raw: [Vec<([f32; 3], f32)>; 3] = [vec![([1.; 3], 0.); end], vec![([1.; 3], 0.); end], vec![([1.; 3], 0.); end]];
    // The frames at which a tint of the whole screen (a flash, an invert, an overlay) is on the view; a colour wash's part of the view
    // is FireRed's background palette, the backdrop.
    let mut whole = vec![false; end];
    for x in &tasks {
        for f in 0..end {
            if let Some((c, a, on)) = raw_tint(x, f as f32 - x.frame) {
                if on[0] && x.kind != Kind::ColourWash && a > 0.002 {
                    whole[f] = true;
                }
                for r in 0..3 {
                    // A blend of the background or the screen shows at FireRed's own weight (not under the bound's share of it): the
                    // bound caps the swell at TINT_MAX, and `swell` reads this as a share of it.
                    let a = if r == 0 && x.kind == Kind::ColourWash { a / TINT_MAX } else { a };
                    if on[r] && a > raw[r][f].1 {
                        raw[r][f] = (c, a);
                    }
                }
            }
        }
    }
    // A blend that fades up and is not faded back until a later task of the script stays on the view in between: FireRed's palette
    // keeps the blend while the move's sprites play (water pulse: blue in at frame 6, rings and shake, blue out at frame 102).
    for (i, x) in tasks.iter().enumerate() {
        if x.kind != Kind::ColourWash || !wash_targets(x)[0] || x.a.blends.unwrap_or(1.) > 1. || x.task.contains("Cycle") {
            continue;
        }
        let (Some(s), Some(e)) = (x.a.start, x.a.end) else { continue };
        if e <= s {
            continue;
        }
        let up_end = x.frame + x.frames;
        let back = tasks.iter().enumerate().filter(|(j, y)| {
            *j != i && y.kind == Kind::ColourWash && y.frame >= up_end && y.palettes == x.palettes && y.a.start.zip(y.a.end).is_some_and(|(s2, e2)| s2 > e2 && (s2 - e).abs() < 0.5)
        }).map(|(_, y)| y.frame).fold(f32::MAX, f32::min);
        if back == f32::MAX {
            continue;
        }
        let colour = x.rgb.unwrap_or([1.; 3]);
        for f in (up_end.ceil() as usize)..(back.floor() as usize).min(end) {
            let a = (e / 16.).clamp(0., 1.) / TINT_MAX;
            if a > raw[0][f].1 {
                raw[0][f] = (colour, a);
            }
        }
    }
    let tint = [swell(&raw[0]), swell(&raw[1]), swell(&raw[2])];
    let on_backdrop = backdrop_only(&tint[0], &whole);
    // Where the blends are over: the last frame a tint shows at all (any weight: the model tints are scaled up, so a faint end still counts), and each backdrop restore with its fade back out.
    let mut tail = tint.iter().flat_map(|s| s.iter().rposition(|v| v[3] > 0.)).map(|i| i as f32 + 1.).fold(0., f32::max);
    for i in &backdrops {
        if tasks[*i].action == "restore" {
            tail = tail.max(tasks[*i].frame + BACKDROP_FADE);
        }
    }
    Turn { turn: t.get("turn").and_then(Value::as_u64).map(|n| n as u32), length, tail, tasks, leave, slides, backdrops, tint, on_backdrop }
}

/// Per frame of the view's swells (BUG-7b2dfc40): whether that swell is FireRed's blend of the background palette alone, which tints
/// the backdrop and not the Pokemon. A swell that holds any frame of a whole-screen tint (`whole`: a flash, an invert, an overlay)
/// covers the whole view for all its length, so the battlers never go in and out of one swell. The frame before each swell carries
/// its answer too (the swell's first frame is read between them).
fn backdrop_only(view: &[[f32; 4]], whole: &[bool]) -> Vec<bool> {
    let mut out = vec![false; view.len()];
    let mut i = 0;
    while i < view.len() {
        if view[i][3] > 0. {
            let s = i;
            while i + 1 < view.len() && view[i + 1][3] > 0. {
                i += 1;
            }
            let backdrop = !(s..=i).any(|f| whole.get(f).copied().unwrap_or(false));
            for v in &mut out[s.saturating_sub(1)..=i] {
                *v = backdrop;
            }
        }
        i += 1;
    }
    out
}

fn table() -> &'static HashMap<String, Vec<Turn>> {
    static T: OnceLock<HashMap<String, Vec<Turn>>> = OnceLock::new();
    T.get_or_init(|| {
        let root: Value = serde_json::from_str(FILE).expect("data/move-screen-tasks.json (made by tools/move_tasks.py)");
        let mut out = HashMap::new();
        // The moves, and the status conditions' own rows (B_ANIM_STATUS_*): the same rows, read the same way, once.
        for (id, row) in root["moves"].as_object().into_iter().flatten().chain(root["status"].as_object().into_iter().flatten()) {
            out.insert(id.clone(), row["turns"].as_array().into_iter().flatten().map(prepare).collect());
        }
        out
    })
}

/// How long a row plays in seconds (a move's first turn, a status condition's own): the data's length, never under a third of a second.
pub fn length_secs(key: &str) -> f32 {
    table().get(key).and_then(|t| t.first()).map_or(0.4, |t| (t.length.max(t.tail) / FRAMES_PER_SEC).max(0.33))
}

/// FireRed's own length in seconds of one turn of a move (the last frame of its script): a look is never cut before it.
pub fn turn_secs(move_id: &str, turn: usize) -> f32 {
    table().get(move_id).and_then(|t| t.get(turn)).map_or(0., |t| t.length.max(t.tail) / FRAMES_PER_SEC)
}

/// The look's second (60 a second) by which every blend of the turn is back to none: the screen's tint, a model's tint and the backdrop's
/// fade out. FireRed's HP bar drains only after the whole animation (the script ends with its blends undone, then healthbarupdate), so the
/// bar waits for this (a frame past the last blended one: the last blended frame's own fade-out is read between it and the next).
pub fn blends_over_secs(move_id: &str, turn: usize) -> f32 {
    static CACHE: OnceLock<std::sync::Mutex<HashMap<(String, usize), f32>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(v) = cache.lock().ok().and_then(|c| c.get(&(move_id.to_string(), turn)).copied()) {
        return v;
    }
    let turns = table().get(move_id);
    let secs = turns.and_then(|ts| ts.get(turn).map(|t| (ts, t))).map_or(0., |(ts, t)| {
        // Read the way the look is drawn: the last frame at which anything of the screen, a model or the backdrop is still blended, and two
        // frames past it (so the fade of that last frame, read up to the next, is over too).
        let ctx = Ctx { attacker: 0, target: 1, heights: [1.; SIDES], toward: [[0., 0., -1.], [0., 0., 1.], [0., 0., -1.], [0., 0., 1.]], ground_px: 0.03, view_px: 0.02 };
        let end = t.length.max(t.tail).ceil() as usize + 60;
        let shown = |f: usize| {
            let o = evaluate_turn(t, &ctx, f as f32, false, ts.len() == 1 || turn >= 1, f32::INFINITY);
            o.tint[3] > 0.002 || o.battler_tint.iter().any(|b| b[3] > 0.002) || o.backdrop.is_some()
        };
        (0..=end).rev().find(|f| shown(*f)).map_or(0., |last| (last + 2) as f32 / FRAMES_PER_SEC)
    });
    if let Ok(mut c) = cache.lock() {
        c.insert((move_id.to_string(), turn), secs);
    }
    secs
}


/// How many turn entries a move's tasks have (1 for most; a two-turn move's 2).
pub fn turn_count(move_id: &str) -> usize {
    table().get(move_id).map_or(0, Vec::len)
}

/// Which of a move's turn entries plays for the engine's turn number (sB_ANIM_TURN): the entry numbered so; otherwise a move with two
/// entries alternates by the lowest bit and any other plays its last (the same rule as move_sounds::turn_index; the two data files
/// are made by one walker, but each is indexed by its own turn numbers).
pub fn turn_index(move_id: &str, turn: u8) -> usize {
    let Some(turns) = table().get(move_id) else { return 0 };
    if let Some(i) = turns.iter().position(|t| t.turn == Some(u32::from(turn))) {
        return i;
    }
    if turns.len() == 2 { usize::from(turn & 1) } else { turns.len().saturating_sub(1) }
}

/// The kinds a turn plays, counted by the data's names (`mon_shake`, `body_move` ...): what a run reports.
pub fn kind_counts(move_id: &str, turn: usize) -> BTreeMap<String, u32> {
    let mut m = BTreeMap::new();
    if let Some(t) = table().get(move_id).and_then(|t| t.get(turn)) {
        for x in &t.tasks {
            *m.entry(x.kind_name.clone()).or_default() += 1;
        }
    }
    m
}

/// How many of the turn's tasks the data marks `exact: false` (the best reading: a task after an estimated wait); they play at their
/// frame all the same.
pub fn inexact_count(move_id: &str, turn: usize) -> u32 {
    table().get(move_id).and_then(|t| t.get(turn)).map_or(0, |t| t.tasks.iter().filter(|x| !x.exact).count() as u32)
}

/// How many of the turn's tasks are kinds that are not ours to draw (`SKIPPED_ON_PURPOSE`).
pub fn not_ours_count(move_id: &str, turn: usize) -> u32 {
    table().get(move_id).and_then(|t| t.get(turn)).map_or(0, |t| t.tasks.iter().filter(|x| SKIPPED_ON_PURPOSE.iter().any(|(k, _)| *k == x.kind_name)).count() as u32)
}

/// Whether the turn's tasks leave the user gone at their end (a charge turn that hides it and shows it never). Worked out once per
/// look, never per frame.
pub fn ends_hidden(move_id: &str, turn: usize, ctx: &Ctx) -> bool {
    let Some(turns) = table().get(move_id) else { return false };
    let Some(t) = turns.get(turn) else { return false };
    let far = t.tasks.iter().map(|x| x.frame + x.frames).fold(t.length, f32::max) + 600.;
    evaluate_turn(t, ctx, far, false, turns.len() == 1 || turn >= 1, f32::INFINITY).pose[ctx.attacker].visible < 0.5
}

/// What the move's turn shows at `frame` of the look's clock (60 a second from the turn's start); `held`: the user is already
/// gone when the turn begins (the release turn of a move whose charge took it away); `limit`: how many frames the look lasts.
pub fn evaluate(move_id: &str, turn: usize, ctx: &Ctx, frame: f32, held: bool, limit: f32) -> Out {
    let turns = table().get(move_id);
    match turns.and_then(|t| t.get(turn)) {
        // A turn that hides its user and never shows it (a one-turn move, or a release turn) shows it again as the turn ends; only a
        // charge turn that has a release after it leaves it gone.
        Some(t) => evaluate_turn(t, ctx, frame, held, turns.is_some_and(|ts| ts.len() == 1 || turn >= 1), limit),
        None => Out::REST,
    }
}

/// 0 before, 1 after, a smooth rise over `dur` frames from `start`.
fn rise(f: f32, start: f32, dur: f32) -> f32 {
    smooth((f - start) / dur.max(1.))
}
/// A bump: 0 outside [start, start + dur], 1 in the middle.
fn bump(f: f32, start: f32, dur: f32) -> f32 {
    let u = (f - start) / dur.max(1.);
    if (0. ..=1.).contains(&u) { (std::f32::consts::PI * u).sin() } else { 0. }
}

fn series_at(s: &[[f32; 4]], f: f32) -> [f32; 4] {
    if f < 0. || s.is_empty() {
        return [0.; 4];
    }
    let i = f.floor() as usize;
    let k = f - f.floor();
    let a = s.get(i).copied().unwrap_or([0.; 4]);
    let b = s.get(i + 1).copied().unwrap_or([0.; 4]);
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k, a[3] + (b[3] - a[3]) * k]
}

/// The two-valued wave of FireRed's shake tasks at `f` frames in: `count` toggles one `delay + 1` frames apart; value 1 or -1 (the
/// mirrored kinds) or 1 and 0 (to the offset and back); nothing once the toggles are done.
fn shake_wave(f: f32, delay: f32, count: f32, mirrored: bool) -> f32 {
    if f < 0. {
        return 0.;
    }
    let period = delay + 1.;
    let n = (f / period).floor();
    if n >= count {
        return 0.;
    }
    let even = (n as i64) % 2 == 0;
    if mirrored { if even { 1. } else { -1. } } else if even { 1. } else { 0. }
}

/// How a hide or a show looks: up (it flew off), down (into the ground or water), spin (a teleport), or a shrink.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Style {
    Up,
    Down,
    Spin,
    Shrink,
}
/// The style of every hide and show the data has; None for a name this player does not know (a test fails on it).
fn style_of(how: &str) -> Option<Style> {
    Some(match how {
        "fly_up" | "bounce_shrink" | "fly_attack_ends" | "bounce_land_ends" => Style::Up,
        "dig_down_disappear" | "dig_up_rises_from_hole" | "dive_ball" => Style::Down,
        "teleport" => Style::Spin,
        "attacker_fades_out" | "attacker_fades_in" | "attacker_fade_in_prepared" | "all_but_attacker" | "attacker_hidden_until_signal"
        | "substitute_fades_out" | "command" => Style::Shrink,
        _ => return None,
    })
}

fn is_slide(how: &str) -> bool {
    matches!(how, "slide_to_offset" | "slide_back_to_place" | "slide_to_offset_and_back")
}
/// The body movements with a rule of their own; every other `how` the data has plays the one squash and stretch (the list below).
#[cfg(test)]
const BODY_HANDLED: &[&str] = &[
    "slide_to_offset", "slide_back_to_place", "slide_to_offset_and_back", "ellipse", "lunge", "dip", "scale_and_restore", "rotate_to_side",
    "rotate_to_side_and_restore", "sway", "teeter_sway", "rock", "flail", "thrash_horizontal", "thrash_vertical", "uproar_wobble",
    "scanline_waver", "wind_up_lunge",
];
#[cfg(test)]
const BODY_HANDLED_MORE: &[&str] = &["helping_hand_lunges", "extreme_speed_impact", "water_spout_launch", "splash_hops", "stretch_up", "meditate_stretch", "stretch_and_disappear"];
/// The body movements FireRed draws as deforms, breaths, grows and squashes of the picture: one bounded squash and stretch of the
/// model for the task's own length (named, so a `how` that is in no list fails the test instead of playing a guess).
pub const BODY_SQUASH: &[&str] = &[
    "acid_armor_wave", "pain_split_deform", "defense_curl_deform", "deep_inhale", "squish_vertical", "squish_horizontal", "slack_off_squish",
    "eruption_squish", "spit_up_deform", "swallow_deform", "stockpile_deform", "torment_squash", "grow_and_shrink", "grow_and_grayscale",
    "scanline_slices", "heat_wave_pushes_targets", "transform_into_target", "reappear_after_extreme_speed", "volt_tackle_reappear",
    
];
#[cfg(test)]
const BATTLER_MOVE_HOWS: &[&str] = &["slide_off_screen", "teleport", "dig_down_bounce", "dig_up_shown_underground", "skull_bash_position", "minimize", "mon_to_substitute", "withdraw"];

fn evaluate_turn(t: &Turn, ctx: &Ctx, f: f32, held: bool, auto_show: bool, limit: f32) -> Out {
    let mut out = Out::REST;
    let px = |side: usize| ctx.heights[side] / 64.;
    // Leaving and returning: the last hide or show of a side at or before `f` decides whether it is there, and how it came or goes.
    let at = |e: &Task| e.frame.min((limit - 2. * LEAVE_FRAMES).max(0.));
    for side in 0..SIDES {
        let mut visible = !(held && side == ctx.attacker);
        let mut style = Style::Shrink;
        let mut since = f32::NEG_INFINITY;
        let mut last_frame = 0f32;
        for i in &t.leave {
            let e = &t.tasks[*i];
            if !e.who.applies(ctx, side) {
                continue;
            }
            last_frame = last_frame.max(e.frame);
            if at(e) <= f {
                visible = e.kind == Kind::BattlerShow;
                style = style_of(&e.how).unwrap_or(Style::Shrink);
                since = at(e);
            }
        }
        let end = limit.min(t.length.max(last_frame + LEAVE_FRAMES)) + if limit.is_finite() { LEAVE_FRAMES } else { 0. };
        if auto_show && !visible && f >= end {
            visible = true;
            style = Style::Shrink;
            since = end;
        }
        let k = rise(f, since, LEAVE_FRAMES);
        let p = &mut out.pose[side];
        let h = ctx.heights[side];
        if since.is_finite() && !visible {
            p.visible = if k >= 1. { 0. } else { 1. };
            match style {
                Style::Up => p.offset[1] += 2.2 * h * k,
                Style::Down => p.offset[1] -= 1.1 * h * k,
                Style::Spin => {
                    p.yaw += std::f32::consts::TAU * (2. * k).fract();
                    p.scale = [1. - k; 3];
                }
                Style::Shrink => p.scale = [(1. - k).max(0.001); 3],
            }
        } else if since.is_finite() {
            p.visible = 1.;
            match style {
                Style::Up => p.offset[1] += 2.2 * h * (1. - k),
                Style::Down => p.offset[1] -= 1.1 * h * (1. - k),
                Style::Spin => {
                    p.yaw += std::f32::consts::TAU * (2. * (1. - k)).fract();
                    p.scale = [k.max(0.001); 3];
                }
                Style::Shrink => p.scale = [k.max(0.001); 3],
            }
        } else if !visible {
            p.visible = 0.;
        }
    }
    // The body's slides (to an offset, back to place, to it and back) are a state that runs from one to the next; after the turn's
    // own length whatever is left of it returns to place, so the end is always rest.
    for side in 0..SIDES {
        let mut cur = [0f32; 2];
        for i in &t.slides {
            let s = &t.tasks[*i];
            if !s.who.applies(ctx, side) {
                continue;
            }
            if f < s.frame {
                break;
            }
            let dur = s.a.duration.unwrap_or(10.).max(1.);
            let to = if s.how == "slide_back_to_place" { [0., 0.] } else { [s.a.x.unwrap_or(0.), s.a.y.unwrap_or(0.)] };
            let lerp = |a: [f32; 2], b: [f32; 2], k: f32| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k];
            let u = (f - s.frame) / dur;
            if s.how == "slide_to_offset_and_back" {
                let pause = s.a.pause.unwrap_or(0.);
                let since = f - s.frame;
                let k = if since < dur { smooth(u) } else if since < dur + pause { 1. } else { 1. - smooth((since - dur - pause) / dur) };
                cur = lerp(cur, to, k);
                if since < 2. * dur + pause {
                    break;
                }
            } else {
                let k = smooth(u);
                if u < 1. {
                    cur = lerp(cur, to, k);
                    break;
                }
                cur = to;
            }
        }
        if f > t.length {
            let k = smooth((f - t.length) / 10.);
            cur = [cur[0] * (1. - k), cur[1] * (1. - k)];
        }
        set_slide(&mut out.pose[side], cur, ctx, side, px(side));
    }
    for x in &t.tasks {
        let df = f - x.frame;
        if df < 0. {
            continue;
        }
        match x.kind {
            Kind::MonShake => {
                let (delay, count) = (x.a.delay.unwrap_or(1.), x.a.count.unwrap_or(4.));
                let (mut ax, ay) = (x.a.x.unwrap_or(0.), x.a.y.unwrap_or(0.));
                if ax == 0. && ay == 0. {
                    ax = 3.;
                }
                if x.mode == "horizontal" {
                    ax = (ax / 2.).ceil();
                }
                let w = shake_wave(df, delay, count, matches!(x.mode.as_str(), "mirrored" | "in_place" | "horizontal" | "pattern" | "by_move_power" | "by_damage" | "sink"));
                for side in 0..SIDES {
                    if !x.who.applies(ctx, side) {
                        continue;
                    }
                    let p = &mut out.pose[side];
                    p.offset[0] += w * ax * px(side);
                    p.offset[1] += w * -ay * px(side);
                    if x.mode == "sink" {
                        let k = (df / x.frames).clamp(0., 1.);
                        p.offset[1] -= k * (1. - k) * 4. * ctx.heights[side] * 0.05;
                    }
                }
            }
            Kind::GroundShake | Kind::ScreenShake => {
                let delay = x.a.delay.unwrap_or(1.);
                let count = x.a.count.unwrap_or((x.frames / (delay + 1.)).max(1.));
                let amp = x.a.x.or(x.a.amount).unwrap_or(3.).abs().max(1.);
                let w = shake_wave(df, delay, count, true);
                if x.kind == Kind::GroundShake {
                    // The ground, by the stage's own measure (the models standing on it shake by the mon_shake FireRed puts on all
                    // battlers beside it).
                    out.ground[0] += w * amp * ctx.ground_px;
                } else if x.axis.contains('y') {
                    out.camera[1] += w * amp * ctx.view_px;
                } else {
                    out.camera[0] += w * amp * ctx.view_px;
                }
            }
            Kind::BodyMove if !is_slide(&x.how) => {
                for side in 0..SIDES {
                    if x.who.applies(ctx, side) {
                        body(&mut out.pose[side], x, df, ctx, side, px(side));
                    }
                }
            }
            Kind::BattlerMove => {
                for side in 0..SIDES {
                    if !x.who.applies(ctx, side) {
                        continue;
                    }
                    let p = &mut out.pose[side];
                    let h = ctx.heights[side];
                    match x.how.as_str() {
                        "teleport" => {
                            let k = bump(df, 0., 24.);
                            p.yaw += std::f32::consts::TAU * (2. * rise(df, 0., 24.)).fract();
                            p.scale = [1. - 0.8 * k; 3];
                        }
                        "minimize" => {
                            let k = rise(df, 0., 12.) * (1. - rise(df, 40., 12.));
                            p.scale = [1. - 0.55 * k; 3];
                        }
                        "withdraw" | "mon_to_substitute" => {
                            let k = bump(df, 0., 24.);
                            p.scale = [1. - 0.3 * k; 3];
                        }
                        "slide_off_screen" => p.offset[0] += bump(df, 0., 40.) * 3. * h,
                        "skull_bash_position" => {
                            let k = rise(df, 0., 10.) * (1. - rise(df, 30., 10.));
                            p.roll += 0.5 * k;
                            p.offset[1] -= 0.1 * h * k;
                        }
                        "dig_down_bounce" => p.offset[1] += 0.25 * h * bump(df, 0., 16.),
                        // The digger is under the ground: the leave and return events of its own tasks say when it is shown.
                        "dig_up_shown_underground" => {}
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    // The tints, already under the bound (one swell for each burst), by role: the view (the backdrop alone, or the whole screen), the
    // attacker's model, the target's.
    out.tint = series_at(&t.tint[0], f);
    out.tint_on_backdrop = f >= 0. && t.on_backdrop.get(f.floor() as usize).copied().unwrap_or(false);
    for side in 0..SIDES {
        let (a, b) = (if ctx.attacker == side { series_at(&t.tint[1], f) } else { [0.; 4] }, if ctx.target == side { series_at(&t.tint[2], f) } else { [0.; 4] });
        out.battler_tint[side] = if a[3] >= b[3] { a } else { b };
        out.battler_tint[side][3] *= 0.65 / TINT_MAX;
    }
    // The backdrop: a type-coloured veil that fades in at a background command and out at the restore.
    let mut cur: Option<([f32; 3], f32)> = None;
    let mut off_at: Option<f32> = None;
    let end = t.length.max(t.tasks.iter().map(|x| x.frame).fold(0., f32::max));
    for i in &t.backdrops {
        let b = &t.tasks[*i];
        if b.frame > f {
            break;
        }
        match b.action.as_str() {
            "restore" => off_at = cur.map(|_| b.frame),
            _ => {
                cur = Some((backdrop_colour(if b.bg.is_empty() { &b.task } else { &b.bg }), b.frame));
                off_at = None;
            }
        }
    }
    if let Some((rgb, began)) = cur {
        let on = rise(f, began, BACKDROP_FADE);
        // With no restore of its own the backdrop fades out so as to be gone as the turn ends (not begin to go then).
        let off = rise(f, off_at.unwrap_or((end - BACKDROP_FADE).max(began)), BACKDROP_FADE);
        let alpha = on * (1. - off) * 0.6;
        // A veil is never a wall of light: a pale background's colour is held to a mid tone (it was a milky white over the set).
        let rgb = rgb.map(|c| c.min(VEIL_BRIGHTEST));
        if alpha > 0.002 {
            let mut slide = 0.;
            for s in t.tasks.iter().filter(|x| x.kind == Kind::BgSlide && x.frame <= f) {
                let speed = s.a.x_per_frame_256ths.unwrap_or(0.) / 256. / 64. * ctx.ground_px * 64. * 6.;
                slide += speed * (f - s.frame);
            }
            out.backdrop = Some(Backdrop { rgb, alpha, slide });
        }
    }
    out
}

fn set_slide(p: &mut Pose, at: [f32; 2], ctx: &Ctx, side: usize, px: f32) {
    // x: toward the other Pokemon (FireRed mirrors it for the foe, so it is always toward the target); y: FireRed's down is ours up.
    let d = ctx.toward[side];
    for i in 0..3 {
        p.offset[i] += d[i] * at[0] * px;
    }
    p.offset[1] += -at[1] * px;
}

/// A body movement that is not a slide: one rule per family, never a name tied to a move. Every one ends at rest: each is a bump
/// or a wave that is zero outside its own frames.
fn body(p: &mut Pose, x: &Task, df: f32, ctx: &Ctx, side: usize, px: f32) {
    let frames = x.frames;
    if df > frames + 1. {
        return;
    }
    let u = (df / frames).clamp(0., 1.);
    let sin = (std::f32::consts::PI * u).sin();
    let d = ctx.toward[side];
    match x.how.as_str() {
        "ellipse" => {
            let (w, h, loops) = (x.a.width.unwrap_or(12.), x.a.height.unwrap_or(4.), x.a.loops.unwrap_or(1.).max(1.));
            let th = std::f32::consts::TAU * u * loops;
            p.offset[0] += th.sin() * w * px;
            p.offset[1] += (1. - th.cos()) * h * px;
        }
        "lunge" | "dip" => {
            let reach = x.a.frames_each_way.unwrap_or(6.) * x.a.pixels_per_frame.unwrap_or(3.);
            if x.how == "lunge" {
                for i in 0..3 {
                    p.offset[i] += d[i] * reach * px * sin;
                }
            } else {
                p.offset[1] -= reach * px * sin;
            }
        }
        "scale_and_restore" => {
            let dx = x.a.x_scale_delta.unwrap_or(8.) * x.a.duration.unwrap_or(5.) / 256.;
            let dy = x.a.y_scale_delta.unwrap_or(-4.) * x.a.duration.unwrap_or(5.) / 256.;
            p.scale[0] *= 1. + dx.clamp(-0.5, 0.5) * sin;
            p.scale[1] *= 1. + dy.clamp(-0.5, 0.5) * sin;
        }
        "rotate_to_side" | "rotate_to_side_and_restore" => {
            let a = (x.a.angle_per_step.unwrap_or(8.) * x.a.steps.unwrap_or(5.).abs() / 256. * std::f32::consts::TAU).clamp(-0.8, 0.8);
            p.roll += a * sin;
        }
        "sway" | "teeter_sway" | "rock" | "flail" | "thrash_horizontal" | "thrash_vertical" | "uproar_wobble" | "scanline_waver" => {
            let amp = x.a.amplitude.unwrap_or(10.);
            let count = x.a.count.or(x.a.rocks).unwrap_or(3.).max(1.);
            let wave = (std::f32::consts::TAU * count * u).sin() * (1. - u * 0.2);
            p.offset[0] += wave * amp.min(24.) * px * 0.6;
            p.roll += wave * 0.12;
        }
        "wind_up_lunge" | "helping_hand_lunges" | "extreme_speed_impact" | "water_spout_launch" => {
            // Back a little, then fast forward, then home.
            let back = -(24. * px) * smooth(u * 3.).min(1.) * (1. - smooth((u - 0.45) * 5.));
            let fwd = (24. * px) * bump(u, 0.45, 0.45);
            for i in 0..3 {
                p.offset[i] += d[i] * (back + fwd);
            }
        }
        "splash_hops" => {
            let hops = x.a.hops.unwrap_or(4.).max(1.);
            p.offset[1] += (std::f32::consts::PI * u * hops).sin().abs() * 10. * px;
        }
        "stretch_up" | "meditate_stretch" | "stretch_and_disappear" => {
            p.scale[1] *= 1. + 0.22 * sin;
            p.scale[0] *= 1. - 0.08 * sin;
        }
        // The squashes, breaths, grows and deforms of FireRed's own tasks (BODY_SQUASH): one squash and stretch of the model.
        _ => {
            let n = x.a.squishes.unwrap_or(1.).max(1.);
            let w = (std::f32::consts::PI * u * n).sin().abs() * if n > 1. { 1. - u * 0.3 } else { 1. };
            p.scale[1] *= 1. - 0.14 * w;
            p.scale[0] *= 1. + 0.08 * w;
            p.scale[2] *= 1. + 0.08 * w;
        }
    }
}

/// The backdrop's colour by FireRed's name for it (BG_PSYCHIC, BG_GHOST ...) or the task that loads one.
fn backdrop_colour(name: &str) -> [f32; 3] {
    let n = name.to_ascii_uppercase();
    let has = |w: &str| n.contains(w);
    if has("PSYCHIC") {
        [0.55, 0.25, 0.8]
    } else if has("GHOST") || has("CURSE") || has("NIGHTMARE") {
        [0.22, 0.1, 0.32]
    } else if has("DARK") || has("MEMENTO") {
        [0.05, 0.03, 0.09]
    } else if has("SKY") || has("IN_AIR") {
        [0.45, 0.72, 1.]
    } else if has("AURORA") || has("ICE") {
        [0.3, 0.9, 0.75]
    } else if has("FISSURE") || has("SEISMIC") || has("DRILL") {
        [0.45, 0.3, 0.2]
    } else if has("COSMIC") {
        [0.1, 0.1, 0.38]
    } else if has("SOLAR") || has("THUNDER") {
        [1., 0.9, 0.5]
    } else if has("SAND") {
        [0.72, 0.6, 0.35]
    } else if has("HEART") {
        [1., 0.55, 0.7]
    } else if has("IMPACT") {
        // FireRed's impact background (impact.png) is fire: reds, oranges and yellows on dark, not the pale blue of the speed lines.
        [1., 0.55, 0.15]
    } else if has("GUILLOTINE") {
        // Brown with yellow streaks (guillotine.png).
        [0.5, 0.4, 0.3]
    } else if has("HIGHSPEED") {
        [0.85, 0.9, 1.]
    } else if has("BUG") {
        [0.55, 0.8, 0.3]
    } else {
        [0.35, 0.35, 0.45]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Ctx {
        Ctx { attacker: 0, target: 1, heights: [1.; SIDES], toward: [[0., 0., -1.], [0., 0., 1.], [0., 0., -1.], [0., 0., 1.]], ground_px: 0.03, view_px: 0.02 }
    }

    /// Every one of the 556 moves has tasks rows, and every engine turn number picks an entry that exists.
    #[test]
    fn every_move_has_rows_and_every_turn_number_picks_one() {
        assert_eq!(table().keys().filter(|k| k.starts_with("MOVE_")).count(), 556);
        assert!(table().keys().filter(|k| k.starts_with("B_ANIM_STATUS_")).count() >= 8, "the status conditions' rows");
        for id in crate::move_sounds::move_ids() {
            assert!(turn_count(id) >= 1, "{id}");
            for n in 0..6u8 {
                assert!(turn_index(id, n) < turn_count(id), "{id} turn {n}");
            }
        }
        assert_eq!([turn_index("MOVE_DIG", 0), turn_index("MOVE_DIG", 1)], [0, 1]);
    }

    /// A kind or a `how` this player does not know FAILS here (a new one in the data is never silently dropped or guessed at):
    /// every kind is one the player draws or one named in SKIPPED_ON_PURPOSE, and every `how` has a rule or is named in a list.
    #[test]
    fn every_kind_and_every_how_in_the_data_is_known() {
        let mut unknown = Vec::new();
        for (id, turns) in table() {
            for t in turns {
                for x in &t.tasks {
                    let bad = match x.kind {
                        Kind::Unknown => Some(format!("kind {}", x.kind_name)),
                        Kind::BodyMove if !BODY_HANDLED.contains(&x.how.as_str()) && !BODY_HANDLED_MORE.contains(&x.how.as_str()) && !BODY_SQUASH.contains(&x.how.as_str()) && !APPROXIMATED_ON_PURPOSE.iter().any(|(h, _)| *h == x.how) => Some(format!("body how {}", x.how)),
                        Kind::BattlerMove if !BATTLER_MOVE_HOWS.contains(&x.how.as_str()) => Some(format!("battler_move how {}", x.how)),
                        Kind::BattlerHide | Kind::BattlerShow if style_of(&x.how).is_none() => Some(format!("hide/show how {}", x.how)),
                        Kind::Background if !matches!(x.action.as_str(), "fade_to" | "restore" | "task" | "change_to") => Some(format!("background action {}", x.action)),
                        Kind::ScreenOverlay if x.what.is_empty() => Some("overlay with no description".to_string()),
                        _ => None,
                    };
                    if let Some(b) = bad {
                        unknown.push(format!("{id}: {b}"));
                    }
                }
            }
        }
        unknown.sort();
        unknown.dedup();
        assert!(unknown.is_empty(), "the player does not know: {unknown:?}");
        for (h, why) in APPROXIMATED_ON_PURPOSE {
            assert!(why.len() > 20 && !BODY_SQUASH.contains(h) && !BODY_HANDLED.contains(h) && !BODY_HANDLED_MORE.contains(h), "{h}: a reason, and in one list only");
        }
        for (k, why) in SKIPPED_ON_PURPOSE {
            assert!(!why.is_empty() && Kind::of(k) != Kind::Unknown, "{k}");
        }
    }

    /// Everything ends exactly at rest: a long time after the tasks, every pose, tint, shake and backdrop is gone, for every turn of
    /// every move and every status row, except a charge turn that took its user away and has a release after it.
    #[test]
    fn every_turn_ends_exactly_at_rest_unless_it_is_a_charge_that_took_the_user_away() {
        let c = ctx();
        let mut gone = Vec::new();
        for (id, turns) in table() {
            for (i, _) in turns.iter().enumerate() {
                let o = evaluate(id, i, &c, 100_000., false, 1e9);
                if o.pose[c.attacker].visible < 0.5 {
                    gone.push((id.clone(), i, turns.len()));
                    let mut o2 = o.clone();
                    o2.pose[c.attacker] = Pose::REST;
                    assert_eq!(o2, Out::REST, "{id} turn {i}");
                } else {
                    assert_eq!(o, Out::REST, "{id} turn {i} does not end at rest: {o:?}");
                }
            }
        }
        for (id, i, n) in &gone {
            assert!(*i == 0 && *n == 2, "{id} turn {i} of {n} leaves its user gone");
        }
        assert!(gone.iter().any(|(id, ..)| id == "MOVE_DIG") && gone.iter().any(|(id, ..)| id == "MOVE_FLY"), "{gone:?}");
        // The release turn, begun gone, brings it back.
        for id in ["MOVE_DIG", "MOVE_FLY"] {
            assert!(evaluate(id, 1, &c, 100_000., true, 1e9).pose[0].visible > 0.5, "{id}");
        }
    }

    /// THE BOUND (photosensitivity): for every turn of every move and every status row, the tint of the view and of each model
    /// changes direction at most three times in any one second, at 60 frames a second, in its opacity and in each premultiplied
    /// colour channel. Both ways round (the attacker on side 0 and on side 1) and on itself.
    #[test]
    fn no_tint_changes_direction_more_than_three_times_in_a_second_for_any_move() {
        let mut worst = 0;
        for (id, turns) in table() {
            for (i, t) in turns.iter().enumerate() {
                for (a, tg) in [(0usize, 1usize), (1, 0), (0, 0)] {
                    let c = Ctx { attacker: a, target: tg, ..ctx() };
                    let n = t.tasks.iter().map(|x| (x.frame + x.frames) as usize).max().unwrap_or(0).max(t.length as usize) + 90;
                    let outs: Vec<Out> = (0..n).map(|f| evaluate(id, i, &c, f as f32, false, 1e9)).collect();
                    let series: Vec<(&str, Vec<[f32; 4]>)> = vec![
                        ("view", outs.iter().map(|o| o.tint).collect()),
                        ("side0", outs.iter().map(|o| o.battler_tint[0]).collect()),
                        ("side1", outs.iter().map(|o| o.battler_tint[1]).collect()),
                    ];
                    for (name, s) in series {
                        for ch in 0..4 {
                            let v: Vec<f32> = s.iter().map(|x| if ch < 3 { x[ch] * x[3] } else { x[3] }).collect();
                            let w = max_reversals_in_a_second(&v);
                            worst = worst.max(w);
                            assert!(w <= 3, "{id} turn {i} ({a},{tg}) {name} channel {ch}: {w} direction changes in a second");
                        }
                    }
                }
            }
        }
        assert!(worst >= 1, "the check saw tints at all");
    }

    /// The most direction changes of a series in any window of 60 frames (changes of sign of the slope, flat stretches skipped).
    fn max_reversals_in_a_second(v: &[f32]) -> usize {
        // The frames at which the slope changes sign.
        let mut turns = Vec::new();
        let mut last = 0f32;
        for i in 1..v.len() {
            let d = v[i] - v[i - 1];
            if d.abs() < 1e-5 {
                continue;
            }
            if last != 0. && d.signum() != last.signum() {
                turns.push(i);
            }
            last = d;
        }
        let mut worst = 0;
        for (k, s) in turns.iter().enumerate() {
            worst = worst.max(turns[k..].iter().take_while(|t| **t < s + 60).count());
        }
        worst
    }

    /// The bound itself on made-up tints: a strobe (a flip every four frames, the way FireRed's invert goes), two washes that chain
    /// back to back, and a wash cycle all come out as swells, each a rise and a fall.
    #[test]
    fn a_strobe_a_chain_and_a_cycle_become_swells() {
        let strobe: Vec<([f32; 3], f32)> = (0..90).map(|f| if (f / 4) % 2 == 0 { ([1.; 3], 0.5) } else { ([0.; 3], 0.0) }).collect();
        let chain: Vec<([f32; 3], f32)> = (0..90).map(|f| if f < 10 || (15..25).contains(&f) || (30..40).contains(&f) { ([1., 0., 0.], 0.5) } else { ([0.; 3], 0.) }).collect();
        for raw in [strobe, chain] {
            let s: Vec<f32> = swell(&raw).iter().map(|x| x[3]).collect();
            assert!(max_reversals_in_a_second(&s) <= 1, "{:?}", max_reversals_in_a_second(&s));
            assert!(s.iter().cloned().fold(0., f32::max) > 0.1, "it still shows");
        }
        // Two bursts a long way apart are two swells (two reversals in the one second they could fall in, still within the bound).
        let two: Vec<([f32; 3], f32)> = (0..200).map(|f| if f < 20 || (60..80).contains(&f) { ([1.; 3], 0.5) } else { ([0.; 3], 0.) }).collect();
        let s: Vec<f32> = swell(&two).iter().map(|x| x[3]).collect();
        assert!(max_reversals_in_a_second(&s) <= 3);
    }

    /// EARTHQUAKE shakes the ground (in the stage's measure) and both models and not the camera.
    #[test]
    fn earthquake_shakes_the_ground_and_both_models_and_not_the_camera() {
        let c = ctx();
        let mut moved = false;
        for f in 0..200 {
            let o = evaluate("MOVE_EARTHQUAKE", 0, &c, f as f32, false, 1e9);
            assert_eq!(o.camera, [0.; 3]);
            if o.ground[0] != 0. {
                moved = true;
                assert!(o.ground[0].abs() <= 20. * c.ground_px, "in the stage's own measure");
                assert!(o.pose[0].offset[0] != 0. && o.pose[1].offset[0] != 0., "both models shake with it");
            }
        }
        assert!(moved);
    }

    /// DIG: the charge turn takes the user down into the ground and out of sight; the release turn, begun hidden, brings it up.
    #[test]
    fn dig_goes_down_and_comes_back_up() {
        let c = ctx();
        let charge = |f| evaluate("MOVE_DIG", 0, &c, f, false, 1e9).pose[0];
        assert_eq!(charge(0.).visible, 1.);
        assert!(charge(100_000.).visible < 0.5);
        let mid = (0..400).map(|f| charge(f as f32)).find(|p| p.visible > 0.5 && p.offset[1] < -0.05);
        assert!(mid.is_some(), "it sinks before it is gone");
        let up = |f| evaluate("MOVE_DIG", 1, &c, f, true, 1e9).pose[0];
        assert!(up(0.).visible < 0.5);
        assert!(up(100.).visible > 0.5);
    }

    /// A colour wash on a battler tints THAT model and not the view; a wash on the background (or the whole screen) tints the view
    /// and no model.
    #[test]
    fn a_wash_on_a_battler_tints_that_model_and_one_on_the_background_tints_the_view() {
        let c = ctx();
        let (mut on_model, mut on_view) = (false, false);
        for (id, turns) in table() {
            for (i, t) in turns.iter().enumerate() {
                for x in t.tasks.iter().filter(|x| x.kind == Kind::ColourWash && x.palettes.len() == 1) {
                    for k in 0..24 {
                        let o = evaluate(id, i, &c, x.frame + x.frames * (k as f32 / 24.), false, 1e9);
                        if x.palettes[0] == "attacker" && o.battler_tint[0][3] > 0. {
                            on_model = true;
                            // (a turn that washes both Pokemon at once has another wash on the other one)
                            let alone = !t.tasks.iter().any(|y| !std::ptr::eq(y, x) && y.kind == Kind::ColourWash && y.frame < x.frame + x.frames && x.frame < y.frame + y.frames);
                            if alone {
                                assert_eq!(o.battler_tint[1][3], 0., "{id}: only the attacker");
                            }
                        }
                        if x.palettes[0] == "background" && o.tint[3] > 0. && o.battler_tint[0][3] == 0. && o.battler_tint[1][3] == 0. {
                            on_view = true;
                        }
                    }
                }
            }
        }
        assert!(on_model && on_view);
    }

    /// BUG-7b2dfc40: a colour wash on the background is FireRed's blend of the background palette, which tints the backdrop and not the
    /// Pokemon: every turn whose view is tinted only by such washes says so at every frame its tint shows (it is drawn behind the
    /// battlers), and every turn tinted only by a flash, an invert or an overlay tints the whole view.
    #[test]
    fn a_wash_on_the_background_tints_the_backdrop_not_the_two_pokemon() {
        let c = ctx();
        let (mut backdrop_turns, mut whole_turns) = (0, 0);
        for (id, turns) in table() {
            for (i, t) in turns.iter().enumerate() {
                let washes = t.tasks.iter().any(|x| x.kind == Kind::ColourWash && wash_targets(x)[0]);
                let whole = t.tasks.iter().any(|x| matches!(x.kind, Kind::ScreenFlash | Kind::Invert | Kind::ScreenOverlay));
                let shown: Vec<Out> = (0..t.tint[0].len()).map(|f| evaluate(id, i, &c, f as f32 + 0.5, false, 1e9)).filter(|o| o.tint[3] > 0.002).collect();
                if shown.is_empty() || washes == whole {
                    continue;
                }
                if washes {
                    backdrop_turns += 1;
                    assert!(shown.iter().all(|o| o.tint_on_backdrop), "{id} turn {i}: a wash of the background is drawn over the Pokemon");
                } else {
                    whole_turns += 1;
                    assert!(shown.iter().all(|o| !o.tint_on_backdrop), "{id} turn {i}: a tint of the whole screen leaves the Pokemon out");
                }
            }
        }
        assert!(backdrop_turns > 0 && whole_turns > 0, "{backdrop_turns} turns washed on the backdrop, {whole_turns} on the whole screen");
    }

    /// Kinds are counted by the data's names; a multi-hit or two-turn move's turns are counted apart; alpha_blend is not ours.
    #[test]
    fn kinds_are_counted_per_turn() {
        let k = kind_counts("MOVE_EARTHQUAKE", 0);
        assert!(k["ground_shake"] >= 1 && k["mon_shake"] >= 1 && k["colour_wash"] >= 1, "{k:?}");
        assert_eq!(turn_count("MOVE_DIG"), 2);
        assert!(kind_counts("MOVE_DIG", 0).contains_key("battler_hide") && kind_counts("MOVE_DIG", 1).contains_key("battler_show"));
        let all: u32 = table().keys().map(|id| not_ours_count(id, 0)).sum();
        assert!(all > 100, "the setalpha blends are counted as not ours");
    }

    /// A look is never cut before FireRed's own turn ends: the turn's length is available for every move.
    #[test]
    fn firered_turn_lengths_are_known() {
        assert!(turn_secs("MOVE_DIG", 0) > 3., "DIG's charge is 210 frames");
        assert!(length_secs("B_ANIM_STATUS_BRN") >= 0.33);
    }

    /// A blend of the view fades back with the look: for every turn of every move and status row, at the look's last frame (its row's
    /// length or FireRed's own, whichever is longer, as the director plays it) no tint, no battler's tint and no backdrop is left on
    /// (MEGA PUNCH's impact background used to be still at full strength when its look was cut).
    #[test]
    fn after_every_look_that_blends_the_view_s_tint_is_back_to_none() {
        let c = ctx();
        let looks = crate::move_looks::looks();
        let mut checked = 0;
        for (id, turns) in table() {
            for (i, turn) in turns.iter().enumerate() {
                let row = looks.row_for(id, false).map_or(0., |r| r.length as f32);
                let end = row.max(turn.length).max(turn.tail);
                // The director's last drawn frame is the look's length; one frame past it and every blend is off.
                for f in [end, end + 1.] {
                    let o = evaluate(id, i, &c, f, false, end);
                    assert!(o.tint[3] <= 0.002, "{id} turn {i}: the view is still tinted {:?} at frame {f} of {end}", o.tint);
                    assert!(o.battler_tint.iter().all(|t| t[3] <= 0.002), "{id} turn {i}: a model is still tinted at frame {f} of {end}: {:?} tail {} length {}", o.battler_tint, turn.tail, turn.length);
                    assert!(o.backdrop.is_none(), "{id} turn {i}: the backdrop is still on at frame {f} of {end}: {:?}", o.backdrop);
                }
                if turn.tint.iter().any(|s| s.iter().any(|v| v[3] > 0.002)) || !turn.backdrops.is_empty() {
                    checked += 1;
                }
            }
        }
        assert!(checked > 100, "the check saw the blends ({checked})");
        // MEGA PUNCH, the owner's find: its impact background fades in, is restored at frame 113 and is gone with the look.
        let mega = table().get("MOVE_MEGA_PUNCH").expect("MEGA PUNCH");
        assert!(mega[0].tail >= 130., "the look lasts until its background is restored: {}", mega[0].tail);
    }

    /// The owner's find of 2026-12-07 (BRICK BREAK darkens the screen "after a move ends"): FireRed drains the bar only after the whole script,
    /// its blends undone. For every turn of every move, `blends_over_secs` is a time by which the screen, the models and the backdrop are
    /// all back to none, and no blend shows again after it; and BRICK BREAK's own is after its darkening (frame 72 to 150).
    #[test]
    fn every_move_s_blends_are_over_at_blends_over_secs() {
        let c = ctx();
        let mut checked = 0;
        for (id, turns) in table() {
            for (i, turn) in turns.iter().enumerate() {
                let over = blends_over_secs(id, i) * FRAMES_PER_SEC;
                let end = turn.length.max(turn.tail).max(over) + 1.;
                let mut f = over;
                while f <= end {
                    let o = evaluate(id, i, &c, f, false, end);
                    assert!(o.tint[3] <= 0.002 && o.battler_tint.iter().all(|t| t[3] <= 0.002) && o.backdrop.is_none(), "{id} turn {i}: a blend shows at frame {f} after it was over at {over}");
                    f += 1.;
                }
                if turn.tint.iter().any(|s| s.iter().any(|v| v[3] > 0.002)) {
                    checked += 1;
                }
            }
        }
        assert!(checked > 100, "{checked}");
        // FireRed's wind-up darkening of BRICK BREAK is 72 to 91, held, undone by 150.
        assert!(blends_over_secs("MOVE_BRICK_BREAK", 0) * FRAMES_PER_SEC >= 140., "{}", blends_over_secs("MOVE_BRICK_BREAK", 0));
        let dark = evaluate("MOVE_BRICK_BREAK", 0, &c, 100., false, 150.);
        assert!(dark.tint[3] > 0.05, "dark in the wind-up: {:?}", dark.tint);
    }

    /// The owner's find: WATER PULSE's blue flashed for a second. FireRed blends the background in at frame 6 (15 frames), keeps it while
    /// the rings play and fades it out at frame 102: our tint rises at that speed, holds its full weight in between and is gone with the look.
    #[test]
    fn a_blend_that_fades_in_and_out_later_holds_between() {
        let c = ctx();
        let at = |f: f32| evaluate("MOVE_WATER_PULSE", 0, &c, f, false, 140.).tint;
        assert!(at(8.)[3] > 0. && at(8.)[3] < at(30.)[3], "it rises: {:?} {:?}", at(8.), at(30.));
        for f in [30., 50., 70., 90., 98.] {
            assert!((at(f)[3] - 7. / 16.).abs() < 0.02, "held at FireRed's 7/16 at frame {f}: {:?}", at(f));
        }
        assert!(at(110.)[3] < at(98.)[3], "and falls after frame 102");
        assert!(at(142.)[3] <= 0.002, "and is gone: {:?}", at(142.));
    }

    /// No background's veil is a wall of light: the colour of every background FireRed names is held to a mid tone, and the impact
    /// background is fire, not pale blue.
    #[test]
    fn no_backdrop_veil_is_a_milky_white() {
        let c = ctx();
        let mut seen = 0;
        for (id, turns) in table() {
            for i in 0..turns.len() {
                for f in (0..500).step_by(4) {
                    if let Some(b) = evaluate(id, i, &c, f as f32, false, f32::INFINITY).backdrop {
                        seen += 1;
                        assert!(b.rgb.iter().all(|v| *v <= VEIL_BRIGHTEST + 1e-4), "{id} frame {f}: a pale veil {:?}", b.rgb);
                    }
                }
            }
        }
        assert!(seen > 100, "the check saw backdrops ({seen})");
        let impact = backdrop_colour("BG_IMPACT_OPPONENT");
        assert!(impact[0] > impact[2] + 0.5, "the impact background is orange: {impact:?}");
    }
}
