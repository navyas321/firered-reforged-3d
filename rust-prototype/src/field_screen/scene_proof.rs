//! Every story scene played without the game window: the scene's own start (`--scene`), the field's own path, A on messages, YES to a
//! question and NO to a nickname, until the field is quiet again or the frame cap. One verdict line a scene. By hand:
//! A scene that ran is still a fault when a person stepped off the floor or onto somebody, when the people are not seen after it
//! where the list has them (FR3D_PROOF_SEEN: the scene list's table), or when it changed other flags and story variables than on
//! FireRed's own maps.
//! FR3D_PROOF names the scene lists (`;` between them), FR3D_WORLD_ZONES the made world (FireRed's own maps are played beside it,
//! so a scene that fails on both is told apart; FR3D_PROOF_BOTH=0 turns that off), FR3D_PROOF_ONLY names a file of scene ids.
//! No way is searched: a scene starts on its cell.
use super::*;
use super::tower_tests::{battle_on, end_battle, frame, idle, quiet, rig_unentered};
use crate::state_maker;
use firered_native_prototype::{intro::Intro, world_zone, Cell, Game, Input, World};

/// Frames a scene may take (the field's own frames, never seconds).
const CAP: u32 = 30_000;

/// What a scene's script left behind: FireRed's flags it changed, and its story variables (the ones from 0x4050 up: the ones below
/// count steps and hold what a script passes to itself, and differ with the way walked).
#[derive(Debug, PartialEq, Default, Clone)]
struct Changes {
    flags: std::collections::BTreeMap<u16, bool>,
    vars: std::collections::BTreeMap<u16, u16>,
    /// The Pokemon of each battle that began, with its level.
    battles: Vec<String>,
    /// How far each of them is from where they were first seen, by number (0: the player).
    moved: std::collections::BTreeMap<u16, (i32, i32)>,
    /// The speaker's tags the boxes were given.
    speakers: std::collections::BTreeSet<String>,
    /// Whether the script walked the player.
    walked: bool,
}

/// One scripted walk of a person's or the player's (255), as it ended: who, on which map, the cell, and where the player and the others stood then.
#[derive(Debug, PartialEq, Default, Clone)]
struct Walk {
    who: u16,
    map: String,
    end: Cell,
    player: Cell,
    others: Vec<(u16, Cell)>,
    /// Whether he left the cell he began on: a turn or a step in place is no walk.
    moved: bool,
    /// How far FireRed's own trainer of that number sees (0: no trainer, or the player).
    sight: u8,
}

/// The walks FireRed ends on a door or a warp (`door`: the made world's cell for it, and whether it is a machine's door the
/// script opens), or beside the player or another person, judged by their ends: how many were judged, and the ones the made walk
/// ends elsewhere, each TO BE READ (no fault of the game until a film or a second reading agrees). A warp's walk ends on its cell
/// or one inside it; a machine's one inside, for its cell is the machine's front row (`through_opened`). A walk is paired with FireRed's by map, person and how many of theirs came before it.
fn walks_off(made: &[Walk], firered: &[Walk], door: &dyn Fn(&str, Cell) -> Option<(Cell, bool)>) -> (usize, Vec<String>) {
    let beside = |a: Cell, b: Cell| (a.0 - b.0).abs() + (a.1 - b.1).abs() == 1;
    let (mut judged, mut off) = (0, Vec::new());
    for (n, f) in firered.iter().enumerate() {
        let same = |w: &&Walk| w.who == f.who && w.map == f.map;
        // A walk into a way in that is FireRed's last for this one there is paired with ours' last: he is gone after it, and two
        // walks of ours can be one of FireRed's (no frame stands between them there).
        let mut ours = made.iter().enumerate().filter(|(_, w)| same(w)).map(|(i, _)| i);
        let into = door(&f.map, f.end).is_some() && !firered[n + 1..].iter().any(|w| same(&w));
        let found = if into { ours.next_back() } else { ours.nth(firered[..n].iter().filter(same).count()) };
        let Some(i) = found else { continue };
        let m = &made[i];
        // Where the player stands when his own walk beside this one has ended (the guide arrives first, the player a step behind).
        let settled = made[i + 1..].iter().find(|w| w.who == 0xff && w.map == m.map).map_or(m.player, |w| w.end);
        // One who only turned where he stands walked nowhere: what is judged is how far he speaks from. A challenge starts within
        // FireRed's distance of the player, its trainer's sight where that is farther, one cell over (cornerwise).
        if !f.moved {
            // (his next one there takes him somewhere: he speaks from its end, which is judged on its own)
            if firered[n + 1..].iter().find(|w| same(w)).is_some_and(|w| w.moved) {
                continue;
            }
            let far = |a: Cell, b: Cell| (a.0 - b.0).abs() + (a.1 - b.1).abs();
            let (ours, theirs) = (far(m.end, m.player).min(far(m.end, settled)), far(f.end, f.player));
            judged += 1;
            if ours > theirs.max(i32::from(f.sight)) + 1 {
                off.push(format!("wider floor: plays (a note, no fault: the made floor is wider than FireRed's): a person speaks from {ours} cells: person {} on {} at {},{}, the player at {},{}, on FireRed's maps {theirs}", f.who, f.map, m.end.0, m.end.1, m.player.0, m.player.1));
            }
            continue;
        }
        let fault = if let Some((to, machine)) = door(&f.map, f.end) {
            let inside = Cell(to.0, to.1 - 1);
            (m.end != inside && (machine || m.end != to)).then(|| format!("not through the door at {},{}", to.0, to.1))
        } else if beside(f.end, f.player) {
            (!beside(m.end, m.player) && !beside(m.end, settled)).then(|| format!("not beside the player at {},{}", m.player.0, m.player.1))
        } else if let Some(&(id, at)) = f.others.iter().find(|o| beside(f.end, o.1)).and_then(|o| m.others.iter().find(|p| p.0 == o.0)) {
            (!beside(m.end, at)).then(|| format!("not beside person {id} at {},{}", at.0, at.1))
        } else {
            continue;
        };
        judged += 1;
        let name = if f.who == 0xff { "the player".to_owned() } else { format!("person {}", f.who) };
        off.extend(fault.map(|why| format!("to be read: a walk ends off its target: {name} on {} ends {},{}, {why}", f.map, m.end.0, m.end.1)));
    }
    (judged, off)
}

thread_local! {
    /// The walks of the scene now playing, as they end: kept beside its `End`, for a run that fails has walked too.
    static WALKED: std::cell::RefCell<Vec<Walk>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The run's tally: walks judged by their end, and of those the right ones.
    static WALKS: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

/// The scene's walks against FireRed's: they join the tally, and each one that ends off is said.
fn judge_walks(id: &str, made: &[Walk], firered: &[Walk], on: &Ground, theirs: Option<&Ground>) {
    let Some(theirs) = theirs else { return };
    let door = |map: &str, at: Cell| {
        let fr = theirs.world.maps.iter().find(|m| m.id == map)?;
        let machine = firered_native_prototype::teleporter_scene::Machines::find(fr).is_some_and(|m| at == m.left.door || at == m.right.door);
        (machine || fr.warps.iter().any(|w| w.at == at)).then(|| (on.world.laid.as_ref().map_or(at, |laid| laid.exact(map, at)), machine))
    };
    let (judged, off) = walks_off(made, firered, &door);
    WALKS.set((WALKS.get().0 + judged, WALKS.get().1 + judged - off.len()));
    for why in &off {
        println!("PROOF WALK OFF {id} | {why}");
    }
    // (beside them, every walk of the scene on each map in the order it ended: a walk that ends off may be the wrong one of two)
    if !off.is_empty() {
        println!("PROOF WALKS {id} | made {} | firered {}", walks_said(made), walks_said(firered));
    }
}

/// The walks as they ended, in order: who, the map, the cell, and whether one only turned.
fn walks_said(walks: &[Walk]) -> String {
    let who = |w: &Walk| if w.who == 0xff { "player".to_owned() } else { w.who.to_string() };
    walks.iter().map(|w| format!("{} {} {},{}{}", who(w), w.map, w.end.0, w.end.1, if w.moved { "" } else { " (turned)" })).collect::<Vec<_>>().join("; ")
}

#[test]
fn the_walks_of_a_scene_are_said_in_the_order_they_ended() {
    let red = |x, moved| Walk { who: 0xff, map: "pallet".to_owned(), end: Cell(x, 14), player: Cell(x, 14), others: Vec::new(), moved, sight: 0 };
    assert_eq!(walks_said(&[red(14, true), red(15, false)]), "player pallet 14,14; player pallet 15,14 (turned)");
}

#[test]
fn a_walk_is_judged_by_where_it_ends() {
    // The Sea Cottage's CLEFAIRY: FireRed walks to (10,4), then into the machine's door at (10,3). The made door is (10,4).
    let at = |x, y| Walk { who: 2, map: "route25_sea_cottage".to_owned(), end: Cell(x, y), player: Cell(3, 4), others: Vec::new(), moved: true, sight: 0 };
    let door = |_: &str, c: Cell| (c == Cell(10, 3)).then_some((Cell(10, 4), true));
    let firered = [at(10, 4), at(10, 3)];
    // As her row lays her (she waits at (10,6)): through the lit doorway, as the scene played shows.
    assert_eq!(walks_off(&[at(10, 4), at(10, 3)], &firered, &door), (1, Vec::new()));
    // Waiting one cell lower she is hidden in front of the open door.
    let (judged, off) = walks_off(&[at(10, 5), at(10, 4)], &firered, &door);
    assert_eq!((judged, off.len()), (1, 1), "{off:?}");
    assert!(off[0].starts_with("to be read") && off[0].contains("ends 10,4, not through the door at 10,4"), "{off:?}");
    // A warp's walk ends on its cell or one inside it.
    let warp = |_: &str, c: Cell| (c == Cell(10, 3)).then_some((Cell(10, 4), false));
    for end in [3, 4] {
        assert_eq!(walks_off(&[at(10, end)], &[at(10, 3)], &warp), (1, Vec::new()));
    }
    assert_eq!(walks_off(&[at(10, 5)], &[at(10, 3)], &warp).1.len(), 1);
    // Beside the player on FireRed, so beside him here, wherever he stands.
    let came = |end: Cell, player: Cell| Walk { end, player, ..at(0, 0) };
    let fr = [came(Cell(3, 3), Cell(3, 4))];
    assert_eq!(walks_off(&[came(Cell(8, 7), Cell(8, 8))], &fr, &door), (1, Vec::new()));
    assert_eq!(walks_off(&[came(Cell(8, 6), Cell(8, 8))], &fr, &door).1.len(), 1);
    // The player: onto a warp, and beside a person.
    let red = |end: Cell, others: Vec<(u16, Cell)>| Walk { who: 0xff, end, player: end, others, ..at(0, 0) };
    let off = walks_off(&[red(Cell(9, 9), Vec::new())], &[red(Cell(10, 3), Vec::new())], &door).1;
    assert!(off[0].contains("the player on route25_sea_cottage ends 9,9, not through the door at 10,4"), "{off:?}");
    let fr = [red(Cell(5, 5), vec![(1, Cell(5, 4))])];
    assert_eq!(walks_off(&[red(Cell(7, 8), vec![(1, Cell(7, 7))])], &fr, &door), (1, Vec::new()));
    assert_eq!(walks_off(&[red(Cell(7, 9), vec![(1, Cell(7, 7))])], &fr, &door).1.len(), 1);
    // One who only turns where he stands: judged by how far he speaks from (CINNABAR's quiz trainer, the TOWER's rival).
    let turned = |end: Cell, player: Cell, sight: u8| Walk { moved: false, sight, ..came(end, player) };
    let near = [turned(Cell(3, 3), Cell(3, 4), 0)];
    assert_eq!(walks_off(&[turned(Cell(8, 7), Cell(9, 8), 0)], &near, &door), (1, Vec::new()), "cornerwise");
    let off = walks_off(&[turned(Cell(8, 9), Cell(20, 18), 0)], &near, &door).1;
    assert!(off[0].starts_with("wider floor: plays") && off[0].contains("speaks from 21 cells"), "{off:?}");
    assert_eq!(walks_off(&[turned(Cell(8, 6), Cell(8, 11), 4)], &[turned(Cell(3, 3), Cell(3, 4), 4)], &door), (1, Vec::new()), "within his sight");
    // As far as FireRed's own (ROUTE 23's badge guard calls from 8 cells).
    assert_eq!(walks_off(&[turned(Cell(11, 98), Cell(18, 98), 0)], &[turned(Cell(10, 94), Cell(2, 94), 0)], &door), (1, Vec::new()));
    // The guide is there first: the player's own walk, still going, ends beside him (Pewter).
    let guide = came(Cell(15, 20), Cell(12, 20));
    let late = Walk { who: 0xff, end: Cell(14, 20), player: Cell(14, 20), ..at(0, 0) };
    let fr = [came(Cell(3, 3), Cell(3, 4))];
    assert_eq!(walks_off(&[guide, late], &fr, &door), (1, Vec::new()));
    // A step in place ahead of his walk up says nothing yet (S.S. ANNE: BLUE in the far door, then comes): the walk is judged.
    let fr = [turned(Cell(3, 3), Cell(3, 4), 0), came(Cell(3, 3), Cell(3, 4))];
    assert_eq!(walks_off(&[turned(Cell(35, 3), Cell(28, 11), 0), came(Cell(8, 7), Cell(8, 8))], &fr, &door), (1, Vec::new()));
    // Two walks here that FireRed's run sees as one (Pallet: up to the lab's door, then in): the walk into the door is the last.
    let two = [red(Cell(10, 6), Vec::new()), red(Cell(10, 4), Vec::new())];
    assert_eq!(walks_off(&two, &[red(Cell(10, 3), Vec::new())], &warp), (1, Vec::new()));
}

/// Where the list says one of a scene's people (None is the player) is seen after it: any of the cells, or beside the player.
#[derive(Debug, PartialEq)]
struct Fact {
    who: Option<u16>,
    cells: Vec<Cell>,
    beside: bool,
}

#[derive(Debug, PartialEq)]
enum End {
    /// The script started, ended, and the field is quiet; what it changed.
    Ran(Changes),
    /// A precondition failed before the first key.
    NotJudged(String),
    Failed(String),
    /// It ran, and somebody is not where the list has them (`who`: their numbers, 0 the player).
    Unlisted { why: String, who: Vec<u16>, did: Changes },
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum Verdict {
    Played,
    GameFault,
    Both,
    NotJudged,
}

const TAGGED: &str = "a box is tagged ";

/// The reason of a scene whose start only the made world shuts: the game's fault (the layers'), whatever FireRed's run of it did.
const SHUT: &str = "shut: ";

/// The reasons of a press at a sign or a thing whose made cell is not as FireRed has it: the game's fault, whatever the runs did.
const ON_FLOOR: &str = "sign on open floor";
const THROUGH: &str = "walked through";

/// A player presses A at a thing from the cell before it, with the thing's own cell shut. `theirs` and `ours` are the cells of
/// the signs of one script on FireRed's map and the made one; `own` is where FireRed's cell goes on the made map. Where
/// FireRed shuts every one of them, a made sign on open floor is a fault (the thing is walked up to and gives no answer), and
/// so is a sign moved one cell off a cell of its own that is left open.
fn sign_fault(theirs: &[Cell], their_floor: impl Fn(Cell) -> bool, ours: &[Cell], floor: impl Fn(Cell) -> bool, own: impl Fn(Cell) -> Cell) -> Option<String> {
    if theirs.is_empty() || theirs.iter().any(|c| their_floor(*c)) {
        return None;
    }
    if let Some(c) = ours.iter().find(|c| floor(**c)) {
        return Some(format!("{ON_FLOOR}: the sign lies on {},{}, which is walked, and FireRed's cell is shut", c.0, c.1));
    }
    theirs.iter().map(|c| own(*c)).find(|c| floor(*c) && !ours.contains(c) && ours.iter().any(|o| (o.0 - c.0).abs() + (o.1 - c.1).abs() == 1))
        .map(|c| format!("{THROUGH}: the thing's own cell {},{} is open beside its sign, and FireRed's is shut", c.0, c.1))
}

#[test]
fn a_sign_on_open_floor_or_a_thing_walked_through_is_the_game_s_fault() {
    let wall = |_: Cell| false;
    // (the Mansion's statue: FireRed's sign on the statue's shut cell; ours laid one south, on floor, the statue's cell floor too)
    let floor = |c: Cell| c == Cell(5, 17) || c == Cell(5, 18);
    let why = sign_fault(&[Cell(2, 3)], wall, &[Cell(5, 18)], floor, |_| Cell(5, 17)).expect("on open floor");
    assert!(why.starts_with(ON_FLOOR), "{why}");
    let why = sign_fault(&[Cell(2, 3)], wall, &[Cell(5, 18)], |c| c == Cell(5, 17), |_| Cell(5, 17)).expect("walked through");
    assert!(why.starts_with(THROUGH), "{why}");
    assert_eq!(sign_fault(&[Cell(2, 3)], wall, &[Cell(5, 17)], |c| c == Cell(5, 18), |_| Cell(5, 17)), None, "the sign on the shut thing");
    assert_eq!(sign_fault(&[Cell(2, 3)], |_| true, &[Cell(5, 18)], floor, |_| Cell(5, 17)), None, "FireRed's own sign is walked on");
    let end = End::Failed(format!("{ON_FLOOR}: x"));
    assert_eq!(verdict(&end, Some(&End::Failed("y".into()))), Verdict::GameFault);
}

/// `firered` is the same scene on FireRed's own maps, where it was played.
fn verdict(made: &End, firered: Option<&End>) -> Verdict {
    match (made, firered) {
        (End::Ran(m), Some(End::Ran(f))) if differs(m, f).is_some() => Verdict::GameFault,
        (End::Ran(_), _) => Verdict::Played,
        (End::NotJudged(_), _) => Verdict::NotJudged,
        (End::Failed(why), _) if [TAGGED, SHUT, ON_FLOOR, THROUGH].iter().any(|r| why.starts_with(r)) => Verdict::GameFault,
        (End::Failed(m), Some(End::Failed(f))) if firereds_own_overlap(m, f) => Verdict::Played,
        // Two on a cell that FireRed does not have on that step, though its run stops on another pair: the made world's own.
        (End::Failed(m), Some(End::Failed(f))) if m.starts_with(OVERLAP) && f.starts_with(OVERLAP) => Verdict::GameFault,
        (End::Failed(_), Some(End::Ran(_)) | None) => Verdict::GameFault,
        (End::Failed(_), Some(_)) => Verdict::Both,
        (End::Unlisted { who, did, .. }, Some(End::Ran(f))) if differs(did, f).is_none() && who.iter().all(|n| did.moved.get(n).is_some_and(|by| f.moved.get(n) == Some(by))) => Verdict::Played,
        (End::Unlisted { .. }, Some(End::Ran(_)) | None) => Verdict::GameFault,
        (End::Unlisted { .. }, Some(_)) => Verdict::Both,
    }
}

/// A tag that reads a picture variable ("VAR 0") names no one: the game's fault on either grid.
fn bad_tag(tag: &str) -> bool {
    tag.starts_with("VAR ")
}

fn changes(before: (&[u8], &[u16]), after: (&[u8], &[u16])) -> Changes {
    let bit = |f: &[u8], n: usize| f[n / 8] & (1 << (n % 8)) != 0;
    // (the first 0x20 flags are a map's own and are cleared when it loads)
    let flags = (0x20..before.0.len().min(after.0.len()) * 8).filter(|&n| bit(before.0, n) != bit(after.0, n)).map(|n| (n as u16, bit(after.0, n))).collect();
    let vars = before.1.iter().zip(after.1).enumerate().filter(|(n, (a, b))| *n >= 0x50 && a != b).map(|(n, (_, b))| (0x4000 + n as u16, *b)).collect();
    Changes { flags, vars, ..Default::default() }
}
/// FireRed's Mansion has one switch flag where the made house keeps one for each floor (world_layer.rs `mansion_switch_flag`):
/// a floor's own is read as FireRed's when the two runs are compared.
fn as_firered(flags: &std::collections::BTreeMap<u16, bool>) -> std::collections::BTreeMap<u16, bool> {
    use firered_native_prototype::world_layer::{mansion_switch_flag, MANSION_SWITCH};
    let own: Vec<u16> = ["pokemon_mansion_2f", "pokemon_mansion_3f", "pokemon_mansion_b1f"].iter().filter_map(|f| mansion_switch_flag(f)).collect();
    flags.iter().map(|(&k, &set)| (if own.contains(&k) { MANSION_SWITCH } else { k }, set)).collect()
}

#[test]
fn a_mansion_floor_s_own_switch_is_compared_as_firered_s_one() {
    let did = |flag: u16| Changes { flags: std::collections::BTreeMap::from([(flag, true)]), ..Default::default() };
    let firered = did(firered_native_prototype::world_layer::MANSION_SWITCH);
    for floor in ["pokemon_mansion_1f", "pokemon_mansion_2f", "pokemon_mansion_3f", "pokemon_mansion_b1f"] {
        let own = firered_native_prototype::world_layer::mansion_switch_flag(floor).unwrap();
        assert_eq!(differs(&did(own), &firered), None, "{floor}");
    }
    assert!(differs(&did(0x300), &firered).is_some());
}

fn differs(made: &Changes, firered: &Changes) -> Option<String> {
    let made_flags = as_firered(&made.flags);
    if made.speakers != firered.speakers {
        return Some(format!("speakers made {:?} firered {:?}", made.speakers, firered.speakers));
    }
    let flag = made_flags.keys().chain(firered.flags.keys()).find(|k| made_flags.get(k) != firered.flags.get(k));
    if let Some(k) = flag {
        return Some(format!("flag 0x{k:03x} made {:?} firered {:?}", made_flags.get(k), firered.flags.get(k)));
    }
    let var = made.vars.keys().chain(firered.vars.keys()).find(|k| made.vars.get(k) != firered.vars.get(k));
    if let Some(k) = var {
        return Some(format!("var 0x{k:04x} made {:?} firered {:?}", made.vars.get(k), firered.vars.get(k)));
    }
    if made.battles != firered.battles {
        return Some(format!("battles made {:?} firered {:?}", made.battles, firered.battles));
    }
    (firered.walked && !made.walked).then(|| "the player is walked on FireRed's maps and not here".to_owned())
}
/// The `seen after` column of the scene list, by scene id.
fn seen_after(table: &str) -> std::collections::HashMap<String, Vec<Fact>> {
    let cells = |text: &str| -> Vec<Cell> {
        text.split('[').skip(1).filter_map(|t| {
            let (x, y) = t.split_once(']')?.0.split_once(',')?;
            Some(Cell(x.trim().parse().ok()?, y.trim().parse().ok()?))
        }).collect()
    };
    let mut out = std::collections::HashMap::new();
    for row in table.lines().filter(|l| l.starts_with('|')) {
        let columns: Vec<&str> = row.trim_matches('|').split('|').map(str::trim).collect();
        let [id, _, _, _, seen] = columns[..] else { continue };
        let mut facts: Vec<Fact> = Vec::new();
        for part in seen.split(';').map(str::trim) {
            let Some((name, place)) = part.split_once(" to ") else { continue };
            let who = match name.strip_prefix("person ") {
                Some(n) => match n.parse() { Ok(n) => Some(n), Err(_) => continue },
                None if name == "player" => None,
                None => continue,
            };
            let (found, beside) = (cells(place), place.starts_with("beside the player"));
            if found.is_empty() && !beside {
                continue;
            }
            // Somebody moved more than once, or by one branch or another: any of those cells.
            match facts.iter_mut().find(|f| f.who == who) {
                Some(f) => {
                    f.cells.extend(found);
                    f.beside |= beside;
                }
                None => facts.push(Fact { who, cells: found, beside }),
            }
        }
        if !facts.is_empty() {
            out.insert(id.to_owned(), facts);
        }
    }
    out
}
/// The first of `facts` that does not hold where the people and the player stand. A person who has left is not asked about.
fn unseen(facts: &[Fact], people: &[(u16, Cell)], player: Cell) -> Option<String> {
    unheld(facts, people, player).into_iter().next().map(|u| u.1)
}
/// Every one of `facts` that does not hold: whose (0: the player) and the words for it.
fn unheld(facts: &[Fact], people: &[(u16, Cell)], player: Cell) -> Vec<(u16, String)> {
    facts.iter().filter_map(|f| {
        let (name, at) = match f.who {
            Some(n) => (format!("person {n}"), people.iter().find(|p| p.0 == n)?.1),
            None => ("the player".to_owned(), player),
        };
        let beside = f.beside && f.who.is_some() && (at.0 - player.0).abs() + (at.1 - player.1).abs() == 1;
        (!f.cells.contains(&at) && !beside).then(|| (f.who.unwrap_or(0), format!("{name} is at {},{}, not where the list has them", at.0, at.1)))
    }).collect()
}
/// `unseen` for a scene as it was played: `trail` is every cell each person stood on, `start` the player's cell when the scene began.
fn not_seen(facts: &[Fact], people: &[(u16, Cell)], player: Cell, trail: &[(u16, Cell)], start: Cell) -> Option<String> {
    unseen(&left_to_ask(facts, player, trail, start), people, player)
}
/// The facts still to ask after the walk: not one a person has already stood on, nor the player's beside where the scene began.
fn left_to_ask(facts: &[Fact], player: Cell, trail: &[(u16, Cell)], start: Cell) -> Vec<Fact> {
    let next_to = |a: Cell, b: Cell| (a.0 - b.0).abs() + (a.1 - b.1).abs() == 1;
    facts.iter().filter(|f| match f.who {
        Some(n) => !trail.iter().any(|t| t.0 == n && f.cells.contains(&t.1)),
        None => !(player == start && f.cells.iter().any(|c| next_to(*c, start))),
    }).map(|f| Fact { who: f.who, cells: f.cells.clone(), beside: f.beside }).collect()
}

/// `unseen`, the player's own cell asked only where the scene walked him, on the start's map (`stood`: the last cell he stood on
/// there), where a warp took him off it.
fn unseen_after(facts: &[Fact], people: &[(u16, Cell)], player: Cell, stood: Cell, walked: bool) -> Option<String> {
    unseen(&still_the_player_s(facts.iter(), stood, walked), people, player)
}
fn still_the_player_s<'a>(facts: impl Iterator<Item = &'a Fact>, stood: Cell, walked: bool) -> Vec<Fact> {
    facts.filter(|f| f.who.is_some() || walked && !f.cells.contains(&stood)).map(|f| Fact { who: f.who, cells: f.cells.clone(), beside: f.beside }).collect()
}
/// The people a scene's facts speak of are its start map's: after a warp the same numbers are other people's (Pallet's OAK was asked of the lab's person 3).
fn of_start_map<'a>(people: &'a [(u16, Cell)], map: &str, start: &str) -> &'a [(u16, Cell)] {
    if map == start { people } else { &[] }
}
/// How the player moved in a scene, the same on both grids where the script moves him the same: from where the scene began (the
/// made grid's own start is not FireRed's), and, where a warp took him to another map, the cell he is on there.
fn players_move(same_map: bool, now: Cell, began: Cell) -> (i32, i32) {
    if same_map { (now.0 - began.0, now.1 - began.1) } else { (now.0, now.1) }
}
/// The species and level of the Pokemon across the field.
fn foe(app: &App) -> String {
    let foe = &app.world().resource::<super::super::battle_screen::Screen>().battle.mons[1];
    format!("{} {}", foe.species, foe.level)
}
/// The player's cell the facts are asked of: they are the start map's, so after a warp it is the last one he stood on there.
fn players_cell(map: &str, start: &str, now: Cell, last: Option<Cell>) -> Cell {
    if map == start { now } else { last.unwrap_or(now) }
}
/// Who stands on the cell of a bad step, on which map: what the fault's own line does not say.
fn bump_line(map: &str, who: u16, to: Cell, here: &[(u16, Cell)], player: Cell) -> String {
    let on: Vec<u16> = here.iter().filter(|p| p.0 != who && p.1 == to).map(|p| p.0).collect();
    let all: Vec<String> = here.iter().map(|p| format!("{}@{},{}", p.0, p.1 .0, p.1 .1)).collect();
    format!("PROOF BUMP {map} person {who} at {},{} | people there {on:?}, player there {} | all {}", to.0, to.1, player == to, all.join(" "))
}
/// The cells a step may not end on: for the player everybody's, for a person the others' and the player's. The credits' people
/// start on one cell and leave the Plateau's one door together (FireRed's HallOfFame lists), so there, after the HALL OF FAME,
/// a person on a person says nothing of a world; the player on a person, or a person on the player, still does.
fn others_of(credits: bool, map: &str, who: u16, here: &[(u16, Cell)], player: Cell) -> Vec<Cell> {
    if who == 0xff {
        return here.iter().map(|p| p.1).collect();
    }
    let stacked = credits && map == "indigo_plateau";
    here.iter().filter(|p| !stacked && p.0 != who).map(|p| p.1).chain([player]).collect()
}

#[test]
fn after_the_hall_of_fame_a_person_may_stand_on_a_person_on_the_plateau() {
    let (at, here) = (Cell(12, 2), [(1, Cell(12, 2)), (2, Cell(12, 2))]);
    assert_eq!(bad_step(2, at, true, &others_of(true, "indigo_plateau", 2, &here, Cell(9, 9))), None);
    assert!(bad_step(2, at, true, &others_of(false, "indigo_plateau", 2, &here, Cell(9, 9))).is_some(), "not the credits");
    assert!(bad_step(2, at, true, &others_of(true, "pallet", 2, &here, Cell(9, 9))).is_some(), "not the Plateau");
}

#[test]
fn after_the_hall_of_fame_the_player_and_a_person_still_never_share_a_cell() {
    let (at, here) = (Cell(12, 2), [(1, Cell(12, 2))]);
    assert!(bad_step(0xff, at, true, &others_of(true, "indigo_plateau", 0xff, &here, at)).is_some(), "the player onto a person");
    assert!(bad_step(1, at, true, &others_of(true, "indigo_plateau", 1, &here, at)).is_some(), "a person onto the player's cell");
}

/// Whether a step's cell holds the one who took it: floor, or any cell for those who fly in (Ho-Oh, Lugia) and for the
/// ferry, which moves on water.
fn step_stands(graphics: &str, floor: bool) -> bool {
    floor || matches!(graphics, "OBJ_EVENT_GFX_HO_OH" | "OBJ_EVENT_GFX_LUGIA" | "OBJ_EVENT_GFX_SEAGALLOP")
}
/// Whether the one a script last moved can be who a box's name tag names: the ferry it sails is nobody (BILL's words on the way
/// were judged on the ship, out on the water).
fn may_be_the_speaker(graphics: &str) -> bool {
    graphics != "OBJ_EVENT_GFX_SEAGALLOP"
}

#[test]
fn the_ferry_is_nobody_s_speaker() {
    assert!(may_be_the_speaker("OBJ_EVENT_GFX_BILL") && !may_be_the_speaker("OBJ_EVENT_GFX_SEAGALLOP"));
}

/// Whether a `water` goal holds of one: on a made place he stands on water; FireRed's own maps are the measure and are not asked
/// (Cinnabar's ferry lies past its map's edge, where no cell has a behaviour).
fn stands_wet(made: bool, water: bool) -> bool {
    water || !made
}

/// Whether the cell `p` of `map` is water: past the map's own cells it is the joined neighbour's that holds it (the boat off Cinnabar
/// lies in the next zone's sea).
fn water_at(world: &firered_native_prototype::World, map: &str, p: Cell) -> bool {
    world.destination(map, p).is_some_and(|(to, at)| firered_native_prototype::surfable_behavior(world.map(&to).behavior(at)))
}

#[test]
fn a_boat_past_the_map_s_edge_is_on_the_neighbour_s_water() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/world.json");
    let world = firered_native_prototype::World::load(&data).unwrap();
    let east = world.map("cinnabar_island").width() as i32;
    assert!(water_at(&world, "cinnabar_island", Cell(east, 8)), "the sea of the route east of Cinnabar");
    assert!(!water_at(&world, "cinnabar_island", Cell(-200, 8)), "no map holds it");
}

#[test]
fn a_ferry_sails_and_water_is_asked_of_made_places_only() {
    let at = Cell(1, 1);
    assert_eq!(bad_step(4, at, step_stands("OBJ_EVENT_GFX_SEAGALLOP", false), &[]), None);
    assert!(stands_wet(true, true) && !stands_wet(true, false) && stands_wet(false, false));
}

std::thread_local! {
    /// The people whose walk in hand FireRed ends unseen (set_invisible), by local id.
    static HIDES: std::cell::RefCell<Vec<u16>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A walk was given to `who` (255: the player, whom the game never hides): noted where FireRed's list ends it unseen.
pub(super) fn hide_due(who: u16, hides: bool) {
    HIDES.with_borrow_mut(|due| {
        due.retain(|&id| id != who);
        if hides && who != 0xff {
            due.push(who);
        }
    });
}

/// Whether the one who speaks is still behind something in the view the game holds his talk in (presentation::talk_view, asked on the
/// drawn place's solid heights). `red` and `other`: ground position and
/// the ground's height there; `view`: the place's pitch and boom.
fn speaker_hidden(top: impl Fn(Cell) -> Option<f32>, red: ([f32; 2], f32), other: ([f32; 2], f32), view: (f32, f32)) -> bool {
    use crate::presentation::{boom_direction, eye_of, pair_turn, sighting_goal, talk_sees, talk_view};
    let head = |(at, ground): ([f32; 2], f32)| Vec3::new(at[0], ground + 1.15, at[1]);
    let (r, o) = (head(red), head(other));
    let aim = sighting_goal(r, o);
    let lens = firered_native_prototype::riding::camera_fov(None);
    let seen = |turn: f32, pitch: f32, boom: f32| {
        let eye = eye_of(aim, boom_direction(turn, pitch), boom, |_, _| 0.);
        talk_sees(&top, eye, aim, lens, [r, o])
    };
    let (turn, pitch, boom) = talk_view(view.0, view.1, pair_turn(0., red.0, other.0), |_| view.1, seen);
    !seen(turn, pitch, boom)
}

#[test]
fn a_speaker_behind_a_wall_is_to_be_read() {
    let view = (32f32.to_radians(), 10.5);
    let (red, other) = (([9., 0.], 0.), ([9., 5.], 0.));
    // D-1917 (the talk camera's design): play's view no longer stands for a talk; the camera turns or rises until both are seen, so
    // one behind a wall south of him is seen. Hidden is only one no view of the talk shows. (It read: "behind the wall south of him".)
    assert!(!speaker_hidden(|c| (c == Cell(9, 6)).then_some(4.2), red, other, view), "the talk's view sees him past the wall");
    assert!(speaker_hidden(|c| (c != Cell(9, 0) && c != Cell(9, 5)).then_some(60.), red, other, view), "walled in on every side");
    assert!(!speaker_hidden(|_| None, red, other, view), "nothing stands there");
}

/// Those a script has taken away while play's view held them: shown the frame before, gone from the field now, within 10 cells of
/// `player` and not on a door's cell (one who goes through a door is gone there).
fn gone_in_view(before: &[(u16, Cell)], still: &[u16], player: Cell, doors: &[Cell]) -> Vec<(u16, Cell)> {
    let near = |c: Cell| (c.0 - player.0).abs().max((c.1 - player.1).abs()) < 10;
    before.iter().filter(|(id, at)| !still.contains(id) && near(*at) && !doors.contains(at)).copied().collect()
}

#[test]
fn a_person_taken_away_in_view_is_said() {
    let before = [(1, Cell(3, 3)), (2, Cell(20, 0)), (3, Cell(2, 0)), (4, Cell(1, 1))];
    assert_eq!(gone_in_view(&before, &[4], Cell(0, 0), &[Cell(2, 0)]), [(1, Cell(3, 3))], "not the far one, the one in a door, or the one still there");
}

/// The first of `due` whose walk has ended (not `moving`) and who is still `seen`; every ended one leaves the list.
fn still_in_view(due: &mut Vec<u16>, moving: impl Fn(u16) -> bool, seen: impl Fn(u16) -> bool) -> Option<String> {
    let mut left = None;
    due.retain(|&id| {
        if moving(id) {
            return true;
        }
        if seen(id) && left.is_none() {
            left = Some(format!("left in view: person {id} stands after the walk FireRed ends unseen"));
        }
        false
    });
    left
}

#[test]
fn a_walker_left_in_view_after_a_hiding_is_said() {
    let mut due = vec![1, 2, 3];
    assert_eq!(still_in_view(&mut due, |id| id == 1, |id| id == 3).as_deref(), Some("left in view: person 3 stands after the walk FireRed ends unseen"));
    assert_eq!(due, vec![1], "one still walking is looked at later");
    assert_eq!(still_in_view(&mut due, |_| false, |_| false), None);
}

/// A walker seen to leap: more than the two cells of FireRed's longest hop between one frame and the next.
fn leapt(who: u16, was: Cell, at: Cell) -> Option<String> {
    ((was.0 - at.0).abs() + (was.1 - at.1).abs() > 2).then(|| format!("leapt: person {who} from {},{} to {},{} in one step", was.0, was.1, at.0, at.1))
}

#[test]
fn a_walker_who_leaps_is_told_and_a_step_or_a_hop_is_not() {
    assert_eq!(leapt(1, Cell(31, 7), Cell(31, 8)), None);
    assert_eq!(leapt(1, Cell(3, 3), Cell(3, 5)), None);
    assert!(leapt(1, Cell(31, 7), Cell(35, 4)).expect("told").starts_with("leapt: person 1 from 31,7"));
}

/// A scripted step through a cell that is shut (a wall, a counter), or onto a cell somebody stands on: two faults, each with its
/// own first words, so that a run's count of either is one search. `who` 255 is the player.
fn bad_step(who: u16, to: Cell, floor: bool, others: &[Cell]) -> Option<String> {
    let name = if who == 0xff { "the player".to_owned() } else { format!("person {who}") };
    let class = if !floor { "through a shut cell" } else if others.contains(&to) { "two on a cell" } else { return None };
    Some(format!("{class}: {name} stepped to {},{}", to.0, to.1))
}

#[derive(Debug, PartialEq)]
enum Goal {
    /// `goal flag 0x849`.
    Flag(u16),
    /// `goal var 0x4064 100`.
    Var(u16, u16),
    /// `goal at victory_road_1f 23,20`: the map and the cell.
    At(String, Cell),
    /// `goal battle`: a battle was fought on the way.
    Battle,
    /// `goal moved 3 0`: on the map he began on, that many cells from where he began (a remade room moves both).
    Moved(i32, i32),
    /// `goal beside viridian npc:4` (or a sign's script): next to that thing, wherever tonight's room has it.
    Beside(String, String),
    /// `goal off victory_road`: on no map whose name begins so.
    Off(String),
    /// `goal not pewter_museum 11,6`: not on that cell, one the walk must not get to (the way there is to be shut).
    Not(String, Cell),
}

/// A line of the QA bot's script (story_bot.rs) that the rig feeds as keys.
#[derive(Debug, PartialEq)]
enum Line {
    Walk(Cell, u32),
    /// A walk the recipe means to end against something (`bump up 8`: up to eight steps, as far as the way goes).
    Bump(Cell, u32),
    Face(Cell),
    A,
    Talk,
    Wait(u32),
    /// An item used, as the BAG's USE uses it (`use ITEM_SUPER_ROD`).
    Use(String),
    /// An item the game must refuse here (`refused ITEM_BICYCLE`: nobody gets off on the Cycling Road).
    Refused(String),
    Save,
    /// The map the walk must have reached (`at rock_tunnel_1f`: a door was taken).
    At(String),
    /// What a puzzle's walk is for, asked at its end: a switch's variable or flag set, or where the player stands.
    Goal(Goal),
    /// The slot machine the script before it opens: one bet, one spin, and the player leaves it. The rig has not the machine's
    /// screen, so the keys go to the machine itself, as slot_screen.rs gives them.
    Spin,
    /// The row the next list that is asked answers with (`choose 2`: the lift's third floor); a list unnamed takes its first.
    Choose(u16),
}

thread_local! {
    /// Set for FireRed's run of a scene whose made run stopped on an overlap: its own walks are then held against each other too.
    static OVERLAPS_TOO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The first words of a step onto somebody.
const OVERLAP: &str = "two on a cell: ";

/// FireRed's own lists stand the same walker on somebody (Icefall's two Rockets leave by one door): the game does as FireRed does.
fn firereds_own_overlap(made: &str, firered: &str) -> bool {
    let who = |why: &str| why.strip_prefix(OVERLAP).and_then(|w| w.split_once(" stepped to ")).map(|w| w.0.to_owned());
    who(made).is_some() && who(made) == who(firered)
}

thread_local! {
    static CHOSEN: std::cell::RefCell<std::collections::VecDeque<u16>> = const { std::cell::RefCell::new(std::collections::VecDeque::new()) };
}

/// What a list asked in a walk or a scene answers: the next row named (`choose`, `| CHOOSE: 4, 0`), else as a scene's.
fn chosen(asked: &Request, before: u32) -> u16 {
    match asked {
        Request::YesNo { .. } => None,
        _ => CHOSEN.with_borrow_mut(|rows| rows.pop_front()),
    }
    .unwrap_or_else(|| answered(asked, before))
}

/// The rows a scene's line names for its lists, in the order they are asked (`| CHOOSE: 4, 0`: OTHER, then the first of the page).
fn rows_named(about: &str) -> std::collections::VecDeque<u16> {
    let Some((_, rest)) = about.split_once("| CHOOSE: ") else { return Default::default() };
    rest.split('|').next().unwrap_or("").split(", ").filter_map(|r| r.trim().parse().ok()).collect()
}


struct Ground {
    world: World,
    intro: Intro,
}

fn ground(zones: Option<std::path::PathBuf>) -> Ground {
    let data = firered_native_prototype::game_data("world.json");
    let world = match zones {
        Some(folder) => world_zone::places(Some(&folder), &data, &|_, n| n.always_there()).unwrap(),
        None => World::load(&data).unwrap(),
    };
    Ground { world, intro: Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap() }
}

fn run_frame(app: &mut App, press: bool) {
    frame(app, press);
    // (surf_field.rs `drive` is not in the rig: STRENGTH and the surfer are kept by the game's own rule, and the people of the room move a
    // boulder that was pushed, as it does)
    app.world_mut().resource_scope::<Session, _>(|app_world, session| {
        let sim = &mut *app_world.resource_mut::<Simulation>();
        firered_native_prototype::surf::keep(&mut sim.game, &sim.world, &session.data, &session.state, &|_| true);
    });
    let pushed = app.world_mut().resource_mut::<Simulation>().game.pending_push.take();
    if let Some((at, way)) = pushed {
        if !app.world_mut().resource_mut::<Field>().actors.push_boulder(at, way) {
            app.world_mut().resource_mut::<Simulation>().game.pushing = 0;
        }
    }
    boulders(app);
    // (the dock's truck, pushed and at rest, gives its place to what lay under it: `drive`'s own step, so that the statue stands here as there)
    app.world_mut().resource_scope::<Session, _>(|app_world, mut session| {
        app_world.resource_scope::<Field, _>(|app_world, mut field| {
            super::super::surf_field::truck_comes_to_rest(&mut field, &mut app_world.resource_mut::<Simulation>(), &mut session.state);
        });
    });
    // (there is no sound device here: the sound player's clock is advanced by hand)
    app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.advance(1. / 60.);
}

fn waits_for_a_message(app: &App) -> bool {
    matches!(app.world().resource::<Field>().waiting, Some(Host::WaitMessage | Host::WaitButton))
}

fn said(app: &App) -> Option<&str> {
    app.world().resource::<Simulation>().game.dialogue.as_ref().and_then(|(_, pages, at)| pages.get(*at)).map(String::as_str)
}

/// The line up in the box, kept and printed once, and its speaker.
fn hear(app: &App, heard: &mut String, speakers: &mut std::collections::BTreeSet<String>) {
    let Some((tag, ..)) = app.world().resource::<Simulation>().game.dialogue.as_ref() else { return };
    let line = said(app).unwrap_or_default().replace('\n', " ");
    if line != *heard {
        println!("PROOF LINE {tag:?} at {} | {line}", app.world().resource::<Field>().standing_at());
        *heard = line;
    }
    if !tag.is_empty() && speakers.insert(tag.clone()) {
        println!("PROOF SPEAKER {tag} | {}", said(app).unwrap_or_default().replace('\n', " "));
    }
}

/// Where a scene starts, by the ways a player gets there: the map, the ways in that reach the start, and all the map has.
#[derive(Debug, Default)]
struct Reached {
    map: String,
    ways: std::collections::BTreeSet<String>,
    all: std::collections::BTreeSet<String>,
    /// The ways that reach the start with every cut tree and rock still standing.
    bare: std::collections::BTreeSet<String>,
    /// The ways whose every walk to the start crosses a cell that acts first, with that cell.
    stopped: std::collections::BTreeMap<String, Cell>,
    /// Where no way reaches the start: the floor round it (`floor_about`), for the page to say what shuts it.
    floor: String,
}

thread_local! {
    /// The last start stood on, as it is reached.
    static STOOD: std::cell::RefCell<Reached> = std::cell::RefCell::new(Reached::default());
}

/// `map` as the walks judge it, as reach.py walks (545023bff33): the layer's gates stand open; with `arrivals`, a cell another map
/// sends the player to (a fall, a hole) is a way in, named by that map.
fn ground_walked_in(world: &World, map: &firered_native_prototype::Map, arrivals: bool) -> firered_native_prototype::Map {
    let gates: Vec<Cell> = world.laid.as_deref().map_or_else(Vec::new, |laid| laid.gates(&map.id).flat_map(|g| g.cells.iter().copied()).collect());
    let from_elsewhere = world.maps.iter().filter(|m| arrivals && m.id != map.id).flat_map(|m| {
        m.warps.iter().filter(|w| w.map == map.id && !map.warps.iter().any(|own| own.at == w.to))
            .map(|w| firered_native_prototype::Warp { at: w.to, map: m.id.clone(), ..w.clone() })
    });
    opened(map, &gates, from_elsewhere.collect())
}

fn opened(map: &firered_native_prototype::Map, gates: &[Cell], arrivals: Vec<firered_native_prototype::Warp>) -> firered_native_prototype::Map {
    let mut open = map.clone();
    let wide = map.width();
    for &gate in gates.iter().filter(|&&c| map.in_bounds(c)) {
        if let Some(cell) = open.cells.get_mut(gate.1 as usize * wide + gate.0 as usize) {
            *cell &= !0x0c00;
        }
    }
    open.warps.extend(arrivals);
    open
}

#[test]
fn a_shut_gate_is_walked_and_a_fall_is_a_way_in() {
    let mut map = firered_native_prototype::Map::empty("room", ["..#..", "..#..", "..#.."].iter().map(|r| r.to_string()).collect(), Cell(0, 0));
    map.cells = map.tiles.concat().bytes().map(|b| if b == b'#' { 0x0400 } else { 0 }).collect();
    map.warps = vec![serde_json::from_value(serde_json::json!({"at": [0, 0], "map": "town", "to": [0, 0], "source_index": 0})).unwrap()];
    let nobody = std::collections::HashSet::new();
    assert!(reach(&map, Cell(4, 1), &nobody).ways.is_empty(), "the wall");
    assert_eq!(reach(&opened(&map, &[Cell(2, 1)], Vec::new()), Cell(4, 1), &nobody).ways.len(), 1, "the gate opened");
    let fall = serde_json::from_value(serde_json::json!({"at": [4, 2], "map": "upstairs", "to": [0, 0], "source_index": 0})).unwrap();
    assert!(reach(&opened(&map, &[], vec![fall]), Cell(4, 1), &nobody).ways.contains("upstairs"));
}

/// The floor round `at`, a row a slash: `.` walked, `~` surfed, `#` shut, `p` one who stands, `D` a way out, `S` the cell itself.
fn floor_about(map: &firered_native_prototype::Map, at: Cell, stand: &std::collections::HashSet<(i32, i32)>) -> String {
    let mark = |c: Cell| {
        if c == at { 'S' } else if !map.in_bounds(c) { ' ' } else if stand.contains(&(c.0, c.1)) { 'p' } else if map.warps.iter().any(|w| w.at == c) { 'D' }
        else if firered_native_prototype::surfable_behavior(map.behavior(c)) { '~' } else if map.terrain_walkable(c) { '.' } else { '#' }
    };
    (-6..=6).map(|y| (-6..=6).map(|x| mark(Cell(at.0 + x, at.1 + y))).collect::<String>()).collect::<Vec<_>>().join("/")
}

#[test]
fn a_shut_start_s_floor_is_drawn() {
    let mut map = firered_native_prototype::Map::empty("room", ["..#"].iter().map(|s| s.to_string()).collect(), Cell(0, 0));
    map.cells = map.tiles.concat().bytes().map(|b| if b == b'#' { 0x0400 } else { 0 }).collect();
    let row = floor_about(&map, Cell(0, 0), &std::collections::HashSet::from([(1, 0)]));
    assert_eq!(row.split('/').nth(6), Some("      Sp#    "));
}

/// The ways into `map` from which a player walks to `to`, each named by where it leads (a door's or a pad's place, a joined edge's
/// neighbour). The ground, and the people who `stand` on it: story gates are not asked (they give way in play); cut trees and rocks
/// are not asked for `ways` and are for `bare`,
/// water is surfed, a ledge goes one way.
fn ways_in(map: &firered_native_prototype::Map, to: Cell, stand: &std::collections::HashSet<(i32, i32)>) -> Reached {
    let tools: std::collections::HashSet<(i32, i32)> = map.npcs.iter().filter(|n| GIVES_WAY.iter().any(|g| n.graphics.ends_with(g))).map(|n| (n.at.0, n.at.1)).collect();
    let mut reached = reach(map, to, stand);
    if shut(&reached) {
        reached.floor = floor_about(map, to, stand);
    }
    reached.bare = reach(map, to, &stand.union(&tools).copied().collect()).ways;
    reached
}

/// What a move of the party takes out of the way.
const GIVES_WAY: [&str; 3] = ["CUT_TREE", "ROCK_SMASH_ROCK", "PUSHABLE_BOULDER"];

/// Whether one of the map's people stays in a walk's way: one who does not wander, unless he is taken out on the way (a thing on the
/// floor and the foe that looks like one, by the press that meets them; a tree or a rock by a move, which `ways_in` asks for `bare`).
fn stands_in_the_way(graphics: &str, movement: u8) -> bool {
    (0x07..=0x0a).contains(&movement) && !taken_out(graphics)
}

/// What the player takes out of his way, each with a press.
fn taken_out(graphics: &str) -> bool {
    graphics.ends_with("ITEM_BALL") || GIVES_WAY.iter().any(|g| graphics.ends_with(g))
}

/// Ways there are, and none of them reaches.
fn shut(reached: &Reached) -> bool {
    !reached.all.is_empty() && reached.ways.is_empty()
}

#[test]
fn a_ball_on_the_way_is_taken_up_and_a_thing_is_pressed_from_the_side_a_door_reaches() {
    assert!(stands_in_the_way("OBJ_EVENT_GFX_ROCKET_M", 0x08) && !stands_in_the_way("OBJ_EVENT_GFX_ITEM_BALL", 0x08));
    assert!(!stands_in_the_way("OBJ_EVENT_GFX_CUT_TREE", 0x08), "a tree is for `bare`");
    assert!(!stands_in_the_way("OBJ_EVENT_GFX_ROCKET_M", 0x02), "one who wanders walks out of the way");
    // A ball at 2,1 under a room that the door at 4,0 reaches; the pocket south of the ball is shut off.
    let mut map = firered_native_prototype::Map::empty("room", [".....", "##.##", "##.##"].iter().map(|s| s.to_string()).collect(), Cell(0, 0));
    map.cells = map.tiles.concat().bytes().map(|b| if b == b'#' { 0x0400 } else { 0 }).collect();
    map.warps = vec![serde_json::from_value(serde_json::json!({"at": [4, 0], "map": "town", "to": [0, 0], "source_index": 0})).unwrap()];
    let ball = std::collections::HashSet::from([(2, 1)]);
    let at = |c: Cell| ways_in(&map, c, &ball);
    assert!(shut(&at(Cell(2, 2))), "the start FireRed's side gives");
    assert_eq!(at(Cell(2, 2)).floor, floor_about(&map, Cell(2, 2), &ball), "a shut start says its floor");
    let free = |c: Cell| map.terrain_walkable(c) && !ball.contains(&(c.0, c.1)) && !shut(&at(c));
    let (found, _) = talk_spot(Cell(2, 1), Cell(0, -1), |_| false, |c| map.terrain_walkable(c), free, &[], &[]);
    assert_eq!(found, Some((Cell(2, 0), Cell(0, 1))));
}

/// No way at all reaches our start while one reaches FireRed's.
fn shut_only_on_ours(made: &Reached, firered: &Reached) -> bool {
    made.map == firered.map && !made.all.is_empty() && made.ways.is_empty() && !firered.ways.is_empty()
}

/// The end of a scene whose start the made world shuts while FireRed's own map reaches it.
fn shut_end(made: &Reached, firered: &Reached, about: &str) -> Option<End> {
    shut_only_on_ours(made, firered).then(|| End::Failed(format!("{SHUT}no door or edge of its place reaches the start, and FireRed's is reached: {about}")))
}

#[test]
fn a_ball_firered_reaches_and_the_made_map_walls_off_is_the_games_fault() {
    let room = |ways: &[&str]| Reached { map: "room".to_owned(), all: ["town".to_owned()].into(), ways: ways.iter().map(|w| w.to_string()).collect(), ..Reached::default() };
    let end = shut_end(&room(&[]), &room(&["town"]), "the ball").expect("walled on ours alone");
    for theirs in [End::Ran(Changes::default()), End::Failed("x".into())] {
        assert_eq!(verdict(&end, Some(&theirs)), Verdict::GameFault);
    }
    assert!(line("ball", Verdict::GameFault, &end, None).starts_with("PROOF GAME FAULT ball | made: shut: "));
    assert_eq!(shut_end(&room(&[]), &room(&[]), "the ball"), None, "a gate both have");
}

#[test]
fn a_start_shut_on_both_is_judged_and_one_shut_only_on_ours_is_not() {
    let shut = |ways: &[&str]| Reached { map: "room".to_owned(), all: ["town".to_owned()].into(), ways: ways.iter().map(|w| w.to_string()).collect(), ..Reached::default() };
    assert!(shut_only_on_ours(&shut(&[]), &shut(&["town"])));
    assert!(!shut_only_on_ours(&shut(&[]), &shut(&[])), "a gate both have");
    assert!(!shut_only_on_ours(&shut(&["town"]), &shut(&["town"])));
}

/// The ways FireRed's start is reached by without a cut tree or a rock, where ours is reached that way only past one.
fn ways_behind(made: &Reached, firered: &Reached) -> Vec<String> {
    if made.map != firered.map {
        return Vec::new();
    }
    firered.bare.iter().filter(|w| made.ways.contains(*w) && !made.bare.contains(*w)).cloned().collect()
}

#[test]
fn a_way_that_needs_a_tree_cut_only_on_ours_is_named() {
    // A wall with one gap: FireRed's gap is open, ours has the tree in it.
    let mut map = firered_native_prototype::Map::empty("room", ["..#..", ".....", "..#.."].iter().map(|s| s.to_string()).collect(), Cell(0, 0));
    map.warps = vec![serde_json::from_value(serde_json::json!({"at": [0, 2], "map": "town", "to": [0, 0], "source_index": 0})).unwrap()];
    map.cells = map.tiles.concat().bytes().map(|b| if b == b'#' { 0x0400 } else { 0 }).collect();
    let (nobody, tree) = (std::collections::HashSet::new(), std::collections::HashSet::from([(2, 1)]));
    let open = reach(&map, Cell(4, 0), &nobody);
    let made = Reached { bare: reach(&map, Cell(4, 0), &tree).ways, ..reach(&map, Cell(4, 0), &nobody) };
    let firered = Reached { bare: open.ways.clone(), ..open };
    assert_eq!(ways_behind(&made, &firered), ["town"]);
    assert!(ways_behind(&firered, &firered).is_empty(), "open on both");
}

/// Where a player comes into `map`, by where each way leads: its doors and pads, and the walked cells of a joined edge.
fn seeds<'a>(map: &'a firered_native_prototype::Map, walked: &dyn Fn(Cell) -> bool) -> std::collections::BTreeMap<&'a str, Vec<Cell>> {
    let mut seeds = std::collections::BTreeMap::<&str, Vec<Cell>>::new();
    for warp in &map.warps {
        seeds.entry(&warp.map).or_default().push(warp.at);
    }
    let (w, h) = (map.width() as i32, map.height() as i32);
    for joined in &map.connections {
        let edge = (0..w).flat_map(|x| [Cell(x, 0), Cell(x, h - 1)]).chain((0..h).flat_map(|y| [Cell(0, y), Cell(w - 1, y)]));
        seeds.entry(&joined.map).or_default().extend(edge.filter(|&c| walked(c)));
    }
    seeds
}

fn reach(map: &firered_native_prototype::Map, to: Cell, stand: &std::collections::HashSet<(i32, i32)>) -> Reached {
    let walked = |c: Cell| map.in_bounds(c) && !stand.contains(&(c.0, c.1)) && (map.terrain_walkable(c) || firered_native_prototype::surfable_behavior(map.behavior(c)));
    let seeds = seeds(map, &walked);
    let mut reached = Reached { map: map.id.clone(), ..Reached::default() };
    for (name, from) in seeds {
        reached.all.insert(name.to_owned());
        let mut seen: std::collections::HashSet<(i32, i32)> = from.iter().map(|c| (c.0, c.1)).collect();
        let mut open = from;
        while let Some(at) = open.pop() {
            if at == to {
                reached.ways.insert(name.to_owned());
                break;
            }
            for d in [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)] {
                let mut next = at.offset(d);
                if map.in_bounds(next) && firered_native_prototype::ledge_jump(map.behavior(next), d) {
                    next = next.offset(d);
                } else if !walked(next) && next != to {
                    continue;
                }
                // (a start on a cell that is no floor, an arrival's doorway, is stepped onto only from floor)
                if map.in_bounds(next) && (walked(next) || map.warps.iter().any(|w| w.at == next)) && seen.insert((next.0, next.1)) {
                    open.push(next);
                }
            }
        }
    }
    reached
}

/// A trigger of the scene's own line: its cells are named apart by their place in it (BattleBikersTriggerLeft, ...MidRight).
fn own_line(about: &str, script: &str) -> bool {
    let stem = |name: &str| {
        let mut name = name.rsplit("_EventScript_").next().unwrap_or(name);
        while let Some(shorter) = ["Left", "Mid", "Right", "Top", "Bottom"].iter().find_map(|side| name.strip_suffix(side)) {
            name = shorter;
        }
        name.to_owned()
    };
    let scene = about.split_once(": ").map(|(_, rest)| rest.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or(""));
    scene.is_some_and(|scene| !scene.is_empty() && stem(scene) == stem(script))
}

#[test]
fn a_scene_s_own_trigger_line_is_not_in_its_way() {
    let about = "three_island: BattleBikersTriggerLeft (walk into the line), at the start of leg";
    assert!(own_line(about, "ThreeIsland_EventScript_BattleBikersTriggerMidRight"));
    assert!(!own_line(about, "ThreeIsland_EventScript_BikerBossIntroTrigger"));
}

/// What a player walking in from a door meets on the way to a scene's start.
#[derive(Debug, PartialEq)]
enum WalkedIn {
    Reached,
    /// Every way there crosses a cell that acts (a trigger, a trainer's sight): the first of them on the shortest way.
    Stopped(Cell),
    /// No way but through a wall, a person or another door.
    Shut,
}

/// The shortest walk from `from` to `to`, its cells in order; None where there is none. `shunned`: cells walked round.
fn way_in(map: &firered_native_prototype::Map, from: Cell, to: Cell, stand: &std::collections::HashSet<(i32, i32)>, shunned: &std::collections::HashSet<(i32, i32)>) -> Option<Vec<Cell>> {
    let mut came = std::collections::HashMap::from([((from.0, from.1), from)]);
    let mut open = std::collections::VecDeque::from([from]);
    while let Some(at) = open.pop_front() {
        if at == to {
            let mut path = vec![at];
            while *path.last().unwrap() != from {
                let back = *path.last().unwrap();
                path.push(came[&(back.0, back.1)]);
            }
            path.reverse();
            return Some(path);
        }
        for d in [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)] {
            let mut next = at.offset(d);
            if map.in_bounds(next) && firered_native_prototype::ledge_jump(map.behavior(next), d) {
                next = next.offset(d);
            } else if !map.in_bounds(next) || next != to && !(map.terrain_walkable(next) || firered_native_prototype::surfable_behavior(map.behavior(next))) {
                continue;
            }
            let held = next != to && (stand.contains(&(next.0, next.1)) || shunned.contains(&(next.0, next.1)) || map.warps.iter().any(|w| w.at == next));
            if map.in_bounds(next) && !held && !came.contains_key(&(next.0, next.1)) {
                came.insert((next.0, next.1), at);
                open.push_back(next);
            }
        }
    }
    None
}

/// The key held for each step of a walk (a ledge's jump is one press).
fn keys_of(path: &[Cell]) -> Vec<Cell> {
    path.windows(2).map(|w| Cell((w[1].0 - w[0].0).signum(), (w[1].1 - w[0].1).signum())).collect()
}

/// Blind spot 7's step 9: the walk in is pressed with the player's own keys, from the door to the scene's start, so the game's rules
/// of a step (its height, what stands there, what a step starts) have their say. `app` is a second rig of the same start: nothing
/// done here reaches the scene. -> the cell the keys stopped on, short of the start.
fn pressed_in(app: &mut App, map: &str, path: &[Cell]) -> Option<Cell> {
    for _ in 0..600 {
        if quiet(app) && !battle_on(app) {
            break;
        }
        key(app, None, false, true);
    }
    let (&door, keys) = (path.first()?, keys_of(path));
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        // (a start the entry leaves on another map, or in a script's hands, is not walked)
        if sim.game.map != map {
            return None;
        }
        let level = sim.world.map(map).elevation(door);
        (sim.game.position, sim.game.facing, sim.game.elevation) = (door, keys.first().copied()?, level);
        let free = firered_native_prototype::free::Controller::new(&sim.game);
        sim.free = free;
    }
    for (direction, next) in keys.iter().zip(&path[1..]) {
        // (a cell takes under a second of frames at a walk, a turn one press more; a wild battle on the way is won by `key`)
        for _ in 0..240 {
            key(app, Some(*direction), false, false);
            if !battle_on(app) && (app.world().resource::<Simulation>().game.position == *next || app.world().resource::<Field>().active()) {
                break;
            }
        }
        let at = app.world().resource::<Simulation>().game.position;
        if at != *next || app.world().resource::<Field>().active() {
            return Some(at).filter(|_| at != *path.last().unwrap());
        }
    }
    None
}

#[test]
fn a_walk_s_keys_are_the_steps_between_its_cells() {
    let path = [Cell(1, 1), Cell(2, 1), Cell(2, 2), Cell(2, 4)];
    assert_eq!(keys_of(&path), [Cell(1, 0), Cell(0, 1), Cell(0, 1)], "a ledge is one press");
    let mut map = firered_native_prototype::Map::empty("room", ["...", ".#.", "..."].iter().map(|r| r.to_string()).collect(), Cell(0, 0));
    map.cells = map.tiles.concat().bytes().map(|b| if b == b'#' { 0x0400 } else { 0 }).collect();
    let nobody = std::collections::HashSet::new();
    let way = way_in(&map, Cell(0, 1), Cell(2, 1), &std::collections::HashSet::from([(1, 0)]), &nobody).expect("round below");
    assert_eq!(way, [Cell(0, 1), Cell(0, 2), Cell(1, 2), Cell(2, 2), Cell(2, 1)]);
}

/// The walk from the door `from` to the start `to`. Unlike `reach`, another door on the way is not walked through (it takes the
/// player away), and `acts` are the cells whose step starts something before the scene does; the start itself may be one.
fn walked_in(map: &firered_native_prototype::Map, from: Cell, to: Cell, stand: &std::collections::HashSet<(i32, i32)>, acts: &std::collections::HashSet<(i32, i32)>) -> WalkedIn {
    let way = |shunned: &std::collections::HashSet<(i32, i32)>| way_in(map, from, to, stand, shunned);
    if way(acts).is_some() {
        return WalkedIn::Reached;
    }
    match way(&Default::default()) {
        Some(path) => path.into_iter().find(|c| *c != to && acts.contains(&(c.0, c.1))).map_or(WalkedIn::Reached, WalkedIn::Stopped),
        None => WalkedIn::Shut,
    }
}

#[test]
fn a_walk_in_stops_at_what_acts_and_never_goes_through_another_door() {
    // A wall with one gap between the door at the left and the start at the right.
    let mut map = firered_native_prototype::Map::empty("room", ["..#..", ".....", "..#.."].iter().map(|s| s.to_string()).collect(), Cell(0, 0));
    map.cells = map.tiles.concat().bytes().map(|b| if b == b'#' { 0x0400 } else { 0 }).collect();
    let door = |x: i32, y: i32, to: &str| serde_json::from_value(serde_json::json!({"at": [x, y], "map": to, "to": [0, 0], "source_index": 0})).unwrap();
    map.warps = vec![door(0, 1, "town")];
    let (nobody, gap) = (std::collections::HashSet::new(), std::collections::HashSet::from([(2, 1)]));
    let walk = |map: &firered_native_prototype::Map, acts: &std::collections::HashSet<(i32, i32)>| walked_in(map, Cell(0, 1), Cell(4, 1), &nobody, acts);
    assert_eq!(walk(&map, &nobody), WalkedIn::Reached);
    assert_eq!(walk(&map, &gap), WalkedIn::Stopped(Cell(2, 1)), "the trigger in the only way");
    let mut wide = map.clone();
    wide.cells[2] = 0;
    assert_eq!(walk(&wide, &gap), WalkedIn::Reached, "a way round it");
    map.warps.push(door(2, 1, "cellar"));
    assert_eq!(walk(&map, &nobody), WalkedIn::Shut, "the second door takes the player away");
}

/// The ways in from which no walk gets to `to` before something acts, each with the first acting cell on the way.
fn stops_in(map: &firered_native_prototype::Map, to: Cell, stand: &std::collections::HashSet<(i32, i32)>, acts: &std::collections::HashSet<(i32, i32)>) -> std::collections::BTreeMap<String, Cell> {
    let walked = |c: Cell| map.in_bounds(c) && !stand.contains(&(c.0, c.1)) && (map.terrain_walkable(c) || firered_native_prototype::surfable_behavior(map.behavior(c)));
    let mut out = std::collections::BTreeMap::new();
    for (name, from) in seeds(map, &walked) {
        let mut first = None;
        let through = from.iter().any(|&f| match walked_in(map, f, to, stand, acts) {
            WalkedIn::Reached => true,
            WalkedIn::Stopped(at) => {
                first.get_or_insert(at);
                false
            }
            WalkedIn::Shut => false,
        });
        if let (false, Some(at)) = (through, first) {
            out.insert(name.to_owned(), at);
        }
    }
    out
}

/// The ways our walk in is stopped from and FireRed's gets through, where both starts are of one map.
fn ways_stopped(made: &Reached, firered: &Reached) -> Vec<(String, Cell)> {
    if made.map != firered.map {
        return Vec::new();
    }
    made.stopped.iter().filter(|(w, _)| firered.ways.contains(*w) && !firered.stopped.contains_key(*w)).map(|(w, at)| (w.clone(), *at)).collect()
}

#[test]
fn a_walk_in_stopped_only_on_ours_is_named_by_its_way() {
    // Two doors: the town's way to the start crosses the one gap, the cellar's lies on the start's side of the wall.
    let mut map = firered_native_prototype::Map::empty("room", ["..#..", ".....", "..#.."].iter().map(|s| s.to_string()).collect(), Cell(0, 0));
    map.cells = map.tiles.concat().bytes().map(|b| if b == b'#' { 0x0400 } else { 0 }).collect();
    let door = |x: i32, y: i32, to: &str| serde_json::from_value(serde_json::json!({"at": [x, y], "map": to, "to": [0, 0], "source_index": 0})).unwrap();
    map.warps = vec![door(0, 1, "town"), door(4, 0, "cellar")];
    let (nobody, gap) = (std::collections::HashSet::new(), std::collections::HashSet::from([(2, 1)]));
    let at = |acts: &std::collections::HashSet<(i32, i32)>| {
        let mut r = reach(&map, Cell(4, 1), &nobody);
        r.stopped = stops_in(&map, Cell(4, 1), &nobody, acts);
        r
    };
    let (made, firered) = (at(&gap), at(&nobody));
    assert_eq!(ways_stopped(&made, &firered), [("town".to_owned(), Cell(2, 1))]);
    assert!(ways_stopped(&made, &made).is_empty(), "FireRed stops it too");
}

/// The ways FireRed's start is reached by that ours is not (ways our map has at all), where both starts are of one map.
fn ways_lost(made: &Reached, firered: &Reached) -> Vec<String> {
    if made.map != firered.map {
        return Vec::new();
    }
    firered.ways.iter().filter(|w| made.all.contains(*w) && !made.ways.contains(*w)).cloned().collect()
}

#[test]
fn a_start_is_reached_from_a_door() {
    // A room with two doors, a wall across it: the way between them shut (the MANSION), and a cell walled in (behind a counter).
    let mut map = firered_native_prototype::Map::empty("room", ["..#..#.", "..#..#.", "..#..##"].iter().map(|s| s.to_string()).collect(), Cell(0, 0));
    let door = |x: i32, to: &str| serde_json::from_value(serde_json::json!({"at": [x, 2], "map": to, "to": [0, 0], "source_index": 0})).unwrap();
    map.warps = vec![door(0, "town"), door(4, "cellar")];
    map.cells = map.tiles.concat().bytes().map(|b| if b == b'#' { 0x0400 } else { 0 }).collect();
    let nobody = std::collections::HashSet::new();
    let ways = |c: Cell| ways_in(&map, c, &nobody).ways.into_iter().collect::<Vec<_>>();
    assert_eq!(ways(Cell(1, 0)), ["town"]);
    assert_eq!(ways(Cell(3, 0)), ["cellar"]);
    assert!(ways(Cell(6, 0)).is_empty() && ways(Cell(2, 0)).is_empty(), "walled in, and a wall");
    assert_eq!(ways_in(&map, Cell(6, 0), &nobody).all.len(), 2);
    let mut open = map.clone();
    open.cells[2] = 0;
    assert_eq!(ways_lost(&ways_in(&map, Cell(3, 0), &nobody), &ways_in(&open, Cell(3, 0), &nobody)), ["town"], "one way in of FireRed's two is shut");
    // One who stands in that gap shuts it as a wall does.
    let guard = std::collections::HashSet::from([(2, 0)]);
    assert_eq!(ways_lost(&ways_in(&open, Cell(3, 0), &guard), &ways_in(&open, Cell(3, 0), &nobody)), ["town"]);
}

/// The rig's own app with the start `spec`'s world, game and state in it, or why the scene is not judged.
fn stand(spec: &str, on: &Ground) -> Result<(App, firered_native_prototype::TestPath), End> {
    let mut game = Game::new_game(&on.world, &on.intro);
    let mut session = match state_maker::scene(spec, &mut game, &on.world, &on.intro) {
        Ok(session) => session,
        Err(e) => return Err(End::NotJudged(format!("the state does not load: {e}"))),
    };
    let Some(map) = on.world.maps.iter().find(|m| m.id == game.map) else { return Err(End::NotJudged(format!("no map {}", game.map))) };
    // (an arrival stands in its doorway, which is no floor)
    if game.surf.is_none() && !map.terrain_walkable(game.position) && !map.warps.iter().any(|w| w.at == game.position) {
        return Err(End::NotJudged(format!("start cell not walked: {} {},{}", game.map, game.position.0, game.position.1)));
    }
    let reached = ways_in(&ground_walked_in(&on.world, map, true), game.position, &Default::default());
    STOOD.set(reached);
    // (an egg waiting at the Day Care, check C04: the party's first two are left there and the egg's number drawn, as the game keeps it)
    if egg_waits(spec) {
        let data = &session.data;
        for _ in 0..2 {
            if let Err(e) = firered_native_prototype::breeding::store(data, &mut session.state, 0) {
                return Err(End::NotJudged(format!("the Day Care does not take them: {e}")));
            }
        }
        session.state.day_care.offspring = 0x1234;
        session.state.events.flag_set(firered_native_prototype::breeding::FLAG_PENDING_DAYCARE_EGG);
    }
    // The rig's own app with the scene's world, game and state in it.
    let (mut app, dir) = rig_unentered("pallet", on.world.map("pallet").spawn, false, &[]);
    // (a technique's line and its show are a field system of their own: STRENGTH's at a boulder waits for its press)
    app.add_systems(Update, super::super::field_move_use::drive);
    app.insert_resource(session);
    app.insert_resource(Field::new(0).on(&on.world));
    // What play has and the rig leaves empty: the marts' lists, and the names of the buttons a line of the game's own says.
    let shops = firered_native_prototype::shops::Shops::load(&firered_native_prototype::game_data("shops.json")).unwrap();
    app.insert_resource(super::super::shop_screen::ShopScreen::new(shops));
    app.world_mut().resource_mut::<Field>().buttons = button_names();
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        sim.free = firered_native_prototype::free::Controller::new(&game);
        sim.world = on.world.clone();
        sim.game = game;
    }
    Ok((app, dir))
}

/// The prompt bar's names for the keyboard, as `note_device` gives them to the field in play.
fn button_names() -> std::collections::HashMap<String, String> {
    super::super::field_hud::prompts(false, &Default::default(), false, None, true).into_iter().map(|(glyph, action)| (action, glyph)).collect()
}

/// The script an `about` names ("map: Script (how)").
fn script_of(about: &str) -> &str {
    about.split_once(": ").map_or("", |(_, rest)| rest.split([' ', ',']).next().unwrap_or(""))
}

/// Where a floor switch's push is made from: the boulder a cell short of the switch and the player a cell behind it, the first way
/// both cells are free. (the way, the boulder's cell, the player's cell)
fn push_from(switch: Cell, free: &dyn Fn(Cell) -> bool) -> Option<(Cell, Cell, Cell)> {
    [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)].into_iter().find_map(|way| {
        let back = Cell(-way.0, -way.1);
        let boulder = switch.offset(back);
        let player = boulder.offset(back);
        (free(boulder) && free(player)).then_some((way, boulder, player))
    })
}

/// A scene of a floor switch (the script of a cell a boulder presses, MB_STRENGTH_BUTTON) starts one push from it: a walked leg's
/// start is many pushes away, and only the switch's own script is asked here (that every boulder can get to its switch is the puzzle
/// tests'). The way to push, when such a start was made.
fn set_at_the_switch(app: &mut App, about: &str) -> Option<Cell> {
    let name = script_of(about);
    if name.is_empty() {
        return None;
    }
    let at = app.world().resource::<Simulation>().game.map.clone();
    let switch = {
        let field = app.world().resource::<Field>();
        let map = app.world().resource::<Simulation>().world.map(&at);
        let coords = field.actor_data.maps.get(&at)?.coords.iter();
        let mut named = coords.filter(|c| c.script == name || c.script.ends_with(&format!("_{name}")));
        named.find(|c| map.behavior(c.at) == firered_native_prototype::MB_STRENGTH_BUTTON)?.at
    };
    let (way, boulder, player) = {
        let field = app.world().resource::<Field>();
        let map = app.world().resource::<Simulation>().world.map(&at);
        push_from(switch, &|c| map.terrain_walkable(c) && !field.actors.actors.iter().any(|a| a.present && a.at == c && a.object.script != "EventScript_StrengthBoulder"))?
    };
    let actors = &mut app.world_mut().resource_mut::<Field>().actors.actors;
    // (a boulder already there is the one; else the nearest is brought)
    if !actors.iter().any(|a| a.present && a.at == boulder) {
        let far = |c: Cell| (c.0 - boulder.0).abs() + (c.1 - boulder.1).abs();
        actors.iter_mut().filter(|a| a.present && a.object.script == "EventScript_StrengthBoulder").min_by_key(|a| far(a.at))?.at = boulder;
    }
    let mut sim = app.world_mut().resource_mut::<Simulation>();
    let elevation = sim.world.map(&at).elevation(player);
    (sim.game.position, sim.game.facing, sim.game.elevation) = (player, way, elevation);
    let free = firered_native_prototype::free::Controller::new(&sim.game);
    sim.free = free;
    app.world_mut().resource_mut::<Session>().state.events.flag_set(firered_native_prototype::field_move::FLAG_SYS_USE_STRENGTH);
    // The world learns where the boulder stands: a boulder moved in the actors alone is walked through, never pushed.
    app.world_mut().resource_scope::<Field, _>(|world, field| {
        world.resource_scope::<Session, _>(|world, session| {
            field.actors.sync(&mut world.resource_mut::<Simulation>().world, &session.state);
        });
    });
    Some(way)
}

/// The boulders' own part of surf_field.rs `drive`, which is not in the rig: one that has come to rest on a hole falls through, one
/// on a floor switch runs the switch's script.
fn boulders(app: &mut App) {
    app.world_mut().resource_scope::<Field, _>(|world, mut field| {
        world.resource_scope::<Session, _>(|world, mut session| {
            let sim = &mut *world.resource_mut::<Simulation>();
            field.actors.advance_falls(&mut sim.world);
            for _ in field.actors.boulders_through_holes(&sim.world, &mut session.state) {
                sim.dirty = true;
            }
            let can_run = sim.game.pending_script.is_none() && !field.active();
            let field = &mut *field;
            let coords = field.actor_data.maps.get(&sim.game.map).map(|m| m.coords.as_slice()).unwrap_or(&[]);
            if let Some(script) = field.actors.boulder_buttons(&sim.world, coords, can_run).into_iter().next() {
                sim.game.pending_script = Some((script, String::new()));
                sim.game.script_locked = true;
            }
        });
    });
}

/// The scene `spec` names (its list, then #its id) asks for an egg waiting at the Day Care (`"egg_waiting": true`).
fn egg_waits(spec: &str) -> bool {
    let Some((path, id)) = spec.split_once('#') else { return false };
    let list: serde_json::Value = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    list["scenes"][id]["egg_waiting"].as_bool() == Some(true)
}

fn events(app: &App) -> (Vec<u8>, Vec<u16>) {
    let e = &app.world().resource::<Session>().state.events;
    (e.flags.clone(), e.vars.clone())
}

/// The start of `spec` played to its end on `on`. `about` is the recipe's own line.
fn play(spec: &str, about: &str, facts: &[Fact], on: &Ground) -> End {
    // (a thing whose made cell has no side to press from: named for the made world, never stood inside to pass)
    if about.contains(" (no free side") {
        return End::NotJudged(format!("NOT PLAYED: {about}"));
    }
    let (mut app, _dir) = match stand(spec, on) {
        Ok(stood) => stood,
        Err(end) => return end,
    };
    let talk = about.contains(" (press A)");
    CHOSEN.set(rows_named(about));
    let expects = expects_of(about);
    let mut ran = std::collections::BTreeSet::new();
    let mut fought = 0usize;
    // A scene that pushes a boulder starts with STRENGTH already used (the recipe's badges and moves let the player; the question
    // at the boulder is not this scene).
    if about.contains("push the boulder") {
        app.world_mut().resource_mut::<Session>().state.events.flag_set(firered_native_prototype::field_move::FLAG_SYS_USE_STRENGTH);
    }
    let mut line = !talk && turns_to_a_line(about, state_maker::walks_into_line(spec));
    let (mut facing, at) = {
        let game = &app.world().resource::<Simulation>().game;
        (game.facing, game.map.clone())
    };
    let before = events(&app);
    let mut stood: std::collections::HashMap<u16, Cell> = Default::default();
    let mut striding: std::collections::HashMap<u16, Cell> = Default::default(); // (who was in a walk a frame ago, and where)
    // (where each of the start's map was last seen on it: a warp's map numbers its own people alike)
    let mut home: std::collections::HashMap<u16, Cell> = Default::default();
    let mut on_map = String::new();
    let mut stepped = None;
    HIDES.with_borrow_mut(Vec::clear);
    let mut first: std::collections::HashMap<u16, Cell> = Default::default();
    let mut trail: Vec<(u16, Cell)> = Vec::new();
    // (each person's cells in the order stood on: `trail` keeps a cell once, so a step straight back shows only here)
    let mut path: std::collections::BTreeMap<u16, Vec<Cell>> = Default::default();
    let mut speakers = std::collections::BTreeSet::new();
    // (every line said, named or not, and where the run went quiet: what the log did not keep for pewter-4, ssanne_2f_corridor-3
    // and safari_zone_entrance-4)
    let mut heard = String::new();
    let mut battles = Vec::new();
    // (who is walking, and the walks that have ended)
    let mut going = std::collections::BTreeMap::<u16, Cell>::new();
    WALKED.with_borrow_mut(Vec::clear);
    // (the player's walk in hand: its map, the cell it began on and the last one seen on that map)
    let mut red = None::<(String, Cell, Cell)>;
    let mut started = false;
    let mut boxes = 0;
    let mut sailed = false;
    // Where the player stood last on the start's map, and whether the script walked him.
    let (mut stood_last, mut walked, mut was) = (None, false, None::<(String, Cell)>);
    // The map's entry: it may start the scene itself, and a scene that stops at a message goes on at A, as in play.
    let came = {
        let game = &app.world().resource::<Simulation>().game;
        (game.map.clone(), game.position)
    };
    // (the entry's own script may walk him before the scene's step is looked at: the Safari's way out. It is a walk of the scene's
    // on either grid: a second ask on one of them only was read as a walk the other lacks, safari_zone_entrance-4)
    let mut entry_walked = false;
    let mut entry_was = came.clone();
    // The state the scene is given, for what acts on a walk in (the entry's own run may move its variables on).
    let given = (app.world().resource::<Session>().state.clone(), app.world().resource::<Simulation>().game.elevation);
    // Who the frame before showed (for one taken away in view), and the speakers already looked for from play's view.
    let (mut shown, mut looked) = (Vec::<(u16, Cell)>::new(), std::collections::BTreeSet::<(String, u16)>::new());
    for n in 0..6000u32 {
        let press = waits_for_a_message(&app) && n % 4 == 0;
        // (a start on a trigger's own cell plays its whole scene here: what is said is the scene's, on this grid as on the other)
        hear(&app, &mut heard, &mut speakers);
        run_frame(&mut app, press);
        hear(&app, &mut heard, &mut speakers);
        // (a start on a trigger's own cell fights its battle here, before the scene's own step: it is that scene's battle too)
        if battle_on(&app) {
            battles.push(foe(&app));
            fought += 1;
            end_battle(&mut app, won_as(about));
        }
        // A line said, or the player moved with no input: a script of the map's entry has him (it may say nothing).
        let game = &app.world().resource::<Simulation>().game;
        started |= said(&app).is_some() || (game.map.clone(), game.position) != came;
        // (on any map the entry's script takes him to: the harbour's arrival plays to its end here on one grid and past it on the other)
        let now = (game.map.clone(), game.position);
        entry_walked |= stepped_on_a_map(&entry_was, &now);
        entry_was = now;
        if n > 4 && quiet(&app) && !battle_on(&app) {
            break;
        }
    }
    // The ways in once more with the scene's standing people on them (one who wanders walks out of the way).
    {
        let (sim, field) = (app.world().resource::<Simulation>(), app.world().resource::<Field>());
        if let Some(map) = sim.world.maps.iter().find(|m| m.id == came.0 && sim.game.map == came.0) {
            let stand = field.actors.actors.iter().filter(|a| a.present && a.visible && stands_in_the_way(&a.object.graphics, a.object.movement) && a.at != came.1)
                .map(|a| (a.at.0, a.at.1)).collect();
            // (what the story opens stands open for the walks: a gate, a quiz door, a card's; a fall arrives where no door is)
            let shut_map = map;
            let map = &ground_walked_in(&sim.world, shut_map, false);
            let mut reached = ways_in(&ground_walked_in(&sim.world, shut_map, true), came.1, &stand);
            let mut acts: std::collections::HashSet<(i32, i32)> = field.actors.actors.iter().filter(|a| a.present && a.visible && a.object.trainer_type != 0)
                .flat_map(|a| (1..=i32::from(a.object.trainer_sight)).map(|k| (a.at.0 + a.facing.0 * k, a.at.1 + a.facing.1 * k))).collect();
            if let Some(line) = field.line_map(&came.0) {
                let live = |c: &&firered_native_prototype::actors::Coord| matches!(line.coord_at(c.at, if c.elevation == 0 { given.1 } else { c.elevation }, &given.0), Ok(Some(_)));
                acts.extend(line.coords.iter().filter(live).filter(|c| !own_line(about, &c.script)).map(|c| (c.at.0, c.at.1)));
            }
            reached.stopped = stops_in(map, came.1, &stand, &acts);
            // (the first door whose way meets nothing that acts is walked with the keys)
            let walled = |c: Cell| map.terrain_walkable(c) && !stand.contains(&(c.0, c.1));
            let doors = seeds(map, &walled);
            let path = reached.ways.iter().filter(|w| !reached.stopped.contains_key(w.as_str()))
                .find_map(|w| doors.get(w.as_str())?.iter().find_map(|&d| way_in(map, d, came.1, &stand, &acts)).map(|p| (w.clone(), p)));
            // (the keys meet a gate the scene's own state has shut: such a walk is not pressed)
            let open_now = |c: &Cell| (shut_map.terrain_walkable(*c) || firered_native_prototype::surfable_behavior(shut_map.behavior(*c)))
                && !field.actors.actors.iter().any(|a| a.present && a.visible && a.at == *c && taken_out(&a.object.graphics));
            if let Some((from, path)) = path.filter(|p| p.1.len() > 1 && p.1[1..].iter().all(open_now)) {
                if let Some(at) = self::stand(spec, on).ok().and_then(|(mut other, _)| pressed_in(&mut other, &came.0, &path)) {
                    println!("PROOF WALK OFF {spec} | to be read: the keys pressed from {from} stop at {},{} before the start", at.0, at.1);
                }
            }
            // (a start shut: the floor as the walks see it round it, `S` the start, `p` one who stands, so its cause is read from the log)
            if shut(&reached) {
                println!("PROOF SHUT {spec} | start {},{} | {}", came.1 .0, came.1 .1, floor_about(&ground_walked_in(&sim.world, shut_map, false), came.1, &stand));
            }
            // (after the second rig, whose standing recorded its own)
            STOOD.set(reached);
        }
    }
    // The map's entry may have moved the person the talk is with: he is talked to where he stands.
    if talk {
        go_to_the_person(&mut app, about);
    }
    // (a hidden item underfoot: USE on the ITEMFINDER, standing on it, as the Bag's Use starts it; the rig runs the search's own system)
    if about.contains(" (use the Itemfinder)") && quiet(&app) {
        use super::super::itemfinder_scene::{drive, ItemfinderScene};
        app.init_resource::<ItemfinderScene>().add_systems(Update, drive);
        app.world_mut().resource_mut::<ItemfinderScene>().begin();
        for _ in 0..4 {
            run_frame(&mut app, false);
        }
    }
    let switch = if talk { None } else { set_at_the_switch(&mut app, about) };
    if let Some(way) = switch {
        (facing, line) = (way, true);
    }
    // A walk starts as the game's own `--scene` makes it: stood before the nearest trigger of its line, facing into it.
    if quiet(&app) && line && switch.is_none() {
        let turned = {
            let sim = app.world().resource::<Simulation>();
            let (game, map) = (&sim.game, sim.world.map(&at));
            let state = &app.world().resource::<Session>().state;
            app.world().resource::<Field>().line_map(&at).and_then(|m| m.line_step(game.position, game.facing, game.elevation, state, &|c| map.terrain_walkable(c)).ok().flatten())
        };
        if let Some((stand, way)) = turned {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            let elevation = sim.world.map(&at).elevation(stand);
            (sim.game.position, sim.game.facing, sim.game.elevation) = (stand, way, elevation);
            let free = firered_native_prototype::free::Controller::new(&sim.game);
            sim.free = free;
            facing = way;
        }
    }
    let stood_at = {
        let game = &app.world().resource::<Simulation>().game;
        (game.map.clone(), game.position, game.facing)
    };
    if quiet(&app) && (talk || line) {
        // A step box whose script says nothing is over within its frame: the step onto it is its start.
        let (from, boxed) = {
            let game = &app.world().resource::<Simulation>().game;
            let ahead = game.position.offset(facing);
            let state = &app.world().resource::<Session>().state;
            let data = app.world().resource::<Field>().actor_data.maps.get(&at);
            (game.position, line && data.is_some_and(|m| !matches!(m.coord_at(ahead, game.elevation, state), Ok(None))))
        };
        for _ in 0..64 {
            let input = if talk { Input { direction: None, run: false, interact: true } } else { Input { direction: Some(facing), run: false, interact: false } };
            tick(&mut app, input);
            run_frame(&mut app, false);
            let game = &app.world().resource::<Simulation>().game;
            let on_box = boxed && game.position == from.offset(facing) && game.motion.is_none() && game.map == at;
            started |= on_box;
            if on_box || !idle(&app) || app.world().resource::<Simulation>().game.map != at {
                break;
            }
        }
    }
    // Things the player uses after the first script has ended (`| THEN: script, script`): a PC, a machine, the same person again.
    let mut then: std::collections::VecDeque<&str> = then_of(about).into();
    let mut since = 0;
    let mut credits = false; // (the HALL OF FAME has been gone through: what follows on the Plateau is the credits)
    for n in 0..CAP {
        started |= !idle(&app) || battle_on(&app);
        if !expects.is_empty() && app.world().resource::<Field>().active() {
            ran.insert(app.world().resource::<Field>().script_label.clone());
        }
        sailed |= app.world().resource::<Field>().departure.begun();
        // (the HALL OF FAME's record screen is not in the rig: gone through with A, it is put away as the screen itself does)
        if n % 4 == 0 && app.world().resource::<Field>().hall_of_fame != 0 {
            app.world_mut().resource_mut::<Field>().hall_of_fame = 0;
            credits = true;
        }
        {
            let game = &app.world().resource::<Simulation>().game;
            let moved = was.as_ref().is_some_and(|(map, cell)| *map == game.map && *cell != game.position);
            walked |= moved;
            // The player too, while a script walks him: a door's own cell is floor to him, and water to one who surfs.
            let scripted = app.world().resource::<Field>().active();
            if moved && scripted && stepped.is_none() && steps_are_judged(&on.world) && game.mount.is_none() {
                let sim = app.world().resource::<Simulation>();
                if let Some(m) = sim.world.maps.iter().find(|m| m.id == game.map) {
                    let floor = m.terrain_walkable(game.position) || m.warps.iter().any(|w| w.at == game.position);
                    let people: Vec<(u16, Cell)> = app.world().resource::<Field>().actors.actors.iter().filter(|a| a.present && a.visible).map(|a| (a.object.local_id, a.at)).collect();
                    stepped = bad_step(0xff, game.position, floor, &others_of(credits, &game.map, 0xff, &people, game.position));
                    if stepped.is_some() {
                        // (the player's too: the map and who stood there, without which a fault on each map cannot be told apart)
                        let here: Vec<(u16, Cell)> = app.world().resource::<Field>().actors.actors.iter().filter(|a| a.present && a.visible).map(|a| (a.object.local_id, a.at)).collect();
                        println!("{}", bump_line(&game.map, 0xff, game.position, &here, game.position));
                    }
                }
            }
            was = Some((game.map.clone(), game.position));
            if game.map == at {
                stood_last = Some(game.position);
            }
        }
        {
            let (field, sim) = (app.world().resource::<Field>(), app.world().resource::<Simulation>());
            if on_map != sim.game.map {
                HIDES.with_borrow_mut(Vec::clear);
                stood.clear();
                striding.clear();
                shown.clear();
                first.clear();
                trail.clear();
                path.clear();
                going.clear();
                on_map = sim.game.map.clone();
            }
            let here: Vec<(u16, Cell)> = field.actors.actors.iter().filter(|a| a.present && a.visible).map(|a| (a.object.local_id, a.at)).collect();
            for p in &here { if !trail.contains(p) { trail.push(*p); } }
            // On the made world, two things a player would see that the walks and words do not tell (to be read, not verdicts).
            if on.world.laid.is_some() {
                let map = sim.world.map(&sim.game.map);
                let player = sim.game.position;
                if field.active() && !field.fade.is_held() {
                    let still: Vec<u16> = field.actors.actors.iter().filter(|a| a.present).map(|a| a.object.local_id).collect();
                    let doors: Vec<Cell> = map.warps.iter().map(|w| w.at).collect();
                    for (id, at) in gone_in_view(&shown, &still, player, &doors) {
                        println!("PROOF TO BE READ {spec} | person {id} is taken away in view at {},{} (RED at {},{})", at.0, at.1, player.0, player.1);
                    }
                }
                let speaker = sim.game.dialogue.as_ref().map(|d| &d.0).filter(|tag| !tag.is_empty()).zip(field.came().or(Some(field.selected).filter(|&id| id != 0)));
                let man = |id: u16| field.actors.actors.iter().find(|a| a.object.local_id == id).is_none_or(|a| may_be_the_speaker(&a.object.graphics));
                if let Some((tag, id)) = speaker.filter(|(tag, id)| man(*id) && looked.insert((tag.to_string(), *id))) {
                    let folder = std::env::var_os("FR3D_WORLD_ZONES").map(std::path::PathBuf::from);
                    let at = here.iter().find(|p| p.0 == id).map(|p| p.1);
                    if let (Some(folder), Some(at)) = (folder, at) {
                        let drawn = sim.world.laid.as_deref().map_or_else(|| vec![(map.id.clone(), Cell::default())], |laid| laid.about(&map.id, player, &[], (0, 0)));
                        let tops = world_zone::solid(&folder, &drawn, map.layout_showing());
                        let ground = |c: Cell| ([c.0 as f32, c.1 as f32], map.heights.get(c.1.max(0) as usize * map.width() + c.0.max(0) as usize).copied().unwrap_or(0.));
                        let view = firered_native_prototype::riding::view_of(&map.id, Some(true)).map(|v| (v.pitch, v.boom));
                        if view.is_some_and(|view| speaker_hidden(|c| tops.get(&c).copied(), ground(player), ground(at), view)) {
                            println!("PROOF TO BE READ {spec} | {tag} speaks hidden (person {id} at {},{}, RED at {},{})", at.0, at.1, player.0, player.1);
                        }
                    }
                }
            }
            shown = here.clone();
            for a in &field.actors.actors {
                let id = a.object.local_id;
                if field.active() && a.present && field.actors.moving(id) {
                    going.entry(id).or_insert(a.at);
                } else if let Some(began) = going.remove(&id) {
                    let others = here.iter().filter(|p| p.0 != id).copied().collect();
                    WALKED.with_borrow_mut(|w| w.push(Walk { who: id, map: sim.game.map.clone(), end: a.at, player: sim.game.position, others, moved: a.at != began, sight: a.object.trainer_sight }));
                }
            }
            // The player's: a walk onto a warp may leave the map in the same tick, so its own map's last cell is the end. A turn is no walk.
            if field.actors.player_walking() {
                let (map, at) = (sim.game.map.clone(), sim.game.position);
                match &mut red {
                    Some((of, _, last)) if *of == map => *last = at,
                    Some(_) => {}
                    None => red = Some((map, at, at)),
                }
            } else if let Some((map, began, last)) = red.take() {
                let same = map == sim.game.map;
                let end = if same { sim.game.position } else { last };
                if end != began {
                    let others = if same { here.clone() } else { Vec::new() };
                    WALKED.with_borrow_mut(|w| w.push(Walk { who: 0xff, map, end, player: end, others, moved: true, sight: 0 }));
                }
            }
            for &(id, at) in &here { let cells = path.entry(id).or_default(); if cells.last() != Some(&at) { cells.push(at); } }
            let left = HIDES.with_borrow_mut(|due| still_in_view(due, |id| field.actors.moving(id), |id| here.iter().any(|p| p.0 == id)));
            stepped = stepped.or(left);
            // (only a walk that was on a frame ago: a person set down elsewhere, added again or gone through a way in stands, he does
            // not walk, when it happens)
            let walked_last = std::mem::replace(&mut striding, here.iter().copied().filter(|p| field.actors.moving(p.0)).collect());
            for &(id, at) in &here {
                first.entry(id).or_insert(at);
                if sim.game.map == came.0 {
                    home.insert(id, at);
                }
                let was = stood.insert(id, at);
                if stepped.is_none() && steps_are_judged(&on.world) && field.actors.moving(id) {
                    stepped = walked_last.get(&id).and_then(|&was| leapt(id, was, at));
                }
                if was.is_some_and(|was| was != at) && stepped.is_none() && (steps_are_judged(&on.world) || OVERLAPS_TOO.get()) {
                    // (FireRed's floor is the measure: only who stands on whom is asked of it)
                    // (a door's own cell is floor to a walker too, and so is the way through a machine's door the script has opened)
                    let floor = !steps_are_judged(&on.world) || through_opened(|c| field.teleporter.opened(c), at) || sim.world.maps.iter().find(|m| m.id == sim.game.map).is_none_or(|m| m.terrain_walkable(at) || m.warps.iter().any(|w| w.at == at));
                    let flies = field.actors.actors.iter().any(|a| a.object.local_id == id && step_stands(&a.object.graphics, false));
                    stepped = bad_step(id, at, floor || flies, &others_of(credits, &sim.game.map, id, &here, sim.game.position));
                    if stepped.is_some() {
                        println!("{}", bump_line(&sim.game.map, id, at, &here, sim.game.position));
                    }
                }
            }
        }
        if battle_on(&app) {
            if about.contains("(party balls)") {
                if let Err(why) = party_balls(spec, &mut app) {
                    return End::Failed(why);
                }
            }
            println!("PROOF BATTLE {spec} | {}", battle_fact(&app));
            // The battle is not what is proven here (only which Pokemon it is against): the player wins it.
            battles.push(foe(&app));
            fought += 1;
            end_battle(&mut app, won_as(about));
        }
        let asked = asked(&app);
        if let Some(request) = asked.as_ref().filter(|_| n % 4 == 0) {
            // A nickname is not given (NO); every other box is answered.
            let value = if said(&app).is_some_and(|l| l.to_lowercase().contains("nickname")) {
                0
            } else {
                boxes += 1;
                chosen(request, boxes - 1)
            };
            app.world_mut().resource_mut::<Field>().answer_choice(value, true);
        }
        // (A too while a script waits on a screen of its own, the Hall of Fame's: no line of the field's is up then)
        let screen = matches!(app.world().resource::<Field>().waiting, Some(Host::WaitState));
        let press = asked.is_none() && n % 4 == 0 && (screen || waits_for_a_message(&app) || app.world().resource::<Simulation>().game.dialogue.is_some());
        // (heard before the A that closes it too: a box of one page that came up this tick is gone after the frame)
        hear(&app, &mut heard, &mut speakers);
        run_frame(&mut app, press);
        hear(&app, &mut heard, &mut speakers);
        // (a box the game itself put up, with no script behind it, is closed by the player's A, as in play: not by the field's)
        if n % 4 == 2 && asked.is_none() && !app.world().resource::<Field>().active() && app.world().resource::<Simulation>().game.dialogue.is_some() {
            tick(&mut app, Input { direction: None, run: false, interact: true });
        }
        // (a shop the script opened is left with nothing bought)
        if n % 4 == 2 && app.world().resource::<super::super::shop_screen::ShopScreen>().shop.open {
            app.world_mut().resource_mut::<super::super::shop_screen::ShopScreen>().shop.open = false;
        }
        if n % 4 == 2 {
            answer_team(&mut app);
        }
        // (a walk the script gave the player is moved by the game's own ticks)
        if app.world().resource::<Simulation>().game.motion.is_some() {
            tick(&mut app, Input { direction: None, run: false, interact: false });
        }
        if n > since + 8 && quiet(&app) && !battle_on(&app) {
            if let Some(name) = then.pop_front() {
                go_to_the_person(&mut app, &format!("then: {name} (press A)"));
                (was, since) = (None, n);
                let mut answered_it = false;
                for _ in 0..64 {
                    tick(&mut app, Input { direction: None, run: false, interact: true });
                    run_frame(&mut app, false);
                    answered_it = !idle(&app);
                    if answered_it {
                        break;
                    }
                }
                if !answered_it && app.world().resource::<Field>().ended_because.is_empty() {
                    let game = &app.world().resource::<Simulation>().game;
                    return End::Failed(format!("nothing started at {name} ({} {},{} facing {},{})", game.map, game.position.0, game.position.1, game.facing.0, game.facing.1));
                }
                continue;
            }
            println!("FRAMES {n} {spec}"); // (the frame cap is set from the longest of these)
            let (field, sim) = (app.world().resource::<Field>(), app.world().resource::<Simulation>());
            println!("PROOF END {spec} | at {} {},{} | last script at {:?} | pending {:?}", sim.game.map, sim.game.position.0, sim.game.position.1, field.script_label, sim.game.pending_script);
            // (why a run went quiet with nothing said: who stands about him, which way he faces and what the script holds)
            let near: Vec<String> = field.actors.actors.iter().filter(|a| a.present && (a.at.0 - sim.game.position.0).abs() + (a.at.1 - sim.game.position.1).abs() <= 3)
                .map(|a| format!("{}:{} {},{}{}", a.object.local_id, a.object.graphics, a.at.0, a.at.1, if a.visible { "" } else { " unseen" })).collect();
            let named = about.split(" (").next().and_then(|h| h.split_once(": ")).map(|(_, n)| n);
            let there: Vec<(u16, Cell, bool)> = field.actors.actors.iter().filter(|a| named.is_some_and(|n| a.object.script.ends_with(n))).map(|a| (a.object.local_id, a.at, a.present && a.visible)).collect();
            println!("PROOF HELD {spec} | began at {},{} | the recipe's one {there:?} | faces {},{} | about him {near:?} | active {} waiting {} | ended because {:?}", stood_at.1.0, stood_at.1.1, sim.game.facing.0, sim.game.facing.1, field.active(), field.waiting.is_some(), field.ended_because);
            let hers = app.world().resource::<Field>().actor_data.maps.get("ssanne_exterior").and_then(|m| m.objects.iter().find(|o| o.graphics == "OBJ_EVENT_GFX_SS_ANNE"));
            let gone = hers.map(|o| o.flag != 0 && app.world().resource::<Session>().state.events.flag_get(o.flag));
            if let Some(said) = ship_line(&app.world().resource::<Simulation>().game.map, sailed, gone) {
                println!("{said} {spec}");
            }
            if !started && !about.contains("(arrive and stand)") {
                let (map, from, way) = &stood_at;
                let ahead = from.offset(*way);
                let (field, sim) = (app.world().resource::<Field>(), app.world().resource::<Simulation>());
                let there = sim.world.map(map);
                let person = field.actors.actors.iter().find(|a| a.present && a.at == ahead).map_or("nobody", |a| a.object.script.as_str());
                // (what the files cannot show of it: the heights, the step box ahead, the line's own cell to step from, who stands near)
                let state = &app.world().resource::<Session>().state;
                let elevation = sim.game.elevation;
                let data = field.actor_data.maps.get(map.as_str());
                let boxed = data.map(|m| match m.coord_at(ahead, elevation, state) { Ok(Some(_)) => "one in force", Ok(None) => "none in force", Err(_) => "one the game cannot run" });
                let line = field.line_map(map).map(|m| m.line_step(*from, *way, elevation, state, &|c| there.terrain_walkable(c)).map_err(|e| e.to_string()));
                let near: Vec<String> = field.actors.actors.iter().filter(|a| a.present && (a.at.0 - from.0).abs() + (a.at.1 - from.1).abs() <= 3)
                    .map(|a| format!("{}@{},{}{}", a.object.script, a.at.0, a.at.1, if a.visible { "" } else { " unseen" })).collect();
                println!("PROOF NOTHING {spec} | heights player {elevation}, from {}, ahead {} | step box ahead: {boxed:?} | line: {line:?} | near: {near:?}", there.elevation(*from), there.elevation(ahead));
                return End::Failed(format!("nothing started ({map} {},{} facing {},{}; ahead {}, {person}; ended {},{})", from.0, from.1, way.0, way.1,
                    if there.terrain_walkable(ahead) { "floor" } else { "no floor" }, sim.game.position.0, sim.game.position.1));
            }
            let (field, sim, after) = (app.world().resource::<Field>(), app.world().resource::<Simulation>(), events(&app));
            let people: Vec<(u16, Cell)> = field.actors.actors.iter().filter(|a| a.present && a.visible).map(|a| (a.object.local_id, a.at)).collect();
            let tagged = speakers.iter().find(|t| bad_tag(t)).map(|t| format!("{TAGGED}{t}"));
            let gone = |at: Cell, was: Cell| (at.0 - was.0, at.1 - was.1);
            let moved = people.iter().filter_map(|&(id, at)| first.get(&id).map(|&was| (id, gone(at, was)))).chain([(0, players_move(sim.game.map == stood_at.0, sim.game.position, stood_at.1))]).collect();
            let mut did = Changes { speakers: std::mem::take(&mut speakers), battles: std::mem::take(&mut battles), moved, walked: walked || entry_walked, ..changes((&before.0, &before.1), (&after.0, &after.1)) };
            for flag in not_compared(about) {
                did.flags.remove(&flag);
                did.vars.remove(&flag);
            }
            if battles_not_compared(about) {
                did.battles.clear();
            }
            // A script the game cannot go on with leaves the story where it was, however the flags read.
            let cut = Some(&field.ended_because).filter(|e| !e.is_empty()).map(|e| format!("the script ended early at {}: {e}", field.script_label));
            let missed = (!expects.is_empty()).then(|| {
                let standing: Vec<String> = field.actors.actors.iter().filter(|a| a.present && a.visible).map(|a| a.object.script.clone()).collect();
                ran.insert(field.script_label.clone());
                let session = app.world().resource::<Session>();
                let on = app.world().resource::<Simulation>().game.map.clone();
                let turned: Vec<u16> = path.iter().filter(|(_, cells)| turned_back(cells)).map(|(&id, _)| id).collect();
                // (an 'onward' that fails is read from the cells he walked)
                for (id, cells) in path.iter().filter(|(id, _)| turned.contains(id) && expects.iter().any(|e| e.starts_with("onward"))) {
                    println!("PROOF TURNED person {id}: {}", cells.iter().map(|c| format!("{},{}", c.0, c.1)).collect::<Vec<_>>().join(" "));
                }
                let wet: Vec<u16> = app.world().resource::<Simulation>().world.maps.iter().find(|m| m.id == came.0)
                    .map_or_else(Vec::new, |m| home.iter().filter(|p| stands_wet(steps_are_judged(&app.world().resource::<Simulation>().world), water_at(&app.world().resource::<Simulation>().world, &m.id, *p.1))).map(|p| *p.0).collect());
                let seen = Seen { battles: fought, said: !heard.is_empty(), ran: &ran, standing: &standing, map: &on, turned: &turned, last: &home, wet: &wet };
                unmet(&expects, &seen, |f| session.state.events.flag_get(f), |item, n| session.data.ids.get(item).is_some_and(|&id| session.state.bag.has(&session.data, id, n)))
            }).flatten();
            if let Some(why) = tagged.or_else(|| stepped.take()).or(cut).or(missed) {
                return End::Failed(why);
            }
            let left = left_to_ask(facts, sim.game.position, &trail, stood_at.1);
            // (where the scene walked him out by a door, that door's cell is the made place's own, not the list's)
            let out_by_a_door = sim.game.map != stood_at.0 && stood_last.is_some_and(|c| sim.world.maps.iter().find(|m| m.id == stood_at.0).is_some_and(|m| m.warps.iter().any(|w| w.at == c)));
            let off = unheld(&still_the_player_s(left.iter(), stood_last.unwrap_or(sim.game.position), walked && !out_by_a_door), of_start_map(&people, &sim.game.map, &stood_at.0), players_cell(&sim.game.map, &stood_at.0, sim.game.position, stood_last));
            return match off.first() {
                Some((_, why)) => End::Unlisted { why: format!("{why} (the walk began at {},{})", stood_at.1 .0, stood_at.1 .1), who: off.iter().map(|o| o.0).collect(), did },
                None => End::Ran(did),
            };
        }
    }
    let field = app.world().resource::<Field>();
    let sim = app.world().resource::<Simulation>();
    // (what holds it, so that the next step is read and not guessed)
    let holds = format!("script {}, entry {}, line {}, lock {}, walking {}, sighting {}", field.active(), field.entering(), sim.game.dialogue.is_some(),
        sim.game.script_locked, sim.game.motion.is_some(), field.sighting());
    // (held with nothing to hold him: the arrival's hold never ended, and what the game said of it: safari-meadow-frozen)
    if field.entering() && sim.game.script_locked && !field.active() && sim.game.dialogue.is_none() {
        return End::Failed(format!("the player was held {CAP} frames after arriving at {} {},{} and cannot move; the game said: {:?}", sim.game.map,
            sim.game.position.0, sim.game.position.1, app.world().resource::<Session>().error));
    }
    End::Failed(format!("did not end: {} at {} {},{} waiting on {} ({holds})", if started { "started" } else { "not started" }, sim.game.map,
        sim.game.position.0, sim.game.position.1, field.waiting_on()))
}

/// The scripts a recipe's line asks for after its first one (`| THEN: a, b`), in order.
fn then_of(about: &str) -> Vec<&str> {
    about.split(" | ").find_map(|part| part.strip_prefix("THEN: ")).map(|names| names.split(", ").map(str::trim).collect()).unwrap_or_default()
}

/// The flags a scene's line says are not the scene's (`| NOT: 0x680`): a trainer who saw him on one grid's own way there.
fn not_compared(about: &str) -> Vec<u16> {
    let Some((_, rest)) = about.split_once("| NOT: ") else { return Vec::new() };
    rest.split('|').next().unwrap_or("").split(", ").filter_map(|f| u16::from_str_radix(f.trim().strip_prefix("0x")?, 16).ok()).collect()
}

/// Whether the line says the battles are not to be compared (`| NOT: 0x641, battles`): our own trainer, whom FireRed's run cannot meet.
fn battles_not_compared(about: &str) -> bool {
    about.split_once("| NOT: ").is_some_and(|(_, rest)| rest.split('|').next().unwrap_or("").split(", ").any(|w| w.trim() == "battles"))
}

/// What a scene's line says is so after it (`| EXPECT: flag 0x5a1, battle 1, item ITEM_POTION 1, gone <script>, ran <script>, said, onward <local id>` - that person never steps straight back onto the cell he just left):
/// a generated scene has no list of where people are seen, only this. One part per thing.
fn expects_of(about: &str) -> Vec<&str> {
    let Some((_, rest)) = about.split_once("| EXPECT: ") else { return Vec::new() };
    rest.split('|').next().unwrap_or("").split(", ").map(str::trim).filter(|e| !e.is_empty()).collect()
}

/// What was seen of a scene, for its expectations.
struct Seen<'a> {
    battles: usize,
    said: bool,
    /// The labels of every script that ran.
    ran: &'a std::collections::BTreeSet<String>,
    /// The scripts of the people who stand in view at its end.
    standing: &'a [String],
    /// The place the player stands in at its end.
    map: &'a str,
    /// The people who stepped straight back onto the cell they had just left, by local id.
    turned: &'a [u16],
    /// Where each person of the start's map was last seen on it, and those of them whose cell there is water.
    last: &'a std::collections::HashMap<u16, Cell>,
    wet: &'a [u16],
}

/// A scene that is walked into a line, a boulder's push or a sight is stood before it. One that "plays on arrival" is not: the map's
/// entry plays it, and a step onto a trigger after its own walk would be a second scene (FireRed fires none on a scripted step).
fn turns_to_a_line(about: &str, walks: bool) -> bool {
    !about.contains("(plays on arrival)") && (walks || about.contains("push the boulder") || about.contains("(walk into sight)"))
}

/// A step straight back: one cell, the next, and the first again.
fn turned_back(cells: &[Cell]) -> bool {
    cells.windows(3).any(|w| w[0] == w[2])
}

/// The first expectation that does not hold, said.
fn unmet(expects: &[&str], seen: &Seen, flag: impl Fn(u16) -> bool, has: impl Fn(&str, u16) -> bool) -> Option<String> {
    expects.iter().find(|e| {
        let mut words = e.split_whitespace();
        let (what, a, b) = (words.next().unwrap_or(""), words.next().unwrap_or(""), words.next().unwrap_or(""));
        let reach: i32 = words.next().and_then(|w| w.parse().ok()).unwrap_or(2);
        !match what {
            "flag" => u16::from_str_radix(a.trim_start_matches("0x"), 16).is_ok_and(&flag),
            "battle" => a.parse() == Ok(seen.battles),
            "item" => has(a, b.parse().unwrap_or(1)),
            "gone" => !seen.standing.iter().any(|s| s.ends_with(a)),
            "ran" => seen.ran.iter().any(|s| s.ends_with(a)),
            "said" => seen.said,
            "map" => seen.map == a,
            // (`water 4`: a boat ends on water. `beside 3 4`: one is last seen within two cells of another, or within a third
            // number: he boards it. FireRed's own BILL ends three cells from where his ferry lies.)
            "water" => a.parse().is_ok_and(|id: u16| seen.wet.contains(&id)),
            "beside" => a.parse().ok().zip(b.parse().ok()).and_then(|(x, y): (u16, u16)| seen.last.get(&x).zip(seen.last.get(&y))).is_some_and(|(p, q)| (p.0 - q.0).abs() + (p.1 - q.1).abs() <= reach),
            "onward" => a.parse().is_ok_and(|id| !seen.turned.contains(&id)),
            _ => false,
        }
    }).map(|e| {
        // (the cells an expectation read, so that a wrong figure and a wrong end are told apart)
        let cells: Vec<String> = e.split_whitespace().skip(1).filter_map(|id| id.parse().ok()).filter_map(|id: u16| seen.last.get(&id).map(|c| format!("{id} at {},{}", c.0, c.1))).collect();
        let cells = if e.starts_with("beside") || e.starts_with("water") { format!(" ({})", cells.join(", ")) } else { String::new() };
        format!("not so after it: {e}{cells}")
    })
}

#[test]
fn a_boat_is_on_water_and_is_boarded_beside_it() {
    let (ran, last): (_, std::collections::HashMap<u16, Cell>) = (Default::default(), [(3, Cell(17, 7)), (4, Cell(19, 8))].into());
    let seen = Seen { battles: 0, said: false, ran: &ran, standing: &[], map: "m", turned: &[], last: &last, wet: &[4] };
    let no = |e: &str, seen: &Seen| unmet(&[e], seen, |_| false, |_, _| false).is_some();
    assert!(!no("water 4", &seen) && no("water 3", &seen));
    assert!(no("beside 3 4", &seen), "three cells off");
    assert!(!no("beside 3 4 3", &seen), "the reach the row names");
    let near: std::collections::HashMap<u16, Cell> = [(3, Cell(18, 7)), (4, Cell(19, 8))].into();
    assert!(!no("beside 3 4", &Seen { last: &near, ..seen }));
}

/// Whether the player moved between two frames on one map (a warp is no walk).
fn stepped_on_a_map(was: &(String, Cell), now: &(String, Cell)) -> bool {
    was.0 == now.0 && was.1 != now.1
}

#[test]
fn a_walk_on_the_map_a_scene_warps_to_is_a_walk_and_the_warp_is_not() {
    let at = |map: &str, x| (map.to_owned(), Cell(x, 7));
    assert!(stepped_on_a_map(&at("center", 9), &at("center", 10)), "walked, on a map that is not the start's");
    assert!(!stepped_on_a_map(&at("harbour", 8), &at("center", 14)), "set down there by the warp");
    assert!(!stepped_on_a_map(&at("center", 9), &at("center", 9)));
}

/// How a scene's battles end: won, or for a row that says "(catch)" with the wild Pokemon caught.
fn won_as(about: &str) -> usize {
    if about.contains(" (catch)") { 7 } else { 0 }
}

#[test]
fn a_row_that_says_catch_ends_its_battle_caught() {
    assert_eq!(won_as("route12: Route12_EventScript_Snorlax (press A) (catch)"), 7);
    assert_eq!(won_as("route12: Route12_EventScript_Snorlax (press A)"), 0);
}

/// The player is set beside the person a talk's recipe names, facing him, where the map's entry left him.
fn go_to_the_person(app: &mut App, about: &str) {
    let Some(name) = about.split_once(" (press A)").and_then(|(head, _)| head.split_once(": ")).map(|(_, name)| name) else { return };
    // (" [#3]": the third of several who hold the script)
    let (name, one) = match name.split_once(" [#") {
        Some((name, id)) => (name, id.trim_end_matches(']').parse::<u16>().ok()),
        None => (name, None),
    };
    let people: Vec<(String, Cell)> = app.world().resource::<Field>().actors.actors.iter().filter(|a| a.present && a.visible && one.is_none_or(|id| a.object.local_id == id)).map(|a| (a.object.script.clone(), a.at)).collect();
    let Some(there) = people.iter().find(|p| p.0.ends_with(name)).map(|p| p.1) else { return go_to_the_sign(app, name) };
    // (not where a trainer looks on: his battle would come before the talk)
    let watched: Vec<Cell> = app.world().resource::<Field>().actors.actors.iter().filter(|a| a.present && a.visible && a.object.trainer_type != 0 && a.at != there)
        .flat_map(|a| (1..=i32::from(a.object.trainer_sight)).map(|k| Cell(a.at.0 + a.facing.0 * k, a.at.1 + a.facing.1 * k))).collect();
    // (nor on a step box: its script would run in the talk's place, as at Pewter's museum door by one of our own)
    let watched: Vec<Cell> = {
        let (sim, state) = (app.world().resource::<Simulation>(), &app.world().resource::<Session>().state);
        let line = app.world().resource::<Field>().line_map(&sim.game.map);
        let boxed = [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)].into_iter().map(|d| Cell(there.0 - d.0, there.1 - d.1))
            .filter(|c| line.is_some_and(|m| !matches!(m.coord_at(*c, sim.game.elevation, state), Ok(None))));
        watched.into_iter().chain(boxed).collect()
    };
    let breakable: Vec<Cell> = breakables(app.world().resource::<Field>());
    let stand: std::collections::HashSet<(i32, i32)> = app.world().resource::<Field>().actors.actors.iter()
        .filter(|a| a.present && a.visible && stands_in_the_way(&a.object.graphics, a.object.movement)).map(|a| (a.at.0, a.at.1)).collect();
    let ground = {
        let sim = app.world().resource::<Simulation>();
        ground_walked_in(&sim.world, sim.world.map(&sim.game.map), true)
    };
    let mut sim = app.world_mut().resource_mut::<Simulation>();
    let (from, facing) = (sim.game.position, sim.game.facing);
    // (a start FireRed's side gives that no door reaches, as a pocket the made floor shuts: pressed from a side one does)
    let cut_off = shut(&ways_in(&ground, from, &stand));
    // (in front of him, or across a counter, and nobody looks on)
    // (across a counter only: A reaches over no other shut cell)
    let counter = |c: Cell| sim.world.map(&sim.game.map).behavior(c) == firered_native_prototype::MB_COUNTER;
    let faces = from.offset(facing) == there || (from.offset(facing).offset(facing) == there && counter(from.offset(facing)));
    if faces && !watched.contains(&from) && !cut_off {
        return;
    }
    let map = sim.world.map(&sim.game.map);
    let free = |c: Cell| map.terrain_walkable(c) && !people.iter().any(|p| p.1 == c) && (!cut_off || !shut(&ways_in(&ground, c, &stand)));
    let (found, broken) = talk_spot(there, facing, |c| map.behavior(c) == firered_native_prototype::MB_COUNTER, |c| map.terrain_walkable(c), free, &breakable, &watched);
    let wet = found.is_some_and(|(at, _)| firered_native_prototype::surfable_behavior(map.behavior(at)));
    // (the floor's height is read here: the map is borrowed from the app, which the lines below change)
    let found = found.map(|(near, d)| (near, d, map.elevation(near)));
    // (the rock is smashed, the tree cut, the boulder pushed away, as the player does on his way there)
    if let Some(cell) = broken {
        for actor in app.world_mut().resource_mut::<Field>().actors.actors.iter_mut().filter(|a| a.at == cell) {
            (actor.present, actor.visible) = (false, false);
        }
    }
    let lead = app.world().resource::<Session>().state.party.first().map(|l| (l.species, l.personality));
    let mut sim = app.world_mut().resource_mut::<Simulation>();
    if let (true, Some((species, pid))) = (wet, lead) {
        sim.game.surf = Some(firered_native_prototype::surf::Surfer { species, slot: 0, pid });
    }
    if let Some((near, d, elevation)) = found {
        (sim.game.position, sim.game.facing, sim.game.elevation) = (near, d, elevation);
        let free = firered_native_prototype::free::Controller::new(&sim.game);
        sim.free = free;
        // (the start that is judged is the one the press is made from)
        if cut_off {
            STOOD.set(ways_in(&ground, near, &stand));
        }
    }
}

/// Where the things a field move takes out of the way stand: a rock, a tree, a boulder.
fn breakables(field: &Field) -> Vec<Cell> {
    field.actors.actors.iter().filter(|a| a.present && ["ROCK_SMASH_ROCK", "CUT_TREE", "PUSHABLE_BOULDER"].iter().any(|k| a.object.graphics.ends_with(k))).map(|a| a.at).collect()
}

/// Where the player talks to what stands at `there`: a cell beside it (or across a counter); else one a field move opens, and the
/// cell that is opened; else across a shut cell, as `state_maker::clear_start` finds it.
type Spot = (Option<(Cell, Cell)>, Option<Cell>);
fn talk_spot(there: Cell, facing: Cell, counter: impl Fn(Cell) -> bool, walkable: impl Fn(Cell) -> bool, free: impl Fn(Cell) -> bool, breakable: &[Cell], watched: &[Cell]) -> Spot {
    // (walkable to clear_start's eye: nothing is reached across a cell that is not a counter)
    let beside = |free: &dyn Fn(Cell) -> bool| crate::state_maker::clear_start(there, facing, &counter, |_| true, free, watched);
    // (a cell watched or on a step box is taken only where nothing opens a better one)
    let first = beside(&free);
    if first.is_some_and(|f| !watched.contains(&f.0)) {
        return (first, None);
    }
    for &cell in breakable.iter().filter(|c| (c.0 - there.0).abs() + (c.1 - there.1).abs() == 1) {
        if let Some(found) = beside(&|c| c == cell || free(c)).filter(|f| first.is_none() || !watched.contains(&f.0)) {
            return (Some(found), Some(cell));
        }
    }
    if first.is_some() {
        return (first, None);
    }
    (crate::state_maker::clear_start(there, facing, &counter, walkable, &free, watched), None)
}

/// Whether a person's steps are held against the floor and the others on this world.
fn steps_are_judged(world: &World) -> bool {
    world.laid.is_some()
}

/// `sign_fault` of the sign a talk's recipe names, on the two grids; None for a talk with a person.
fn sign_as_laid(about: &str, place: &str, made: &World, firered: &World) -> Option<String> {
    let name = about.split_once(" (press A)")?.0.split_once(": ")?.1;
    let name = name.split_once(" [#").map_or(name, |n| n.0);
    let (ours, theirs) = (made.maps.iter().find(|m| m.id == place)?, firered.maps.iter().find(|m| m.id == place)?);
    if ours.npcs.iter().any(|n| n.script.ends_with(name)) {
        return None;
    }
    let cells = |m: &firered_native_prototype::Map| signs_of(m.signs.iter().map(|s| (s.script.as_str(), s.at)), name);
    sign_fault(&cells(theirs), |c| theirs.terrain_walkable(c), &cells(ours), |c| ours.terrain_walkable(c), |c| made.zone_cell(place, c))
}

/// The player is set before the sign (or thing of the map's header) a talk's recipe names, facing it from the side FireRed asks.
fn go_to_the_sign(app: &mut App, name: &str) {
    let actors = &app.world().resource::<Field>().actors.actors;
    let people: Vec<Cell> = actors.iter().filter(|a| a.present && a.visible).map(|a| a.at).collect();
    let watched: Vec<Cell> = actors.iter().filter(|a| a.present && a.visible && a.object.trainer_type != 0)
        .flat_map(|a| (1..=i32::from(a.object.trainer_sight)).map(|k| Cell(a.at.0 + a.facing.0 * k, a.at.1 + a.facing.1 * k))).collect();
    let sim = app.world().resource::<Simulation>();
    let map = sim.world.map(&sim.game.map);
    let mut signs = signs_of(map.signs.iter().map(|s| (s.script.as_str(), (s.at, s.facing.as_deref()))), name);
    // (of several signs that say one script, the one the scene starts beside)
    let here = sim.game.position;
    signs.sort_by_key(|(at, _)| (at.0 - here.0).abs() + (at.1 - here.1).abs());
    // (where a made room has no floor on the side FireRed asks, the player stands on another: the game presses a sign from any side)
    let any = [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)];
    let mut sides: Vec<(Cell, Cell)> = Vec::new();
    for asked_only in [true, false] {
        for &(at, asked) in &signs {
            let ways: &[Cell] = match asked {
                Some("north") if asked_only => &[Cell(0, -1)],
                Some("south") if asked_only => &[Cell(0, 1)],
                Some("west") if asked_only => &[Cell(-1, 0)],
                Some("east") if asked_only => &[Cell(1, 0)],
                _ => &any,
            };
            sides.extend(ways.iter().map(|&d| (Cell(at.0 - d.0, at.1 - d.1), d)).filter(|(c, _)| map.terrain_walkable(*c) && !people.contains(c)));
        }
    }
    // (nor on a step box: its script would run in the press's place, as at the museum's Aerodactyl, whose south side is the
    // entrance's own box on the made floor)
    let (state, game_map) = (&app.world().resource::<Session>().state, sim.game.map.clone());
    let line = app.world().resource::<Field>().line_map(&game_map);
    let boxed: Vec<Cell> = sides.iter().map(|s| s.0).filter(|c| line.is_some_and(|m| !matches!(m.coord_at(*c, map.elevation(*c), state), Ok(None)))).collect();
    if let Some((near, d)) = side_of_a_sign(&sides, &watched, &boxed) {
        let elevation = map.elevation(near);
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        (sim.game.position, sim.game.facing, sim.game.elevation) = (near, d, elevation);
        let free = firered_native_prototype::free::Controller::new(&sim.game);
        sim.free = free;
    }
}

/// The side a sign is pressed from: the first nobody looks on and that is no step box; else the first that is no step box.
fn side_of_a_sign(sides: &[(Cell, Cell)], watched: &[Cell], boxed: &[Cell]) -> Option<(Cell, Cell)> {
    let open = |s: &&(Cell, Cell)| !boxed.contains(&s.0);
    sides.iter().find(|s| open(s) && !watched.contains(&s.0)).or_else(|| sides.iter().find(open)).or_else(|| sides.first()).copied()
}

#[test]
fn a_sign_is_not_pressed_from_a_step_box() {
    let (south, west) = ((Cell(5, 7), Cell(0, -1)), (Cell(4, 6), Cell(1, 0)));
    assert_eq!(side_of_a_sign(&[south, west], &[], &[south.0]), Some(west));
    assert_eq!(side_of_a_sign(&[south, west], &[west.0], &[south.0]), Some(west));
    assert_eq!(side_of_a_sign(&[south, west], &[], &[]), Some(south));
}

/// The signs a recipe's `name` names: those of that very script; else (a recipe numbers the second of two signs with one script:
/// "Statue2"; a machine two cells wide has a sign for each half) those of the name without its number, or of its left half.
fn signs_of<'a, T: Copy>(signs: impl Iterator<Item = (&'a str, T)> + Clone, name: &str) -> Vec<T> {
    let of = |wanted: &str| signs.clone().filter(|s| s.0.ends_with(wanted)).map(|s| s.1).collect::<Vec<T>>();
    let bare = if name.contains("Quiz") { name } else { name.trim_end_matches(|c: char| c.is_ascii_digit()) };
    [name.to_string(), bare.to_string(), format!("{bare}Left")].iter().map(|w| of(w)).find(|f| !f.is_empty()).unwrap_or_default()
}

/// What a box that asks is answered with, `before` boxes having been answered in this scene.
fn answered(asked: &Request, before: u32) -> u16 {
    let again = before >= 3;
    match asked {
        Request::YesNo { .. } => u16::from(!again),
        // (FireRed's MULTI_B_PRESSED: the list is left)
        _ => if again { 127 } else { 0 },
    }
}

/// `play`, a panic of the game being that scene's failure and not the run's end.
fn tried(spec: &str, about: &str, facts: &[Fact], on: &Ground) -> End {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| play(spec, about, facts, on))).unwrap_or_else(|p| {
        let what = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
        End::Failed(format!("the game panicked: {}", what.lines().next().unwrap_or("")))
    })
}

/// One walk a script gave: who, which movement, from where, and the end of the way (steps) the zone's layer gave in its place.
pub(super) fn walk_line(who: u16, movement: u32, from: Option<Cell>, way: Option<&[Cell]>) -> String {
    let who = if who == 0xff { "the player".to_owned() } else { format!("person {who}") };
    let cell = |c: Cell| format!("{},{}", c.0, c.1);
    let (start, from) = (from, from.map_or_else(|| "nowhere".to_owned(), cell));
    let how = way.map(|w| match start {
        Some(at) => format!("on the layer's way to {}", cell(w.iter().filter(|d| d.0 != i32::MIN).fold(at, |at, d| at.offset(*d)))),
        None => "on the layer's way".to_owned(),
    });
    format!("WALK {who} movement {movement:#x} from {from} {}", how.unwrap_or_else(|| "as FireRed steps it".to_owned()))
}

/// The S.S. Anne after a scene that could move it: whether it sailed and whether her object is gone; None for a scene elsewhere.
fn ship_line(map: &str, sailed: bool, gone: Option<bool>) -> Option<String> {
    (sailed || map == "ssanne_exterior" || map == "vermilion").then(|| {
        let object = match gone { Some(true) => "her object gone", Some(false) => "her object still there", None => "no object of hers" };
        format!("SHIP {}, {object}", if sailed { "sailed" } else { "did not sail" })
    })
}

fn line(id: &str, verdict: Verdict, made: &End, firered: Option<&End>) -> String {
    let name = match verdict {
        Verdict::Played => "PLAYED",
        Verdict::GameFault => "GAME FAULT",
        Verdict::Both => "BOTH",
        Verdict::NotJudged => "NOT JUDGED",
    };
    let why = |end: &End| match end {
        End::Ran(_) => "ran".to_owned(),
        End::NotJudged(w) | End::Failed(w) | End::Unlisted { why: w, .. } => w.clone(),
    };
    let mut line = format!("PROOF {name} {id}");
    if !matches!(made, End::Ran(_)) {
        line += &format!(" | made: {}", why(made));
    }
    if let Some(f) = firered.filter(|f| !matches!(f, End::Ran(_))) {
        line += &format!(" | firered: {}", why(f));
    }
    if let (End::Ran(m), Some(End::Ran(f))) = (made, firered) {
        if let Some(d) = differs(m, f) {
            line += &format!(" | {d}");
        }
    }
    if verdict == Verdict::Played && matches!(made, End::Unlisted { .. }) && matches!(firered, Some(End::Ran(_))) {
        line += " | the list's cell is old: FireRed's run moves them the same way";
    }
    if verdict == Verdict::Played && matches!(made, End::Failed(_)) {
        line += " | FireRed's own walks stand them so too";
    }
    line
}

/// A start of the game's own scenes (reports/own-scene-starts-*.json: a place and the `conditions` its person stands under) as
/// the recipe the state maker reads.
fn recipe_of(start: &serde_json::Value) -> Result<serde_json::Value, String> {
    use firered_native_prototype::own_scenes::term;
    use serde_json::json;
    let number = |name: &str| term(name).map(|(n, _)| format!("0x{n:X}"));
    // (a new game has the shoes and a Pokemon's worth of story behind none of these: it has the team the other lists play with)
    let mut flags = vec![json!(["FLAG_SYS_POKEMON_GET", "0x828"])];
    let (mut clear, mut vars) = (Vec::new(), std::collections::BTreeMap::new());
    let (mut national, mut owned) = (false, None);
    for c in start["conditions"].as_array().ok_or("no conditions")? {
        let set = c["set"].as_bool();
        if let Some(name) = c["flag"].as_str() {
            national |= name == "FLAG_SYS_NATIONAL_DEX" && set == Some(true);
            if set.ok_or_else(|| format!("{c}: no set"))? { &mut flags } else { &mut clear }.push(json!([name, number(name)?]));
        } else if let Some(name) = c["var"].as_str() {
            let value = c["value"].as_u64().ok_or_else(|| format!("{c}: no value"))?;
            // The least value the lower bounds ask for; an upper bound alone leaves the new game's 0.
            let least = match c["op"].as_str() {
                Some("ge" | "eq") => value,
                Some("gt") => value + 1,
                Some("lt" | "le") => 0,
                _ => return Err(format!("{c}: an operator the maker does not know")),
            };
            let now = vars.entry(name.to_owned()).or_insert(0);
            *now = least.max(*now);
        } else if let Some(rule) = c["rule"].as_str() {
            // The game's own rules are all on in a new game.
            if set != Some(true) {
                return Err(format!("{c}: a rule a new game has on"));
            }
            national |= rule == "national_dex";
        } else if let Some(n) = c["caught"].as_u64() {
            owned = Some(n);
        } else {
            return Err(format!("{c}: not a condition the maker knows"));
        }
    }
    // (a condition on the Hideout's gift count is kept even at 0: the state maker leaves a count the recipe names)
    let vars = vars.into_iter().filter(|(name, v)| *v > 0 || name == "VAR_GAME_MEGA_GIFT_STEP").map(|(name, v)| Ok(json!([name, number(&name)?, v]))).collect::<Result<Vec<_>, String>>()?;
    let mut step = json!({"beat": "the conditions it stands under", "flags": flags, "clear": clear, "vars": vars, "national_dex": national});
    if let Some(n) = owned {
        step["dex_owned"] = json!(n);
    }
    Ok(json!({"about": start["about"], "place": start["place"], "starter": "CHARMANDER", "money": 50000,
        "party": [{"species": "SPECIES_CHARIZARD", "level": 70}],
        // (the start's own steps stand after the conditions': the masters' list beats a dojo's trainers so)
        "steps": std::iter::once(step).chain(start["steps"].as_array().into_iter().flatten().cloned()).collect::<Vec<_>>()}))
}

/// Every scene of `list` on the two grids: its id and verdict line.
fn prove(list: &str, only: Option<&std::collections::HashSet<String>>, seen: &std::collections::HashMap<String, Vec<Fact>>, made: &Ground, firered: Option<&Ground>) -> Vec<(Verdict, String)> {
    let text = std::fs::read_to_string(list).unwrap_or_else(|e| panic!("{list}: {e}"));
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{list}: {e}"));
    // A list of starts told by their conditions is made into recipes, in a file of the run's own.
    let mut list = list.to_owned();
    if let Some(starts) = value["scenes"].as_object_mut().filter(|s| s.values().any(|s| s.get("conditions").is_some())) {
        for (id, start) in starts.iter_mut() {
            *start = recipe_of(start).unwrap_or_else(|e| panic!("{list}#{id}: {e}"));
        }
        let made = std::env::temp_dir().join(format!("fr3d-proof-own-{}.json", firered_native_prototype::test_run_id()));
        std::fs::write(&made, value.to_string()).unwrap();
        list = made.display().to_string();
    }
    let scenes = value["scenes"].as_object().unwrap_or_else(|| panic!("{list}: no scenes"));
    scenes.iter().filter(|(id, _)| only.is_none_or(|o| o.contains(*id))).map(|(id, recipe)| {
        let (spec, about) = (format!("{list}#{id}"), recipe["about"].as_str().unwrap_or(""));
        // (the list's cells are the made world's own; FireRed's grid is asked only what the script changed)
        println!("PROOF RUN made {spec}"); // (the WALK lines below are this run's)
        let mut on_made = tried(&spec, about, seen.get(id).map_or(&[], Vec::as_slice), made);
        let walked_made = WALKED.take();
        let stood_made = STOOD.take();
        let beside = firered.filter(|_| !matches!(on_made, End::NotJudged(_))).map(|g| {
            println!("PROOF RUN firered {spec}");
            OVERLAPS_TOO.set(matches!(&on_made, End::Failed(why) if why.starts_with(OVERLAP)));
            let end = tried(&spec, about, &[], g);
            OVERLAPS_TOO.set(false);
            end
        });
        let name = shown(id, recipe);
        let walked_firered = if beside.is_some() { WALKED.take() } else { Vec::new() };
        judge_walks(&name, &walked_made, &walked_firered, made, firered);
        let stood_firered = STOOD.take();
        // (no door reaches our start and one reaches FireRed's: the made world's way is shut. Where FireRed's is shut too it is a gate
        // both have, a quiz door or a card key's, and the scene is judged)
        let shut = shut_end(&stood_made, &stood_firered, about);
        let walled = shut.is_some();
        if let Some(end) = shut {
            println!("PROOF SHUT {spec} | {}", stood_made.floor);
            on_made = end;
        }
        // (a press at a thing is played from before it as FireRed's map has it: the thing's own cell shut)
        let place = recipe["place"]["map"].as_str().unwrap_or("");
        let laid_off = firered.and_then(|g| sign_as_laid(about, place, &made.world, &g.world));
        if let Some(why) = laid_off {
            on_made = End::Failed(why);
        }
        // A row enters its trigger line at one cell; each other cell a player can step onto is entered too and held to the same.
        if let (Some(theirs), false) = (&beside, walled || matches!(on_made, End::NotJudged(_))) {
            for (x, y) in state_maker::other_line_cells(&spec, about, &made.world, &made.intro) {
                let cell = format!("{name}@{x},{y}");
                println!("PROOF RUN made {spec} entered at {x},{y}");
                state_maker::ENTER_AT.set(Some((x, y)));
                let end = tried(&spec, about, &[], made);
                state_maker::ENTER_AT.set(None);
                let walked = WALKED.take();
                let tally = WALKS.get();
                // FireRed's walks from its own cell of this line, where it has one: from another cell of the line it ends its walkers
                // otherwise (ICEFALL CAVE: cornerwise of one from the third cell).
                let place = recipe["place"]["map"].as_str().unwrap_or("");
                let there = made.world.laid.as_ref().zip(firered).map(|(laid, ground)| (laid.firered_cell(place, Cell(x, y)), ground));
                let walked_there = there.map(|(c, ground)| {
                    state_maker::ENTER_AT.set(Some((c.0, c.1)));
                    tried(&spec, about, &[], ground);
                    state_maker::ENTER_AT.set(None);
                    WALKED.take()
                });
                judge_walks(&cell, &walked, walked_there.as_deref().unwrap_or(&walked_firered), made, firered);
                WALKS.set(tally);
                STOOD.take();
                let v = verdict(&end, Some(theirs));
                if v == Verdict::GameFault {
                    println!("PROOF LINE CELL {}", line(&cell, v, &end, Some(theirs)));
                }
            }
        }
        for to in ways_behind(&stood_made, &stood_firered) {
            println!("PROOF WALK OFF {name} | to be read: the start on {} is reached from the way to {to} only past a cut tree or a rock, and on FireRed's maps without", stood_made.map);
        }
        for to in ways_lost(&stood_made, &stood_firered) {
            println!("PROOF WALK OFF {name} | to be read: the start on {} is not reached from the way to {to}, which reaches it on FireRed's maps", stood_made.map);
        }
        for (to, at) in ways_stopped(&stood_made, &stood_firered) {
            println!("PROOF WALK OFF {name} | to be read: the walk in from {to} stops at {},{} on {} before the scene's start, and not on FireRed's maps", at.0, at.1, stood_made.map);
        }
        let v = verdict(&on_made, beside.as_ref());
        let said = line(&name, v, &on_made, beside.as_ref());
        println!("{said}");
        (v, said)
    }).collect()
}

/// The scene's name on its lines: the girl's list holds the same ids again, and two lines of one name read as one scene listed twice.
fn shown(id: &str, recipe: &serde_json::Value) -> String {
    if recipe["girl"] == true { format!("{id}(girl)") } else { id.to_owned() }
}

#[test]
fn the_girl_s_run_of_a_scene_has_a_name_of_its_own() {
    assert_eq!(shown("a-1", &serde_json::json!({"girl": true})), "a-1(girl)");
    assert_eq!(shown("a-1", &serde_json::json!({})), "a-1");
}

/// Whether a step to `at` goes through a door the script has opened: onto its cell, or one cell inside it. A made door's cell is
/// the machine's front row, not its opening: the Sea Cottage's CLEFAIRY stands on (10,4) and her step to (10,3) takes her through
/// the lit doorway, as FireRed's script steps into the cell it opened and then hides her (seen in the scene played, 12-25).
fn through_opened(opened: impl Fn(Cell) -> bool, at: Cell) -> bool {
    opened(at) || opened(Cell(at.0, at.1 + 1))
}

#[test]
fn a_step_one_cell_inside_an_opened_door_is_the_script_s() {
    let door = |c: Cell| c == Cell(10, 4);
    assert!(through_opened(door, Cell(10, 4)) && through_opened(door, Cell(10, 3)));
    assert!(!through_opened(door, Cell(10, 2)) && !through_opened(door, Cell(10, 5)) && !through_opened(door, Cell(9, 3)));
}

/// A door's number is its script's own: Door2 is not looked for as "Door".
    #[test]
    fn a_sign_is_found_by_its_script_s_whole_name_first() {
        let signs = || [("X_Door1", 1), ("X_Door2", 2), ("X_Statue", 3), ("X_QuizLeft", 4)].into_iter();
        assert_eq!(signs_of(signs(), "X_Door2"), [2]);
        assert_eq!(signs_of(signs(), "X_Statue2"), [3], "a second sign of one script");
        assert_eq!(signs_of(signs(), "X_Quiz"), [4], "the left half");
        assert!(signs_of(signs(), "X_Lever").is_empty());
    }

/// A generated scene's line says what is so after it, and the first thing that is not is the fault.
/// Cerulean Cave's balls: rock on every side but one, and a rock to smash on that one. The talk is from that cell, the rock gone.
#[test]
fn a_thing_behind_a_rock_is_talked_to_from_the_cell_the_rock_stood_on() {
    let (ball, north) = (Cell(37, 17), Cell(0, -1));
    let shut = [Cell(37, 16), Cell(37, 18), Cell(38, 17)];
    let rock = Cell(36, 17);
    let walkable = |c: Cell| !shut.contains(&c);
    let free = |c: Cell| walkable(c) && c != rock && c != ball;
    let none = |_: Cell| false;
    assert_eq!(talk_spot(ball, north, none, walkable, free, &[rock], &[]), (Some((rock, Cell(1, 0))), Some(rock)));
    assert_eq!(talk_spot(ball, north, none, walkable, |c| walkable(c) && c != ball, &[rock], &[]), (Some((rock, Cell(1, 0))), None), "nothing to smash");
    assert_eq!(talk_spot(ball, north, none, walkable, free, &[], &[]), (Some((Cell(37, 19), Cell(0, -1))), None), "no field move: across, as before");
}

#[test]
fn a_person_who_steps_straight_back_is_told() {
    // CLEFAIRY at BILL's machine (owner 12-25): up, up, and one step down.
    assert!(turned_back(&[Cell(10, 6), Cell(10, 5), Cell(10, 4), Cell(10, 5)]));
    assert!(!turns_to_a_line("safari_zone_entrance: ExitWarpIn (plays on arrival), at the start of leg K11", true));
    assert!(turns_to_a_line("safari_zone_entrance: EntryTriggerMid (walk into the line)", true) && turns_to_a_line("x: push the boulder", false));
    assert!(!turned_back(&[Cell(10, 6), Cell(11, 6), Cell(11, 5), Cell(11, 4), Cell(10, 4), Cell(10, 3)]));
    let ran = Default::default();
    let seen = Seen { battles: 0, said: false, ran: &ran, standing: &[], map: "m", turned: &[2], last: &Default::default(), wet: &[] };
    assert_eq!(unmet(&["onward 2"], &seen, |_| false, |_, _| false).as_deref(), Some("not so after it: onward 2"));
    assert_eq!(unmet(&["onward 1"], &seen, |_| false, |_, _| false), None);
}

#[test]
fn a_scene_s_expectations_are_read_and_judged() {
    let about = "m: #3 (walk into sight) | THEN: T | EXPECT: battle 1, flag 0x5a1, item ITEM_POTION 1, gone Ball, ran Sign, said";
    let expects = expects_of(about);
    assert_eq!(expects.len(), 6);
    let ran = ["X_EventScript_Sign".to_string()].into();
    let standing = ["X_EventScript_Other".to_string()];
    let seen = Seen { battles: 1, said: true, ran: &ran, standing: &standing, map: "silph_co_1f", turned: &[2], last: &Default::default(), wet: &[] };
    assert_eq!(unmet(&expects, &seen, |f| f == 0x5a1, |i, _| i == "ITEM_POTION"), None);
    assert_eq!(unmet(&expects, &seen, |_| false, |_, _| true).as_deref(), Some("not so after it: flag 0x5a1"));
    assert_eq!(unmet(&["battle 1"], &Seen { battles: 2, ..seen }, |_| true, |_, _| true).as_deref(), Some("not so after it: battle 1"));
    // A door walked into: the player stands in the place behind it.
    assert_eq!(unmet(&["map silph_co_1f"], &seen, |_| true, |_, _| true), None);
    assert_eq!(unmet(&["map saffron"], &seen, |_| true, |_, _| true).as_deref(), Some("not so after it: map saffron"));
}

#[test]
fn a_list_takes_the_rows_the_line_names_in_turn() {
    assert_eq!(rows_named("m: Sailor (press A) | CHOOSE: 4, 0 | NOT: 0x680"), [4, 0]);
    CHOSEN.set(rows_named("m: Sailor (press A) | CHOOSE: 4, 0"));
    assert_eq!((chosen(&Request::PcMenu, 0), chosen(&Request::PcMenu, 1), chosen(&Request::PcMenu, 2)), (4, 0, 0));
}

#[test]
fn a_flag_the_line_names_is_not_compared() {
    assert_eq!(not_compared("m: Door (press A) | NOT: 0x680, 0x684 | THEN: T"), [0x680, 0x684]);
    assert!(not_compared("m: Door (press A) | EXPECT: said").is_empty());
}

#[test]
fn a_line_may_say_its_battles_are_not_compared() {
    assert!(battles_not_compared("m: Door (press A) | NOT: 0x641, battles | THEN: T"));
    assert!(!battles_not_compared("m: Door (press A) | NOT: 0x641"));
    assert_eq!(not_compared("m: Door (press A) | NOT: 0x641, battles"), [0x641]);
}

#[test]
fn a_tree_is_cut_before_a_talk_is_started_on_a_step_box() {
    // Cerulean's thief: the free cells beside him are trigger cells, the third side is a cut tree.
    let free = |c: Cell| c == Cell(0, -1);
    let (found, cut) = talk_spot(Cell(0, 0), Cell(0, 1), |_| false, |_| true, free, &[Cell(0, 1)], &[Cell(0, -1)]);
    assert_eq!((found.map(|f| f.0), cut), (Some(Cell(0, 1)), Some(Cell(0, 1))));
    let (found, cut) = talk_spot(Cell(0, 0), Cell(0, 1), |_| false, |_| true, free, &[], &[Cell(0, -1)]);
    assert_eq!((found.map(|f| f.0), cut), (Some(Cell(0, -1)), None));
}

#[test]
fn a_floor_switch_is_pushed_from_two_free_cells_in_a_row() {
    // South of the switch and one more is taken: the push comes from the north.
    let free = |c: Cell| c != Cell(5, 7);
    assert_eq!(push_from(Cell(5, 5), &free), Some((Cell(0, 1), Cell(5, 4), Cell(5, 3))));
    assert_eq!(push_from(Cell(5, 5), &|_| false), None);
    assert_eq!(script_of("tanoby_key: Switch5 (push the boulder onto the switch), at the start of leg S01"), "Switch5");
}

#[test]
fn the_rig_names_the_buttons_a_line_of_the_game_s_own_says() {
    let names = button_names();
    for row in firered_native_prototype::own_words::table() {
        firered_native_prototype::own_words::fill(&row.line, &|name| names.get(name).cloned()).unwrap();
    }
}

#[test]
fn a_recipe_names_what_is_used_after_its_first_script() {
    assert_eq!(then_of("m: Bill (press A) | THEN: PC, Bill | GIRL: her own lines"), ["PC", "Bill"]);
    assert!(then_of("m: Bill (press A) | SEE: person 2 to [11,5]").is_empty());
}

/// Why the game's frame cannot be put in order, if it cannot: the game then stops at its first frame (12-25, a system ordered against
/// its own place in the chain), and the scenes here, which call the game's rules and never build that schedule, would all still play.
fn unordered(systems: bevy::ecs::schedule::ScheduleConfigs<bevy::ecs::system::ScheduleSystem>) -> Option<String> {
    let mut frame = bevy::ecs::schedule::Schedule::new(bevy::app::Update);
    frame.add_systems(systems);
    frame.initialize(&mut bevy::ecs::world::World::new()).err().map(|e| format!("{e:?}"))
}

#[test]
fn a_frame_that_cannot_be_put_in_order_is_told() {
    use bevy::ecs::schedule::IntoScheduleConfigs;
    fn first() {}
    fn second() {}
    assert!(unordered((first, second.before(first)).chain()).is_some());
    assert_eq!(unordered(crate::frame_chain()), None);
}

#[test]
fn the_story_is_played_scene_by_scene() {
    let Ok(lists) = std::env::var("FR3D_PROOF") else { return };
    let zones = world_zone::setting(std::env::var_os(world_zone::SETTING));
    let both = zones.is_some() && std::env::var("FR3D_PROOF_BOTH").map_or(true, |v| v != "0");
    let made = ground(zones);
    let firered = both.then(|| ground(None));
    let only = std::env::var("FR3D_PROOF_ONLY").ok().map(|f| std::fs::read_to_string(f).unwrap().split_whitespace().map(str::to_owned).collect());
    let seen = std::env::var("FR3D_PROOF_SEEN").ok().map(|f| seen_after(&std::fs::read_to_string(f).unwrap())).unwrap_or_default();
    let mut counts = [0usize; 4];
    if let Some(why) = unordered(crate::frame_chain()) {
        println!("PROOF GAME FAULT game-start | made: the game does not start, its frame cannot be put in order: {}", why.replace('\n', " "));
        counts[Verdict::GameFault as usize] += 1;
    }
    for list in lists.split(';').filter(|l| !l.is_empty()) {
        for (v, _) in prove(list, only.as_ref(), &seen, &made, firered.as_ref()) {
            counts[v as usize] += 1;
        }
    }
    // (the list's own has no scene for a new game's start)
    let new = first_minute(&made);
    let beside = firered.as_ref().map(first_minute);
    let v = verdict(&new, beside.as_ref());
    println!("{}", line("new-game", v, &new, beside.as_ref()));
    counts[v as usize] += 1;
    println!("PROOF WALKS judged {} right {}", WALKS.get().0, WALKS.get().1);
    println!("PROOF TOTAL played {} game-fault {} both {} not-judged {}", counts[0], counts[1], counts[2], counts[3]);
}

/// The game's own scenes are played from the conditions their people stand under, each kind of condition set as the game keeps it.
#[test]
fn a_start_told_by_its_conditions_is_made_a_recipe() {
    let own = recipe_of(&serde_json::json!({"about": "a", "place": {}, "conditions": [], "steps": [{"beat": "beaten", "trainers": ["TRAINER_BLACK_BELT_HITOSHI"]}]})).unwrap();
    assert_eq!(own["steps"][1]["trainers"][0], "TRAINER_BLACK_BELT_HITOSHI", "the start's own steps are kept: {own}");
    let start = serde_json::json!({"about": "a: OwnScene_A (press A)", "place": {"map": "pallet", "cell": [1, 1], "facing": [0, -1]}, "conditions": [
        {"flag": "FLAG_SYS_NATIONAL_DEX", "set": true}, {"flag": "FLAG_GAME_LEGEND_MEW", "set": false},
        {"var": "VAR_GAME_MEGA_GIFT_STEP", "op": "ge", "value": 1}, {"var": "VAR_GAME_MEGA_GIFT_STEP", "op": "lt", "value": 5},
        {"rule": "national_dex", "set": true}, {"rule": "extra_legends", "set": true}, {"caught": 150, "set": true}]});
    let made = recipe_of(&start).expect("every kind of condition");
    let step = &made["steps"][0];
    let mew = firered_native_prototype::own_scenes::term("FLAG_GAME_LEGEND_MEW").unwrap().0;
    assert_eq!((&made["about"], &made["place"]), (&start["about"], &start["place"]));
    assert!(step["flags"].as_array().unwrap().contains(&serde_json::json!(["FLAG_SYS_NATIONAL_DEX", "0x840"])), "{step}");
    assert_eq!(step["clear"], serde_json::json!([["FLAG_GAME_LEGEND_MEW", format!("0x{mew:X}")]]));
    assert_eq!(step["vars"], serde_json::json!([["VAR_GAME_MEGA_GIFT_STEP", "0x40BD", 1]]));
    assert_eq!((&step["national_dex"], &step["dex_owned"]), (&serde_json::json!(true), &serde_json::json!(150)));
    assert!(recipe_of(&serde_json::json!({"about": "x", "place": {}, "conditions": [{"rule": "extra_legends", "set": false}]})).is_err(), "a rule a new game has on is not turned off");
}

#[test]
fn the_player_s_move_is_counted_from_where_the_scene_began() {
    // The same two steps north from two different starts are one move; after a warp the cell he is on is what is compared.
    assert_eq!(players_move(true, Cell(12, 2), Cell(12, 4)), players_move(true, Cell(40, 26), Cell(40, 28)));
    assert_eq!(players_move(false, Cell(6, 4), Cell(9, 1)), players_move(false, Cell(6, 4), Cell(12, 2)));
}

#[test]
fn a_scene_s_verdict_is_told_from_both_grids() {
    let (ran, failed, out) = (End::Ran(Changes::default()), End::Failed("x".into()), End::NotJudged("y".into()));
    assert_eq!(verdict(&ran, None), Verdict::Played);
    assert_eq!(verdict(&out, Some(&ran)), Verdict::NotJudged);
    assert_eq!(verdict(&failed, Some(&ran)), Verdict::GameFault);
    assert_eq!(verdict(&failed, None), Verdict::GameFault);
    assert_eq!(verdict(&failed, Some(&failed)), Verdict::Both);
    let onto = |who: &str, x: u8| End::Failed(format!("two on a cell: {who} stepped to {x},22"));
    assert_eq!(verdict(&onto("person 2", 12), Some(&onto("person 2", 9))), Verdict::Played, "FireRed's lists do it too");
    // (was BOTH: FireRed stopping on another pair says nothing of this one; the credits' step onto RED at the Plateau passed so)
    assert_eq!(verdict(&onto("person 2", 12), Some(&onto("person 1", 12))), Verdict::GameFault);
    assert_eq!(verdict(&onto("person 2", 12), Some(&ran)), Verdict::GameFault);
    // The list's cells are the made world's: where FireRed's own run moves the same ones the same way, the cell is what is old:
    // the scene does what FireRed's does, so it is played, and its line still says the list wants a new cell.
    let moved = |who: u16, by: (i32, i32)| Changes { moved: [(who, by)].into(), ..Default::default() };
    let unlisted = End::Unlisted { why: "x".into(), who: vec![5], did: moved(5, (0, 0)) };
    assert_eq!(verdict(&unlisted, Some(&End::Ran(moved(5, (0, 0))))), Verdict::Played);
    assert!(line("s", Verdict::Played, &unlisted, Some(&End::Ran(moved(5, (0, 0))))).ends_with("moves them the same way"));
    assert_eq!(verdict(&unlisted, Some(&End::Ran(moved(5, (2, 0))))), Verdict::GameFault);
    assert_eq!(verdict(&unlisted, Some(&ran)), Verdict::GameFault);
    assert_eq!(verdict(&unlisted, None), Verdict::GameFault);
    let flagged = Changes { flags: [(0x300, true)].into(), ..moved(5, (0, 0)) };
    assert_eq!(verdict(&unlisted, Some(&End::Ran(flagged))), Verdict::GameFault, "what the script changed still differs");
}

/// On a made-up list over FireRed's own maps: a person talked to plays to the end, and a start whose cell is not walked is not judged.
#[test]
fn a_made_up_scene_is_played_to_its_end_and_a_bad_start_is_not_judged() {
    let on = ground(None);
    let data = firered_native_prototype::actors::Data::source();
    let fat = data.maps["pallet"].objects.iter().find(|o| o.script.ends_with("FatMan")).expect("Pallet's fat man").clone();
    let pallet = on.world.map("pallet");
    let beside = [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].into_iter().map(|d| fat.at.offset(d)).find(|c| pallet.terrain_walkable(*c)).unwrap();
    let list = std::env::temp_dir().join(format!("fr3d-proof-{}.json", std::process::id()));
    std::fs::write(&list, format!(
        r#"{{"scenes": {{"talk": {{"about": "pallet: FatMan (press A), a test", "place": {{"map": "pallet", "cell": [{}, {}], "facing": [0, -1]}}}},
"wall": {{"about": "a test", "place": {{"map": "pallet", "cell": [0, 0], "facing": [0, -1]}}}}}}}}"#, beside.0, beside.1)).unwrap();
    let lines = prove(&list.display().to_string(), None, &Default::default(), &on, None);
    std::fs::remove_file(&list).unwrap();
    let of = |id: &str| lines.iter().find(|(_, l)| l.split(' ').any(|w| w == id)).map(|(v, l)| (*v, l.clone())).unwrap();
    assert_eq!(of("talk").0, Verdict::Played, "{}", of("talk").1);
    assert_eq!(of("wall").0, Verdict::NotJudged, "{}", of("wall").1);
}

/// Stood on Misty's south side the player is in the eye of the gym's swimmer across the floor, who battles him first: her badge and
/// TM were then never given, and the made world's run was counted a fault of the game for giving them.
#[test]
fn a_talk_is_started_where_no_trainer_looks_on() {
    let on = ground(None);
    let list = std::env::temp_dir().join(format!("fr3d-proof-sight-{}.json", std::process::id()));
    std::fs::write(&list, r#"{"scenes": {"misty": {"about": "cerulean_gym: Misty (press A), a test", "starter": "CHARMANDER", "money": 50000,
"party": [{"species": "SPECIES_CHARIZARD", "level": 70}, {"species": "SPECIES_LAPRAS", "level": 60}], "place": {"map": "cerulean_gym", "cell": [14, 6], "facing": [0, -1]},
"steps": [{"beat": "missing", "flags": [["FLAG_SYS_POKEMON_GET", "0x828"], ["FLAG_SYS_POKEDEX_GET", "0x829"]]}]}}}"#).unwrap();
    let end = play(&format!("{}#misty", list.display()), "cerulean_gym: Misty (press A), a test", &[], &on);
    std::fs::remove_file(&list).unwrap();
    let End::Ran(changed) = end else { panic!("the talk did not run") };
    assert_eq!(changed.flags.get(&0x297), Some(&true), "FLAG_GOT_TM03_FROM_MISTY; battles {:?}", changed.battles);
}

#[test]
fn a_walk_that_does_not_end_says_what_holds_it() {
    let on = ground(None);
    let (app, _dir) = stand(r#"nothing#here"#, &on).map_or_else(|_| rig_unentered("pallet", on.world.map("pallet").spawn, false, &[]), |stood| stood);
    let said = holds(&app);
    for part in ["script", "line", "lock", "walking", "waiting on"] {
        assert!(said.contains(part), "{said:?} does not say {part}");
    }
}

#[test]
fn what_a_scene_changed_is_compared_between_the_grids() {
    let (flags, vars) = ([0u8; 16], [0u16; 0x60]);
    let (mut f, mut v) = (flags, vars);
    f[0] = 1; // a map's own flag
    f[5] = 0b10;
    v[0x10] = 9; // passed by a script to itself
    v[0x55] = 2;
    let made = changes((&flags, &vars), (&f, &v));
    assert_eq!(made.flags.into_iter().collect::<Vec<_>>(), [(41, true)]);
    assert_eq!(made.vars.clone().into_iter().collect::<Vec<_>>(), [(0x4055, 2)]);
    let same = changes((&flags, &vars), (&f, &v));
    assert_eq!(differs(&same, &same), None);
    let none = Changes::default();
    assert!(differs(&same, &none).expect("a flag is missing").contains("flag 0x029"));
    let met = |of: &str| Changes { battles: vec![of.to_owned()], ..Default::default() };
    assert_eq!(differs(&met("SNORLAX 30"), &met("SNORLAX 30")), None);
    assert!(differs(&met("SNORLAX 30"), &none).expect("no battle on the other grid").contains("SNORLAX 30"));
}

#[test]
fn where_people_are_seen_after_a_scene_is_read_from_the_list() {
    let table = "| id | scene | start | needs | seen after |\n|---|---|---|---|---|\n\
| a-1 | T | s | n | person 3 to [16,13] facing north; person 3 to beside the player facing north; player to [16,13] or [17,12] facing north |\n\
| a-2 | U | s | n | nobody moves: the script's text |\n";
    let seen = seen_after(table);
    assert!(!seen.contains_key("a-2"));
    let facts = &seen["a-1"];
    assert_eq!(unseen(facts, &[(3, Cell(16, 13))], Cell(17, 12)), None);
    assert_eq!(unseen(facts, &[(3, Cell(17, 11))], Cell(17, 12)), None, "beside the player");
    assert_eq!(unseen(facts, &[], Cell(17, 12)), None, "who left is not asked about");
    assert!(unseen(facts, &[(3, Cell(2, 2))], Cell(17, 12)).expect("far off").contains("person 3"));
    assert!(unseen(facts, &[(3, Cell(16, 13))], Cell(1, 1)).expect("player off").contains("the player"));
}

#[test]
fn a_person_is_not_asked_of_another_map_s_people_after_a_warp() {
    let facts = [Fact { who: Some(3), cells: vec![Cell(1, 1)], beside: false }];
    let lab = [(3, Cell(16, 16))];
    assert!(unheld(&facts, of_start_map(&lab, "pallet", "pallet"), Cell(0, 0)).len() == 1);
    assert!(unheld(&facts, of_start_map(&lab, "lab", "pallet"), Cell(0, 0)).is_empty());
}
#[test]
fn a_walk_counts_a_push_as_one_press_and_asks_for_surf_at_the_water() {
    assert!(pushed(Some(2), None) && pushed(Some(2), Some(3)));
    assert!(!pushed(Some(2), Some(2)) && !pushed(None, None) && !pushed(None, Some(1)));
    assert!(at_the_water(3, 1, false));
    assert!(!at_the_water(1, 1, false) && !at_the_water(3, 3, false) && !at_the_water(3, 1, true));
}
#[test]
fn a_battle_won_by_a_walk_s_own_key_counts_as_fought() {
    let (mut app, _dir) = super::tower_tests::rig("pokemon_tower_3f", Cell(0, 0), false, &[]);
    FOUGHT.set(false);
    app.world_mut().resource_mut::<super::super::battle_screen::Screen>().active = true;
    key(&mut app, None, false, false);
    assert!(!battle_on(&app) && FOUGHT.get());
}
#[test]
fn a_cell_a_walk_goes_through_is_one_it_has_got_to() {
    let (mut app, _dir) = super::tower_tests::rig("pokemon_tower_3f", Cell(0, 0), false, &[]);
    TROD.with_borrow_mut(|trod| trod.clear());
    for cell in [Cell(4, 4), Cell(5, 4), Cell(4, 4)] {
        super::tower_tests::at(&mut app, cell);
        key(&mut app, None, false, false);
    }
    assert!(trodden("pokemon_tower_3f", Cell(5, 4)), "gone through and left again");
    assert!(!trodden("pokemon_tower_3f", Cell(6, 4)) && !trodden("pallet", Cell(5, 4)));
}
#[test]
fn a_walk_that_sets_the_repel_count_has_used_the_repel_it_holds() {
    let data = firered_native_prototype::core::Data::source();
    let mut state = firered_native_prototype::core::State::new(&data, 1, 2);
    let id = data.ids["ITEM_SUPER_REPEL"];
    assert!(state.bag.add(&data, &mut state.events, id, 2));
    repel_of_the_count(&data, &mut state);
    assert_eq!(state.last_repel, 0, "no count, no REPEL used");
    state.events.var_set(0x4020, 1).unwrap();
    repel_of_the_count(&data, &mut state);
    assert_eq!(state.last_repel, id);
}
#[test]
fn a_walk_whose_scene_names_a_wild_pokemon_meets_it_and_gets_no_repel() {
    let (mut app, _dir) = super::tower_tests::rig("route1", Cell(10, 10), false, &[]);
    app.world_mut().resource_mut::<Session>().state.events.var_set(0x4020, 9999).unwrap();
    FOUGHT.set(false);
    meet_wild(&mut app, &state_maker::Wild { species: "PIDGEY".into(), level: 5, surfing: false }).expect("met");
    assert!(battle_on(&app));
    assert_eq!(app.world().resource::<Session>().state.events.var_get(0x4020), Ok(0));
    key(&mut app, None, false, false);
    assert!(FOUGHT.get() && !battle_on(&app));
}
#[test]
fn nobody_stops_a_puzzle_walk() {
    let mut events = firered_native_prototype::core::Events::default();
    clear_the_road(&mut events, false);
    assert_eq!(events.var_get(0x4020).ok(), Some(9999));
    assert!(events.flag_get(0x500) && events.flag_get(0x7FF) && !events.flag_get(0x800));
    // (a walk that sets the count itself keeps it: one step left, so that its REPEL wears off on the walk's first)
    events.var_set(0x4020, 1).unwrap();
    clear_the_road(&mut events, false);
    assert_eq!(events.var_get(0x4020).ok(), Some(1));
    let mut meeting = firered_native_prototype::core::Events::default();
    clear_the_road(&mut meeting, true);
    assert!(!meeting.flag_get(0x500) && !meeting.flag_get(0x7FF), "a walk to a trainer's battle finds him unbeaten");
}
#[test]
fn after_a_warp_the_player_is_asked_where_he_left_the_start_s_map() {
    assert_eq!(players_cell("pallet", "pallet", Cell(1, 1), Some(Cell(2, 2))), Cell(1, 1));
    assert_eq!(players_cell("lab", "pallet", Cell(10, 14), Some(Cell(2, 2))), Cell(2, 2));
    assert_eq!(players_cell("lab", "pallet", Cell(10, 14), None), Cell(10, 14));
}
#[test]
fn a_person_s_step_off_the_floor_or_onto_another_is_told() {
    assert_eq!(bad_step(1, Cell(1, 1), true, &[Cell(2, 2)]), None);
    assert!(bad_step(1, Cell(1, 1), false, &[]).expect("off the floor").starts_with("through a shut cell: person 1"));
    assert!(bad_step(0xff, Cell(2, 2), true, &[Cell(2, 2)]).expect("onto somebody").starts_with("two on a cell: the player"));
}

#[test]
fn a_flyer_s_step_off_the_floor_is_right_and_onto_another_is_still_told() {
    let (ho_oh, at) = ("OBJ_EVENT_GFX_HO_OH", Cell(1, 1));
    assert_eq!(bad_step(1, at, step_stands(ho_oh, false), &[]), None);
    assert!(bad_step(1, at, step_stands("OBJ_EVENT_GFX_BOY", false), &[]).expect("off the floor").starts_with("through a shut cell"));
    assert!(bad_step(1, at, step_stands(ho_oh, false), &[at]).expect("onto somebody").starts_with("two on a cell"));
}

#[test]
fn the_bot_s_lines_are_read_as_keys() {
    let lines = bot_lines("wait 4\ncapture a\nlog\nwalk up 3  # north\nface left\na\ntalk 10\nend\nwalk down 1\n").unwrap();
    assert_eq!(lines, [Line::Wait(4), Line::Walk(Cell(0, -1), 3), Line::Face(Cell(-1, 0)), Line::A, Line::Talk]);
    assert!(bot_lines("walk north 1").is_err());
    assert!(bot_lines("teleport").is_err());
}

#[test]
fn a_made_up_walk_is_fed_to_the_rig_and_a_blocked_way_is_told() {
    let on = ground(None);
    let data = firered_native_prototype::actors::Data::source();
    let fat = data.maps["pallet"].objects.iter().find(|o| o.script.ends_with("FatMan")).expect("Pallet's fat man").clone();
    let pallet = on.world.map("pallet");
    let beside = [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].into_iter().map(|d| fat.at.offset(d)).find(|c| pallet.terrain_walkable(*c)).unwrap();
    let list = std::env::temp_dir().join(format!("fr3d-proof-walk-{}.json", std::process::id()));
    std::fs::write(&list, format!(
        r#"{{"scenes": {{"walk": {{"about": "a test", "place": {{"map": "pallet", "cell": [{}, {}], "facing": [0, -1]}}}}}}}}"#, beside.0, beside.1)).unwrap();
    let spec = format!("{}#walk", list.display());
    let toward = match (fat.at.0 - beside.0, fat.at.1 - beside.1) {
        (0, -1) => "up",
        (0, 1) => "down",
        (-1, 0) => "left",
        _ => "right",
    };
    let talked = walk(&spec, &bot_lines(&format!("wait 2\nface {toward}\na\ntalk 5\ngoal at pallet {},{}\n", beside.0, beside.1)).unwrap(), &on);
    let short = walk(&spec, &bot_lines("goal var 0x4064 100\n").unwrap(), &on);
    assert!(matches!(&short, End::Failed(why) if why.starts_with("the goal is not reached: var 0x4064")), "{short:?}");
    let elsewhere = walk(&spec, &bot_lines("goal at pallet 0,0\n").unwrap(), &on);
    assert!(matches!(&elsewhere, End::Failed(why) if why.contains("he stands at pallet")), "{elsewhere:?}");
    // (a cell the walk must not get to: fine short of it, a fault on it)
    assert!(matches!(walk(&spec, &bot_lines("goal not pallet 0,0\n").unwrap(), &on), End::Ran(_)));
    let there = walk(&spec, &bot_lines(&format!("goal not pallet {},{}\n", beside.0, beside.1)).unwrap(), &on);
    assert!(matches!(&there, End::Failed(why) if why.contains("which is to be shut")), "{there:?}");
    assert!(asks_no_goal("puzzle-01", &bot_lines("walk up 1\n").unwrap()) && !asks_no_goal("girl-walk", &[]) && !asks_no_goal("puzzle-01", &bot_lines("goal off x\n").unwrap()));
    assert!(matches!(talked, End::Ran(_)), "{talked:?}");
    // The man stands in the way: a walk into him is told.
    let blocked = walk(&spec, &bot_lines(&format!("walk {toward} 1\n")).unwrap(), &on);
    // Meant as far as the way goes, the same walk ends there and the script goes on.
    let bumped = walk(&spec, &bot_lines(&format!("bump {toward} 2\nwait 1\n")).unwrap(), &on);
    assert!(matches!(bumped, End::Ran(_)), "{bumped:?}");
    // A stop on the way is a fault, however the script's last press is answered.
    let stopped_then_talked = walk(&spec, &bot_lines(&format!("walk {toward} 2\na\ntalk 5\n")).unwrap(), &on);
    std::fs::remove_file(&list).unwrap();
    assert!(matches!(&blocked, End::Failed(why) if why.contains("blocked")), "{blocked:?}");
    assert!(matches!(&stopped_then_talked, End::Failed(why) if why.contains("blocked")), "{stopped_then_talked:?}");
}

/// `capture`, `log` and `camera` show something and change nothing; `end` ends the script.
fn bot_lines(text: &str) -> Result<Vec<Line>, String> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let words: Vec<&str> = raw.split('#').next().unwrap_or("").split_whitespace().collect();
        let way = |w: Option<&&str>| match w.copied() {
            Some("up") => Ok(Cell(0, -1)),
            Some("down") => Ok(Cell(0, 1)),
            Some("left") => Ok(Cell(-1, 0)),
            Some("right") => Ok(Cell(1, 0)),
            _ => Err(format!("no direction: {raw}")),
        };
        let count = |w: Option<&&str>| w.and_then(|n| n.parse().ok()).ok_or_else(|| format!("no number: {raw}"));
        lines.push(match words.first().copied() {
            None | Some("capture" | "log" | "camera") => continue,
            Some("end") => break,
            Some("walk") => Line::Walk(way(words.get(1))?, count(words.get(2))?),
            Some("bump") => Line::Bump(way(words.get(1))?, count(words.get(2))?),
            Some("face") => Line::Face(way(words.get(1))?),
            Some("a") => Line::A,
            Some("talk") => Line::Talk,
            Some("wait") => Line::Wait(count(words.get(1))?),
            Some("use") => Line::Use(words.get(1).ok_or_else(|| format!("no item: {raw}"))?.to_string()),
            Some("refused") => Line::Refused(words.get(1).ok_or_else(|| format!("no item: {raw}"))?.to_string()),
            Some("save") => Line::Save,
            Some("spin") => Line::Spin,
            Some("goal") => {
                let hex = |w: Option<&&str>| w.and_then(|n| u16::from_str_radix(n.strip_prefix("0x")?, 16).ok()).ok_or_else(|| format!("no 0x number: {raw}"));
                let name = |w: Option<&&str>| w.map(|n| n.to_string()).ok_or_else(|| format!("no map: {raw}"));
                Line::Goal(match words.get(1).copied() {
                    Some("flag") => Goal::Flag(hex(words.get(2))?),
                    Some("var") => Goal::Var(hex(words.get(2))?, count(words.get(3))? as u16),
                    Some("off") => Goal::Off(name(words.get(2))?),
                    Some("battle") => Goal::Battle,
                    Some("moved") => {
                        let cells = |w: Option<&&str>| w.and_then(|n| n.parse::<i32>().ok()).ok_or_else(|| format!("no number: {raw}"));
                        Goal::Moved(cells(words.get(2))?, cells(words.get(3))?)
                    }
                    Some("beside") => Goal::Beside(name(words.get(2))?, name(words.get(3))?),
                    Some("not") => {
                        let cell = words.get(3).and_then(|c| c.split_once(',')).and_then(|(x, y)| Some(Cell(x.parse().ok()?, y.parse().ok()?)));
                        Goal::Not(name(words.get(2))?, cell.ok_or_else(|| format!("no cell: {raw}"))?)
                    }
                    Some("at") => {
                        let cell = words.get(3).and_then(|c| c.split_once(',')).and_then(|(x, y)| Some(Cell(x.parse().ok()?, y.parse().ok()?)));
                        Goal::At(name(words.get(2))?, cell.ok_or_else(|| format!("no cell: {raw}"))?)
                    }
                    _ => return Err(format!("no goal the rig knows: {raw}")),
                })
            }
            Some("choose") => Line::Choose(count(words.get(1))? as u16),
            Some("at") => Line::At(words.get(1).ok_or_else(|| format!("no map: {raw}"))?.to_string()),
            Some(_) => return Err(format!("the rig has no such line: {raw}")),
        });
    }
    Ok(lines)
}

/// The game's tick on the rig's own world. The world is borrowed, never copied: a copy of its 400 maps each frame made a run of
/// every scene several times slower.
fn tick(app: &mut App, input: Input) {
    let sim = &mut *app.world_mut().resource_mut::<Simulation>();
    // (no fade runs in the rig: the screen a way through darkened is lit again, or Task_ExitDoor waits for ever and he stands in the
    // wall the door's sequence starts him on: the Hideout's lift, B4F, 12-25)
    if sim.game.screen_held || sim.game.door_exit.is_some() {
        (sim.game.screen_held, sim.game.fade_done) = (false, true);
    }
    sim.game.tick(&sim.world, input);
}

thread_local! {
    /// A battle was won in the walk in hand: one begun and won inside one line is over before the walk looks again.
    static FOUGHT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The cells the walk in hand has stood on, by map: `goal not` is asked of every one, not of the last alone.
    static TROD: std::cell::RefCell<std::collections::HashSet<(String, Cell)>> = std::cell::RefCell::new(Default::default());
}

fn tread(app: &App) {
    let game = &app.world().resource::<Simulation>().game;
    let at = (game.map.clone(), game.position);
    TROD.with_borrow_mut(|trod| trod.insert(at));
}

/// The walk in hand has stood on that cell.
fn trodden(map: &str, cell: Cell) -> bool {
    TROD.with_borrow(|trod| trod.contains(&(map.to_owned(), cell)))
}

/// One tick of the player and one frame of the field; a battle that is open is won.
fn key(app: &mut App, direction: Option<Cell>, interact: bool, press: bool) {
    if battle_on(app) {
        FOUGHT.set(true);
        end_battle(app, 0);
    }
    tread(app);
    tick(app, Input { direction, run: false, interact });
    tread(app);
    run_frame(app, press);
    tread(app);
}

/// What holds a scene that does not end, so that the next step is read and not guessed.
fn holds(app: &App) -> String {
    let (field, sim) = (app.world().resource::<Field>(), app.world().resource::<Simulation>());
    format!("waiting on {} (script {}, entry {}, line {}, lock {}, walking {}, sighting {}) at {} {},{}", field.waiting_on(), field.active(), field.entering(),
        sim.game.dialogue.is_some(), sim.game.script_locked, sim.game.motion.is_some(), field.sighting(), sim.game.map, sim.game.position.0, sim.game.position.1)
}

/// `Line::Spin`: the boxes before the machine are answered, then it is bet on, played once and left.
fn spin(app: &mut App) -> Result<(), String> {
    for n in 0..CAP {
        if app.world().resource::<Field>().slots.is_some() {
            break;
        }
        let asked = asked(app);
        if let Some(request) = asked.as_ref().filter(|_| n % 4 == 0) {
            let value = answered(request, 0);
            app.world_mut().resource_mut::<Field>().answer_choice(value, true);
        }
        let press = asked.is_none() && n % 4 == 0 && app.world().resource::<Simulation>().game.dialogue.is_some();
        key(app, None, false, press);
    }
    let Some(mut game) = app.world_mut().resource_mut::<Field>().slots.take() else {
        return Err(format!("no slot machine opened: {}", holds(app)));
    };
    for n in 0..20_000u32 {
        let mut keys = firered_native_prototype::slots::Keys { quit_yes: true, ..Default::default() };
        if n % 10 == 0 {
            match (game.asking_quit, game.played) {
                (true, _) => keys.a = true,
                (false, false) if n % 40 == 0 => keys.r = true,
                (false, true) if n % 40 == 0 => keys.b = true,
                _ => keys.a = true,
            }
        }
        game.step(keys, &mut app.world_mut().resource_mut::<Session>().state);
        if game.done {
            break;
        }
    }
    match (game.played, game.done) {
        (false, _) => Err("the machine took no bet".into()),
        (_, false) => Err("the machine was not left".into()),
        _ => Ok(()),
    }
}

/// A script's chooser (the Day Care's, a trade's) is the team screen, which the rig does not draw. A row the scene named (`choose`
/// in a walk, `| CHOOSE:` in a scene) answers it: that slot of the party, in its order. With none, or one past the party (CANCEL),
/// it is left with B, a player who picks nobody.
fn answer_team(app: &mut App) {
    use super::super::team_screen::{answer_choice, Effect, Team};
    if !app.world().resource::<Team>().open {
        return;
    }
    app.world_mut().resource_mut::<Team>().open = false;
    let party = app.world().resource::<Session>().state.party.len();
    let effect = match CHOSEN.with_borrow_mut(|rows| rows.pop_front()) {
        Some(row) if usize::from(row) < party => Effect::Chosen(usize::from(row)),
        _ => Effect::Cancelled,
    };
    answer_choice(&mut app.world_mut().resource_mut::<Session>().state, &effect);
}

/// Until the player stands and the field is quiet, A on what is said. False at the cap.
fn settled(app: &mut App) -> bool {
    let mut boxes = 0;
    for n in 0..CAP {
        if n > 1 && quiet(app) && !battle_on(app) && { let game = &app.world().resource::<Simulation>().game; game.motion.is_none() && !game.spinning() && !game.slipping() } {
            return true;
        }
        // (a box that asks and a screen a script waits on, a field move's show: answered as a scene's are)
        let asked = asked(app);
        if let Some(request) = asked.as_ref().filter(|_| n % 4 == 0) {
            boxes += 1;
            let value = chosen(request, boxes - 1);
            app.world_mut().resource_mut::<Field>().answer_choice(value, true);
        }
        if n % 4 == 2 {
            answer_team(app);
        }
        let screen = matches!(app.world().resource::<Field>().waiting, Some(Host::WaitState));
        let press = asked.is_none() && n % 4 == 0 && (screen || app.world().resource::<Simulation>().game.dialogue.is_some());
        key(app, None, false, press);
    }
    false
}

/// The item used as the BAG's USE uses it: the BICYCLE gets the player on or off; a rod is cast where the game lets it be.
/// (The screens themselves are not opened: the rig has none of them.)
fn used(app: &mut App, item: &str) -> Result<(), String> {
    let state = &app.world().resource::<Session>().state;
    let party = state.party.clone();
    let session = app.world().resource::<Session>();
    let id = *session.data.ids.get(item).ok_or_else(|| format!("no item {item}"))?;
    if !session.state.bag.has(&session.data, id, 1) {
        return Err(format!("{item} is not in the bag"));
    }
    let sim = app.world().resource::<Simulation>();
    let place = format!("{} {},{}", sim.game.map, sim.game.position.0, sim.game.position.1);
    if item != "ITEM_BICYCLE" {
        return match crate::fishing_scene::rod_use(&session.data, &sim.world, &sim.game, id, false) {
            Some(crate::fishing_scene::RodUse::Cast(_)) => Ok(()),
            _ => Err(format!("the rod is refused at {place}")),
        };
    }
    let mut game = sim.game.clone();
    // (the model catalogue, which says how fast a mount goes, is not in the rig: the BICYCLE is one of them)
    let on_road = session.state.events.flag_get(firered_native_prototype::riding::FLAG_SYS_ON_CYCLING_ROAD);
    crate::ride_field::answer_on_road(&mut game, &sim.world, &party, &session.data, &|_| Some(1.), crate::ride_field::Ask::Bicycle, "refused".into(), on_road);
    if game.dialogue.is_some() || game.mount.is_some() == sim.game.mount.is_some() {
        return Err(format!("the BICYCLE is refused at {place}"));
    }
    app.world_mut().resource_mut::<Simulation>().game = game;
    Ok(())
}

/// The box that is open and asks, if one is.
fn asked(app: &App) -> Option<Request> {
    let field = app.world().resource::<Field>();
    match &field.waiting {
        Some(Host::Choice(request)) if field.choice.as_ref().is_some_and(ChoiceList::is_open) => Some(request.clone()),
        _ => None,
    }
}

/// A trainer battle's two rows of party balls, as a player reads them: the player's second Pokemon is poisoned and the foe's in
/// battle too, so each side shows a status ball; then the foe's faints (no move is played: its HP goes) and its ball is a fainted one.
fn party_balls(spec: &str, app: &mut App) -> Result<(), String> {
    use super::super::party_balls::{live, Ball};
    const POISON: u32 = 1 << 3;
    if let Some(m) = app.world_mut().resource_mut::<Session>().state.party.get_mut(1) {
        m.status = POISON;
    }
    let frame = |app: &mut App, hp: Option<u16>, said: &str| {
        {
            let mut screen = app.world_mut().resource_mut::<super::super::battle_screen::Screen>();
            screen.battle.mons[1].status = POISON;
            if let Some(hp) = hp {
                screen.battle.mons[1].hp = hp;
            }
        }
        let world = app.world();
        let rows = live(world.resource(), world.resource(), world.resource(), None);
        println!("PROOF BALLS {spec} | {said} | own {:?} | foe {:?}", rows[0], rows[1]);
        rows
    };
    let [own, foe] = frame(app, None, "both sides with a status");
    let (Some(own), Some(foe)) = (own, foe) else { return Err("a trainer battle shows no party balls".into()) };
    if !own.contains(&Ball::Status) || !foe.contains(&Ball::Status) {
        return Err(format!("no status ball on a side: own {own:?} foe {foe:?}"));
    }
    let [_, after] = frame(app, Some(0), "the foe's has fainted");
    match after {
        Some(after) if after.contains(&Ball::Fainted) => Ok(()),
        other => Err(format!("no fainted ball after the faint: {other:?}")),
    }
}

/// Whether a battle camera at `eye`, looking at `aim` with this vertical lens on a 16:9 screen, has `point` in its picture.
fn in_view(eye: Vec3, aim: Vec3, lens: f32, point: Vec3) -> bool {
    let forward = (aim - eye).normalize_or_zero();
    let right = forward.cross(Vec3::Y).normalize_or_zero();
    let up = right.cross(forward);
    let to = point - eye;
    let (depth, half) = (to.dot(forward), (lens.to_radians() / 2.).tan());
    depth > 0. && (to.dot(up) / depth).abs() <= half && (to.dot(right) / depth).abs() <= half * 16. / 9.
}

/// A fact about the battle that has begun, never a fault (the design of battle onlookers): the stage the game's rule picks here, and
/// how many of the map's shown people, the foe's apart, the wide camera would have in view were the row laid on the player's place,
/// turned to the foe (no strip search: the rig has no scenery). The ground is taken as level.
fn battle_fact(app: &App) -> String {
    use super::super::{battle_stage, battle_strip};
    let (field, sim) = (app.world().resource::<Field>(), app.world().resource::<Simulation>());
    let screen = app.world().resource::<super::super::battle_screen::Screen>();
    let Some(map) = sim.world.maps.iter().find(|m| m.id == sim.game.map) else { return "no map".into() };
    let at = sim.game.position;
    let stage = if battle_stage::on_the_field(map) {
        "the spot".to_owned()
    } else {
        let cell = at.1 as usize * map.width() + at.0 as usize;
        format!("arena {}", battle_stage::made_arena(map, cell, sim.game.surf.is_some(), |_| true).unwrap_or_else(|| "none (the far set)".into()))
    };
    let red = Vec3::new(at.0 as f32, 0., at.1 as f32);
    let foe = field.selected_person();
    let toward = (screen.trainer_graphics.is_some() && foe != 0).then(|| field.actors.displayed(foe)).flatten().map(|(p, _)| Vec2::new(p[0] - red.x, p[1] - red.z));
    let way = toward.filter(|w| w.length() > 0.5).unwrap_or(Vec2::new(sim.game.facing.0 as f32, sim.game.facing.1 as f32));
    let double = screen.battle.double;
    let frame = battle_strip::Frame::at_red(red, battle_stage::Layout::red_local(double), battle_strip::Frame::yaw_towards(way));
    let layout = battle_stage::Layout { double, pair: screen.second_person(), frame };
    let lens = if double { battle_stage::WIDE_DOUBLE.lens } else { battle_stage::WIDE_SINGLE.lens };
    let (mut seen, mut all) = (0, 0);
    for a in field.actors.actors.iter().filter(|a| a.present && a.visible && !firered_native_prototype::actors::Data::is_inanimate(&a.object.graphics) && !(screen.trainer_graphics.is_some() && a.object.local_id == foe)) {
        all += 1;
        seen += u32::from(in_view(layout.eye(), layout.aim(), lens, Vec3::new(a.at.0 as f32, 0.8, a.at.1 as f32)));
    }
    format!("map {} {},{} | stage: {stage} | people in view: {seen} of {all}", map.id, at.0, at.1)
}

#[test]
fn a_battle_camera_s_picture_holds_what_is_ahead_of_it() {
    let (eye, aim) = (Vec3::new(0., 1.5, 6.), Vec3::new(0., 0.5, -1.));
    assert!(in_view(eye, aim, 42., Vec3::new(0., 0.8, -4.)), "ahead");
    assert!(in_view(eye, aim, 42., Vec3::new(3., 0.8, -4.)), "ahead and to one side");
    assert!(!in_view(eye, aim, 42., Vec3::new(9., 0.8, 0.)), "far to the side");
    assert!(!in_view(eye, aim, 42., Vec3::new(0., 0.8, 9.)), "behind the camera");
}

/// Who of the map's boulders stands on `cell`.
fn boulder_on(app: &App, cell: Cell) -> Option<u16> {
    let field = app.world().resource::<Field>();
    field.actors.actors.iter().find(|a| a.present && a.at == cell && a.object.graphics == "OBJ_EVENT_GFX_PUSHABLE_BOULDER").map(|a| a.object.local_id)
}
/// The boulder that stood ahead has left that cell.
fn pushed(before: Option<u16>, now: Option<u16>) -> bool {
    before.is_some() && now != before
}
/// He stands on land before water and does not SURF yet.
fn at_the_water(here: u8, ahead: u8, mounted: bool) -> bool {
    ahead == 1 && here != 1 && !mounted
}
/// Nobody stops a puzzle walk on its way: FireRed's REPEL count for the whole of it (VAR_REPEL_STEP_COUNT, the party's lead above every
/// wild one) and every trainer beaten (their flags, 0x500 to 0x7FF). A battle met on a step ended the walk's line, its other presses were
/// dropped and every later line began short. A count the walk's own beat set stands (a REPEL wearing off is what it walks for), and a walk that is to meet a battle
/// (`meets_one`) finds its trainers unbeaten.
fn clear_the_road(events: &mut firered_native_prototype::core::Events, meets_one: bool) {
    if events.var_get(0x4020).unwrap_or(0) == 0 {
        events.var_set(0x4020, 9999).unwrap();
    }
    for trainer in (0x500..0x800).filter(|_| !meets_one) {
        events.flag_set(trainer);
    }
}
/// A walk's own beat that sets the REPEL count stands for a REPEL used: the kind used is the one the bag holds, as `use_repel`
/// leaves it, so that the question for the next one is asked when it wears off.
fn repel_of_the_count(data: &firered_native_prototype::core::Data, state: &mut firered_native_prototype::core::State) {
    if state.events.var_get(0x4020).unwrap_or(0) == 0 || state.last_repel != 0 {
        return;
    }
    for name in ["ITEM_REPEL", "ITEM_SUPER_REPEL", "ITEM_MAX_REPEL"] {
        if let Some(&id) = data.ids.get(name).filter(|&&id| state.bag.has(data, id, 1)) {
            state.last_repel = id;
            return;
        }
    }
}
/// The scene's own wild Pokemon, met at once as the film meets it, with no REPEL over the walk: it is there to fight it.
fn meet_wild(app: &mut App, wild: &state_maker::Wild) -> Result<(), String> {
    app.world_mut().resource_mut::<Session>().state.events.var_set(0x4020, 0)?;
    app.world_mut().resource_scope(|world, mut field: Mut<Field>| {
        world.resource_scope(|world, mut sim: Mut<Simulation>| {
            world.resource_scope(|world, mut session: Mut<Session>| {
                let mut battle = world.resource_mut::<super::super::battle_screen::Screen>();
                super::begin_wild_battle(&wild.species, wild.level, 0, &mut field, &mut sim, &mut session, &mut battle)
            })
        })
    })
}
/// The bot's script `lines` fed to the rig from the start `spec`. A walk ends early where a script takes over, as the bot's does.
fn walk(spec: &str, lines: &[Line], on: &Ground) -> End {
    let (mut app, _dir) = match stand(spec, on) {
        Ok(stood) => stood,
        Err(end) => return end,
    };
    CHOSEN.set(Default::default());
    let meets_one = lines.iter().any(|l| matches!(l, Line::Goal(Goal::Battle)));
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        let session = &mut *session;
        repel_of_the_count(&session.data, &mut session.state);
        clear_the_road(&mut session.state.events, meets_one);
    }
    FOUGHT.set(false);
    TROD.with_borrow_mut(|trod| trod.clear());
    let before = events(&app);
    let place = |app: &App| {
        let game = &app.world().resource::<Simulation>().game;
        (game.map.clone(), game.position)
    };
    settled(&mut app);
    if let Some(wild) = state_maker::wild_of(spec) {
        if let Err(e) = meet_wild(&mut app, &wild) {
            return End::NotJudged(format!("the wild {} did not start: {e}", wild.species));
        }
        settled(&mut app);
    }
    // A walk that stops at a wall goes on, so that the whole of it is read; the first stop is a fault whatever was answered later
    // (12-25: seven puzzles stood as PLAYED behind the answered talk about STRENGTH).
    let mut stopped_at: Option<String> = None;
    let mut goals = Vec::new();
    let mut fought = false;
    let start = place(&app);
    for (number, line) in lines.iter().enumerate() {
        fought |= battle_on(&app);
        match *line {
            Line::Walk(way, steps) | Line::Bump(way, steps) => {
                for _ in 0..steps {
                    let from = place(&app);
                    // (the QA bot's own patience, story_bot.rs: a boulder pushed stands him still while it rolls)
                    let ahead = from.1.offset(way);
                    let stone = boulder_on(&app, ahead);
                    for _ in 0..150 {
                        key(&mut app, Some(way), false, false);
                        if place(&app) != from || !idle(&app) || pushed(stone, boulder_on(&app, ahead)) {
                            break;
                        }
                    }
                    // (a push of the recipe's is the push and the step into the cell the boulder left, its solver's one move; the game
                    // stands him still while it rolls)
                    if place(&app) == from && pushed(stone, boulder_on(&app, ahead)) {
                        settled(&mut app);
                        for _ in 0..150 {
                            key(&mut app, Some(way), false, false);
                            if place(&app) != from || !idle(&app) {
                                break;
                            }
                        }
                        settled(&mut app);
                        continue;
                    }
                    let moved = place(&app) != from;
                    let taken = !idle(&app) || battle_on(&app);
                    settled(&mut app);
                    if std::env::var_os("FR3D_PROOF_TRACE").is_some() {
                        let at = place(&app);
                        println!("PROOF PRESS {spec} line {} from {},{} | {} {},{}", number + 1, from.1 .0, from.1 .1, at.0, at.1 .0, at.1 .1);
                    }
                    if taken {
                        break;
                    }
                    if !moved {
                        let sim = app.world().resource::<Simulation>();
                        let there = sim.world.map(&from.0);
                        // (SURF at the water's edge: the rig has no model catalogue to choose who carries him, so the party's own Blastoise takes him on;
                        // the jump onto the water is the recipe's one press)
                        if matches!(line, Line::Walk(..)) && at_the_water(there.elevation(from.1), there.elevation(ahead), sim.game.mount.is_some()) {
                            let mut sim = app.world_mut().resource_mut::<Simulation>();
                            let sim = &mut *sim;
                            if sim.game.start_surf(&sim.world, firered_native_prototype::surf::Surfer { species: 9, slot: 0, pid: 0 }) {
                                settled(&mut app);
                                continue;
                            }
                        }
                        if matches!(line, Line::Bump(..)) {
                            break;
                        }
                        let at = place(&app);
                        // (what stands before him, so that a stop is classed from the line and not guessed)
                        if stopped_at.is_none() {
                            let (field, sim) = (app.world().resource::<Field>(), app.world().resource::<Simulation>());
                            let (ahead, there) = (at.1.offset(way), sim.world.map(&at.0));
                            let who = field.actors.actors.iter().find(|a| a.present && a.at == ahead).map_or("nobody", |a| a.object.graphics.as_str());
                            println!("PROOF STOP {spec} line {} | ahead {},{} floor {} heights {} to {} | {who}", number + 1, ahead.0, ahead.1, there.terrain_walkable(ahead),
                                there.elevation(at.1), there.elevation(ahead));
                        }
                        stopped_at.get_or_insert(format!("line {}: the way is blocked at {} {},{}", number + 1, at.0, at.1 .0, at.1 .1));
                        break;
                    }
                }
                if std::env::var_os("FR3D_PROOF_TRACE").is_some() {
                    let at = place(&app);
                    println!("PROOF AT {spec} line {} {way:?} x{steps} | {} {},{}", number + 1, at.0, at.1 .0, at.1 .1);
                }
            }
            Line::Face(way) => app.world_mut().resource_mut::<Simulation>().game.facing = way,
            Line::A => key(&mut app, None, true, false),
            Line::Goal(ref goal) => goals.push(goal),
            Line::Talk => {
                if !settled(&mut app) {
                    return End::Failed(format!("line {}: the talk did not end: {}", number + 1, holds(&app)));
                }
            }
            Line::Wait(frames) => (0..frames.min(CAP)).for_each(|_| key(&mut app, None, false, false)),
            Line::Choose(row) => CHOSEN.with_borrow_mut(|rows| rows.push_back(row)),
            Line::Spin => {
                if let Err(why) = spin(&mut app) {
                    return End::Failed(format!("line {}: {why}", number + 1));
                }
                if !settled(&mut app) {
                    return End::Failed(format!("line {}: the machine was left and the script did not end: {}", number + 1, holds(&app)));
                }
            }
            Line::Refused(ref item) => {
                if used(&mut app, item).is_ok() {
                    return End::Failed(format!("line {}: {item} was not refused", number + 1));
                }
            }
            Line::Use(ref item) => {
                if let Err(why) = used(&mut app, item) {
                    return End::Failed(format!("line {}: {why}", number + 1));
                }
                settled(&mut app);
            }
            Line::At(ref map) => {
                settled(&mut app);
                let at = place(&app);
                if at.0 != *map {
                    return End::Failed(format!("line {}: at {} {},{}, not {map}", number + 1, at.0, at.1 .0, at.1 .1));
                }
            }
            Line::Save => {
                let state = &app.world().resource::<Session>().state;
                let kept = serde_json::to_value(state).ok().and_then(|saved| serde_json::from_value::<firered_native_prototype::core::State>(saved).ok());
                if !kept.is_some_and(|k| k.girl == state.girl && k.party.len() == state.party.len()) {
                    return End::Failed(format!("line {}: the save does not come back as it was", number + 1));
                }
            }
        }
    }
    fought |= battle_on(&app);
    if !settled(&mut app) {
        return End::Failed(format!("did not end: {}", holds(&app)));
    }
    fought |= FOUGHT.get();
    if let Some(why) = stopped_at {
        return End::Failed(why);
    }
    let at = place(&app);
    for goal in goals {
        let state = &app.world().resource::<Session>().state;
        let short = match goal {
            Goal::Flag(f) => (!state.events.flag_get(*f)).then(|| format!("flag 0x{f:x} is not set")),
            Goal::Var(v, n) => (state.events.var_get(*v) != Ok(*n)).then(|| format!("var 0x{v:x} is {:?}, not {n}", state.events.var_get(*v))),
            Goal::At(map, cell) => (at.0 != *map || at.1 != *cell).then(|| format!("he stands at {} {},{}, not {map} {},{}", at.0, at.1 .0, at.1 .1, cell.0, cell.1)),
            Goal::Battle => (!fought).then(|| "no battle was fought".to_owned()),
            Goal::Moved(x, y) => (at.0 != start.0 || (at.1 .0 - start.1 .0, at.1 .1 - start.1 .1) != (*x, *y))
                .then(|| format!("he went from {} {},{} to {} {},{}, not {x},{y} on", start.0, start.1 .0, start.1 .1, at.0, at.1 .0, at.1 .1)),
            Goal::Beside(map, thing) => {
                let (field, sim) = (app.world().resource::<Field>(), app.world().resource::<Simulation>());
                let cell = match thing.strip_prefix("npc:") {
                    Some(id) => {
                        let id = id.parse().ok();
                        field.actors.actors.iter().find(|a| a.present && Some(a.object.local_id) == id).map(|a| a.at)
                    }
                    None => sim.world.map(&at.0).signs.iter().find(|s| &s.script == thing).map(|s| s.at),
                };
                match cell {
                    Some(c) if at.0 == *map && (at.1 .0 - c.0).abs() + (at.1 .1 - c.1).abs() == 1 => None,
                    Some(c) => Some(format!("he stands at {} {},{}, not beside {map} {thing} at {},{}", at.0, at.1 .0, at.1 .1, c.0, c.1)),
                    None => Some(format!("no {thing} stands on {}", at.0)),
                }
            }
            Goal::Off(name) => at.0.starts_with(name.as_str()).then(|| format!("he stands still at {} {},{}", at.0, at.1 .0, at.1 .1)),
            Goal::Not(map, cell) => trodden(map, *cell).then(|| format!("he got to {map} {},{}, which is to be shut", cell.0, cell.1)),
        };
        if let Some(why) = short {
            return End::Failed(format!("the goal is not reached: {why}"));
        }
    }
    println!("PROOF WALK {spec}: ended at {} {},{}", at.0, at.1 .0, at.1 .1);
    let after = events(&app);
    End::Ran(changes((&before.0, &before.1), (&after.0, &after.1)))
}

/// A new game's first minute, as NEW GAME starts it: from the bedroom down the stairs and out of the front door.
fn first_minute(on: &Ground) -> End {
    let list = std::env::temp_dir().join(format!("fr3d-proof-new-{}.json", std::process::id()));
    std::fs::write(&list, r#"{"scenes": {"new-game": {"about": "a new game's first minute"}}}"#).unwrap();
    let stood = stand(&format!("{}#new-game", list.display()), on);
    std::fs::remove_file(&list).ok();
    let (mut app, _dir) = match stood {
        Ok(stood) => stood,
        Err(end) => return end,
    };
    let before = events(&app);
    settled(&mut app);
    let place = |app: &App| {
        let game = &app.world().resource::<Simulation>().game;
        (game.map.clone(), game.position)
    };
    let mut been = Vec::new();
    // (the bedroom and the floor under it, then out of doors)
    for _ in 0..3 {
        let (map, from) = place(&app);
        if !on.world.map(&map).indoor {
            let after = events(&app);
            return End::Ran(changes((&before.0, &before.1), (&after.0, &after.1)));
        }
        been.push(map.clone());
        let here = on.world.map(&map);
        let Some(door) = here.warps.iter().find(|w| !been.iter().any(|b| *b == w.map)) else { return End::Failed(format!("no way on from {map}")) };
        let people: Vec<Cell> = app.world().resource::<Field>().actors.actors.iter().filter(|a| a.present && a.visible).map(|a| a.at).collect();
        let ways = [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)];
        let mut came: std::collections::HashMap<Cell, (Cell, Cell)> = Default::default();
        let mut todo = std::collections::VecDeque::from([from]);
        // (a directional stairs or an arrow warp is taken going its own way only: he comes to the cell that way leads from)
        let own = here.warp_way(door);
        let goal = own.map_or(door.at, |w| Cell(door.at.0 - w.0, door.at.1 - w.1));
        while let Some(at) = todo.pop_front() {
            for way in ways {
                let to = at.offset(way);
                let free = here.terrain_walkable(to) && !here.warps.iter().any(|w| w.at == to) && !people.contains(&to);
                if to != from && !came.contains_key(&to) && (free || to == goal) {
                    came.insert(to, (at, way));
                    todo.push_back(to);
                }
            }
        }
        let mut steps = Vec::new();
        let mut at = goal;
        while at != from {
            let Some(&(back, way)) = came.get(&at) else { return End::Failed(format!("no way from {map} {},{} to {},{}", from.0, from.1, door.at.0, door.at.1)) };
            steps.push(way);
            at = back;
        }
        steps.reverse();
        // Onto the door, then on through it the way he came, or down off its mat.
        let last = own.or_else(|| steps.last().copied()).unwrap_or(Cell(0, 1));
        steps.extend([last, Cell(0, 1), Cell(-1, 0), Cell(1, 0), Cell(0, -1)]);
        for way in steps {
            if place(&app).0 != map {
                break;
            }
            let at = place(&app);
            for _ in 0..40 {
                key(&mut app, Some(way), false, false);
                if place(&app) != at || !idle(&app) {
                    break;
                }
            }
            settled(&mut app);
        }
        if place(&app).0 == map {
            let now = place(&app);
            return End::Failed(format!("the door of {map} at {},{} was not taken (stood {},{})", door.at.0, door.at.1, now.1 .0, now.1 .1));
        }
    }
    End::Failed(format!("still indoors: {}", place(&app).0))
}

#[test]
fn a_new_game_walks_from_the_bedroom_out_of_the_door() {
    let done = first_minute(&ground(None));
    assert!(matches!(done, End::Ran(_)), "{done:?}");
}

/// A boulder pushed stands the player still for as long as it rolls; the walk's one step is the cell he takes after it.
#[test]
fn a_walk_into_a_boulder_pushes_it_and_goes_on() {
    let on = ground(None);
    let data = firered_native_prototype::actors::Data::source();
    let map = on.world.map("victory_road_1f");
    let (boulder, way) = data.maps["victory_road_1f"].objects.iter().filter(|o| o.script == "EventScript_StrengthBoulder").find_map(|o| {
        [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].into_iter()
            .find(|d| map.terrain_walkable(o.at.offset(Cell(-d.0, -d.1))) && map.terrain_walkable(o.at.offset(*d))).map(|d| (o.at, d))
    }).expect("a boulder with floor on both sides");
    let from = boulder.offset(Cell(-way.0, -way.1));
    let list = std::env::temp_dir().join(format!("fr3d-proof-push-{}.json", std::process::id()));
    std::fs::write(&list, format!(
        r#"{{"scenes": {{"push": {{"about": "a test", "party": [{{"species": "SPECIES_BLASTOISE", "level": 70, "moves": ["MOVE_STRENGTH", "MOVE_SURF", "MOVE_BITE", "MOVE_PROTECT"]}}],
"steps": [{{"beat": "every badge", "flags": [["FLAG_BADGE01_GET", "0x820"], ["FLAG_BADGE02_GET", "0x821"], ["FLAG_BADGE03_GET", "0x822"], ["FLAG_BADGE04_GET", "0x823"]], "items": [["ITEM_HM04", 1]]}}],
"place": {{"map": "victory_road_1f", "cell": [{}, {}], "facing": [{}, {}]}}}}}}}}"#, from.0, from.1, way.0, way.1)).unwrap();
    let end = walk(&format!("{}#push", list.display()), &[Line::A, Line::Talk, Line::Walk(way, 1)], &on);
    std::fs::remove_file(&list).unwrap();
    match end {
        End::Ran(_) => {}
        End::Failed(why) | End::NotJudged(why) | End::Unlisted { why, .. } => panic!("{why}"),
    }
}

/// The Day Care's man takes the Pokemon a walk names on the team screen (his `special ChooseSendDaycareMon`); unnamed, nobody is
/// picked, as before.
#[test]
fn a_walk_picks_the_pokemon_a_chooser_asks_for() {
    let on = ground(None);
    let map = on.world.map("route5_daycare");
    let man = Cell(4, 4);
    let way = [Cell(0, -1), Cell(0, 1), Cell(1, 0), Cell(-1, 0)].into_iter().find(|d| map.terrain_walkable(man.offset(Cell(-d.0, -d.1)))).expect("a floor cell beside the man");
    let from = man.offset(Cell(-way.0, -way.1));
    let list = std::env::temp_dir().join(format!("fr3d-proof-chooser-{}.json", std::process::id()));
    std::fs::write(&list, format!(
        r#"{{"scenes": {{"care": {{"about": "a test", "money": 3000, "party": [{{"species": "SPECIES_CHARIZARD", "level": 40}}, {{"species": "SPECIES_LAPRAS", "level": 40}}],
"steps": [{{"beat": "a party of two", "flags": [["FLAG_SYS_POKEMON_GET", "0x828"]]}}],
"place": {{"map": "route5_daycare", "cell": [{}, {}], "facing": [{}, {}]}}}}}}}}"#, from.0, from.1, way.0, way.1)).unwrap();
    let spec = format!("{}#care", list.display());
    let picked = walk(&spec, &bot_lines("choose 1\na\ntalk 30\ngoal var 0x8004 1\n").unwrap(), &on);
    let left = walk(&spec, &bot_lines("a\ntalk 30\ngoal var 0x8004 1\n").unwrap(), &on);
    match picked {
        End::Ran(_) => {}
        End::Failed(why) | End::NotJudged(why) | End::Unlisted { why, .. } => panic!("{why}"),
    }
    assert!(matches!(&left, End::Failed(why) if why.contains("0x8004")), "{left:?}");
    // `goal battle`: a walk that met none says so.
    std::fs::write(&list, r#"{"scenes": {"still": {"about": "a test", "steps": [], "place": {"map": "pallet", "cell": [10, 8], "facing": [0, 1]}}}}"#).unwrap();
    let quiet = walk(&format!("{}#still", list.display()), &bot_lines("wait 2\ngoal battle\n").unwrap(), &on);
    assert!(matches!(&quiet, End::Failed(why) if why.contains("no battle")), "{quiet:?}");
    // (west and north of where he began are fewer cells: the figures are signed)
    assert!(bot_lines("goal moved -3 -1\n").is_ok(), "a walk that went west and north names its goal");
    let still = |goal: &str| walk(&format!("{}#still", list.display()), &bot_lines(&format!("wait 2\n{goal}\n")).unwrap(), &on);
    let (stayed, gone) = (still("goal moved 0 0"), still("goal moved 1 0"));
    let nobody = still("goal beside pallet npc:99");
    // (beside a thing that stands still: the Day Care's man walks about after his talk, so the thing is a sign)
    let pallet = on.world.map("pallet");
    let (sign, by) = pallet.signs.iter().find_map(|s| [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].into_iter().map(|d| s.at.offset(d)).find(|c| pallet.terrain_walkable(*c)).map(|c| (s, c))).expect("a sign with floor beside it");
    std::fs::write(&list, format!(r#"{{"scenes": {{"still": {{"about": "a test", "steps": [], "place": {{"map": "pallet", "cell": [{}, {}], "facing": [0, 1]}}}}}}}}"#, by.0, by.1)).unwrap();
    let beside = walk(&format!("{}#still", list.display()), &bot_lines(&format!("wait 2\ngoal beside pallet {}\n", sign.script)).unwrap(), &on);
    std::fs::remove_file(&list).unwrap();
    assert!(matches!(stayed, End::Ran(_)), "{stayed:?}");
    assert!(matches!(beside, End::Ran(_)), "{beside:?}");
    assert!(matches!(&gone, End::Failed(why) if why.contains("went from")), "{gone:?}");
    assert!(matches!(&nobody, End::Failed(why) if why.contains("no npc:99")), "{nobody:?}");
}

/// The story proof of 12-25 (17 scenes of Tanoby Key and Victory Road): the boulder brought to its switch was not in the player's way.
#[test]
fn a_boulder_set_at_its_switch_stands_in_the_way() {
    let on = ground(None);
    let spawn = on.world.map("victory_road_1f").spawn;
    let list = std::env::temp_dir().join(format!("fr3d-proof-switch-{}.json", std::process::id()));
    std::fs::write(&list, format!(
        r#"{{"scenes": {{"switch": {{"about": "a test", "steps": [], "place": {{"map": "victory_road_1f", "cell": [{}, {}], "facing": [0, 1]}}}}}}}}"#, spawn.0, spawn.1)).unwrap();
    let (mut app, _dir) = match stand(&format!("{}#switch", list.display()), &on) {
        Ok(stood) => stood,
        Err(_) => panic!("the scene does not stand"),
    };
    std::fs::remove_file(&list).unwrap();
    for _ in 0..10 {
        run_frame(&mut app, false);
    }
    let way = set_at_the_switch(&mut app, "victory_road_1f: FloorSwitch (walk into the line)").expect("a push at the switch");
    let sim = app.world().resource::<Simulation>();
    let ahead = sim.game.position.offset(way);
    assert!(sim.world.map("victory_road_1f").npcs.iter().any(|n| n.at == ahead), "nobody stands at {ahead:?}");
}

fn asks_no_goal(id: &str, lines: &[Line]) -> bool {
    (id.starts_with("puzzle-") || id.starts_with("victory-road")) && !lines.iter().any(|l| matches!(l, Line::Goal(_)))
}

/// Every bot script of `folder` (FR3D_PROOF_WALKS) from its start in the folder's scenes.json, on both grids.
#[test]
fn the_puzzle_walks_are_fed_to_the_rig() {
    let Ok(folder) = std::env::var("FR3D_PROOF_WALKS") else { return };
    let zones = world_zone::setting(std::env::var_os(world_zone::SETTING));
    // (the walks are written on the made world's own cells, make_puzzles.py: FireRed's grid cannot walk them, so it is not asked)
    let made = ground(zones);
    let mut files: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "txt")).collect();
    files.sort();
    for file in files {
        let id = file.file_stem().unwrap().to_string_lossy().into_owned();
        if id == "index" {
            continue;
        }
        let spec = format!("{folder}/scenes.json#{id}");
        let run = |on: &Ground| match bot_lines(&std::fs::read_to_string(&file).unwrap()) {
            // (a puzzle's walk with nothing asked at its end proves nothing)
            Ok(lines) if asks_no_goal(&id, &lines) => End::Failed("a puzzle's walk asks for no goal".into()),
            Ok(lines) => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| walk(&spec, &lines, on)))
                .unwrap_or_else(|_| End::Failed("the game panicked".into())),
            Err(why) => End::NotJudged(why),
        };
        let on_made = run(&made);
        println!("{}", line(&id, verdict(&on_made, None), &on_made, None));
    }
}

/// The BAG's USE and SAVE, with no screen: what is refused is told, and a girl's save stays hers.
#[test]
fn the_bot_uses_the_bicycle_and_a_rod_and_saves() {
    let list = std::env::temp_dir().join(format!("fr3d-proof-menus-{}.json", std::process::id()));
    let scene = |name: &str, map: &str, x: i32, y: i32, facing: &str| format!(r#""{name}": {{"about": "a test", "girl": true, "starter": "CHARMANDER", "place": {{"map": "{map}", "cell": [{x}, {y}], "facing": {facing}}}, "steps": [{{"beat": "girl", "flags": [["FLAG_SYS_POKEMON_GET", "0x828"]], "items": [["ITEM_BICYCLE", 1], ["ITEM_SUPER_ROD", 1]]}}]}}"#);
    // (a cell of PALLET TOWN the game lets a rod be cast from, and the way to the water)
    let on = ground(None);
    let pallet = on.world.map("pallet");
    let (shore, way) = (0..40).flat_map(|y| (0..24).map(move |x| Cell(x, y))).filter(|c| pallet.terrain_walkable(*c) && !pallet.water(*c))
        .find_map(|c| [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)].into_iter().find(|w| firered_native_prototype::fishing::can_fish_at(&on.world, "pallet", c, *w, 3, 3)).map(|w| (c, w)))
        .expect("a shore of PALLET TOWN");
    std::fs::write(&list, format!(r#"{{"scenes": {{{}, {}, {}}}}}"#, scene("shore", "pallet", shore.0, shore.1, &format!("[{}, {}]", way.0, way.1)), scene("road", "route1", 9, 30, "[0, -1]"), scene("indoors", "viridian_center", 7, 5, "[0, -1]"))).unwrap();
    let run = |name: &str, lines: &str| match walk(&format!("{}#{name}", list.display()), &bot_lines(lines).unwrap(), &on) {
        End::Ran(_) => "ran".to_owned(),
        End::Failed(why) | End::NotJudged(why) | End::Unlisted { why, .. } => why,
    };
    assert_eq!(run("shore", "use ITEM_SUPER_ROD\nsave\n"), "ran");
    assert_eq!(run("road", "use ITEM_BICYCLE\nwalk up 1\nuse ITEM_BICYCLE\n"), "ran");
    assert_eq!(run("road", "use ITEM_SUPER_ROD\n"), "line 1: the rod is refused at route1 9,30");
    assert!(run("indoors", "use ITEM_BICYCLE\n").starts_with("line 1: the BICYCLE is refused at viridian_center"));
    assert_eq!(run("road", "use ITEM_OLD_ROD\n"), "line 1: ITEM_OLD_ROD is not in the bag");
    assert_eq!(run("road", "at route1\n"), "ran");
    assert_eq!(run("road", "at pallet\n"), "line 1: at route1 9,30, not pallet");
    let _ = std::fs::remove_file(list);
}

/// The proof reads the tag each box is given: another than FireRed's grid gives is a fault of the game's, and so is a variable's name.
#[test]
fn a_box_s_tag_is_part_of_the_verdict() {
    let ran = |tag: &str| End::Ran(Changes { speakers: [tag.to_string()].into(), ..Default::default() });
    assert_eq!(verdict(&ran("OLD MAN"), Some(&ran("OLD MAN"))), Verdict::Played);
    assert_eq!(verdict(&ran("BOY"), Some(&ran("OLD MAN"))), Verdict::GameFault);
    assert!(bad_tag("VAR 0") && !bad_tag("OAK") && !bad_tag(""));
    let wrong = End::Failed("a box is tagged VAR 0".into());
    assert_eq!(verdict(&wrong, Some(&wrong)), Verdict::GameFault, "the same on both grids is still the game's");
}

/// The list is cut from a chain of walks: a person may end where a later one leaves him, and a box that walks the player back
/// leaves him on the cell he began on.
#[test]
fn a_list_s_places_are_read_along_the_way_not_at_the_end_alone() {
    let facts = &[Fact { who: Some(3), cells: vec![Cell(16, 13)], beside: false }, Fact { who: None, cells: vec![Cell(12, 15)], beside: false }];
    let start = Cell(12, 14);
    // He passed the listed cell and stands elsewhere now; the player was walked back one step.
    assert_eq!(not_seen(facts, &[(3, Cell(16, 16))], start, &[(3, Cell(16, 10)), (3, Cell(16, 13)), (3, Cell(16, 16))], start), None);
    // One the list walks who never left his own cell is still a fault: that is what the player is here to find.
    assert!(not_seen(facts, &[(3, Cell(38, 21))], Cell(12, 15), &[(3, Cell(38, 21))], start).expect("never walked").contains("person 3"));
    assert!(not_seen(facts, &[(3, Cell(16, 13))], Cell(1, 1), &[], start).expect("player off").contains("the player"));
    // One who walked, and never by the listed cell.
    assert!(not_seen(facts, &[(3, Cell(2, 2))], Cell(12, 15), &[(3, Cell(2, 1)), (3, Cell(2, 2))], start).expect("far off").contains("person 3"));
    // Two steps off the listed cell is no walk back.
    assert!(not_seen(facts, &[(3, Cell(16, 13))], Cell(12, 13), &[], Cell(12, 13)).expect("two off").contains("the player"));
}

/// A box that asks is answered: yes, or the first row; one asked over and over is closed, so the scene ends.
#[test]
fn a_box_that_asks_is_answered() {
    let yes = Request::YesNo { left: 20, top: 8 };
    let list = Request::ListMenu { id: 1 };
    assert_eq!((answered(&yes, 0), answered(&yes, 2), answered(&yes, 3)), (1, 1, 0));
    assert_eq!((answered(&list, 0), answered(&list, 3)), (0, 127));
}

/// One scene of a made-up list over FireRed's own maps, played.
fn played(name: &str, about: &str, rest: &str) -> String {
    let list = std::env::temp_dir().join(format!("fr3d-proof-{name}-{}.json", std::process::id()));
    std::fs::write(&list, format!(r#"{{"scenes": {{"{name}": {{"about": "{about}", {rest}}}}}}}"#)).unwrap();
    let end = play(&format!("{}#{name}", list.display()), about, &[], &ground(None));
    let _ = std::fs::remove_file(list);
    match end {
        End::Ran(_) => "ran".into(),
        End::Failed(why) | End::NotJudged(why) | End::Unlisted { why, .. } => why,
    }
}

/// The Game Corner: at a machine's seat the player says yes, bets, stops the reels and leaves it.
#[test]
fn a_walk_sits_at_a_slot_machine_spins_once_and_leaves() {
    let on = ground(None);
    let list = std::env::temp_dir().join(format!("fr3d-proof-spin-{}.json", std::process::id()));
    std::fs::write(&list, r#"{"scenes": {"spin": {"about": "a test", "coins": 100, "steps": [{"beat": "the COIN CASE", "flags": [["FLAG_GOT_COIN_CASE", "0x243"]], "items": [["ITEM_COIN_CASE", 1]]}], "place": {"map": "celadon_game_corner", "cell": [1, 9], "facing": [-1, 0]}}}}"#).unwrap();
    let end = walk(&format!("{}#spin", list.display()), &bot_lines("wait 30\na\nspin\n").unwrap(), &on);
    std::fs::remove_file(&list).unwrap();
    assert!(matches!(end, End::Ran(_)), "{end:?}");
}

/// Brock with a poisoned Pokemon on each side: a status ball on both rows, then a fainted one.
#[test]
fn a_trainer_battle_s_balls_show_a_status_and_a_faint() {
    assert_eq!(played("balls", "pewter_gym: Brock (press A) (party balls)",
        r#""party": [{"species": "SPECIES_CHARIZARD", "level": 70}, {"species": "SPECIES_LAPRAS", "level": 60}], "place": {"map": "pewter_gym", "cell": [6, 6], "facing": [0, -1]}"#), "ran");
}

/// A trigger whose script says nothing and is over within a frame has still started.
#[test]
fn a_step_box_that_only_sets_a_var_has_started() {
    assert_eq!(played("exit", "route16_gate_1f: EventScript_SetExitingCyclingRoad (walk into the line)",
        r#""steps": [{"beat": "K06", "vars": [["VAR_MAP_SCENE_ROUTE16", "0x405E", 1]]}], "place": {"map": "route16_gate_1f", "cell": [11, 12], "facing": [0, -1]}"#), "ran");
}

/// A person the map's entry has moved is talked to where she stands.
#[test]
fn a_person_the_entry_moved_is_talked_to_where_she_stands() {
    assert_eq!(played("lady", "pallet: SignLady (press A)", r#""place": {"map": "pallet", "cell": [3, 11], "facing": [0, -1]}"#), "ran");
}

/// A talk whose recipe stands on the thing itself starts beside it.
#[test]
fn a_talk_with_a_thing_starts_beside_it() {
    assert_eq!(played("book", "viridian_school: Notebook (press A)", r#""place": {"map": "viridian_school", "cell": [9, 7], "facing": [0, -1]}"#), "ran");
}

/// A leader talked to beside a gym trainer: the trainer's sight turns the player first, and the talk is still with the leader.
#[test]
fn a_leader_is_talked_to_after_a_gym_trainer_s_sight() {
    let list = std::env::temp_dir().join(format!("fr3d-proof-misty-{}.json", std::process::id()));
    std::fs::write(&list, r#"{"scenes": {"misty": {"about": "cerulean_gym: Misty (press A)", "party": [{"species": "SPECIES_CHARIZARD", "level": 70}], "place": {"map": "cerulean_gym", "cell": [14, 6], "facing": [0, -1]}}}}"#).unwrap();
    let end = play(&format!("{}#misty", list.display()), "cerulean_gym: Misty (press A)", &[], &ground(None));
    let _ = std::fs::remove_file(list);
    assert!(matches!(&end, End::Ran(changes) if changes.flags.contains_key(&0x297)), "Misty hands over TM03");
}

/// A walk that starts beside a trigger line and faces past it is turned into it, as the game's own `--scene` does.
#[test]
fn a_walk_is_turned_to_its_trigger_line() {
    assert_eq!(played("turned", "route16_gate_1f: EventScript_SetExitingCyclingRoad (walk into the line)",
        r#""steps": [{"beat": "K06", "vars": [["VAR_MAP_SCENE_ROUTE16", "0x405E", 1]]}], "place": {"map": "route16_gate_1f", "cell": [11, 12], "facing": [1, 0]}"#), "ran");
}

/// FireRed's own walks cross what a player cannot (a scripted walk heeds no collision): only the made world's steps are judged.
#[test]
fn only_the_made_world_s_steps_are_judged() {
    assert!(!steps_are_judged(&ground(None).world), "FireRed's own walks are the measure");
}

/// An arrival stands in its doorway, which is no floor.
#[test]
fn an_arrival_stands_in_its_doorway() {
    let why = played("door", "indigo_plateau: nothing (plays on arrival)", r#""place": {"map": "indigo_plateau", "cell": [11, 6], "facing": [0, 1]}"#);
    assert!(!why.contains("does not load") && !why.contains("not walked"), "{why}");
}

/// An arrival that only runs the map's own scripts is played though nothing is said and nobody moves.
#[test]
fn an_arrival_that_only_stands_needs_nothing_to_start() {
    let on = ground(None);
    let pallet = on.world.map("pallet");
    let at = (5..18).flat_map(|y| (0..24).map(move |x| Cell(x, y))).find(|c| pallet.terrain_walkable(*c) && !pallet.terrain_walkable(c.offset(Cell(0, -1)))
        && !pallet.warps.iter().any(|w| w.at == *c)).expect("a cell of PALLET TOWN under a wall");
    assert_eq!(played("stand", "pallet: nothing at all (arrive and stand)", &format!(r#""place": {{"map": "pallet", "cell": [{}, {}], "facing": [0, -1]}}"#, at.0, at.1)), "ran");
}

/// A scene that starts nothing says where the player stood and what was ahead.
#[test]
fn nothing_started_says_where() {
    // (a cell with a wall ahead: pallet 12,1, on the way north, is where OAK stops a new player)
    let on = ground(None);
    let pallet = on.world.map("pallet");
    let at = (5..18).flat_map(|y| (0..24).map(move |x| Cell(x, y))).find(|c| pallet.terrain_walkable(*c) && !pallet.terrain_walkable(c.offset(Cell(0, -1)))
        && !pallet.warps.iter().any(|w| w.at == *c)).expect("a cell of PALLET TOWN under a wall");
    let why = played("wall", "pallet: nothing at all", &format!(r#""place": {{"map": "pallet", "cell": [{}, {}], "facing": [0, -1]}}"#, at.0, at.1));
    assert!(why.starts_with("nothing started (pallet "), "{why}");
}

/// A scene on a floor of the Trainer Tower starts in a run that stands there: a single's box on the second floor, a double's on the first.
#[test]
fn a_tower_floor_s_box_starts() {
    let team = r#""party": [{"species": "SPECIES_CHARIZARD", "level": 60}, {"species": "SPECIES_LAPRAS", "level": 60}]"#;
    assert_eq!(played("single", "trainer_tower_2f: SingleBattleTrigger (walk into the line)",
        &format!(r#"{team}, "place": {{"map": "trainer_tower_2f", "cell": [10, 12], "facing": [0, 1]}}"#)), "ran");
    assert_eq!(played("double", "trainer_tower_1f: DoubleBattleTriggerTop (walk into the line)",
        &format!(r#"{team}, "place": {{"map": "trainer_tower_1f", "cell": [8, 12], "facing": [1, 0]}}"#)), "ran");
}

/// FireRed's nine legendary starts (two SNORLAX, seven others), each to its battle: the species and the level of
/// the script's `setwildbattle` or `seteventmon`.
#[test]
fn the_nine_legendary_starts_begin_fire_red_s_own_battle() {
    const STARTS: [(&str, &str, &str, [i32; 2], [i32; 2], &str); 9] = [
        ("snorlax-route12", "route12", "Route12_EventScript_Snorlax (press A)", [14, 71], [0, -1], "Snorlax 30"),
        ("snorlax-route16", "route16", "Route16_EventScript_Snorlax (press A)", [30, 13], [1, 0], "Snorlax 30"),
        ("zapdos", "power_plant", "PowerPlant_EventScript_Zapdos (press A)", [5, 12], [0, -1], "Zapdos 50"),
        ("articuno", "seafoam_islands_b4f", "SeafoamIslands_B4F_EventScript_Articuno (press A)", [9, 3], [0, -1], "Articuno 50"),
        ("moltres", "mt_ember_summit", "MtEmber_Summit_EventScript_Moltres (press A)", [9, 7], [0, -1], "Moltres 50"),
        ("mewtwo", "cerulean_cave_b1f", "CeruleanCave_B1F_EventScript_Mewtwo (press A)", [7, 13], [0, -1], "Mewtwo 70"),
        ("lugia", "navel_rock_base", "NavelRock_Base_EventScript_Lugia (press A)", [10, 16], [0, -1], "Lugia 70"),
        ("ho-oh", "navel_rock_summit", "NavelRock_Summit_EventScript_HoOh, walk into the line", [9, 13], [0, -1], "Ho_Oh 70"),
        // (ten touches wake DEOXYS and a scene is one A: its first touch is counted; its battle is field_screen.rs's own test)
        ("deoxys", "birth_island_exterior", "BirthIsland_Exterior_EventScript_Triangle (press A)", [15, 13], [0, -1], ""),
    ];
    let mut wrong = Vec::new();
    for (id, map, script, cell, facing, battle) in STARTS {
        let about = format!("{map}: {script}");
        let flute = if id.starts_with("snorlax") { r#", ["ITEM_POKE_FLUTE", 1]"# } else { "" };
        // (SNORLAX asks for the flag the flute is given with; the triangle wakes DEOXYS at the touch after the tenth right one)
        let got = if id.starts_with("snorlax") { r#", ["FLAG_GOT_POKE_FLUTE", "0x23D"]"# } else { "" };
        let list = std::env::temp_dir().join(format!("fr3d-proof-legend-{id}-{}.json", std::process::id()));
        std::fs::write(&list, format!(r#"{{"scenes": {{"{id}": {{"about": "{about}", "starter": "CHARMANDER", "money": 50000,
            "party": [{{"species": "SPECIES_CHARIZARD", "level": 70}}, {{"species": "SPECIES_LAPRAS", "level": 60}}],
            "place": {{"map": "{map}", "cell": {cell:?}, "facing": {facing:?}}},
            "steps": [{{"beat": "legend", "flags": [["FLAG_SYS_POKEMON_GET", "0x828"], ["FLAG_SYS_POKEDEX_GET", "0x829"]{got}], "items": [["ITEM_ULTRA_BALL", 40]{flute}]}}]}}}}}}"#)).unwrap();
        match play(&format!("{}#{id}", list.display()), &about, &[], &ground(None)) {
            End::Ran(changes) if battle.is_empty() && changes.battles.is_empty() => {}
            End::Ran(changes) if changes.battles.first().is_some_and(|b| b == battle) => {}
            End::Ran(changes) => wrong.push(format!("{id}: battles {:?}, FireRed's {battle}", changes.battles)),
            End::Failed(why) | End::NotJudged(why) | End::Unlisted { why, .. } => wrong.push(format!("{id}: {why}")),
        }
        let _ = std::fs::remove_file(list);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The owner's checks as scenes: C04, the Day Care man hands over a waiting egg; C19, on the Cycling Road nobody gets off the BICYCLE.
#[test]
fn the_owner_s_egg_and_cycling_road_checks_are_scenes() {
    let list = std::env::temp_dir().join(format!("fr3d-proof-owner-checks-{}.json", std::process::id()));
    std::fs::write(&list, r#"{"scenes": {
        "c04-egg": {"about": "four_island: DaycareMan (press A)", "egg_waiting": true, "starter": "CHARMANDER",
            "party": [{"species": "SPECIES_DITTO", "level": 30}, {"species": "SPECIES_PIDGEY", "level": 30}, {"species": "SPECIES_CHARIZARD", "level": 70}],
            "place": {"map": "four_island", "cell": [16, 14], "facing": [0, -1]}, "steps": [{"beat": "C04", "flags": [["FLAG_SYS_POKEMON_GET", "0x828"]]}]},
        "c19-cycling-road": {"about": "the Cycling Road", "starter": "CHARMANDER", "party": [{"species": "SPECIES_CHARIZARD", "level": 70}],
            "place": {"map": "route17", "cell": [12, 20], "facing": [0, 1]},
            "steps": [{"beat": "C19", "flags": [["FLAG_SYS_POKEMON_GET", "0x828"], ["FLAG_SYS_ON_CYCLING_ROAD", "0x830"]], "items": [["ITEM_BICYCLE", 1]]}]}}}"#).unwrap();
    let on = ground(None);
    let egg = play(&format!("{}#c04-egg", list.display()), "four_island: DaycareMan (press A)", &[], &on);
    let road = walk(&format!("{}#c19-cycling-road", list.display()), &bot_lines("use ITEM_BICYCLE\nwalk down 3\nrefused ITEM_BICYCLE\nwalk up 2\n").unwrap(), &on);
    std::fs::remove_file(&list).unwrap();
    assert!(matches!(egg, End::Ran(_)), "C04: {egg:?}");
    assert!(matches!(road, End::Ran(_)), "C19: {road:?}");
}

/// A talk with a thing on the wall (a statue, a computer): the player stands before it, facing it as FireRed asks.
#[test]
fn a_talk_with_a_sign_stands_before_it() {
    assert_eq!(played("statue", "pokemon_mansion_2f: Statue (press A)", r#""place": {"map": "pokemon_mansion_2f", "cell": [28, 3], "facing": [1, 0]}"#), "ran");
}

/// An arrival scene that only walks (leaving the S.S. ANNE: no line is said) has started: the script moves the player while the map is entered.
#[test]
fn an_arrival_that_only_walks_has_started() {
    let list = std::env::temp_dir().join(format!("fr3d-proof-walk-arrival-{}.json", std::process::id()));
    std::fs::write(&list, r#"{"scenes": {"anne": {"about": "vermilion: ExitSSAnne (plays on arrival)", "starter": "CHARMANDER", "money": 3000,
        "party": [{"species": "SPECIES_CHARIZARD", "level": 40}], "place": {"map": "vermilion", "cell": [22, 34], "facing": [0, -1]},
        "steps": [{"beat": "anne", "flags": [["FLAG_SYS_POKEMON_GET", "0x828"]], "vars": [["VAR_MAP_SCENE_VERMILION_CITY", "0x407E", 2]]}]}}}"#).unwrap();
    let end = play(&format!("{}#anne", list.display()), "vermilion: ExitSSAnne (plays on arrival)", &[], &ground(None));
    let _ = std::fs::remove_file(list);
    match end {
        End::Ran(_) => {}
        End::Failed(why) | End::NotJudged(why) | End::Unlisted { why, .. } => panic!("{why}"),
    }
}

/// The Hall of Fame's screens are gone through with A, though no line of the field's is up.
#[test]
fn the_hall_of_fame_is_gone_through() {
    assert_eq!(played("hof", "hall_of_fame: EnterRoom (plays on arrival)", r#""place": {"map": "hall_of_fame", "cell": [5, 12], "facing": [0, -1]}"#), "ran");
}

#[test]
fn a_walk_and_the_ship_are_said_in_a_line() {
    let way = [Cell(1, 0), Cell(0, 1)];
    assert_eq!(walk_line(4, 9, Some(Cell(1, 3)), Some(&way)), "WALK person 4 movement 0x9 from 1,3 on the layer's way to 2,4");
    assert_eq!(walk_line(255, 9, None, None), "WALK the player movement 0x9 from nowhere as FireRed steps it");
    assert_eq!(ship_line("ssanne_exterior", true, Some(true)).as_deref(), Some("SHIP sailed, her object gone"));
    assert_eq!(ship_line("vermilion", false, Some(false)).as_deref(), Some("SHIP did not sail, her object still there"));
    assert_eq!(ship_line("pallet", false, Some(false)), None);
}

#[test]
fn the_player_s_cell_is_asked_only_where_the_scene_walked_him() {
    let facts = [Fact { who: None, cells: vec![Cell(8, 2)], beside: false }];
    assert_eq!(unseen_after(&facts, &[], Cell(4, 5), Cell(4, 5), false), None, "a talk that walks nobody");
    assert_eq!(unseen_after(&facts, &[], Cell(14, 7), Cell(8, 2), true), None, "walked to it, then warped away");
    assert!(unseen_after(&facts, &[], Cell(3, 3), Cell(3, 3), true).expect("walked elsewhere").contains("the player"));
    let walked = Changes { walked: true, ..Default::default() };
    assert!(differs(&Changes::default(), &walked).expect("FireRed walks him and this grid does not").contains("walked"));
    assert_eq!(differs(&walked, &Changes::default()), None);
}

#[test]
fn a_bad_step_says_who_stands_there() {
    let line = bump_line("town", 4, Cell(1, 2), &[(4, Cell(1, 2)), (7, Cell(1, 2))], Cell(0, 0));
    assert_eq!(line, "PROOF BUMP town person 4 at 1,2 | people there [7], player there false | all 4@1,2 7@1,2");
}
