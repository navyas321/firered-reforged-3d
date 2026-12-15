//! Flight's part of the field (0.18.0; flight.rs says the rules): once a frame, after the game's ticks, this keeps what the rules ask of
//! the player's game, and answers the ride button for a flyer.
//! - The pass (flight::Pass): the technique rules and the story the sky table reads, copied into the game, so the game's own step can
//!   ask them (FL-6, FL-8). The map he stands on is written down as stood on, on the ground (FL-8).
//! - The ride button on a flyer (`press`): X rises where the sky is open to him, and comes down where the landing question says yes
//!   (FL-10); anything else the button asks while he is up is "Come down first."
//! - A flyer gone from under him (fainted, released, deposited) or a sky that no longer exists puts him on the ground where he rose (FL-13).
//! - The line a closed sky turned him round with (FL-9) is said.
//! - The cloud (FL-9): over every connected map whose sky is closed to him, a bank of rounded puffs stands from the ground up past the
//!   flyer's height, visible from far off, while he is in the sky: white at the bottom, the hour's sky at the top, none of it straight.
use super::ride_field::Ask;
use super::*;
use bevy::light::NotShadowCaster;
use firered_native_prototype::flight::{self, Closed, Pass};
use firered_native_prototype::{collision, Collision, NORTH, SOUTH, EAST, WEST};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

pub(super) fn drive(mut s: ResMut<Simulation>, mut session: ResMut<persistence::Session>) {
    let s = &mut *s;
    // The pass, written into the game when something of it changed.
    let pass = Pass::of(&session.data, &session.state, &s.world);
    if s.game.sky_pass != pass {
        s.game.sky_pass = pass;
    }
    // FL-8: the map he stands on is stood on, on the ground.
    if s.game.sky.is_none() && !s.world.map(&s.game.map).indoor && !session.state.stood_on.contains(&s.game.map) {
        session.state.stood_on.insert(s.game.map.clone());
    }
    // FL-13: no flyer under him, or no technique to be up there on: he is on the ground where he rose.
    let flyer = s.game.mount.is_some_and(|m| flight::is_flyer(m.species));
    if s.game.sky.is_some() && !(flyer && s.game.sky_pass.fly && s.game.sky_pass.modern) {
        if let Some((map, cell)) = s.game.sky_fallen() {
            s.land(&map, cell);
        }
    }
    // FL-9: the line a closed sky turned him round with, said once the screen is free for it.
    if s.game.sky_said.is_some() && s.game.dialogue.is_none() && !s.game.script_locked && s.game.pending_script.is_none() {
        if let Some(line) = s.game.sky_said.take() {
            s.game.dialogue = Some((String::new(), vec![line], 0));
        }
    }
}

/// The cells a trainer who has not battled him watches along (FL-10: a landing there would skip his battle), for one map: each of the
/// four ways out to his sight, ended by whatever stops his eye (the same rule `first_seeing` reads).
fn watched(world: &World, field: &field_screen::Field, state: &firered_native_prototype::core::State, map: &str) -> HashSet<Cell> {
    let mut out = HashSet::new();
    let Some(m) = field.actor_data.maps.get(map) else { return out };
    for o in &m.objects {
        if o.trainer_type == 0 || o.trainer_sight == 0 || !o.here(state) {
            continue;
        }
        if field.trainer_of(&o.script).is_some_and(|id| state.events.flag_get(0x500 + id)) {
            continue;
        }
        for d in [NORTH, SOUTH, WEST, EAST] {
            for k in 1..=i32::from(o.trainer_sight) {
                out.insert(Cell(o.at.0 + d.0 * k, o.at.1 + d.1 * k));
                let step = Cell(o.at.0 + d.0 * (k - 1), o.at.1 + d.1 * (k - 1));
                if collision(world, map, step, o.made_elevation(world.map(map)), d) != Collision::None {
                    break;
                }
            }
        }
    }
    out
}

/// FL-10: the landing question, for the tile he is over. A walk from where he rose to it that no person, water he cannot surf, trainer
/// who has not battled him and watches the way, or story tile still waiting stops.
fn may_land(game: &Game, world: &World, session: &persistence::Session, field: &field_screen::Field) -> bool {
    let Some(sky) = game.sky.as_ref() else { return false };
    let state = &session.state;
    let lines: RefCell<HashMap<String, HashSet<Cell>>> = RefCell::new(HashMap::new());
    let blocked = |map: &str, cell: Cell| -> bool {
        let Some(m) = field.actor_data.maps.get(map) else { return false };
        // A story moment that waits on the tile starts when he crosses it (a coord event whose variable stands at its value).
        if m.coords.iter().any(|c| c.at == cell && (c.variable == 0 || state.events.var_get(c.variable).is_ok_and(|v| v == c.value))) {
            return true;
        }
        lines.borrow_mut().entry(map.to_string()).or_insert_with(|| watched(world, field, state, map)).contains(&cell)
    };
    flight::can_land(world, (&sky.home_map, sky.home), (&game.map, game.position), game.sky_pass.surf, &blocked)
}

fn say(game: &mut Game, line: String) {
    game.dialogue = Some((String::new(), vec![line], 0));
}

/// What the ride button asks of a flyer (RD-2, FL-6, FL-13). True: it was answered here; false: the ride button's own rules go on
/// (getting off, the BICYCLE).
pub(super) fn press(sim: &mut Simulation, session: &persistence::Session, field: &field_screen::Field, asked: Ask) -> bool {
    if sim.game.script_locked || sim.game.dialogue.is_some() || sim.game.pending_script.is_some() {
        return false;
    }
    if !sim.game.sky_pass.modern || !sim.game.mount.is_some_and(|m| flight::is_flyer(m.species)) {
        return false;
    }
    if let Some(moving) = sim.game.sky.as_ref().map(|s| s.moving()) {
        // The rise and the landing take no further word.
        if moving {
            return true;
        }
        match asked {
            // X LAND: where the landing question says yes.
            Ask::Ride => {
                if may_land(&sim.game, &sim.world, session, field) {
                    sim.game.begin_landing();
                } else {
                    say(&mut sim.game, flight::CANT_LAND.to_string());
                }
            }
            _ => say(&mut sim.game, flight::COME_DOWN_FIRST.to_string()),
        }
        return true;
    }
    // X RISE: where the sky is open to him; a closed sky says why; no sky at all (a roof) leaves the button as it was (get off).
    if asked == Ask::Ride {
        return match sim.game.can_rise(&sim.world) {
            Ok(()) => {
                let _ = sim.game.rise(&sim.world);
                true
            }
            Err(Closed::Never) => false,
            Err(closed) => {
                say(&mut sim.game, closed.line());
                true
            }
        };
    }
    false
}

/// Design test 14: frame times by mode (on the ground, flying low, in the sky; the sky draws the ground's maps since held-map-set, FireRed's set),
/// written to the log every 300 frames of a mode and when the mode ends: `[flight-frames] mode ... frames N avg_ms A max_ms M maps K`.
/// The PC run reads them over the widest view (Celadon to Saffron to Vermilion).
pub(super) fn frame_log(s: Res<Simulation>, time: Res<Time<Real>>, mut tally: Local<(String, u32, f32, f32)>) {
    let sky = s.game.sky.is_some();
    let low = !sky && s.game.mount.is_some_and(|m| flight::is_flyer(m.species));
    let mode = if sky { "high" } else if low { "low" } else { "ground" };
    let ms = time.delta_secs() * 1000.;
    let (name, frames, sum, max) = &mut *tally;
    if name.as_str() != mode || *frames >= 300 {
        if *frames > 0 && name.as_str() != "ground" {
            let maps = if s.world.map(&s.game.map).indoor { 1 } else { super::presentation::in_view(&s.world, &s.game.map).0.len() };
            eprintln!("[flight-frames] mode {name} frames {frames} avg_ms {:.2} max_ms {:.2} maps {maps} on {}", *sum / *frames as f32, max, s.game.map);
        }
        *tally = (mode.to_string(), 0, 0., 0.);
    }
    let (_, frames, sum, max) = &mut *tally;
    *frames += 1;
    *sum += ms;
    *max = max.max(ms);
}

/// A bank of cloud over a map whose sky is closed (FL-9).
#[derive(Component)]
pub(super) struct Cloud;

/// The band the bank fills, in cells up from the ground: the height of the plain box this bank replaces.
const BAND: f32 = 22.;
/// The grid the bank is laid on: one puff in every `SPACING` cells each way, in each of three layers.
const SPACING: f32 = 8.;
/// How far, as a fraction of the band, the drawn number moves a puff up or down from its layer (+-0.15 of the band): the layers stay three layers, not a smear.
const RISE_JITTER: f32 = 0.3;
/// What the puffs are made of: the horizontal radius in cells (the ellipsoid is `FLAT` as high as it is wide: a half, which keeps every size and bound an exact number), from the middle of the
/// footprint outwards: large, medium, small.
const SIZES: [f32; 3] = [6., 4., 2.5];
const FLAT: f32 = 0.5;
/// How far from the middle of the footprint (0 in the middle, 1 at the nearest edge) each size ends.
const RINGS: [f32; 2] = [0.4, 0.75];
/// The puff's opacity (the plain box it replaces had the same).
const OPACITY: f32 = 0.93;

/// One puff of a bank: an ellipsoid, in the footprint's own frame (x and z in cells from its corner, y up from the ground).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Puff {
    pub centre: Vec3,
    pub radii: Vec3,
}

/// The size of a puff laid `edge` of the way out from the middle of the footprint to its nearest edge: smaller towards the edge, so
/// the bank has no straight side.
pub(super) fn size_at(edge: f32) -> f32 {
    if edge < RINGS[0] {
        SIZES[0]
    } else if edge < RINGS[1] {
        SIZES[1]
    } else {
        SIZES[2]
    }
}

/// FNV-1a over the map's id: the one number the bank of a map is laid from, the same on every run and every machine.
fn id_seed(id: &str) -> u64 {
    id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3))
}

/// SplitMix64's step: the `k`th number of the sequence that starts at `seed`, as a fraction in [0, 1).
fn unit(seed: u64, k: u64) -> f32 {
    let mut z = seed.wrapping_add(k.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

/// The bank over a map of `w` by `h` cells (FL-9), laid by a fixed rule from the map's id: a grid of `SPACING` cells, in three layers
/// (on the ground, in the middle of the band, at its top), one puff to a place, moved within its place by numbers drawn from the id.
/// A puff is large in the middle of the footprint and small at its edge, and lies wholly inside the footprint and the band.
/// Where in place `i` of `n` equal places over `extent` (0 at the place's near edge, below 1 at its far edge) a puff stands.
fn place_at(i: u32, n: u32, extent: f32, unit: f32) -> f32 {
    (i as f32 + unit) * (extent / n as f32)
}

pub(super) fn bank(id: &str, w: f32, h: f32) -> Vec<Puff> {
    let seed = id_seed(id);
    let (nx, nz) = ((w / SPACING).ceil() as u32, (h / SPACING).ceil() as u32);
    let mut out = Vec::new();
    let mut k = 0u64;
    for layer in 0..3u32 {
        for i in 0..nx {
            for j in 0..nz {
                let (ux, uz, uy) = (unit(seed, k), unit(seed, k + 1), unit(seed, k + 2));
                k += 3;
                // The footprint is divided into `nx` by `nz` equal places (at most SPACING wide), one puff to a place, so no place falls past the footprint.
                let (x, z) = (place_at(i, nx, w, ux), place_at(j, nz, h, uz));
                let edge = ((x - w / 2.).abs() / (w / 2.)).max((z - h / 2.).abs() / (h / 2.));
                let r = size_at(edge).min(w / 2.).min(h / 2.);
                let ry = r * FLAT;
                let rise = ((layer as f32 / 2.) + (uy - 0.5) * RISE_JITTER).clamp(0., 1.);
                out.push(Puff {
                    centre: Vec3::new(x.clamp(r, w - r), ry + rise * (BAND - 2. * ry), z.clamp(r, h - r)),
                    radii: Vec3::new(r, ry, r),
                });
            }
        }
    }
    out
}

/// The maps, with where each lies from `here`, that the cloud stands over: the connected maps within two of `here` whose sky is
/// closed to him (FL-9). `here` has none: he is over it.
pub(super) fn closed_over(world: &firered_native_prototype::World, here: &str, pass: &Pass) -> Vec<(String, Vec3)> {
    super::presentation::neighbourhood(world, here, 2)
        .into_iter()
        .filter(|(id, _)| id != here && flight::open(world.map(id), pass).is_err())
        .collect()
}

/// The colour of a puff's vertex at `y` (-1 at the bottom of the puff, 1 at its top), in linear colour: white at the bottom, the sky's
/// own colour at the top, so no top edge shows against the sky.
fn shade(sky: [f32; 3], y: f32) -> [f32; 4] {
    let t = ((y + 1.) / 2.).clamp(0., 1.);
    let c = Color::srgb(1. + (sky[0] - 1.) * t, 1. + (sky[1] - 1.) * t, 1. + (sky[2] - 1.) * t).to_linear();
    [c.red, c.green, c.blue, OPACITY]
}

/// Paints the puff mesh (a unit sphere) from white at its bottom to `sky` at its top.
fn paint(mesh: &mut Mesh, sky: [f32; 3]) {
    let colours: Vec<[f32; 4]> = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(|a| a.as_float3())
        .map(|p| p.iter().map(|v| shade(sky, v[1])).collect())
        .expect("the puff sphere has positions");
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
}

/// While he is in the sky, a cloud over every connected map the sky of which is closed to him, rebuilt when the map he is over, the
/// sky or what he holds changes; its top takes the colour of the hour's sky as the hour moves on.
pub(super) fn clouds(
    mut c: Commands,
    s: Res<Simulation>,
    look: Res<super::daynight_scene::DayLook>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    existing: Query<Entity, With<Cloud>>,
    mut shown: Local<Option<(String, bool, Pass)>>,
    mut puff: Local<Option<(Handle<Mesh>, [f32; 3])>>,
) {
    let sky = {
        let c = look.sky().to_srgba();
        [c.red, c.green, c.blue]
    };
    let key = (s.game.map.clone(), s.game.sky.is_some(), s.game.sky_pass.clone());
    if shown.as_ref() == Some(&key) {
        if let Some((handle, painted)) = puff.as_mut() {
            if *painted != sky {
                let mut m = meshes.get_mut(&*handle).expect("the puff mesh is still loaded");
                paint(&mut m, sky);
                *painted = sky;
            }
        }
        return;
    }
    *shown = Some(key);
    for e in &existing {
        c.entity(e).despawn();
    }
    if s.game.sky.is_none() {
        return;
    }
    let material = materials.add(StandardMaterial { base_color: Color::WHITE, alpha_mode: AlphaMode::Blend, unlit: true, ..default() });
    let mut sphere = Sphere::new(1.).mesh().uv(16, 10);
    paint(&mut sphere, sky);
    let mesh = meshes.add(sphere);
    *puff = Some((mesh.clone(), sky));
    for (id, offset) in closed_over(&s.world, &s.game.map, &s.game.sky_pass) {
        let m = s.world.map(&id);
        // The footprint's corner is half a cell out from the first cell's middle.
        let corner = offset + Vec3::new(-0.5, 0., -0.5);
        for p in bank(&id, m.width() as f32, m.height() as f32) {
            c.spawn((
                Cloud,
                NotShadowCaster,
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(corner + p.centre).with_scale(p.radii),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> firered_native_prototype::World {
        firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap()
    }

    /// FL-9: the same map is the same bank every time; two maps are not the same bank.
    #[test]
    fn a_map_gets_the_same_puffs_every_time() {
        let a = bank("route1", 20., 30.);
        assert_eq!(a, bank("route1", 20., 30.));
        assert_ne!(a, bank("route2", 20., 30.));
        assert!(!a.is_empty());
    }

    /// A puff drawn for place `i` of `n` stands inside that place, whatever the number drawn (20 wide: three places of 20/3 each; none past the
    /// far edge, where a fixed 8-cell step would put the last one).
    #[test]
    fn a_puff_stands_inside_its_own_place() {
        for (i, n, extent) in [(0u32, 3u32, 20f32), (1, 3, 20.), (2, 3, 20.), (4, 5, 33.)] {
            let (lo, hi) = (i as f32 * extent / n as f32, (i + 1) as f32 * extent / n as f32);
            for u in [0., 0.25, 0.5, 0.75, 0.999] {
                let x = place_at(i, n, extent, u);
                assert!(x >= lo && x < hi, "place {i} of {n} over {extent}: {x} outside {lo}..{hi}");
            }
        }
    }

    /// A footprint that is no multiple of SPACING (20 by 20: three places a side) puts one puff to every place: the places' centres are all
    /// different (none is piled on the far edge).
    #[test]
    fn a_footprint_that_is_no_multiple_of_the_spacing_has_one_puff_to_a_place() {
        let puffs = bank("odd", 20., 20.);
        let layer: Vec<&Puff> = puffs.iter().take(9).collect();
        for (i, a) in layer.iter().enumerate() {
            for b in &layer[i + 1..] {
                assert!((a.centre.x, a.centre.z) != (b.centre.x, b.centre.z), "two puffs of one layer on one place: {a:?} {b:?}");
            }
        }
    }

    /// No puff reaches past the footprint or the band, on every map of the game (the world's real sizes).
    #[test]
    fn no_puff_lies_outside_the_footprint_or_above_the_band() {
        let w = world();
        for m in &w.maps {
            let (mw, mh) = (m.width() as f32, m.height() as f32);
            let puffs = bank(&m.id, mw, mh);
            assert!(!puffs.is_empty(), "{} has a bank", m.id);
            for p in &puffs {
                let (c, r) = (p.centre, p.radii);
                assert!(c.x - r.x >= 0. && c.x + r.x <= mw, "{}: {p:?} past the width {mw}", m.id);
                assert!(c.z - r.z >= 0. && c.z + r.z <= mh, "{}: {p:?} past the depth {mh}", m.id);
                assert!(c.y - r.y >= 0. && c.y + r.y <= BAND, "{}: {p:?} outside the band", m.id);
            }
        }
    }

    /// Three sizes, large in the middle and small at the edge; a big footprint shows all three.
    #[test]
    fn the_puffs_are_large_in_the_middle_and_small_at_the_edge() {
        assert_eq!((size_at(0.), size_at(0.5), size_at(0.9)), (6., 4., 2.5));
        let puffs = bank("route1", 40., 40.);
        for size in SIZES {
            assert!(puffs.iter().any(|p| p.radii.x == size), "a puff of radius {size}");
        }
        // Every puff's size is the one its own place asks for: large where the centre is within the first ring, small beyond the last.
        for p in &puffs {
            let edge = ((p.centre.x - 20.).abs() / 20.).max((p.centre.z - 20.).abs() / 20.);
            assert_eq!(p.radii.x, size_at(edge), "{p:?} at {edge} of the way out");
        }
    }

    /// A map whose sky is open to him gets no cloud; one whose sky is closed does.
    #[test]
    fn a_map_whose_sky_is_open_gets_none() {
        let w = world();
        let mut pass = Pass { modern: true, fly: true, badges: 1 << 2, ..Default::default() };
        let shut = closed_over(&w, "route1", &pass);
        assert!(shut.iter().any(|(id, _)| id == "pallet"), "pallet is closed: he has not stood there");
        pass.stood = vec!["pallet".to_string()];
        let after = closed_over(&w, "route1", &pass);
        assert!(!after.iter().any(|(id, _)| id == "pallet"), "pallet is open: its bank is gone");
        assert!(after.iter().all(|(id, _)| flight::open(w.map(id), &pass).is_err() && id != "route1"));
    }

    /// The puff is white at its bottom and the sky's own colour at its top.
    #[test]
    fn a_puff_is_white_below_and_the_sky_above() {
        let sky = [0.25, 0.5, 0.75];
        let (bottom, top) = (shade(sky, -1.), shade(sky, 1.));
        let (white, blue) = (Color::srgb(1., 1., 1.).to_linear(), Color::srgb(0.25, 0.5, 0.75).to_linear());
        assert_eq!(&bottom[..3], &[white.red, white.green, white.blue]);
        assert_eq!(&top[..3], &[blue.red, blue.green, blue.blue]);
    }
}
