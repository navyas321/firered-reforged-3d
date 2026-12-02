//! 0.11.0 "a look for every move", step L4's game half (ML-7, ML-12, ML-13, ML-15): FireRed's own SCREEN TASKS, each as our own
//! 3D thing, by rule for every move. data/move-screen-tasks.json (tools/move_tasks.py) lists, per move and per turn, the tasks of
//! FireRed's animation script with their frames (60 a second from the start of the turn's animation) and their arguments as
//! FireRed's C code reads them. This module turns a turn's tasks into what to show at a frame of the look's clock:
//!   * the MODEL moves (never the screen): a shake (mon_shake), a body movement (body_move: slide, lunge, dip, ellipse, squash and
//!     stretch, turn, sway ...), a battler's own move (battler_move), and a battler that really leaves and returns (battler_hide
//!     and battler_show: FLY up, DIG down, TELEPORT, the vanishes): a `Pose` per side, which is exactly `Pose::REST` again once
//!     the tasks are over;
//!   * a full-window tint (colour_wash, screen_flash, invert) as a colour and an opacity;
//!   * the stage's ground (ground_shake) and the camera (screen_shake, only where FireRed shakes the whole screen) as offsets;
//!   * a type-coloured backdrop behind the two models (background, bg_slide), as a colour, an opacity and a slide.
//! alpha_blend (the translucent layer FireRed's own 2D layers need) has nothing to show in 3D: it is counted, not drawn.
//! Pixels of FireRed's 64-pixel Pokemon pictures become a part of the model's height (a pixel is height / 64).
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

const FILE: &str = include_str!("../data/move-screen-tasks.json");
pub const FRAMES_PER_SEC: f32 = 60.0;
/// A task whose data states no length plays this many frames.
const DEFAULT_FRAMES: f32 = 30.0;
/// How long a backdrop takes to fade in and out (the background fade of FireRed's `fadetobg`, 16 steps and one more).
const BACKDROP_FADE: f32 = 17.0;
/// How long a battler takes to leave or return.
const LEAVE_FRAMES: f32 = 10.0;
/// The most a tint covers the window (a colour wash over the whole picture is a veil, never a wall).
const TINT_MAX: f32 = 0.55;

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
    /// A Pokemon that has really left (a charge turn that took it off the stage).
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

/// Everything the tasks show at one frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Out {
    pub pose: [Pose; 2],
    /// A full-window tint: colour and opacity (0 for none).
    pub tint: [f32; 4],
    /// The camera's own shake, metres.
    pub camera: [f32; 3],
    /// The stage ground's shake, metres.
    pub ground: [f32; 3],
    pub backdrop: Option<Backdrop>,
}
impl Out {
    pub const REST: Out = Out { pose: [Pose::REST; 2], tint: [0.; 4], camera: [0.; 3], ground: [0.; 3], backdrop: None };
}

/// Who plays and where: the two sides' heights (metres) and the unit direction from each side's Pokemon to the other.
#[derive(Clone, Copy, Debug)]
pub struct Ctx {
    pub attacker: usize,
    pub target: usize,
    pub heights: [f32; 2],
    pub toward: [[f32; 3]; 2],
}

struct Task {
    frame: f32,
    kind: String,
    v: Value,
}
impl Task {
    fn num(&self, key: &str) -> Option<f32> {
        self.v.get(key).and_then(Value::as_f64).map(|x| x as f32)
    }
    fn arg(&self, key: &str) -> Option<f32> {
        self.v.get("args").and_then(|a| a.get(key)).and_then(Value::as_f64).map(|x| x as f32)
    }
    fn text(&self, key: &str) -> &str {
        self.v.get(key).and_then(Value::as_str).unwrap_or("")
    }
    fn frames(&self) -> f32 {
        self.num("frames").filter(|f| *f > 0.).unwrap_or(DEFAULT_FRAMES)
    }
}
struct Turn {
    turn: Option<u32>,
    tasks: Vec<Task>,
    length: f32,
}

fn table() -> &'static HashMap<String, Vec<Turn>> {
    static T: OnceLock<HashMap<String, Vec<Turn>>> = OnceLock::new();
    T.get_or_init(|| {
        let root: Value = serde_json::from_str(FILE).expect("data/move-screen-tasks.json (made by tools/move_tasks.py)");
        let mut out = HashMap::new();
        for (id, row) in root["moves"].as_object().into_iter().flatten() {
            let turns = row["turns"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|t| Turn {
                    turn: t.get("turn").and_then(Value::as_u64).map(|n| n as u32),
                    tasks: t["tasks"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|x| Task { frame: x["frame"].as_f64().unwrap_or(0.) as f32, kind: x["kind"].as_str().unwrap_or("").to_string(), v: x.clone() })
                        .collect(),
                    length: t["length"]["frame"].as_f64().unwrap_or(0.) as f32,
                })
                .collect();
            out.insert(id.clone(), turns);
        }
        out
    })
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

/// The kinds a turn plays, counted by the data's own names (`mon_shake`, `body_move` ...): what a run reports.
pub fn kind_counts(move_id: &str, turn: usize) -> BTreeMap<String, u32> {
    let mut m = BTreeMap::new();
    if let Some(t) = table().get(move_id).and_then(|t| t.get(turn)) {
        for x in &t.tasks {
            *m.entry(x.kind.clone()).or_default() += 1;
        }
    }
    m
}

/// How many of the turn's tasks the data marks `exact: false` (the best reading: a task after an estimated wait); they play at their
/// frame all the same.
pub fn inexact_count(move_id: &str, turn: usize) -> u32 {
    table().get(move_id).and_then(|t| t.get(turn)).map_or(0, |t| t.tasks.iter().filter(|x| x.v.get("exact").and_then(Value::as_bool) == Some(false)).count() as u32)
}

/// Whether the turn's tasks leave the user gone at their end (a charge turn that hides it and has no show before the end).
pub fn ends_hidden(move_id: &str, turn: usize, ctx: &Ctx) -> bool {
    let Some(turns) = table().get(move_id) else { return false };
    let Some(t) = turns.get(turn) else { return false };
    let far = t.tasks.iter().map(|x| x.frame + x.frames()).fold(t.length, f32::max) + 600.;
    evaluate_turn(t, ctx, far, false, turns.len() == 1 || turn >= 1, f32::INFINITY).pose[ctx.attacker].visible < 0.5
}

/// What the move's turn shows at `frame` of the look's clock (60 a second from the turn's start); `held`: the user is already
/// gone when the turn begins (the release turn of a move whose charge turn took it away).
pub fn evaluate(move_id: &str, turn: usize, ctx: &Ctx, frame: f32, held: bool, limit: f32) -> Out {
    let turns = table().get(move_id);
    match turns.and_then(|t| t.get(turn)) {
        // A turn that hides its user and never shows it (a one-turn move, or a release turn) shows it again as the turn ends; only a charge
        // turn that has a release after it leaves it gone.
        Some(t) => evaluate_turn(t, ctx, frame, held, turns.is_some_and(|ts| ts.len() == 1 || turn >= 1), limit),
        None => Out::REST,
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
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

/// The sides a task's `who` names in a battle of one against one.
fn sides(who: &str, ctx: &Ctx) -> Vec<usize> {
    match who {
        "attacker" => vec![ctx.attacker],
        "target" => vec![ctx.target],
        "all_battlers" => vec![0, 1],
        "player_left" => vec![0],
        "opponent_left" => vec![1],
        _ => vec![],
    }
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

/// `limit`: how many frames the look lasts (the look is cut at its row's length, which is not FireRed's): a hide or a show later than
/// that happens as the look ends, so a charge turn always takes its user away inside its look.
fn evaluate_turn(t: &Turn, ctx: &Ctx, f: f32, held: bool, auto_show: bool, limit: f32) -> Out {
    let mut out = Out::REST;
    if held {
        out.pose[ctx.attacker] = Pose::GONE;
    }
    let px = |side: usize| ctx.heights[side] / 64.;
    // Leaving and returning: the last hide or show of a side at or before `f` decides whether it is there, and how it came or goes.
    for side in [0usize, 1] {
        let mut visible = if held && side == ctx.attacker { 0. } else { 1. };
        let mut style = "";
        let mut since = f32::NEG_INFINITY;
        let mut events: Vec<&Task> = t.tasks.iter().filter(|x| (x.kind == "battler_hide" || x.kind == "battler_show") && sides(x.text("who"), ctx).contains(&side)).collect();
        events.sort_by(|a, b| a.frame.total_cmp(&b.frame));
        let at = |e: &Task| e.frame.min((limit - 2. * LEAVE_FRAMES).max(0.));
        for e in events.iter().filter(|e| at(e) <= f) {
            visible = if e.kind == "battler_hide" { 0. } else { 1. };
            style = how_style(e.text("how"));
            since = at(e);
        }
        let end = limit.min(t.length.max(events.last().map_or(0., |e| e.frame + LEAVE_FRAMES))) + if limit.is_finite() { LEAVE_FRAMES } else { 0. };
        if auto_show && visible < 0.5 && f >= end {
            visible = 1.;
            style = "";
            since = end;
        }
        let k = rise(f, since, LEAVE_FRAMES);
        let p = &mut out.pose[side];
        let h = ctx.heights[side];
        match (visible > 0.5, style) {
            // Gone: it rose, sank, or shrank away over LEAVE_FRAMES, then is not there.
            (false, s) if since.is_finite() => {
                p.visible = if k >= 1. { 0. } else { 1. };
                match s {
                    "up" => p.offset[1] += 2.2 * h * k,
                    "down" => p.offset[1] -= 1.1 * h * k,
                    "spin" => {
                        p.yaw += std::f32::consts::TAU * (2. * k).fract();
                        p.scale = [1. - k; 3];
                    }
                    _ => p.scale = [(1. - k).max(0.001); 3],
                }
            }
            // Back: it comes down from above, up from below, or grows back, over LEAVE_FRAMES.
            (true, s) if since.is_finite() => {
                p.visible = 1.;
                match s {
                    "up" => p.offset[1] += 2.2 * h * (1. - k),
                    "down" => p.offset[1] -= 1.1 * h * (1. - k),
                    "spin" => {
                        p.yaw += std::f32::consts::TAU * (2. * (1. - k)).fract();
                        p.scale = [k.max(0.001); 3];
                    }
                    _ => p.scale = [k.max(0.001); 3],
                }
            }
            (false, _) => p.visible = 0.,
            _ => {}
        }
    }
    // The body's slides (to an offset, back to place, to it and back) are a state that runs from one to the next; after the turn's
    // own length whatever is left of it returns to place, so the end is always rest.
    for side in [0usize, 1] {
        let mut slides: Vec<&Task> = t.tasks.iter().filter(|x| x.kind == "body_move" && sides(x.text("who"), ctx).contains(&side) && is_slide(x.text("how"))).collect();
        slides.sort_by(|a, b| a.frame.total_cmp(&b.frame));
        let mut cur = [0f32; 2];
        for s in slides {
            if f < s.frame {
                break;
            }
            let dur = s.arg("duration").unwrap_or(10.).max(1.);
            let to = if s.text("how") == "slide_back_to_place" { [0., 0.] } else { [s.arg("x").unwrap_or(0.), s.arg("y").unwrap_or(0.)] };
            let lerp = |a: [f32; 2], b: [f32; 2], k: f32| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k];
            let u = (f - s.frame) / dur;
            if s.text("how") == "slide_to_offset_and_back" {
                let pause = s.arg("pause").unwrap_or(0.);
                let since = f - s.frame;
                let k = if since < dur { smooth(u) } else if since < dur + pause { 1. } else { 1. - smooth((since - dur - pause) / dur) };
                cur = lerp(cur, to, k);
                if since < 2. * dur + pause {
                    break;
                }
                // back where it began: `cur` is unchanged for what follows
                cur = lerp(cur, to, 0.);
            } else {
                let k = smooth(u);
                let reached = lerp(cur, to, k);
                if u < 1. {
                    cur = reached;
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
        if df < 0. && !matches!(x.kind.as_str(), "background") {
            continue;
        }
        match x.kind.as_str() {
            "mon_shake" => {
                let (mode, delay, count) = (x.text("mode"), x.num("delay").unwrap_or(1.), x.num("count").unwrap_or(4.));
                let (mut ax, ay) = (x.num("x").unwrap_or(0.), x.num("y").unwrap_or(0.));
                if ax == 0. && ay == 0. {
                    ax = 3.;
                }
                if mode == "horizontal" {
                    ax = (ax / 2.).ceil();
                }
                let w = shake_wave(df, delay, count, matches!(mode, "mirrored" | "in_place" | "horizontal" | "pattern" | "by_move_power" | "by_damage" | "sink"));
                for side in sides(x.text("who"), ctx) {
                    let p = &mut out.pose[side];
                    p.offset[0] += w * ax * px(side);
                    p.offset[1] += w * -ay * px(side);
                    if mode == "sink" {
                        p.offset[1] -= (df / x.frames()).clamp(0., 1.) * (1. - (df / x.frames()).clamp(0., 1.)) * 4. * ctx.heights[side] * 0.05;
                    }
                }
            }
            "ground_shake" | "screen_shake" => {
                let (delay, count) = (x.num("delay").unwrap_or(1.), x.num("count").unwrap_or((x.frames() / (x.num("delay").unwrap_or(1.) + 1.)).max(1.)));
                let amp = x.num("x").or_else(|| x.num("amount")).unwrap_or(3.).abs().max(1.);
                let w = shake_wave(df, delay, count, true);
                if x.kind == "ground_shake" {
                    // The ground and both models standing on it.
                    let m = w * amp / 64. * 0.8;
                    // (The models standing on it shake by the mon_shake FireRed puts on all battlers beside it.)
                    out.ground[0] += m;
                } else {
                    let m = w * amp / 64. * 0.6;
                    if x.text("axis").contains('y') { out.camera[1] += m } else { out.camera[0] += m }
                }
            }
            "colour_wash" => {
                let rgb = x.v.get("rgb").and_then(Value::as_array).map(|a| [0, 1, 2].map(|i| a.get(i).and_then(Value::as_f64).unwrap_or(0.) as f32 / 255.));
                let frames = x.frames();
                let u = (df / frames).clamp(0., 1.);
                if df > frames {
                    continue;
                }
                let (colour, weight) = if let (Some(a), Some(b)) = (x.v.get("first"), x.v.get("second")) {
                    let pick = if u < 0.5 { a } else { b };
                    let c = pick["rgb"].as_array().map(|a| [0, 1, 2].map(|i| a.get(i).and_then(Value::as_f64).unwrap_or(0.) as f32 / 255.)).unwrap_or([1.; 3]);
                    (c, pick["weight"].as_f64().unwrap_or(8.) as f32 / 16. * (std::f32::consts::PI * (u * 2.).fract()).sin())
                } else if let (Some(s), Some(e)) = (x.num("start"), x.num("end")) {
                    let blends = x.num("blends").unwrap_or(1.).max(1.);
                    let cyc = (u * blends).fract();
                    let wave = if blends > 1. || x.text("task").contains("Cycle") { (std::f32::consts::PI * cyc).sin() } else { u };
                    (rgb.unwrap_or([1.; 3]), (s + (e - s) * wave) / 16.)
                } else {
                    (rgb.unwrap_or([1.; 3]), x.num("weight").unwrap_or(8.) / 16. * (std::f32::consts::PI * u).sin())
                };
                // The tint of the palettes that are only the background is lighter: the models are not coloured by it.
                let only_bg = x.v.get("palettes").and_then(Value::as_array).is_some_and(|p| p.iter().all(|n| n.as_str() == Some("background")));
                let a = weight.clamp(0., 1.) * TINT_MAX * if only_bg { 0.6 } else { 1. };
                if a > out.tint[3] {
                    out.tint = [colour[0], colour[1], colour[2], a];
                }
            }
            "screen_flash" => {
                let frames = x.frames();
                if df > frames {
                    continue;
                }
                let u = df / frames;
                let white = !x.text("mode").contains("fade") || x.num("end").unwrap_or(16.) >= x.num("start").unwrap_or(0.);
                let a = match x.text("mode") {
                    "hardware_fade" => {
                        let (s, e) = (x.num("start").unwrap_or(0.), x.num("end").unwrap_or(16.));
                        (s + (e - s) * smooth(u)) / 16.
                    }
                    _ => (std::f32::consts::PI * u).sin(),
                };
                let c = if white { 1. } else { 0. };
                let a = a.clamp(0., 1.) * 0.85;
                if a > out.tint[3] {
                    out.tint = [c, c, c, a];
                }
            }
            "screen_overlay" => {
                // White lines falling over the attacker through a window mask (FireRed draws them on a 2D layer): a faint white veil that
                // pulses for the task's own length, over the picture.
                let frames = x.frames();
                if df <= frames {
                    let a = 0.16 * (std::f32::consts::PI * df / frames).sin();
                    if a > out.tint[3] {
                        out.tint = [1., 1., 1., a];
                    }
                }
            }
            "invert" => {
                let frames = x.frames();
                if df <= frames {
                    // The picture's colours turn over: a flash that flips between light and dark every four frames.
                    let c = if ((df / 4.).floor() as i64) % 2 == 0 { 1. } else { 0.05 };
                    if out.tint[3] < 0.5 {
                        out.tint = [c, c, c, 0.5];
                    }
                }
            }
            "body_move" if !is_slide(x.text("how")) => {
                for side in sides(x.text("who"), ctx) {
                    body(&mut out.pose[side], x, df, ctx, side, px(side));
                }
            }
            "battler_move" => {
                for side in sides(x.text("who"), ctx) {
                    let p = &mut out.pose[side];
                    let h = ctx.heights[side];
                    match x.text("how") {
                        "teleport" => {
                            let k = bump(df, 0., 24.);
                            p.yaw += std::f32::consts::TAU * (2. * rise(df, 0., 24.)).fract();
                            p.scale = [1. - 0.8 * k; 3];
                        }
                        "minimize" => {
                            let k = rise(df, 0., 12.) * (1. - rise(df, 40., 12.));
                            p.scale = [1. - 0.55 * k; 3];
                        }
                        "withdraw" | "switch_out_shrink" => {
                            let k = bump(df, 0., 24.);
                            p.scale = [1. - 0.3 * k; 3];
                        }
                        "slide_off_screen" => {
                            let k = bump(df, 0., 40.);
                            p.offset[0] += k * 3. * h;
                        }
                        "skull_bash_position" => {
                            let k = rise(df, 0., 10.) * (1. - rise(df, 30., 10.));
                            p.roll += 0.5 * k;
                            p.offset[1] -= 0.1 * h * k;
                        }
                        "dig_down_bounce" => {
                            let k = bump(df, 0., 16.);
                            p.offset[1] += 0.25 * h * k;
                        }
                        "dig_up_shown_underground" => {}
                        _ => {
                            let k = bump(df, 0., DEFAULT_FRAMES);
                            p.scale = [1. - 0.1 * k, 1. + 0.1 * k, 1. - 0.1 * k];
                        }
                    }
                }
            }
            _ => {}
        }
    }
    // The backdrop: a type-coloured veil that fades in at a background command and out at the restore.
    let mut bg: Vec<&Task> = t.tasks.iter().filter(|x| x.kind == "background").collect();
    bg.sort_by(|a, b| a.frame.total_cmp(&b.frame));
    let mut cur: Option<([f32; 3], f32)> = None; // colour, the frame it began
    let mut off_at: Option<f32> = None;
    let end = t.length.max(t.tasks.iter().map(|x| x.frame).fold(0., f32::max));
    for b in bg {
        if b.frame > f {
            break;
        }
        match b.text("action") {
            "restore" => off_at = cur.map(|_| b.frame),
            _ => {
                let name = if b.text("bg").is_empty() { b.text("task") } else { b.text("bg") };
                cur = Some((backdrop_colour(name), b.frame));
                off_at = None;
            }
        }
    }
    if let Some((rgb, began)) = cur {
        let on = rise(f, began, BACKDROP_FADE);
        // With no restore of its own the backdrop fades out as the turn ends.
        let off = rise(f, off_at.unwrap_or(end), BACKDROP_FADE);
        let alpha = (on * (1. - off)) * 0.6;
        if alpha > 0.002 {
            let mut slide = 0.;
            for s in t.tasks.iter().filter(|x| x.kind == "bg_slide" && x.frame <= f) {
                let speed = s.num("x_per_frame_256ths").unwrap_or(0.) / 256. / 64. * 6.;
                slide += speed * (f - s.frame).min(s.frames().max(f - s.frame));
            }
            out.backdrop = Some(Backdrop { rgb, alpha, slide });
        }
    }
    out
}

fn is_slide(how: &str) -> bool {
    matches!(how, "slide_to_offset" | "slide_back_to_place" | "slide_to_offset_and_back")
}

fn set_slide(p: &mut Pose, at: [f32; 2], ctx: &Ctx, side: usize, px: f32) {
    // x: toward the other Pokemon (FireRed mirrors it for the foe, so it is always toward the target); y: FireRed's down is ours up.
    let d = ctx.toward[side];
    for i in 0..3 {
        p.offset[i] += d[i] * at[0] * px;
    }
    p.offset[1] += -at[1] * px;
}

/// How a hide or a show looks: up (it flew off), down (into the ground or water), spin (a teleport), or a shrink.
fn how_style(how: &str) -> &'static str {
    match how {
        "fly_up" | "bounce_shrink" | "fly_attack_ends" | "bounce_land_ends" => "up",
        "dig_down_disappear" | "dig_up_rises_from_hole" | "dive_ball" => "down",
        "teleport" => "spin",
        _ => "",
    }
}

/// A body movement that is not a slide: one rule per family, never a name tied to a move. Every one ends at rest: each is a bump
/// or a wave that is zero outside its own frames.
fn body(p: &mut Pose, x: &Task, df: f32, ctx: &Ctx, side: usize, px: f32) {
    let frames = x.frames();
    if df > frames + 1. {
        return;
    }
    let u = (df / frames).clamp(0., 1.);
    let sin = (std::f32::consts::PI * u).sin();
    let d = ctx.toward[side];
    match x.text("how") {
        "ellipse" => {
            let (w, h, loops) = (x.arg("width").unwrap_or(12.), x.arg("height").unwrap_or(4.), x.arg("loops").unwrap_or(1.).max(1.));
            let th = std::f32::consts::TAU * u * loops;
            p.offset[0] += th.sin() * w * px;
            p.offset[1] += (1. - th.cos()) * 0.5 * h * px * 2.;
        }
        "lunge" | "dip" => {
            let reach = x.arg("frames_each_way").unwrap_or(6.) * x.arg("pixels_per_frame").unwrap_or(3.);
            let k = sin;
            if x.text("how") == "lunge" {
                for i in 0..3 {
                    p.offset[i] += d[i] * reach * px * k;
                }
            } else {
                p.offset[1] -= reach * px * k;
            }
        }
        "scale_and_restore" => {
            let dx = x.arg("x_scale_delta").unwrap_or(8.) * x.arg("duration").unwrap_or(5.) / 256.;
            let dy = x.arg("y_scale_delta").unwrap_or(-4.) * x.arg("duration").unwrap_or(5.) / 256.;
            p.scale[0] *= 1. + dx.clamp(-0.5, 0.5) * sin;
            p.scale[1] *= 1. + dy.clamp(-0.5, 0.5) * sin;
        }
        "rotate_to_side" | "rotate_to_side_and_restore" => {
            let a = (x.arg("angle_per_step").unwrap_or(8.) * x.arg("steps").unwrap_or(5.).abs() / 256. * std::f32::consts::TAU).clamp(-0.8, 0.8);
            p.roll += a * sin;
        }
        "sway" | "teeter_sway" | "rock" | "flail" | "thrash_horizontal" | "thrash_vertical" | "uproar_wobble" | "scanline_waver" => {
            let amp = x.arg("amplitude").unwrap_or(10.);
            let count = x.arg("count").or_else(|| x.arg("rocks")).unwrap_or(3.).max(1.);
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
            let hops = x.arg("hops").unwrap_or(4.).max(1.);
            p.offset[1] += (std::f32::consts::PI * u * hops).sin().abs() * 10. * px;
        }
        "stretch_up" | "meditate_stretch" | "stretch_and_disappear" => {
            p.scale[1] *= 1. + 0.22 * sin;
            p.scale[0] *= 1. - 0.08 * sin;
        }
        // The squashes, breaths, grows and deforms of FireRed's own tasks: one squash and stretch of the model, as long as the task.
        _ => {
            let n = x.arg("squishes").unwrap_or(1.).max(1.);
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
    } else if has("AURORA") {
        [0.3, 0.9, 0.75]
    } else if has("FISSURE") || has("SEISMIC") {
        [0.45, 0.3, 0.2]
    } else if has("COSMIC") {
        [0.1, 0.1, 0.38]
    } else if has("SOLAR") {
        [1., 0.9, 0.5]
    } else if has("SAND") {
        [0.72, 0.6, 0.35]
    } else if has("HEART") {
        [1., 0.55, 0.7]
    } else if has("HIGHSPEED") {
        [0.85, 0.9, 1.]
    } else {
        [0.35, 0.35, 0.45]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Ctx {
        Ctx { attacker: 0, target: 1, heights: [1., 1.], toward: [[0., 0., -1.], [0., 0., 1.]] }
    }

    /// Every one of the 536 moves has tasks rows, and every engine turn number picks an entry that exists.
    #[test]
    fn every_move_has_rows_and_every_turn_number_picks_one() {
        assert_eq!(table().len(), 536);
        for id in crate::move_sounds::move_ids() {
            assert!(turn_count(id) >= 1, "{id}");
            for n in 0..6u8 {
                assert!(turn_index(id, n) < turn_count(id), "{id} turn {n}");
            }
        }
        assert_eq!([turn_index("MOVE_DIG", 0), turn_index("MOVE_DIG", 1)], [0, 1]);
    }

    /// Everything ends exactly at rest: a long time after the tasks, every pose, tint, shake and backdrop is gone, for every turn of
    /// every move, except a charge turn that took its user away (listed below: only turn 0 of a move that has a turn 1).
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

    /// EARTHQUAKE shakes the ground and both models (FireRed's AnimTask_HorizontalShake on the terrain and on all battlers), not the
    /// camera; the models and the ground move together.
    #[test]
    fn earthquake_shakes_the_ground_and_both_models_and_not_the_camera() {
        let c = ctx();
        let mut moved = false;
        for f in 0..200 {
            let o = evaluate("MOVE_EARTHQUAKE", 0, &c, f as f32, false, 1e9);
            assert_eq!(o.camera, [0.; 3]);
            if o.ground[0] != 0. {
                moved = true;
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

    /// Kinds are counted by the data's names; a multi-hit or two-turn move's turns are counted apart.
    #[test]
    fn kinds_are_counted_per_turn() {
        let k = kind_counts("MOVE_EARTHQUAKE", 0);
        assert!(k["ground_shake"] >= 1 && k["mon_shake"] >= 1 && k["colour_wash"] >= 1, "{k:?}");
        assert_eq!(turn_count("MOVE_DIG"), 2);
        assert!(kind_counts("MOVE_DIG", 0).contains_key("battler_hide") && kind_counts("MOVE_DIG", 1).contains_key("battler_show"));
    }
}
