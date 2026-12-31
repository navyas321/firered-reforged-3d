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
    fourth: bool,
}

struct Room {
    walked: Vec<(i32, i32)>,
    faces: Vec<Face>,
}

fn face(axis: usize, at: f32, a: (f32, f32), b: (f32, f32), fourth: bool) -> Face {
    Face { axis, at, a, b, fourth }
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
    let mut out = Room { walked: Vec::new(), faces: Vec::new() };
    for z in 0..deep {
        for x in 0..wide {
            let (fx, fz) = (x as f32, z as f32);
            let c = at(x, z).unwrap_or('#');
            if c == '.' {
                out.walked.push((x, z));
                continue;
            }
            let Some(h) = height(c) else { continue };
            out.faces.push(face(1, h, (fx, fx + 1.), (fz, fz + 1.), false));
            for (dx, dz) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                if at(x + dx, z + dz) != Some('.') {
                    continue;
                }
                out.faces.push(if dx == 0 {
                    face(2, fz + f32::from(dz > 0), (fx, fx + 1.), (0., h), false)
                } else {
                    face(0, fx + f32::from(dx > 0), (0., h), (fz, fz + 1.), false)
                });
            }
        }
    }
    // the black past the north, west and east walls
    for x in -1..=wide {
        out.faces.push(face(1, WALL, (x as f32, x as f32 + 1.), (-1., 0.), false));
    }
    for z in 0..deep {
        for x in [-1, wide] {
            out.faces.push(face(1, WALL, (x as f32, x as f32 + 1.), (z as f32, z as f32 + 1.), false));
        }
    }
    // the fourth wall on the south edge: open to door height at the door, black above and behind it
    let south = deep as f32;
    for x in 1..wide - 1 {
        let low = if x == door { DOOR } else { 0. };
        out.faces.push(face(2, south, (x as f32, x as f32 + 1.), (low, WALL), true));
        out.faces.push(face(1, WALL, (x as f32, x as f32 + 1.), (south, south + 4.), true));
    }
    out
}


fn seen(eye: [f32; 3], point: [f32; 3], face: &Face) -> bool {
    let game = |p: [f32; 3]| [p[0] - 0.5, p[1], p[2] - 0.5];
    drawn(game(eye), game(point), face.fourth)
}

/// The eye for RED on `cell`, `turn` degrees round from the resting view (camera south of him).
fn eye_of((x, z): (i32, i32), turn: f32) -> [f32; 3] {
    let (flat, up) = (AWAY * PITCH.to_radians().cos(), AWAY * PITCH.to_radians().sin());
    let (sin, cos) = turn.to_radians().sin_cos();
    [x as f32 + 0.5 + flat * sin, up, z as f32 + 0.5 + flat * cos]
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

const ROOM: [&str; 6] = ["#######", "#.....#", "#.....#", "#.....#", "#.....#", "#.....#"];

/// The owner, 12-31: "Stay solid." A room's own walls are drawn from every turn of the camera; only the wall the maker adds is taken
/// away, and only for an eye that stands behind it.
#[test]
fn a_room_s_own_walls_are_drawn_from_every_turn_of_the_camera() {
    let room = room(&ROOM, 3);
    for &cell in &room.walked {
        for turn in [0., 90., 180., 270.] {
            let eye = eye_of(cell, turn);
            for (n, face) in room.faces.iter().enumerate().filter(|(_, f)| !f.fourth) {
                for p in points(face) {
                    assert!(seen(eye, p, face), "turn {turn}, the player on {cell:?}: the room's own face {n} is gone at {p:?}");
                }
            }
        }
    }
}

#[test]
fn the_added_south_wall_is_gone_from_behind_it_and_stands_when_the_camera_is_turned() {
    let fourth = face(2, 6., (1., 2.), (0., WALL), true);
    let point = [1.5, 2., 6.];
    assert!(!seen(eye_of((3, 3), 0.), point, &fourth), "the resting view: the camera stands south of it");
    assert!(seen(eye_of((3, 3), 180.), point, &fourth), "turned about, it is the far side");
    assert!(seen(eye_of((3, 3), 0.), [3.5, 2., 1.], &face(2, 1., (3., 4.), (0., WALL), false)), "the north wall from the south");
}
