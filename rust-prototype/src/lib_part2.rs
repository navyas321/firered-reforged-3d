//! A part of `lib` moved out of it whole (split-hot-files): nothing here changed but visibility.
use super::*;

#[cfg(test)]
impl Map {
    /// A width x height test map: every tile walkable, tall grass where `grass` says so.
    pub(crate) fn test_grid(width: usize, height: usize, grass: impl Fn(Cell) -> bool) -> Self {
        let encounter_types = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| u8::from(grass(Cell(x as i32, y as i32))))
            .collect();
        Map {
            id: "test".into(),
            name: "Test".into(),
            spawn: Cell(0, 0),
            tiles: vec![".".repeat(width); height],
            cells: vec![0; width * height],
            behaviors: vec![0; width * height],
            terrains: vec![],
            encounter_types,
            indoor: false,
            map_type: String::new(),
            allow_running: true,
            allow_escaping: false,
            allow_cycling: false,
            requires_flash: false,
            region_section: String::new(),
            music: 0,
            props: vec![],
            npcs: vec![],
            signs: vec![],
            hidden: vec![],
            warps: vec![],
            connections: vec![],
            source: String::new(),
            border: vec![],
            tilesets: vec![],
            tree_metatiles: None,
            alt_layouts: vec![],
            on_layout: None,
            first_layout: None,
            dynamic_warps: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collision {
    None,
    Boundary,
    Impassable,
    Elevation,
    Npc,
    Ledge,
}

pub(super) fn directional_block(b: u16, d: Cell) -> bool {
    match d {
        EAST => [0x30, 0x34, 0x36].contains(&b),
        WEST => [0x31, 0x35, 0x37].contains(&b),
        NORTH => [0x32, 0x34, 0x35].contains(&b),
        SOUTH => [0x33, 0x36, 0x37].contains(&b),
        _ => true,
    }
}

/// Whether a tile of this behaviour is a ledge that is jumped in direction `d` (the jump lands two cells on).
pub fn ledge_jump(b: u16, d: Cell) -> bool {
    ledge(b, d)
}

pub(super) fn ledge(b: u16, d: Cell) -> bool {
    matches!(
        (b, d),
        (0x38, EAST) | (0x39, WEST) | (0x3a, NORTH) | (0x3b, SOUTH)
    )
}

/// PC extension: both routes around a diagonal must be clear, preventing corner cutting.
pub(super) fn diagonal_collision(world: &World, id: &str, p: Cell, elevation: u8, d: Cell) -> Collision {
    let Some(end) = world.destination(id, p.offset(d)) else {
        return Collision::Boundary;
    };
    for first in [Cell(d.0, 0), Cell(0, d.1)] {
        let result = collision(world, id, p, elevation, first);
        if result != Collision::None {
            return if result == Collision::Ledge {
                Collision::Impassable
            } else {
                result
            };
        }
        let Some((map, q)) = world.destination(id, p.offset(first)) else {
            return Collision::Boundary;
        };
        let m = world.map(&map);
        // Doors, stairs and ledges retain cardinal entry semantics.
        if m.warps.iter().any(|w| w.at == q) {
            return Collision::Impassable;
        }
        let second = Cell(d.0 - first.0, d.1 - first.1);
        let result = collision(world, &map, q, elevation, second);
        if result != Collision::None {
            return if result == Collision::Ledge {
                Collision::Impassable
            } else {
                result
            };
        }
        if world.destination(&map, q.offset(second)) != Some(end.clone()) {
            return Collision::Boundary;
        }
    }
    if world.map(&end.0).warps.iter().any(|w| w.at == end.1) {
        return Collision::Impassable;
    }
    Collision::None
}

/// Camera-relative keyboard intent, quantized to four or eight directions.
pub fn camera_direction(x: i32, z: i32, yaw: f32, diagonal: bool) -> Option<Cell> {
    if x == 0 && z == 0 {
        return None;
    }
    let (sn, cs) = yaw.sin_cos();
    let (x, z) = (
        x as f32 * cs + z as f32 * sn,
        -x as f32 * sn + z as f32 * cs,
    );
    if diagonal {
        let angle =
            (x.atan2(z) / std::f32::consts::FRAC_PI_4).round() * std::f32::consts::FRAC_PI_4;
        Some(Cell(angle.sin().round() as i32, angle.cos().round() as i32))
    } else if x.abs() > z.abs() {
        Some(Cell(if x > 0. { 1 } else { -1 }, 0))
    } else {
        Some(Cell(0, if z > 0. { 1 } else { -1 }))
    }
}

pub fn collision(world: &World, id: &str, p: Cell, elevation: u8, d: Cell) -> Collision {
    if d.0.abs() == 1 && d.1.abs() == 1 {
        return diagonal_collision(world, id, p, elevation, d);
    }

    let Some((target, q)) = world.destination(id, p.offset(d)) else {
        return Collision::Boundary;
    };
    let m = world.map(&target);
    let current = world.map(id);
    // CheckForObjectEventCollision: ledge behaviour overrides the ordinary solid tile bit.
    if ledge(m.behavior(q), d) {
        return Collision::Ledge;
    }
    // TryDoorWarp and the down-left stair landing are handled before ordinary collision in field_control_avatar.c.
    if d == NORTH && [0x69, 0x6f].contains(&m.behavior(q)) && m.warps.iter().any(|w| w.at == q) {
        return Collision::None;
    }
    if !m.terrain_walkable(q)
        || directional_block(current.behavior(p), d)
        || directional_block(m.behavior(q), Cell(-d.0, -d.1))
    {
        return Collision::Impassable;
    }
    let e = m.elevation(q);
    if elevation != 0 && e != 0 && e != 15 && e != elevation {
        return Collision::Elevation;
    }
    if m.npcs
        .iter()
        .any(|n| n.claims(q) && (elevation == 0 || n.elevation == 0 || n.elevation == elevation))
    {
        return Collision::Npc;
    }
    Collision::None
}

#[derive(Clone, Copy, Default)]
pub struct Input {
    pub direction: Option<Cell>,
    pub run: bool,
    pub interact: bool,
}

#[derive(Clone, Debug)]
pub struct Motion {
    pub from: Cell,
    pub to: Cell,
    pub target_map: String,
    pub ticks: u8,
    pub duration: u8,
    pub jump: bool,
}

/// How high a jump lifts the player `progress` (0 to 1) of the way through it (a ledge jump); 0 when it is no jump.
pub fn jump_rise(jump: bool, progress: f32) -> f32 {
    if jump { (progress.clamp(0., 1.) * std::f32::consts::PI).sin() * 0.6 } else { 0. }
}

impl Motion {
    pub fn progress(&self) -> f32 {
        self.ticks as f32 / self.duration as f32
    }
}

#[derive(Clone, Debug)]
pub struct Game {
    /// FireRed's escape warp (gSaveBlock1Ptr->escapeWarp): the outdoor cell in front of the door last entered from the
    /// outdoors into a place that is not (UpdateEscapeWarp). The ESCAPE ROPE and DIG take the player there. The save keeps
    /// it (core::State::escape_warp); None until a door has been taken.
    pub escape_warp: Option<(String, Cell)>,
    /// The player's name for the lines the Game says itself (the scripts-off Route 1 POTION); the field keeps it the
    /// save's (core::State::player_name).
    pub player_name: String,
    pub map: String,
    pub position: Cell,
    pub facing: Cell,
    pub elevation: u8,
    pub dialogue: Option<(String, Vec<String>, usize)>,
    pub motion: Option<Motion>,
    pub running_shoes: bool,
    pub field_scripts: bool,
    pub script_locked: bool,
    /// How many warps (doors, stairs, cave mouths) the player has gone through: the field loads the map anew at each
    /// one, also at a warp that lands on the map it started on (FireRed's LoadMapFromWarp runs at every warp).
    pub warps: u32,
    pub pending_script: Option<(String, String)>,
    /// A shop clerk was talked to with story scripts off: the field tops Poké Balls up (its name).
    pub pending_clerk: Option<String>,
    /// A hidden item was pressed: the field puts its flag, item and quantity where its script reads them.
    pub pending_hidden: Option<HiddenItem>,
    /// A PC was booted up (A in front of an MB_PC tile): the boxes open after FireRed's line (BL-3011).
    pub pending_pc: bool,
    pub allow_diagonal: bool,
    pub flags: HashSet<String>,
    pub inventory: HashMap<String, u16>,
    pub ticks: u64,
    pub last_collision: Collision,
    /// The Pokemon the player rides (FireRed's bike avatar state, riding.rs): set by the BICYCLE or RIDE, cleared by the same use
    /// again or by a warp into a map that does not allow cycling; it moves at the mount's speed.
    pub mount: Option<riding::Mount>,
    /// The Pokemon that carries him on the water (surf.rs, RD-8): FireRed's SURFING avatar state. Set by the jump onto the water and by
    /// `surf::keep` (a way in that ends on the water), cleared by the jump onto the land; he moves at the run's speed on it.
    pub surf: Option<surf::Surfer>,
    /// A at the water he faces: what FireRed's script would be asked (surf.rs); the field answers it by its rules.
    pub pending_surf: Option<surf::Ask>,
    /// FireRed's FLAG_SYS_USE_STRENGTH as the technique rules set it (field_move::is_on, mirrored every frame by `surf::keep`): boulders move.
    pub strength: bool,
    /// High flight (flight.rs, FL-6): the sky he is in, if any. Set by X RISE on a flyer, ended by the landing.
    pub sky: Option<flight::Sky>,
    /// What the sky rules ask of the player's game (flight.rs Pass), copied by the field every frame.
    pub sky_pass: flight::Pass,
    /// The line a closed sky turned him round with (FL-9): the field says it once.
    pub sky_said: Option<String>,
    /// A boulder is being pushed (strength.rs): the cell it stands on and the way; the field takes it and moves the boulder.
    pub pending_push: Option<(Cell, Cell)>,
    /// Frames left of the player's walk in place while the boulder he pushes moves (PUSH_FRAMES at the start).
    pub pushing: u8,
    /// Where the free-moving player's body is while that controller drives (None in grid movement: the cell's centre).
    pub body: Option<[f32; 2]>,
    /// FireRed's dynamic warp (gSaveBlock1Ptr->dynamicWarp): where the doors of a lift ([`Map::dynamic_warps`]) lead. Set by the
    /// way into a lift (the cell the player stood on, SetupWarp: the floor he came from) and by the lift's script
    /// (`setdynamicwarp`: the floor he chose). The save keeps it (core::State::dynamic_warp).
    pub dynamic_warp: Option<(String, Cell)>,
    /// The last warp the player took was a fall through a hole (the cell he stepped on has MB_FALL_WARP, 0x66): the field reads it once
    /// when the map is made (FieldCB_FallWarpExit: landing on the water of the Seafoam Islands' B3F or B4F sets VAR_TEMP_1).
    pub fell: bool,
    /// The way the spinner floor is carrying the player (FireRed's PLAYER_AVATAR_FLAG_FORCED with its lastSpinTile): set when a
    /// step ends on a spinner tile, kept over the plain floor between, ended by a stopping tile or a wall.
    pub(super) spin: Option<Cell>,
    /// A spin step began since the field last asked: it plays the spin's sound (PlaySpinSound).
    pub spun: bool,
    /// WATERFALL is carrying him up (waterfall.rs, Task_UseWaterfall): he walks north, a tile at a time, while he stands on a waterfall.
    pub climbing: bool,
    pub(super) turn_ticks: u8,
    pub(super) continuous: bool,
    pub(super) pending_potion: bool,
}

/// The cell a warp puts the player on, and the way he then faces if the warp's cell moved him: a door and FireRed's down-left stair landing
/// both put him on the room-side cell to the south, an up stair or an arrow warp's tile on the cell to the north; the rest leave him on the
/// warp's own cell. Where a warp ends is one rule, for the step (`Game::arrive`) and for the landing question (flight::can_land).
pub fn arrival_cell(world: &World, map: &str, to: Cell) -> (Cell, Option<Cell>) {
    let m = world.map(map);
    let d = if [0x69, 0x6f].contains(&m.behavior(to)) {
        Some(SOUTH)
    } else if [0x65, 0x67].contains(&m.behavior(to)) {
        Some(NORTH)
    } else {
        None
    };
    match d {
        Some(d) if m.terrain_walkable(to.offset(d)) => (to.offset(d), Some(d)),
        _ => (to, None),
    }
}

impl Game {
    /// A new game, Story or Free play, where FireRed starts one (design BL-2859 V-8, 0.9.0 C-2): the map and tile of
    /// new_game.c WarpToPlayersRoom as the intro import holds them (the one source), facing south (overworld.c
    /// GetAdjustedInitialDirection: a warp with no direction onto plain floor); Pallet Town in a world without it.
    /// A new game begins as FireRed's does: without the RUNNING SHOES (the aide gives them in Pewter City); the rules' own grant is
    /// `Session::follow_shoes`, every frame.
    pub fn new_game(world: &World, intro: &intro::Intro) -> Self {
        match intro.start_in(world) {
            Some((map, cell)) => {
                let mut g = Self::new(world, &map);
                g.position = cell;
                g.elevation = world.map(&map).elevation(cell);
                g.facing = SOUTH;
                g.running_shoes = false;
                g
            }
            None => {
                let mut g = Self::new(world, "pallet");
                g.running_shoes = false;
                g
            }
        }
    }
    pub fn new(world: &World, id: &str) -> Self {
        let position = world.map(id).spawn;
        Self {
            escape_warp: None,
            dynamic_warp: None,
            fell: false,
            spin: None,
            spun: false,
            climbing: false,
            map: id.into(),
            position,
            facing: SOUTH,
            elevation: world.map(id).elevation(position),
            dialogue: None,
            motion: None,
            running_shoes: true,
            field_scripts: false,
            script_locked: false,
            warps: 0,
            pending_script: None,
            pending_clerk: None,
            pending_hidden: None,
            pending_pc: false,
            allow_diagonal: false,
            flags: HashSet::new(),
            inventory: HashMap::new(),
            ticks: 0,
            last_collision: Collision::None,
            mount: None,
            surf: None,
            pending_surf: None,
            strength: false,
            sky: None,
            sky_pass: flight::Pass::default(),
            sky_said: None,
            pending_push: None,
            pushing: 0,
            turn_ticks: 0,
            continuous: false,
            pending_potion: false,
            body: None,
            player_name: crate::core::DEFAULT_PLAYER_NAME.into(),
        }
    }
    pub fn busy(&self) -> bool {
        self.motion.is_some() || self.turn_ticks > 0 || self.pushing > 0 || self.script_locked || self.sky.as_ref().is_some_and(flight::Sky::moving)
    }
    /// Where the player's body is, for the people who must not step into it: the free controller's position while it
    /// stands in `position`'s cell, else the cell's centre.
    pub fn body_pos(&self) -> [f32; 2] {
        self.body.filter(|b| free::cell(*b) == self.position).unwrap_or([self.position.0 as f32, self.position.1 as f32])
    }
    /// Riding is allowed where the player stands: the map's header allows cycling and the tile does not forbid it
    /// (FieldUseFunc_Bike: Overworld_IsBikingAllowed and IsBikingDisallowedByPlayer; MB_RUNNING_DISALLOWED).
    pub fn can_ride_here(&self, world: &World) -> bool {
        let m = world.map(&self.map);
        self.surf.is_none() && m.allow_cycling && riding::bike_tile(m.behavior(self.position)) != riding::BikeTile::Forbidden
    }
    /// GetOnOffBike, getting on: false (nothing changes) where riding is not allowed.
    pub fn get_on(&mut self, world: &World, mount: riding::Mount) -> bool {
        if !self.can_ride_here(world) {
            return false;
        }
        self.mount = Some(mount);
        true
    }
    pub fn tick(&mut self, world: &World, input: Input) {
        self.body = None;
        self.ticks += 1;
        self.sky_tick();
        // GetAdjustedInitialTransitionFlags: a map that does not allow cycling puts the player on foot, whatever brought him in.
        if self.mount.is_some() && (!world.map(&self.map).allow_cycling || self.surf.is_some()) {
            self.mount = None;
        }
        if let Some(m) = &mut self.motion {
            m.ticks += 1;
            if m.ticks >= m.duration {
                let m = self.motion.take().unwrap();
                self.map = m.target_map;
                self.position = m.to;
                self.update_elevation(world);
                self.arrive(world);
            }
            return;
        }
        if self.turn_ticks > 0 {
            self.turn_ticks -= 1;
            return;
        }
        // Task_BumpBoulder: he walks in place until the boulder has taken its step.
        if self.pushing > 0 {
            self.pushing -= 1;
            return;
        }
        // The spinner floor carries him on: no key is read while it does (TryUpdatePlayerSpinDirection comes before the keypad).
        if self.spin_step(world) {
            return;
        }
        if input.interact {
            // FL-11: nothing on the ground happens to a high flyer: no one is talked to from the air.
            if self.sky.is_none() {
                self.interact(world);
            }
            return;
        }
        if self.script_locked {
            return;
        }
        if self.dialogue.is_some() {
            return;
        }
        // The rise and the landing take his keys (FL-6).
        if self.sky.as_ref().is_some_and(flight::Sky::moving) {
            return;
        }
        // The Cycling Road's slope pulls him down it (BikeInputHandler_Normal comes with the keypad, after A and before the walk).
        if self.slope_step(world, &input) {
            return;
        }
        let Some(d) = input.direction else {
            self.continuous = false;
            return;
        };
        let diagonal = d.0.abs() == 1 && d.1.abs() == 1;
        if ![NORTH, SOUTH, EAST, WEST].contains(&d) && !(self.allow_diagonal && diagonal) {
            return;
        }
        // CheckMovementInputNotOnBike: a fresh direction turns in place; continuous movement can turn directly. On the bike
        // (BikeInputHandler_Normal, _Turning) the same input is BikeTransition_TurnDirection = PlayerFaceDirection, one frame
        // with no wait: he faces it and moves on the next tick.
        if d != self.facing && !self.continuous {
            self.facing = d;
            self.turn_ticks = if self.mount.is_some() { 0 } else { 7 };
            return;
        }
        self.facing = d;
        // FL-7: high up nothing collides; the only edges are the world's and a closed sky's.
        if self.sky.is_some() {
            if !diagonal {
                self.sky_step(world, d);
            }
            return;
        }
        self.last_collision = collision(world, &self.map, self.position, self.elevation, d);
        // FL-4: a low flyer with SURF on goes out over the water and comes in from it, as the same press moves it on the land.
        if self.last_collision == Collision::Elevation && self.skims() {
            let ahead = world.destination(&self.map, self.position.offset(d));
            if ahead.is_some_and(|(m, q)| (world.map(&m).water(q) || world.map(&self.map).water(self.position)) && !world.map(&m).npcs.iter().any(|n| n.claims(q))) {
                self.last_collision = Collision::None;
            }
        }
        // CheckForObjectEventCollision: land ahead of a surfing player is a jump onto it (CanStopSurfing); an object ahead is pushed when
        // it is a boulder and STRENGTH is on (TryPushBoulder). Both are for the four ways, as FireRed's.
        let acted = !diagonal
            && match self.last_collision {
                Collision::Elevation => self.stop_surfing(world, d),
                Collision::Npc => self.push_boulder(world, d),
                _ => false,
            };
        if acted {
            return;
        }
        // GetBikeCollisionAt: the bike rides onto cracked ice whatever else the tile's collision says.
        if self.mount.is_some() {
            let ahead = world.destination(&self.map, self.position.offset(d));
            if ahead.is_some_and(|(m, c)| riding::bike_tile(world.map(&m).behavior(c)) == riding::BikeTile::Passes) {
                self.last_collision = Collision::None;
            }
        }
        let distance = if self.last_collision == Collision::Ledge {
            2
        } else {
            1
        };
        if ![Collision::None, Collision::Ledge].contains(&self.last_collision) {
            self.continuous = false;
            return;
        }
        let Some((target, to)) = world.destination(
            &self.map,
            self.position.offset(Cell(d.0 * distance, d.1 * distance)),
        ) else {
            return;
        };
        if distance == 2 && !world.map(&target).walkable(to) {
            return;
        }
        // GetBikeCollisionAt: a tile that forbids biking is impassable for the bike.
        if self.mount.is_some() && riding::bike_tile(world.map(&target).behavior(to)) == riding::BikeTile::Forbidden {
            self.continuous = false;
            return;
        }
        let running = input.run
            && self.running_shoes
            && world.map(&self.map).allow_running
            && world.map(&self.map).behavior(self.position) != 0x0a;
        // Riding moves at the mount's own speed (PlayerWalkFast at the bicycle's, the run's below the line), whatever the B button
        // says; a ledge is jumped as on foot.
        let ridden = self.surf.map(|_| surf::TICKS_PER_TILE).or_else(|| self.mount.map(riding::Mount::ticks_per_tile));
        self.motion = Some(Motion {
            from: self.position,
            to,
            target_map: target,
            ticks: 0,
            duration: if distance == 2 {
                32
            } else if let Some(t) = ridden {
                if diagonal { u8::try_from(u16::from(t) * 23 / 16).unwrap_or(u8::MAX) } else { t }
            } else if diagonal {
                if running { 11 } else { 23 }
            } else if running {
                8
            } else {
                16
            },
            jump: distance == 2,
        });
        self.continuous = true;
    }
    pub(super) fn update_elevation(&mut self, world: &World) {
        let e = world.map(&self.map).elevation(self.position);
        if e != 0 && e != 15 {
            self.elevation = e;
        }
    }
    pub(super) fn arrive(&mut self, world: &World) {
        // FL-14: doors, stairs and warps are tiles; the air has none.
        if self.sky.is_some() {
            self.continuous = false;
            return;
        }
        let here = world.map(&self.map);
        // A lift's door (a warp of FireRed's to MAP_DYNAMIC) goes where the dynamic warp says; the other warps go where they go.
        let dynamic = if here.dynamic_warps.contains(&self.position) { self.dynamic_warp.clone() } else { None };
        let ordinary = here.warps.iter().find(|w| w.at == self.position).map(|w| (w.map.clone(), w.to));
        if let Some((to_map, to)) = dynamic.or(ordinary) {
            // SetupWarp (field_control_avatar.c 982-983): a warp into a lift's door remembers the cell it was taken from, on the
            // map it was taken from, as the lift's dynamic warp: the way out of the lift goes back to the floor it came from.
            if world.map(&to_map).dynamic_warps.contains(&to) {
                self.dynamic_warp = Some((self.map.clone(), self.position));
            }
            self.update_escape_warp(world, &to_map);
            self.fell = here.behavior(self.position) == MB_FALL_WARP;
            self.map = to_map;
            self.position = to;
            self.spin = None;
            self.warps = self.warps.wrapping_add(1);
            // Clear door thresholds; stair destinations stay on the original warp coordinate.
            let (cell, facing) = arrival_cell(world, &self.map, self.position);
            self.position = cell;
            if let Some(d) = facing {
                self.facing = d;
            }
            self.update_elevation(world);
            self.continuous = false;
        } else {
            self.entered_cell(world);
        }
    }
    /// A step has ended on this cell. A spinner tile starts the spin the way it points, a stopping tile ends it, and any other
    /// floor leaves it as it is (TryUpdatePlayerSpinDirection: lastSpinTile is only replaced by another spinner tile).
    pub fn entered_cell(&mut self, world: &World) {
        let behavior = world.map(&self.map).behavior(self.position);
        if let Some(d) = spin_direction(behavior) {
            self.spin = Some(d);
        } else if behavior == MB_STOP_SPINNING {
            self.spin = None;
        }
    }
    /// Whether the spinner floor is carrying the player on.
    pub fn spinning(&self) -> bool {
        self.spin.is_some()
    }
    /// The pose RED has in the spin step under way (sAnim_Spin*: four poses, two ticks each, counter-clockwise from above),
    /// None when no spin step is.
    pub fn spin_facing(&self) -> Option<Cell> {
        let (m, d) = (self.motion.as_ref()?, self.spin?);
        let start = match d {
            // The animations begin on the way he goes for south and north, and on the opposite pose for east and west
            // (sAnim_SpinWest starts facing east, sAnim_SpinEast facing west).
            WEST => EAST,
            EAST => WEST,
            other => other,
        };
        let at = SPIN_POSES.iter().position(|p| *p == start)?;
        Some(SPIN_POSES[(at + usize::from(m.ticks / 2)) % SPIN_POSES.len()])
    }
    /// ForcedMovement_SpinRight .. Down (field_player_avatar.c): while the spinner floor carries him, the player takes his next step
    /// the way it points, at the run's pace (MOVE_SPEED_FAST_1), whatever key is held. A wall or a person ahead ends it
    /// (DoForcedMovement: ForcedMovement_None) and his keys are read again. (FireRed's DoForcedMovement would jump a ledge ahead and keep
    /// the slide, and a bicycle spins as RED does, but no map with spinners has a ledge tile (0x38 to 0x3b), and all three, the Hideout's B2F and
    /// B3F and the Viridian Gym, are indoor maps with allow_cycling off, where a ridden mount is put down on the way in: not built.) While a script runs or words are on screen no step is
    /// taken (overworld.c 1403-1414: player_step is not called while the field controls are locked, so a trainer who sees him
    /// mid-slide stops him where the step ended), and the slide goes on the way it was once the script is over
    /// (PLAYER_AVATAR_FLAG_FORCED and lastSpinTile are kept, TryUpdatePlayerSpinDirection takes it up again). Returns whether a
    /// step began.
    pub fn spin_step(&mut self, world: &World) -> bool {
        // WATERFALL carries him on (waterfall_3/4: while his tile is a waterfall he walks north again, whatever stands in the way).
        if self.climbing {
            return self.climb_step(world);
        }
        // A surfer on a water current is carried the same way (ForcedMovement_PushedBy*Current: PlayerRideWaterCurrent, MOVE_SPEED_FAST_2).
        let (d, frames, spinning) = match self.spin {
            Some(d) => (d, 8, true),
            None => match surf::current_direction(world.map(&self.map).behavior(self.position)).filter(|_| self.surf.is_some()) {
                Some(d) => (d, surf::CURRENT_TICKS, false),
                None => return false,
            },
        };
        if self.motion.is_some() {
            return false;
        }
        if self.script_locked || self.dialogue.is_some() {
            return false;
        }
        self.last_collision = collision(world, &self.map, self.position, self.elevation, d);
        let ahead = world.destination(&self.map, self.position.offset(d));
        let Some((target, to)) = ahead.filter(|_| self.last_collision == Collision::None) else {
            self.spin = None;
            return false;
        };
        self.facing = d;
        self.continuous = true;
        self.spun = spinning;
        self.motion = Some(Motion { from: self.position, to, target_map: target, ticks: 0, duration: frames, jump: false });
        true
    }
    /// The Cycling Road's slope (bike.c BikeInputHandler_Normal, _Slope, BikeTransition_Downhill and _Uphill): on a pull-down tile
    /// (MB_CYCLING_ROAD_PULL_DOWN, and its grass) a rider is taken south with no key held, or with DOWN, at MOVE_SPEED_FASTER
    /// (`SLOPE_TICKS` a tile; a ledge ahead is jumped, anything else in the way stops him). Any other direction, or any direction with B
    /// held, is the way back up: a plain walk (PlayerWalkNormal, sixteen ticks a tile) where nothing is in the way. B held with no
    /// direction leaves him where he is (the ordinary rules). Returns whether a step began or the keys were spent on the slope.
    pub fn slope_step(&mut self, world: &World, input: &Input) -> bool {
        // Only the bicycle is pulled (bike.c): a rider on a Pokemon (Let's Go's ride) is not on a bike and is not taken down the slope.
        if !self.mount.is_some_and(|m| m.species == riding::Mount::BICYCLE) || self.motion.is_some() || self.script_locked || self.dialogue.is_some() {
            return false;
        }
        if !is_pull_down(world.map(&self.map).behavior(self.position)) {
            return false;
        }
        // (The bike takes no diagonal: FireRed's keypad gives it one of four.)
        let (d, downhill) = match (input.direction, input.run) {
            (None, false) | (Some(SOUTH), false) => (SOUTH, true),
            (Some(d), _) if [NORTH, SOUTH, EAST, WEST].contains(&d) => (d, false),
            _ => return false,
        };
        self.facing = d;
        self.last_collision = collision(world, &self.map, self.position, self.elevation, d);
        let ledge = downhill && self.last_collision == Collision::Ledge;
        if self.last_collision != Collision::None && !ledge {
            // Blocked (or, going up, a ledge): the step does not happen. With a key held it is his keys that were spent; on the way
            // down with none held, the ordinary rules go on (he faces south and stays).
            self.continuous = false;
            return input.direction.is_some();
        }
        let distance = if ledge { 2 } else { 1 };
        let Some((target, to)) = world.destination(&self.map, self.position.offset(Cell(d.0 * distance, d.1 * distance))) else {
            return false;
        };
        if distance == 2 && !world.map(&target).walkable(to) {
            return false;
        }
        // GetBikeCollisionAt: a tile that forbids biking is impassable for the bike.
        if riding::bike_tile(world.map(&target).behavior(to)) == riding::BikeTile::Forbidden {
            self.continuous = false;
            return input.direction.is_some();
        }
        self.motion = Some(Motion {
            from: self.position,
            to,
            target_map: target,
            ticks: 0,
            duration: if ledge { 32 } else if downhill { SLOPE_TICKS } else { 16 },
            jump: ledge,
        });
        self.continuous = true;
        true
    }
    /// UpdateEscapeWarp (overworld.c 639-649, called at every map warp, field_control_avatar.c 980): from an outdoor map into
    /// one that is not (and not out of VIRIDIAN FOREST), the escape warp is the warp's own cell, one cell south of it unless
    /// the player faces south as he takes it (the cell in front of a door).
    pub(super) fn update_escape_warp(&mut self, world: &World, to: &str) {
        if world.map(&self.map).outdoors() && !world.map(to).outdoors() && self.map != "viridian_forest" {
            let delta = i32::from(self.facing != SOUTH);
            self.escape_warp = Some((self.map.clone(), Cell(self.position.0, self.position.1 + delta)));
        }
    }
    pub fn interact(&mut self, world: &World) {
        if self.busy() {
            return;
        }
        if let Some((_, lines, i)) = &mut self.dialogue {
            *i += 1;
            if *i == lines.len() {
                self.dialogue = None;
                if self.pending_potion {
                    *self.inventory.entry("ITEM_POTION".into()).or_default() += 1;
                    self.flags.insert("FLAG_GOT_POTION_ON_ROUTE_1".into());
                    self.pending_potion = false;
                }
            }
            return;
        }
        let m = world.map(&self.map);
        let q = self.position.offset(self.facing);
        if self.facing.0 != 0
            && self.facing.1 != 0
            && (!m.walkable(self.position.offset(Cell(self.facing.0, 0)))
                || !m.walkable(self.position.offset(Cell(0, self.facing.1))))
        {
            return;
        }
        // field_control_avatar.c: with nobody on the tile ahead and a counter there, the person
        // behind the counter is the one talked to (a nurse, a clerk).
        let q = if m.behavior(q) == MB_COUNTER && !m.npcs.iter().any(|n| n.at == q) { q.offset(self.facing) } else { q };
        self.interact_at(world, q);
        // Nothing of the cell's own answered: the water in front of him (GetInteractedWaterScript comes last).
        if !self.script_locked && self.dialogue.is_none() && self.pending_clerk.is_none() && !self.pending_pc && self.pending_hidden.is_none() {
            self.interact_water(world);
        }
    }
    pub fn interact_at(&mut self, world: &World, q: Cell) {
        if self.busy() || self.dialogue.is_some() {
            return;
        }
        let m = world.map(&self.map);
        if let Some(n) = m.npcs.iter().find(|n| n.at == q) {
            let service = m.service(n);
            // A nurse and Mom run their original script even with story scripts off (D-41).
            if self.field_scripts || service == Some(Service::Heal) {
                // Mom with the story scripts off: straight to her "rest a while" branch. The story
                // gate before it (the rival battle in Oak's lab) belongs to the story the player
                // turned off (D-41).
                let script = if !self.field_scripts && n.graphics == "OBJ_EVENT_GFX_MOM" { format!("{}Heal", n.script) } else { n.script.clone() };
                self.pending_script = Some((script, n.name.clone()));
                self.script_locked = true;
                return;
            }
            if service == Some(Service::Balls) {
                self.pending_clerk = Some(n.name.clone());
                return;
            }
            let mut lines = n.lines.clone();
            // Native port of Route1_EventScript_MartClerk's one-time item/flag branch.
            if n.script == "Route1_EventScript_MartClerk" {
                if self.flags.contains("FLAG_GOT_POTION_ON_ROUTE_1") {
                    lines = vec![
                        "Please come see us if you need\nPOKé BALLS for catching POKéMON.".into(),
                    ];
                } else {
                    lines.push(format!("{} obtained the POTION!", self.player_name));
                    lines.push(format!("{} put the POTION away in\nthe BAG's ITEMS POCKET.", self.player_name));
                    self.pending_potion = true;
                }
            }
            if lines.is_empty() {
                lines.push("This interaction is not available in this slice yet.".into());
            }
            self.dialogue = Some((n.name.clone(), lines, 0));
        } else if let Some(s) = m.signs.iter().find(|s| s.at == q) {
            if self.field_scripts {
                self.pending_script = Some((s.script.clone(), String::new()));
                self.script_locked = true;
                return;
            }
            let lines = if s.lines.is_empty() {
                vec!["This interaction is not available in this slice yet.".into()]
            } else {
                s.lines.clone()
            };
            self.dialogue = Some(("".into(), lines, 0));
        } else if let Some(h) = m.hidden.iter().find(|h| h.at == q && (h.elevation == self.elevation || h.elevation == 0)) {
            // A hidden item (GetInteractedBackgroundEventScript, field_control_avatar.c 496-506; the cell's event at the
            // player's height or at height 0, GetBackgroundEventAtPosition 1101-1113): pressed facing any way, its
            // script EventScript_HiddenItemScript. Only with the story's scripts.
            if self.field_scripts {
                self.pending_hidden = Some(h.clone());
                self.pending_script = Some(("EventScript_HiddenItemScript".into(), String::new()));
                self.script_locked = true;
            }
        } else if self.field_scripts && bed_cells(&self.map).contains(&q) {
            // The bed (TD-5): rest until night or morning, one question; only with the story's scripts (it is a script).
            self.pending_script = Some((BED_SCRIPT.into(), String::new()));
            self.script_locked = true;
        } else if m.behavior(q) == MB_PC {
            // A on a PC starts FireRed's script (field_control_avatar.c: EventScript_PC); with the story's scripts off the
            // boxes open as before (BL-3011).
            if self.field_scripts {
                self.pending_script = Some(("EventScript_PC".into(), String::new()));
                self.script_locked = true;
            } else {
                self.pending_pc = true;
            }
        }
    }
    pub fn cancel_dialogue(&mut self) {
        self.dialogue = None;
        self.pending_potion = false;
    }
}
