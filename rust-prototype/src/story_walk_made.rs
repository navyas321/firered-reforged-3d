//! By hand: the story's steps walked over the world the game's loader makes, by the game's own movement (`route::step`). No window, no game.
//! FR3D_STORY names the steps' file ({"reset": [flag], "moved": [[place, local id]], "steps": [{name, place, who, held, hide, show, edges}]}),
//! FR3D_WORLD_ZONES the made world (without it FireRed's own maps are walked). A step that does not walk is printed and fails the test.
use crate::{Cell, EAST, MB_WATERFALL, NORTH, SOUTH, WEST, World, route, world_zone};
use serde::Deserialize;
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Deserialize)]
struct Story {
    reset: Vec<String>,
    moved: Vec<(String, u16)>,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
struct Step {
    name: String,
    place: String,
    who: Option<String>,
    held: Vec<String>,
    hide: Vec<String>,
    show: Vec<String>,
    edges: Vec<(String, String)>,
}

/// The HM a thing in the way is taken with.
fn taken_with(graphics: &str) -> Option<&'static str> {
    match graphics {
        "OBJ_EVENT_GFX_PUSHABLE_BOULDER" => Some("strength"),
        "OBJ_EVENT_GFX_ROCK_SMASH_ROCK" => Some("smash"),
        "OBJ_EVENT_GFX_CUT_TREE" => Some("cut"),
        _ => None,
    }
}

/// Every place the walk from `starts` reaches; `edges` are ways no step is (a ferry).
fn reach(world: &World, starts: &[route::At], held: &HashSet<String>, edges: &[(String, String)]) -> HashSet<route::At> {
    let mut seen: HashSet<route::At> = starts.iter().cloned().collect();
    let mut todo: VecDeque<route::At> = starts.iter().cloned().collect();
    let mut ferried = HashSet::new();
    while let Some(at) = todo.pop_front() {
        let mut next = Vec::new();
        for (i, (from, to)) in edges.iter().enumerate() {
            if *from == at.map && ferried.insert(i) {
                next.extend(arrivals(world, to));
            }
        }
        for d in [NORTH, SOUTH, WEST, EAST] {
            let step = if held.contains("surf") { route::step_surfing(world, &at, d) } else { route::step(world, &at, d) };
            next.extend(step);
            // The waterfall climbed with its HM: up the fall to the first water above it.
            if d == NORTH && held.contains("waterfall") {
                let map = world.map(&at.map);
                let mut c = at.cell.offset(NORTH);
                if map.in_bounds(c) && map.behavior(c) == MB_WATERFALL {
                    while map.in_bounds(c) && map.behavior(c) == MB_WATERFALL {
                        c = c.offset(NORTH);
                    }
                    if map.in_bounds(c) {
                        next.push(route::At { map: at.map.clone(), cell: c, elevation: at.elevation });
                    }
                }
            }
        }
        for n in next {
            if seen.insert(n.clone()) {
                todo.push_back(n);
            }
        }
    }
    seen
}

/// The ways into `place`, and what the walk had beside each: the fault's cause is read off it.
fn ways_into(world: &World, seen: &HashSet<route::At>, place: &str, depth: u8) -> Vec<String> {
    let mut out = Vec::new();
    for map in &world.maps {
        for w in map.warps.iter().filter(|w| w.map == place) {
            let near: Vec<String> = [NORTH, SOUTH, WEST, EAST]
                .into_iter()
                .map(|d| {
                    let c = w.at.offset(d);
                    let there = seen.iter().any(|a| a.map == map.id && a.cell == c);
                    let who = map.npcs.iter().filter(|p| p.at == c).map(|p| p.script.clone()).collect::<String>();
                    format!("{c:?} {} {who}{}", if there { "walked" } else { "not" }, if map.in_bounds(c) && map.terrain_walkable(c) { "" } else { " wall" })
                })
                .collect();
            let cells = seen.iter().filter(|a| a.map == map.id).count();
            out.push(format!("    way in from {} {:?} ({cells} cells of it walked): {}", map.id, w.at, near.join("; ")));
            if cells == 0 && depth < 3 {
                out.extend(ways_into(world, seen, &map.id, depth + 1));
            }
        }
        if map.joined.iter().any(|(other, _)| other == place) {
            let walked: Vec<Cell> = seen.iter().filter(|a| a.map == map.id).map(|a| a.cell).collect();
            let (x, y): (Vec<i32>, Vec<i32>) = walked.iter().map(|c| (c.0, c.1)).unzip();
            let span = |v: &[i32]| format!("{:?}..{:?}", v.iter().min(), v.iter().max());
            out.push(format!("    {place} is joined to {} ({} cells walked, x {}, y {})", map.id, walked.len(), span(&x), span(&y)));
        }
    }
    out
}

/// Where a way into `place` sets one down: the cells of its own ways out.
fn arrivals(world: &World, place: &str) -> Vec<route::At> {
    let Some(map) = world.maps.iter().find(|m| m.id == place) else { return Vec::new() };
    map.warps.iter().map(|w| route::At { map: place.to_owned(), cell: w.at, elevation: map.elevation(w.at) }).collect()
}

#[test]
fn the_story_walks_over_the_loaded_world() {
    let Ok(file) = std::env::var("FR3D_STORY") else { return };
    let story: Story = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let data = crate::game_data("world.json");
    let mut world = match world_zone::setting(std::env::var_os(world_zone::SETTING)) {
        Some(folder) => world_zone::places(Some(&folder), &data, &|_, _| true).unwrap(),
        None => World::load(&data).unwrap(),
    };
    // A gate a script opens in play is open here: the steps' switches and keys are not played.
    if let Some(laid) = world.laid.clone() {
        for map in &mut world.maps {
            let width = map.width();
            for cell in laid.gates(&map.id).flat_map(|g| g.cells.clone()).filter(|c| map.in_bounds(*c)).collect::<Vec<_>>() {
                map.cells[cell.1 as usize * width + cell.0 as usize] &= !0x0C00;
            }
        }
    }
    let everyone: HashMap<String, Vec<crate::Npc>> = world.maps.iter().map(|m| (m.id.clone(), m.npcs.clone())).collect();
    let moved: HashSet<(String, u16)> = story.moved.into_iter().collect();
    let mut hidden: HashSet<String> = story.reset.into_iter().collect();
    let mut held: HashSet<String> = HashSet::new();
    let start = ["player_house_1f", "home", "pallet"].iter().find(|p| world.maps.iter().any(|m| m.id == **p)).unwrap();
    let mut stood: Vec<route::At> = arrivals(&world, start);
    let mut faults = Vec::new();
    for (n, step) in story.steps.iter().enumerate() {
        hidden.extend(step.hide.iter().cloned());
        step.show.iter().for_each(|f| {
            hidden.remove(f);
        });
        for map in &mut world.maps {
            map.npcs = everyone[&map.id]
                .iter()
                .filter(|p| !hidden.contains(&p.flag))
                .filter(|p| match taken_with(&p.graphics) {
                    Some(hm) => !held.contains(hm),
                    None => p.graphics != "OBJ_EVENT_GFX_ITEM_BALL" && !p.movement.contains("WANDER") && !p.movement.contains("WALK") && !moved.contains(&(map.id.clone(), p.local_id)),
                })
                .cloned()
                .collect();
        }
        let seen = reach(&world, &stood, &held, &step.edges);
        let inside: Vec<&route::At> = seen.iter().filter(|a| a.map == step.place).collect();
        let person = step.who.as_ref().and_then(|who| everyone.get(&step.place)?.iter().find(|p| p.script.to_lowercase().contains(&who.to_lowercase())));
        // Beside the person, or across a counter from them.
        let goal = inside
            .iter()
            .filter(|a| person.is_none_or(|p| {
                let (dx, dy) = ((a.cell.0 - p.at.0).abs(), (a.cell.1 - p.at.1).abs());
                (dx == 0 && (1..=2).contains(&dy)) || (dy == 0 && (1..=2).contains(&dx))
            }))
            .min_by_key(|a| (a.cell.1, a.cell.0))
            .map(|a| (*a).clone());
        match goal {
            Some(at) => {
                stood.insert(0, at);
                stood.truncate(12);
            }
            None => {
                let places: HashSet<&str> = seen.iter().map(|a| a.map.as_str()).collect();
                let why = match person {
                    _ if !world.maps.iter().any(|m| m.id == step.place) => "no such place in this world".to_owned(),
                    Some(p) if !inside.is_empty() => format!("in {}, {} cells walked, none beside {} at {:?}", step.place, inside.len(), p.script, p.at),
                    _ => format!("{} not reached ({} places walked)", step.place, places.len()),
                };
                faults.push(format!("step {} {}: {why}; stood on {} {:?}", n + 1, step.name, stood[0].map, stood[0].cell));
                if inside.is_empty() {
                    faults.extend(ways_into(&world, &seen, &step.place, 0));
                }
                // (go on as if there, so that one stop does not hide the next)
                stood.extend(arrivals(&world, &step.place).into_iter().take(4));
            }
        }
        held.extend(step.held.iter().cloned());
    }
    eprintln!("{} steps, {} did not walk", story.steps.len(), faults.iter().filter(|f| !f.starts_with(' ')).count());
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// By hand: what the game's collision says between two named cells ("place:x,y:x,y;..." in FR3D_PAIRS), for a push across a step.
#[test]
fn the_collision_between_named_cells() {
    let Ok(pairs) = std::env::var("FR3D_PAIRS") else { return };
    let data = crate::game_data("world.json");
    let world = world_zone::places(world_zone::setting(std::env::var_os(world_zone::SETTING)).as_deref(), &data, &|_, _| true).unwrap();
    let cell = |text: &str| {
        let (x, y) = text.split_once(',').unwrap();
        crate::Cell(x.parse().unwrap(), y.parse().unwrap())
    };
    for pair in pairs.split(';') {
        let mut parts = pair.split(':');
        let (place, a, b) = (parts.next().unwrap(), cell(parts.next().unwrap()), cell(parts.next().unwrap()));
        let map = world.map(place);
        eprintln!("MAP {place}: {}x{}, joined {:?}; {a:?} is {:?}, {b:?} is {:?}", map.width(), map.height(), map.joined, world.destination(place, a), world.destination(place, b));
        for (from, to) in [(a, b), (b, a)] {
            let d = crate::Cell(to.0 - from.0, to.1 - from.1);
            eprintln!("PAIR {place} {from:?}->{to:?}: elevation {}->{}, walkable {}->{}, {:?}", map.elevation(from), map.elevation(to), map.terrain_walkable(from), map.terrain_walkable(to), crate::collision(&world, place, from, map.elevation(from), d));
        }
    }
}
