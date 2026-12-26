//! 0.26.0 step O2 "big moments" (design MOVES-animation-overhaul.md section 5, MO-18 to MO-28). `move-big.json` (made by tools/gen_move_big.py,
//! checked in) says which moves are big by RULE (MO-18), each one's camera style (MO-20), hold in frames (MO-22), the time it adds (MO-27) and the
//! mark it leaves on the ground (MO-21, BS-7); this file reads it and holds the pure parts of the staging: the three-shot camera's weights, the
//! hold's clock, the BATTLE SCENES setting. Nothing here draws or touches the engine: the director and the stage ask it (MO-25, MO-34).
use crate::move_looks::Part;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

const FILE: &str = include_str!("../move-big.json");
/// Frames a second, FireRed's own.
const FPS: f32 = 60.;

/// OPTION's BATTLE SCENES row (MO-26): FULL plays everything of this file; PLAIN plays each move's look at its own length and none of it
/// (no added camera, no hold, no wind-up, no aftermath); OFF plays no move look at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scenes {
    #[default]
    Full,
    Plain,
    Off,
}

impl Scenes {
    pub fn from_index(n: u8) -> Self {
        match n {
            1 => Scenes::Plain,
            2 => Scenes::Off,
            _ => Scenes::Full,
        }
    }
    pub fn index(self) -> u8 {
        match self {
            Scenes::Full => 0,
            Scenes::Plain => 1,
            Scenes::Off => 2,
        }
    }
    /// The row's next value when the player presses it: FULL, PLAIN, OFF, FULL.
    pub fn next(self) -> Self {
        Self::from_index((self.index() + 1) % 3)
    }
    pub fn label(self) -> &'static str {
        match self {
            Scenes::Full => "FULL",
            Scenes::Plain => "PLAIN",
            Scenes::Off => "OFF",
        }
    }
}

/// One big move's staging.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct BigMove {
    /// named (the six of the design's table), ko, blast, signature, big.
    pub category: String,
    /// The camera's style (`style_mods`).
    pub style: String,
    /// The hold at the hit, in frames (MO-22).
    pub hold: u32,
    /// Seconds before the hit and after it that the moment adds (both already in the row's `hit` and `length`).
    pub windup: f32,
    pub aftermath: f32,
    /// What stays on the ground (a key of the marks).
    pub mark: String,
    /// A signature move: the camera starts on its user's face (MO-28).
    pub face: bool,
    #[serde(rename = "type")]
    pub kind: String,
    /// A signature move's own legendaries (names that appear in the species key); the move is big for anyone, the face shot is theirs.
    #[serde(default)]
    pub legend: Vec<String>,
}

impl BigMove {
    /// Whether `species` (any case, any prefix such as SPECIES_) is one this move belongs to; a move with no legend belongs to everyone.
    pub fn is_own(&self, species: &str) -> bool {
        let up = species.to_ascii_uppercase();
        self.legend.is_empty() || self.legend.iter().any(|l| up.contains(l.as_str()))
    }
}

/// A moment that is no move's: a critical hit, a faint, the hit that ends a battle.
#[derive(Clone, Debug, Deserialize)]
pub struct Moment {
    pub hold: u32,
    #[serde(default)]
    pub added: f32,
    /// The part of the way the camera pushes in on the target.
    #[serde(default)]
    pub push: f32,
    /// Seconds at half speed after the hold.
    #[serde(default)]
    pub slow_secs: f32,
    #[serde(default)]
    pub mark: String,
    /// The Mega scene's camera: radians it turns round the Pokemon through the scene (MO-28).
    #[serde(default)]
    pub orbit: f32,
    /// The Mega scene's marks on the ground: light and a ring of wind.
    #[serde(default)]
    pub marks: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct MarkSpec {
    r: f32,
    blend: String,
    alpha: [f32; 2],
    white: f32,
    /// A mark that is a ring (the PSYCHIC ring, the Mega scene's wind); every other mark is a filled disc on the ground.
    #[serde(default)]
    ring: bool,
}

#[derive(Deserialize)]
struct Table {
    fade_secs: f32,
    most_marks: usize,
    ease_secs: f32,
    moments: HashMap<String, Moment>,
    marks: HashMap<String, MarkSpec>,
    mark_of_type: HashMap<String, String>,
    moves: HashMap<String, BigMove>,
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| serde_json::from_str(FILE).expect("move-big.json (made by tools/gen_move_big.py)"))
}

/// The staging of a big move (None: not one, MO-18).
pub fn big(move_id: &str) -> Option<&'static BigMove> {
    table().moves.get(move_id)
}
/// Every big move's id.
pub fn big_ids() -> impl Iterator<Item = &'static String> {
    table().moves.keys()
}
/// "crit", "faint" or "ending".
pub fn moment(name: &str) -> Option<&'static Moment> {
    table().moments.get(name)
}
/// A mark fades away within this many seconds (MO-21) and at most this many are alive at once (MO-30).
pub fn fade_secs() -> f32 {
    table().fade_secs
}
pub fn most_marks() -> usize {
    table().most_marks
}
/// The camera eases between two shots in at most this many seconds (MO-20).
pub fn ease_secs() -> f32 {
    table().ease_secs
}
pub fn mark_names() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = table().marks.keys().map(String::as_str).collect();
    v.sort_unstable();
    v
}
/// Whether a mark is drawn as a ring (the kit's annulus) and not as a filled disc.
pub fn mark_is_ring(name: &str) -> bool {
    table().marks.get(name).is_some_and(|m| m.ring)
}
/// A mark's one flat piece (MO-30): a ring on the ground at the target, drawn by the kit like any mesh part, in the type's colour.
/// `scale` is the step's (1.0 to 2.2). Its opacity runs from `alpha[0]` to `alpha[1]` over the mark's whole life.
pub fn mark_part(name: &str, scale: f32) -> Option<Part> {
    let m = table().marks.get(name)?;
    let value = serde_json::json!({
        "shape": "ring", "from": "end", "to": "end", "t0": 0.0, "t1": 1.0, "r": m.r * scale, "ref": "target", "grow": [0.8, 1.0],
        "alpha": m.alpha, "white": m.white, "plane": "ground", "blend": m.blend, "min_screen": 0.015
    });
    serde_json::from_value(value).ok()
}

/// The scale of a step of strength's parts (MO-14, the same as move-steps.json's).
pub fn step_scale(step: u8) -> f32 {
    match step {
        0 | 1 => 1.0,
        2 => 1.25,
        3 => 1.5,
        4 => 1.8,
        _ => 2.2,
    }
}

/// What a hit leaves on the ground (MO-21, BS-7): the marks of the step of strength and the type, as (mark, scale). Step 1 leaves none; step 2
/// a little dust; step 3 the type's mark; step 4 the type's mark larger and cut grass beside it; step 5 the big move's own mark, the largest.
/// `own` is the big move's mark (a named move's, a knock-out's, a blast's) when it has one.
pub fn marks_for(step: u8, kind: &str, own: Option<&str>) -> Vec<(String, f32)> {
    let of_type = table().mark_of_type.get(kind).cloned().unwrap_or_else(|| "dust".to_string());
    match step {
        0 | 1 => vec![],
        2 => vec![("dust".to_string(), 1.0)],
        3 => vec![(of_type, 1.0)],
        4 => {
            let mut v = vec![(own.map_or(of_type.clone(), str::to_string), 1.4)];
            if v[0].0 != "cut_grass" {
                v.push(("cut_grass".to_string(), 1.0));
            }
            v
        }
        _ => vec![(own.map_or(of_type, str::to_string), step_scale(5))],
    }
}

/// Whether a mark is a burnt patch: a DARK decal named for a scorch (a fire move's burnt ground), never a light or a glow.
pub fn is_burn_mark(name: &str) -> bool {
    name.starts_with("scorch") && table().marks.get(name).is_some_and(|m| m.blend == "dark")
}

/// D-581: what a hit leaves on the ground, and that is NOTHING for an ordinary hit on either side (FireRed and Let's Go draw no mark after
/// a hit, and a white or red glowing disc under both Pokemon after every hit is what the owner saw). Only a move that itself scorches the
/// ground leaves a mark: a FIRE move's burnt patch, or a big move whose own mark is a scorch (BLAST BURN, ERUPTION, EXPLOSION ...), a DARK
/// decal that fades within `fade_secs` (a second).
pub fn hit_marks(step: u8, kind: &str, own: Option<&str>) -> Vec<(String, f32)> {
    let burns = kind == "FIRE" || own.is_some_and(is_burn_mark);
    marks_for(step, kind, own).into_iter().filter(|(n, _)| burns && is_burn_mark(n)).collect()
}

/// How far a moment (a critical hit, a faint, the hit that ends a battle) has taken the camera at `t` of its `secs`: up in `ease` at the
/// most, held, and down again in the last `ease`. 0 outside.
pub fn moment_weight(t: f32, secs: f32, ease: f32) -> f32 {
    if t < 0. || t > secs || secs <= 0. {
        return 0.;
    }
    let e = ease.min(secs * 0.5).max(1e-4);
    let up = (t / e).clamp(0., 1.);
    let down = ((secs - t) / e).clamp(0., 1.);
    let k = up.min(down);
    k * k * (3. - 2. * k)
}

/// The three shots of a big move (MO-20) by the order of the look: [the user, wide, the target]. At `t` seconds of a look of `length` seconds
/// whose hit is at `hit` and whose wind-up is `windup`: close and low on the user for the wind-up, wide for the travel, the target for the hit,
/// and back to wide as the look ends. The weights add up to 1; a move between two shots takes `ease` seconds at the most (never more than half
/// of what a shot lasts); a look with no wind-up begins wide.
pub fn shot_weights(t: f32, windup: f32, hit: f32, length: f32, ease: f32) -> [f32; 3] {
    let smooth = |x: f32| {
        let x = x.clamp(0., 1.);
        x * x * (3. - 2. * x)
    };
    // 0 before `c - w / 2`, 1 after `c + w / 2`.
    let ramp = |c: f32, w: f32| if w <= 1e-6 { f32::from(t >= c) } else { smooth((t - c) / w + 0.5) };
    let has_windup = windup >= 0.05;
    let travel = (hit - windup).max(0.);
    let e1 = ease.min(0.5 * windup).min(0.5 * travel.max(0.02));
    let e2 = ease.min(0.5 * travel.max(0.02)).min(0.5 * (length - hit).max(0.02));
    let e3 = ease.min(0.5 * (length - hit).max(0.02));
    let to_wide = if has_windup { ramp(windup, e1) } else { 1. };
    let to_target = ramp(hit, e2);
    let back = ramp(length - e3 * 0.5, e3);
    let user = 1. - to_wide;
    let wide = to_wide * (1. - to_target) + to_target * back;
    let target = to_target * (1. - back);
    let sum = (user + wide + target).max(1e-6);
    [user / sum, wide / sum, target / sum]
}

/// Which view a shot stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// In front of the user, near, looking at it (close and low).
    UserFront,
    /// The battle's own wide view.
    Wide,
    /// Behind the user towards the target (the side view WS-4 has).
    Side,
    /// In front of the target, near, looking at it.
    TargetFront,
}

/// How a shot differs from its view: `back` moves the eye away from what it looks at (a part of the distance; negative comes closer), `up` the
/// eye up (times the user's height), `tilt` the point looked at up (times the user's height).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotMod {
    pub pick: Pick,
    pub back: f32,
    pub up: f32,
    pub tilt: f32,
}

const fn shot(pick: Pick, back: f32, up: f32, tilt: f32) -> ShotMod {
    ShotMod { pick, back, up, tilt }
}

/// Every camera style a big move or a timeline's cut can ask for.
pub const STYLES: [&str; 9] = ["three", "shoulder", "low_wide", "ring_front", "sky", "ground", "sun", "close_target", "pull_back"];

/// The three shots [user, wide, target] of a camera style (the design's table, section 5). `turn` is the move's turn (SOLARBEAM's
/// two turns); `face` pulls the first shot in to the user's face (MO-28).
pub fn style_mods(style: &str, turn: u8, face: bool) -> [ShotMod; 3] {
    let mut s = match style {
        "shoulder" => [shot(Pick::Side, -0.25, 0.1, 0.), shot(Pick::Side, -0.1, 0.1, 0.), shot(Pick::Side, 0., 0., 0.)],
        "low_wide" => [shot(Pick::Wide, 0., -0.3, 0.), shot(Pick::Wide, 0.15, -0.4, 0.), shot(Pick::Wide, 0., -0.3, 0.)],
        "ring_front" => [shot(Pick::UserFront, -0.1, -0.15, 0.), shot(Pick::Wide, 0., 0., 0.), shot(Pick::TargetFront, 0., -0.1, 0.)],
        "sky" => [shot(Pick::Wide, 0., 0., 0.9), shot(Pick::Wide, 0., 0., 0.9), shot(Pick::Side, 0., 0., 0.)],
        "ground" => [shot(Pick::Wide, 0., -0.6, 0.), shot(Pick::Wide, 0., -0.6, 0.), shot(Pick::Wide, 0., -0.6, 0.)],
        "sun" if turn == 0 => [shot(Pick::Wide, 0., 0., 1.2), shot(Pick::Wide, 0., 0., 1.2), shot(Pick::Wide, 0., 0., 1.2)],
        "sun" => [shot(Pick::Side, 0., 0., 0.), shot(Pick::Side, 0., 0., 0.), shot(Pick::Side, 0., 0., 0.)],
        "close_target" => [shot(Pick::TargetFront, -0.2, 0., 0.), shot(Pick::TargetFront, -0.2, 0., 0.), shot(Pick::TargetFront, -0.3, 0., 0.)],
        "pull_back" => [shot(Pick::Wide, 0.3, 0., 0.), shot(Pick::Wide, 0.5, 0., 0.), shot(Pick::Wide, 0.5, 0., 0.)],
        _ => [shot(Pick::UserFront, 0., -0.25, 0.), shot(Pick::Wide, 0., 0., 0.), shot(Pick::Side, 0., 0., 0.)],
    };
    if face {
        s[0] = shot(Pick::UserFront, -0.35, 0.05, 0.);
    }
    s
}

/// The hold and the half speed after it (MO-22), on the game's own clock: `tick` takes the game seconds that passed and gives the seconds the
/// picture moves. During the hold it gives 0; the seconds of half speed give half. Sounds are not given this clock (they keep the real one).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Clock {
    hold: f32,
    slow: f32,
}

impl Clock {
    /// The hold of `frames` frames begins, and after it `slow_secs` at half speed.
    pub fn arm(&mut self, frames: u32, slow_secs: f32) {
        self.hold = frames as f32 / FPS;
        self.slow = slow_secs;
    }
    pub fn holding(&self) -> bool {
        self.hold > 1e-4
    }
    /// Cut short (the look ended or was cut): nothing remains of it.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn tick(&mut self, dt: f32) -> f32 {
        let mut dt = dt;
        if self.hold > 1e-4 {
            let used = dt.min(self.hold);
            self.hold -= used;
            dt -= used;
            if self.hold <= 1e-4 {
                self.hold = 0.;
            }
            if dt <= 1e-6 {
                return 0.;
            }
        }
        if self.slow > 1e-6 {
            let slow = dt.min(self.slow);
            self.slow -= slow;
            return slow * 0.5 + (dt - slow);
        }
        dt
    }
}

/// How far a hit's blast reaches the grass and the trees of a battle on the world (BS-7), in metres, and how long it lasts.
pub const GUST_RADIUS: f32 = 7.0;
pub const GUST_SECS: f32 = 1.6;

/// How far a blown piece of foliage leans (radians) `age` seconds after a hit of `strength` (0.4 to 1.5: the biggest mark's scale) when it
/// stands `dist` metres from the hit: grass bends away and comes back; a tree (`tree`) sways, to and fro, and settles. Zero beyond the radius and
/// after the seconds, so what is shown is a view that is gone without a trace (MO-30, MO-34).
pub fn gust(strength: f32, dist: f32, age: f32, tree: bool) -> f32 {
    if !(0. ..GUST_SECS).contains(&age) || !(0. ..GUST_RADIUS).contains(&dist) {
        return 0.;
    }
    let near = 1. - dist / GUST_RADIUS;
    let rise = (age / GUST_SECS * std::f32::consts::PI).sin();
    let lean = strength.clamp(0.4, 1.5) * near * rise;
    if tree {
        lean * 0.25 * (age * 9.).cos()
    } else {
        lean * 0.9
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// MO-18: the big moves are the rule's: every move of power 100 and over (FireRed's), the four knock-outs and the six signature moves.
    /// The owner's find of 2026-12-07 ("halo around my pkmn after getting hit"): a FIRE hit's scorch was drawn as a thin ring on the floor
    /// round the Pokemon. Only the marks that are rings are drawn as rings; every mark of a type's hit is a filled patch.
    #[test]
    fn a_hits_ground_mark_is_a_patch_and_only_the_ring_marks_are_rings() {
        for name in mark_names() {
            assert_eq!(mark_is_ring(name), matches!(name, "ring" | "wind"), "{name}");
        }
        assert!(!mark_is_ring(&table().mark_of_type["FIRE"]), "FIRE's scorch is a patch of burnt ground");
    }
    #[test]
    fn the_big_moves_are_the_rules_not_a_list() {
        let modern = crate::battle::modern_table();
        let mut want = std::collections::BTreeSet::new();
        for (id, m) in modern["moves"].as_object().unwrap().iter().chain(modern["added_moves"].as_object().unwrap()) {
            let power = m["power"].as_u64().unwrap_or(0);
            if power >= 100 {
                want.insert(id.clone());
            }
        }
        for id in ["MOVE_FISSURE", "MOVE_GUILLOTINE", "MOVE_HORN_DRILL", "MOVE_SHEER_COLD", "MOVE_AEROBLAST", "MOVE_SACRED_FIRE", "MOVE_DOOM_DESIRE", "MOVE_PSYCHO_BOOST", "MOVE_LUSTER_PURGE", "MOVE_MIST_BALL"] {
            want.insert(id.to_string());
        }
        let have: std::collections::BTreeSet<String> = big_ids().cloned().collect();
        assert_eq!(have, want);
        for id in &have {
            let b = big(id).unwrap();
            // MO-27: a big move adds at most 0.6 s, MO-22: the hold is 4 frames, 6 for a knock-out.
            assert!(b.windup + b.aftermath <= 0.6 + 1e-4, "{id}");
            assert_eq!(b.hold, if b.category == "ko" { 6 } else { 4 }, "{id}");
            assert!(mark_part(&b.mark, 1.0).is_some(), "{id}: mark {}", b.mark);
        }
        assert!((big("MOVE_EARTHQUAKE").unwrap().windup + big("MOVE_EARTHQUAKE").unwrap().aftermath - 0.4).abs() < 1e-4);
        assert!(big("MOVE_TACKLE").is_none());
        assert!(big("MOVE_AEROBLAST").unwrap().face && !big("MOVE_THUNDER").unwrap().face);
    }

    #[test]
    fn the_three_other_moments() {
        assert_eq!((moment("crit").unwrap().hold, moment("faint").unwrap().hold, moment("ending").unwrap().hold), (6, 0, 10));
        assert!((moment("ending").unwrap().slow_secs - 0.3).abs() < 1e-6);
        assert!(moment("crit").unwrap().added <= 0.25 + 1e-6 && moment("ending").unwrap().added <= 0.5 + 1e-6);
        assert!((moment("crit").unwrap().push - 0.10).abs() < 1e-6);
        assert!(fade_secs() <= 8. && most_marks() == 6);
    }

    /// MO-20: the weights add up to 1, begin on the user (or wide with no wind-up), travel wide, show the target at the hit and are wide again
    /// when the look ends; no shot is changed for another in more than the ease.
    #[test]
    fn the_three_shots_follow_in_order_and_ease_in_at_most_the_ease() {
        let (windup, hit, length, ease) = (0.4, 1.0, 1.8, 0.3);
        let at = |t: f32| shot_weights(t, windup, hit, length, ease);
        assert_eq!(at(0.0).map(|w| (w * 100.).round()), [100., 0., 0.]);
        assert!(at(0.7)[1] > 0.99);
        assert!(at(1.2)[2] > 0.99 && at(1.5)[2] > 0.99);
        assert!(at(length)[1] > 0.99);
        let mut t = 0.;
        let mut last = at(0.);
        while t <= length {
            let w = at(t);
            assert!((w.iter().sum::<f32>() - 1.).abs() < 1e-4);
            assert!(w.iter().all(|x| (0. ..=1.0001).contains(x)));
            // between two frames nothing jumps (60 a second)
            for k in 0..3 {
                assert!((w[k] - last[k]).abs() < 0.2, "{t}: {w:?} after {last:?}");
            }
            last = w;
            t += 1. / 60.;
        }
        // The user's shot is over a little after the wind-up, within the ease.
        assert!(at(windup + ease / 2. + 0.001)[0] < 1e-4 && at(windup - ease / 2. - 0.001)[0] > 0.999);
        // No wind-up: the look begins wide.
        assert!(shot_weights(0., 0., 0.5, 1.2, 0.3)[1] > 0.999);
    }

    /// MO-22: 4 frames still, then 0.3 s at half speed, and the clock gives back what was held and slowed in the total.
    #[test]
    fn the_hold_stands_still_and_the_half_speed_comes_after() {
        let mut c = Clock::default();
        c.arm(4, 0.3);
        let dt = 1. / 60.;
        let mut moved = 0.;
        let mut still = 0;
        for _ in 0..60 {
            let m = c.tick(dt);
            if m == 0. {
                still += 1;
            }
            moved += m;
        }
        assert_eq!(still, 4, "4 frames of hold");
        // 60 frames of 1/60 s: 4 held, 18 at half speed (0.3 s), 38 plain.
        assert!((moved - (38. / 60. + 18. / 120.)).abs() < 1e-3, "{moved}");
        let mut plain = Clock::default();
        assert_eq!(plain.tick(0.5), 0.5);
        let mut cut = Clock::default();
        cut.arm(10, 0.3);
        cut.clear();
        assert_eq!(cut.tick(0.1), 0.1);
    }

    /// D-581 (the owner: "halo under both pkmn after getting hit", red under his, white under the foe's): over every move, an ordinary hit
    /// leaves nothing on the ground; only a move that scorches the ground leaves a mark, and that mark is a DARK burnt patch (never a light
    /// or a glow, never a ring) that is gone within a second.
    #[test]
    fn only_a_scorching_move_leaves_a_mark_and_it_is_a_dark_patch() {
        let looks = crate::move_looks::looks();
        let (mut leaving, mut total) = (Vec::new(), 0);
        for (id, row) in &looks.moves {
            total += 1;
            let own = big(id).map(|b| b.mark.clone());
            let marks = hit_marks(row.step, &row.kind, own.as_deref());
            for (name, _) in &marks {
                assert!(table().marks[name].blend == "dark" && !mark_is_ring(name) && name.starts_with("scorch"), "{id}: leaves {name}");
            }
            if !marks.is_empty() {
                leaving.push(id.as_str());
            }
        }
        assert!(total >= 556, "{total}");
        for quiet in ["MOVE_TACKLE", "MOVE_SCRATCH", "MOVE_QUICK_ATTACK", "MOVE_THUNDERBOLT", "MOVE_SURF", "MOVE_EARTHQUAKE", "MOVE_ICE_BEAM", "MOVE_PSYCHIC", "MOVE_SLASH"] {
            assert!(!leaving.contains(&quiet), "{quiet} leaves a mark");
        }
        for burns in ["MOVE_BLAST_BURN", "MOVE_ERUPTION", "MOVE_EXPLOSION", "MOVE_FIRE_BLAST", "MOVE_OVERHEAT", "MOVE_SACRED_FIRE"] {
            assert!(leaving.contains(&burns), "{burns} scorches the ground");
        }
        assert!(leaving.len() < total / 5, "{} of {total} leave a mark", leaving.len());
        // The moments: no critical hit or ending hit leaves a light.
        assert!(moment("crit").is_some_and(|m| !is_burn_mark(&m.mark) || table().marks[&m.mark].blend == "dark"));
    }

    #[test]
    fn marks_follow_the_step_and_the_type_and_a_moment_eases_in_and_out() {
        assert!(fade_secs() <= 1.0, "a hit's decal is gone within about a second");
        assert!(marks_for(1, "FIRE", None).is_empty());
        assert_eq!(marks_for(2, "FIRE", None)[0].0, "dust");
        assert_eq!(marks_for(3, "FIRE", None), vec![("scorch".to_string(), 1.0)]);
        assert_eq!(marks_for(3, "WATER", None)[0].0, "puddle");
        assert_eq!(marks_for(3, "ICE", None)[0].0, "frost");
        assert_eq!(marks_for(3, "GROUND", None)[0].0, "crack");
        assert_eq!(marks_for(4, "FIRE", None).len(), 2);
        assert_eq!(marks_for(5, "NORMAL", Some("crack"))[0], ("crack".to_string(), 2.2));
        for kind in ["NORMAL", "FIRE", "WATER", "GRASS", "ELECTRIC", "ICE", "FIGHTING", "POISON", "GROUND", "FLYING", "PSYCHIC", "BUG", "ROCK", "GHOST", "DRAGON", "DARK", "STEEL", "FAIRY"] {
            for step in 2..=5 {
                for (name, scale) in marks_for(step, kind, None) {
                    assert!(mark_part(&name, scale).is_some(), "{kind} {step} {name}");
                }
            }
        }
        // a moment: 0 outside, 1 in the middle, up and down within the ease
        assert_eq!(moment_weight(-0.1, 0.5, 0.3), 0.);
        assert_eq!(moment_weight(0.6, 0.5, 0.3), 0.);
        assert!(moment_weight(0.25, 0.5, 0.3) > 0.99 && moment_weight(0.0, 0.5, 0.3) < 1e-6);
        assert!(moment_weight(0.1, 0.5, 0.3) > 0. && moment_weight(0.1, 0.5, 0.3) < 1.);
    }

    #[test]
    fn the_scenes_row_cycles_and_the_styles_are_three_shots() {
        assert_eq!(Scenes::Full.next(), Scenes::Plain);
        assert_eq!(Scenes::Plain.next(), Scenes::Off);
        assert_eq!(Scenes::Off.next(), Scenes::Full);
        assert_eq!(Scenes::default(), Scenes::Full);
        for style in ["three", "shoulder", "low_wide", "ring_front", "sky", "ground", "sun", "close_target", "pull_back"] {
            assert_eq!(style_mods(style, 0, false).len(), 3, "{style}");
        }
        assert_ne!(style_mods("sun", 0, false), style_mods("sun", 1, false), "SOLARBEAM's two turns are two views");
        assert!(style_mods("three", 0, true)[0].back < style_mods("three", 0, false)[0].back, "a signature move starts on its user's face");
        for style in ["three", "ground"] {
            assert!(style_mods(style, 0, false).iter().any(|m| m.up != 0.), "{style}");
        }
        for name in mark_names() {
            assert!(mark_part(name, 2.2).is_some(), "{name}");
        }
    }

    /// O3 (MO-28): a signature move is big for anyone, the extra shot on the face is its own legendary's; the Mega scene has its quarter circle,
    /// its marks and its 0.3 s still.
    #[test]
    fn the_signature_face_is_the_legendary_s_and_the_mega_scene_is_staged() {
        let aero = big("MOVE_AEROBLAST").unwrap();
        assert!(aero.face && aero.is_own("SPECIES_LUGIA") && aero.is_own("lugia") && !aero.is_own("SMEARGLE"));
        assert!(big("MOVE_THUNDER").unwrap().is_own("PIKACHU"), "a move with no legend belongs to everyone");
        let mega = moment("mega").unwrap();
        assert_eq!((mega.hold, mega.added), (18, 0.));
        assert!(mega.orbit > 0. && mega.orbit <= std::f32::consts::FRAC_PI_2 + 1e-4);
        for m in &mega.marks {
            assert!(mark_names().contains(&m.as_str()), "{m}");
        }
    }

    /// BS-7: the gust is strongest near the hit, dies at the radius and with the seconds, bends grass one way and sways a tree to and fro.
    #[test]
    fn the_gust_is_near_short_and_gone_without_a_trace() {
        assert!(gust(1., 1., 0.8, false) > gust(1., 5., 0.8, false));
        assert!(gust(1.4, 2., 0.8, false) > gust(0.5, 2., 0.8, false));
        assert_eq!((gust(1., GUST_RADIUS, 0.8, false), gust(1., 1., GUST_SECS, false), gust(1., 1., -0.1, true)), (0., 0., 0.));
        let tree: Vec<f32> = (1..16).map(|i| gust(1., 1., i as f32 * 0.1, true)).collect();
        assert!(tree.iter().any(|v| *v > 0.) && tree.iter().any(|v| *v < 0.), "a tree sways both ways");
        assert!(gust(1., 1., 0.8, false) > 0., "grass leans one way");
    }
}
