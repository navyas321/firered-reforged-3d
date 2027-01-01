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

/// The switch let into the road where the truck stood: its plate, then its cap, each (middle, size, colour), in metres about the object's
/// cell (design/mew-truck-reveal-design-1231.md): flat, so the truck's body passes over it and its tyre rolls off it; red until pressed,
/// then green and all but level with the plate.
pub fn switch(pressed: bool) -> [([f32; 3], [f32; 3], [f32; 3]); 2] {
    let part = |across: f32, top: f32, colour| ([0., top / 2., 0.], [across, top, across], colour);
    // (pressed, a little over the plate still: in its plane dark streaks cut the green disc, BUG-5e1a7c71)
    let (top, colour) = if pressed { (0.009, [0.25, 0.80, 0.30]) } else { (0.012, [0.85, 0.15, 0.12]) };
    [part(0.56, 0.006, [0.30, 0.31, 0.33]), part(0.24, top, colour)]
}

/// How far (cells) the truck rolls with RED's hands still on it: the whole strain; there it gives, and it leaves them (BUG-5e1a7c71).
pub const HANDS: f32 = 0.25;
/// The share of the push's time the strain takes.
const GIVES: f32 = 0.4;

/// One wheel of a model: its triangles, the middle of its axle and its radius.
pub type Wheel = (Vec<u32>, [f32; 3], f32);

/// A truck's mesh parted (x along it, y up): the body's triangles, and the wheels: the pieces joined to nothing else that reach the
/// ground and are as tall as they are long. Corners written apart at one place join.
pub fn wheels(positions: &[[f32; 3]], indices: &[u32]) -> (Vec<u32>, Vec<Wheel>) {
    fn root(up: &mut [usize], mut i: usize) -> usize {
        while up[i] != i {
            up[i] = up[up[i]];
            i = up[i];
        }
        i
    }
    let mut places = std::collections::HashMap::new();
    let mut up = Vec::new();
    let corner: Vec<usize> = positions.iter().map(|p| {
        let next = places.len();
        let id = *places.entry(p.map(|v| (v * 1000.).round() as i64)).or_insert(next);
        if id == next {
            up.push(next);
        }
        id
    }).collect();
    for t in indices.chunks_exact(3) {
        for other in [t[1], t[2]] {
            let (a, b) = (root(&mut up, corner[t[0] as usize]), root(&mut up, corner[other as usize]));
            up[a] = b;
        }
    }
    // The pieces in the order the mesh lists them, each with its box.
    let mut pieces: Vec<(usize, Vec<u32>, [f32; 3], [f32; 3])> = Vec::new();
    for t in indices.chunks_exact(3) {
        let of = root(&mut up, corner[t[0] as usize]);
        let at = pieces.iter().position(|p| p.0 == of).unwrap_or_else(|| {
            pieces.push((of, Vec::new(), [f32::MAX; 3], [f32::MIN; 3]));
            pieces.len() - 1
        });
        let piece = &mut pieces[at];
        for &i in t {
            piece.1.push(i);
            for axis in 0..3 {
                piece.2[axis] = piece.2[axis].min(positions[i as usize][axis]);
                piece.3[axis] = piece.3[axis].max(positions[i as usize][axis]);
            }
        }
    }
    let ground = pieces.iter().map(|p| p.2[1]).fold(f32::MAX, f32::min);
    let (mut body, mut found) = (Vec::new(), Vec::new());
    for (_, triangles, lo, hi) in pieces {
        let (long, tall) = (hi[0] - lo[0], hi[1] - lo[1]);
        if lo[1] < ground + 0.05 && tall > 0. && (long - tall).abs() < 0.1 * tall {
            found.push((triangles, [(lo[0] + hi[0]) / 2., (lo[1] + hi[1]) / 2., (lo[2] + hi[2]) / 2.], tall / 2.));
        } else {
            body.extend(triangles);
        }
    }
    (body, found)
}

/// The turn (radians) of a wheel of `radius` for `way` rolled, both in one measure.
pub fn wheel_turn(way: f32, radius: f32) -> f32 {
    way / radius
}

/// The truck that was pushed and stands still is taken off the map and MOVED_FLAG is set; true when that happened now.
pub fn settle(actors: &mut Actors, state: &mut State) -> bool {
    let done = actors.take_pushed(TRUCK_SCRIPT);
    if done {
        state.events.flag_set(MOVED_FLAG);
    }
    done
}

/// The truck strains, gives and rolls out: the share of its way at the share `t` of the push's time. It barely moves till it gives at
/// `GIVES`, is never faster after than at that moment, and slows evenly to rest.
pub fn roll(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    if t <= GIVES {
        return HANDS * (t / GIVES).powi(4);
    }
    let s = t - GIVES;
    HANDS + 2.5 * s - 2.5 * s * s / 1.2
}

/// The share of its way the truck has rolled, eased as it is drawn; None while it stands.
pub fn rolling(actors: &Actors) -> Option<f32> {
    actors.actors.iter().find(|a| a.present && a.object.script == TRUCK_SCRIPT)?.own_step().map(|(_, _, share)| roll(share))
}

/// What of the dock is drawn now (truck_draw.rs): the truck, the switch and the gate, each where it is this frame: its id, kind, place and facing.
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

    /// BUG-5e1a7c71 (owner 12-31: "the moving truck and statue appearing still looks janky"): the switch is drawn under the truck from
    /// the start and is uncovered as it rolls, never gone for a frame; it answers only once the truck has come to rest; RED walks into
    /// the push for as long as the truck is in his hands; the truck strains, gives and comes to rest.
    #[test]
    fn the_switch_is_drawn_from_the_first_picture_and_never_hidden() {
        let (data, scripts, core) = (Data::source(), Scripts::source(), Core::source());
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let mut state = State::new(&core, 5, 6);
        state.rules = Some(Rules::modern());
        state.events.flag_set(NATIONAL_DEX);
        let mut actors = Actors::default();
        actors.load(&data, DOCK, &state, &[]).unwrap();
        actors.sync(&mut world, &state);
        let of = |actors: &Actors, kind: &str| drawn(actors).into_iter().find(|d| d.1 == kind).map(|d| (d.0, d.2));
        let (statue, at) = of(&actors, "MEW_SWITCH").expect("the switch lies under the truck before the push");
        assert_eq!(at, [55.0, 3.0]);
        let mut game = Game::new(&world, DOCK);
        (game.position, game.facing, game.strength) = (Cell(54, 3), EAST, true);
        game.tick(&world, Input { direction: Some(EAST), run: false, interact: false });
        let (from, way) = game.pending_push.take().expect("the push begins");
        assert!(actors.push_boulder(from, way));
        let answers = |actors: &Actors| actors.actors.iter().any(|a| a.present && a.object.script == "OwnScene_MewSwitch");
        let (mut xs, mut settled) = (vec![of(&actors, "MEW_TRUCK").unwrap().1[0]], false);
        // (nothing says whether it shows: it is drawn wherever the object is)
        assert!(!include_str!("truck_draw.rs").contains("Visibility::Hidden"));
        for _ in 0..crate::strength::TRUCK_PUSH_FRAMES + 2 {
            game.tick(&world, Input::default());
            actors.tick(&scripts, &mut game, &Around { world: &world, frozen: false, selected: 0 }).unwrap();
            if settle(&mut actors, &mut state) {
                settled = true;
                actors.spawn_cleared(&state);
            }
            assert_eq!(of(&actors, "MEW_SWITCH"), Some((statue, [55.0, 3.0])), "the switch is never gone from its cell");
            assert_eq!(answers(&actors), settled, "it answers only once the truck rests");
            let x = of(&actors, "MEW_TRUCK").unwrap().1[0];
            if x > *xs.last().unwrap() && x - 55.0 < HANDS - 0.02 {
                assert!(crate::strength::push_pace(&game).is_some(), "RED pushes while the truck is in his hands, at {x}");
            }
            if x - 55.0 > HANDS + 0.02 {
                assert!(crate::strength::push_pace(&game).is_none(), "his push ends when the truck has left his hands, at {x}");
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
        for (cell, shut) in [(at, false), (north, false), (Cell(20, 11), false), (Cell(19, 10), false), (Cell(19, 9), false), (east, true)] {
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
        // It is drawn two rows wide, the second north of its object's: the middle of its back is the seam between the two.
        assert_eq!(push(Cell(19, 9), EAST), Some((at, EAST)), "the other half of its back takes the push too");
    }
}

#[cfg(test)]
mod wheel_tests {
    use super::{wheel_turn, wheels};

    /// BUG-5e1a7c71, the owner: "the truck slides away": its wheels stood still while it rolled.
    #[test]
    fn a_wheel_turns_by_the_way_rolled_over_its_radius() {
        assert!((wheel_turn(1.0, 0.25) - 4.0).abs() < 1e-6 && (wheel_turn(0.5, 0.25) - 2.0).abs() < 1e-6 && wheel_turn(0., 0.25) == 0.);
    }

    /// The harbour's truck is one mesh: its wheels are the pieces joined to nothing else that stand on the ground, as tall as long.
    #[test]
    fn the_wheels_are_parted_from_the_body_by_their_axles() {
        // A square of `side` standing in x and y, two triangles whose corners are written apart (as a model's seams are).
        let square = |x: f32, y: f32, z: f32, w: f32, h: f32| [[x, y, z], [x + w, y, z], [x + w, y + h, z], [x, y, z], [x + w, y + h, z], [x, y + h, z]];
        // Two wheels, a body over the ground, a mud flap on the ground taller than long.
        let positions: Vec<[f32; 3]> = [square(1.0, 0.0, 0.0, 0.6, 0.6), square(3.0, 0.0, 0.0, 0.6, 0.6), square(0.5, 0.7, 0.0, 4.0, 1.0), square(5.0, 0.0, 0.0, 0.1, 0.5)].concat();
        let indices: Vec<u32> = (0..positions.len() as u32).collect();
        let (body, got) = wheels(&positions, &indices);
        assert_eq!(body, (12..24).collect::<Vec<u32>>());
        assert_eq!(got.len(), 2);
        for (wheel, x, from) in [(&got[0], 1.3, 0), (&got[1], 3.3, 6)] {
            assert_eq!(wheel.0, (from..from + 6).collect::<Vec<u32>>());
            assert!((wheel.1[0] - x).abs() < 1e-6 && (wheel.1[1] - 0.3).abs() < 1e-6 && (wheel.2 - 0.3).abs() < 1e-6, "{wheel:?}");
        }
    }
}

#[cfg(test)]
mod switch_tests {
    use super::*;

    fn top((middle, size, _): ([f32; 3], [f32; 3], [f32; 3])) -> f32 {
        middle[1] + size[1] / 2.
    }

    /// BUG-5e1a7c71: the statue came through the truck's closed back door. The harbour truck's back bumper hangs 0.17 m off the road
    /// (measured on its own triangles, design section 2): what lies under it stays far lower.
    #[test]
    fn nothing_of_the_switch_is_higher_than_the_room_under_the_bumper() {
        const BUMPER: f32 = 0.17;
        for part in switch(false).into_iter().chain(switch(true)) {
            assert!(top(part) <= 0.05 && top(part) < BUMPER - 0.1 && part.0[1] - part.1[1] / 2. >= 0., "{part:?}");
        }
    }

    #[test]
    fn the_switch_goes_in_when_pressed() {
        let ([plate, out], [_, sunk]) = (switch(false), switch(true));
        assert!((top(plate) - 0.006).abs() < 1e-6 && (top(out) - 0.012).abs() < 1e-6 && (top(sunk) - 0.009).abs() < 1e-6);
        assert!(top(sunk) > top(plate) + 0.002, "over the plate: in its plane dark streaks cut the green disc");
        assert_eq!((out.2, sunk.2), ([0.85, 0.15, 0.12], [0.25, 0.80, 0.30]));
        assert_eq!((plate.1[0], out.1[0]), (0.56, 0.24));
        for cap in [out, sunk] {
            assert_eq!((cap.0[0], cap.0[2]), (plate.0[0], plate.0[2]), "on the plate's middle");
        }
    }

    #[test]
    fn the_truck_strains_gives_and_rolls_out() {
        assert!(roll(0.2) < 0.02 && (roll(0.4) - HANDS).abs() < 1e-6 && (roll(1.) - 1.).abs() < 1e-6);
        let step = |f: u32| roll(f as f32 / 90.) - roll((f - 1) as f32 / 90.);
        assert!((2..=36).all(|f| step(f) > step(f - 1)), "faster to the give");
        // (it leaves the give at the speed it reached it with, 2.5 ways a time; frame 36's step is the mean of the frame before it)
        assert!((38..=90).all(|f| step(f) < step(f - 1) && step(f) <= 2.5 / 90. + 1e-6), "slower from it");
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
