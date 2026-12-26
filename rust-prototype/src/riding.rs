//! Riding a Pokemon in the field (design 0.13.0 RD-2 to RD-5, RD-8; step R6): FireRed's bicycle rules for Let's Go's look.
//!
//! FireRed's own lines this stands on (all read at the pinned decomp):
//! - bike.c GetOnOffBike: the BICYCLE (or the RIDE entry) toggles the avatar between on foot and on the bike; the bike song
//!   starts only where Overworld_MusicCanOverrideMapMusic allows (not Victory Road, Route 23, the Indigo Plateau);
//! - item_use.c FieldUseFunc_Bike: allowed only where the map's header says `allow_cycling` (Overworld_IsBikingAllowed) and
//!   the tile does not forbid it (IsBikingDisallowedByPlayer: MB_RUNNING_DISALLOWED); otherwise "OAK: {PLAYER}! This isn't
//!   the time to use that!" (gText_OakForbidsUseOfItemHere);
//! - overworld.c GetAdjustedInitialTransitionFlags: a warp into a map that does not allow cycling puts the player on foot;
//! - bike.c BikeTransition_MoveDirection: the bike moves with PlayerWalkFast (MOVE_SPEED_FAST_2, six ticks a tile), a ledge is
//!   jumped as on foot (PlayerJumpLedge);
//! - wild_encounter.c DoWildEncounterRateTest: the encounter rate is 80 percent while on the bike (encounter.rs `cycling`);
//! - a battle leaves the avatar's flags alone, so he is on the bike again after it: the mount stays set through a battle and
//!   is only not drawn there;
//! - a script's applymovement on the player keeps the bike flags: only some scripts (ForcePlayerOntoBike, surfing, stairs)
//!   change them, so a scripted walk does not get him off here either;
//! - bike.c BikeInputHandler_Normal and _Turning: an input that differs from the way he faces, while he is not moving, turns him
//!   (BikeTransition_TurnDirection = PlayerFaceDirection: one frame) and the next frame he moves; an input while he is moving
//!   moves him at once in that direction;
//! - the avatar's state (on the bike) is kept in the save (the owner's ruling for 0.13.0): the mount is saved with the Pokemon's\n//!   own identity (slot, kind, personality), and a load puts him on it only while that Pokemon is still in that slot and has not\n//!   fainted (still_ridden, RD-8), and the map allows cycling; else on foot;
//! - item_use.c FieldUseFunc_Bike: while FLAG_SYS_ON_CYCLING_ROAD is set the bike cannot be got off: gText_CantDismountBike
//!   ("You can't dismount your BIKE here."), `cant_dismount`; the road's pull-down tiles are Game::slope_step (lib.rs);
//! - NOT built here, said plainly: the rails (MetatileBehavior_IsVerticalRail and the rest) that give the same line.
//! The speed a kind moves at comes from the ride-walk speed its pack carries (riding.json's one line, `fast_line_mps`).
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Rules {
    fast_line_mps: f32,
    bicycle_ticks: u8,
    run_ticks: u8,
    no_song_sections: Vec<String>,
}

fn rules() -> &'static Rules {
    static RULES: std::sync::OnceLock<Rules> = std::sync::OnceLock::new();
    RULES.get_or_init(|| serde_json::from_str(include_str!("../riding.json")).expect("riding.json"))
}

/// The Pokemon the player is riding (the avatar's state in FireRed's terms: the bike's flag), as the party Pokemon itself: the slot
/// it stands in and its personality (`pid`), so a reorder, a faint or a release ends the ride (`still_ridden`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mount {
    /// The kind's species number (FireRed's).
    pub species: u16,
    /// It moves at FireRed's bicycle speed (else at the run's).
    pub fast: bool,
    /// The party slot it stands in and its personality value (the Pokemon's own identity).
    pub slot: u8,
    pub pid: u32,
}

impl Mount {
    /// A mount of `species` in party slot `slot` with personality `pid`, whose ride-walk speed (metres a second at the size it was
    /// made, from the importer) is `speed_mps`.
    pub fn new(species: u16, speed_mps: f32, slot: usize, pid: u32) -> Self {
        Self { species, fast: speed_mps.is_finite() && speed_mps >= rules().fast_line_mps, slot: u8::try_from(slot).unwrap_or(u8::MAX), pid }
    }
    /// The BICYCLE itself (RD-7: with no Pokemon to ride he rides the bicycle Let's Go's Bike Shop shows): species 0 and no slot,
    /// at FireRed's bicycle speed whatever the speed the files give it.
    pub fn bicycle() -> Self {
        Self { species: Self::BICYCLE, fast: true, slot: u8::MAX, pid: 0 }
    }
    /// The species number the bicycle goes by (no Pokemon has it); RED's riding motions on it are Ride0000Idle and Ride0000Walk.
    pub const BICYCLE: u16 = 0;
    /// Ticks a tile takes: six at the bicycle's speed, eight at the run's.
    pub fn ticks_per_tile(self) -> u8 {
        if self.fast { rules().bicycle_ticks } else { rules().run_ticks }
    }
    /// He is still on this one: the Pokemon in that slot is the same one (its personality and kind) and has not fainted. The
    /// bicycle belongs to no party slot: he stays on it.
    pub fn still_ridden(self, party: &[(u16, u32, u16)]) -> bool {
        self.species == Self::BICYCLE
            || party.get(usize::from(self.slot)).is_some_and(|&(species, pid, hp)| species == self.species && pid == self.pid && hp > 0)
    }
}

/// FLAG_SYS_ON_CYCLING_ROAD (include/constants/flags.h: SYS_FLAGS + 0x30): set by the Cycling Road's maps, cleared at its gates.
pub const FLAG_SYS_ON_CYCLING_ROAD: u16 = 0x830;
/// gText_CantDismountBike (strings.c 189).
pub const CANT_DISMOUNT: &str = "You can't dismount your BIKE here.";
/// FieldUseFunc_Bike (item_use.c 254-266): on the Cycling Road a rider cannot get off, whatever asks (the BICYCLE, a card's GET OFF, the
/// ride button); `on_road` is the flag. Nothing is said while a script runs or a line is up (the field's controls are locked then).
pub fn cant_dismount(on_road: bool, mounted: bool, busy: bool) -> bool {
    on_road && mounted && !busy
}

/// What a tile does to a bike (FieldUseFunc_Bike and GetBikeCollisionAt as one table): MB_RUNNING_DISALLOWED forbids riding on it
/// (MetatileBehaviorForbidsBiking: impassable for the bike, and no getting on there), MB_CRACKED_ICE is ridden onto whatever
/// else stands in the way (the bike's collision answers COLLISION_COUNT there); every other tile is as for walking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BikeTile {
    Plain,
    Forbidden,
    Passes,
}

/// metatile_behaviors.h: MB_RUNNING_DISALLOWED and MB_CRACKED_ICE.
pub const MB_RUNNING_DISALLOWED: u16 = 0x0A;
pub const MB_CRACKED_ICE: u16 = 0x27;

pub fn bike_tile(behavior: u16) -> BikeTile {
    match behavior {
        MB_RUNNING_DISALLOWED => BikeTile::Forbidden,
        MB_CRACKED_ICE => BikeTile::Passes,
        _ => BikeTile::Plain,
    }
}

/// The song FireRed plays on the bike may not replace the map's in these region sections (Overworld_MusicCanOverrideMapMusic:
/// MAPSEC_KANTO_VICTORY_ROAD, MAPSEC_ROUTE_23, MAPSEC_INDIGO_PLATEAU), read from the map's own `region_map_section`.
pub fn bike_song_allowed(region_section: &str) -> bool {
    !rules().no_song_sections.iter().any(|m| m == region_section)
}

/// Whether RED is drawn on his mount: not once a battle has put the field away (it starts with RED off and the mount away; FireRed's
/// avatar flags are untouched by a battle, so he is on again after it, with no further step). While the battle's opening is still
/// drawn over the field he rides on.
pub fn rider_shown(mounted: bool, field_away: bool) -> bool {
    mounted && !field_away
}

/// The ride button (D-565, the owner: "make the text and function only ride"): Y reads RIDE and does only that. A press answers when it is let
/// go; a press that begins while the field does not take keys (a script, a line, a screen), or that the field stops taking mid-press, answers
/// nothing at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Tap,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Button {
    /// Up.
    #[default]
    Up,
    /// Down, answer still to come.
    Down,
    /// Down, and already refused: nothing more until it is let go.
    Spent,
}

impl Button {
    /// One frame: whether the button is `down` and whether the field `free`ly takes keys.
    pub fn update(&mut self, down: bool, free: bool) -> Option<Press> {
        match (*self, down) {
            (Button::Up, false) | (Button::Spent, true) => None,
            (Button::Up, true) => {
                *self = if free { Button::Down } else { Button::Spent };
                None
            }
            (Button::Spent, false) => {
                *self = Button::Up;
                None
            }
            (Button::Down, false) => {
                *self = Button::Up;
                free.then_some(Press::Tap)
            }
            (Button::Down, true) => {
                if !free {
                    *self = Button::Spent;
                }
                None
            }
        }
    }
}

/// The speed line, metres a second (riding.json).
pub fn fast_line_mps() -> f32 {
    rules().fast_line_mps
}

/// The game's own camera (presentation.rs): the vertical field of view, the pitch and the longest boom, and what a ridden mount may
/// ask of it.
pub const CAMERA_FOV: f32 = 60. * std::f32::consts::PI / 180.;
/// The one angle the camera looks down at, outdoors and in rooms, until the player turns it (radians; 0.42 is 24 degrees). Ours: Let's
/// Go's files give no camera angle. An angle measured from footage goes here and nowhere else.
pub const CAMERA_PITCH: f32 = 0.42;
/// Let's Go's camera on a made zone (D-1551; measured from its pictures): the lens, and how far down it looks and from how far, in the
/// open air and in a room (a stand-in until each room has its own: the Center 15 degrees, a bedroom 26.5, the lab 30). The player's turn
/// from CAMERA_PITCH is kept on top.
pub const CAMERA_FOV_MADE: f32 = 34.5 * std::f32::consts::PI / 180.;
pub const CAMERA_PITCH_OUT: f32 = 32. * std::f32::consts::PI / 180.;
pub const CAMERA_PITCH_ROOM: f32 = 26. * std::f32::consts::PI / 180.;
pub const CAMERA_BOOM_OUT: f32 = 10.5;
pub const CAMERA_BOOM_ROOM: f32 = 6.;
/// How Let's Go's camera looks at a kind of place: how far down (radians), from how far (cells) and through what lens (radians).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub pitch: f32,
    pub boom: f32,
    pub fov: f32,
    /// Measured from Let's Go's pictures of this kind of place: it stands as measured, and no cell it hides raises it.
    pub measured: bool,
}
const OUT_OF_DOORS: View = View { pitch: CAMERA_PITCH_OUT, boom: CAMERA_BOOM_OUT, fov: CAMERA_FOV_MADE, measured: false };
const IN_A_ROOM: View = View { pitch: CAMERA_PITCH_ROOM, boom: CAMERA_BOOM_ROOM, fov: CAMERA_FOV_MADE, measured: false };
/// The rooms Let's Go's camera is measured in: a house (the bedroom), a Pokemon Center, Oak's lab, a gym.
const IN_A_HOUSE: View = View { measured: true, ..IN_A_ROOM };
const IN_A_CENTER: View = View { pitch: 15. * std::f32::consts::PI / 180., boom: 5.5, fov: CAMERA_FOV_MADE, measured: true };
const IN_OAK_S_LAB: View = View { pitch: 30. * std::f32::consts::PI / 180., boom: 6.3, fov: CAMERA_FOV_MADE, measured: true };
const IN_A_GYM: View = View { pitch: 30. * std::f32::consts::PI / 180., boom: 8.5, fov: CAMERA_FOV_MADE, measured: true };
/// Rocket Hideout's and Silph Co.'s floors, measured from five of Let's Go's own pictures of them (floor grid and wall uprights: 48
/// degrees, within 2; 9 cells, within 1; the usual lens).
const MAZE_OR_OFFICE: View = View { pitch: 48. * std::f32::consts::PI / 180., boom: 9., fov: CAMERA_FOV_MADE, measured: true };
/// The Mansion's floors, from Let's Go's own picture of the first (the carpet's edges and the two pillars' uprights: 50 degrees,
/// within 5; 10 cells, within 1).
const THE_MANSION: View = View { pitch: 50. * std::f32::consts::PI / 180., boom: 10., fov: CAMERA_FOV_MADE, measured: true };
/// A cave, from Let's Go's own two pictures of Mt. Moon (45 and 47 degrees, 11 cells) and a photograph of one in play (40 to 47).
const IN_A_CAVE: View = View { pitch: 46. * std::f32::consts::PI / 180., boom: 11., fov: CAMERA_FOV_MADE, measured: true };
/// The places measured to be seen otherwise than their kind. A row is added when a measurement confirms it, never before (the forest
/// measures as out of doors).
const PLACES: &[(&str, View)] = &[("pokemon_mansion_", THE_MANSION), ("rocket_hideout_", MAZE_OR_OFFICE), ("silph_co_", MAZE_OR_OFFICE), ("cerulean_gym", View { pitch: 34.5 * std::f32::consts::PI / 180., boom: 11.4, fov: CAMERA_FOV_MADE, measured: true }), ("vermilion_gym", View { pitch: 20. * std::f32::consts::PI / 180., boom: 6.9, fov: CAMERA_FOV_MADE, measured: true }), ("ssanne_deck", View { pitch: 48. * std::f32::consts::PI / 180., boom: 13.7, fov: CAMERA_FOV_MADE, measured: true }), ("ssanne_1f_corridor", View { pitch: 20. * std::f32::consts::PI / 180., boom: 6.9, fov: CAMERA_FOV_MADE, measured: true })];
/// The view of the place `place`; `made`: None on the old maps, else whether the zone is a room.
pub fn view_of(place: &str, made: Option<bool>) -> Option<View> {
    let room = made?;
    let kind = match place {
        _ if !room => OUT_OF_DOORS,
        "home" | "rival_home" | "bedroom" => IN_A_HOUSE,
        "lab" => IN_OAK_S_LAB,
        _ if place.contains("_house") => IN_A_HOUSE,
        _ if place.ends_with("_center") => IN_A_CENTER,
        _ if place.ends_with("_gym") => IN_A_GYM,
        _ => IN_A_ROOM,
    };
    // (an id that ends in `_` stands for every place of that building)
    Some(PLACES.iter().find(|(id, _)| *id == place || id.ends_with('_') && place.starts_with(id)).map_or(kind, |(_, view)| *view))
}
/// `view_of`, for a place that may be a cave (`underground`: its map is MAP_TYPE_UNDERGROUND).
pub fn view_on(place: &str, made: Option<bool>, underground: bool) -> Option<View> {
    let row = view_of(place, made);
    if underground && row == Some(OUT_OF_DOORS) { Some(IN_A_CAVE) } else { row }
}
/// One of Let's Go's own cameras of a part of a place (a zone's `cameras`, world/FORM.md): while the player's cell is in `area`
/// [x0, z0, x1, z1], the eye stands `eye` from the player's feet
/// and looks at the point `look` [up, south] from them.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub struct PlaceCamera {
    #[serde(rename = "box")]
    pub area: [f32; 4],
    pub eye: [f32; 3],
    pub look: [f32; 2],
    pub fov: f32,
    /// The eye and the point looked at from there at the box's north end, where Let's Go slides between two (its kind 2 box).
    #[serde(default)]
    pub north: Option<CameraEnd>,
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub struct CameraEnd {
    pub eye: [f32; 3],
    pub look: [f32; 2],
}
impl PlaceCamera {
    /// The camera at the height `z` of the map (cells, southward): a box of two eyes gives its own at the south end, the second at the
    /// north end and between them what lies between.
    pub fn seen(&self, z: f32) -> PlaceCamera {
        let Some(north) = self.north else { return *self };
        let part = ((self.area[3] - z) / (self.area[3] - self.area[1]).max(f32::EPSILON)).clamp(0., 1.);
        let mix = |a: f32, b: f32| a + (b - a) * part;
        PlaceCamera { eye: std::array::from_fn(|i| mix(self.eye[i], north.eye[i])), look: std::array::from_fn(|i| mix(self.look[i], north.look[i])), ..*self }
    }
    pub fn view(&self) -> View {
        // The file's eye is measured from the player's feet, as `look` is: from the point looked at it is nearer by that much.
        let [x, y, z] = self.eye;
        let (y, z) = (y - self.look[0], z - self.look[1]);
        View { pitch: y.atan2(x.hypot(z)), boom: x.hypot(y).hypot(z), fov: self.fov.to_radians(), measured: true }
    }
}
/// The camera in force on `cell`: the box that holds the cell's middle, the smallest where two do.
pub fn camera_in(cameras: &[PlaceCamera], cell: crate::Cell) -> Option<&PlaceCamera> {
    let (x, z) = (cell.0 as f32 + 0.5, cell.1 as f32 + 0.5);
    let size = |c: &&PlaceCamera| (c.area[2] - c.area[0]) * (c.area[3] - c.area[1]);
    cameras.iter().filter(|c| c.area[0] <= x && x <= c.area[2] && c.area[1] <= z && z <= c.area[3]).min_by(|a, b| size(a).total_cmp(&size(b)))
}
/// The angle the camera looks down at, the player's own being `pitch`; `view`: None on the old maps.
pub fn camera_pitch(pitch: f32, view: Option<View>) -> f32 {
    view.map_or(pitch, |view| pitch + (view.pitch - CAMERA_PITCH))
}
/// The longest boom, ours being `boom` (a tall mount's is longer).
pub fn camera_boom(boom: f32, view: Option<View>) -> f32 {
    view.map_or(boom, |view| boom + (view.boom - CAMERA_BOOM))
}
/// The lens.
pub fn camera_fov(view: Option<View>) -> f32 {
    view.map_or(CAMERA_FOV, |view| view.fov)
}
pub const CAMERA_BOOM: f32 = 4.6;
/// How far the player may turn the camera to either side of Let's Go's own direction on a made zone (D-1557): past it the world's end
/// comes into view. A stand-in until pictures at 30, 45 and 60 degrees set it.
pub const MADE_TURN_ARC: f32 = 45. * std::f32::consts::PI / 180.;
/// How long after the player's last turn the camera starts back (a mouse rests between two moves).
pub const MADE_TURN_REST: f32 = 0.6;
/// The camera's turn on a made zone, `quiet` seconds after the player last turned it, `dt` after the frame before.
pub fn made_turn(angle: f32, quiet: f32, dt: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let near = if angle.abs() <= PI { angle } else { (angle + PI).rem_euclid(TAU) - PI };
    let held = near.clamp(-MADE_TURN_ARC, MADE_TURN_ARC);
    if quiet < MADE_TURN_REST {
        return held;
    }
    let back = held * (-4. * dt).exp();
    if back.abs() < 0.005 { 0. } else { back }
}
/// What Let's Go's own view out of doors takes in at its far edge, in cells: this far to either side of the player and this far ahead of
/// him (OUT_OF_DOORS on a wide screen).
pub const MADE_VIEW_SIDE: f32 = 13.9;
pub const MADE_VIEW_AHEAD: f32 = 16.6;
/// The turn held on an outdoor zone beside a side with no neighbour: `west` and `east` are the cells between the player and that side's
/// edge, none where a neighbour is drawn there. A positive angle looks to the west.
pub fn turn_to_open_sides(angle: f32, west: Option<f32>, east: Option<f32>) -> f32 {
    // The far corner of a view turned by `a` lies SIDE cos a + AHEAD sin a to the side of the player: held to SIDE + the cells inside.
    let most = |inside: Option<f32>| {
        let Some(inside) = inside else { return MADE_TURN_ARC };
        let (corner, lean) = (MADE_VIEW_SIDE.hypot(MADE_VIEW_AHEAD), MADE_VIEW_AHEAD.atan2(MADE_VIEW_SIDE));
        let reach = MADE_VIEW_SIDE + inside.max(0.);
        if reach >= corner { MADE_TURN_ARC } else { (lean - (reach / corner).acos()).clamp(0., MADE_TURN_ARC) }
    };
    angle.clamp(-most(east), most(west))
}
/// The same on a place out of doors `width` cells wide, the player `x` cells from its west edge; `joined`: the directions of its
/// connections.
pub fn turn_beside_edges<'a>(angle: f32, joined: impl Iterator<Item = &'a str>, x: f32, width: usize) -> f32 {
    let (mut west, mut east) = (Some(x), Some(width.saturating_sub(1) as f32 - x));
    for direction in joined {
        match direction {
            "left" => west = None,
            "right" => east = None,
            _ => {}
        }
    }
    turn_to_open_sides(angle, west, east)
}
/// The camera's look-at point above the player's feet on foot (presentation.rs), metres.
pub const CAMERA_TARGET: f32 = 1.15;
/// The heights over the floor a line to the eye is drawn from to say how much of RED shows: his middle, the point looked at, his
/// cap's top. The maker reads the same three (dress.json `views.lines`).
pub const RED_LINES: [f32; 3] = [0.6, CAMERA_TARGET, 1.47];
/// RED's head clears the mount's top by this much (metres), and a point must be inside this share of the half view (the margin).
pub const HEAD_ABOVE_TOP_M: f32 = 0.3;
pub const VIEW_SHARE: f32 = 0.9;

/// How far above its axis a point `dy` above the target shows in a view whose eye stands `boom` from the target at `pitch`.
fn angle_of(dy: f32, boom: f32, pitch: f32) -> f32 {
    let along = boom - dy * pitch.sin();
    let across = dy * pitch.cos();
    across.abs().atan2(along)
}

/// The camera's look-at height above the feet and its boom for a rider whose mount tops out at `top_m` (the ride pose's highest
/// point at the size it is drawn): one rule for every mount. On foot (`top_m` 0) it is the game's own (1.15, 4.6). Else the target
/// is the middle of RED and his mount and the boom is the shortest, from the game's own 4.6 outward, that keeps the mount's feet and
/// RED's head (HEAD_ABOVE_TOP_M over the top) inside VIEW_SHARE of the half view at the game's own pitch.
pub fn framing(top_m: f32) -> (f32, f32) {
    if !top_m.is_finite() || top_m <= 0. {
        return (CAMERA_TARGET, CAMERA_BOOM);
    }
    let head = top_m + HEAD_ABOVE_TOP_M;
    let target = CAMERA_TARGET.max(head / 2.);
    let half = CAMERA_FOV / 2. * VIEW_SHARE;
    let mut boom = CAMERA_BOOM;
    while boom < 60. && (angle_of(head - target, boom, CAMERA_PITCH) > half || angle_of(-target, boom, CAMERA_PITCH) > half) {
        boom += 0.1;
    }
    (target, boom)
}

#[cfg(test)]
mod tests {
    /// A box's `eye` is measured from the player's feet, as its `look` is: the angle and the distance are those from the eye to the point
    /// looked at. Lavender's, Fuchsia Gym's and Viridian Gym's boxes (Let's Go's own pictures give Lavender 38.6 degrees).
    #[test]
    fn a_box_s_eye_stands_from_the_player_s_feet() {
        for (eye, look, pitch, boom) in [([0.0f32, 7.95, 8.3], [1.4f32, 0.], 38.3f32, 10.57f32), ([0., 3.506, 6.469], [0.395, -3.803], 16.9, 10.73),
            ([0., 6.42, 3.012], [-5.136, -3.556], 60.4, 13.29)]
        {
            let view = super::PlaceCamera { area: [0.; 4], eye, look, fov: 35., north: None }.view();
            assert!((view.pitch.to_degrees() - pitch).abs() < 0.1 && (view.boom - boom).abs() < 0.01, "{eye:?} {look:?}: {} {}", view.pitch.to_degrees(), view.boom);
            // (the eye, from the feet, up and south: where the file puts it)
            let at = (look[0] + view.boom * view.pitch.sin(), look[1] + view.boom * view.pitch.cos());
            assert!((at.0 - eye[1]).abs() < 0.01 && (at.1 - eye[2]).abs() < 0.01, "{at:?}");
        }
    }

    #[test]
    fn a_made_cave_is_looked_down_into_more_steeply_than_the_open_air() {
        use super::{view_of, view_on, CAMERA_FOV_MADE};
        let cave = view_on("mt_moon_1f", Some(false), true).unwrap();
        assert_eq!((cave.pitch.to_degrees().round(), cave.boom, cave.fov, cave.measured), (46., 11., CAMERA_FOV_MADE, true));
        assert_eq!(view_on("route1", Some(false), false), view_of("route1", Some(false)), "the open air keeps its own");
        assert_eq!(view_on("mt_moon_1f", None, true), None, "an old map keeps the player's camera");
        assert_eq!(view_on("rocket_hideout_b1f", Some(false), true), view_of("rocket_hideout_b1f", Some(false)), "a place with a row of its own keeps it");
    }

    use super::*;

    /// The summit of Navel Rock is a cave to FireRed's map type and open to the sky: seen as out of doors.
    #[test]
    fn a_summit_under_the_sky_is_seen_as_out_of_doors() {
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let row = view_on("navel_rock_summit", Some(false), world.map("navel_rock_summit").under_rock());
        assert_eq!(row, view_of("navel_rock_summit", Some(false)));
        assert!(world.map("mt_moon_1f").under_rock(), "a cave stays a cave");
    }

    #[test]
    fn the_speed_line_sorts_kinds_into_firered_s_two_speeds() {
        // Let's Go's own ride-walk speeds: ARCANINE 8.0, MACHAMP 6.0 (on the line), STARMIE 4.2, SNORLAX 4.0.
        assert_eq!(Mount::new(59, 8.0, 0, 1).ticks_per_tile(), 6);
        assert_eq!(Mount::new(68, 6.0, 0, 1).ticks_per_tile(), 6, "at the line is fast");
        assert_eq!(Mount::new(121, 4.2, 0, 1).ticks_per_tile(), 8);
        assert_eq!(Mount::new(143, 4.0, 0, 1).ticks_per_tile(), 8);
        assert_eq!(Mount::new(1, f32::NAN, 0, 1).ticks_per_tile(), 8, "no usable speed: the run's");
    }

    /// D-565: a press answers when it is let go, however long it was held; a press that starts while the field takes no keys, or a field that
    /// stops taking them mid-press, answers nothing.
    #[test]
    fn the_ride_button_answers_a_press_when_it_is_let_go() {
        let run = |frames_down: usize, free: &dyn Fn(usize) -> bool| -> Vec<(usize, Press)> {
            let mut b = Button::default();
            let mut out = Vec::new();
            for f in 0..frames_down + 3 {
                if let Some(p) = b.update(f < frames_down, free(f)) {
                    out.push((f, p));
                }
            }
            out
        };
        assert_eq!(run(10, &|_| true), vec![(10, Press::Tap)], "answered when let go");
        assert_eq!(run(90, &|_| true), vec![(90, Press::Tap)], "a long press is the same one answer, never a second thing");
        assert!(run(40, &|_| false).is_empty(), "a press that starts while the field takes no keys answers nothing");
        assert!(run(40, &|f| f < 5).is_empty() && run(10, &|f| f < 5).is_empty(), "a script that starts mid-press ends it");
        assert!(run(1, &|_| true) == vec![(1, Press::Tap)], "even one frame down is a press");
    }

    #[test]
    fn he_is_on_the_same_pokemon_only() {
        let m = Mount::new(59, 8.0, 1, 0xBEEF);
        let party = [(25, 7, 20), (59, 0xBEEF, 30)];
        assert!(m.still_ridden(&party));
        assert!(!m.still_ridden(&[(25, 7, 20), (59, 0xBEEF, 0)]), "fainted (poison in the field)");
        assert!(!m.still_ridden(&[(59, 0xBEEF, 30), (25, 7, 20)]), "a reorder moved him");
        assert!(!m.still_ridden(&[(25, 7, 20), (59, 0xCAFE, 30)]), "another one of the kind in the slot");
        assert!(!m.still_ridden(&[(25, 7, 20)]), "released or boxed");
    }

    /// Overworld_MusicCanOverrideMapMusic (overworld.c): the sections it names are the ones riding.json lists; the C is read where the
    /// decomp is on this machine (CI and the data steps fetch it), else this check says it is skipped.
    #[test]
    fn the_bike_song_exclusions_are_the_c_s() {
        let path = std::path::Path::new("reference/pokefirered/src/overworld.c");
        let Ok(text) = std::fs::read_to_string(path) else {
            eprintln!("SKIPPED the_bike_song_exclusions_are_the_c_s: the decomp is not here");
            return;
        };
        let from = text.find("bool32 Overworld_MusicCanOverrideMapMusic").expect("the function");
        let body = &text[from..from + text[from..].find("\n}\n").unwrap()];
        let mut c: Vec<&str> = body.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_')).filter(|w| w.starts_with("MAPSEC_")).collect();
        c.sort_unstable();
        let mut ours: Vec<&str> = rules().no_song_sections.iter().map(String::as_str).collect();
        ours.sort_unstable();
        assert_eq!(c, ours);
        for section in &c {
            assert!(!bike_song_allowed(section));
        }
        assert!(bike_song_allowed("MAPSEC_ROUTE_1"));
    }

    #[test]
    fn the_bike_s_tiles_are_firered_s() {
        assert_eq!(bike_tile(0x0A), BikeTile::Forbidden);
        assert_eq!(bike_tile(0x27), BikeTile::Passes);
        assert_eq!(bike_tile(0x02), BikeTile::Plain);
    }

    /// Every land rider the made files give (the measured tops of their ride poses at the size they are made, metres: the facts file
    /// research/ride-motions-facts) keeps RED's head and the mount's feet inside the view at the game's own pitch, with the margin
    /// stated above (HEAD_ABOVE_TOP_M over the top, inside VIEW_SHARE of the half view), by one function.
    #[test]
    fn the_camera_keeps_red_in_view_on_every_land_rider() {
        let tops = [("CHARIZARD", 2.29), ("PERSIAN", 0.99), ("ARCANINE", 2.02), ("MACHAMP", 1.52), ("RAPIDASH", 1.82), ("DODRIO", 1.81), ("HAUNTER", 2.18),
            ("ONIX", 5.08), ("RHYHORN", 1.0), ("RHYDON", 1.85), ("KANGASKHAN", 2.26), ("STARMIE", 1.16), ("TAUROS", 1.45), ("AERODACTYL", 2.93),
            ("SNORLAX", 2.03), ("DRAGONITE", 2.6)];
        for (name, top) in tops {
            let (target, boom) = framing(top);
            let half = CAMERA_FOV / 2.;
            assert!(angle_of(top + HEAD_ABOVE_TOP_M - target, boom, CAMERA_PITCH) <= half * VIEW_SHARE + 1e-4, "{name}: head");
            assert!(angle_of(-target, boom, CAMERA_PITCH) <= half * VIEW_SHARE + 1e-4, "{name}: feet");
            assert!(boom >= CAMERA_BOOM && boom < 40., "{name}: boom {boom}");
        }
        assert_eq!(framing(0.), (CAMERA_TARGET, CAMERA_BOOM), "on foot the game's own");
        assert!(framing(5.08).1 > framing(2.02).1, "a taller mount stands the eye further off");
    }
}

#[cfg(test)]
mod turn_tests {
    use super::*;

    /// On a made zone the camera turns no further than the arc either side of Let's Go's direction, and comes back when let go.
    #[test]
    fn a_side_with_no_neighbour_is_one_with_no_left_or_right_connection() {
        let arc = MADE_TURN_ARC;
        // Pallet: neighbours above and below only, 21 cells wide.
        let joined = ["up", "down"];
        assert_eq!(turn_beside_edges(arc, joined.into_iter(), 0., 21), 0., "the west edge is bare");
        assert_eq!(turn_beside_edges(-arc, joined.into_iter(), 20., 21), 0., "and the east one");
        assert_eq!(turn_beside_edges(arc, ["left"].into_iter(), 0., 21), arc);
        assert_eq!(turn_beside_edges(-arc, ["right"].into_iter(), 20., 21), -arc);
    }

    #[test]
    fn a_turn_toward_a_side_with_no_neighbour_narrows_at_that_edge() {
        let arc = MADE_TURN_ARC;
        // At the edge itself no turn toward it: the view reaches no further past the zone than Let's Go's own does.
        assert_eq!(turn_to_open_sides(arc, Some(0.), None), 0.);
        assert_eq!(turn_to_open_sides(-arc, None, Some(0.)), 0.);
        // Turning away from that edge is whole, and so is a side a neighbour is drawn on.
        assert_eq!(turn_to_open_sides(-arc, Some(0.), None), -arc);
        assert_eq!(turn_to_open_sides(arc, None, Some(0.)), arc);
        assert_eq!(turn_to_open_sides(arc, None, None), arc);
        // It widens with the distance from the edge and is the whole arc ten cells in.
        let (near, far) = (turn_to_open_sides(arc, Some(3.), None), turn_to_open_sides(arc, Some(6.), None));
        assert!(near > 0. && far > near && far < arc, "{near} {far}");
        assert_eq!(turn_to_open_sides(arc, Some(10.), Some(10.)), arc);
        // The far corner of the view is then as far past the edge as Let's Go's own from the edge cell, no more.
        for inside in [1., 3., 5.] {
            let a = turn_to_open_sides(arc, Some(inside), None);
            let reach = MADE_VIEW_SIDE * a.cos() + MADE_VIEW_AHEAD * a.sin();
            assert!((reach - inside - MADE_VIEW_SIDE).abs() < 0.01, "{inside}: {reach}");
        }
    }

    #[test]
    fn a_made_zone_s_camera_turns_within_the_arc_and_eases_back() {
        let turned = |a: f32| made_turn(a, 0., 1. / 60.);
        assert_eq!(turned(0.3), 0.3, "within the arc it is the player's");
        assert_eq!(turned(2.), MADE_TURN_ARC);
        assert_eq!(turned(-2.), -MADE_TURN_ARC);
        // Turned whole rounds on an old map, it is taken the near way about.
        assert!((turned(std::f32::consts::TAU + 0.3) - 0.3).abs() < 1e-5);
        let mut a = 0.7;
        for i in 0..600 {
            let next = made_turn(a, MADE_TURN_REST + i as f32 / 60., 1. / 60.);
            assert!(next.abs() <= a.abs() && next >= 0., "it goes back and never past");
            a = next;
        }
        assert_eq!(a, 0.);
    }
}

#[cfg(test)]
mod room_view_tests {
    use super::*;

    /// Let's Go's camera in Rocket Hideout and Silph Co. is measured from its pictures: 48 degrees down from 9 cells; a house's from 26
    /// and 6.
    /// Each gym is seen as its own Let's Go picture is, where one is held at full size with a floor to read; a gym with none takes the
    /// middle of those. A thumbnail's reading is no measurement.
    #[test]
    fn a_gym_is_seen_from_its_own_let_s_go_picture_or_the_gyms_middle_one() {
        // (gym, degrees down, cells from the player): the picture read
        let read: [(&str, f32, f32); 3] = [
            ("pewter_gym", 30., 8.5),      // serebii's 31-gym: the two side walls
            ("cerulean_gym", 34.5, 11.4),  // serebii's 32-gym: the pool's tiles
            ("vermilion_gym", 20., 6.9),   // the official site's gym picture and serebii's 33-gym, the floor's tiles: they agree
        ];
        let middle = |of: fn(&(&str, f32, f32)) -> f32| {
            let mut all = read.iter().map(of).collect::<Vec<_>>();
            all.sort_by(f32::total_cmp);
            all[all.len() / 2]
        };
        let none = ["celadon_gym", "fuchsia_gym", "saffron_gym", "cinnabar_gym", "viridian_gym"].map(|gym| (gym, middle(|r| r.1), middle(|r| r.2)));
        for (gym, degrees, cells) in read.into_iter().chain(none) {
            let view = view_of(gym, Some(true)).unwrap();
            assert!((view.pitch.to_degrees() - degrees).abs() < 0.01, "{gym}: {} degrees", view.pitch.to_degrees());
            assert_eq!((view.boom, view.measured), (cells, true), "{gym}");
        }
        assert_eq!(view_of("viridian_gym", Some(false)), view_of("route1", Some(false)), "a gym's row is for rooms");
    }

    /// The ship goes by place, not by kind: Let's Go's picture of her first corridor looks down 20 degrees from 7 cells (carpet edges
    /// and the hand rail), her deck 48.
    #[test]
    fn the_ship_s_first_corridor_is_seen_from_let_s_go_s_own_camera_there() {
        let seen = view_of("ssanne_1f_corridor", Some(true)).unwrap();
        assert!((seen.pitch.to_degrees() - 20.).abs() < 0.01, "{} degrees", seen.pitch.to_degrees());
        assert_eq!((seen.boom, seen.measured), (6.9, true));
    }

    #[test]
    fn the_mansion_is_seen_from_let_s_go_s_own_camera_there() {
        let seen = |place: &str| view_of(place, Some(true)).map(|v| (v.pitch.to_degrees().round(), v.boom, v.measured));
        for place in ["pokemon_mansion_1f", "pokemon_mansion_2f", "pokemon_mansion_3f", "pokemon_mansion_b1f"] {
            assert_eq!(seen(place), Some((50., 10., true)), "{place}");
        }
    }

    #[test]
    fn the_hideout_and_silph_are_seen_from_let_s_go_s_steep_far_camera() {
        let seen = |place: &str| view_of(place, Some(true)).map(|v| (v.pitch.to_degrees().round(), v.boom, v.measured));
        for place in ["rocket_hideout_b1f", "rocket_hideout_b4f", "rocket_hideout_elevator", "silph_co_1f", "silph_co_11f"] {
            assert_eq!(seen(place), Some((48., 9., true)), "{place}");
        }
        for place in ["home", "bedroom", "rival_home", "viridian_house", "pewter_house1"] {
            assert_eq!(seen(place), Some((26., 6., true)), "{place}");
        }
        assert_eq!((seen("viridian_center"), seen("lab")), (Some((15., 5.5, true)), Some((30., 6.3, true))));
        // Not measured: the stand-in, which a hidden cell may raise. (The Mansion left this list when its picture was read.)
        for place in ["celadon_condo_1f", "viridian_center_2f", "rocket_warehouse"] {
            assert_eq!(seen(place), Some((26., 6., false)), "{place}");
        }
        assert_eq!(view_of("viridian_center", Some(false)), view_of("route1", Some(false)), "a room's row is for rooms");
    }
}
