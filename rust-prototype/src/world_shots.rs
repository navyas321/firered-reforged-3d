//! `--capture <dir> --shots <shots.json>` (BL-3101 to BL-3104, hidden and silent): pictures of the world from given
//! places and camera directions, for the before and after sheets of the world fixes. Each shot puts the player at
//! a point of a map, turns the player's own third-person camera to a compass direction and pitch (and, for a view
//! from high above, a longer boom that no tree shortens), waits for the place to be drawn, and saves the scene
//! picture (no text or buttons) as `<dir>/<name>.png`. Then the run ends.
//!
//! shots.json: `[{"name": "seam-top", "map": "pallet", "x": 12.5, "z": 0.5, "look": 0, "pitch": 1.5, "boom": 9}]`
//! - a row may say `map` alone (a census of places, one picture each, named after the place): he stands at the place's first door
//!   and looks into it, pitch 0.42; `"quarters": true` asks four pictures of a large place instead, `<name>-nw`, `-ne`, `-sw`, `-se`, from
//!   higher up;
//! - `look`: the compass direction the camera looks in, in degrees: 0 north, 90 east, 180 south, 270 west;
//! - `pitch`: radians above the horizon (the game's own is 0.42; the player can reach 0.05 to 1.2);
//! - `boom`: optional, the camera's distance from the player in tiles (the game's own is 4.6);
//! - `wait`: optional, content: the moment of the picture, seconds after the shot is placed (people walking: pictures about a second apart,
//!   0.9.0 C-3). No shot waits a time for its place: a picture is asked for only once the place's scenery is drawn (the game's
//!   own signal, `scenery_loaded`), and taken once the render side has it on the GPU (#730, `flat_check::PendingShot`).
//!
//! - `window`: optional, true takes the whole window (the field's HUD and the darkness of a dark map, darkness.rs, which are
//!   not part of the scene's own picture) instead of the scene's picture;
//! - `ship`: optional, true puts the S.S. ANNE at her berth (FLAG_HIDE_SS_ANNE cleared) before the shot.
//! - `flags`: optional, a list of flag numbers set before the shot (a story state a picture needs: the National POKeDEX, a switch pressed).
//! - `girl`: optional; true draws the player as the girl.
//! - `follower`: optional, a kind's name (PIKACHU): it is the party's lead and the Pokemon that follows, and stands beside the player on the
//!   side the camera's right is, as the game's own follower does after a walk (the party is that one Pokemon);
//! - `surf`: optional, a kind's name (LAPRAS): the party is that one Pokemon and the player rides it on the water at the shot's place, as a
//!   player who comes into a map standing on surfable water is surfing (overworld.c GetAdjustedInitialTransitionFlags, surf.rs `keep`); the
//!   place must be surfable water;
//! - `ride`: optional, a kind's name (ARCANINE): the party is that one Pokemon and the player rides it on land at the shot's place, as a player
//!   who got on it there (`Game::get_on`); the place must allow riding (the map allows cycling, the tile does not forbid it);
//! - `hour`: optional, the game's hour for this picture, 0 up to 24 (20 is eight at night): the hidden `--hour` switch (`HourPin`) for this shot
//!   alone; a shot without one takes the run's own `--hour`, else the game's clock (a night picture does not carry into the next);
//! - `door`: optional, `{"cell": [x, z], "step": 0 to 3}`: the panel of the door at that cell of the shot's map is held at that drawn step of
//!   its opening (`door_anim::Door::step`: 0 shut, 3 open), as the picture of a door mid-way through its animation needs;
//! - `face`: optional, a compass direction in degrees like `look`: the player faces it instead of the way the camera looks (a picture of him
//!   coming out of a door towards the camera: `look` 0, `face` 180);
//! - `card`: optional, true opens the Trainer Card over the field for this shot (the card as the START menu opens it: the save's name, money and
//!   the badges the shot's `flags` set, 0x820 to 0x827), with `window` true for the whole window; the next shot has it shut again;
//! - `lit`: optional, true or false sets FLASH's light (FLAG_SYS_FLASH_ACTIVE) before the shot: a dark map is lit or dark.
//!
//! - `must`: optional, in words what the picture must show (the design's "must show" column). The game ignores it; whoever reads the
//!   picture holds it against `must`. A design that names stills ships them as a shots file in `shots/` (one per design: name, map, the cell
//!   in `x` and `z`, the facing in `look`, `must`), taken by this same `--capture --shots`: no tour is compiled into the game per look.
//!
//! `--sky-probe` (with `--shots`): wherever nothing of the world is drawn the picture is pure magenta (the clear
//! colour; the sky dome hidden; no fog, bloom or edge smoothing to blend it), so tools/sky_probe.py can count the
//! pixels below the horizon one sees through the world, telling them from water and light things exactly.
use super::{Preferences, Simulation, display};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use firered_native_prototype::Cell;
use std::path::PathBuf;

/// Exit code of a run whose place has a scene file that can never load (`SceneryLoaded::failed`): named, never waited for.
const SCENE_FAILED: i32 = 5;

/// How a run ends: a shot left out for scenery that never came is a failure whatever the pictures taken say.
/// FR3D_LOG_DRAWN (a measuring run): every mesh in view within three cells of the player, one line each: where it is, whose it is
/// (the names up to its root) and the character it belongs to.
fn log_drawn(w: &mut bevy::ecs::world::World, shot: &str, at: Vec3) {
    let found: Vec<(Entity, Vec3)> = w.query_filtered::<(Entity, &GlobalTransform, &ViewVisibility), With<Mesh3d>>().iter(w)
        .filter(|(_, t, seen)| seen.get() && (t.translation() - at).xz().abs().max_element() <= 3.)
        .map(|(e, t, _)| (e, t.translation())).collect();
    for (mut e, p) in found {
        let (mut names, mut key, mut stood) = (Vec::new(), None, None);
        loop {
            names.extend(w.get::<Name>(e).map(|n| n.to_string()));
            key = key.or_else(|| w.get::<super::models::Character>(e).map(|c| c.key.clone()));
            stood = stood.or_else(|| w.get::<super::models::Character>(e).map(|c| c.stood_for()));
            let Some(up) = w.get::<ChildOf>(e) else { break };
            e = up.parent();
        }
        let who = stood.map(|(what, id)| {
            let actor = id.and_then(|id| w.get_resource::<super::field_screen::Field>().and_then(|f| f.actors.actors.iter().find(|a| a.object.local_id == id)));
            drawn_who(what, id, actor.map(|a| (a.object.graphics.as_str(), a.object.script.as_str(), (a.at.0, a.at.1))))
        });
        eprintln!("world shots: {shot}: drawn {:.2},{:.2},{:.2} character {} | {} | {}", p.x, p.y, p.z, key.as_deref().unwrap_or("-"), names.join(" < "), who.as_deref().unwrap_or("-"));
    }
}

/// Whose a drawn model is: what it was stood for and, for a person, the actor of this map that bears his id (none: nobody of this map does).
fn drawn_who(what: &str, id: Option<u16>, actor: Option<(&str, &str, (i32, i32))>) -> String {
    match (id, actor) {
        (Some(id), Some((graphics, script, (x, z)))) => format!("{what} {id} {graphics} {script} at {x},{z}"),
        (Some(id), None) => format!("{what} {id}, no actor of this map"),
        _ => what.to_string(),
    }
}

fn end_code(missed: usize, pictures: AppExit) -> AppExit {
    if missed > 0 { AppExit::from_code(SCENE_FAILED as u8) } else { pictures }
}

/// How long a placed shot waits for its place's scenery, wall-clock seconds: past it the shot is not taken and the run fails, naming what is missing.
const SCENERY_CAP_SECS: f32 = 300.;

/// What a shot is still missing once it has waited past the cap for its scenery: the signals it waits on, except its own wait (content, not a wait
/// for the scene). None while within the cap, or when nothing but its own wait remains.
fn overdue(waited: f32, waiting: &[String]) -> Option<Vec<String>> {
    let missing: Vec<String> = waiting.iter().filter(|w| !w.starts_with("the shot's own wait")).cloned().collect();
    // With the place drawn and only the way through's fade holding, nothing is loading: it is given up on much sooner.
    let cap = if missing.iter().all(|w| w == FADE_WAIT) { FADE_CAP_SECS } else { SCENERY_CAP_SECS };
    (waited > cap && !missing.is_empty()).then_some(missing)
}

const FADE_WAIT: &str = "the fade of the way through has not lifted";
/// How long a placed shot whose scenery is drawn waits for its fade alone (the fade's own hold is a few seconds).
const FADE_CAP_SECS: f32 = 30.;

/// vp-camera-over-roof: a shot entered through a warp is an arrival (D-1146: the building he came out of is no wall for the camera), also on the map the
/// last shot stood on, where no change of map says so: the Forest gate's picture was taken after a Forest shot and the eye went over the gate's roof.
pub(super) fn arrive(scenery: &super::models::Scenery, world: &firered_native_prototype::World, map: &str, cell: Cell, through: bool) {
    if through {
        if let Ok(mut came) = scenery.came_out.lock() {
            *came = super::presentation::came_out_of(world, scenery, map, cell);
        }
    }
}

/// What placing a shot starts: (the fade, a warp). Every shot entered through a warp starts the fade it then waits for, also on the map the last shot stood on;
/// only a new map is a warp.
fn way_through(through: bool, new_map: bool) -> (bool, bool) {
    (through, through && new_map)
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Shot {
    pub name: String,
    pub map: String,
    pub x: f32,
    pub z: f32,
    pub look: f32,
    pub pitch: f32,
    pub boom: Option<f32>,
    pub wait: Option<f32>,
    /// The shot's map is entered as through a warp (the fade runs, as for a door, a gate or a script's warp), and its picture
    /// is the first frame after the fade has lifted.
    pub through: bool,
    pub window: bool,
    pub lit: Option<bool>,
    /// The S.S. ANNE is at her berth (FLAG_HIDE_SS_ANNE cleared before the shot, as with the ticket in hand).
    pub ship: bool,
    pub flags: Vec<u16>,
    /// The kind that follows the player in this picture (`SPECIES_` name without the prefix).
    pub follower: Option<String>,
    /// The kind the player rides on the water in this picture (`SPECIES_` name without the prefix).
    pub surf: Option<String>,
    /// The kind the player rides on land in this picture (`SPECIES_` name without the prefix).
    pub ride: Option<String>,
    /// The hour the picture is taken at (0 up to 24), as `--hour` holds it for a whole run.
    pub hour: Option<f32>,
    /// A door held at one drawn step of its opening (0 shut to 3 open, `door_anim::Door::step`): the cell of the door and the step.
    pub door: Option<(Cell, u32)>,
    /// The compass direction the player faces, when it is not the camera's (`look`).
    pub face: Option<f32>,
    /// The Trainer Card is open over the field in this picture (the card as the START menu opens it, its badges the shot's `flags`).
    pub card: bool,
    pub girl: bool,
    /// The row said no `x` and `z`: where he stands and looks is read from the place (`stand`); `look` NaN until then.
    pub auto: bool,
    /// The row names a pitch of its own, or a boom: its picture is not how play sees the place.
    pub not_play: bool,
    /// The quarter of the place a census row stands in: 0 north-west, 1 north-east, 2 south-west, 3 south-east.
    pub quarter: Option<u8>,
    /// Pixels of the picture (0,0 its top left) whose ray is cast against every mesh drawn: the hits go into the still's camera line (`pick.rs`).
    pub pick: Vec<[f32; 2]>,
}

impl Shot {
    /// The name its files take.
    fn file_stem(&self) -> String {
        format!("{}{}", self.name, if self.not_play { "-not-play-view" } else { "" })
    }
}

/// The camera override a shot asks for: the boom's length, never shortened by scenery.
#[derive(Resource, Default)]
pub(super) struct ViewOverride {
    pub boom: Option<f32>,
    /// A script turned the camera (ride_smoke's tour views): the camera goes there at once, with no easing, and clears this on that frame
    /// (presentation.rs). Once it is clear the camera is at rest where it was sent: a picture may be asked for.
    pub cut: bool,
    /// A picture of a room taken close (a hidden run's own, service_smoke.rs): the point the fixed camera looks at and how
    /// many cells high its view is, in place of the whole room.
    pub frame: Option<(Vec3, f32)>,
    /// The camera as the last frame of the field camera left it (presentation.rs), after the lift over scenery behind the player and the
    /// boom's shortening against it: what a tour still's camera record is written from.
    pub seen: Option<SeenCamera>,
}

/// The field camera's final state on one frame: its real transform (eye and view direction), the vertical field of view, the boom and pitch it
/// used and the ones that were asked for before scenery lifted and shortened them.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(super) struct SeenCamera {
    pub eye: Vec3,
    pub target: Vec3,
    pub forward: Vec3,
    pub fov: f32,
    pub boom: f32,
    pub boom_requested: f32,
    pub pitch: f32,
    pub pitch_requested: f32,
}

impl SeenCamera {
    /// The camera as it stands: `transform` is the real camera transform the frame drew with, `target` the point it looks at.
    pub fn of(transform: &Transform, target: Vec3, fov: f32, boom: (f32, f32), pitch: (f32, f32)) -> Self {
        Self {
            eye: transform.translation,
            target,
            forward: *transform.forward(),
            fov,
            boom: boom.0,
            boom_requested: boom.1,
            pitch: pitch.0,
            pitch_requested: pitch.1,
        }
    }
}

/// The record written beside a tour still (`<name>.camera.json`): where the camera really was, so a fault in the picture can be ray-cast.
/// Angles are radians; `yaw`/`pitch` are of the view direction (yaw = atan2(forward x, forward z), pitch = forward y's asin, negative looking
/// down); `eye_pitch` is the game's own pitch (the eye's elevation over the player, after the lift) and `eye_pitch_requested` before it.
pub(super) fn camera_record(shot: &str, map: &str, cell: Cell, cam: &SeenCamera) -> serde_json::Value {
    let v3 = |v: Vec3| serde_json::json!([v.x, v.y, v.z]);
    serde_json::json!({
        "shot": shot,
        "map": map,
        "cell": [cell.0, cell.1],
        "eye": v3(cam.eye),
        "target": v3(cam.target),
        "forward": v3(cam.forward),
        "yaw": cam.forward.x.atan2(cam.forward.z),
        "pitch": cam.forward.y.clamp(-1., 1.).asin(),
        "fov": cam.fov,
        "boom": cam.boom,
        "boom_requested": cam.boom_requested,
        "eye_pitch": cam.pitch,
        "eye_pitch_requested": cam.pitch_requested,
    })
}

#[derive(Resource, Default)]
pub(super) struct WorldShots {
    dir: Option<PathBuf>,
    shots: Vec<Shot>,
    index: usize,
    placed: bool,
    since: f32,
    wait: f32,
    taken: bool,
    /// Ways through the fade had seen when the shot was placed.
    fades: u32,
    /// Every picture is taken and the run's end is asked for.
    done: bool,
    probe: bool,
    /// The door the placed shot holds at a step of its opening: the map, the door's cell and the step (door_panels::animate draws it).
    pub held_door: Option<(String, Cell, u32)>,
    /// A shot could not be set up as it asks: the run has been ended with a failure and takes no more pictures.
    failed: bool,
    /// Shots not taken because their place was not drawn within the cap: the run goes on with the next, and ends with SCENE_FAILED.
    missed: usize,
    /// What the placed shot last said it waits for (`waiting_for`): a change of it is written once, so a picture that never comes names the
    /// signal it stands on (the 12-10 run stood on route15 for five minutes and said nothing).
    last_waiting: Vec<String>,
    /// The hour the run's own `--hour` held (None: the game's clock) when the first shot was placed; a shot with no `hour` of its own goes back to it.
    base_hour: Option<Option<f32>>,
    /// When the placed shot was placed, on the wall clock (the game's time may run slower than it under load): the cap on waiting for the scenery counts from it.
    placed_at: Option<std::time::Instant>,
}

/// Everything a placed shot's picture waits on, as `drive` reads it.
struct ShotWait<'a> {
    map: &'a str,
    /// The scenery verdict's map and whether it says drawn, with what it still waits for (`SceneryLoaded::waiting`).
    verdict_map: &'a str,
    scenery_loaded: bool,
    scenery: &'a [String],
    /// A shot entered through a warp: its fade has not lifted.
    fade_pending: bool,
    cut: bool,
    people: usize,
    since: f32,
    wait: f32,
    taken: bool,
    saved: bool,
}

/// The signals a placed shot's picture still waits for, named; empty once the picture may be asked for (or, after it was asked for, saved).
/// It is the same reading `drive` takes its picture on: a wait that does not end says here, by name, which signal it stands on.
fn waiting_for(w: &ShotWait) -> Vec<String> {
    let mut v = Vec::new();
    if w.taken {
        if !w.saved {
            v.push("the picture was asked for and its file is not saved yet".to_string());
        }
        return v;
    }
    if w.verdict_map != w.map {
        v.push(format!("the scenery verdict is for {}, not {}", w.verdict_map, w.map));
    } else if !w.scenery_loaded {
        v.push(format!("the scenery of {} is not drawn: {}", w.map, if w.scenery.is_empty() { "it names nothing".to_string() } else { w.scenery.join(", ") }));
    }
    if w.fade_pending {
        v.push(FADE_WAIT.to_string());
    }
    if w.cut {
        v.push("the camera cut is not taken".to_string());
    }
    if w.people > 0 {
        v.push(format!("{} people's models still loading", w.people));
    }
    if w.since < w.wait {
        v.push(format!("the shot's own wait of {} s", w.wait));
    }
    v
}

/// The log line for a change in what a shot waits for, once per change (never once per frame), and none when it waits for nothing; `last` takes the new set.
fn waiting_line(shot: &str, last: &mut Vec<String>, now: Vec<String>) -> Option<String> {
    if now == *last {
        return None;
    }
    let line = (!now.is_empty()).then(|| format!("world shots: {shot}: waiting for {}", now.join("; ")));
    *last = now;
    line
}

/// The clear colour of a `--sky-probe` picture: no world colour is pure magenta.
pub(super) const PROBE: Color = Color::srgb(1., 0., 1.);

/// Parses shots.json.
pub(super) fn parse(text: &str) -> Result<Vec<Shot>, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let list = v.as_array().ok_or("shots.json is not a list")?;
    let shots: Vec<Shot> = list.iter()
        .map(|s| {
            let num = |k: &str| s[k].as_f64().map(|v| v as f32).ok_or(format!("shot without {k}: {s}"));
            let map = s["map"].as_str().ok_or(format!("shot without a map: {s}"))?.to_string();
            let auto = s.get("x").is_none() && s.get("z").is_none();
            let quarters = s["quarters"].as_bool() == Some(true);
            if quarters && !auto {
                return Err(format!("shot quarters with its own x and z: {s}"));
            }
            Ok(Shot {
                name: s["name"].as_str().unwrap_or(&map).to_string(),
                map,
                x: if auto { 0. } else { num("x")? },
                z: if auto { 0. } else { num("z")? },
                look: if auto { s["look"].as_f64().map_or(f32::NAN, |v| v as f32) } else { num("look")? },
                pitch: if auto { s["pitch"].as_f64().map_or(if quarters { 0.9 } else { 0.42 }, |v| v as f32) } else { s["pitch"].as_f64().map_or(firered_native_prototype::riding::CAMERA_PITCH, |v| v as f32) },
                not_play: s["pitch"].as_f64().is_some_and(|v| (v as f32 - firered_native_prototype::riding::CAMERA_PITCH).abs() > 0.005) || s["boom"].as_f64().is_some(),
                auto,
                quarter: quarters.then_some(0),
                boom: s["boom"].as_f64().map(|v| v as f32).or(quarters.then_some(9.)),
                wait: s["wait"].as_f64().map(|v| v as f32),
                through: s["through"].as_bool() == Some(true),
                window: s["window"].as_bool().unwrap_or(false),
                lit: s["lit"].as_bool(),
                ship: s["ship"].as_bool().unwrap_or(false),
                follower: s["follower"].as_str().map(|v| v.to_ascii_uppercase().replace(' ', "_")),
                girl: s["girl"].as_bool() == Some(true),
                surf: s["surf"].as_str().map(|v| v.to_ascii_uppercase().replace(' ', "_")),
                ride: s["ride"].as_str().map(|v| v.to_ascii_uppercase().replace(' ', "_")),
                hour: match s.get("hour").filter(|h| !h.is_null()) {
                    None => None,
                    Some(h) => Some(h.as_f64().filter(|h| (0.0..24.0).contains(h)).ok_or(format!("shot hour is not 0 up to 24: {s}"))? as f32),
                },
                door: match s.get("door").filter(|d| !d.is_null()) {
                    None => None,
                    Some(d) => {
                        let at = |i: usize| d["cell"][i].as_i64().ok_or(format!("shot door without a cell: {s}"));
                        let step = d["step"].as_u64().filter(|n| *n < u64::from(firered_native_prototype::door_anim::STEPS));
                        Some((Cell(at(0)? as i32, at(1)? as i32), step.ok_or(format!("shot door without a step 0 to 3: {s}"))? as u32))
                    }
                },
                flags: s["flags"].as_array().map(|a| a.iter().filter_map(|v| v.as_u64()).map(|v| v as u16).collect()).unwrap_or_default(),
                face: s["face"].as_f64().map(|v| v as f32),
                card: s["card"].as_bool().unwrap_or(false),
                pick: match s.get("name_at").or_else(|| s.get("pick")).filter(|p| !p.is_null()) {
                    None => Vec::new(),
                    Some(p) => p
                        .as_array()
                        .and_then(|a| a.iter().map(|px| Some([px[0].as_f64()? as f32, px[1].as_f64()? as f32])).collect::<Option<Vec<_>>>())
                        .ok_or(format!("shot name_at (pick) is not a list of [x, y] pixels: {s}"))?,
                },
            })
        })
        .collect::<Result<_, String>>()?;
    Ok(shots.into_iter().flat_map(|shot| match shot.quarter {
        None => vec![shot],
        Some(_) => ["nw", "ne", "sw", "se"].iter().zip(0u8..).map(|(side, q)| Shot { name: format!("{}-{side}", shot.name), quarter: Some(q), ..shot.clone() }).collect(),
    }).collect())
}

/// A row with no `x` and `z` (the census: one picture of each place of a list) stands at the place's first door, the walked cell on or
/// nearest it, and looks into the place; a quarter stands at the walked cell nearest that quarter's middle and looks north. A row whose
/// place is none, or has no cell to stand on, is named.
/// A made zone's open-air camera turns at most `MADE_TURN_ARC` either way (D-1557): a row that looks past it is brought to the arc's edge and
/// said, so that no census is taken from where a player's camera never goes.
fn within_arc(world: &firered_native_prototype::World, shot: Shot) -> (Shot, Option<String>) {
    let map = world.map(&shot.map);
    let arc = firered_native_prototype::riding::MADE_TURN_ARC.to_degrees().round();
    // (as a turn either way of north)
    let turned = (shot.look + 180.).rem_euclid(360.) - 180.;
    if map.heights.is_empty() || map.indoor || turned.abs() <= arc {
        return (shot, None);
    }
    let look = arc.copysign(turned).rem_euclid(360.);
    // (straight behind is brought to the east edge, whichever way it was written)
    let look = if turned == -180. { arc } else { look };
    let said = format!("{}: look {} is past the camera's {arc} degrees out of doors, taken at {look}", shot.name, shot.look);
    (Shot { look, ..shot }, Some(said))
}

fn stand(world: &firered_native_prototype::World, shot: &Shot) -> Result<Shot, String> {
    let map = world.maps.iter().find(|m| m.id == shot.map).ok_or_else(|| format!("{} is no place", shot.map))?;
    // (a made map's step-on door carries him inside on the step: no player rests there, so no picture stands there; a row that
    // names a door's own step is of the door, and stays)
    let door = |c: Cell| !map.heights.is_empty() && map.behavior(c) == firered_native_prototype::world_zone::DOOR_ANY_STEP && map.warps.iter().any(|w| w.at == c);
    if !shot.auto {
        let at = Cell(shot.x.floor() as i32, shot.z.floor() as i32);
        if shot.door.is_none() && door(at) {
            return Err(format!("{}: ({},{}) of {} is a door he is carried through on the step; stand the picture beside it", shot.name, at.0, at.1, shot.map));
        }
        return Ok(shot.clone());
    }
    let (w, h) = (map.width() as i32, map.height() as i32);
    let middle = Cell(w / 2, h / 2);
    let aim = match shot.quarter {
        Some(q) => Cell(i32::from(q % 2) * w / 2 + w / 4, i32::from(q / 2) * h / 2 + h / 4),
        None => map.warps.first().map_or(middle, |d| d.at),
    };
    let cell = (0..h).flat_map(|y| (0..w).map(move |x| Cell(x, y))).filter(|c| map.terrain_walkable(*c) && !door(*c))
        .min_by_key(|c| (c.0 - aim.0).abs() + (c.1 - aim.1).abs())
        .ok_or_else(|| format!("{} has no cell to stand on", shot.map))?;
    let (dx, dz) = (middle.0 - cell.0, middle.1 - cell.1);
    let into = if shot.quarter.is_some() {
        0.
    } else if dx.abs() > dz.abs() {
        if dx > 0 { 90. } else { 270. }
    } else if dz > 0 {
        180.
    } else {
        0.
    };
    let look = if shot.look.is_nan() { into } else { shot.look };
    Ok(Shot { x: cell.0 as f32, z: cell.1 as f32, look, auto: false, ..shot.clone() })
}

/// The game's camera angle (the direction from the player to the eye, `presentation::animate`) for a compass
/// direction the camera looks in.
pub(super) fn camera_angle(look_degrees: f32) -> f32 {
    -look_degrees.to_radians()
}

impl WorldShots {
    pub fn from_args(args: &[String]) -> Self {
        let dir = args.iter().position(|a| a == "--capture").and_then(|i| args.get(i + 1)).map(PathBuf::from);
        let file = args.iter().position(|a| a == "--shots").and_then(|i| args.get(i + 1));
        let (Some(dir), Some(file)) = (dir, file) else { return Self::default() };
        let shots = std::fs::read_to_string(file).map_err(|e| e.to_string()).and_then(|t| parse(&t)).unwrap_or_else(|e| {
            eprintln!("world shots: {e}");
            Vec::new()
        });
        let _ = std::fs::create_dir_all(&dir);
        Self { dir: Some(dir), shots, probe: args.iter().any(|a| a == "--sky-probe"), ..default() }
    }
    pub fn active(&self) -> bool {
        self.dir.is_some()
    }
    /// A `--sky-probe` run: the sky dome stays hidden (letsgo_material::sky).
    pub fn probe(&self) -> bool {
        self.probe
    }
}

/// The map and place a shot's place is in: past the edge of its map, the map that joins there (FireRed's connection), else as given.
fn resolve(world: &firered_native_prototype::World, map: &str, x: f32, z: f32) -> (String, f32, f32) {
    let cell = Cell(x.round() as i32, z.round() as i32);
    match world.destination(map, cell) {
        Some((m, c)) if m != map => (m, x + (c.0 - cell.0) as f32, z + (c.1 - cell.1) as f32),
        _ => (map.to_string(), x, z),
    }
}

/// A shot's `follower`: `kind` is the party's one Pokemon and the one that follows (the choice the FOLLOW button makes, follower.rs `choose`), and
/// the trail has it standing its gap from the player on the side of the camera's right (the way a walk from there leaves it). Called again while
/// the picture waits; it changes nothing once the Pokemon is where it should be.
pub(super) fn with_follower(
    session: &mut super::persistence::Session,
    kind: &str,
    trail: &mut firered_native_prototype::follower::Trail,
    map: &str,
    head: [f32; 2],
    look: f32,
) -> Result<(), String> {
    use firered_native_prototype::core::{OtId, Pokemon};
    let super::persistence::Session { data, state, .. } = session;
    let species = *data.ids.get(&format!("SPECIES_{kind}")).ok_or(format!("no kind {kind}"))?;
    if !state.party.iter().any(|m| m.species == species && m.follows) || state.party.len() != 1 {
        let mon = Pokemon::create(data, &mut state.rng, species, 20, 31, None, OtId::Player, state.trainer_id)?;
        state.party.clear();
        state.party.push(mon);
        firered_native_prototype::follower::choose(&mut state.party, 0);
    }
    let a = look.to_radians();
    let right = [a.cos(), a.sin()];
    let gap = trail.gap();
    let want = [head[0] + right[0] * gap, head[1] + right[1] * gap];
    let at = trail.at();
    if trail.map() != map || (at[0] - want[0]).hypot(at[1] - want[1]) > 0.2 {
        trail.seed(map, [head[0] + right[0] * (gap + 1.), head[1] + right[1] * (gap + 1.)], head);
    }
    Ok(())
}

/// The people, the follower and the ridden Pokemon in the picture whose models are still loading (`Character::pictured_pending`): indoors
/// every one, outdoors those within the fade's `VIEW_CELLS` of the player, as the arrival fade counts the people it waits for (fade.rs
/// `people_waiting`). The ridden one stands at the player, so it is always in view (a `surf` shot's LAPRAS).
pub(super) fn people_loading<'a>(people: impl Iterator<Item = (&'a super::models::Character, Vec3)>, s: &Simulation) -> usize {
    let indoors = s.world.map(&s.game.map).indoor;
    people.filter(|(c, at)| c.pictured_pending() && (indoors || at.xz().distance(s.displayed.xz()) <= super::fade::VIEW_CELLS)).count()
}

/// A shot stands on foot unless it asks for a mount or the water: what the last shot's `surf` or `ride` left on the game is taken off at each shot's
/// placement (a ride shot taken after a surf shot of the same run was refused, "no place to ride", and ended the run: `Game::can_ride_here` wants no surf).
pub(super) fn clear_mounts(game: &mut firered_native_prototype::Game) {
    game.surf = None;
    game.mount = None;
}

/// A shot's `surf`: `kind` is the party's one Pokemon and the player rides it on the water he stands on (surf.rs: a player standing on surfable
/// water is surfing, on the party Pokemon that carries him). An error, and nothing changed, when the place is not surfable water.
pub(super) fn on_water(
    session: &mut super::persistence::Session,
    kind: &str,
    game: &mut firered_native_prototype::Game,
    world: &firered_native_prototype::World,
) -> Result<(), String> {
    use firered_native_prototype::core::{OtId, Pokemon};
    use firered_native_prototype::field_move::Doer;
    use firered_native_prototype::surf::Surfer;
    let here = world.map(&game.map);
    if !firered_native_prototype::surfable_behavior(here.behavior(game.position)) {
        return Err(format!("{} {:?} is not water to surf on", game.map, game.position));
    }
    let super::persistence::Session { data, state, .. } = session;
    let species = *data.ids.get(&format!("SPECIES_{kind}")).ok_or(format!("no kind {kind}"))?;
    if state.party.len() != 1 || state.party[0].species != species {
        let mon = Pokemon::create(data, &mut state.rng, species, 40, 31, None, OtId::Player, state.trainer_id)?;
        state.party.clear();
        state.party.push(mon);
    }
    game.elevation = here.elevation(game.position);
    game.mount = None;
    game.surf = Surfer::of(Doer::Team(0), &state.party);
    Ok(())
}

/// A shot's `ride`: `kind` is the party's one Pokemon and the player rides it on the land he stands on (`Game::get_on`, as a player who got on it
/// there). An error, and nothing changed, where riding is not allowed (a map that does not allow cycling, a tile that forbids it).
pub(super) fn on_land(
    session: &mut super::persistence::Session,
    kind: &str,
    game: &mut firered_native_prototype::Game,
    world: &firered_native_prototype::World,
) -> Result<(), String> {
    use firered_native_prototype::core::{OtId, Pokemon};
    use firered_native_prototype::riding::Mount;
    if !game.can_ride_here(world) {
        return Err(format!("{} {:?} is no place to ride", game.map, game.position));
    }
    let super::persistence::Session { data, state, .. } = session;
    let species = *data.ids.get(&format!("SPECIES_{kind}")).ok_or(format!("no kind {kind}"))?;
    if state.party.len() != 1 || state.party[0].species != species {
        let mon = Pokemon::create(data, &mut state.rng, species, 40, 31, None, OtId::Player, state.trainer_id)?;
        state.party.clear();
        state.party.push(mon);
    }
    // No ride speed is known to the picture: the mount moves at the run's pace, which is how it stands (the Mount's `fast` is only a pace).
    let mount = Mount::new(species, f32::NAN, 0, state.party[0].personality);
    game.get_on(world, mount);
    Ok(())
}

/// A shot's `hour` holds the game's clock at that hour for this picture (the hidden `--hour` switch's `HourPin`); a shot with none takes the run's own
/// (`base`, what the pin held before the first shot: the `--hour` of the run, or none), so a night picture never carries into the next shot.
pub(super) fn pin_hour(pin: &mut super::daynight_scene::HourPin, base: Option<f32>, shot: &Shot) {
    pin.0 = shot.hour.or(base);
}

/// Places the player and the camera for each shot in turn and takes the pictures (PreUpdate).
pub(super) fn drive(
    mut c: Commands,
    mut w: ResMut<WorldShots>,
    mut s: ResMut<Simulation>,
    mut p: ResMut<Preferences>,
    mut session: ResMut<super::persistence::Session>,
    mut hour: ResMut<super::daynight_scene::HourPin>,
    mut view: ResMut<ViewOverride>,
    mut follow: ResMut<super::follow_field::Follow>,
    // the two together: a system takes sixteen parameters at most
    (mut card, scenery): (ResMut<super::trainer_card::TrainerCard>, Option<Res<super::models::Scenery>>),
    target: Res<display::SceneTarget>,
    time: Res<Time<Real>>,
    mut exit: MessageWriter<AppExit>,
    mut clear: ResMut<ClearColor>,
    fade: Res<super::fade::Fade>,
    loaded: Res<super::scenery_loaded::SceneryLoaded>,
    people: Query<(&super::models::Character, &GlobalTransform)>,
) {
    let w = &mut *w;
    let Some(dir) = w.dir.clone() else { return };
    if w.failed {
        return;
    }
    if w.probe {
        clear.0 = PROBE;
        p.effects = false;
    }
    let Some(shot) = w.shots.get(w.index).cloned() else {
        if !w.done {
            println!("world shots: {} pictures in {}, {} not taken", w.shots.len() - w.missed, dir.display(), w.missed);
            w.done = true;
            // A flat picture among them is a failed capture (flat_check): the exit code says so.
            exit.write(end_code(w.missed, super::flat_check::exit_code()));
        }
        return;
    };
    w.since += time.delta_secs();
    // Where the row stands: its own cell, or the place's (`stand`). One whose place cannot be stood in is named and left out.
    let shot = match stand(&s.world, &shot) {
        Ok(shot) => {
            let (shot, said) = within_arc(&s.world, shot);
            if let Some(said) = said {
                eprintln!("world shots: {said}");
            }
            w.shots[w.index] = shot.clone();
            shot
        }
        Err(e) => {
            eprintln!("world shots: {}: {e}, the shot is NOT taken", shot.name);
            w.missed += 1;
            w.index += 1;
            w.placed = false;
            return;
        }
    };
    if !w.placed {
        // A place past the map's edge is a place of the map beyond it (the player never stands past an edge: the game crosses it).
        let (map, x, z) = resolve(&s.world, &shot.map, shot.x, shot.z);
        if shot.ship {
            let data = firered_native_prototype::actors::Data::source();
            for o in data.maps["ssanne_exterior"].objects.iter().filter(|o| o.graphics == "OBJ_EVENT_GFX_SS_ANNE") {
                session.state.events.flag_clear(o.flag);
            }
        }
        for flag in &shot.flags {
            session.state.events.flag_set(*flag);
        }
        // The Trainer Card is up for the shots that ask for it and shut for every other (a card shot does not carry into the next).
        card.open = shot.card;
        // Every shot, on a new map or on the one he stands on, goes through the one move function (BL-2935): a step under way is cancelled, the
        // free-movement body is rebuilt from the tile, the height and the facing are the place's own. (A shot on the same map once only set the two
        // positions and left the rest of the last shot's state standing.)
        let new_map = s.game.map != map;
        s.place(&map, Cell(x.round() as i32, z.round() as i32), Some(Cell(0, -1)));
        clear_mounts(&mut s.game);
        let (fade_starts, warped) = way_through(shot.through, new_map);
        s.went_through |= fade_starts;
        if warped {
            s.game.warps = s.game.warps.wrapping_add(1);
        }
        w.fades = fade.count;
        w.held_door = shot.door.map(|(cell, step)| (map.clone(), cell, step));
        s.free.position = [x, z];
        // No slide from where the last shot stood (main.rs draws between two ticks of a short move): he stands at the shot's place.
        s.free_prev = None;
        // The camera goes to the shot's view at once, with no easing (presentation.rs takes the cut on the next camera update); the picture
        // waits until it has (below). A move of three tiles or less, or a turn on the spot, would otherwise ease in under the picture.
        view.cut = true;
        s.game.position = Cell(x.round() as i32, z.round() as i32);
        if let Some(scenery) = scenery.as_deref() {
            arrive(scenery, &s.world, &map, s.game.position, shot.through);
        }
        p.angle = camera_angle(shot.look);
        p.pitch = shot.pitch;
        // The player faces the way the camera looks, as when walking away from it, or the shot's own `face`.
        s.free.yaw = camera_angle(shot.face.unwrap_or(shot.look)) + std::f32::consts::PI;
        view.boom = shot.boom;
        session.state.girl = shot.girl;
        // A shot's follower or ride that cannot be made ends the run by name: its picture would show something else.
        if let Some(kind) = &shot.follower {
            if let Err(e) = with_follower(&mut session, kind, &mut follow.trail, &s.game.map, [x, z], shot.look) {
                eprintln!("world shots: {}: {e}", shot.name);
                w.failed = true;
                exit.write(AppExit::error());
                return;
            }
        }
        if let Some(kind) = &shot.surf {
            let Simulation { game, world, .. } = &mut *s;
            if let Err(e) = on_water(&mut session, kind, game, world) {
                eprintln!("world shots: {}: {e}", shot.name);
                w.failed = true;
                exit.write(AppExit::error());
                return;
            }
        }
        if let Some(kind) = &shot.ride {
            let Simulation { game, world, .. } = &mut *s;
            if let Err(e) = on_land(&mut session, kind, game, world) {
                eprintln!("world shots: {}: {e}", shot.name);
                w.failed = true;
                exit.write(AppExit::error());
                return;
            }
        }
        let base = *w.base_hour.get_or_insert(hour.0);
        pin_hour(&mut hour, base, &shot);
        match shot.lit {
            Some(true) => firered_native_prototype::flash::light(&mut session.state),
            Some(false) => firered_native_prototype::flash::reset(&mut session.state),
            None => {}
        }
        w.wait = shot.wait.unwrap_or(0.);
        w.last_waiting.clear();
        w.placed = true;
        w.taken = false;
        w.since = 0.;
        w.placed_at = Some(std::time::Instant::now());
        return;
    }
    // Keep the camera where the shot put it (nothing else turns it in a test run, but a crossing can re-base).
    p.angle = camera_angle(shot.look);
    p.pitch = shot.pitch;
    if let Some(kind) = &shot.follower {
        // The game's own look at the player (follow_field::observe) goes on every frame; this only puts the trail back where the picture wants it
        // when a place's first frames had it start again at the player.
        let _ = with_follower(&mut session, kind, &mut follow.trail, &s.game.map, s.free.position, shot.look);
    }
    // A scene file of the place that failed to load never arrives: the run ends and names it (no wait for a time to pass).
    if loaded.map == s.game.map && !loaded.failed.is_empty() {
        eprintln!("world shots: {}: the scenery of {} can never be drawn: {}", shot.name, s.game.map, loaded.failed.join(", "));
        w.done = true;
        w.index = w.shots.len();
        exit.write(AppExit::from_code(SCENE_FAILED as u8));
        return;
    }
    // The picture is asked for once the place's scenery is drawn (every scene file of the drawn maps loaded with what it needs,
    // made, fitted and shown: SceneResidency's pending is 0 and more, `scenery_loaded::track`). A shot entered through a warp
    // waits for the same signal and also for its fade to have lifted: the fade lifts on its own hold, whether the scenes are in
    // or not, so it never stands for them. `flat_check` then takes the picture once the render side has uploaded everything
    // (#730). A shot's own `wait` is content, not a wait for the scene: it picks the moment of a picture of people walking
    // (0.9.0 C-3), counted from when the shot is placed.
    let fade_pending = shot.through && !(fade.count > w.fades && fade.alpha() == 0. && fade.lifted());
    // The camera stands where the shot sent it (the cut is taken), and every person, the follower and the ridden Pokemon in the picture is
    // loaded: the scenery signal leaves them out (the fade waits for people on a warp), and a shot that is not entered through a warp has no fade.
    let people_pending = people_loading(people.iter().map(|(c, t)| (c, t.translation())), &s);
    let file = dir.join(format!("{}.png", shot.file_stem()));
    let waiting = waiting_for(&ShotWait {
        map: &s.game.map,
        verdict_map: &loaded.map,
        scenery_loaded: loaded.loaded,
        scenery: &loaded.waiting,
        fade_pending,
        cut: view.cut,
        people: people_pending,
        since: w.since,
        wait: w.wait,
        taken: w.taken,
        saved: super::flat_check::captured(&file),
    });
    // The picture is asked for exactly when nothing is waited for: `ready` is built from the same reading that is logged.
    let ready = !w.taken && waiting.is_empty();
    // A picture that cannot be taken within the cap is not taken: a missing picture, never a false one.
    if !w.taken {
        if let Some(missing) = overdue(w.placed_at.map_or(0., |t| t.elapsed().as_secs_f32()), &waiting) {
            eprintln!("world shots: {}: the picture of {} cannot be taken after {:.0} s, the shot is NOT taken; still missing: {}", shot.name, s.game.map, w.placed_at.map_or(0., |t| t.elapsed().as_secs_f32()), missing.join("; "));
            for e in &loaded.entries {
                eprintln!("world shots: {}: {e}", shot.name);
            }
            eprintln!("{}", super::scenery_loaded::tour_line(&shot.name, &loaded.tour));
            // The next place all the same: one view that never fills cost a batch of 46 its last 26. The run still ends with the failure (below).
            w.missed += 1;
            w.index += 1;
            w.placed = false;
            return;
        }
    }
    if let Some(line) = waiting_line(&shot.name, &mut w.last_waiting, waiting) {
        eprintln!("{line}");
    }
    if ready {
        eprintln!(
            "world shots: {}: scenery complete ({} scenes, {} made models and pieces), waited {:.1} s",
            shot.name,
            loaded.entries.len(),
            loaded.made_zone,
            w.placed_at.map_or(0., |t| t.elapsed().as_secs_f32())
        );
        for e in &loaded.entries {
            eprintln!("world shots: {}: {e}", shot.name);
        }
        eprintln!("{}", super::scenery_loaded::tour_line(&shot.name, &loaded.tour));
        // The camera's record goes beside the picture: the transform the last frame drew with (presentation.rs), after every lift and shortening.
        match &view.seen {
            Some(cam) => {
                let record = camera_record(&shot.name, &s.game.map, s.game.position, cam);
                let path = dir.join(format!("{}.camera.json", shot.file_stem()));
                if let Err(e) = std::fs::write(&path, serde_json::to_string_pretty(&record).unwrap_or_default()) {
                    eprintln!("world shots: {}: the camera record {} was not written: {e}", shot.name, path.display());
                } else if !shot.pick.is_empty() {
                    let (pixels, to) = (shot.pick.clone(), path.clone());
                    c.queue(move |w: &mut bevy::ecs::world::World| super::pick::append(w, &to, &pixels));
                }
            }
            None => eprintln!("world shots: {}: no camera frame yet, no camera record", shot.name),
        }
        if std::env::var_os("FR3D_LOG_DRAWN").is_some() {
            let (name, at) = (shot.name.clone(), s.displayed);
            c.queue(move |w: &mut bevy::ecs::world::World| log_drawn(w, &name, at));
        }
        if shot.window {
            crate::flat_check::shoot(&mut c, file);
        } else {
            crate::flat_check::shoot_image(&mut c, target.0.clone(), file);
        }
        w.taken = true;
    } else if w.taken && super::flat_check::captured(&file) {
        // The next place only once this picture is captured and saved (its file written): the camera never moves under it.
        w.index += 1;
        w.placed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait_on<'a>(scenery: &'a [String]) -> ShotWait<'a> {
        ShotWait { map: "route15", verdict_map: "route15", scenery_loaded: true, scenery, fade_pending: false, cut: false, people: 0, since: 1., wait: 0., taken: false, saved: false }
    }

    /// A row with no pitch is taken as play sees the place; one that names a pitch of its own, or a boom, says so in its picture's name.
    /// The drawn log names whose a model is, down to the script that stands him.
    #[test]
    fn the_drawn_log_names_whose_a_model_is() {
        assert_eq!(super::drawn_who("person", Some(3), Some(("OBJ_EVENT_GFX_BIKER", "Made_Script", (47, 7)))), "person 3 OBJ_EVENT_GFX_BIKER Made_Script at 47,7");
        assert_eq!(super::drawn_who("person", Some(3), None), "person 3, no actor of this map");
        assert_eq!(super::drawn_who("warm", None, None), "warm");
    }

    #[test]
    fn a_row_that_names_the_view_says_so_in_its_picture_s_name() {
        let row = |name: &str, more: &str| format!(r#"{{"name": "{name}", "map": "pallet", "x": 5, "z": 5, "look": 0{more}}}"#);
        let rows = [row("a", ""), row("b", r#", "pitch": 0.559"#), row("c", r#", "pitch": 0.42"#), row("d", r#", "boom": 9"#)].join(",");
        let rows = parse(&format!("[{rows}]")).expect("a row need not name a pitch");
        assert_eq!(rows[0].pitch, firered_native_prototype::riding::CAMERA_PITCH);
        assert_eq!(rows.iter().map(Shot::file_stem).collect::<Vec<_>>(), ["a", "b-not-play-view", "c", "d-not-play-view"]);
    }

    /// A run that left a shot out ends as failed; one that took them all ends as its pictures say.
    #[test]
    fn an_outdoor_made_zone_s_row_looks_no_further_than_the_camera_turns() {
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let row = |map: &str, look: f32| parse(&format!(r#"[{{"map": "{map}", "x": 5, "z": 5, "look": {look}, "pitch": 0.4}}]"#)).unwrap().remove(0);
        assert_eq!(within_arc(&world, row("pallet", 180.)).0.look, 180., "an old map's camera goes round");
        let pallet = world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
        pallet.heights = vec![0.; pallet.width() * pallet.height()];
        for (asked, taken) in [(0., 0.), (45., 45.), (320., 320.), (90., 45.), (180., 45.), (270., 315.), (-90., 315.)] {
            let (shot, said) = within_arc(&world, row("pallet", asked));
            assert_eq!(shot.look, taken, "asked {asked}");
            assert_eq!(said.is_some(), asked != taken, "asked {asked}: {said:?}");
        }
    }

    #[test]
    fn a_run_with_a_shot_left_out_ends_as_failed() {
        assert_eq!(end_code(1, AppExit::Success), AppExit::from_code(SCENE_FAILED as u8));
        assert_eq!(end_code(0, AppExit::Success), AppExit::Success);
    }

    /// Past the cap a shot is not taken and the run fails naming what is missing; its own wait is not a missing scene.
    #[test]
    fn a_shot_past_the_cap_names_the_scenery_still_missing() {
        let own = vec!["the shot's own wait of 2 s".to_string()];
        let scene = vec!["the scenery of pallet is not drawn: pallet_water.glb (loading)".to_string(), "the shot's own wait of 2 s".to_string()];
        assert_eq!(overdue(SCENERY_CAP_SECS - 1., &scene), None, "within the cap it waits on");
        assert_eq!(overdue(SCENERY_CAP_SECS + 1., &own), None, "only its own wait left: not a missing scene");
        assert_eq!(overdue(SCENERY_CAP_SECS + 1., &scene), Some(vec![scene[0].clone()]), "past the cap: the missing scene, by name");
    }

    /// A census of a made-up world of three places: three rows asked, the one that is no place named; a row with its own cell is as
    /// written; a large place's quarters are four pictures, each from a walked cell of its quarter.
    #[test]
    fn a_census_stands_in_each_place_and_names_the_one_that_is_none() {
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        world.maps.retain(|m| ["home", "pallet", "route1"].contains(&m.id.as_str()));
        let rows = parse(r#"[{"map": "home"}, {"map": "nowhere"}, {"name": "town", "map": "pallet", "x": 12, "z": 8, "look": 90, "pitch": 0.3}]"#).unwrap();
        assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["home", "nowhere", "town"]);
        let home = stand(&world, &rows[0]).unwrap();
        let map = world.map("home");
        let cell = Cell(home.x as i32, home.z as i32);
        let door = map.warps[0].at;
        assert!(map.terrain_walkable(cell) && (cell.0 - door.0).abs() + (cell.1 - door.1).abs() <= 1, "at the door: {cell:?} {door:?}");
        assert_eq!(home.look, 0., "from the mat on the south side he looks north, into the room");
        let e = stand(&world, &rows[1]).unwrap_err();
        assert!(e.contains("nowhere"), "{e}");
        let town = stand(&world, &rows[2]).unwrap();
        assert_eq!((town.x, town.z, town.look), (12., 8., 90.));
        let four = parse(r#"[{"map": "pallet", "quarters": true}]"#).unwrap();
        assert_eq!(four.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["pallet-nw", "pallet-ne", "pallet-sw", "pallet-se"]);
        let map = world.map("pallet");
        let (w, h) = (map.width() as f32, map.height() as f32);
        for (q, row) in four.iter().enumerate() {
            let at = stand(&world, row).unwrap();
            assert!(map.terrain_walkable(Cell(at.x as i32, at.z as i32)), "{}", at.name);
            assert_eq!((at.x >= w / 2., at.z >= h / 2.), (q % 2 == 1, q / 2 == 1), "{}: {} {}", at.name, at.x, at.z);
        }
    }

    /// A made place whose one door, at (3,5), is stepped onto, with floor all round it.
    fn a_door_to_step_on() -> firered_native_prototype::World {
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        world.maps.retain(|m| m.id == "home");
        let map = &mut world.maps[0];
        map.tiles = vec![".".repeat(8); 8];
        (map.cells, map.behaviors, map.heights, map.npcs) = (vec![0; 64], vec![0; 64], vec![0.; 64], Vec::new());
        map.behaviors[5 * 8 + 3] = firered_native_prototype::world_zone::DOOR_ANY_STEP;
        map.warps.truncate(1);
        map.warps[0].at = Cell(3, 5);
        world
    }

    #[test]
    fn a_census_picture_stands_beside_a_door_not_on_it() {
        let world = a_door_to_step_on();
        let shot = stand(&world, &parse(r#"[{"map": "home"}]"#).unwrap()[0]).unwrap();
        assert_eq!((shot.x, shot.z), (3., 4.));
    }

    #[test]
    fn a_row_on_a_step_on_door_is_refused_by_name() {
        let world = a_door_to_step_on();
        let refused = stand(&world, &parse(r#"[{"name": "gate", "map": "home", "x": 3, "z": 5, "look": 0}]"#).unwrap()[0]).unwrap_err();
        assert!(refused.contains("(3,5)") && refused.contains("gate"), "{refused}");
    }

    /// The wait is logged once per change of what it waits for, never per frame, and an empty wait logs nothing but is remembered (so a later wait logs again).
    #[test]
    fn a_shot_through_on_the_same_map_starts_its_fade_and_a_fade_that_holds_alone_is_given_up_on_sooner() {
        assert_eq!(way_through(true, false), (true, false), "the same map: the fade all the same, no warp");
        assert_eq!(way_through(true, true), (true, true));
        assert_eq!(way_through(false, true), (false, false));
        let fade = vec![FADE_WAIT.to_string()];
        assert_eq!(overdue(31., &fade), Some(fade.clone()));
        assert_eq!(overdue(29., &fade), None);
        let loading = vec![FADE_WAIT.to_string(), "2 people's models still loading".to_string()];
        assert_eq!(overdue(31., &loading), None, "something still loading waits the whole cap");
        assert_eq!(overdue(301., &loading), Some(loading.clone()));
    }

    #[test]
    fn a_shot_through_on_the_same_map_is_still_an_arrival_out_of_the_door() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("viridian_forest");
        let mut heights = super::super::models::Heights::new(1, m.width() as usize, m.height() as usize, vec![0.; (m.width() * m.height()) as usize]);
        heights.buildings = vec![[25.2, 32.8, 61.683, 68.125]];
        let mut scenery = super::super::models::Scenery::default();
        scenery.heights.insert("viridian_forest".into(), heights);
        arrive(&scenery, &world, "viridian_forest", Cell(29, 62), false);
        assert_eq!(*scenery.came_out.lock().unwrap(), None, "a shot placed, not entered: no arrival");
        arrive(&scenery, &world, "viridian_forest", Cell(29, 62), true);
        assert_eq!(*scenery.came_out.lock().unwrap(), Some(("viridian_forest".to_string(), 0)), "out of the gate's door");
    }

    #[test]
    fn a_wait_is_logged_once_per_change() {
        let mut last = Vec::new();
        let cut = vec!["the camera cut is not taken".to_string()];
        let first = waiting_line("g", &mut last, cut.clone());
        assert_eq!(first.as_deref(), Some("world shots: g: waiting for the camera cut is not taken"));
        assert_eq!(waiting_line("g", &mut last, cut.clone()), None, "the same wait on the next frame is not said again");
        assert_eq!(waiting_line("g", &mut last, Vec::new()), None, "nothing waited for says nothing");
        assert_eq!(last, Vec::<String>::new());
        assert!(waiting_line("g", &mut last, cut).is_some(), "a wait that comes back is said again");
    }

    /// A placed shot names every signal its picture waits on, and nothing once it may be asked for (the capture of 12-10 stood on route15
    /// with no word); after it is asked for, only its file's saving.
    #[test]
    fn a_placed_shot_names_each_signal_its_picture_waits_on() {
        let none: [String; 0] = [];
        assert!(waiting_for(&wait_on(&none)).is_empty(), "ready: nothing waited for");
        let mut w = wait_on(&none);
        w.verdict_map = "route15_gate_1f";
        assert_eq!(waiting_for(&w), ["the scenery verdict is for route15_gate_1f, not route15"]);
        let named = ["route15_fills.glb (loading)".to_string(), "2 materials still loading".to_string()];
        let mut w = wait_on(&named);
        w.scenery_loaded = false;
        assert_eq!(waiting_for(&w), ["the scenery of route15 is not drawn: route15_fills.glb (loading), 2 materials still loading"]);
        let mut w = wait_on(&none);
        w.scenery_loaded = false;
        assert_eq!(waiting_for(&w), ["the scenery of route15 is not drawn: it names nothing"]);
        let mut w = wait_on(&none);
        (w.fade_pending, w.cut, w.people, w.since, w.wait) = (true, true, 3, 0.5, 2.);
        assert_eq!(
            waiting_for(&w),
            ["the fade of the way through has not lifted", "the camera cut is not taken", "3 people's models still loading", "the shot's own wait of 2 s"]
        );
        let mut w = wait_on(&none);
        (w.taken, w.cut) = (true, true);
        assert_eq!(waiting_for(&w), ["the picture was asked for and its file is not saved yet"], "once asked for, only the saving");
        w.saved = true;
        assert!(waiting_for(&w).is_empty());
    }

    #[test]
    fn a_shot_past_a_maps_edge_stands_on_the_map_beyond() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        // Route 24 is 40 tiles tall and Cerulean City joins its south edge 12 tiles to the west: (11, 45) is Cerulean's (23, 5).
        assert_eq!(resolve(&world, "route24", 11., 45.), ("cerulean".to_string(), 23., 5.));
        assert_eq!(resolve(&world, "route24", 11., 20.), ("route24".to_string(), 11., 20.));
        // Past an edge nothing joins: as given.
        assert_eq!(resolve(&world, "route24", -3., 20.), ("route24".to_string(), -3., 20.));
    }

    /// The shots files of the looks (`shots/*.json`, the stills of a design as data): each goes through the game's own parser, names a map the
    /// game has and a cell inside it, faces a compass direction, says in words what must be seen, and shares no picture name with another;
    /// a shot that rides on the water stands where the game lets him surf.
    #[test]
    fn the_shots_files_of_the_looks_are_data_the_game_takes() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut names = std::collections::HashSet::new();
        let mut files = 0;
        for entry in std::fs::read_dir(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("shots")).expect("shots/ holds the looks' shots files") {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            files += 1;
            let text = std::fs::read_to_string(&path).unwrap();
            let shots = parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let raw: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert!(!shots.is_empty(), "{} has no shot", path.display());
            for (shot, r) in shots.iter().zip(raw.as_array().unwrap()) {
                let at = format!("{} in {}", shot.name, path.display());
                assert!(names.insert(shot.name.clone()), "{at}: the name is used twice");
                let map = world.maps.iter().find(|m| m.id == shot.map).unwrap_or_else(|| panic!("{at}: the game has no map {}", shot.map));
                assert!(map.in_bounds(Cell(shot.x.round() as i32, shot.z.round() as i32)), "{at}: ({}, {}) is outside {}", shot.x, shot.z, shot.map);
                assert!([0., 90., 180., 270.].contains(&shot.look), "{at}: the facing is not a compass direction");
                assert!(r["must"].as_str().is_some_and(|m| m.trim().len() > 10), "{at}: it does not say what must be seen");
                // A ride on the water is taken where the game lets him surf (on_water refuses any other place and ends the run).
                if shot.surf.is_some() {
                    let (m, x, z) = resolve(&world, &shot.map, shot.x, shot.z);
                    let cell = Cell(x.round() as i32, z.round() as i32);
                    assert!(firered_native_prototype::surfable_behavior(world.map(&m).behavior(cell)), "{at}: {m} {cell:?} is not water to surf on");
                }
            }
        }
        assert!(files >= 3, "the three 0.19.0 look designs ship their shots files");
    }

    /// The README's slots (`tools/readme-slots.json`): the hero photo, the grid of eight and the Trainer Card and Setup pair under it (D-1149), every one
    /// marked for a retake; each slot taken by shots has at least two candidates in `shots/readme.json` (the best-looking is chosen; the hero photo
    /// three), unless it reuses a picture we already have.
    #[test]
    fn the_readme_slots_have_candidates() {
        let slots: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("tools/readme-slots.json")).unwrap()).unwrap();
        let shots: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("shots/readme.json")).unwrap()).unwrap();
        let slots = slots.as_array().unwrap();
        assert_eq!(slots.len(), 11, "the README holds the hero photo, a grid of eight and the Trainer Card and Setup pair");
        assert!(slots.iter().all(|s| s["retake"].as_bool() == Some(true)), "every picture is retaken for 1.0.0, none reused from 12-08");
        for slot in slots {
            let n = slot["slot"].as_u64().unwrap();
            let have = shots.as_array().unwrap().iter().filter(|s| s["slot"].as_u64() == Some(n)).count();
            if slot["how"] == "shots" && slot["reused_from"].is_null() {
                let need = if n == 0 { 3 } else { 2 };
                assert!(have >= need, "slot {n} has {have} candidate(s), it needs at least {need}");
            }
        }
        let mut hero: Vec<&str> = shots.as_array().unwrap().iter().filter(|s| s["slot"].as_u64() == Some(0)).filter_map(|s| s["follower"].as_str()).collect();
        hero.sort_unstable();
        hero.dedup();
        assert_eq!(hero, ["BULBASAUR", "CHARMANDER", "EEVEE", "PIKACHU"], "the hero photo's candidates are the owner's four followers (D-660)");
        assert!(shots.as_array().unwrap().iter().all(|s| s["window"].as_bool() == Some(true)), "every README picture keeps the HUD (the whole window, not the bare scene)");
    }

    /// The README candidates are taken in one pass at whatever hour the PC's clock says, so every one names its own: by day (10 to 15) except the night slot (6),
    /// which is 20 or 21; each stands on ground the player can stand on (a ride on a map that allows cycling, a surf on water, a room indoors), the slots 5, 7 and 8
    /// are the places the design names, and the Trainer Card's (slot 9) open the card with badges.
    #[test]
    fn the_readme_candidates_stand_on_ground_at_their_own_hour() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let text = std::fs::read_to_string(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("shots/readme.json")).unwrap();
        let shots = parse(&text).unwrap();
        let raw: serde_json::Value = serde_json::from_str(&text).unwrap();
        let mut seen = std::collections::HashSet::new();
        for (shot, r) in shots.iter().zip(raw.as_array().unwrap()) {
            let (slot, at) = (r["slot"].as_u64().unwrap(), format!("{} (slot {})", shot.name, r["slot"]));
            seen.insert(slot);
            let map = world.maps.iter().find(|m| m.id == shot.map).unwrap_or_else(|| panic!("{at}: no map {}", shot.map));
            let cell = Cell(shot.x.round() as i32, shot.z.round() as i32);
            let hour = shot.hour.unwrap_or_else(|| panic!("{at}: no hour of its own (the PC's clock would choose the light)"));
            if slot == 6 {
                assert!(hour == 20. || hour == 21., "{at}: the night picture is taken at 20 or 21, not {hour}");
            } else {
                assert!((10. ..=15.).contains(&hour), "{at}: a day picture is taken between 10 and 15, not {hour}");
            }
            if shot.surf.is_some() {
                assert!(firered_native_prototype::surfable_behavior(map.behavior(cell)), "{at}: {cell:?} is not water");
            } else {
                assert!(map.terrain_walkable(cell), "{at}: {cell:?} of {} is not a cell to stand on", shot.map);
            }
            if shot.ride.is_some() {
                assert!(map.allow_cycling && !map.indoor, "{at}: {} does not allow riding", shot.map);
            }
            if slot == 9 {
                assert!(shot.card && shot.window, "{at}: the Trainer Card shot opens the card in the whole window");
                assert!(shot.flags.len() >= 4 && shot.flags.iter().all(|f| (0x820..0x828).contains(f)), "{at}: its badges are flags 0x820 to 0x827: {:?}", shot.flags);
            } else {
                assert!(!shot.card, "{at}: only slot 9 shows the card");
            }
        }
        for slot in [0u64, 1, 2, 4, 5, 6, 7, 8, 9] {
            assert!(seen.contains(&slot), "slot {slot} has candidates");
        }
    }

    /// A shot with `follower` set has the game's own follower rules draw the Pokemon beside the player: the party's one Pokemon follows (the
    /// rule's `who`), nothing hides it (the one `hidden` table), and the trail has it its gap away on the camera's right, not on him; the
    /// game's own look at the player (`Trail::observe`) next frame leaves it there.
    #[test]
    fn a_shot_with_a_follower_has_it_standing_beside_the_player() {
        use firered_native_prototype::follower::{self, Scene, Trail};
        let shots = parse(r#"[{"name": "f", "map": "cerulean", "x": 22, "z": 20, "look": 0, "pitch": 0.42, "follower": "pikachu"}]"#).unwrap();
        assert_eq!(shots[0].follower.as_deref(), Some("PIKACHU"));
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "cerulean");
        let path = firered_native_prototype::TestPath::new(format!("fr3d-shot-follower-{}.json", firered_native_prototype::test_run_id()));
        let mut session = super::super::persistence::Session::open_with_seed(path.to_path_buf(), false, &mut game, &world, 7);
        let mut trail = Trail::default();
        let head = [22., 20.];
        with_follower(&mut session, "PIKACHU", &mut trail, "cerulean", head, 0.).unwrap();
        let party = &session.state.party;
        let who = follower::who(party).expect("the Pokemon of the shot follows");
        assert_eq!(session.data.species_id_name(party[who].species), "PIKACHU");
        let scene = Scene { rule: session.state.rules().following_pokemon(), mon: Some(&party[who]), model: true, height: 0.4, inside: false, mount: None, scripted: false, battle: false };
        assert_eq!(follower::hidden(&scene), None, "nothing keeps it from being drawn");
        // Look 0 is the camera facing north: its right is east, so the Pokemon stands east of the player by its gap.
        let at = trail.at();
        assert!((at[0] - (head[0] + trail.gap())).abs() < 0.01 && (at[1] - head[1]).abs() < 0.01, "it stands {at:?}, beside {head:?}");
        // The game's next look at the player keeps it there; asking again changes nothing.
        trail.observe("cerulean", head, false, None);
        assert!((trail.at()[0] - at[0]).abs() < 0.01);
        with_follower(&mut session, "PIKACHU", &mut trail, "cerulean", head, 0.).unwrap();
        assert_eq!(session.state.party.len(), 1);
        assert!(!trail.moving(), "it stands, it does not walk on the spot");
    }

    /// Through the real shot path (`drive`, `flat_check::shoot_image`, its `PendingShot` and `release_shots`, the capture observers): no
    /// picture is asked for while the place's scenery is not drawn, however much time passes (no time stands in for the game's signal), nor
    /// on the signal of another map, nor while the camera has not taken the cut to the shot's view; it is asked for the frame both hold; and
    /// the camera moves to the next place only once that picture is captured and saved. The next shot is entered through a warp into
    /// another map: it also waits for that warp's fade. (The test has no camera system: the step `presentation::animate` does each frame,
    /// taking the cut, is done by hand where the test says so.)
    #[test]
    fn a_shot_is_asked_for_only_once_its_scenery_is_drawn_and_the_next_waits_for_its_picture() {
        use super::super::scenery_loaded::SceneryLoaded;
        use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-shot-drawn-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let session = super::super::persistence::Session::open_with_seed(dir.join("save.json"), false, &mut game, &world, 7);
        let shots = parse(r#"[{"name": "a", "map": "pallet", "x": 12, "z": 8, "look": 0, "pitch": 0.42},
            {"name": "b", "map": "route1", "x": 12, "z": 20, "look": 90, "pitch": 0.42, "through": true}]"#).unwrap();
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world,
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: Default::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(Preferences::load(Default::default()))
        .insert_resource(WorldShots { dir: Some(dir.clone()), shots, ..default() })
        .init_resource::<ViewOverride>()
        .init_resource::<super::super::daynight_scene::HourPin>()
        .init_resource::<super::super::follow_field::Follow>()
        .init_resource::<super::super::trainer_card::TrainerCard>()
        .insert_resource(display::SceneTarget(Handle::default()))
        .init_resource::<Time<Real>>()
        .init_resource::<ClearColor>()
        .init_resource::<super::super::fade::Fade>()
        .init_resource::<SceneryLoaded>()
        .add_message::<AppExit>()
        .add_systems(PreUpdate, drive)
        .add_systems(Last, super::super::flat_check::release_shots);
        let second = |app: &mut App| {
            app.world_mut().resource_mut::<Time<Real>>().update_with_duration(std::time::Duration::from_secs(1));
            app.update();
        };
        let stills = |app: &mut App| app.world_mut().query::<&Screenshot>().iter(app.world()).count();
        let position = |app: &App| app.world().resource::<Simulation>().free.position;
        // What presentation::animate does on its next frame: it takes the cut (std::mem::take) and stands the camera at the shot's view.
        let take_cut = |app: &mut App| std::mem::take(&mut app.world_mut().resource_mut::<ViewOverride>().cut);
        second(&mut app);
        assert_eq!(position(&app), [12., 8.], "the first shot is placed");
        assert!(app.world().resource::<ViewOverride>().cut, "the camera is sent to the shot's view at once (a cut, no easing)");
        // The scenery drawn but the camera not yet at the view (its cut not taken): no picture.
        *app.world_mut().resource_mut::<SceneryLoaded>() = SceneryLoaded { map: "pallet".into(), loaded: true, ..default() };
        for _ in 0..3 {
            second(&mut app);
        }
        assert_eq!(stills(&mut app), 0, "the scenery is drawn but the camera has not taken its cut: no picture");
        assert!(take_cut(&mut app));
        *app.world_mut().resource_mut::<SceneryLoaded>() = SceneryLoaded::default();
        for _ in 0..120 {
            second(&mut app);
        }
        assert_eq!(stills(&mut app), 0, "two minutes pass and the scenery is not drawn: no picture is asked for");
        *app.world_mut().resource_mut::<SceneryLoaded>() = SceneryLoaded { map: "route1".into(), loaded: true, ..default() };
        second(&mut app);
        assert_eq!(stills(&mut app), 0, "the scenery of another map is drawn, not this one's: no picture");
        *app.world_mut().resource_mut::<SceneryLoaded>() = SceneryLoaded { map: "pallet".into(), loaded: true, ..default() };
        second(&mut app);
        assert_eq!(stills(&mut app), 1, "asked for the frame its scenery is drawn (the camera at the view), and taken with nothing left to upload");
        for _ in 0..10 {
            second(&mut app);
        }
        assert_eq!((stills(&mut app), position(&app)), (1, [12., 8.]), "the camera stays until the picture is captured");
        let still = app.world_mut().query_filtered::<Entity, With<Screenshot>>().single(app.world()).unwrap();
        let (w, h) = (64u32, 64u32);
        let pixels: Vec<u8> = (0..w * h).flat_map(|i| [((i % w) * 4) as u8, ((i / w) * 4) as u8, 128, 255]).collect();
        let image = Image::new(
            bevy::render::render_resource::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            bevy::render::render_resource::TextureDimension::D2,
            pixels,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::default(),
        );
        app.world_mut().trigger(ScreenshotCaptured { entity: still, image });
        assert!(dir.join("a.png").exists(), "the capture observers wrote the picture");
        second(&mut app);
        second(&mut app);
        assert_eq!(position(&app), [12., 20.], "captured and saved: the next shot is placed");
        {
            let s = app.world().resource::<Simulation>();
            assert_eq!(s.game.map, "route1", "the warp took him into the next shot's map (Simulation::place)");
            assert!(s.went_through, "entered through a warp: the fade runs");
        }
        assert!(take_cut(&mut app), "the next shot's cut, taken");
        // The next shot is entered through a warp: neither its fade having lifted nor its scenery being drawn alone asks for it.
        let taken = stills(&mut app);
        *app.world_mut().resource_mut::<SceneryLoaded>() = SceneryLoaded { map: "route1".into(), loaded: true, ..default() };
        for _ in 0..10 {
            second(&mut app);
        }
        assert_eq!(stills(&mut app), taken, "the scenery is drawn but the warp's fade has not run: no picture");
        *app.world_mut().resource_mut::<SceneryLoaded>() = SceneryLoaded { map: "route1".into(), loaded: false, ..default() };
        app.world_mut().resource_mut::<super::super::fade::Fade>().count += 1;
        for _ in 0..10 {
            second(&mut app);
        }
        assert_eq!(stills(&mut app), taken, "the fade has lifted but the scenery is not drawn: no picture");
        *app.world_mut().resource_mut::<SceneryLoaded>() = SceneryLoaded { map: "route1".into(), loaded: true, ..default() };
        second(&mut app);
        assert_eq!(stills(&mut app), taken + 1, "the fade has lifted and the scenery is drawn: asked for");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two shots on ONE map (Center 2F's two views): each is placed as its spec asks, through the same move function a shot on a new map uses.
    /// The second shot's player cell, free-movement position, facing of the camera, pitch and boom are the second spec's, not the first's, and a
    /// step left under way by the first is cancelled (it once stayed: the same-map path only set the two positions). The eye each view gives
    /// (`eye_of` from the place, the angle, the pitch and the boom) differs and is the spec's own.
    #[test]
    fn two_shots_on_one_map_are_each_placed_as_their_spec_asks() {
        use super::super::scenery_loaded::SceneryLoaded;
        use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-shot-same-map-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let session = super::super::persistence::Session::open_with_seed(dir.join("save.json"), false, &mut game, &world, 7);
        let shots = parse(r#"[{"name": "a", "map": "pallet", "x": 12, "z": 8, "look": 0, "pitch": 0.42},
            {"name": "b", "map": "pallet", "x": 5, "z": 5, "look": 90, "pitch": 0.3, "boom": 6}]"#).unwrap();
        let specs = shots.clone();
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world,
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: Default::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(Preferences::load(Default::default()))
        .insert_resource(WorldShots { dir: Some(dir.clone()), shots, ..default() })
        .init_resource::<ViewOverride>()
        .init_resource::<super::super::daynight_scene::HourPin>()
        .init_resource::<super::super::follow_field::Follow>()
        .init_resource::<super::super::trainer_card::TrainerCard>()
        .insert_resource(display::SceneTarget(Handle::default()))
        .init_resource::<Time<Real>>()
        .init_resource::<ClearColor>()
        .init_resource::<super::super::fade::Fade>()
        .init_resource::<SceneryLoaded>()
        .add_message::<AppExit>()
        .add_systems(PreUpdate, drive)
        .add_systems(Last, super::super::flat_check::release_shots);
        let second = |app: &mut App| {
            app.world_mut().resource_mut::<Time<Real>>().update_with_duration(std::time::Duration::from_secs(1));
            app.update();
        };
        // What each view stands on: the player's cell, his free-movement position, the camera's angle, pitch and boom, and the eye they give.
        let view_of = |app: &App| {
            let s = app.world().resource::<Simulation>();
            let p = app.world().resource::<Preferences>();
            let v = app.world().resource::<ViewOverride>();
            let at = Vec3::new(s.free.position[0], 0., s.free.position[1]);
            let boom = v.boom.unwrap_or(10.);
            let eye = super::super::presentation::eye_of(at, super::super::presentation::boom_direction(p.angle, p.pitch), boom, |_, _| 0.);
            (s.game.position, s.free.position, p.angle, p.pitch, v.boom, eye)
        };
        let asked = |spec: &Shot| {
            let angle = camera_angle(spec.look);
            let at = Vec3::new(spec.x, 0., spec.z);
            let boom = spec.boom.unwrap_or(10.);
            let eye = super::super::presentation::eye_of(at, super::super::presentation::boom_direction(angle, spec.pitch), boom, |_, _| 0.);
            (Cell(spec.x.round() as i32, spec.z.round() as i32), [spec.x, spec.z], angle, spec.pitch, spec.boom, eye)
        };
        second(&mut app);
        let first = view_of(&app);
        assert_eq!(first, asked(&specs[0]), "the first shot is placed as its spec asks");
        // A step the first shot left under way (a tile still to cross) is the first shot's, not the second's.
        app.world_mut().resource_mut::<Simulation>().game.motion = Some(firered_native_prototype::Motion { from: Cell(12, 8), to: Cell(12, 9), target_map: "pallet".into(), ticks: 3, duration: 16, jump: false });
        // The first picture: its scenery drawn, the camera's cut taken, asked for, captured and saved.
        *app.world_mut().resource_mut::<SceneryLoaded>() = SceneryLoaded { map: "pallet".into(), loaded: true, ..default() };
        std::mem::take(&mut app.world_mut().resource_mut::<ViewOverride>().cut);
        // The camera the frame drew with (presentation.rs leaves it in the override): its record is written beside the picture.
        let drawn = Transform::from_xyz(12., 5., 14.).looking_at(Vec3::new(12., 1., 8.), Vec3::Y);
        app.world_mut().resource_mut::<ViewOverride>().seen = Some(SeenCamera::of(&drawn, Vec3::new(12., 1., 8.), 1.0, (6., 10.), (0.9, 0.42)));
        second(&mut app);
        let record: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("a.camera.json")).expect("the still's camera record is written beside it")).unwrap();
        assert_eq!(record["shot"], "a");
        assert_eq!(record["cell"], serde_json::json!([12, 8]));
        assert_eq!(record["eye"], serde_json::json!([12., 5., 14.]), "the eye is the transform the frame drew with");
        let still = app.world_mut().query_filtered::<Entity, With<Screenshot>>().single(app.world()).unwrap();
        let (w, h) = (64u32, 64u32);
        let pixels: Vec<u8> = (0..w * h).flat_map(|i| [((i % w) * 4) as u8, ((i / w) * 4) as u8, 128, 255]).collect();
        let image = Image::new(
            bevy::render::render_resource::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            bevy::render::render_resource::TextureDimension::D2,
            pixels,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::default(),
        );
        app.world_mut().trigger(ScreenshotCaptured { entity: still, image });
        second(&mut app);
        second(&mut app);
        let next = view_of(&app);
        assert_eq!(next, asked(&specs[1]), "the second shot, on the same map, is placed as its spec asks");
        assert_ne!(first.0, next.0, "two different player cells");
        assert_ne!(first.5, next.5, "two different camera eyes");
        let s = app.world().resource::<Simulation>();
        assert_eq!(s.game.map, "pallet");
        assert!(s.game.motion.is_none(), "the step the first shot left under way is cancelled by the move function");
        assert!(!s.went_through, "a shot on the same map is not a warp");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A shot with `surf` puts the player on the water on the party's one Pokemon of that kind; on land it is refused and nothing changes.
    #[test]
    fn a_shot_with_surf_has_the_player_ride_that_pokemon_on_the_water() {
        let shots = parse(r#"[{"name": "s", "map": "route19", "x": 12, "z": 20, "look": 0, "pitch": 0.3, "surf": "lapras"}]"#).unwrap();
        assert_eq!(shots[0].surf.as_deref(), Some("LAPRAS"));
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route19");
        let path = firered_native_prototype::TestPath::new(format!("fr3d-shot-surf-{}.json", firered_native_prototype::test_run_id()));
        let mut session = super::super::persistence::Session::open_with_seed(path.to_path_buf(), false, &mut game, &world, 7);
        // Route 19's first rows are Fuchsia's beach (land); row 20 is open sea.
        game.position = Cell(10, 1);
        assert!(on_water(&mut session, "LAPRAS", &mut game, &world).is_err(), "land is no water to surf on");
        assert!(game.surf.is_none());
        game.position = Cell(12, 20);
        on_water(&mut session, "LAPRAS", &mut game, &world).unwrap();
        let party = &session.state.party;
        assert_eq!(party.len(), 1);
        assert_eq!(session.data.species_id_name(party[0].species), "LAPRAS");
        let surf = game.surf.expect("he rides on the water");
        assert_eq!((surf.species, surf.slot), (party[0].species, 0));
        assert!(surf.still(party), "the game keeps him on it: the Pokemon in that slot is the one he rides");
    }

    /// A shot with `ride` puts the player on that Pokemon on land; where riding is not allowed it is refused and nothing changes. The kind is the
    /// party's one Pokemon and the mount the game's own (`Game::get_on`).
    #[test]
    fn a_shot_with_ride_has_the_player_on_that_pokemon_on_land() {
        let shots = parse(r#"[{"name": "r", "map": "route4", "x": 20, "z": 10, "look": 0, "pitch": 0.3, "ride": "arcanine"}]"#).unwrap();
        assert_eq!(shots[0].ride.as_deref(), Some("ARCANINE"));
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let path = std::env::temp_dir().join(format!("fr3d-shot-ride-{}.json", std::process::id()));
        // A map that does not allow cycling refuses (a gate's room).
        let room = world.maps.iter().find(|m| !m.allow_cycling).expect("a map that forbids riding").id.clone();
        let mut game = firered_native_prototype::Game::new(&world, &room);
        let mut session = super::super::persistence::Session::open_with_seed(path.clone(), false, &mut game, &world, 7);
        assert!(on_land(&mut session, "ARCANINE", &mut game, &world).is_err(), "no riding in {room}");
        assert!(game.mount.is_none());
        // Route 1 allows it, on a path cell.
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = super::super::persistence::Session::open_with_seed(path, false, &mut game, &world, 7);
        on_land(&mut session, "ARCANINE", &mut game, &world).unwrap();
        let party = &session.state.party;
        assert_eq!(party.len(), 1);
        assert_eq!(session.data.species_id_name(party[0].species), "ARCANINE");
        let mount = game.mount.expect("he rides on land");
        assert_eq!((mount.species, mount.slot, mount.pid), (party[0].species, 0, party[0].personality));
    }

    /// A ride shot taken after a surf shot of the same run is accepted: each shot's placement takes the last one's water and mount off.
    #[test]
    fn a_ride_shot_after_a_surf_shot_is_accepted() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let path = firered_native_prototype::TestPath::new(format!("fr3d-shot-surf-ride-{}.json", firered_native_prototype::test_run_id()));
        let mut game = firered_native_prototype::Game::new(&world, "route19");
        let mut session = super::super::persistence::Session::open_with_seed(path.to_path_buf(), false, &mut game, &world, 7);
        game.position = Cell(12, 20);
        on_water(&mut session, "LAPRAS", &mut game, &world).unwrap();
        assert!(game.surf.is_some());
        // The next shot stands on land that allows riding, the game as the last shot left it.
        let land = firered_native_prototype::Game::new(&world, "route1");
        game.map = land.map.clone();
        game.position = land.position;
        assert!(on_land(&mut session, "ARCANINE", &mut game, &world).is_err(), "with the last shot's water still on him he cannot ride");
        clear_mounts(&mut game);
        on_land(&mut session, "ARCANINE", &mut game, &world).unwrap();
        assert!(game.mount.is_some() && game.surf.is_none());
    }

    /// A shot's `hour` is a number from 0 up to 24, and holds the game's clock at it for that picture; a shot without one leaves the run's pin.
    #[test]
    fn a_shot_may_hold_the_game_s_hour() {
        let shot = |hour: &str| format!(r#"[{{"name": "h", "map": "route4", "x": 6, "z": 8, "look": 0, "pitch": 0.3{hour}}}]"#);
        let day = parse(&shot("")).unwrap();
        let night = parse(&shot(r#", "hour": 20"#)).unwrap();
        assert_eq!((day[0].hour, night[0].hour), (None, Some(20.0)));
        assert!(parse(&shot(r#", "hour": 24"#)).unwrap_err().contains("0 up to 24"));
        assert!(parse(&shot(r#", "hour": "night""#)).unwrap_err().contains("0 up to 24"));
        let mut pin = super::super::daynight_scene::HourPin(Some(6.5));
        pin_hour(&mut pin, Some(6.5), &day[0]);
        assert_eq!(pin.0, Some(6.5), "a shot with no hour takes the run's own");
        pin_hour(&mut pin, Some(6.5), &night[0]);
        assert_eq!(pin.0, Some(20.0));
        pin_hour(&mut pin, Some(6.5), &day[0]);
        assert_eq!(pin.0, Some(6.5), "and the next shot with none is back at it: a night picture does not carry on");
        pin_hour(&mut pin, None, &day[0]);
        assert_eq!(pin.0, None, "with no `--hour` it is the game's own clock again");
    }

    /// A shot's `door` is the door's cell and a drawn step 0 to 3; a step past the open one, or no cell, is named and ends the run.
    #[test]
    fn a_shot_holds_a_door_at_a_step_of_its_opening() {
        let shot = |door: &str| format!(r#"[{{"name": "d", "map": "pallet", "x": 6, "z": 8, "look": 0, "pitch": 0.5{door}}}]"#);
        assert_eq!(parse(&shot("")).unwrap()[0].door, None);
        assert_eq!(parse(&shot(r#", "door": {"cell": [6, 7], "step": 1}"#)).unwrap()[0].door, Some((Cell(6, 7), 1)));
        assert_eq!(parse(&shot(r#", "door": {"cell": [6, 7], "step": 3}"#)).unwrap()[0].door, Some((Cell(6, 7), 3)));
        assert!(parse(&shot(r#", "door": {"cell": [6, 7], "step": 4}"#)).unwrap_err().contains("without a step 0 to 3"));
        assert!(parse(&shot(r#", "door": {"step": 1}"#)).unwrap_err().contains("without a cell"));
    }

    /// A shot's `face` turns the player to its compass direction, not the camera's; without it he faces the way the camera looks.
    #[test]
    fn a_shot_may_turn_the_player_to_face_the_camera() {
        let shot = |face: &str| format!(r#"[{{"name": "d", "map": "pallet", "x": 6, "z": 8, "look": 0, "pitch": 0.5{face}}}]"#);
        assert_eq!(parse(&shot("")).unwrap()[0].face, None);
        assert_eq!(parse(&shot(r#", "face": 180"#)).unwrap()[0].face, Some(180.0));
    }

    #[test]
    fn shots_parse_and_the_compass_turns_the_camera() {
        let shots = parse(r#"[{"name": "a", "map": "pallet", "x": 12.5, "z": 0.5, "look": 90, "pitch": 1.5, "boom": 9},
            {"name": "b", "map": "route1", "x": 3, "z": 4, "look": 0, "pitch": 0.42}]"#).unwrap();
        assert_eq!(shots.len(), 2);
        assert_eq!(shots[0].boom, Some(9.));
        assert_eq!(shots[1].boom, None);
        assert_eq!(shots[1].wait, None);
        assert!(parse(r#"[{"name": "d", "map": "route2_gate_north", "x": 7, "z": 1, "look": 0, "pitch": 0.3, "through": true}]"#).unwrap()[0].through && !shots[1].through);
        assert_eq!(parse(r#"[{"name": "c", "map": "pallet", "x": 1, "z": 2, "look": 0, "pitch": 1, "wait": 0.4}]"#).unwrap()[0].wait, Some(0.4));
        let lit = parse(r#"[{"name": "d", "map": "rock_tunnel_1f", "x": 1, "z": 2, "look": 0, "pitch": 1, "window": true, "lit": false}]"#).unwrap();
        assert!(lit[0].window && lit[0].lit == Some(false) && !shots[0].window && shots[0].lit.is_none());
        assert!(parse(r#"[{"name": "a"}]"#).is_err());
        // Looking north the eye is south of the player (+z), looking east it is west (-x).
        let eye = |look: f32| {
            let a = camera_angle(look);
            (a.sin(), a.cos())
        };
        let (x, z) = eye(0.);
        assert!(x.abs() < 1e-5 && z > 0.99);
        let (x, z) = eye(90.);
        assert!(x < -0.99 && z.abs() < 1e-5);
    }

    /// The camera record of a still has a fixed form: the camera's real eye, target, view direction, field of view, the boom and pitch it used
    /// and the ones asked for, and the player's cell; and it carries the transform the frame drew with, not the one requested.
    /// A shot's `pick` is a list of pixels; none asked is none; anything else is refused by name.
    #[test]
    fn a_shot_may_ask_for_the_pieces_under_pixels() {
        let one = |extra: &str| parse(&format!(r#"[{{"name": "a", "map": "pallet", "x": 1, "z": 1, "look": 0, "pitch": 0.5{extra}}}]"#));
        assert!(one("").unwrap()[0].pick.is_empty());
        assert_eq!(one(r#", "pick": [[800, 450], [12.5, 30]]"#).unwrap()[0].pick, vec![[800., 450.], [12.5, 30.]]);
        assert!(one(r#", "pick": [[800]]"#).unwrap_err().contains("pick"));
        assert!(one(r#", "pick": 5"#).unwrap_err().contains("pick"));
        assert_eq!(one(r#", "name_at": [[10, 20]]"#).unwrap()[0].pick, vec![[10., 20.]]);
        assert!(one(r#", "name_at": [1]"#).unwrap_err().contains("name_at"));
    }

    #[test]
    fn a_tour_stills_camera_record_carries_the_transform_the_frame_drew_with() {
        let drawn = Transform::from_xyz(3., 6., 9.).looking_at(Vec3::new(3., 1., 4.), Vec3::Y);
        let cam = SeenCamera::of(&drawn, Vec3::new(3., 1., 4.), 1.0472, (2.5, 4.6), (0.9, 0.35));
        assert_eq!(cam.eye, Vec3::new(3., 6., 9.));
        assert!((cam.forward - Vec3::new(0., -5., -5.).normalize()).length() < 1e-5, "the view direction is the transform's own forward");
        let v = camera_record("route4-door", "route4", Cell(20, 6), &cam);
        let keys: Vec<&str> = v.as_object().expect("an object").keys().map(|k| k.as_str()).collect();
        for k in ["shot", "map", "cell", "eye", "target", "forward", "yaw", "pitch", "fov", "boom", "boom_requested", "eye_pitch", "eye_pitch_requested"] {
            assert!(keys.contains(&k), "the record has {k}");
        }
        assert_eq!(v["shot"], "route4-door");
        assert_eq!(v["map"], "route4");
        assert_eq!(v["cell"], serde_json::json!([20, 6]));
        assert_eq!(v["eye"], serde_json::json!([3., 6., 9.]));
        assert_eq!(v["target"], serde_json::json!([3., 1., 4.]));
        assert!((v["fov"].as_f64().unwrap() - 1.0472).abs() < 1e-4);
        // Shortened from 4.6 to 2.5 and lifted from 0.35 to 0.9: both are told, the used one and the asked one.
        assert!((v["boom"].as_f64().unwrap() - 2.5).abs() < 1e-6);
        assert!((v["boom_requested"].as_f64().unwrap() - 4.6).abs() < 1e-6);
        assert!((v["eye_pitch"].as_f64().unwrap() - 0.9).abs() < 1e-6 && (v["eye_pitch_requested"].as_f64().unwrap() - 0.35).abs() < 1e-6);
        // Looking along -z and 45 degrees down: yaw is atan2(0, -1) = pi, pitch is -pi/4.
        assert!((v["yaw"].as_f64().unwrap().abs() - std::f64::consts::PI).abs() < 1e-5);
        assert!((v["pitch"].as_f64().unwrap() + std::f64::consts::FRAC_PI_4).abs() < 1e-5);
    }
}
