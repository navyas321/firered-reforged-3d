//! Continuous PC controller. Imported cells still define collision and event locations.
use super::*;

pub const RADIUS: f32 = 0.22;
/// How far a solid body claims around its cell's centre: a mover's centre stays this far from it (the player's radius and
/// the width of a person's own body).
pub const CLAIM: f32 = RADIUS + 0.32;

/// What a body on the map is to the player. SOLID: a person and every FireRed object the player talks to or pushes
/// (everything in a map's `npcs`: an item ball, a boulder, a tree, a Pokemon standing as an object); never passed through
/// and never ended inside. MET BY TOUCH: a roaming wild Pokemon (roam.rs, not in the map's objects): it blocks nothing,
/// touching it is the meeting (roam::TOUCH) and starts its battle from any direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Body {
    Solid,
    Touch,
}
impl Body {
    pub fn blocks(self) -> bool {
        self == Body::Solid
    }
}

/// The shortest distance from `c` to the path `from` to `to`.
fn path_distance(from: [f32; 2], to: [f32; 2], c: [f32; 2]) -> f32 {
    let d = [to[0] - from[0], to[1] - from[1]];
    let len2 = d[0] * d[0] + d[1] * d[1];
    let t = if len2 <= 1e-12 { 0. } else { (((c[0] - from[0]) * d[0] + (c[1] - from[1]) * d[1]) / len2).clamp(0., 1.) };
    distance(c, [from[0] + d[0] * t, from[1] + d[1] * t])
}

/// Whether a body at `at` overlaps a solid body centred at `c`: the one distance (CLAIM) every rule here uses.
fn overlaps(at: [f32; 2], c: [f32; 2]) -> bool {
    distance(at, c) < CLAIM
}

/// The one rule of a move against solid bodies (free movement; grid movement asks `Npc::claims` of the same cells): a body
/// moving along `from` to `to` never comes within CLAIM of a solid body's centre, at any point of its path. A solid body
/// the mover already overlaps at the start of the step does not block it at all, however the overlap arose (a scripted walk
/// never checks the player, as in FireRed; a load; a warp): he walks out, and the moment he is clear that body is solid again
/// from every direction. Nobody is ever boxed in, and nothing is pushed.
pub fn may_move(from: [f32; 2], to: [f32; 2], solids: &[[f32; 2]]) -> bool {
    solids.iter().all(|&c| overlaps(from, c) || path_distance(from, to, c) >= CLAIM)
}

/// Whether a person may step into `c` with the player's body at `body`: not into a cell the body is within CLAIM of.
pub fn body_claims(body: [f32; 2], c: Cell) -> bool {
    distance(body, [c.0 as f32, c.1 as f32]) < CLAIM
}
pub fn camera_vector(x: i32, z: i32, yaw: f32) -> [f32; 2] {
    let length = ((x * x + z * z) as f32).sqrt();
    if length == 0. {
        return [0., 0.];
    }
    let (sn, cs) = yaw.sin_cos();
    [
        (x as f32 * cs + z as f32 * sn) / length,
        (-x as f32 * sn + z as f32 * cs) / length,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world() -> World {
        World::load(&crate::game_data("world.json")).unwrap()
    }
    fn open() -> World {
        let mut w = world();
        for m in &mut w.maps {
            m.cells.fill(0x3000);
            m.behaviors.fill(0);
            m.npcs.clear();
            m.warps.clear();
            // The open fixture's own start: the cell the movement tests were written around.
            m.spawn = Cell(10, 10);
        }
        w
    }
    fn advance(c: &mut Controller, g: &mut Game, w: &World, v: [f32; 2], ticks: usize) {
        for _ in 0..ticks {
            c.tick(g, w, v, false, false);
        }
    }
    /// Two ladders, each landing him one cell south of the other.
    fn ladders() -> World {
        let mut w = open();
        for (id, at, to, land) in [("pallet", Cell(10, 8), "viridian", Cell(10, 11)), ("viridian", Cell(10, 10), "pallet", Cell(10, 9))] {
            let m = w.maps.iter_mut().find(|m| m.id == id).unwrap();
            let i = at.1 as usize * m.width() + at.0 as usize;
            m.behaviors[i] = 0x61;
            m.warps.push(crate::Warp { at, map: to.into(), to: land, source_index: 0, to_indoor: None });
        }
        w
    }

    /// BUG-5e1a7c7b: north to VIRIDIAN's PC from the west half of its cell, he stopped on the counter's corner and A said nothing. One
    /// arrow held against a corner that covers less than half of him takes him round it; a wall before his own middle does not.
    #[test]
    fn a_corner_that_covers_less_than_half_of_him_is_walked_round() {
        let mut w = open();
        for m in w.maps.iter_mut().filter(|m| m.id == "pallet") {
            let i = m.index(Cell(10, 9));
            m.cells[i] = 0x3400;
        }
        let walk = |x: f32, cell: i32| {
            let mut g = Game::new(&w, "pallet");
            g.position = Cell(cell, 10);
            let mut c = Controller::new(&g);
            c.position = [x, 10.];
            advance(&mut c, &mut g, &w, [0., -1.], 60);
            c.position
        };
        let round = walk(10.625, 11);
        assert!(round[1] < 8.9 && (10.7..=11.01).contains(&round[0]), "{round:?}");
        let held = walk(10.4, 10);
        assert!(held[1] > 9.6 && held[0] == 10.4, "the wall is before his middle: {held:?}");
    }
    /// The grid's step has the free walk's rule: a frame without the arrow is its release.
    #[test]
    fn on_the_grid_the_arrow_still_held_from_a_ladder_does_not_take_him_back() {
        let w = ladders();
        let hold = |g: &mut Game, d: Option<Cell>, frames: usize| {
            for _ in 0..frames {
                g.tick(&w, Input { direction: d, ..Default::default() });
            }
        };
        let (north, south) = (Cell(0, -1), Cell(0, 1));
        let mut g = Game::new(&w, "pallet");
        g.position = Cell(10, 10);
        let mut frames = 0;
        while g.map == "pallet" && frames < 200 {
            hold(&mut g, Some(north), 1);
            frames += 1;
        }
        assert_eq!((g.map.as_str(), g.position), ("viridian", Cell(10, 11)));
        hold(&mut g, Some(north), 60);
        assert_eq!(g.map, "viridian", "held on, he walks over the ladder");
        assert!(g.position.1 < 10, "{:?}", g.position);
        hold(&mut g, None, 30);
        hold(&mut g, Some(south), 120);
        assert_eq!(g.map, "pallet", "let go and come again, it takes him");
    }

    /// Let's Go's ladders land him beside the ladder, so the arrows still held took him straight back up (BUG-5e1a7c7b): the way
    /// back to the place he came from waits until the arrows have been let go or turned.
    #[test]
    fn the_arrows_still_held_from_a_ladder_do_not_take_him_back() {
        let w = ladders();
        let start = || {
            let mut g = Game::new(&w, "pallet");
            g.position = Cell(10, 10);
            let mut c = Controller::new(&g);
            c.warp_ready = true;
            let mut ticks = 0;
            while g.map == "pallet" && ticks < 200 {
                advance(&mut c, &mut g, &w, [0., -1.], 1);
                ticks += 1;
            }
            assert_eq!((g.map.as_str(), g.position), ("viridian", Cell(10, 11)));
            (g, c)
        };
        let (mut g, mut c) = start();
        advance(&mut c, &mut g, &w, [0., -1.], 60);
        assert_eq!(g.map, "viridian", "held on, he walks over the ladder");
        assert!(g.position.1 < 10, "{:?}", g.position);
        advance(&mut c, &mut g, &w, [0., 0.], 2);
        advance(&mut c, &mut g, &w, [0., 1.], 60);
        assert_eq!(g.map, "pallet", "let go and come again, it takes him");
        let (mut g, mut c) = start();
        advance(&mut c, &mut g, &w, [0., -1.], 16);
        assert_eq!(g.position, Cell(10, 10), "standing on the way back");
        advance(&mut c, &mut g, &w, [1., 0.], 4);
        assert_eq!(g.map, "viridian", "turned while on it, it takes nothing: he has not left it");
    }

    /// The owner's free movement (12-20, "doors do not play the opening animation or sound"): walking into a warp door that has a record starts
    /// Task_DoorWarp (the door's sound as it opens, the door shut behind him before the map changes), as the grid's step does; a door with no record
    /// (a cave mouth, stairs and every other warp are none) takes the warp at once as it always did.
    #[test]
    fn free_walking_into_a_door_with_a_record_opens_it_with_its_sound_before_the_warp() {
        let w = world();
        let door = Cell(27, 21);
        for (record, opens) in [(true, true), (false, false)] {
            let mut g = Game::new(&w, "saffron");
            g.position = Cell(27, 22);
            g.elevation = w.map("saffron").elevation(g.position);
            if record {
                g.door_cells.entry("saffron".to_string()).or_default().push((door, crate::door_anim::DoorSound::Normal));
            }
            let mut c = Controller::new(&g);
            c.warp_ready = true;
            let mut sounds = Vec::new();
            let (mut opening, mut frames, mut door_frames) = (false, 0, 0);
            while g.map == "saffron" && frames < 200 {
                c.tick(&mut g, &w, [0., -1.], false, false);
                frames += 1;
                sounds.extend(g.door_sounds.drain(..));
                opening |= g.door_warp.is_some();
                door_frames += g.door_warp.is_some() as usize;
            }
            assert_eq!(g.map, "saffron_house", "record: {record}: he gets in");
            assert_eq!(opening, opens, "record: {record}: the door sequence runs only for a door with a record");
            assert_eq!(sounds, if opens { vec![crate::door_anim::DoorSound::Normal] } else { vec![] }, "record: {record}: the sound is made once, before the map changes");
            // D-2173: Let's Go's timing, black within 0.35 s of the key, in place of FireRed's 58 pictures
            assert!(if opens { door_frames <= 21 } else { frames < 30 }, "record: {record}: {door_frames} pictures of door, {frames} in all");
        }
    }
    /// D-2173 (design/DESIGN-CROSSING-PAUSE-1222.md), coming out of a building in free movement: the first lit picture shows him outside, south of the
    /// door and not in its leaf, the door shut, with its sound once; nothing moves him in the dark, and he steps within 18 pictures of the light.
    #[test]
    fn free_coming_out_of_a_building_he_stands_outside_the_shut_door() {
        let w = world();
        let door = Cell(27, 21);
        let south = Cell(27, 22);
        let mut g = Game::new(&w, "saffron_house");
        g.position = Cell(4, 7);
        g.elevation = w.map("saffron_house").elevation(g.position);
        g.door_cells.entry("saffron".to_string()).or_default().push((door, crate::door_anim::DoorSound::Normal));
        let mut c = Controller::new(&g);
        c.warp_ready = true;
        let mut sounds = Vec::new();
        for _ in 0..300 {
            c.tick(&mut g, &w, [0., 1.], false, false);
            sounds.extend(g.door_sounds.drain(..));
            if g.map == "saffron" {
                break;
            }
        }
        assert_eq!((g.map.as_str(), g.position, g.door_hidden), ("saffron", south, false), "outside at once, seen, south of the door");
        assert_eq!(g.door_moving(&|cell| cell == door), crate::door_anim::Door::Closed, "the door is shut behind him");
        assert_eq!(sounds, vec![crate::door_anim::DoorSound::Normal], "the door's sound, once");
        for _ in 0..40 {
            c.tick(&mut g, &w, [0., 1.], false, false);
        }
        assert_eq!(g.position, south, "nobody moves in the dark");
        g.screen_held = false; // the field lights the screen once the new map is up (the warp's fade, not under test)
        let lit = c.position;
        for _ in 0..18 {
            c.tick(&mut g, &w, [0., 1.], false, false);
        }
        assert!(c.position != lit || g.position != south, "he steps within 18 pictures of the light: {:?}", c.position);
    }
    #[test]
    fn arbitrary_angle_is_continuous_and_speed_normalized() {
        let w = open();
        let mut g = Game::new(&w, "pallet");
        let mut c = Controller::new(&g);
        advance(&mut c, &mut g, &w, camera_vector(0, -1, 0.31), 8);
        assert!((distance(c.position, [10., 10.]) - 0.5).abs() < 0.002);
        assert!(c.position[0].fract().abs() > 0.1);
        assert!(g.motion.is_none());
        let end = c.position;
        advance(&mut c, &mut g, &w, [0., 0.], 16);
        assert_eq!(end, c.position);
        for v in [[1., 0.], [1., 1.]] {
            let mut g = Game::new(&w, "pallet");
            let mut c = Controller::new(&g);
            advance(&mut c, &mut g, &w, v, 8);
            assert!((distance(c.position, [10., 10.]) - 0.5).abs() < 0.002);
        }
    }
    #[test]
    fn radius_collision_slides_without_corner_cutting_or_tunnelling() {
        let mut w = open();
        for y in 0..20 {
            let i = w.maps[0].index(Cell(11, y));
            w.maps[0].cells[i] |= 0x400;
        }
        let mut g = Game::new(&w, "pallet");
        let mut c = Controller::new(&g);
        for _ in 0..50 {
            c.tick(&mut g, &w, [1., -1.], true, false);
            assert!(clear(&w, &g.map, c.position, c.position, g.elevation));
        }
        assert!(c.position[0] <= 10.281);
        assert!(c.position[1] < 8.);
        let i = w.maps[0].index(Cell(10, 9));
        w.maps[0].cells[i] |= 0x400;
        let mut g = Game::new(&w, "pallet");
        let mut c = Controller::new(&g);
        advance(&mut c, &mut g, &w, [1., -1.], 80);
        assert!(c.position[0] < 10.3 && c.position[1] > 9.7);
    }
    #[test]
    fn doors_stairs_and_connections_survive_continuous_motion() {
        let w = world();
        let mut g = Game::new(&w, "pallet");
        g.position = Cell(6, 8);
        let mut c = Controller::new(&g);
        for _ in 0..30 {
            c.tick(&mut g, &w, [0., -1.], false, false);
            if g.map == "home" {
                break;
            }
        }
        // He stands on the mat (BUG-04b7f29b), and pushing back south takes it at once.
        assert_eq!((g.map.as_str(), g.position), ("home", Cell(4, 8)));
        for _ in 0..35 {
            c.tick(&mut g, &w, [0., 1.], false, false);
            if g.map == "pallet" {
                break;
            }
        }
        assert_eq!((g.map.as_str(), g.position), ("pallet", Cell(6, 8)));
        let w = open();
        let mut g = Game::new(&w, "pallet");
        g.position = Cell(12, 0);
        let mut c = Controller::new(&g);
        c.position[0] = 12.17;
        advance(&mut c, &mut g, &w, [0., -1.], 10);
        assert_eq!(g.map, "route1");
        assert!((c.position[0] - 12.17).abs() < 0.001);
        advance(&mut c, &mut g, &w, [0., 1.], 10);
        assert_eq!(g.map, "pallet");
        assert!((c.position[1]).abs() < 0.001);
        // The stairs up (1F's up-right stairs, (10, 2)) are a directional stairs (BUG-d65a974e): north onto them he stands on them, east
        // takes them up, and the bedroom keeps him.
        let w = world();
        let mut g = Game::new(&w, "home");
        g.position = Cell(10, 3);
        let mut c = Controller::new(&g);
        c.warp_ready = true;
        advance(&mut c, &mut g, &w, [0., -1.], 16);
        assert_eq!((g.map.as_str(), g.position), ("home", Cell(10, 2)), "north onto the stairs is no warp");
        advance(&mut c, &mut g, &w, [1., 0.], 4);
        assert_eq!((g.map.as_str(), g.position), ("bedroom", Cell(10, 2)), "east on them goes up, onto the bedroom's stairs");
        advance(&mut c, &mut g, &w, [0., 0.], 120);
        assert_eq!(g.map, "bedroom");
    }
    /// The bedroom's stairs down are a directional stairs (BUG-d65a974e, FireRed's TryArrowWarp): he lands on them coming up, walks off
    /// them east onto the floor, and back west onto them takes them down (free-smoke: the controller stayed disarmed beside the landing and
    /// stopped at the wall).
    #[test]
    fn west_on_the_bedroom_stairs_takes_them_down() {
        let w = world();
        let mut g = Game::new(&w, "home");
        g.position = Cell(10, 3);
        let mut c = Controller::new(&g);
        c.warp_ready = true;
        advance(&mut c, &mut g, &w, [0., -1.], 16);
        advance(&mut c, &mut g, &w, [1., 0.], 4);
        assert_eq!((g.map.as_str(), g.position), ("bedroom", Cell(10, 2)));
        advance(&mut c, &mut g, &w, [0., 0.], 10);
        advance(&mut c, &mut g, &w, [1., 0.], 16);
        assert_eq!((g.map.as_str(), g.position), ("bedroom", Cell(11, 2)), "east off the stairs onto the floor");
        advance(&mut c, &mut g, &w, [-1., 0.], 20);
        assert_eq!((g.map.as_str(), g.position), ("home", Cell(10, 2)), "west onto them goes down");
    }
    /// BL-3223: while the game is locked (a script; a trainer who has seen the player) the stick moves nobody in free
    /// movement, as the keys move nobody on the grid; unlocked, the same push walks.
    #[test]
    fn the_games_lock_holds_the_player_in_free_movement() {
        let w = open();
        let mut g = Game::new(&w, "pallet");
        let mut c = Controller::new(&g);
        let (from, cell) = (c.position, g.position);
        g.script_locked = true;
        advance(&mut c, &mut g, &w, [1., 0.], 30);
        assert_eq!((c.position, g.position), (from, cell), "held");
        assert!(!c.moving);
        g.script_locked = false;
        advance(&mut c, &mut g, &w, [1., 0.], 30);
        assert!(c.position[0] > from[0], "free again: {:?}", c.position);
    }
    /// BL-3196, one rule for every body: a person (and every object the player talks to or pushes) is solid from all eight
    /// directions, walking or running, in free movement and in grid movement, whether it stands or is mid-step (it claims the
    /// cell it leaves too); the player is never inside one and, once overlapping, can always step away (never boxed in); and
    /// a person never steps into a cell the player's body is within CLAIM of.
    #[test]
    fn people_are_solid_from_every_side_and_the_player_is_never_boxed_in() {
        let dirs: Vec<[f32; 2]> = (-1..=1).flat_map(|x| (-1..=1).map(move |y| [x as f32, y as f32])).filter(|d| *d != [0., 0.]).collect();
        let unit = |d: [f32; 2]| [d[0] / distance(d, [0., 0.]), d[1] / distance(d, [0., 0.])];
        for moving in [false, true] {
            let mut w = open();
            let mut n = world().map("pallet").npcs[0].clone();
            n.at = Cell(12, 11);
            n.elevation = 3;
            n.leaving = moving.then_some(Cell(13, 11));
            w.maps[0].npcs.push(n);
            let mut solids = vec![[12., 11.]];
            if moving {
                solids.push([13., 11.]);
            }
            for run in [false, true] {
                for d in &dirs {
                    // Free movement from three cells away straight at it: never within CLAIM of its body, at any tick.
                    let start = [12. - 3. * d[0], 11. - 3. * d[1]];
                    let mut g = Game::new(&w, "pallet");
                    g.running_shoes = true;
                    g.position = cell(start);
                    let mut c = Controller::new(&g);
                    c.position = start;
                    for t in 0..100 {
                        c.tick(&mut g, &w, *d, run, false);
                        for s in &solids {
                            assert!(distance(c.position, *s) >= CLAIM - 0.001, "moving {moving} run {run} {d:?} tick {t}: {:?} in {s:?}", c.position);
                        }
                    }
                    // Grid movement (diagonals allowed): never onto its cells.
                    let step = Cell(d[0] as i32, d[1] as i32);
                    let mut g = Game::new(&w, "pallet");
                    g.running_shoes = true;
                    g.allow_diagonal = true;
                    g.position = Cell(12 - 3 * step.0, 11 - 3 * step.1);
                    for t in 0..120 {
                        g.tick(&w, Input { direction: Some(step), run, interact: false });
                        assert!(g.position != Cell(12, 11) && (!moving || g.position != Cell(13, 11)), "grid moving {moving} run {run} {d:?} tick {t}: {:?}", g.position);
                    }
                    // Overlapping it (0.45 from its centre) from this side: every step that does not bring him closer
                    // to any body he overlaps is allowed, so some direction always moves.
                    let u = unit(*d);
                    let start = [12. + 0.45 * u[0], 11. + 0.45 * u[1]];
                    let mut moved = 0;
                    for e in &dirs {
                        let mut g = Game::new(&w, "pallet");
                        g.running_shoes = true;
                        g.position = cell(start);
                        let mut c = Controller::new(&g);
                        c.position = start;
                        for _ in 0..3 {
                            c.tick(&mut g, &w, *e, run, false);
                        }
                        if distance(c.position, start) > 0.01 {
                            moved += 1;
                        }
                    }
                    assert!(moved > 0, "boxed in at {start:?} moving {moving}");
                }
            }
        }
        // A person never steps into a cell the player's body is within CLAIM of: the youngster of the Viridian Pokemon
        // Center wanders about (2,3) while the player's body stands at every quarter cell around it.
        let data = crate::actors::Data::source();
        let scripts = crate::field::Data::source();
        let base = world();
        let (mut x, mut steps) = (1.0f32, 0);
        while x <= 4.0 {
            let mut y = 2.0f32;
            while y <= 5.0 {
                let mut world = base.clone();
                let mut actors = crate::actors::Actors::default();
                actors.load_fixture(&data, "viridian_center", &mut world);
                let mut game = Game::new(&world, "viridian_center");
                game.position = cell([x, y]);
                game.body = Some([x, y]);
                let mut before: Vec<Cell> = actors.actors.iter().map(|a| a.at).collect();
                for frame in 0..500 {
                    let around = crate::actors::Around { world: &world, frozen: false, selected: 0 };
                    actors.tick(&scripts, &mut game, &around).unwrap();
                    actors.sync_fixture(&mut world);
                    for (i, a) in actors.actors.iter().enumerate() {
                        if a.at != before[i] {
                            steps += 1;
                            assert!(!body_claims([x, y], a.at), "frame {frame}: {} stepped into {:?} beside the body at {x},{y}", a.object.local_id, a.at);
                            before[i] = a.at;
                        }
                    }
                }
                y += 0.25;
            }
            x += 0.25;
        }
        assert!(steps > 100, "the people walked: {steps}");
    }
    /// The corner (read of #206): walls behind and to the left, a person on the cell's centre, the player overlapping it at
    /// (-0.28, -0.28) (a scripted walk can leave him there). Right or forward moves him; once clear the same person blocks him
    /// from the side he left by, from every direction.
    #[test]
    fn a_player_overlapping_a_person_in_a_corner_walks_out_and_is_then_blocked() {
        let mut w = open();
        for y in 0..20 {
            let i = w.maps[0].index(Cell(11, y));
            w.maps[0].cells[i] |= 0x400;
        }
        for x in 0..20 {
            let i = w.maps[0].index(Cell(x, 10));
            w.maps[0].cells[i] |= 0x400;
        }
        let mut n = world().map("pallet").npcs[0].clone();
        n.at = Cell(12, 11);
        n.elevation = 3;
        w.maps[0].npcs.push(n);
        let person = [12., 11.];
        for (out, back) in [([1., 0.], [-1., 0.]), ([0., 1.], [0., -1.]), ([1., 1.], [-1., -1.])] {
            let start = [11.72, 10.72];
            let mut g = Game::new(&w, "pallet");
            g.position = cell(start);
            let mut c = Controller::new(&g);
            c.position = start;
            advance(&mut c, &mut g, &w, out, 80);
            assert!(distance(c.position, start) > 0.5 && distance(c.position, person) >= CLAIM - 0.001, "out {out:?}: {:?}", c.position);
            let clear_at = c.position;
            advance(&mut c, &mut g, &w, back, 80);
            assert!(distance(c.position, person) >= CLAIM - 0.001, "back {back:?} went in: {:?} from {clear_at:?}", c.position);
        }
    }
    #[test]
    fn npc_body_and_fractional_interaction_lock_movement() {
        let mut w = open();
        let mut n = world().map("pallet").npcs[0].clone();
        n.at = Cell(10, 9);
        n.elevation = 3;
        w.maps[0].npcs.push(n);
        let mut g = Game::new(&w, "pallet");
        let mut c = Controller::new(&g);
        advance(&mut c, &mut g, &w, [0., -1.], 24);
        assert!(c.position[1] >= 9.539);
        c.yaw = std::f32::consts::PI;
        c.tick(&mut g, &w, [0., 0.], false, true);
        assert!(g.dialogue.is_some());
        let before = c.position;
        advance(&mut c, &mut g, &w, [1., 0.], 30);
        assert_eq!(c.position, before);
    }
    /// A in free movement (the default) reaches what A reaches cell by cell: a Pokemon Center's PC starts EventScript_PC,
    /// and a hidden item is found from the cell beside it (until 0.10.6 only people and signs answered).
    #[test]
    fn a_pc_and_a_hidden_item_answer_a_in_free_movement() {
        let mut w = World::load(&crate::game_data("world.json")).unwrap();
        let press = |w: &World, map: &str, at: Cell, face: Cell| {
            let mut g = Game::new(w, map);
            (g.field_scripts, g.position, g.facing, g.elevation) = (true, at, face, w.map(map).elevation(at));
            let mut c = Controller::new(&g);
            c.tick(&mut g, w, [0., 0.], false, true);
            g.pending_script.map(|s| s.0)
        };
        let m = w.map("viridian_center");
        let pc = (0..m.height() as i32).flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y))).find(|c| m.behavior(*c) == crate::MB_PC);
        let pc = pc.expect("a Pokemon Center has a PC");
        assert_eq!(press(&w, "viridian_center", pc.offset(Cell(0, 1)), Cell(0, -1)).as_deref(), Some("EventScript_PC"));
        assert_eq!(press(&w, "viridian_center", pc.offset(Cell(0, 1)), Cell(0, 1)), None, "his back to it");

        let core = crate::core::Data::source();
        let state = crate::core::State::new(&core, 42, 1234);
        let mut actors = crate::actors::Actors::default();
        actors.load(&crate::actors::Data::source(), "viridian_forest", &state, &[]).unwrap();
        actors.sync(&mut w, &state);
        let m = w.map("viridian_forest");
        let beside = |h: &crate::HiddenItem| {
            let face = [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)];
            face.into_iter().map(|f| (h.at.offset(Cell(-f.0, -f.1)), f)).find(|(at, _)| m.walkable(*at) && (h.elevation == 0 || h.elevation == m.elevation(*at)))
        };
        let (at, face) = m.hidden.iter().find_map(beside).expect("a hidden item with a way to it");
        assert_eq!(press(&w, "viridian_forest", at, face).as_deref(), Some("EventScript_HiddenItemScript"));
    }
    #[test]
    fn elevation_and_directional_barriers_remain_enforced() {
        for behavior in [0, 0x31] {
            let mut w = open();
            let i = w.maps[0].index(Cell(11, 10));
            if behavior == 0 {
                w.maps[0].cells[i] = 0x4000;
            } else {
                w.maps[0].behaviors[i] = behavior;
            }
            let mut g = Game::new(&w, "pallet");
            let mut c = Controller::new(&g);
            advance(&mut c, &mut g, &w, [1., 0.], 60);
            assert_eq!(g.position, Cell(10, 10));
        }
    }
    #[test]
    fn ledge_jump_finishes_without_renderer() {
        let w = world();
        let m = w.map("route1");
        let start = (0..m.height() as i32 - 2)
            .flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y)))
            .find(|p| {
                m.walkable(*p)
                    && collision(&w, "route1", *p, 3, SOUTH) == Collision::Ledge
                    && m.walkable(p.offset(Cell(0, 2)))
            })
            .unwrap();
        let mut g = Game::new(&w, "route1");
        g.position = start;
        g.elevation = m.elevation(start);
        let mut c = Controller::new(&g);
        c.warp_ready = true;
        let mut started = false;
        for _ in 0..80 {
            c.tick(&mut g, &w, [0., 1.], false, false);
            started |= g.motion.is_some();
            if started && g.motion.is_none() {
                break;
            }
        }
        assert!(started);
        assert_eq!(g.position, start.offset(Cell(0, 2)));
        assert_eq!(c.height, 0.);
    }
    /// AUDIO-CENSUS must-fix 6 in free movement: the jump over a ledge asks for SE_LEDGE as it begins, once.
    #[test]
    fn a_free_ledge_jump_asks_for_its_sound_once() {
        let w = world();
        let m = w.map("route1");
        let start = (0..m.height() as i32 - 2)
            .flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y)))
            .find(|p| m.walkable(*p) && collision(&w, "route1", *p, 3, SOUTH) == Collision::Ledge && m.walkable(p.offset(Cell(0, 2))))
            .unwrap();
        let mut g = Game::new(&w, "route1");
        g.position = start;
        g.elevation = m.elevation(start);
        let mut c = Controller::new(&g);
        c.warp_ready = true;
        let mut all = Vec::new();
        for _ in 0..80 {
            c.tick(&mut g, &w, [0., 1.], false, false);
            all.extend(std::mem::take(&mut g.step_sounds));
            if g.position == start.offset(Cell(0, 2)) && g.motion.is_none() {
                break;
            }
        }
        assert_eq!(g.position, start.offset(Cell(0, 2)));
        assert_eq!(all, ["ledge"]);
    }

    /// AUDIO-CENSUS must-fix 7 in free movement: pushing straight at a wall is heard, once in 16 ticks, and walking free along it is not.
    #[test]
    fn a_free_push_at_a_wall_is_heard_and_a_slide_along_it_is_not() {
        let w = world();
        let m = w.map("route1");
        let (start, d) = (0..m.height() as i32)
            .flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y)))
            .find_map(|p| {
                if !m.walkable(p) || m.behavior(p) != 0x00 {
                    return None;
                }
                [NORTH, SOUTH, EAST, WEST].into_iter().find(|d| collision(&w, "route1", p, m.elevation(p), *d) == Collision::Impassable && w.destination("route1", p.offset(*d)).is_some_and(|(id, q)| crate::bump_is_heard(m.behavior(p), Some(w.map(&id).behavior(q)), *d))).map(|d| (p, d))
            })
            .expect("a wall beside a plain cell of Route 1");
        let mut g = Game::new(&w, "route1");
        g.position = start;
        g.elevation = m.elevation(start);
        let mut c = Controller::new(&g);
        c.warp_ready = true;
        let mut heard = 0;
        for _ in 0..60 {
            c.tick(&mut g, &w, [d.0 as f32, d.1 as f32], false, false);
            heard += std::mem::take(&mut g.step_sounds).iter().filter(|h| **h == "bump").count();
        }
        assert!((3..=4).contains(&heard), "60 ticks of a push at a wall: {heard}");
        assert_eq!(g.position, start);
    }

    /// A frame on a Cycling Road slope whose keys are spent on a blocked way (`Game::slope_step` true, no step begun) is a frame like any other: the grid
    /// counts it in `game.ticks` (`Game::tick`), and free movement left it out until now.
    #[test]
    fn a_slope_frame_that_only_spends_the_keys_is_counted_in_free_movement_as_on_the_grid() {
        use crate::{riding::Mount, Cell, Input, NORTH, EAST, WEST};
        let w = world();
        let (id, at, d) = w
            .maps
            .iter()
            .flat_map(|m| {
                let (width, height) = (m.width() as i32, m.height() as i32);
                (0..height).flat_map(move |y| (0..width).map(move |x| (m, Cell(x, y))))
            })
            .filter(|(m, p)| crate::is_pull_down(m.behavior(*p)))
            .find_map(|(m, p)| {
                [NORTH, EAST, WEST]
                    .into_iter()
                    .find(|d| collision(&w, &m.id, p, m.elevation(p), *d) != Collision::None)
                    .map(|d| (m.id.clone(), p, d))
            })
            .expect("a Cycling Road slope cell with a blocked side");
        let ready = || {
            let mut g = Game::new(&w, &id);
            g.position = at;
            g.elevation = w.map(&id).elevation(at);
            g.mount = Some(Mount::bicycle());
            g
        };
        // The grid: the key held toward the blocked side spends the frame, and the frame is counted.
        let mut grid = ready();
        let before = grid.ticks;
        grid.tick(&w, Input { direction: Some(d), run: false, interact: false });
        assert!(grid.motion.is_none(), "a blocked slope: no step begins");
        assert_eq!(grid.ticks, before + 1, "the grid counts the frame");
        // Free movement: the stick toward the same side.
        let mut g = ready();
        let mut c = Controller::new(&g);
        let before = g.ticks;
        c.tick(&mut g, &w, [d.0 as f32, d.1 as f32], false, false);
        assert!(g.motion.is_none(), "a blocked slope: no step begins");
        assert_eq!(g.ticks, before + 1, "free movement counts the frame as the grid does");
    }
    /// A ledge jump begun in free movement takes its first frame of movement in the frame it begins (event_object_movement.c
    /// 5649-5653), so it lasts FireRed's 32 frames counting that one, as on the grid; it began a frame late (33) until now.
    #[test]
    fn a_ledge_jump_in_free_movement_takes_thirty_two_frames_counting_the_one_it_began_on() {
        let w = world();
        let m = w.map("route1");
        let start = (0..m.height() as i32 - 2)
            .flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y)))
            .find(|p| m.walkable(*p) && collision(&w, "route1", *p, 3, SOUTH) == Collision::Ledge && m.walkable(p.offset(Cell(0, 2))))
            .unwrap();
        let mut g = Game::new(&w, "route1");
        g.position = start;
        g.elevation = m.elevation(start);
        let mut c = Controller::new(&g);
        c.warp_ready = true;
        // The body walks up to the ledge's edge first; the jump's frames are counted from the frame it began on.
        let mut frames = 0;
        for _ in 0..120 {
            c.tick(&mut g, &w, [0., 1.], false, false);
            let under_way = g.motion.is_some();
            if frames > 0 || under_way {
                frames += 1;
            }
            if frames > 0 && !under_way {
                break;
            }
        }
        assert_eq!(g.position, start.offset(Cell(0, 2)));
        assert_eq!(frames, 32);
    }
}
pub fn cell(p: [f32; 2]) -> Cell {
    Cell((p[0] + 0.5).floor() as i32, (p[1] + 0.5).floor() as i32)
}
fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}
/// How far `p` stands from the middle of cell `at` along whichever way is farther: under half a cell, `p` is in it.
fn off(p: [f32; 2], at: Cell) -> f32 {
    (p[0] - at.0 as f32).abs().max((p[1] - at.1 as f32).abs())
}
/// How far into a warp's cell he is when it takes him, wherever across it he walks in.
const WARP_IN: f32 = 0.45;
fn facing(v: [f32; 2]) -> Cell {
    if v[0].abs() > v[1].abs() {
        Cell(v[0].signum() as i32, 0)
    } else {
        Cell(0, v[1].signum() as i32)
    }
}

/// A corner that covers less than half of him (his own lane goes on) is walked round with the one arrow held, as in Let's Go
/// (BUG-5e1a7c7b): where he stands this sub-step, drawn toward the lane's middle. `axis`, `amount`: the step the corner stopped.
fn round_corner(world: &World, map: &str, p: [f32; 2], axis: usize, v: [f32; 2], amount: f32, elevation: u8) -> Option<[f32; 2]> {
    let side = 1 - axis;
    let lane = cell(p);
    let mut d = [0; 2];
    d[axis] = amount.signum() as i32;
    let mut to = p;
    to[side] += ([lane.0, lane.1][side] as f32 - p[side]).clamp(-amount.abs(), amount.abs());
    let mut middle = p;
    middle[side] = [lane.0, lane.1][side] as f32;
    let mut on = middle;
    on[axis] += amount;
    (v[side].abs() <= v[axis].abs() * 0.4
        && to != p
        && collision(world, map, lane, elevation, Cell(d[0], d[1])) == Collision::None
        && clear(world, map, middle, on, elevation)
        && clear(world, map, p, to, elevation))
    .then_some(to)
}

/// Circle against original solid cells and static NPCs, including neighbouring maps.
pub fn clear(world: &World, map: &str, from: [f32; 2], p: [f32; 2], elevation: u8) -> bool {
    let center = cell(p);
    let mut solids: Vec<[f32; 2]> = Vec::new();
    for y in center.1 - 1..=center.1 + 1 {
        for x in center.0 - 1..=center.0 + 1 {
            let q = Cell(x, y);
            let nearest = [
                p[0].clamp(x as f32 - 0.5, x as f32 + 0.5),
                p[1].clamp(y as f32 - 0.5, y as f32 + 0.5),
            ];
            if distance(p, nearest) >= RADIUS - 0.0001 {
                continue;
            }
            let Some((id, target)) = world.destination(map, q) else {
                return false;
            };
            let m = world.map(&id);
            let e = m.elevation(target);
            if !m.terrain_walkable(target)
                || (elevation != 0 && e != 0 && e != 15 && elevation != e)
            {
                return false;
            }
            for npc in &m.npcs {
                if npc.claims(target)
                    && Body::Solid.blocks()
                    && (elevation == 0 || npc.elevation == 0 || npc.elevation == elevation)
                {
                    solids.push([x as f32, y as f32]);
                }
            }
        }
    }
    may_move(from, p, &solids)
}

#[derive(Clone, Debug)]
pub struct Controller {
    pub position: [f32; 2],
    pub yaw: f32,
    pub height: f32,
    pub moving: bool,
    /// How fast he went over the ground in the last tick, in tiles a second (0 while he stands): what his feet are
    /// played at (gait.rs).
    pub pace: f32,
    pub(crate) warp_ready: bool,
    /// The way the arrows were held as a warp took him, and the place he left: until they are let go or turned, no warp leads him
    /// back there (BUG-5e1a7c7b: Let's Go lands him beside a ladder, and the arrows still held walked him onto it again).
    back: Option<(Cell, String)>,
    jump_from: [f32; 2],
}
impl Controller {
    pub fn new(game: &Game) -> Self {
        Self {
            position: [game.position.0 as f32, game.position.1 as f32],
            yaw: (game.facing.0 as f32).atan2(game.facing.1 as f32),
            height: 0.,
            moving: false,
            pace: 0.,
            warp_ready: false,
            back: None,
            jump_from: [0., 0.],
        }
    }
    /// The cell ahead of the cell he stands in, the way he faces.
    pub fn ahead(&self) -> Cell {
        cell(self.position).offset(facing([self.yaw.sin(), self.yaw.cos()]))
    }
    pub fn reset(&mut self, game: &Game) {
        *self = Self::new(game);
    }
    /// A jump the game began itself (the jump onto the water, surf.rs) is drawn from where the body stands now.
    pub fn begin_motion(&mut self) {
        self.jump_from = self.position;
    }
    /// The body presses against the edge of the cell `d` from `game.position` (within the body's radius of its border, wherever across the
    /// cell, BUG-5e1a7c7b): what the jump onto land and the push of a boulder wait for, as the ledge's jump does.
    fn at_edge(&self, game: &Game, axis: usize, d: Cell) -> bool {
        let (along, edge) = if axis == 0 {
            (self.position[0], game.position.0 as f32 + d.0 as f32 * 0.5)
        } else {
            (self.position[1], game.position.1 as f32 + d.1 as f32 * 0.5)
        };
        (along - edge).abs() < RADIUS + 0.06
    }
    /// North on a made place's arrow warp before a door: the door's own sequence, as the grid's step has it (`Game::try_laid_door`), never
    /// the warp at once (BUG-5e1a7c6b).
    fn laid_door(&mut self, game: &mut Game, world: &World) -> bool {
        let opens = game.facing == Cell(0, -1) && game.motion.is_none() && game.try_laid_door(world);
        if opens {
            // The door's step began inside that call: it is drawn from where the body stands (BUG-5e1a7c6e).
            self.begin_motion();
            self.warp_ready = false;
        }
        opens
    }
    fn warp(&mut self, game: &mut Game, world: &World, at: Cell) {
        game.position = at;
        let (left, way) = (game.map.clone(), game.facing);
        // (the free walk keeps the way back itself: the grid's own note would outlive its release here)
        game.back = None;
        // A warp taken is Task_ExitDoor's where he lands on a door that has a record (SetUpWarpExitTask looks at the landing cell only).
        game.arrive_at(world, true);
        self.position = [game.position.0 as f32, game.position.1 as f32];
        self.warp_ready = false;
        self.back = (game.map != left).then_some((way, left));
    }
    /// A warp to `map` would take him back where he has just come from, the arrows still held as they were.
    fn leads_back(&self, map: &str) -> bool {
        self.back.as_ref().is_some_and(|(_, left)| left == map)
    }
    /// A in the free walk asks what the grid's A asks (`Game::interact`, GetInteractionScript): the cell ahead of the cell he stands in,
    /// wherever in it he stands, a person two off across a counter, then the water. Never a distance, never a cell beside or behind.
    fn interact(&self, game: &mut Game, world: &World) {
        if game.dialogue.is_none() {
            game.facing = facing([self.yaw.sin(), self.yaw.cos()]);
        }
        game.interact(world);
    }
    /// The slope's step (Game::slope_step) for the free walk: the keys are the stick's cardinal direction and B. True when the slope took
    /// the tick (a step began, or the keys were spent on it).
    fn slope(&mut self, game: &mut Game, world: &World, vector: [f32; 2], run: bool) -> bool {
        let length = (vector[0] * vector[0] + vector[1] * vector[1]).sqrt();
        let direction = (length.is_finite() && length >= 0.0001).then(|| facing(vector));
        if !game.slope_step(world, &Input { direction, run, interact: false }) {
            return false;
        }
        self.jump_from = self.position;
        self.moving = true;
        self.yaw = (game.facing.0 as f32).atan2(game.facing.1 as f32);
        true
    }
    /// A step begun this frame takes its first frame of movement in the same frame (event_object_movement.c 5649-5653: every
    /// MovementAction_*_Step0 inits the step and returns its Step1, which moves the sprite), as `Game::tick` does on the grid: a slope
    /// tile takes `SLOPE_TICKS` frames, a ledge 32, counting the frame the step began on. `counted` is false where this frame has not
    /// yet been counted in `game.ticks`. The frame is counted whether or not a step began in it: a slope step that only spent his keys (the
    /// tile beyond blocks the bike) is a frame of the grid's too (`Game::tick` counts every frame).
    fn first_frame(&mut self, game: &mut Game, world: &World, counted: bool) {
        if !counted {
            game.ticks += 1;
            game.sky_tick();
        }
        if game.motion.is_none() {
            return;
        }
        game.advance_motion(world);
        self.follow_motion(game);
        self.moving = true;
    }
    /// The body goes where the step under way has taken him (or stands on the cell it ended on).
    fn follow_motion(&mut self, game: &Game) {
        if let Some(m) = &game.motion {
            let t = m.progress();
            self.position = [
                self.jump_from[0] + (m.to.0 as f32 - self.jump_from[0]) * t,
                self.jump_from[1] + (m.to.1 as f32 - self.jump_from[1]) * t,
            ];
            self.height = crate::jump_rise(m.jump, t);
            // The spin turns him through its four poses on the way (game.spin_facing).
            if let Some(pose) = game.spin_facing() {
                self.yaw = (pose.0 as f32).atan2(pose.1 as f32);
            }
        } else {
            self.position = [game.position.0 as f32, game.position.1 as f32];
            self.height = 0.;
            self.warp_ready = false;
        }
    }
    /// One fixed simulation tick. Sweep short substeps and slide along blocked axes.
    pub fn tick(
        &mut self,
        game: &mut Game,
        world: &World,
        vector: [f32; 2],
        run: bool,
        interact: bool,
    ) {
        self.step(game, world, vector, run, interact);
        game.body = Some(self.position);
    }
    fn step(
        &mut self,
        game: &mut Game,
        world: &World,
        mut vector: [f32; 2],
        run: bool,
        interact: bool,
    ) {
        self.moving = false;
        self.pace = 0.;
        // (let go or turned: the way back is a way like any other again)
        if self.back.as_ref().is_some_and(|(way, _)| vector[0].hypot(vector[1]) < 0.0001 || facing(vector) != *way) {
            self.back = None;
        }
        // Through a warp and still dark (Game::door_held).
        if game.door_held() {
            return;
        }
        // Task_DoorWarp (Game::door_frame): the door opens, he steps in, it closes and the screen fades before the warp.
        if game.door_warp.is_some() {
            let walking = game.motion.is_some();
            game.tick(world, Input::default());
            if !walking && game.motion.is_some() {
                self.begin_motion();
            }
            // (before a leaf he stands, D-2310: his body stays where it is)
            let stands = game.motion.as_ref().is_some_and(|m| m.from == m.to);
            if !stands && (game.motion.is_some() || game.door_warp.is_none()) {
                self.follow_motion(game);
            }
            self.moving = !stands && game.motion.is_some();
            return;
        }
        // The spinner floor carries him on (Game::spin_step): the next spin step starts from where his body is.
        if game.motion.is_none() && !interact && game.spin_step(world) {
            self.jump_from = self.position;
            self.moving = true;
            self.first_frame(game, world, false);
            return;
        }
        // The Cycling Road's slope carries him down it (Game::slope_step) from the cell his body is in, as the spinner floor does.
        if game.motion.is_none() && !interact && self.slope(game, world, vector, run) {
            self.first_frame(game, world, false);
            return;
        }
        if game.motion.is_some() {
            game.tick(world, Input::default());
            self.follow_motion(game);
            self.moving = true;
            return;
        }
        // Task_BumpBoulder: he walks in place until the boulder has taken its step. What has rolled out of his hands (the dock's
        // truck, BUG-5e1a7cad) he stands and looks after.
        if game.pushing > 0 {
            game.tick(world, Input::default());
            self.moving = game.pushing == 0 || crate::strength::push_pace(game).is_some();
            return;
        }
        game.ticks += 1;
        game.sky_tick();
        if interact {
            // FL-11: nothing on the ground happens to a high flyer: no one is talked to from the air.
            if game.sky.is_none() || game.dialogue.is_some() {
                self.interact(game, world);
            }
            return;
        }
        // The game's lock holds the player in free movement as it does on the grid (Game::tick): a script, or a
        // trainer who has seen him (BL-3223: he walked about through the trainer's "!" and walk up).
        if game.script_locked {
            return;
        }
        if game.dialogue.is_some() {
            return;
        }
        // The rise and the landing take his keys (FL-6).
        if game.sky.as_ref().is_some_and(crate::flight::Sky::moving) {
            return;
        }
        let length = (vector[0] * vector[0] + vector[1] * vector[1]).sqrt();
        if !length.is_finite() || length < 0.0001 {
            return;
        }
        if length > 1. {
            vector[0] /= length;
            vector[1] /= length;
        }
        let desired = vector[0].atan2(vector[1]);
        let diff = (desired - self.yaw).sin().atan2((desired - self.yaw).cos());
        self.yaw += diff.clamp(-0.22, 0.22);
        game.facing = facing(vector);
        let m = world.map(&game.map);
        // TryArrowWarp (field_control_avatar.c 825-838; BUG-d65a974e, BUG-04b7f29b): standing on a directional stairs or an exit mat, the
        // stick held its way takes its warp at once, whatever lies beyond it, as the key does on the grid (Game::step). A warp lands him on
        // a mat (`arrival_cell`), its way behind him: pushed back that way, he goes out without a step off it first.
        if game.sky.is_none()
            && cell(self.position) == game.position
            && (self.position[0] - game.position.0 as f32) * game.facing.0 as f32 + (self.position[1] - game.position.1 as f32) * game.facing.1 as f32 >= -0.30
            && m.stair_warp(game.position, game.facing).is_some_and(|w| !self.leads_back(&w.map))
        {
            if self.laid_door(game, world) {
                return;
            }
            self.warp(game, world, game.position);
            return;
        }
        let running =
            run && game.running_shoes && m.allow_running && m.behavior(game.position) != 0x0a;
        let stride = 1. / match (game.surf, game.mount) {
            (Some(_), _) => f32::from(crate::surf::TICKS_PER_TILE),
            (None, Some(m)) => f32::from(m.ticks_per_tile()),
            (None, None) => if running { 8. } else { 16. },
        };
        let steps = (stride / 0.035_f32).ceil() as usize;
        // The way he pushes was blocked in a sub-step: if he got nowhere at all this tick it is a wall he walked into (SE_WALL_HIT, `Game::bump`).
        let mut blocked = false;
        for _ in 0..steps {
            let before = self.position;
            for axis in 0..2 {
                let amount = vector[axis] * stride / steps as f32;
                if amount.abs() < 0.00001 {
                    continue;
                }
                let mut next = self.position;
                next[axis] += amount;
                let d = if axis == 0 {
                    Cell(amount.signum() as i32, 0)
                } else {
                    Cell(0, amount.signum() as i32)
                };
                // FL-7: high up nothing collides, no door is a door and no ledge a jump; the only edges are the world's and a closed
                // sky's (FL-9), which turn him round.
                if game.sky.is_some() {
                    let (old_cell, next_cell) = (cell(self.position), cell(next));
                    if next_cell == old_cell {
                        self.position = next;
                    } else if let Some((id, q)) = world.destination(&game.map, next_cell) {
                        if id != game.map {
                            if let Err(closed) = game.sky_door(world, &id) {
                                game.sky_refuse(closed, d);
                                continue;
                            }
                            next[0] += (q.0 - next_cell.0) as f32;
                            next[1] += (q.1 - next_cell.1) as f32;
                            game.previous = (game.map.clone(), game.position);
                            game.map = id;
                        } else {
                            game.previous = (game.map.clone(), game.position);
                        }
                        self.position = next;
                        game.position = q;
                        game.settle_elevation(world);
                    }
                    continue;
                }
                let m = world.map(&game.map);
                // Door thresholds are solid cells; trigger before the circular body hits them.
                if axis == 1 && amount < 0. && vector[1] < -0.5 && self.warp_ready {
                    if let Some(w) = m.warps.iter().find(|w| {
                        m.behavior(w.at) == 0x69
                            && !self.leads_back(&w.map)
                            && (next[0] - w.at.0 as f32).abs() < 0.5
                            && self.position[1] > w.at.1 as f32 + 0.5
                            && next[1] <= w.at.1 as f32 + 0.75
                    }) {
                        // TryDoorWarp: a door with a record opens first, its sound as it does (Game::try_door_warp); the sequence then warps him.
                        let south = Cell(w.at.0, w.at.1 + 1);
                        if game.motion.is_none() && game.position == south {
                            game.facing = Cell(0, -1);
                            if game.try_door_warp(world) {
                                self.begin_motion();
                                self.warp_ready = false;
                                return;
                            }
                        }
                        self.warp(game, world, w.at);
                        return;
                    }
                }
                // Ledge jumps stay scripted, but start from an unsnapped approach point.
                if self.warp_ready
                    && facing(vector) == d
                    && collision(world, &game.map, game.position, game.collision_elevation(world), d)
                        == Collision::Ledge
                {
                    let along = if axis == 0 {
                        self.position[0]
                    } else {
                        self.position[1]
                    };
                    let edge = if axis == 0 {
                        game.position.0 as f32 + d.0 as f32 * 0.5
                    } else {
                        game.position.1 as f32 + d.1 as f32 * 0.5
                    };
                    if (along - edge).abs() < RADIUS + 0.06 {
                        if let Some((id, to)) = world
                            .destination(&game.map, game.position.offset(Cell(d.0 * 2, d.1 * 2)))
                        {
                            if world.map(&id).walkable(to) {
                                self.jump_from = self.position;
                                // PlayerJumpLedge: SE_LEDGE as the jump begins.
                                game.step_sounds.push("ledge");
                                game.motion = Some(Motion {
                                    from: game.position,
                                    to,
                                    target_map: id,
                                    ticks: 0,
                                    duration: 32,
                                    jump: true,
                                });
                                self.first_frame(game, world, true);
                                return;
                            }
                        }
                    }
                }
                // CanStopSurfing: the body reaches land at the water's edge: the jump onto it (surf.rs). TryPushBoulder: the body presses a boulder
                // with STRENGTH on (strength.rs); he walks in place and the field moves it.
                if facing(vector) == d && self.at_edge(game, axis, d) {
                    if game.surf.is_some() && game.stop_surfing(world, d) {
                        self.jump_from = self.position;
                        self.first_frame(game, world, true);
                        return;
                    }
                    if game.strength && game.push_boulder(world, d) {
                        self.moving = true;
                        return;
                    }
                }
                let old_cell = cell(self.position);
                let next_cell = cell(next);
                // FL-4: a low flyer with SURF on crosses between land and water (their heights differ) as it crosses the land.
                let skim = game.skims()
                    && (world.map(&game.map).water(old_cell) || world.destination(&game.map, next_cell).is_some_and(|(id, c)| world.map(&id).water(c)));
                if next_cell != old_cell {
                    let c = collision(world, &game.map, old_cell, game.collision_elevation(world), d);
                    if c != Collision::None && !(skim && c == Collision::Elevation) {
                        blocked |= facing(vector) == d;
                        continue;
                    }
                }
                let at = if skim { 0 } else { game.collision_elevation(world) };
                if !clear(world, &game.map, self.position, next, at) {
                    if let Some(round) = round_corner(world, &game.map, self.position, axis, vector, amount, at) {
                        self.position = round;
                    } else {
                        blocked |= facing(vector) == d;
                    }
                    continue;
                }
                if let Some((id, q)) = world.destination(&game.map, next_cell) {
                    game.previous = (game.map.clone(), game.position);
                    if id != game.map {
                        next[0] += (q.0 - next_cell.0) as f32;
                        next[1] += (q.1 - next_cell.1) as f32;
                        game.map = id;
                    }
                    self.position = next;
                    let entered = game.position != q;
                    game.position = q;
                    game.settle_elevation(world);
                    // A step on to a spinner tile or a stopping tile begins or ends the spin (Game::entered_cell).
                    if entered {
                        game.entered_cell(world);
                    }
                }
            }
            self.moving |= distance(before, self.position) > 0.00001;
            // FL-14: the air has no doors.
            if game.sky.is_some() {
                continue;
            }
            let m = world.map(&game.map);
            // The doors of a lift (warps of FireRed's to its dynamic warp) fire as any warp tile does. A warp event fires on arrival only on
            // a warp tile or on an exit mat's side cell (BL-3282, D-1106: `Map::fires`): where a hole drops him is floor.
            let doors = m.warps.iter().filter(|w| m.fires(w)).map(|w| w.at).chain(m.dynamic_warps.iter().copied());
            if self.warp_ready {
                // A directional stairs or an arrow warp only going its own way (BUG-d65a974e, BUG-04b7f29b, `Map::warp_way`): any other way
                // it is a tile he walks over.
                let taken = |w: &&crate::Warp| m.fires(w) && !self.leads_back(&w.map) && m.warp_way(w).is_none_or(|way| way == game.facing);
                if let Some(at) = m.warps.iter().filter(taken).map(|w| w.at).filter(|at| m.behavior(*at) != 0x69).chain(m.dynamic_warps.iter().copied()).find(|at| {
                    off(self.position, *at) < WARP_IN
                }) {
                    if at == game.position && self.laid_door(game, world) {
                        return;
                    }
                    self.warp(game, world, at);
                    return;
                }
                // (on the way back with the arrows still held: he has to leave the cell and come again)
                if m.warps.iter().any(|w| m.fires(w) && self.leads_back(&w.map) && off(self.position, w.at) < WARP_IN) {
                    self.warp_ready = false;
                }
            } else if doors.into_iter().all(|at| off(self.position, at) > 0.5) {
                self.warp_ready = true;
            }
        }
        if blocked && !self.moving {
            game.bump(world, game.facing);
        }
        // His intended ground speed (the stick's tilt times his step), not what this tick got past a wall.
        if self.moving {
            self.pace = length.min(1.) * stride * crate::gait::TICKS_HZ;
        }
    }
}

#[cfg(test)]
#[path = "free_talk_test.rs"]
mod talk_test;

#[cfg(test)]
#[path = "free_press_test.rs"]
mod press_test;
