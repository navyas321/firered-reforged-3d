//! A Pokemon that follows you (design POKEMON-follower-summary-and-moves.md section 4, FP-1 to FP-15; owner 2026-11-29: "add a design
//! for a follower pokemon. You can choose which one follows from this menu."). Everything here is the rule, with no window: who follows
//! (`choose`, `who`), where it walks (`Trail`: one tile behind the player along the way he went, so it is never in a wall and never
//! blocks anything, because it is no obstacle to the game at all), when it is put away (`hidden`, one table) and what it says (`talk_line`).
//! The field draws it (follow_field.rs, models.rs `Role::Follower`) with Let's Go's own walking clips and model size.
use crate::core::Pokemon;
use crate::gait;

/// How far behind the player it walks, in tiles of the path he took (FP-3: "a step behind you along the way you went").
pub const GAP: f32 = 1.0;
/// A step of the head larger than this between two looks, with no map seam crossed, is a warp: the trail starts again there.
const RESET: f32 = 3.0;
/// Two path points closer than this are one (the head moves a little each frame; the path keeps a point every so often).
const STEP: f32 = 0.05;
/// A doorway is two tiles high: a Pokemon whose model is taller goes into its ball indoors (FP-6).
pub const DOORWAY: f32 = 2.0;
/// How high a follower that hops (no walking clip) lifts at the middle of each tile.
pub const HOP: f32 = 0.18;

/// One point of the path the player walked, with how much of its way the piece arriving at it counts for (1 for a walk, one half for
/// a ledge jump: its two tiles are one of the way, so the follower stands where RED took off when he lands, and jumps after him).
#[derive(Clone, Copy, Debug)]
struct Point {
    at: [f32; 2],
    weight: f32,
}

/// The way the player went, and where the Pokemon behind him is on it.
#[derive(Clone, Debug)]
pub struct Trail {
    map: String,
    points: Vec<Point>,
    /// Where the follower stands now, its heading, how high a jump lifts it, and the way it has gone in all (for a hop's rhythm).
    at: [f32; 2],
    facing: [f32; 2],
    lift: f32,
    gone: f32,
    moved: bool,
}

impl Default for Trail {
    fn default() -> Self {
        Self { map: String::new(), points: Vec::new(), at: [0.; 2], facing: [0., 1.], lift: 0., gone: 0., moved: false }
    }
}

fn gap_between(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Trail {
    /// The map the trail is on.
    pub fn map(&self) -> &str {
        &self.map
    }
    /// Where the Pokemon stands (map tiles, a cell's centre is its whole coordinates).
    pub fn at(&self) -> [f32; 2] {
        self.at
    }
    /// The way it is turned (a unit vector, x then z); south until it has walked.
    pub fn facing(&self) -> [f32; 2] {
        self.facing
    }
    /// How high a ledge jump has lifted it, metres.
    pub fn lift(&self) -> f32 {
        self.lift
    }
    /// It moved since the last look: its walking clip plays.
    pub fn moving(&self) -> bool {
        self.moved
    }
    /// The way it has gone since the trail began, in tiles (a hop's rhythm: one hop a tile).
    pub fn gone(&self) -> f32 {
        self.gone
    }
    /// The trail starts again at `at` on `map`: the Pokemon stands where the player does and walks out behind him.
    pub fn reset(&mut self, map: &str, at: [f32; 2]) {
        *self = Self { map: map.into(), points: vec![Point { at, weight: 1. }], at, facing: self.facing, lift: 0., gone: 0., moved: false };
    }
    /// Where the player was at the last look (the head of the trail).
    pub fn head(&self) -> Option<[f32; 2]> {
        self.points.last().map(|p| p.at)
    }
    /// One look at the player: he is at `head` on `map` (`jumping`: in a ledge jump). When the map is another one, `seam` says how the player
    /// went there: `Some(by)` over a map's edge into the next map (`by` is how far the new map's coordinates are from the old one's: the
    /// trail is carried over by it and the Pokemon walks on across), `None` through a door, stairs or a script's warp (the trail starts
    /// again at the player).
    pub fn observe(&mut self, map: &str, head: [f32; 2], jumping: bool, seam: Option<[f32; 2]>) {
        let Some(last) = self.points.last().map(|p| p.at) else {
            self.reset(map, head);
            return;
        };
        if self.map != map {
            match seam {
                Some(by) => {
                    // Every point of the way moves into the new map's coordinates.
                    for p in &mut self.points {
                        p.at = [p.at[0] + by[0], p.at[1] + by[1]];
                    }
                    self.map = map.into();
                }
                None => {
                    self.reset(map, head);
                    return;
                }
            }
        } else if gap_between(last, head) > RESET {
            self.reset(map, head);
            return;
        }
        let weight = if jumping { 0.5 } else { 1. };
        let n = self.points.len();
        if n >= 2 && gap_between(self.points[n - 2].at, head) < STEP && (self.points[n - 1].weight - weight).abs() < f32::EPSILON {
            self.points[n - 1].at = head;
        } else {
            self.points.push(Point { at: head, weight });
        }
        self.settle();
    }

    /// Works out where the Pokemon is: `GAP` of the way back from the head, and drops the way behind it.
    fn settle(&mut self) {
        let before = self.at;
        let mut need = GAP;
        let mut found = None;
        for i in (1..self.points.len()).rev() {
            let (a, b) = (self.points[i - 1].at, self.points[i].at);
            let counts = gap_between(a, b) * self.points[i].weight;
            if counts >= need && counts > 0. {
                found = Some((i, 1. - need / counts));
                break;
            }
            need -= counts;
        }
        match found {
            Some((i, f)) => {
                let (a, b) = (self.points[i - 1].at, self.points[i].at);
                self.at = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
                let len = gap_between(a, b);
                if len > 0. {
                    self.facing = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
                }
                self.lift = if self.points[i].weight < 1. { crate::jump_rise(true, f) } else { 0. };
                self.points.drain(..i - 1);
            }
            // Not a whole step of way yet (just started, or just warped): it stands at the oldest point, under him.
            None => {
                self.at = self.points[0].at;
                self.lift = 0.;
            }
        }
        let moved_by = gap_between(before, self.at);
        self.moved = moved_by > 1e-4;
        if self.moved {
            self.gone += moved_by;
        }
    }
}

/// FP-2: the party Pokemon that follows (the one the player chose), by the Pokemon itself.
pub fn who(party: &[Pokemon]) -> Option<usize> {
    party.iter().position(|m| m.follows && m.species != 0)
}

/// The result of FOLLOW or WALK ALONE on a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chosen {
    Follows,
    WalksAlone,
}

/// FP-1, FP-2: FOLLOW on the Pokemon in `slot`: it follows and nobody else does; on the one already following (WALK ALONE) nobody
/// follows. None when there is no Pokemon in that place.
pub fn choose(party: &mut [Pokemon], slot: usize) -> Option<Chosen> {
    let was = party.get(slot).filter(|m| m.species != 0)?.follows;
    for m in party.iter_mut() {
        m.follows = false;
    }
    party[slot].follows = !was;
    Some(if was { Chosen::WalksAlone } else { Chosen::Follows })
}

/// Why the Pokemon is not drawn beside the player now, in the order the table below asks (None when it is).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hidden {
    /// Under FireRed original nobody follows.
    RuleOff,
    NobodyChosen,
    /// FP-11: fainted, it does not follow until it is healed.
    Fainted,
    /// FP-14: its model is not installed.
    NoModel,
    /// FP-6: taller than a doorway, indoors.
    TooTallIndoors,
    /// FP-7: on a bicycle or mount whose pace its run cannot keep.
    CannotKeepUp,
    /// FP-8: the story moves the player by script.
    Scene,
    /// In a battle the field is not drawn.
    Battle,
}

/// What decides whether it is drawn: the one table every case goes through.
#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    pub rule: bool,
    pub mon: Option<&'a Pokemon>,
    pub model: bool,
    /// The model's height in tiles and whether the player stands inside a building.
    pub height: f32,
    pub inside: bool,
    /// Ticks a tile takes on the mount the player rides, and the model's stride speeds [Idle, Walk, Run]: None on foot.
    pub mount: Option<(u8, [f32; 3])>,
    pub scripted: bool,
    pub battle: bool,
}

/// FP-6: a Pokemon taller than a doorway does not come into a building.
pub fn too_tall_indoors(height: f32, inside: bool) -> bool {
    inside && height > DOORWAY
}

/// FP-7: whether its run keeps up with a mount that takes `ticks` ticks a tile: the run clip, at a rate it plays well at.
pub fn keeps_up(stride: [f32; 3], ticks: u8) -> bool {
    let c = gait::choose(stride, gait::step_pace(1., u16::from(ticks)));
    c.clip == 2 && !c.listed
}

pub fn hidden(s: &Scene) -> Option<Hidden> {
    if !s.rule {
        Some(Hidden::RuleOff)
    } else if s.mon.is_none() {
        Some(Hidden::NobodyChosen)
    } else if s.mon.is_some_and(|m| m.hp == 0) {
        Some(Hidden::Fainted)
    } else if !s.model {
        Some(Hidden::NoModel)
    } else if too_tall_indoors(s.height, s.inside) {
        Some(Hidden::TooTallIndoors)
    } else if s.mount.is_some_and(|(ticks, stride)| !keeps_up(stride, ticks)) {
        Some(Hidden::CannotKeepUp)
    } else if s.scripted {
        Some(Hidden::Scene)
    } else if s.battle {
        Some(Hidden::Battle)
    } else {
        None
    }
}

/// How long the Pokemon stays put away after a script last moved the player (seconds): a scene's steps with pauses between them are one scene.
pub const SCENE_HOLD: f32 = 0.6;

/// FP-8: whether a script is moving the player now, and how much of the scene's hold is left. The scene is the script's own steps after
/// it took control: the step the player's own walk finishes on the frame the script locks him (a picked-up item ball, a sign, a person)
/// is not one of them, so the Pokemon beside him stays where it is and is not blinked away (C22: the BUTTERFREE of an item pickup).
pub fn scene_hold(locked: bool, was_locked: bool, moved: bool, hold: f32, dt: f32) -> (bool, f32) {
    let hold = if locked && was_locked && moved { SCENE_HOLD } else { (hold - dt).max(0.) };
    (locked && hold > 0., hold)
}

/// Whether a battle puts the Pokemon away now. The lead stands on the field through the battle's swirl and white-out (they are drawn over the
/// field) and goes under the white; any other goes back into its ball as the battle begins. `integrated`: a world battle; `directing`: its
/// director has begun; `over_field`: the swirl and white-out are still drawn over the field.
pub fn battle_hides(active: bool, integrated: bool, directing: bool, over_field: bool, recalled: bool) -> bool {
    active && (recalled || !(integrated && (!directing || over_field)))
}

/// Seconds it takes to come out of, or go back into, its ball in the field (Let's Go: a short grow out of red light, a short shrink back).
pub const BALL_SECS: f32 = 0.35;

/// One look at how far out of its ball it is (0 in, 1 out): it grows while it should be drawn and shrinks while it should not.
pub fn out_of_ball(level: f32, drawn: bool, dt: f32) -> f32 {
    (level + if drawn { dt } else { -dt } / BALL_SECS).clamp(0., 1.)
}

/// How a battle's start treats the Pokemon beside the player: the one that leads (it fights first) walks in with no ball; any other is
/// recalled into its ball first, and the lead is thrown as usual. `out`: it stands beside the player now; `lead`: the party slot that
/// goes first; `follower`: the slot that follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entrance {
    /// No follower beside him: the lead comes out of its ball.
    Thrown,
    /// The follower is the lead: it walks into place, no ball.
    WalksIn,
    /// The follower is not the lead: it goes back into its ball, and the lead is thrown.
    Recalled,
}

pub fn entrance(out: bool, follower: Option<usize>, lead: usize) -> Entrance {
    match follower {
        Some(f) if out && f == lead => Entrance::WalksIn,
        Some(_) if out => Entrance::Recalled,
        _ => Entrance::Thrown,
    }
}

/// FP-9: what it does when the player talks to it (A, facing it), by how close they are: five lines in FireRed's plain style.
pub fn talk_line(name: &str, friendship: u8) -> String {
    match friendship {
        0..=49 => format!("{name} is looking away from you."),
        50..=99 => format!("{name} is watching where it steps."),
        100..=149 => format!("{name} is looking around."),
        150..=219 => format!("{name} is looking around happily."),
        _ => format!("{name} is staying close to you!"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_mon() -> Pokemon {
        Pokemon {
            species: 7, personality: 1, ot_id: 1, experience: 0, level: 5, ivs: [0; 6], evs: [0; 6], stats: [20; 6], hp: 20, moves: [33, 0, 0, 0], pp: [35, 0, 0, 0],
            pp_bonuses: 0, friendship: 70, ability_num: 0, held_item: 0, status: 0, poke_ball: 4, nickname: None, ot_name: None, owed_moves: Vec::new(),
            forgotten: Vec::new(), form: 0, met_place: None, follows: false, size: crate::size::average(), pokerus: 0, conditions: [0; 5], is_egg: false,
        }
    }

    #[test]
    fn an_item_pickup_never_blinks_the_follower_away_but_a_scene_still_does() {
        // The pickup: the script locks the player on the frame his own step lands (he "moved" that frame), then he stands.
        let (mut hold, mut was) = (0., false);
        let mut hidden = false;
        for (locked, moved) in [(false, true), (true, true), (true, false), (true, false), (true, false), (false, false)] {
            let (scripted, h) = scene_hold(locked, was, moved, hold, 0.016);
            hold = h;
            was = locked;
            hidden |= scripted;
        }
        assert!(!hidden, "no frame of an item pickup hides it");
        // A scene: the script walks him after it took control.
        let (mut hold, mut was, mut hid) = (0., false, false);
        for (locked, moved) in [(true, false), (true, true), (true, true)] {
            let (scripted, h) = scene_hold(locked, was, moved, hold, 0.016);
            (hold, was) = (h, locked);
            hid |= scripted;
        }
        assert!(hid, "a script that moves him still puts it away");
    }

    #[test]
    fn the_follower_is_never_hidden_through_a_battle_s_start_until_the_white() {
        // The lead: no battle, the battle begun but not directed, the swirl over the field: drawn every frame; under the white: put away.
        for (active, directing, over_field) in [(false, false, false), (true, false, false), (true, true, true), (true, true, true)] {
            assert!(!battle_hides(active, true, directing, over_field, false), "{active} {directing} {over_field}");
        }
        assert!(battle_hides(true, true, true, false, false), "under the white it goes");
        // Another follower is recalled the moment the battle begins; a panel battle (no world) hides as always.
        assert!(battle_hides(true, true, false, false, true));
        assert!(battle_hides(true, false, false, false, false));
    }

    #[test]
    fn the_lead_walks_in_and_another_is_recalled() {
        assert_eq!(entrance(true, Some(0), 0), Entrance::WalksIn);
        assert_eq!(entrance(true, Some(2), 0), Entrance::Recalled);
        assert_eq!(entrance(false, Some(0), 0), Entrance::Thrown, "put away already: thrown as usual");
        assert_eq!(entrance(true, None, 0), Entrance::Thrown);
        assert_eq!(out_of_ball(0., true, BALL_SECS), 1.);
        assert_eq!(out_of_ball(1., false, BALL_SECS / 2.), 0.5);
    }

    fn walk(trail: &mut Trail, from: [f32; 2], to: [f32; 2], jump: bool) {
        // 16 frames a tile, as the game draws a step.
        let n = (gap_between(from, to).ceil() as usize).max(1) * 16;
        for i in 1..=n {
            let f = i as f32 / n as f32;
            trail.observe("a", [from[0] + (to[0] - from[0]) * f, from[1] + (to[1] - from[1]) * f], jump, None);
        }
    }

    #[test]
    fn it_stands_on_the_tile_he_left_after_each_step_and_turns_corners_on_his_path() {
        let mut t = Trail::default();
        t.reset("a", [5., 5.]);
        assert_eq!(t.at(), [5., 5.], "under him until he has walked a tile");
        walk(&mut t, [5., 5.], [5., 4.], false);
        assert!((gap_between(t.at(), [5., 5.])) < 1e-3, "{:?}", t.at());
        walk(&mut t, [5., 4.], [5., 3.], false);
        assert!((gap_between(t.at(), [5., 4.])) < 1e-3);
        walk(&mut t, [5., 3.], [6., 3.], false);
        assert!((gap_between(t.at(), [5., 3.])) < 1e-3, "the corner cell, not a cut across it: {:?}", t.at());
        assert!(t.moving());
        assert_eq!(t.facing(), [1., 0.], "turned the way it walks");
    }

    #[test]
    fn a_ledge_jump_is_one_tile_of_the_way_and_the_follower_jumps_after_him() {
        let mut t = Trail::default();
        t.reset("a", [5., 5.]);
        walk(&mut t, [5., 5.], [5., 6.], false);
        walk(&mut t, [5., 6.], [5., 8.], true);
        assert!(gap_between(t.at(), [5., 6.]) < 1e-3, "on the cell he took off from, not in the air: {:?}", t.at());
        walk(&mut t, [5., 8.], [5., 9.], false);
        assert!(gap_between(t.at(), [5., 8.]) < 1e-3, "landed where he did: {:?}", t.at());
    }

    #[test]
    fn a_door_starts_it_at_the_player_and_a_map_edge_carries_it_across() {
        let mut t = Trail::default();
        t.reset("a", [5., 5.]);
        walk(&mut t, [5., 5.], [5., 4.], false);
        t.observe("b", [2., 2.], false, None);
        assert_eq!((t.map(), t.at()), ("b", [2., 2.]), "a door: it comes through with him");
        let mut t = Trail::default();
        t.reset("a", [5., 1.]);
        walk(&mut t, [5., 1.], [5., 0.], false);
        // North over the edge into the map above: the cell beyond the edge, (5, -1), is that map's (7, 19).
        t.observe("b", [7., 19.], false, Some([2., 20.]));
        assert_eq!(t.map(), "b");
        assert!(gap_between(t.at(), [7., 20.]) < 1e-3, "the cell he left, in the new map's coordinates: {:?}", t.at());
    }

    #[test]
    fn choosing_is_by_the_pokemon_and_walking_alone_clears_it() {
        let mon = |species| Pokemon { species, ..a_mon() };
        let mut party = vec![mon(7), mon(25), mon(1)];
        assert_eq!(who(&party), None, "nobody follows until the player chooses");
        assert_eq!(choose(&mut party, 1), Some(Chosen::Follows));
        party.swap(0, 1);
        assert_eq!(who(&party), Some(0), "reordering the team changes nothing: it is the Pokemon");
        assert_eq!(choose(&mut party, 2), Some(Chosen::Follows));
        assert_eq!(party.iter().filter(|m| m.follows).count(), 1, "one at a time");
        assert_eq!(choose(&mut party, 2), Some(Chosen::WalksAlone));
        assert_eq!(who(&party), None);
    }

    #[test]
    fn the_table_puts_it_away_for_each_reason_and_for_none_else() {
        let mut mon = a_mon();
        mon.hp = 20;
        let base = Scene { rule: true, mon: Some(&mon), model: true, height: 0.5, inside: false, mount: None, scripted: false, battle: false };
        assert_eq!(hidden(&base), None);
        assert_eq!(hidden(&Scene { rule: false, ..base }), Some(Hidden::RuleOff));
        assert_eq!(hidden(&Scene { mon: None, ..base }), Some(Hidden::NobodyChosen));
        assert_eq!(hidden(&Scene { model: false, ..base }), Some(Hidden::NoModel));
        assert_eq!(hidden(&Scene { height: 2.2, inside: true, ..base }), Some(Hidden::TooTallIndoors));
        assert_eq!(hidden(&Scene { height: 2.2, inside: false, ..base }), None, "out again outside");
        assert_eq!(hidden(&Scene { scripted: true, ..base }), Some(Hidden::Scene));
        // A mount: a run made for 3 tiles a second keeps up with 8 ticks a tile (7.5 a second) and not with the bicycle's 6 (10 a second).
        assert_eq!(hidden(&Scene { mount: Some((8, [1., 1., 3.])), ..base }), None);
        assert_eq!(hidden(&Scene { mount: Some((6, [1., 1., 3.])), ..base }), Some(Hidden::CannotKeepUp));
        assert_eq!(hidden(&Scene { mount: Some((8, [0.; 3])), ..base }), Some(Hidden::CannotKeepUp), "no run clip: it waits in its ball");
        let fainted = Pokemon { hp: 0, ..mon.clone() };
        assert_eq!(hidden(&Scene { mon: Some(&fainted), ..base }), Some(Hidden::Fainted));
    }
}
