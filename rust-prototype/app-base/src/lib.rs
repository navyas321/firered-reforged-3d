//! The types of the game's program that every module of it shares, below all of them: the simulation the field and the battle both read
//! and write, the markers the drawing finds its parts by, and the few plain helpers they use (crate split step 1, design/BUILD-crate-split.md).
//! Moved out of main.rs as they were; only their visibility changed, so a module outside this crate reads and builds them.
use bevy::prelude::*;
use firered_native_prototype::{Cell, Game, Input, World};

#[derive(Resource)]
pub struct Simulation {
    /// A door, stair or scripted warp was just taken: fade.rs darkens and lifts (BL-2859 V-6).
    pub went_through: bool,
    pub free: firered_native_prototype::free::Controller,
    pub free_vector: [f32; 2],
    pub free_active: bool,
    /// Free-movement position (x, z, height) before the latest tick, for drawing between ticks.
    pub free_prev: Option<[f32; 3]>,
    pub world: World,
    pub game: Game,
    pub displayed: Vec3,
    /// Draw between ticks (BL-2867); `--no-blend` turns it off for the motion probe's comparison.
    pub blend: bool,
    /// Game ticks run this frame (roaming Pokémon advance on the same ticks).
    pub ticks: u32,
    pub accumulator: f64,
    pub controls: Input,
    pub moving: bool,
    pub dirty: bool,
}
impl Simulation {
    /// Moves the player to another place (BL-2926): map, tile, facing and height. A movement in
    /// progress is cancelled, the free-movement position is rebuilt from the tile (a whiteout that
    /// set only the tile left free movement on the old map, where every step was blocked), and the
    /// screen cuts to the new place instead of sliding there. Every way to another place goes through
    /// here (BL-2935): doors and stairs, scripted warps, whiteout, I'm stuck and loading a save.
    ///
    /// A placement onto the map the player is already on counts as a map load, as a warp onto the same map does (FireRed's LoadMapFromWarp
    /// reloads the map and every object event with it, so a person never stands on, or steps into, the player's cell): `Game::warps` goes up, and
    /// the field loads the map's people afresh. One rule for every caller, a run's placement included.
    pub fn place(&mut self, map: &str, cell: Cell, facing: Option<Cell>) {
        if self.game.map == map {
            self.game.warps = self.game.warps.wrapping_add(1);
        }
        self.put(map, cell, facing);
    }
    /// A landing from the sky (flight's fall, FL-13): the map is already drawn under him and he comes down on it, so this is movement and not a
    /// warp. The map's people keep their cells and no entry script runs: the same placement as `place`, without the warp count.
    pub fn land(&mut self, map: &str, cell: Cell) {
        self.put(map, cell, None);
    }
    fn put(&mut self, map: &str, cell: Cell, facing: Option<Cell>) {
        // The door sequence of an arrival goes on when this is the placement of the arrival itself (the same cell of the same map: the
        // field's move function seeing the way through); any other placement ends it, with him shown.
        if self.game.door_exit.as_ref().is_some_and(|d| d.map != map || d.cell != cell) {
            self.game.door_exit = None;
            self.game.door_hidden = false;
        }
        self.game.map = map.into();
        self.game.position = cell;
        if let Some(f) = facing {
            self.game.facing = f;
        }
        // FireRed's rule, as a step uses it: a tile of height 0 or 15 (any height, a bridge) keeps the
        // height the player had.
        let e = self.world.map(map).elevation(cell);
        if e != 0 && e != 15 {
            self.game.elevation = e;
        }
        self.game.motion = None;
        self.free = firered_native_prototype::free::Controller::new(&self.game);
        self.free_prev = None;
        self.dirty = true;
    }
}
/// After the first game-speed change in a session, the text box says once how to change it back.
#[derive(Default, Clone, Copy)]
pub struct SpeedHint {
    pub given: bool,
    /// Seconds the line still shows.
    pub left: f32,
}
/// The text box always shows while it carries something to read or answer.
/// Y-8 (0.10.0 S-3): the game is played as its save says. Story: FireRed's scripts and the map's scenes run, and the
/// quick start gives nothing (Y-9). Free play: as before 0.10.0: the quick start's team; the scripts run only with
/// MAP SCENES on (ADVANCED), which needs them. Set when a game starts or loads; the two switches are not in OPTION.
/// The player's own switches that a way of playing overrides while it is played: MAP SCENES, and the scripts and
/// quick start values the file holds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Own {
    pub scenes: bool,
    pub scripts: bool,
    pub quick_start: bool,
}
#[derive(Component)]
pub struct PlayerPart(pub Vec3);
#[derive(Component)]
pub struct SceneCamera;
#[derive(Component)]
pub struct Hud;
/// The field's text panel (presentation.rs): FireRed's dialogue box while a line is said, the game's own wide panel
/// for its hints, notices and errors (BL-3214).
#[derive(Component)]
pub struct TextPanel;
/// The colour behind the field (the sky where the dome does not reach); black in a cave (SF-10, letsgo_material::sky).
pub const FIELD_SKY: Color = Color::srgb(137. / 255., 201. / 255., 225. / 255.);
/// What one frame may upload of meshes and textures to the GPU (the soft limit of `RenderAssetBytesPerFrame`: an asset is never cut).
pub const RENDER_ASSET_BYTES_PER_FRAME: usize = 4 << 20;
/// The next field speed after `speed`: 1x -> 2x -> 4x -> 1x.
pub fn next_game_speed(speed: u8) -> u8 {
    match speed {
        1 => 2,
        2 => 4,
        _ => 1,
    }
}
/// The hidden test switch: fire the lost-device path at this many milliseconds after start (a test flag).
pub const FORCE: &str = "--force-device-loss-at-ms";
/// Command-line flags that make a run a test run: silent, with test settings (every `--battle...` flag
/// is one too). Keep every test mode here: `test_run` decides from this list alone.
pub const TEST_FLAGS: [&str; 34] = [
    "--capture", "--pad-smoke", "--motion-probe", "--grass-smoke", "--roam-smoke", "--model-sheet",
    "--model-load-probe", "--look-sheet", "--style-sheet", "--bot", "--smoke", "--diagonal-smoke", "--free-smoke",
    "--field-smoke", "--scene-smoke", "--team-smoke", "--service-smoke", "--shop-smoke", "--battle-flow-smoke", "--launcher-smoke",
    "--story-smoke", "--choice-smoke", "--bill-smoke", "--own-smoke", "--pc-smoke", "--exhibit-smoke", "--ride-smoke", "--slot-smoke", "--dense-smoke", "--stutter-smoke", "--report-smoke", "--long-run", FORCE,
    // The state-maker (state_maker.rs): no window, never the player's settings. Its other words (--out, --from, --skipped-leg, --bug) only
    // ever come with it, so they are not test flags of their own.
    "--make-state",
];

/// A test run (TEST_FLAGS, or any `--battle...` flag): silent, never the player's settings.
pub fn test_run(args: &[String]) -> bool {
    args.iter().any(|a| TEST_FLAGS.contains(&a.as_str()) || a.starts_with("--battle"))
}
pub fn cell_position(p: Cell) -> Vec3 {
    Vec3::new(p.0 as f32, 0., p.1 as f32)
}
/// The text with the characters the UI font (Poppins, BL-2961 U-3) lacks replaced. Poppins writes é,
/// the ellipsis and curly quotes, so "POKéMON" is written as FireRed writes it; only the gender signs
/// have no glyph there and become the signs fonts' own male and female signs.
pub fn font_safe(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            // No glyph in Poppins: the signs fonts draw them as FireRed does (make_signs_font.py).
            '\u{2640}' => out.push(firered_native_prototype::FEMALE_SIGN),
            '\u{2642}' => out.push(firered_native_prototype::MALE_SIGN),
            _ => out.push(c),
        }
    }
    out
}
