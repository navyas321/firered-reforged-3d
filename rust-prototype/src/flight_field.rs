//! Flight's part of the field (0.18.0; flight.rs says the rules): once a frame, after the game's ticks, this keeps what the rules ask of
//! the player's game, and answers the ride button for a flyer.
//! - The pass (flight::Pass): the technique rules and the story the sky table reads, copied into the game, so the game's own step can
//!   ask them (FL-6, FL-8). The map he stands on is written down as stood on, on the ground (FL-8).
//! - The ride button on a flyer (`press`): X rises where the sky is open to him, and comes down where the landing question says yes
//!   (FL-10); holding it flies him back to the tile he rose from (FL-13); anything else the button asks while he is up is "Come down first."
//! - A flyer gone from under him (fainted, released, deposited) or a sky that no longer exists puts him on the ground where he rose (FL-13).
//! - The line a closed sky turned him round with (FL-9) is said.
//! - The cloud (FL-9): over every connected map whose sky is closed to him, a bank of white stands from the ground up past the flyer's
//!   height, visible from far off, while he is in the sky.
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
            s.place(&map, cell, None);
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
                if collision(world, map, step, o.elevation, d) != Collision::None {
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
    if let Some((home, moving)) = sim.game.sky.as_ref().map(|s| ((s.home_map.clone(), s.home), s.moving())) {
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
            // Holding it: back to the tile he rose from (always a landing tile) and down there, in the same descent.
            Ask::BicycleOnly => {
                sim.place(&home.0, home.1, None);
                sim.game.begin_landing();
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

/// FL-18: while he is high up the world is drawn one connection further out (the camera sees more land from there), the scenes of the
/// maps held and the maps drawn rebuilt when that changes. `FR3D_FLIGHT_WIDE=0` keeps the ground's view in the sky, for the frame-time
/// comparison of design test 14 (the default is set from those numbers).
pub(super) fn widen(mut s: ResMut<Simulation>) {
    use std::sync::atomic::Ordering;
    let wide = std::env::var("FR3D_FLIGHT_WIDE").map_or(true, |v| v != "0");
    let want = usize::from(wide && s.game.sky.as_ref().is_some_and(|k| k.rising || k.t > flight::RISE_TICKS / 2));
    if super::presentation::SKY_EXTRA.swap(want, Ordering::Relaxed) != want {
        s.dirty = true;
    }
}

/// Design test 14: frame times by mode (on the ground, flying low, in the sky with the ground's view, in the sky with the wider view),
/// written to the log every 300 frames of a mode and when the mode ends: `[flight-frames] mode ... frames N avg_ms A max_ms M maps K`.
/// The PC run reads them over the widest view (Celadon to Saffron to Vermilion).
pub(super) fn frame_log(s: Res<Simulation>, time: Res<Time<Real>>, mut tally: Local<(String, u32, f32, f32)>) {
    let sky = s.game.sky.is_some();
    let wide = super::presentation::SKY_EXTRA.load(std::sync::atomic::Ordering::Relaxed) > 0;
    let low = !sky && s.game.mount.is_some_and(|m| flight::is_flyer(m.species));
    let mode = if sky { if wide { "high-wide" } else { "high-narrow" } } else if low { "low" } else { "ground" };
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

/// While he is in the sky, a cloud over every connected map the sky of which is closed to him, rebuilt when the map he is over, the
/// sky or what he holds changes.
pub(super) fn clouds(
    mut c: Commands,
    s: Res<Simulation>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    existing: Query<Entity, With<Cloud>>,
    mut shown: Local<Option<(String, bool, Pass)>>,
) {
    let key = (s.game.map.clone(), s.game.sky.is_some(), s.game.sky_pass.clone());
    if shown.as_ref() == Some(&key) {
        return;
    }
    *shown = Some(key);
    for e in &existing {
        c.entity(e).despawn();
    }
    if s.game.sky.is_none() {
        return;
    }
    let material = materials.add(StandardMaterial { base_color: Color::srgba(1., 1., 1., 0.93), alpha_mode: AlphaMode::Blend, unlit: true, ..default() });
    let mesh = meshes.add(Cuboid::new(1., 1., 1.));
    for (id, offset) in super::presentation::neighbourhood(&s.world, &s.game.map, 2) {
        let m = s.world.map(&id);
        if id == s.game.map || flight::open(m, &s.game.sky_pass).is_ok() {
            continue;
        }
        let (w, h) = (m.width() as f32, m.height() as f32);
        c.spawn((
            Cloud,
            NotShadowCaster,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(offset + Vec3::new(w / 2. - 0.5, 11., h / 2. - 0.5)).with_scale(Vec3::new(w, 22., h)),
        ));
    }
}
