//! D-570(1), the Mew truck (an Easter egg, Modern and Custom only, after the National POKeDEX), kept vague on purpose (the owner: "too much
//! lore. Keep it more vague"). A plaque on the Vermilion pier hints at it; once the S.S. ANNE has left, the pier sailor (who turns everyone
//! back, VermilionCity_EventScript_CheckSeagallopPresentTrigger: "The ship set sail.") lets the player onto the empty dock instead; the truck
//! of FireRed's own dock (its blocked 3x3 at 55..57, 1..3, the only truck there is) stands there, and STRENGTH moves it one tile east (SE_M_STRENGTH, the same push every boulder takes); where it stood
//! there is a small statue whose line is FireRed's own from the Mansion ("A secret switch! Press it?"); YES gives the click and sets the one
//! flag the Mansion's MEW waits for (own-scenes.json: LEGEND_MEW), nothing else is said.
//!
//! Here: the pieces the data cannot say. The truck is a thing the player pushes like a boulder (`is_pushable_script`); once it has come to
//! rest `settle` takes it off the map and sets MOVED_FLAG, which stands the moved truck and the statue in their places (own-scenes.json rows
//! tied to the flag, so they are the same after the player has left and come back); `dock_open` is the sailor's answer.
use crate::{actors::Actors, core::State, Cell};

/// The empty dock of the S.S. ANNE (FireRed's SSAnne_Exterior), where the truck stands.
pub const DOCK: &str = "ssanne_exterior";
/// The script of the truck before it is pushed: the one own script a push moves, as FireRed's StrengthBoulder is the one every boulder has.
pub const TRUCK_SCRIPT: &str = "OwnScene_MewTruck";
/// FLAG_GAME_MEW_TRUCK_MOVED (game-flags.json): the truck was pushed out of its place.
pub const MOVED_FLAG: u16 = 0x0E7;
/// FLAG_SYS_NATIONAL_DEX (flags.h SYS_FLAGS + 0x40).
const NATIONAL_DEX: u16 = 0x840;

/// What STRENGTH pushes: FireRed's boulders (EventScript_StrengthBoulder) and the dock's truck.
pub fn is_pushable_script(script: &str) -> bool {
    script == "EventScript_StrengthBoulder" || script == TRUCK_SCRIPT
}

/// FireRed's own truck of the dock: the blocked 3x3 of metatiles at 55..57, 1..3 of `ssanne_exterior`. The one truck there is stands on it.
pub fn on_truck_ground(map: &str, cell: Cell) -> bool {
    map == DOCK && (55..=57).contains(&cell.0) && (1..=3).contains(&cell.1)
}

/// Whether the pier sailor lets the player onto the empty dock: only under the rules that have the later games' legends (Modern and
/// Custom) and after the National POKeDEX.
pub fn dock_open(state: &State) -> bool {
    state.rules().extra_legends() && state.events.flag_get(NATIONAL_DEX)
}

/// The length of the truck over the dock, in cells: the three cells FireRed's truck covers.
const LONG: f32 = 2.9;

/// How the harbour's own truck (its box `lo` to `hi` in its zone's cells, cab to the west) stands for the object at `at` facing `facing`:
/// the turn about the upright axis, the size, and where the box's own origin goes. It covers the object's cell and the two ahead of it,
/// and lies half a cell to the object's left, as the truck drawn without a made world does.
pub fn stand(lo: [f32; 3], hi: [f32; 3], at: [f32; 2], facing: (i32, i32)) -> (f32, f32, [f32; 3]) {
    let yaw = (facing.0 as f32).atan2(facing.1 as f32);
    let size = LONG / (hi[0] - lo[0]);
    // The object's frame (+z ahead, +x to its left) in the map's.
    let turned = |x: f32, z: f32| [x * yaw.cos() + z * yaw.sin(), z * yaw.cos() - x * yaw.sin()];
    let middle = turned(0.5, 1.0);
    let middle = [at[0] + middle[0], at[1] + middle[1]];
    // A quarter turn puts the cab (west) ahead.
    let turn = yaw + std::f32::consts::FRAC_PI_2;
    let own = [(lo[0] + hi[0]) / 2. * size, (lo[2] + hi[2]) / 2. * size];
    let own = [own[0] * turn.cos() + own[1] * turn.sin(), own[1] * turn.cos() - own[0] * turn.sin()];
    (turn, size, [middle[0] - own[0], -lo[1] * size, middle[1] - own[1]])
}

/// How tall the statue under the truck stands.
pub const STATUE_HIGH: f32 = 1.0;
/// The Mansion statue's plinth, in the piece's own measure: its front face (+z) and the height the switch sits at.
pub const PLINTH_FRONT: f32 = 0.243;
const SWITCH_UP: f32 = 0.62;

/// The switch on the plinth's front, in the statue piece's own measure: its middle, size and colour. It lies on the face, never off it:
/// red and standing out until it is pressed, green and nearly flush after.
pub fn switch(pressed: bool) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let deep = if pressed { 0.02 } else { 0.10 };
    let colour = if pressed { [0.25, 0.80, 0.30] } else { [0.85, 0.15, 0.12] };
    ([0., SWITCH_UP, PLINTH_FRONT + deep / 2.], [0.20, 0.20, deep], colour)
}

/// The turn of the statue for its object facing `facing` (the way the truck faces): its front, and the switch, look back the other way,
/// at the player who pushed the truck off it.
pub fn statue_turn(facing: (i32, i32)) -> f32 {
    (-facing.0 as f32).atan2(-facing.1 as f32)
}

/// How far (cells) the truck rolls with RED's hands still on it: he goes this far after it and no further, so that no arm of his reaches
/// the statue (BUG-5e1a7c71).
pub const HANDS: f32 = 0.15;
/// How far the truck has rolled when the statue is first drawn: it has started to roll. The statue is then wholly inside the truck's
/// body, which uncovers it bit by bit; before the push it is hidden, so nothing of it shows between the wheels.
pub const STATUE_SHOWS: f32 = 0.001;

/// Whether the statue is seen: not while the truck has yet to roll off its near face.
pub fn statue_shows(actors: &Actors) -> bool {
    let Some(truck) = actors.actors.iter().find(|a| a.present && a.object.script == TRUCK_SCRIPT) else { return true };
    let at = truck.object.at;
    drawn(actors).iter().find(|d| d.0 == truck.object.local_id).is_none_or(|d| (d.2[0] - at.0 as f32).abs() + (d.2[1] - at.1 as f32).abs() >= STATUE_SHOWS)
}

/// The truck that was pushed and stands still is taken off the map and MOVED_FLAG is set; true when that happened now.
pub fn settle(actors: &mut Actors, state: &mut State) -> bool {
    let done = actors.take_pushed(TRUCK_SCRIPT);
    if done {
        state.events.flag_set(MOVED_FLAG);
    }
    done
}

/// The truck starts slowly, rolls and comes to rest: the share of its way at the share `t` of the push's time.
pub fn roll(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// The share of its way the truck has rolled, eased as it is drawn; None while it stands.
pub fn rolling(actors: &Actors) -> Option<f32> {
    actors.actors.iter().find(|a| a.present && a.object.script == TRUCK_SCRIPT)?.own_step().map(|(_, _, share)| roll(share))
}

/// What of the dock is drawn now (truck_draw.rs): the truck, the statue and the gate, each where it is this frame: its id, kind, place and facing.
pub fn drawn(actors: &Actors) -> Vec<(u16, &'static str, [f32; 2], Cell)> {
    let table = crate::people_models::table();
    let kind = |g: &str| ["MEW_TRUCK", "MEW_SWITCH", "MEW_GATE"].into_iter().find(|k| *k == table.kind(g));
    let mut out: Vec<(u16, &'static str, [f32; 2], Cell)> = actors.actors.iter().filter(|a| a.present && a.visible)
        .filter_map(|a| Some((a.object.local_id, kind(&a.object.graphics)?, actors.displayed(a.object.local_id)?.0, a.facing))).collect();
    let Some(truck) = actors.actors.iter().find(|a| a.present && a.object.script == TRUCK_SCRIPT) else { return out };
    // A rolling truck starts slowly and comes to rest, on the way its step goes.
    if let Some((from, to, share)) = truck.own_step() {
        if let Some(d) = out.iter_mut().find(|d| d.0 == truck.object.local_id) {
            let t = roll(share);
            d.2 = [from.0 as f32 + (to.0 - from.0) as f32 * t, from.1 as f32 + (to.1 - from.1) as f32 * t];
        }
    }
    // The statue stands under the truck from the start, on the cell it will have once the truck has come to rest (its object is not there
    // yet, so A finds nothing): the truck rolls off it (BUG-5e1a7c71).
    if !out.iter().any(|d| d.1 == "MEW_SWITCH") {
        if let Some(a) = actors.actors.iter().find(|a| kind(&a.object.graphics) == Some("MEW_SWITCH")) {
            out.push((a.object.local_id, "MEW_SWITCH", [a.object.at.0 as f32, a.object.at.1 as f32], a.facing));
        }
    }
    out
}

/// The gate across the departed ship's gangway, in the made world (BUG-5e1a7bdd): three spans of the dock's own rail, four of its posts and
/// the ropes between, cut from Let's Go's harbour model by the parts' names. Model cells; the rail runs along z there. Turned across the
/// gangway it reaches from one side rope to the other: the made dock is three cells wide, its ropes 3.5 apart.
pub const GATE_PARTS: [&str; 2] = ["aad847983870ce196a", "ee9958ebb2d91171f2"];
const GATE_FROM: [f32; 2] = [42.55, 11.55];
const GATE_TO: [f32; 2] = [42.95, 15.7];
pub const GATE_MIDDLE: [f32; 2] = [42.75, 13.625];
/// The three spans (posts at 11.75 to 15.5) drawn in the 3.5 between the dock's side ropes.
pub const GATE_SQUEEZE: f32 = 3.5 / 3.75;

/// The triangles of a harbour mesh that are the gate's span: all three corners inside it, the mesh's node standing at `shift`.
pub fn gate_span(positions: &[[f32; 3]], indices: &[u32], shift: [f32; 3]) -> Vec<u32> {
    let inside = |i: &u32| {
        positions.get(*i as usize).is_some_and(|p| {
            let (x, z) = (p[0] + shift[0], p[2] + shift[2]);
            (GATE_FROM[0]..=GATE_TO[0]).contains(&x) && (GATE_FROM[1]..=GATE_TO[1]).contains(&z)
        })
    };
    indices.chunks_exact(3).filter(|t| t.iter().all(inside)).flatten().copied().collect()
}

#[cfg(test)]
mod tests {
    /// The gate is three spans of the rail, whole: nothing of the next span, nothing of the rail on the other side; drawn across, it
    /// reaches from side rope to side rope.
    #[test]
    fn the_gate_reaches_from_one_side_rope_to_the_other() {
        // (the first and last posts, a rope between, the next post on, and the rail on the dock's other side)
        let spots: [[f32; 2]; 5] = [[42.75, 11.75], [42.75, 15.5], [42.75, 14.8], [42.75, 16.75], [46.25, 11.75]];
        assert!(((15.5 - 11.75) * super::GATE_SQUEEZE - (46.25 - 42.75)).abs() < 1e-5);
        let positions: Vec<[f32; 3]> = spots.iter().flat_map(|s| [[s[0] - 0.05, 0.0, s[1]], [s[0] + 0.05, 0.0, s[1]], [s[0], 0.6, s[1]]]).map(|p| [p[0] - 1.0, p[1], p[2]]).collect();
        let indices: Vec<u32> = (0..positions.len() as u32).collect();
        assert_eq!(super::gate_span(&positions, &indices, [1.0, 0.0, 0.0]), (0..9).collect::<Vec<u32>>(), "the node's own place is added");
    }

    use super::*;
    use crate::actors::{Around, Data};
    use crate::core::{Data as Core, Rules};
    use crate::field::{Data as Scripts, Host, Step, Vm};
    use crate::{Cell, Game, Input, World, EAST, NORTH};

    /// Runs an own script to its end with every question answered YES; the sounds it plays, by song number.
    fn run(core: &Core, field: &Scripts, state: &mut State, label: &str) -> Vec<u16> {
        let mut vm = Vm::start(field, label).unwrap();
        let mut sounds = vec![];
        for _ in 0..4096 {
            match vm.run(field, core, state, 64).unwrap() {
                Step::End => return sounds,
                Step::Host(Host::Sound(n, false)) => sounds.push(n),
                Step::Host(Host::Choice(_)) => state.events.var_set(0x800D, 1).map(drop).unwrap(),
                _ => {}
            }
        }
        panic!("{label} did not end");
    }

    /// The whole chain from the player's own key, on the empty dock: RED walks south into the truck with STRENGTH on and it moves the one
    /// tile; when it stands still the statue is there and the moved truck stands where it came to rest; the statue asks FireRed's own
    /// question and YES clicks and sets the switch, which is what the Mansion's MEW is tied to. Without the National POKeDEX, or under
    /// FireRed original, nothing of it is there and the sailor does not let anyone in.
    #[test]
    fn the_truck_is_pushed_the_switch_pressed_and_only_then_mew_waits() {
        let (data, scripts, core) = (Data::source(), Scripts::source(), Core::source());
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let state_with = |rules: Rules, national: bool| {
            let mut state = State::new(&core, 5, 6);
            state.rules = Some(rules);
            if national {
                state.events.flag_set(NATIONAL_DEX);
            }
            state
        };
        let mut state = state_with(Rules::modern(), true);
        assert!(dock_open(&state) && !dock_open(&state_with(Rules::modern(), false)) && !dock_open(&state_with(Rules::firered(), true)));
        let mut actors = Actors::default();
        actors.load(&data, DOCK, &state, &[]).unwrap();
        actors.sync(&mut world, &state);
        let at_rest = |actors: &Actors, script: &str| actors.actors.iter().find(|a| a.present && a.object.script == script).map(|a| a.at);
        assert_eq!(at_rest(&actors, TRUCK_SCRIPT), Some(Cell(55, 3)), "the one truck stands on FireRed's own truck cells");
        assert_eq!(at_rest(&actors, "OwnScene_MewGate"), Some(Cell(32, 13)), "the departed ship's gangway is shut");
        assert_eq!(at_rest(&actors, "OwnScene_MewSwitch"), None, "nothing lies under it yet");
        // Not there at all without the National POKeDEX or under FireRed original.
        for (rules, national) in [(Rules::modern(), false), (Rules::firered(), true)] {
            let mut other = Actors::default();
            other.load(&data, DOCK, &state_with(rules, national), &[]).unwrap();
            assert!(other.actors.iter().all(|a| !a.present || !a.object.script.starts_with("OwnScene_Mew")), "no truck");
        }
        // RED, one cell west of it, walks east: STRENGTH moves it, the player walking in place.
        let mut game = Game::new(&world, DOCK);
        game.position = Cell(54, 3);
        game.facing = EAST;
        game.strength = false;
        game.tick(&world, Input { direction: Some(EAST), run: false, interact: false });
        assert!(game.pending_push.is_none(), "without STRENGTH it stays");
        // From the south it does not go north, off its own cells' way.
        game.strength = true;
        game.position = Cell(55, 4);
        game.facing = NORTH;
        game.tick(&world, Input { direction: Some(NORTH), run: false, interact: false });
        assert!(game.pending_push.is_none(), "only one way: east");
        game.position = Cell(54, 3);
        game.facing = EAST;
        game.tick(&world, Input { direction: Some(EAST), run: false, interact: false });
        let (from, way) = game.pending_push.take().expect("the push begins");
        assert_eq!((from, way), (Cell(55, 3), EAST));
        assert!(actors.push_boulder(from, way));
        let mut settled = 0;
        for _ in 0..crate::strength::TRUCK_PUSH_FRAMES + 2 {
            game.tick(&world, Input::default());
            actors.tick(&scripts, &mut game, &Around { world: &world, frozen: false, selected: 0 }).unwrap();
            if settle(&mut actors, &mut state) {
                settled += 1;
            }
        }
        assert_eq!(settled, 1, "it is taken off once, when it stands still");
        assert!(state.events.flag_get(MOVED_FLAG), "the truck has been moved");
        assert!(actors.spawn_cleared(&state), "what the flag stands in its place comes");
        assert_eq!(at_rest(&actors, "OwnScene_MewSwitch"), Some(Cell(55, 3)), "the statue lies where the truck stood");
        assert_eq!(at_rest(&actors, "OwnScene_MewTruck_Moved"), Some(Cell(56, 3)), "the truck stands one tile on, and a second push cannot move it");
        assert_eq!(at_rest(&actors, "OwnScene_MewTruck_Moved").is_some() && at_rest(&actors, "OwnScene_MewGate").is_some(), true);
        assert!(actors.actors.iter().any(|a| a.present && a.at == Cell(58, 3)), "the cell its tail now covers is shut");
        assert_eq!(at_rest(&actors, TRUCK_SCRIPT), None);
        // FireRed's own question, and YES: the click and the one flag.
        assert!(!state.events.flag_get(crate::own_scenes::term("FLAG_GAME_MEW_SWITCH").unwrap().0 as u16));
        let sounds = run(&core, &scripts, &mut state, "OwnScene_MewSwitch");
        assert_eq!(sounds, vec![30], "SE_CLICK");
        let switch = crate::own_scenes::term("FLAG_GAME_MEW_SWITCH").unwrap().0 as u16;
        assert!(state.events.flag_get(switch));
        // MEW waits in the Mansion's basement now (and not before), under the rules of the later games' legends.
        let mew = crate::own_scenes::file().people.iter().find(|p| p.id == "LEGEND_MEW").unwrap();
        let waits = |state: &State| crate::own_scenes::conditions(mew).unwrap().iter().all(|c| c.holds(state));
        assert!(waits(&state));
        let mut before = state_with(Rules::modern(), true);
        before.events.flag_set(MOVED_FLAG);
        assert!(!waits(&before), "the truck alone is not enough");
        // The hint at the pier (the plaque, plain text: the runner has no braille window) is there on the same terms and reads through to its end.
        let plaque = crate::own_scenes::file().people.iter().find(|p| p.id == "MEW_PLAQUE").unwrap();
        let there = |state: &State| crate::own_scenes::conditions(plaque).unwrap().iter().all(|c| c.holds(state));
        assert!(there(&state) && !there(&state_with(Rules::modern(), false)) && !there(&state_with(Rules::firered(), true)));
        run(&core, &scripts, &mut state, "OwnScene_Pier_Plaque");
        // Once MEW is beaten or caught (its own flag) it does not wait again.
        state.events.flag_set(crate::own_scenes::term("FLAG_GAME_LEGEND_MEW").unwrap().0 as u16);
        assert!(!waits(&state), "MEW is there once");
    }

    /// BUG-5e1a7c71 (owner 12-31: "the moving truck and statue appearing still looks janky"): the statue is drawn under the truck from
    /// the start and is uncovered as it rolls, never gone for a frame; it answers only once the truck has come to rest; RED walks into
    /// the push for as long as the truck rolls; the truck starts slowly and comes to rest.
    #[test]
    fn the_statue_is_under_the_truck_all_along_and_red_pushes_while_it_rolls() {
        let (data, scripts, core) = (Data::source(), Scripts::source(), Core::source());
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let mut state = State::new(&core, 5, 6);
        state.rules = Some(Rules::modern());
        state.events.flag_set(NATIONAL_DEX);
        let mut actors = Actors::default();
        actors.load(&data, DOCK, &state, &[]).unwrap();
        actors.sync(&mut world, &state);
        let of = |actors: &Actors, kind: &str| drawn(actors).into_iter().find(|d| d.1 == kind).map(|d| (d.0, d.2));
        let (statue, at) = of(&actors, "MEW_SWITCH").expect("the statue stands under the truck before the push");
        assert_eq!(at, [55.0, 3.0]);
        let mut game = Game::new(&world, DOCK);
        (game.position, game.facing, game.strength) = (Cell(54, 3), EAST, true);
        game.tick(&world, Input { direction: Some(EAST), run: false, interact: false });
        let (from, way) = game.pending_push.take().expect("the push begins");
        assert!(actors.push_boulder(from, way));
        let answers = |actors: &Actors| actors.actors.iter().any(|a| a.present && a.object.script == "OwnScene_MewSwitch");
        let (mut xs, mut settled) = (vec![of(&actors, "MEW_TRUCK").unwrap().1[0]], false);
        assert!(!statue_shows(&actors), "hidden ahead of the push");
        let mut shown = false;
        for _ in 0..crate::strength::TRUCK_PUSH_FRAMES + 2 {
            game.tick(&world, Input::default());
            actors.tick(&scripts, &mut game, &Around { world: &world, frozen: false, selected: 0 }).unwrap();
            if settle(&mut actors, &mut state) {
                settled = true;
                actors.spawn_cleared(&state);
            }
            assert_eq!(of(&actors, "MEW_SWITCH"), Some((statue, [55.0, 3.0])), "the statue is never gone from its cell");
            assert_eq!(answers(&actors), settled, "it answers only once the truck rests");
            let x = of(&actors, "MEW_TRUCK").unwrap().1[0];
            if x > *xs.last().unwrap() && x - 55.0 < HANDS - 0.02 {
                assert!(crate::strength::push_pace(&game).is_some(), "RED pushes while the truck is in his hands, at {x}");
            }
            if x - 55.0 > HANDS + 0.02 {
                assert!(crate::strength::push_pace(&game).is_none(), "his push ends when the truck has left his hands, at {x}");
            }
            assert!(!shown || statue_shows(&actors), "once shown it is never undrawn, at {x}");
            shown |= statue_shows(&actors);
            if !settled {
                assert_eq!(statue_shows(&actors), x - 55.0 >= STATUE_SHOWS, "the statue shows only once the truck has rolled off its near face, at {x}");
            }
            xs.push(x);
        }
        assert!(settled && crate::strength::push_pace(&game).is_none(), "he stops with the truck");
        let steps: Vec<f32> = xs.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 0.0001).collect();
        assert!(steps.len() > 20 && steps[0] < steps[steps.len() / 2] * 0.5 && steps[steps.len() - 1] < steps[steps.len() / 2] * 0.5, "slow, rolling, slow: {steps:?}");
    }

    /// On a made harbour the truck stands where the layers put it, on open floor: it still goes one way only, east, and onto its own
    /// ground even where that is shut to walking (the layers shut it, as FireRed's metatiles are).
    #[test]
    fn a_truck_on_a_made_harbour_is_pushed_east_only() {
        let (mut data, core) = (Data::source(), Core::source());
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let (at, east, north) = (Cell(20, 10), Cell(21, 10), Cell(20, 9));
        let truck = data.maps.get_mut(DOCK).unwrap().objects.iter_mut().find(|o| o.script == TRUCK_SCRIPT).unwrap();
        truck.at = at;
        let map = world.maps.iter_mut().find(|m| m.id == DOCK).unwrap();
        let width = map.width();
        for (cell, shut) in [(at, false), (north, false), (Cell(20, 11), false), (Cell(19, 10), false), (east, true)] {
            map.cells[cell.1 as usize * width + cell.0 as usize] = 3 << 12 | if shut { 1 << 10 } else { 0 };
        }
        let mut state = State::new(&core, 5, 6);
        state.rules = Some(Rules::modern());
        state.events.flag_set(NATIONAL_DEX);
        let mut actors = Actors::default();
        actors.load(&data, DOCK, &state, &[]).unwrap();
        actors.sync(&mut world, &state);
        let mut game = Game::new(&world, DOCK);
        game.strength = true;
        let mut push = |from: Cell, facing: Cell| {
            (game.position, game.facing, game.pushing, game.pending_push) = (from, facing, 0, None);
            game.tick(&world, Input { direction: Some(facing), run: false, interact: false });
            game.pending_push
        };
        assert_eq!(push(Cell(20, 11), NORTH), None, "not north, open as the floor is");
        assert_eq!(push(Cell(19, 10), EAST), Some((at, EAST)), "east, onto its own shut ground");
    }
}

#[cfg(test)]
mod statue_tests {
    use super::*;

    /// BUG-5e1a7bbc: the switch floated beside a grey box, on the side away from the player, and pressing it showed nothing.
    #[test]
    fn the_switch_lies_on_the_plinth_s_face_toward_the_player_and_is_seen_to_go_in() {
        // (the plinth's front face as the piece holds it at the switch's height; the piece's box is wider, by the figure's wings)
        assert!((PLINTH_FRONT - 0.243).abs() < 1e-5, "the face the switch lies on is the plinth's own: {PLINTH_FRONT}");
        let ((out, size, red), (sunk, thin, green)) = (switch(false), switch(true));
        for (middle, size) in [(out, size), (sunk, thin)] {
            assert!((middle[2] - size[2] / 2. - PLINTH_FRONT).abs() < 1e-5, "its back on the face: {middle:?} {size:?}");
        }
        assert!(sunk[2] + thin[2] / 2. < out[2] + size[2] / 2. - 0.05 && red != green);
        // The object faces east, as the truck does: the player is west of it, and so is the front (+z turned).
        let turn = statue_turn((1, 0));
        assert!((turn.sin() + 1.).abs() < 1e-5 && turn.cos().abs() < 1e-5, "{turn}");
    }
}

#[cfg(test)]
mod stand_tests {
    use super::stand;

    /// The harbour's truck, taken to the object on the pier facing east: the object's cell and the two east of it, its cab east.
    #[test]
    fn the_harbour_s_truck_covers_the_cells_of_the_object_with_its_cab_ahead() {
        let (lo, hi) = ([66.4, 0.02, 2.66], [70.6, 2.53, 5.10]);
        let (turn, size, origin) = stand(lo, hi, [43.0, 7.0], (1, 0));
        let put = |x: f32, z: f32| [origin[0] + size * (x * turn.cos() + z * turn.sin()), origin[2] + size * (z * turn.cos() - x * turn.sin())];
        let (cab, back) = (put(lo[0], (lo[2] + hi[2]) / 2.), put(hi[0], (lo[2] + hi[2]) / 2.));
        assert!((cab[0] - 45.45).abs() < 1e-3 && (back[0] - 42.55).abs() < 1e-3, "{cab:?} {back:?}");
        assert!((cab[1] - 6.5).abs() < 1e-3 && (back[1] - 6.5).abs() < 1e-3, "{cab:?} {back:?}");
        assert!((origin[1] + size * lo[1]).abs() < 1e-4, "on the ground");
    }
}

#[cfg(test)]
#[path = "mew_truck_push_test.rs"]
mod push_test;
