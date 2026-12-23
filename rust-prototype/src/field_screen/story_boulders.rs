//! The walker's boulder search: where the way to a cell is shut by boulders (Mt. Ember, Victory Road, the Seafoam Islands), the pushes that open it are found by a bounded
//! search over his cell and the map's boulder cells, the model of the game's own STRENGTH (strength.rs): a step into a free cell moves him; a step at a boulder pushes it one
//! cell on when that cell is open, holds no other boulder and is no cave door, and he stays where he is (he walks in place; the next step takes the cell); a boulder pushed onto
//! a hole falls through and is gone; a boulder pushed onto a floor switch presses it. The search knows nothing of the game: the map is given as questions about cells, so it is
//! tried on small made-up maps.
use firered_native_prototype::Cell;
use std::collections::{HashMap, HashSet, VecDeque};

/// What the search is to bring about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Want {
    /// He stands on the cell.
    Stand(Cell),
    /// A boulder rests on the cell (a floor switch).
    Press(Cell),
    /// Any boulder has fallen through a hole (Seafoam's boulders, which fill the floors below).
    Fall,
    /// The boulder standing on the cell now has fallen through a hole: the walker chooses which one goes down, the others may only be moved.
    FallOf(Cell),
}

/// Where the chosen boulder of `Want::FallOf` is once it has fallen: a cell beside no floor, so no step meets it.
const GONE: Cell = Cell(-9, -9);

/// The states a search over a room of `cells` open cells with `boulders` of them may look at: no fixed number, the room's own size. With one boulder that is every
/// state there is (his cell times the boulder's), so a way that exists is found; several moved together get the same again for each.
pub(super) fn room_bound(cells: usize, boulders: usize) -> usize {
    cells.saturating_mul(cells).saturating_mul(boulders.max(1))
}

/// The map as the search asks about it.
pub(super) struct Floor<'a> {
    /// He may stand on the cell (terrain open; a warp's cell is not one, unless it is the goal).
    pub open: &'a dyn Fn(Cell) -> bool,
    /// A boulder pushed onto the cell falls through (MB_FALL_WARP).
    pub hole: &'a dyn Fn(Cell) -> bool,
    /// A boulder is not pushed onto the cell (a cave door).
    pub door: &'a dyn Fn(Cell) -> bool,
    /// Thin ice (the Icefall Cave's): the first step onto the cell cracks it, a second step onto it breaks it and he falls, so the cell is crossed once in a whole way.
    pub thin: &'a dyn Fn(Cell) -> bool,
    /// The game's elevation rule lets a step (his, or a pushed boulder's) go from the first cell to the second.
    pub step: &'a dyn Fn(Cell, Cell) -> bool,
}

const DIRS: [Cell; 4] = [Cell(0, 1), Cell(-1, 0), Cell(1, 0), Cell(0, -1)];

/// `solve`, one boulder at a time first, the others standing where they are: three boulders that may all move (Victory Road 1F) are more states than the bound, though one of
/// them alone presses the switch.
pub(super) fn solve_one_first(floor: &Floor, start: Cell, boulders: &[Cell], want: Want, bound: usize) -> Option<Vec<Cell>> {
    for (i, boulder) in boulders.iter().enumerate() {
        let rest: Vec<Cell> = boulders.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, c)| *c).collect();
        let open = |c: Cell| (floor.open)(c) && !rest.contains(&c);
        let one = Floor { open: &open, hole: floor.hole, door: floor.door, thin: floor.thin, step: floor.step };
        if let Some(keys) = solve(&one, start, &[*boulder], want, bound) {
            return Some(keys);
        }
    }
    solve(floor, start, boulders, want, bound)
}

/// The keys (as the way each is held) that bring `want` about from `start` with `boulders` standing, or `None` when no way is found within `bound` states. The shortest in keys.
pub(super) fn solve(floor: &Floor, start: Cell, boulders: &[Cell], want: Want, bound: usize) -> Option<Vec<Cell>> {
    let mut bs: Vec<Cell> = boulders.to_vec();
    bs.sort_by_key(|c| (c.0, c.1));
    // The chosen boulder of `FallOf` stands first and stays first; only the others are kept in order.
    let kept = match want {
        Want::FallOf(c) => {
            let Some(i) = bs.iter().position(|b| *b == c) else { return None };
            bs.remove(i);
            bs.insert(0, c);
            1
        }
        _ => 0,
    };
    let n0 = bs.len();
    let done = |p: Cell, b: &[Cell]| match want {
        Want::Stand(c) => p == c,
        Want::Press(c) => b.contains(&c),
        Want::Fall => b.len() < n0,
        Want::FallOf(_) => b.first() == Some(&GONE),
    };
    if done(start, &bs) {
        return Some(Vec::new());
    }
    // his cell, the boulders, and the thin ice cracked so far (the game keeps it in the session's flags: part of what a state is)
    type State = (Cell, Vec<Cell>, Vec<Cell>);
    let mut came: HashMap<State, (State, Cell)> = HashMap::new();
    let first: State = (start, bs, Vec::new());
    let mut seen: HashSet<State> = HashSet::from([first.clone()]);
    let mut queue = VecDeque::from([first.clone()]);
    while let Some(s) = queue.pop_front() {
        let (p, b, ice) = &s;
        for d in DIRS {
            let n = Cell(p.0 + d.0, p.1 + d.1);
            let next: State = if let Some(i) = b.iter().position(|c| *c == n) {
                let to = Cell(n.0 + d.0, n.1 + d.1);
                // A hole is a cell a boulder is pushed onto though no one may stand on it: the story walks' `open` leaves out every warp's cell (the holes of the Seafoam Islands are fall
                // warps), which let no boulder fall on any floor ("0 boulders fell"). The player's own step onto `n` still asks `open`.
                // (A boulder keeps the height it came at over a transition cell, elevation 0: the pusher's height, which `to` must join too. Victory Road 2F's (9, 11).)
                if !((floor.open)(to) || (floor.hole)(to)) || (floor.door)(to) || b.contains(&to) || !(floor.step)(n, to) || !(floor.step)(*p, to) {
                    continue;
                }
                let mut nb = b.clone();
                if (floor.hole)(to) {
                    if i < kept {
                        nb[i] = GONE;
                    } else {
                        nb.remove(i);
                    }
                } else {
                    nb[i] = to;
                    nb[kept..].sort_by_key(|c| (c.0, c.1));
                }
                (*p, nb, ice.clone())
            } else if (floor.open)(n) && (floor.step)(*p, n) {
                let mut ni = ice.clone();
                if (floor.thin)(n) {
                    if ni.contains(&n) {
                        continue;
                    }
                    ni.push(n);
                    ni.sort_by_key(|c| (c.0, c.1));
                }
                (n, b.clone(), ni)
            } else {
                continue;
            };
            if seen.contains(&next) {
                continue;
            }
            if seen.len() >= bound {
                return None;
            }
            seen.insert(next.clone());
            came.insert(next.clone(), (s.clone(), d));
            if done(next.0, &next.1) {
                let mut keys = vec![];
                let mut at = next;
                while let Some((prev, d)) = came.get(&at) {
                    keys.push(*d);
                    at = prev.clone();
                }
                keys.reverse();
                return Some(keys);
            }
            queue.push_back(next);
        }
    }
    None
}

/// The boulder cells after `keys` from `start`: what the game must show if the pushes were made as the search found them (the walker compares it with the field's own boulders after each key).
pub(super) fn replay(floor: &Floor, start: Cell, boulders: &[Cell], keys: &[Cell]) -> Vec<(Cell, Vec<Cell>)> {
    let mut p = start;
    let mut b: Vec<Cell> = boulders.to_vec();
    let mut out = Vec::new();
    for d in keys {
        let n = Cell(p.0 + d.0, p.1 + d.1);
        if let Some(i) = b.iter().position(|c| *c == n) {
            let to = Cell(n.0 + d.0, n.1 + d.1);
            if (floor.hole)(to) {
                b.remove(i);
            } else {
                b[i] = to;
            }
        } else {
            p = n;
        }
        let mut sorted = b.clone();
        sorted.sort_by_key(|c| (c.0, c.1));
        out.push((p, sorted));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up room from rows of text: `#` wall, `.` floor, `o` a boulder, `@` where he starts, `H` a hole, `S` a floor switch, `~` thin ice.
    struct Room {
        rows: Vec<Vec<char>>,
    }
    impl Room {
        fn new(rows: &[&str]) -> Room {
            Room { rows: rows.iter().map(|r| r.chars().collect()).collect() }
        }
        fn at(&self, c: Cell) -> char {
            if c.1 < 0 || c.0 < 0 {
                return '#';
            }
            self.rows.get(c.1 as usize).and_then(|r| r.get(c.0 as usize)).copied().unwrap_or('#')
        }
        fn find(&self, ch: char) -> Vec<Cell> {
            let mut v = vec![];
            for (y, r) in self.rows.iter().enumerate() {
                for (x, c) in r.iter().enumerate() {
                    if *c == ch {
                        v.push(Cell(x as i32, y as i32));
                    }
                }
            }
            v
        }
        fn solve(&self, want: Want) -> Option<Vec<Cell>> {
            let open = |c: Cell| self.at(c) != '#';
            let hole = |c: Cell| self.at(c) == 'H';
            let door = |_: Cell| false;
            let thin = |c: Cell| self.at(c) == '~';
            let floor = Floor { open: &open, hole: &hole, door: &door, thin: &thin, step: &|_: Cell, _: Cell| true };
            solve(&floor, self.find('@')[0], &self.find('o'), want, 100_000)
        }
    }

    /// Victory Road 1F: with three boulders that may all move the states pass the bound, though one of them alone reaches the switch.
    #[test]
    fn one_boulder_at_a_time_is_tried_before_all_of_them_together() {
        let r = Room::new(&["@.........", "..........", "..o.......", "..........", ".....o....", "..........", "..o.......", "..........", ".......S..", ".........."]);
        let open = |c: Cell| r.at(c) != '#';
        let no = |_: Cell| false;
        let floor = Floor { open: &open, hole: &no, door: &no, thin: &no, step: &|_: Cell, _: Cell| true };
        let (start, boulders, want) = (r.find('@')[0], r.find('o'), Want::Press(r.find('S')[0]));
        assert!(solve(&floor, start, &boulders, want, 20_000).is_none(), "all three together: more states than the bound");
        let keys = solve_one_first(&floor, start, &boulders, want, 20_000).expect("one of them alone reaches it");
        assert!(replay(&floor, start, &boulders, &keys).last().unwrap().1.contains(&r.find('S')[0]));
    }

    /// With no boulder in the way the shortest walk is found, a key for each step.
    #[test]
    fn a_free_way_is_a_walk() {
        let r = Room::new(&["@..", "..."]);
        assert_eq!(r.solve(Want::Stand(Cell(2, 0))).unwrap().len(), 2);
    }

    /// A boulder in a corridor is pushed along it to the end: he stays where he is for a push (the cell is taken by the next key), so to stand beside the boulder at the
    /// far end of five cells he pushes four times and steps four times, push and step by turns.
    #[test]
    fn a_boulder_in_a_corridor_is_pushed_on_and_the_push_keeps_him_where_he_is() {
        let r = Room::new(&["@o....#"]);
        let keys = r.solve(Want::Stand(Cell(4, 0))).unwrap();
        assert_eq!(keys, vec![Cell(1, 0); 8], "push, step, push, step, push, step, push, step");
    }

    /// A boulder against the wall at the end of a corridor cannot be pushed: no way, and the search says so rather than looping.
    #[test]
    fn a_boulder_that_cannot_move_shuts_the_way() {
        let r = Room::new(&["@o#."]);
        assert!(r.solve(Want::Stand(Cell(3, 0))).is_none());
    }

    /// A way that needs a boulder moved aside first (the boulder in the one-cell gap is pushed along the gap to its far end, and he stands beside it) is found, and the boulders after each key replay.
    #[test]
    fn a_boulder_in_a_gap_is_pushed_to_its_far_end() {
        let r = Room::new(&["#####", "@o...", "#####"]);
        let keys = r.solve(Want::Stand(Cell(3, 1))).unwrap();
        let open = |c: Cell| r.at(c) != '#';
        let (hole, door) = (|c: Cell| r.at(c) == 'H', |_: Cell| false);
        let floor = Floor { open: &open, hole: &hole, door: &door, thin: &|_: Cell| false, step: &|_: Cell, _: Cell| true };
        let after = replay(&floor, r.find('@')[0], &r.find('o'), &keys);
        assert_eq!(after.last().unwrap().0, Cell(3, 1));
        assert_eq!(after.last().unwrap().1, vec![Cell(4, 1)], "the boulder rests at the end of the gap");
    }

    /// A boulder pushed onto a hole falls through and is gone: the way past the hole's corridor is clear after it.
    #[test]
    fn a_boulder_pushed_onto_a_hole_is_gone() {
        let r = Room::new(&["@oH."]);
        let keys = r.solve(Want::Stand(Cell(3, 0))).unwrap();
        let open = |c: Cell| r.at(c) != '#';
        let (hole, door) = (|c: Cell| r.at(c) == 'H', |_: Cell| false);
        let floor = Floor { open: &open, hole: &hole, door: &door, thin: &|_: Cell| false, step: &|_: Cell, _: Cell| true };
        assert!(replay(&floor, r.find('@')[0], &r.find('o'), &keys).last().unwrap().1.is_empty(), "it fell");
    }

    /// A hole that is a warp's cell (the Seafoam Islands' holes are fall warps) is no place to stand, yet a boulder is pushed onto it and falls: `open` leaves it out, `hole` has it.
    #[test]
    fn a_boulder_is_pushed_onto_a_hole_that_is_no_place_to_stand() {
        let r = Room::new(&["@oH#"]);
        let open = |c: Cell| r.at(c) != '#' && r.at(c) != 'H';
        let (hole, door) = (|c: Cell| r.at(c) == 'H', |_: Cell| false);
        let floor = Floor { open: &open, hole: &hole, door: &door, thin: &|_: Cell| false, step: &|_: Cell, _: Cell| true };
        let keys = solve(&floor, r.find('@')[0], &r.find('o'), Want::Fall, 1000).expect("the boulder falls");
        assert_eq!(keys, vec![Cell(1, 0)], "one push east");
    }

    /// Of two boulders each beside a hole, the one asked for falls, though the other is nearer.
    #[test]
    fn the_boulder_asked_for_is_the_one_that_falls() {
        let r = Room::new(&["@oH...oH", "........"]);
        let far = Cell(6, 0);
        let keys = r.solve(Want::FallOf(far)).expect("the far one can fall");
        let open = |c: Cell| r.at(c) != '#';
        let (hole, door) = (|c: Cell| r.at(c) == 'H', |_: Cell| false);
        let floor = Floor { open: &open, hole: &hole, door: &door, thin: &|_: Cell| false, step: &|_: Cell, _: Cell| true };
        let after = replay(&floor, r.find('@')[0], &r.find('o'), &keys);
        assert!(!after.last().unwrap().1.contains(&far), "the far boulder is gone: {after:?}");
        assert_eq!(after.last().unwrap().1.len(), 1, "and it alone");
        assert!(r.solve(Want::FallOf(Cell(3, 1))).is_none(), "no boulder stands there");
    }

    /// A long push across a big room takes more states than any small fixed number; the room's own size is enough for one boulder, by construction.
    #[test]
    fn the_search_is_bounded_by_the_rooms_size_not_by_a_fixed_number() {
        let mut rows = vec![".".repeat(40); 30];
        rows[0].replace_range(0..1, "@");
        rows[2].replace_range(2..3, "o");
        rows[29].replace_range(39..40, "S");
        let r = Room::new(&rows.iter().map(String::as_str).collect::<Vec<_>>());
        let open = |c: Cell| r.at(c) != '#';
        let no = |_: Cell| false;
        let floor = Floor { open: &open, hole: &no, door: &no, thin: &no, step: &|_: Cell, _: Cell| true };
        let want = Want::Press(r.find('S')[0]);
        assert!(solve(&floor, r.find('@')[0], &r.find('o'), want, 300_000).is_none(), "more states than the old fixed number");
        assert!(solve(&floor, r.find('@')[0], &r.find('o'), want, room_bound(40 * 30, 1)).is_some());
    }

    /// A floor switch is pressed by a boulder resting on it, found by pushing it round the room (a turn needs the other side: here down, then along).
    #[test]
    fn a_switch_is_pressed_by_a_boulder_pushed_onto_it() {
        let r = Room::new(&["#.....", "#.o..S", "#.@...", "######"]);
        let keys = r.solve(Want::Press(r.find('S')[0])).unwrap();
        assert!(!keys.is_empty() && keys.len() < 12, "{keys:?}");
    }

    /// A boulder is pushed into a hole to let it fall: the corridor's boulder goes onto the hole at its end and is gone.
    #[test]
    fn a_boulder_is_pushed_down_a_hole_when_that_is_the_aim() {
        let r = Room::new(&["#.....", "#@o.H.", "#....."]);
        let keys = r.solve(Want::Fall).unwrap();
        assert_eq!(keys, vec![Cell(1, 0); 3], "push the boulder to (3,1), step to (2,1), push it onto the hole at (4,1)");
    }

    /// The bound ends a search that has no end: a room with more boulders than the bound allows gives `None`, not a hang.
    #[test]
    fn the_bound_ends_the_search() {
        let r = Room::new(&["@.......", "..o.o.o.", "........", ".o.o.o.o", "........", "#######X"]);
        let open = |c: Cell| r.at(c) != '#' && r.at(c) != 'X';
        let (hole, door) = (|_: Cell| false, |_: Cell| false);
        let floor = Floor { open: &open, hole: &hole, door: &door, thin: &|_: Cell| false, step: &|_: Cell, _: Cell| true };
        assert!(solve(&floor, Cell(0, 0), &r.find('o'), Want::Stand(Cell(7, 5)), 50).is_none());
    }

    /// A step of another elevation is no way, for him or for a boulder (Seafoam B1F, the Tanoby Key).
    #[test]
    fn a_step_the_elevation_rule_refuses_is_no_way() {
        let r = Room::new(&["@.."]);
        let open = |c: Cell| r.at(c) != '#';
        let (hole, door, thin) = (|_: Cell| false, |_: Cell| false, |_: Cell| false);
        let step = |_: Cell, to: Cell| to != Cell(2, 0);
        let floor = Floor { open: &open, hole: &hole, door: &door, thin: &thin, step: &step };
        assert!(solve(&floor, Cell(0, 0), &[], Want::Stand(Cell(2, 0)), 100).is_none());
        assert!(solve(&floor, Cell(0, 0), &[], Want::Stand(Cell(1, 0)), 100).is_some());
    }

    /// Thin ice is crossed once: a way over it is found, but a boulder pushed back across it needs him on the ice a second time (it has cracked, the second step breaks it
    /// and he falls), so that way is none; and where the ice can be gone round, the way round is taken.
    #[test]
    fn thin_ice_is_crossed_once_in_a_whole_way() {
        let r = Room::new(&["#@.~.G#"]);
        assert_eq!(r.solve(Want::Stand(r.find('G')[0])).unwrap(), vec![Cell(1, 0); 4], "over the ice once");
        // the boulder east of the ice is to go west onto the switch: he crosses to its east side (the ice cracks) and must follow it back over the ice (it breaks)
        let r = Room::new(&["#@.S.~.o..#", "#####....##"]);
        assert!(r.solve(Want::Press(r.find('S')[0])).is_none(), "the way back over the cracked ice is no way");
        // with a second corridor beside, the way east is round the ice, so it can be crossed once, at the end, and the way is found
        let r = Room::new(&["#@.S.~.o..#", "#.........#"]);
        assert!(r.solve(Want::Press(r.find('S')[0])).is_some(), "round the ice");
    }
}
