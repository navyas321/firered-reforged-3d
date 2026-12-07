//! The player's own effects at a warp (0.18.2 warp-arrival-effects) through the field's own path: a script's `warpteleport` spins him up
//! out of sight before the warp and down in the new map after it, `warpspinenter` warps at once and spins him down, `warphole` drops
//! him out of the ceiling and shakes the screen as he lands. One test for each (field_fadetransition.c, field_effect.c, warp_fx.rs).
use super::*;
use super::tower_tests::{frame, idle, rig, start};
use firered_native_prototype::Cell;

/// Puts a script of one command (and its operands) in the game's script data under `label`.
fn script(app: &mut App, label: &str, command: &str, operands: &[u8]) {
    let mut field = app.world_mut().resource_mut::<Field>();
    let d = &mut field.data;
    let op = |d: &firered_native_prototype::field::Data, n: &str| d.handlers.iter().position(|h| h.strip_prefix("ScrCmd_") == Some(n)).unwrap_or_else(|| panic!("no {n}")) as u8;
    let (cmd, end) = (op(d, command), op(d, "end"));
    let at = d.bytes.len() as u32;
    d.bytes.push(cmd);
    d.bytes.extend_from_slice(operands);
    d.bytes.push(end);
    d.labels.insert(label.into(), at);
}

/// FireRed's (group, number) of a map of this game.
fn number_of(app: &App, id: &str) -> [u8; 2] {
    app.world().resource::<Field>().actor_data.maps.get(id).unwrap_or_else(|| panic!("no map {id}")).number
}

/// What one frame showed.
#[derive(Clone, Debug)]
struct Seen {
    map: String,
    rise_px: f32,
    hidden: bool,
    shake: f32,
    facing: Cell,
    at: Cell,
}

/// Runs the script and returns every frame until the game is idle again.
fn watch(app: &mut App, label: &str) -> Vec<Seen> {
    start(app, label);
    let mut seen = Vec::new();
    for n in 0..3000u32 {
        frame(app, false);
        let field = app.world().resource::<Field>();
        let game = &app.world().resource::<Simulation>().game;
        seen.push(Seen { map: game.map.clone(), rise_px: field.warp_rise() * 16., hidden: field.warp_hidden(), shake: field.lift_shake() * 16., facing: game.facing, at: game.position });
        if n > 4 && idle(app) {
            return seen;
        }
    }
    panic!("the warp never ended: {:?}", seen.last());
}

fn operands(map: [u8; 2], x: u16, y: u16) -> Vec<u8> {
    [&[map[0], map[1], 0xFF][..], &x.to_le_bytes(), &y.to_le_bytes()].concat()
}

const FROM: &str = "rocket_hideout_elevator";
const TO: &str = "rocket_hideout_b1f";

/// warpteleport (Task_TeleportWarp, FieldCB_TeleportWarpIn): he turns and rises faster every frame in the old map until he is out of
/// sight, the warp follows, and in the new map he comes down turning and stands facing the way he faced when he went up.
#[test]
fn warpteleport_spins_him_up_out_of_the_old_map_and_down_into_the_new_one() {
    let (mut app, _dir) = rig(FROM, Cell(2, 4), false, &[]);
    app.world_mut().resource_mut::<Simulation>().game.facing = Cell(-1, 0);
    let to = number_of(&app, TO);
    script(&mut app, "TestWarpTeleport", "warpteleport", &operands(to, 12, 18));
    let seen = watch(&mut app, "TestWarpTeleport");
    let first_new = seen.iter().position(|s| s.map == TO).expect("the warp took him to the new map");
    let out = &seen[..first_new];
    assert!(out.len() >= 34, "the spin out takes its frames before the warp: {}", out.len());
    assert!(out.iter().map(|s| s.rise_px).fold(0., f32::max) >= 111., "he rose out of sight in the old map");
    assert!(out.windows(2).all(|w| w[1].rise_px >= w[0].rise_px), "and never came down on the way up");
    let turned: std::collections::HashSet<(i32, i32)> = out.iter().map(|s| (s.facing.0, s.facing.1)).collect();
    assert_eq!(turned.len(), 4, "he faced all four ways: {turned:?}");
    // The new map: in at the top of the screen, down to the ground.
    let incoming = &seen[first_new..];
    assert!(incoming[0].rise_px > 90., "he comes in from above: {}", incoming[0].rise_px);
    assert!(incoming.iter().any(|s| s.rise_px == 0.) && incoming.last().unwrap().rise_px == 0., "he lands");
    assert_eq!(incoming.last().unwrap().facing, Cell(-1, 0), "facing the way he went up");
    assert_eq!(incoming.last().unwrap().at, Cell(12, 18), "on the tile the warp named");
}

/// warpspinenter (Task_Teleport2Warp, FieldCB_TeleportWarpIn): the old map does not see him spin; in the new map he comes down turning
/// and stands facing the way he faced (SavePlayerFacingDirectionForTeleport).
#[test]
fn warpspinenter_warps_at_once_and_spins_him_down_in_the_new_map() {
    let (mut app, _dir) = rig(FROM, Cell(2, 4), false, &[]);
    app.world_mut().resource_mut::<Simulation>().game.facing = Cell(0, -1);
    let to = number_of(&app, TO);
    script(&mut app, "TestWarpSpin", "warpspinenter", &operands(to, 12, 18));
    let seen = watch(&mut app, "TestWarpSpin");
    let first_new = seen.iter().position(|s| s.map == TO).expect("the warp took him to the new map");
    assert!(seen[..first_new].iter().all(|s| s.rise_px == 0.), "no spin out of the old map");
    let incoming = &seen[first_new..];
    assert!(incoming[0].rise_px > 90., "he comes in from above: {}", incoming[0].rise_px);
    assert!(incoming.windows(2).all(|w| w[1].rise_px <= w[0].rise_px), "and only goes down");
    assert!(incoming.iter().map(|s| (s.facing.0, s.facing.1)).collect::<std::collections::HashSet<_>>().len() >= 3, "turning as he comes");
    assert_eq!(incoming.last().unwrap().facing, Cell(0, -1));
    assert_eq!(incoming.last().unwrap().rise_px, 0.);
}

/// warphole (FieldCB_FallWarpExit, FallWarpEffect_1..7): in the map below he is out of sight, then drops from the top of the screen faster
/// and faster (1, 2, 4, 8 pixels a frame), and the screen shakes as he lands; he stands on the tile he fell from.
#[test]
fn warphole_drops_him_out_of_the_ceiling_and_shakes_the_screen_as_he_lands() {
    let (mut app, _dir) = rig(FROM, Cell(2, 4), false, &[]);
    let to = number_of(&app, TO);
    script(&mut app, "TestWarpHole", "warphole", &to);
    let seen = watch(&mut app, "TestWarpHole");
    let first_new = seen.iter().position(|s| s.map == TO).expect("the fall took him to the map below");
    assert!(seen[..first_new].iter().all(|s| s.rise_px == 0. && !s.hidden), "nothing is done to him before the fall");
    let below = &seen[first_new..];
    assert!(below.iter().any(|s| s.hidden), "he is out of sight first");
    let drop: Vec<f32> = below.iter().filter(|s| !s.hidden && s.rise_px > 0.).map(|s| s.rise_px).collect();
    assert!(drop.len() > 10 && drop.windows(2).all(|w| w[1] < w[0]), "then he drops: {drop:?}");
    let steps: Vec<f32> = drop.windows(2).map(|w| w[0] - w[1]).collect();
    assert!(steps.iter().cloned().fold(0., f32::max) >= 8. && steps[0] <= 2., "faster and faster: {steps:?}");
    let shakes: Vec<f32> = below.iter().map(|s| s.shake).filter(|s| *s != 0.).collect();
    assert!(shakes.len() >= 8 && shakes[0].abs() >= 4., "the screen shakes as he lands: {shakes:?}");
    assert_eq!(below.last().unwrap().at, Cell(2, 4), "on the tile he fell from");
    assert_eq!(below.last().unwrap().shake, 0.);
}
