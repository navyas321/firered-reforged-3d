//! BUG-5e1a7c5d: made-up rooms as the maker lays them (walls, their black, a fourth wall with a doorway), in the files' frame (cell x
//! runs x to x + 1); `seen` puts a point into the game's before it asks.

use super::*;

const WALL: f32 = 3.;
const DOOR: f32 = 1.48;
const AWAY: f32 = 6.;
const PITCH: f32 = 26.;

/// A flat face: `axis` is its normal's, `at` its plane, `a` and `b` its reach on the other two axes (the lower-numbered first).
struct Face {
    axis: usize,
    at: f32,
    a: (f32, f32),
    b: (f32, f32),
    normal: [f32; 3],
    fourth: bool,
}

struct Room {
    wide: i32,
    rows: i32,
    walked: Vec<(i32, i32)>,
    tops: HashMap<Cell, f32>,
    faces: Vec<Face>,
}

fn face(axis: usize, at: f32, a: (f32, f32), b: (f32, f32), sign: f32, fourth: bool) -> Face {
    let mut normal = [0.; 3];
    normal[axis] = sign;
    Face { axis, at, a, b, normal, fourth }
}

/// `.` walked; `#` wall (3 high); `c` a counter; `t` a shelf. `door`: the south doorway's column.
fn room(rows: &[&str], door: i32) -> Room {
    let (wide, deep) = (rows[0].len() as i32, rows.len() as i32);
    let at = |x: i32, z: i32| if x < 0 || z < 0 || x >= wide || z >= deep { None } else { rows[z as usize].chars().nth(x as usize) };
    let height = |c: char| match c {
        '#' => Some(WALL),
        'c' => Some(0.7),
        't' => Some(1.55),
        _ => None,
    };
    let mut out = Room { wide, rows: deep, walked: Vec::new(), tops: HashMap::new(), faces: Vec::new() };
    for z in 0..deep {
        for x in 0..wide {
            let (fx, fz) = (x as f32, z as f32);
            let c = at(x, z).unwrap_or('#');
            if c == '.' {
                out.walked.push((x, z));
                continue;
            }
            let Some(h) = height(c) else { continue };
            out.tops.insert(Cell(x, z), h);
            out.faces.push(face(1, h, (fx, fx + 1.), (fz, fz + 1.), 1., false));
            for (dx, dz) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                if at(x + dx, z + dz) != Some('.') {
                    continue;
                }
                out.faces.push(if dx == 0 {
                    face(2, fz + f32::from(dz > 0), (fx, fx + 1.), (0., h), dz as f32, false)
                } else {
                    face(0, fx + f32::from(dx > 0), (0., h), (fz, fz + 1.), dx as f32, false)
                });
            }
        }
    }
    // the black past the north, west and east walls
    for x in -1..=wide {
        out.faces.push(face(1, WALL, (x as f32, x as f32 + 1.), (-1., 0.), 1., false));
    }
    for z in 0..deep {
        for x in [-1, wide] {
            out.faces.push(face(1, WALL, (x as f32, x as f32 + 1.), (z as f32, z as f32 + 1.), 1., false));
        }
    }
    // the fourth wall on the south edge: open to door height at the door, black above and behind it
    let south = deep as f32;
    for x in 1..wide - 1 {
        let low = if x == door { DOOR } else { 0. };
        out.faces.push(face(2, south, (x as f32, x as f32 + 1.), (low, WALL), -1., true));
        out.faces.push(face(1, WALL, (x as f32, x as f32 + 1.), (south, south + 4.), 1., true));
    }
    out
}

impl Room {
    fn table(&self) -> Table {
        let floor = |x: i32, z: i32| self.walked.contains(&(x, z)).then_some(0.);
        table(self.wide, self.rows, floor, &self.tops, |_, _| AWAY * PITCH.to_radians().cos())
    }

    /// The table with nothing in it: today's room.
    fn whole(&self) -> Table {
        Table { wide: self.wide, rows: self.rows, ..Table::default() }
    }
}

fn seen(table: &Table, eye: [f32; 3], point: [f32; 3], face: &Face) -> bool {
    let game = |p: [f32; 3]| [p[0] - 0.5, p[1], p[2] - 0.5];
    drawn(table, game(eye), game(point), face.normal, face.fourth)
}

/// The eye for RED on `cell`, `turn` degrees round from the resting view (camera south of him).
fn eye_of((x, z): (i32, i32), turn: f32) -> [f32; 3] {
    let (flat, up) = (AWAY * PITCH.to_radians().cos(), AWAY * PITCH.to_radians().sin());
    let (sin, cos) = turn.to_radians().sin_cos();
    [x as f32 + 0.5 + flat * sin, up, z as f32 + 0.5 + flat * cos]
}

/// Where the line from `from` to `to` meets the face.
fn meets(face: &Face, from: [f32; 3], to: [f32; 3]) -> Option<[f32; 3]> {
    let along = to[face.axis] - from[face.axis];
    let part = (face.at - from[face.axis]) / along;
    if !(part > 1e-4 && part < 1. - 1e-4) {
        return None;
    }
    let p: [f32; 3] = std::array::from_fn(|k| from[k] + part * (to[k] - from[k]));
    let [i, j] = match face.axis { 0 => [1, 2], 1 => [0, 2], _ => [0, 1] };
    (p[i] > face.a.0 && p[i] < face.a.1 && p[j] > face.b.0 && p[j] < face.b.1).then_some(p)
}

/// Points spread over a face.
fn points(face: &Face) -> impl Iterator<Item = [f32; 3]> + '_ {
    let [i, j] = match face.axis { 0 => [1, 2], 1 => [0, 2], _ => [0, 1] };
    (0..16).map(move |n| {
        let part = |range: (f32, f32), k: i32| range.0 + (range.1 - range.0) * (k as f32 + 0.5) / 4.;
        let mut p = [0.; 3];
        p[face.axis] = face.at;
        p[i] = part(face.a, n % 4);
        p[j] = part(face.b, n / 4);
        p
    })
}

fn resting_picture_is_today_s(room: &Room) {
    let (table, whole) = (room.table(), room.whole());
    for &cell in &room.walked {
        let eye = eye_of(cell, 0.);
        for (n, face) in room.faces.iter().enumerate() {
            for p in points(face).filter(|p| p[2] < eye[2]) {
                assert_eq!(seen(&table, eye, p, face), seen(&whole, eye, p, face), "the player on {cell:?}, face {n} at {p:?}");
                assert!(!(face.fourth && seen(&table, eye, p, face)), "the fourth wall before the camera, the player on {cell:?} at {p:?}");
            }
        }
    }
}

const ROOM: [&str; 6] = ["#######", "#.....#", "#.....#", "#.....#", "#.....#", "#.....#"];

#[test]
fn no_drawn_face_stands_between_the_camera_and_red_at_four_turns() {
    let room = room(&ROOM, 3);
    let table = room.table();
    for &cell in &room.walked {
        for turn in [0., 90., 180., 270.] {
            let eye = eye_of(cell, turn);
            for high in [0.75, 1.35] {
                let red = [cell.0 as f32 + 0.5, high, cell.1 as f32 + 0.5];
                for (n, face) in room.faces.iter().enumerate() {
                    if let Some(p) = meets(face, red, eye) {
                        assert!(!seen(&table, eye, p, face), "turn {turn}, the player on {cell:?}: face {n} stands before him at {p:?}");
                    }
                }
            }
        }
    }
}

/// The owner, 12-31: "Stay solid." A room's own walls are drawn from every turn of the camera; only the wall the maker adds is taken
/// away, and only for an eye that stands behind it.
#[test]
fn a_room_s_own_walls_are_drawn_from_every_turn_of_the_camera() {
    let room = room(&ROOM, 3);
    let table = room.table();
    for &cell in &room.walked {
        for turn in [0., 90., 180., 270.] {
            let eye = eye_of(cell, turn);
            for (n, face) in room.faces.iter().enumerate().filter(|(_, f)| !f.fourth) {
                for p in points(face) {
                    assert!(seen(&table, eye, p, face), "turn {turn}, the player on {cell:?}: the room's own face {n} is gone at {p:?}");
                }
            }
        }
    }
}

#[test]
fn the_resting_view_draws_today_s_faces() {
    resting_picture_is_today_s(&room(&ROOM, 3));
}

#[test]
fn an_l_shaped_room_and_a_room_with_an_alcove_keep_their_resting_picture() {
    resting_picture_is_today_s(&room(&["#######", "#..####", "#..####", "#.....#", "#.....#", "#.....#"], 3));
    resting_picture_is_today_s(&room(&["#########", "#...#...#", "#...#...#", "#...##.##", "#.......#", "#.......#"], 4));
}

#[test]
fn a_counter_a_wall_across_the_room_and_a_thing_by_the_south_edge_never_give_way() {
    let room = room(&["#######", "#.....#", "#.ccc.#", "#.....#", "#..####", "#.....#", "#....t#"], 2);
    let table = room.table();
    for cell in [(2, 2), (3, 2), (4, 2), (3, 4), (4, 4), (5, 6)] {
        assert_eq!(table.lines.get(&cell), None, "{cell:?}");
    }
    assert!(table.lines.contains_key(&(3, 0)), "the north wall gives way");
}

#[test]
fn a_shelf_against_the_north_wall_goes_with_it_and_a_person_there_stays() {
    let room = room(&["#######", "#.ttt.#", "#.....#", "#.....#", "#.....#"], 3);
    let table = room.table();
    let eye = eye_of((3, 2), 180.);
    let shelf = face(2, 2., (3., 4.), (0., 1.55), 1., false);
    assert!(eye[2] < 0., "the camera stands behind the north wall");
    assert!(!seen(&table, eye, [3.5, 1., 2.], &shelf), "the shelf goes with the wall it leans on");
    assert!(!seen(&table, eye, [3.5, 1.55, 1.5], &face(1, 1.55, (3., 4.), (1., 2.), 1., false)), "its top too");
    assert!(seen(&table, eye, [3.5, 1., 2.5], &shelf), "a person before it stands on walked floor: nothing of theirs is cut");
    assert!(seen(&table, eye_of((3, 2), 0.), [3.5, 1., 2.], &shelf), "from the south it is there");
}

#[test]
fn the_switch_off_is_today_s_rooms() {
    let room = room(&ROOM, 3);
    let table = room.table();
    let eye = eye_of((3, 3), 180.);
    let game = |p: [f32; 3]| [p[0] - 0.5, p[1], p[2] - 0.5];
    let north = face(2, 1., (3., 4.), (0., WALL), 1., false);
    let fourth = face(2, 6., (1., 2.), (0., WALL), -1., true);
    for (on, north_drawn, fourth_drawn) in [(true, false, true), (false, true, false)] {
        assert_eq!(drawn_as(on, &table, game(eye), game([3.5, 2., 1.]), north.normal, false), north_drawn, "switch {on}");
        assert_eq!(drawn_as(on, &table, game(eye), game([1.5, 2., 6.]), fourth.normal, true), fourth_drawn, "switch {on}");
    }
}
