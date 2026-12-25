//! Bill's teleporter scene in the Sea Cottage on Route 25 (0.12.0): the four specials FireRed's script
//! (data/maps/Route25_SeaCottage/scripts.inc) calls, the machines' lights and door, the cable's travelling light and the
//! camera object, as pure rules. teleporter_screen.rs draws them; field_screen.rs runs the specials.
//!
//! FireRed's own frames (src/special_field_anim.c, in sixtieths of a second):
//! - `AnimateTeleporterHousing` (Task_DrawTeleporterHousing): the machine named by VAR_0x8004 (0 the right one, 1 the left)
//!   draws, every 16 frames, a yellow lamp over a half-glowing door and then a red lamp over a fully glowing one, 13 times
//!   (13 states, 0 to 12, an even one yellow), and in the frame the 13th state ends it draws the green lamp and the plain
//!   door again and the task ends: 207 frames in all.
//! - `AnimateTeleporterCable` (Task_DrawTeleporterCable): a ball runs along the cable's four cells from the right machine
//!   to the left one, 4 frames on each, the cell it leaves drawn as plain cable again; it is gone at frame 16.
//! - `SpawnCameraObject` / `RemoveCameraObject` (field_specials.c): an invisible object appears on the player's cell and the
//!   camera follows it; the script walks it (Movement_CameraPanToTeleporters, ...PanBackFromTeleporters); at the end the
//!   camera follows the player again and the object goes.
//! - `opendoor` / `closedoor` on the teleporter's door (field_door.c: METATILE_SeaCottage_Teleporter_Door, a sliding
//!   door, SE_SLIDING_DOOR): four pictures of 5 frames, 20 frames to open or close.
//!
//! Where the lights and the door are is read from the map's own metatiles (the machine's green lamp, the door two
//! cells below it, the cable's top and bottom pieces), never listed: FireRed finds them from the cell the player stands
//! on at the computer (PlayerGetDestCoords + 6 / -1 / 4, -5): a test holds the two to each other. A room built later from
//! other pieces draws the same looks on its own pieces by the same cells.
use crate::actors::{Actors, Object};
use crate::{Cell, Map};

/// FireRed's LOCALID_CAMERA (include/constants/event_objects.h).
pub const LOCALID_CAMERA: u16 = 127;

/// The teleporter's metatiles (include/constants/metatile_labels.h, METATILE_SeaCottage_Teleporter_*).
pub mod metatile {
    pub const LIGHT_GREEN: u16 = 0x28a;
    pub const LIGHT_YELLOW: u16 = 0x2b5;
    pub const LIGHT_RED: u16 = 0x2b6;
    pub const DOOR: u16 = 0x296;
    pub const DOOR_HALF_GLOWING: u16 = 0x2b7;
    pub const DOOR_FULL_GLOWING: u16 = 0x2b8;
    pub const CABLE_TOP: u16 = 0x285;
    pub const CABLE_BOTTOM: u16 = 0x2b4;
    pub const CABLE_BALL_TOP: u16 = 0x2b9;
    pub const CABLE_BALL_BOTTOM: u16 = 0x2ba;
}

/// A task step is 16 frames; the housing task ends when its state reaches 13 (Task_DrawTeleporterHousing).
pub const HOUSING_STEP: u32 = 16;
pub const HOUSING_STATES: u32 = 13;
/// The frame the housing task draws its last look (the green lamp and the plain door) and ends: 13 * 16 - 1.
pub const HOUSING_FRAMES: u32 = HOUSING_STATES * HOUSING_STEP - 1;
/// The cable's ball stays on a cell 4 frames, over 4 cells; the task ends at frame 16 (Task_DrawTeleporterCable).
pub const CABLE_STEP: u32 = 4;
pub const CABLE_CELLS: usize = 4;
pub const CABLE_FRAMES: u32 = CABLE_STEP * CABLE_CELLS as u32;
/// A door's four pictures last 4 frames and a counter tick each (AnimateDoorFrame: 5 ticks), 20 frames in all.
pub const DOOR_PICTURE: u32 = 5;
pub const DOOR_FRAMES: u32 = 4 * DOOR_PICTURE;
/// What BILL's way out takes from the exit door's opening to his step out of the machine (Route25_SeaCottage_EventScript_RunCellSeparator:
/// `waitdooranim`, `delay 50`, one `walk_down`).
const EXIT_FRAMES: u32 = DOOR_FRAMES + 66;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lamp {
    Green,
    Yellow,
    Red,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorGlow {
    Plain,
    Half,
    Full,
}
impl Lamp {
    /// The metatile FireRed draws for this look.
    pub fn metatile(self) -> u16 {
        match self {
            Lamp::Green => metatile::LIGHT_GREEN,
            Lamp::Yellow => metatile::LIGHT_YELLOW,
            Lamp::Red => metatile::LIGHT_RED,
        }
    }
    pub fn bit(self) -> u8 {
        1 << self as u8
    }
}
impl DoorGlow {
    pub fn metatile(self) -> u16 {
        match self {
            DoorGlow::Plain => metatile::DOOR,
            DoorGlow::Half => metatile::DOOR_HALF_GLOWING,
            DoorGlow::Full => metatile::DOOR_FULL_GLOWING,
        }
    }
    /// How strongly it glows, 0 to 1.
    pub fn level(self) -> f32 {
        match self {
            DoorGlow::Plain => 0.,
            DoorGlow::Half => 0.5,
            DoorGlow::Full => 1.,
        }
    }
    pub fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// What a machine's housing shows at `frame` of its task: the yellow lamp over the half-glowing door on an even state,
/// the red one over the full glow on an odd one, the green lamp over the plain door once the task has ended.
pub fn housing_look(frame: u32) -> (Lamp, DoorGlow) {
    if frame >= HOUSING_FRAMES {
        return (Lamp::Green, DoorGlow::Plain);
    }
    if (frame / HOUSING_STEP) % 2 == 0 {
        (Lamp::Yellow, DoorGlow::Half)
    } else {
        (Lamp::Red, DoorGlow::Full)
    }
}

/// Which of the cable's cells the ball is on at `frame` of its task (0 is the cell by the right machine); None once it is gone.
pub fn cable_ball(frame: u32) -> Option<usize> {
    (frame < CABLE_FRAMES).then(|| (frame / CABLE_STEP) as usize)
}

/// A door's openness (0 shut, 1 open) `frame` frames into its animation: the pictures at 0, 1/3, 2/3 and 1 (the closing
/// ones run the other way), the last one kept.
pub fn door_openness(opening: bool, frame: u32) -> f32 {
    let picture = (frame / DOOR_PICTURE).min(3) as f32 / 3.;
    if opening { picture } else { 1. - picture }
}

/// One machine: its lamp's cell and its door's cell (two cells below the lamp).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Machine {
    pub light: Cell,
    pub door: Cell,
}
/// The cottage's two machines and the cable between them, found by the map's metatiles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Machines {
    /// VAR_0x8004 = 0 of AnimateTeleporterHousing: the machine Bill the Pokemon walks into.
    pub right: Machine,
    /// VAR_0x8004 = 1: the machine Bill comes out of.
    pub left: Machine,
    /// The cable's cells from the right machine to the left one (the top piece's cell; the bottom piece is the cell below).
    pub cable: Vec<Cell>,
}

fn mid(map: &Map, c: Cell) -> u16 {
    if map.in_bounds(c) { map.cell(c) & 0x3ff } else { u16::MAX }
}

impl Machines {
    /// The machines of `map` (a lamp with a door two cells below it, twice, and the cable between them in the lamps' row),
    /// None for any other map.
    pub fn find(map: &Map) -> Option<Machines> {
        let (w, h) = (map.width() as i32, map.height() as i32);
        let mut found = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let light = Cell(x, y);
                let door = Cell(x, y + 2);
                if mid(map, light) == metatile::LIGHT_GREEN && mid(map, door) == metatile::DOOR {
                    found.push(Machine { light, door });
                }
            }
        }
        let [left, right] = <[Machine; 2]>::try_from(found).ok()?;
        if left.light.1 != right.light.1 || left.light.0 >= right.light.0 {
            return None;
        }
        let row = right.light.1;
        let cable: Vec<Cell> = (left.light.0 + 1..right.light.0)
            .rev()
            .map(|x| Cell(x, row))
            .filter(|c| mid(map, *c) == metatile::CABLE_TOP && mid(map, c.offset(Cell(0, 1))) == metatile::CABLE_BOTTOM)
            .collect();
        let laid = cable_cells(left.light, right.light);
        (laid > 0 && cable.len() == laid).then_some(Machines { right, left, cable })
    }
    /// A machine by VAR_0x8004: 0 the right, anything else the left (Task: `if (gSpecialVar_0x8004 == 0) ... else`).
    pub fn machine(&self, which: u16) -> Machine {
        if which == 0 { self.right } else { self.left }
    }
}

/// The cable's cells for machines with their lamps at `left` and `right`: FireRed's four, or all the cells between two
/// machines that stand nearer, never a machine's own.
fn cable_cells(left: Cell, right: Cell) -> usize {
    CABLE_CELLS.min((right.0 - left.0 - 1).max(0) as usize)
}

/// A made cottage is Let's Go's room with no metatile of FireRed's: FireRed's two machines are put on it where its layer
/// names their doors (`named`: `[FireRed x, y, zone x, z]`).
pub fn lay_machines(map: &mut Map, named: &[[i32; 4]], firered: &Map) {
    let Some(m) = Machines::find(firered) else { return };
    let laid = |d: Cell| named.iter().find(|n| (n[0], n[1]) == (d.0, d.1)).map(|n| Cell(n[2], n[3]));
    let (Some(left), Some(right)) = (laid(m.left.door), laid(m.right.door)) else { return };
    let width = map.width();
    let mut put = |c: Cell, id: u16| {
        if map.in_bounds(c) {
            let i = c.1 as usize * width + c.0 as usize;
            map.cells[i] = map.cells[i] & !0x3ff | id;
        }
    };
    for door in [left, right] {
        put(door, metatile::DOOR);
        put(door.offset(Cell(0, -2)), metatile::LIGHT_GREEN);
    }
    // The cable's cells, from the right machine to the left one.
    for k in 1..=cable_cells(left, right) as i32 {
        let top = Cell(right.0 - k, right.1 - 2);
        put(top, metatile::CABLE_TOP);
        put(top.offset(Cell(0, 1)), metatile::CABLE_BOTTOM);
    }
}

/// What the scene has shown so far, for the tests and the hidden run's report: each machine's lamps and door looks (a
/// bit set of Lamp::bit / DoorGlow::bit, index 0 the right machine), the cable cells the ball stood on, and how open
/// each door got and how shut it got after.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub lamps: [u8; 2],
    pub glows: [u8; 2],
    pub ball_cells: u8,
    /// Bit sets over the machines (bit 0 the right one, bit 1 the left one): the doors that have finished opening / closing.
    pub doors_opened: u32,
    pub doors_closed: u32,
    pub camera_moved: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct DoorTask {
    cell: Cell,
    opening: bool,
    frame: u32,
}

/// The running tasks of the scene: each machine's housing, the cable's ball and the doors, each a count of frames.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    housing: [Option<u32>; 2],
    cable: Option<u32>,
    doors: Vec<DoorTask>,
    /// The cells of the machines of the map the tasks run in (found when the first one starts).
    machines: Option<Machines>,
    /// Frames the made cottage's replay of Let's Go's scene (`cell_screen`) still has to run; 0 where none plays.
    pub replica_left: u32,
    pub seen: Seen,
}

impl Scene {
    /// The scene's specials: `AnimateTeleporterHousing` (the machine in VAR_0x8004), `AnimateTeleporterCable`,
    /// `SpawnCameraObject` (on the player's cell) and `RemoveCameraObject`. Ok(false) is a special that is not one of them.
    pub fn special(&mut self, name: &str, map: &Map, actors: &mut Actors, player: Cell, var_0x8004: u16) -> Result<bool, String> {
        match name {
            "AnimateTeleporterHousing" | "AnimateTeleporterCable" => {
                let machines = Machines::find(map).ok_or("no teleporter in this map")?;
                self.machines = Some(machines);
                if name == "AnimateTeleporterHousing" {
                    self.housing[usize::from(var_0x8004 != 0)] = Some(0);
                } else {
                    self.cable = Some(0);
                }
                self.look();
            }
            "SpawnCameraObject" => actors.spawn_camera(player),
            "RemoveCameraObject" => actors.remove_camera(),
            _ => return Ok(false),
        }
        Ok(true)
    }
    /// `opendoor` / `closedoor` at `cell`: the teleporter's door slides (every other door is the field's own). The frames
    /// the script waits: the animation's, after the replayed scene's last frame where one is still playing and the door
    /// opens (BILL comes out after it). None for a cell that is no teleporter door.
    pub fn door(&mut self, open: bool, cell: Cell, map: &Map) -> Option<u32> {
        if mid(map, cell) != metatile::DOOR {
            return None;
        }
        self.machines = Machines::find(map);
        self.doors.retain(|d| d.cell != cell);
        self.doors.push(DoorTask { cell, opening: open, frame: 0 });
        // The way out plays under the replayed scene's last frames, so that BILL stands in the room when it ends and comes out once.
        Some(DOOR_FRAMES + if open { self.replica_left.saturating_sub(EXIT_FRAMES) } else { 0 })
    }
    /// Whether the script has opened the machine's door on `cell` and not shut it again (the story proof asks: a walk into it is the scene's).
    pub fn opened(&self, cell: Cell) -> bool {
        self.doors.iter().any(|d| d.cell == cell && d.opening)
    }
    /// One frame of every task (60 a second).
    pub fn tick(&mut self) {
        for h in &mut self.housing {
            if let Some(f) = h {
                *f += 1;
                if *f > HOUSING_FRAMES {
                    *h = None;
                }
            }
        }
        if let Some(f) = &mut self.cable {
            *f += 1;
            if *f >= CABLE_FRAMES {
                self.cable = None;
            }
        }
        for d in &mut self.doors {
            d.frame = (d.frame + 1).min(DOOR_FRAMES);
        }
        self.look();
    }
    /// The scene is over (the player left the map, or the script ended early).
    pub fn clear(&mut self) {
        *self = Self { seen: std::mem::take(&mut self.seen), ..Self::default() };
    }
    /// A machine's lamp now (0 the right machine, 1 the left): the green one when no task runs.
    pub fn lamp(&self, machine: usize) -> Lamp {
        self.housing[machine.min(1)].map_or(Lamp::Green, |f| housing_look(f).0)
    }
    pub fn door_glow(&self, machine: usize) -> DoorGlow {
        self.housing[machine.min(1)].map_or(DoorGlow::Plain, |f| housing_look(f).1)
    }
    /// The cable's cell the ball is on, None when no ball runs.
    pub fn ball(&self) -> Option<usize> {
        self.cable.and_then(cable_ball)
    }
    /// How open the door at `cell` is now: 0 for one that never opened.
    pub fn door_open(&self, cell: Cell) -> f32 {
        self.doors.iter().find(|d| d.cell == cell).map_or(0., |d| door_openness(d.opening, d.frame))
    }
    /// A door is still sliding.
    pub fn door_busy(&self) -> bool {
        self.doors.iter().any(|d| d.frame < DOOR_FRAMES)
    }
    /// Something is running (the field keeps drawing it).
    pub fn running(&self) -> bool {
        self.housing.iter().any(Option::is_some) || self.cable.is_some() || self.door_busy()
    }
    /// A machine is at work (its housing's task): a door that opens for BILL is not yet the separation.
    pub fn separating(&self) -> bool {
        self.housing.iter().any(Option::is_some)
    }
    /// The machines the tasks found.
    pub fn machines(&self) -> Option<&Machines> {
        self.machines.as_ref()
    }
    fn look(&mut self) {
        for m in 0..2 {
            self.seen.lamps[m] |= self.lamp(m).bit();
            self.seen.glows[m] |= self.door_glow(m).bit();
        }
        if let Some(b) = self.ball() {
            self.seen.ball_cells |= 1 << b;
        }
        // Which machine a door is the door of comes from the machines' own cells (0 the right one).
        for d in self.doors.iter().filter(|d| d.frame >= DOOR_FRAMES) {
            let Some(i) = self.machines.as_ref().and_then(|m| [m.right.door, m.left.door].iter().position(|c| *c == d.cell)) else { continue };
            if d.opening {
                self.seen.doors_opened |= 1 << i;
            } else {
                self.seen.doors_closed |= 1 << i;
            }
        }
    }
}

impl Actors {
    /// SpawnCameraObject (field_specials.c): an invisible object on `at` (the player's cell) that the camera follows.
    pub fn spawn_camera(&mut self, at: Cell) {
        self.remove_camera();
        let object = Object {
            local_id: LOCALID_CAMERA,
            at,
            elevation: 3,
            flag: 0,
            movement: 0,
            graphics: "OBJ_EVENT_GFX_YOUNGSTER".into(),
            script: String::new(),
            trainer_type: 0,
            trainer_sight: 0,
            range: [0, 0],
            when: Vec::new(),
        };
        self.push_actor(object, true, false);
    }
    /// RemoveCameraObject: the camera follows the player again.
    pub fn remove_camera(&mut self) {
        self.actors.retain(|a| a.object.local_id != LOCALID_CAMERA);
    }
    /// Where the camera object is on screen (map cells, between two while it steps), when there is one.
    pub fn camera_at(&self) -> Option<[f32; 2]> {
        self.displayed_even_hidden(LOCALID_CAMERA)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::{Actors, Data as ActorData, Around};
    use crate::core::{Data as CoreData, State};
    use crate::field::{Data as Field, Host, Step, Vm};
    use crate::{Game, World};

    const MAP: &str = "route25_sea_cottage";
    /// The cell in front of the computer FireRed's script is run from (the sign at (4, 5), read facing north).
    const AT_COMPUTER: Cell = Cell(4, 6);

    fn world() -> World {
        World::load(&crate::game_data("world.json")).unwrap()
    }

    /// FireRed finds the machines from the cell the player stands on (special_field_anim.c): housing 0 at +6, -5, housing 1
    /// at -1, -5, the cable's first cell at +4, -5, each door two cells below its lamp, the cable four cells to the left
    /// of there. The map's own metatiles give the same.
    #[test]
    fn the_machines_are_found_by_their_metatiles_where_firered_draws_them() {
        let world = world();
        let m = Machines::find(world.map(MAP)).expect("the cottage has its machines");
        let (px, py) = (AT_COMPUTER.0, AT_COMPUTER.1);
        assert_eq!(m.right, Machine { light: Cell(px + 6, py - 5), door: Cell(px + 6, py - 3) });
        assert_eq!(m.left, Machine { light: Cell(px - 1, py - 5), door: Cell(px - 1, py - 3) });
        assert_eq!(m.cable, (0..4).map(|i| Cell(px + 4 - i, py - 5)).collect::<Vec<_>>());
        // The doors FireRed opens by hand are these two (`opendoor 10, 3` and `opendoor 3, 3`).
        assert_eq!((m.right.door, m.left.door), (Cell(10, 3), Cell(3, 3)));
        // No other map has them.
        assert!(world.maps.iter().filter(|x| x.id != MAP).all(|x| Machines::find(x).is_none()));
    }

    /// special_field_anim.c's frames: a yellow lamp over a half-glowing door and a red one over a full glow, 16 frames each, 13
    /// times, then the green lamp and the plain door in frame 207; the cable's ball on each of four cells for 4 frames.
    #[test]
    fn the_housing_and_the_cable_draw_firered_s_frames() {
        assert_eq!(housing_look(0), (Lamp::Yellow, DoorGlow::Half));
        assert_eq!(housing_look(15), (Lamp::Yellow, DoorGlow::Half));
        assert_eq!(housing_look(16), (Lamp::Red, DoorGlow::Full));
        assert_eq!(housing_look(192), (Lamp::Yellow, DoorGlow::Half), "state 12 is the last, an even one");
        assert_eq!(housing_look(206), (Lamp::Yellow, DoorGlow::Half));
        assert_eq!(housing_look(207), (Lamp::Green, DoorGlow::Plain));
        assert_eq!((Lamp::Red.metatile(), DoorGlow::Full.metatile()), (0x2b6, 0x2b8));
        let balls: Vec<Option<usize>> = [0, 3, 4, 8, 12, 15, 16, 17].iter().map(|f| cable_ball(*f)).collect();
        assert_eq!(balls, [Some(0), Some(0), Some(1), Some(2), Some(3), Some(3), None, None]);
        // A door: four pictures, 20 frames, shut to open and back.
        assert_eq!([0, 5, 10, 15, 19, 20].map(|f| door_openness(true, f)), [0., 1. / 3., 2. / 3., 1., 1., 1.]);
        assert_eq!(door_openness(false, 0), 1.);
        assert_eq!(door_openness(false, 20), 0.);
    }

    /// What one run of a script of the cottage did: the texts said (by address), FireRed's sounds in order (song number,
    /// fanfare), the cells the camera object stood on, and the frames it took.
    #[derive(Default)]
    struct Played {
        said: Vec<u32>,
        sounds: Vec<(u16, bool)>,
        camera: Vec<[f32; 2]>,
        frames: u32,
        /// The cells BILL the Pokemon stood on, in order.
        walk: Vec<Cell>,
        steps: usize,
    }

    struct Rig {
        actor_data: ActorData,
        /// The answer a YES / NO is given (1 YES, 0 NO) and VAR_FACING (1 south, 2 north).
        answer: u16,
        facing: u16,
        field: Field,
        core: CoreData,
        world: World,
        actors: Actors,
        game: Game,
        state: State,
        scene: Scene,
    }

    impl Rig {
        /// A new game's flags (EventScript_ResetAllMapFlags), the cottage entered as FireRed enters it: its OnTransition
        /// script, then its people made from what that script set.
        fn enter(&mut self) {
            self.run("EventScript_ResetAllMapFlags", false);
            self.reenter();
        }
        /// The cottage entered again with the state as it is (a map load: nothing of the scene's tasks is left).
        fn reenter(&mut self) {
            // FireRed clears the temporary flags (FLAG_TEMP_1 to 0x1f) on every map load.
            for f in 1..0x20 {
                self.state.events.flag_clear(f);
            }
            self.actors = Actors::default();
            self.scene.clear();
            self.actors.load(&self.actor_data, MAP, &self.state, &[]).unwrap();
            self.run("Route25_SeaCottage_OnTransition", false);
            self.actors.make_from_templates(&self.state);
            self.actors.sync(&mut self.world, &self.state);
        }
        fn frame(&mut self, played: &mut Played) {
            let around = Around { world: &self.world, frozen: true, selected: 0 };
            self.actors.tick(&self.field, &mut self.game, &around).unwrap();
            self.scene.tick();
            played.frames += 1;
            if let Some(a) = self.actors.actors.iter().find(|a| a.object.local_id == 2).filter(|a| a.present) {
                if played.walk.last() != Some(&a.at) {
                    played.walk.push(a.at);
                }
            }
            if let Some(at) = self.actors.camera_at() {
                if played.camera.last() != Some(&at) {
                    played.camera.push(at);
                }
            }
        }
        fn actor(&self, id: u16) -> &crate::actors::Actor {
            self.actors.actors.iter().find(|a| a.object.local_id == id).unwrap()
        }
        fn run(&mut self, label: &str, talk: bool) -> Played {
            self.run_to(label, talk, usize::MAX)
        }
        /// The script up to its `limit`th command that needs the host (a cut there: nothing after it happens).
        fn run_to(&mut self, label: &str, talk: bool, limit: usize) -> Played {
            let mut played = Played::default();
            if talk {
                self.game.facing = crate::NORTH;
            }
            // The field's own VAR_FACING (2 = north) and VAR_LAST_TALKED.
            self.state.events.var_set(0x800c, self.facing).unwrap();
            let mut vm = Vm::start(&self.field, label).unwrap();
            for _ in 0..4096 {
                let host = match vm.run(&self.field, &self.core, &mut self.state, 64).unwrap() {
                    Step::End => break,
                    Step::Budget => continue,
                    Step::Host(h) => h,
                };
                if played.steps >= limit {
                    return played;
                }
                played.steps += 1;
                match host {
                    Host::ApplyMovement { id, address, .. } => self.actors.apply(id, address, &self.game),
                    Host::WaitMovement { id, .. } => {
                        for _ in 0..4096 {
                            if self.actors.finished(id) {
                                break;
                            }
                            self.frame(&mut played);
                        }
                    }
                    Host::Delay(n) => (0..n).for_each(|_| self.frame(&mut played)),
                    Host::Object { command, id, values, .. } if id != 0xff => {
                        assert!(self.actors.command(&mut self.state, &command, id, &values).unwrap(), "{command}");
                    }
                    Host::Door { open, x, y } => {
                        let wait = self.scene.door(open, Cell(i32::from(x), i32::from(y)), self.world.map(MAP));
                        (0..wait.unwrap_or(0)).for_each(|_| self.frame(&mut played));
                    }
                    Host::Special { name, destination } => {
                        let which = self.state.events.var_get(0x8004).unwrap();
                        let (map, at) = (self.world.map(MAP), self.game.position);
                        if !self.scene.special(&name, map, &mut self.actors, at, which).unwrap() {
                            self.state.events.var_set(destination.unwrap_or(0x800d), 0).unwrap();
                        }
                    }
                    Host::Sound(n, fanfare) => played.sounds.push((n, fanfare)),
                    Host::Message(a) => played.said.push(a),
                    Host::PlayerGender => {
                        let answer = self.state.gender_answer();
                        self.state.events.var_set(0x800d, answer).unwrap();
                    }
                    Host::Choice(_) => drop(self.state.events.var_set(0x800d, self.answer).unwrap()),
                    _ => {}
                }
            }
            assert!(vm.pc.is_none() || vm.fault.is_none(), "{label}: {:?}", vm.fault);
            played
        }
    }

    fn cottage() -> Rig {
        let (field, core, world) = (Field::source(), CoreData::source(), world());
        let state = State::new(&core, 42, 1234);
        let mut game = Game::new(&world, MAP);
        game.position = AT_COMPUTER;
        game.facing = crate::NORTH;
        let mut rig = Rig { actor_data: ActorData::source(), answer: 1, facing: 2, field, core, world, actors: Actors::default(), game, state, scene: Scene::default() };
        rig.enter();
        rig
    }

    /// The made cottage's layer names two of FireRed's cells, the machines' doors: the machines are found there, and the
    /// script's `opendoor` gets its frames to wait.
    #[test]
    fn a_made_cottage_has_its_machines_at_the_layers_named_doors() {
        let world = world();
        let firered = world.map(MAP);
        let mut made = firered.clone();
        (made.tiles, made.cells) = (vec![".".repeat(16); 11], vec![0; 16 * 11]);
        assert_eq!(Machines::find(&made), None);
        lay_machines(&mut made, &[[3, 3, 6, 4], [10, 3, 11, 4]], firered);
        let m = Machines::find(&made).expect("the made cottage has its machines");
        assert_eq!((m.left.door, m.right.door), (Cell(6, 4), Cell(11, 4)));
        let mut scene = Scene::default();
        assert_eq!((scene.door(true, Cell(11, 4), &made), scene.door(true, Cell(6, 4), &made)), (Some(DOOR_FRAMES), Some(DOOR_FRAMES)));
        assert!(scene.opened(Cell(11, 4)) && !scene.opened(Cell(10, 4)));
        scene.door(false, Cell(11, 4), &made);
        assert!(!scene.opened(Cell(11, 4)), "shut again");
    }

    /// 2.1.2: a layer may name the machines' doors nearer than FireRed's. 4 apart, the fourth cable cell fell on the left machine's
    /// lamp, one machine was found, the computer's script stopped early and BILL never came back.
    #[test]
    fn machines_four_and_five_cells_apart_keep_their_lamps_and_a_whole_cable() {
        let world = world();
        let firered = world.map(MAP);
        for right in [10, 11] {
            let mut made = firered.clone();
            (made.tiles, made.cells) = (vec![".".repeat(16); 11], vec![0; 16 * 11]);
            lay_machines(&mut made, &[[3, 3, 6, 4], [10, 3, right, 4]], firered);
            let m = Machines::find(&made).unwrap_or_else(|| panic!("no machines with the right door at {right}"));
            assert_eq!((m.left.door, m.right.door), (Cell(6, 4), Cell(right, 4)));
            assert_eq!(m.cable, (7..right).rev().map(|x| Cell(x, 2)).collect::<Vec<_>>());
        }
    }

    /// The whole scene, to BILL out of the machine, with the machines of FireRed's cottage laid 4 and 5 cells apart.
    #[test]
    fn bill_comes_out_of_machines_that_stand_nearer_than_firered_s() {
        for right in [7, 8] {
            let mut rig = cottage();
            let firered = rig.world.map(MAP).clone();
            let found = Machines::find(&firered).expect("FireRed's machines");
            let i = rig.world.maps.iter().position(|m| m.id == MAP).expect("the cottage");
            let map = &mut rig.world.maps[i];
            let old = [found.right.light, found.right.door, found.left.light, found.left.door];
            for c in old.into_iter().chain(found.cable.iter().flat_map(|c| [*c, c.offset(Cell(0, 1))])) {
                let at = c.1 as usize * map.width() + c.0 as usize;
                map.cells[at] &= !0x3ff;
            }
            lay_machines(map, &[[3, 3, 3, 3], [10, 3, right, 3]], &firered);
            rig.run("Route25_SeaCottage_EventScript_Bill", true);
            rig.run("Route25_SeaCottage_EventScript_Computer", false);
            assert!(rig.actor(1).present && !rig.state.events.flag_get(0x033), "BILL the man is out, right door at {right}");
        }
    }

    /// FireRed's scene from the first talk to the ticket, played through the runner's own parts (the script's commands, the
    /// actors' movement, the four specials, the doors): BILL the Pokemon asks for help and walks into the right machine; at
    /// the computer the cell separation runs (the camera pans to the machines and back, the lamps and doors change, the
    /// ball runs the cable, the left door opens, BILL the man comes out and walks to the middle of the room); talked to,
    /// he gives the S.S. TICKET (KEY ITEMS) and sets the flags the later scripts read; talked to again he sends the player
    /// to the S.S. ANNE, and on the next visit to his PC.
    #[test]
    fn the_scene_runs_from_the_first_talk_to_the_ticket() {
        let mut rig = cottage();
        let (clefairy, bill) = (2, 1);
        let text = |rig: &Rig, label: &str| rig.field.labels[&format!("Route25_SeaCottage_Text_{label}")];
        let flag = |rig: &Rig, number: u16| rig.state.events.flag_get(number);
        // include/constants/flags.h
        let (hide_clefairy, hide_bill, helped, ticket) = (0x032, 0x033, 0x233, 0x234);
        let (in_teleporter, ticket_dup, hide_rocket, not_someones_pc) = (0x002, 0x235, 0x031, 0x834);
        // Before: BILL the Pokemon stands by the machines, BILL the man is not there, nothing is done yet.
        assert!(rig.actor(clefairy).present && !rig.actor(bill).present);
        assert_eq!(rig.actor(bill).object.at, Cell(3, 3), "the OnTransition script puts him in the left machine");
        assert!(!flag(&rig, helped) && !flag(&rig, ticket));
        // 1. The first talk: help me out (answered yes), the walk to the machine, the door, BILL gone.
        let talk = rig.run("Route25_SeaCottage_EventScript_Bill", true);
        assert_eq!(talk.said[..2], [text(&rig, "ImBillHelpMeOutPal"), text(&rig, "RunCellSeparationOnPC")]);
        assert!(!rig.actor(clefairy).present && flag(&rig, hide_clefairy), "he walked into the machine and is gone");
        assert!(flag(&rig, in_teleporter), "FLAG_TEMP_2 (BILL_IN_TELEPORTER): the computer will run the cell separator");
        assert_eq!(talk.sounds, [(91, false)], "SE_CONTEST_CURTAIN_FALL as the door closes");
        assert_eq!((rig.scene.seen.doors_opened, rig.scene.seen.doors_closed), (0b01, 0b01), "the right machine's door only");
        // 2. The computer: the cell separator.
        let run = rig.run("Route25_SeaCottage_EventScript_Computer", false);
        assert_eq!(run.said[0], text(&rig, "InitiatedTeleportersCellSeparator"));
        assert!(flag(&rig, helped) && !flag(&rig, in_teleporter));
        // FireRed's sounds in its order: the pin, seven beeps, the warp, five beeps, the fanfare, the curtain.
        let ids: Vec<(u16, bool)> = run.sounds.clone();
        assert_eq!(ids.iter().filter(|s| **s == (23, false)).count(), 12, "SE_BALL twelve times");
        assert_eq!(ids.iter().filter(|s| s.0 == 21 || s.0 == 39 || s.0 == 91).map(|s| s.0).collect::<Vec<_>>(), [21, 39, 91]);
        assert_eq!(ids.iter().filter(|s| s.1).count(), 1, "one fanfare, MUS_LEVEL_UP, as he steps out");
        // The camera left the player (4, 6), panned up two and right two, held, and came back; the object is gone.
        assert_eq!(run.camera.first(), Some(&[4., 6.]));
        assert!(run.camera.contains(&[6., 4.]), "the pan ends over the machines: {:?}", run.camera);
        assert_eq!(run.camera.last(), Some(&[4., 6.]), "and comes back");
        assert!(rig.actors.camera_at().is_none(), "RemoveCameraObject");
        // Both machines went yellow, red and back to green; the ball ran all four cells; both doors opened and the left one shut.
        let seen = &rig.scene.seen;
        assert_eq!(seen.lamps, [Lamp::Green.bit() | Lamp::Yellow.bit() | Lamp::Red.bit(); 2]);
        assert_eq!(seen.glows, [DoorGlow::Plain.bit() | DoorGlow::Half.bit() | DoorGlow::Full.bit(); 2]);
        assert_eq!(seen.ball_cells, 0b1111);
        assert_eq!((seen.doors_opened, seen.doors_closed), (0b11, 0b11));
        // BILL the man stands in the middle of the room (7, 6) and the flags let him be seen.
        assert!(rig.actor(bill).present && !flag(&rig, hide_bill));
        assert_eq!(rig.actor(bill).at, Cell(7, 6));
        // 3. Talked to: the ticket.
        let ticket_id = rig.core.ids["ITEM_SS_TICKET"];
        assert!(!rig.state.bag.has(&rig.core, ticket_id, 1));
        let give = rig.run("Route25_SeaCottage_EventScript_Bill", true);
        assert_eq!(give.said[0], text(&rig, "ThanksBudTakeThis"));
        assert!(give.said.contains(&text(&rig, "ReceivedSSTicketFromBill")));
        assert!(rig.state.bag.has(&rig.core, ticket_id, 1));
        assert_eq!(rig.core.pocket(ticket_id), Some(1), "KEY ITEMS");
        for f in [ticket, ticket_dup, hide_rocket, not_someones_pc] {
            assert!(flag(&rig, f), "{f:#x}");
        }
        assert_eq!(give.said.last(), Some(&text(&rig, "SSAnnePartyYouGoInstead")), "and he sends him to the S.S. ANNE");
        // 4. Talked to again, then on a later visit.
        let again = rig.run("Route25_SeaCottage_EventScript_Bill", true);
        assert_eq!(again.said, [text(&rig, "SSAnnePartyYouGoInstead")]);
        rig.run("Route25_SeaCottage_OnTransition", false);
        let later = rig.run("Route25_SeaCottage_EventScript_Bill", true);
        assert_eq!(later.said, [text(&rig, "CheckOutRareMonsOnPC")]);
    }
    /// 0.16.0 (A-78): BILL gives the LINKING CORD (a key item) in the same talk as the S.S. TICKET, once; a save that is past BILL (the
    /// ticket held, the cord not given) gets it on the next talk to him, from the scene's own flag; with no room in KEY ITEMS he says so
    /// and the cord waits.
    #[test]
    fn bill_gives_the_linking_cord_with_the_ticket_and_a_save_past_him_gets_it_on_the_next_talk() {
        let mut rig = cottage();
        let (cord, ticket) = (rig.core.ids["ITEM_LINKING_CORD"], rig.core.ids["ITEM_SS_TICKET"]);
        let own = |rig: &Rig, label: &str| rig.field.labels[&format!("OwnScene_Text_{label}")];
        let firered = |rig: &Rig, label: &str| rig.field.labels[&format!("Route25_SeaCottage_Text_{label}")];
        let given = firered_native_prototype_flag();
        rig.run("Route25_SeaCottage_EventScript_Bill", true);
        rig.run("Route25_SeaCottage_EventScript_Computer", false);
        assert!(!rig.state.bag.has(&rig.core, cord, 1) && !rig.state.events.flag_get(given));
        // The ticket and, in the same talk, the cord; then his word about the S.S. ANNE.
        let talk = rig.run("Route25_SeaCottage_EventScript_Bill", true);
        let said = &talk.said;
        let at = |address: u32| said.iter().position(|a| *a == address).unwrap_or_else(|| panic!("{address} not said: {said:?}"));
        assert!(at(firered(&rig, "ReceivedSSTicketFromBill")) < at(own(&rig, "BillLinkingCord")), "the ticket first");
        assert!(at(own(&rig, "BillLinkingCord")) < at(own(&rig, "ReceivedLinkingCord")));
        assert_eq!(said.last(), Some(&firered(&rig, "SSAnnePartyYouGoInstead")));
        assert!(rig.state.bag.has(&rig.core, ticket, 1) && rig.state.bag.has(&rig.core, cord, 1) && rig.state.events.flag_get(given));
        assert_eq!(rig.core.pocket(cord), Some(1), "KEY ITEMS");
        // Once: talking again, and on a later visit, he gives no second.
        assert_eq!(rig.run("Route25_SeaCottage_EventScript_Bill", true).said, [firered(&rig, "SSAnnePartyYouGoInstead")]);
        rig.reenter();
        assert_eq!(rig.run("Route25_SeaCottage_EventScript_Bill", true).said, [firered(&rig, "CheckOutRareMonsOnPC")]);
        assert_eq!(rig.state.bag.pockets[1].iter().filter(|s| s.item == cord).map(|s| s.quantity).sum::<u16>(), 1);
        // A save past BILL (before the cord existed): the ticket held, the flag clear, the next visit to his PC; no room: he says so.
        rig.state.bag.remove(&rig.core, cord, 1);
        rig.state.events.flag_clear(given);
        rig.reenter();
        let full: Vec<u16> = rig.core.items.keys().copied().filter(|&i| i != 0 && i != cord && rig.core.pocket(i) == Some(1)).collect();
        let kept = rig.state.bag.pockets[1].clone();
        for f in full {
            let State { bag, events, .. } = &mut rig.state;
            bag.add(&rig.core, events, f, 1);
        }
        let no_room = rig.run("Route25_SeaCottage_EventScript_Bill", true);
        assert_eq!(no_room.said, [firered(&rig, "YouveGotTooMuchStuff")]);
        assert!(!rig.state.bag.has(&rig.core, cord, 1) && !rig.state.events.flag_get(given), "the cord waits");
        rig.state.bag.pockets[1] = kept;
        let late = rig.run("Route25_SeaCottage_EventScript_Bill", true);
        // His words, the cord's receipt (and the standard "put away in the pocket" line after it), and then what he said before.
        assert_eq!(late.said[..2], [own(&rig, "BillLinkingCord"), own(&rig, "ReceivedLinkingCord")]);
        assert_eq!(late.said.last(), Some(&firered(&rig, "CheckOutRareMonsOnPC")));
        assert!(rig.state.bag.has(&rig.core, cord, 1) && rig.state.events.flag_get(given));
    }
    fn firered_native_prototype_flag() -> u16 {
        crate::game_flags::id("FLAG_GAME_LINKING_CORD_FROM_BILL")
    }

    /// FireRed's NO: "No, please, chief" is said and the script goes on as if the player had said yes (DeclineHelpBill just
    /// returns); and the other walk, with the player facing SOUTH: right, up, up, left, then up into the machine (north:
    /// up, up).
    #[test]
    fn a_no_is_answered_and_the_player_facing_south_has_the_other_walk() {
        let text = |rig: &Rig, label: &str| rig.field.labels[&format!("Route25_SeaCottage_Text_{label}")];
        let mut rig = cottage();
        rig.answer = 0;
        let no = rig.run("Route25_SeaCottage_EventScript_Bill", true);
        assert_eq!(no.said[..3], [text(&rig, "ImBillHelpMeOutPal"), text(&rig, "NoPleaseChief"), text(&rig, "RunCellSeparationOnPC")]);
        assert!(!rig.actor(2).present, "he goes to the machine all the same");
        assert_eq!(no.walk.last(), Some(&Cell(10, 3)));
        assert_eq!(no.walk, [Cell(10, 6), Cell(10, 5), Cell(10, 4), Cell(10, 3)], "facing north: up, up, up");
        let mut rig = cottage();
        rig.facing = 1;
        let south = rig.run("Route25_SeaCottage_EventScript_Bill", true);
        assert_eq!(south.walk, [Cell(10, 6), Cell(11, 6), Cell(11, 5), Cell(11, 4), Cell(10, 4), Cell(10, 3)], "facing south: right, up, up, left, up");
    }

    /// A script cut short (the player's "I'm stuck", which ends a running script: Field::abandon) leaves the game as it was
    /// before the script began: the snapshot taken when it started is put back, so no story object stays hidden by half of a
    /// script's flags. Every script of the scene is cut at every command it asks the host for; after the cut and that
    /// rule the cottage is entered again (a map load clears the temporary flags) and the scene is played on, by talking to
    /// whoever stands there, to the ticket. And the hazard is real: left as cut, the computer's script has points after which
    /// the cottage, entered again, has neither BILL the man nor the Pokemon.
    #[test]
    fn a_script_cut_at_any_command_still_leaves_the_ticket_to_be_had() {
        let mut rig = cottage();
        let ticket = rig.core.ids["ITEM_SS_TICKET"];
        let (bill, computer) = ("Route25_SeaCottage_EventScript_Bill", "Route25_SeaCottage_EventScript_Computer");
        let present = |rig: &Rig, id: u16| rig.actors.actors.iter().any(|a| a.object.local_id == id && a.present);
        let mut stranded_without_the_rule = 0;
        let mut cuts = 0;
        // The three scripts of the scene, each from the room as the one before left it.
        for (stage, label) in [bill, computer, bill].into_iter().enumerate() {
            let (at_start, people) = (rig.state.clone(), rig.actors.clone());
            let n = rig.run(label, stage != 1).steps;
            assert!(n > 3, "{label} asks the host for something");
            for k in 0..n {
                (rig.state, rig.actors) = (at_start.clone(), people.clone());
                rig.scene.clear();
                rig.run_to(label, stage != 1, k);
                cuts += 1;
                // As cut, and the cottage entered again.
                let cut = rig.state.clone();
                rig.reenter();
                if !present(&rig, 1) && !present(&rig, 2) {
                    stranded_without_the_rule += 1;
                }
                rig.state = cut;
                // The rule: the state the script began with comes back; the player comes back to the cottage.
                rig.state = at_start.clone();
                rig.reenter();
                for _ in 0..4 {
                    if rig.state.bag.has(&rig.core, ticket, 1) {
                        break;
                    }
                    // Whoever stands there is talked to (BILL the man, or the Pokemon); with neither, the computer.
                    let script = if present(&rig, 1) || present(&rig, 2) { bill } else { computer };
                    rig.run(script, script == bill);
                }
                assert!(rig.state.bag.has(&rig.core, ticket, 1), "after a cut of stage {stage} ({label}) at command {k}");
            }
            // On through the script itself, to the next stage's start.
            (rig.state, rig.actors) = (at_start, people);
            rig.scene.clear();
            rig.run(label, stage != 1);
        }
        assert!(cuts > 30, "{cuts} cuts");
        assert!(stranded_without_the_rule > 0, "the hazard is real: a cut without the rule strands the scene");
    }

    #[test]
    fn a_door_that_opens_is_not_yet_the_separation() {
        let world = world();
        let map = world.map(MAP);
        let mut scene = Scene::default();
        assert!(scene.door(true, Cell(3, 3), map).is_some());
        assert!(scene.running() && !scene.separating());
        assert_eq!(scene.special("AnimateTeleporterHousing", map, &mut Actors::default(), Cell(5, 5), 0), Ok(true));
        assert!(scene.separating());
    }

    #[test]
    fn the_exit_door_opens_so_that_bill_is_out_when_the_replayed_scene_ends() {
        let world = world();
        let (map, door) = (world.map(MAP), Cell(3, 3));
        let mut scene = Scene { replica_left: 100, ..Scene::default() };
        // the door and BILL's step out play under the scene's last frames: he stands outside the machine when it ends
        assert_eq!(scene.door(true, door, map), Some(DOOR_FRAMES + 100 - (DOOR_FRAMES + 66)));
        assert_eq!(scene.door(false, door, map), Some(DOOR_FRAMES));
        scene.replica_left = 0;
        assert_eq!(scene.door(true, door, map), Some(DOOR_FRAMES));
    }
}
