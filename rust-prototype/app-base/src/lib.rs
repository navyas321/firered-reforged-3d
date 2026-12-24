//! The types of the game's program that every module of it shares, below all of them: the simulation the field and the battle both read
//! and write, the markers the drawing finds its parts by, and the few plain helpers they use (crate split step 1, design/BUILD-crate-split.md).
//! Moved out of main.rs as they were; only their visibility changed, so a module outside this crate reads and builds them.
/// Every line the game prints also goes into the memory of its last lines that a report of a problem carries (RP-4, report.rs). The one
/// macro of the game: the program (`#[macro_use] extern crate fr3d_app_base`) and this package both use it, so it stands in for std's everywhere.
/// The line is written by the game's log writer (`log_out`, off the frame: no system waits for the disk).
#[macro_export]
macro_rules! eprintln {
    () => { $crate::print_line(::std::string::String::new(), false) };
    ($($t:tt)*) => {{
        $crate::print_line(::std::format!($($t)*), true)
    }};
}

/// One line of the game's `eprintln!`: into the memory of its last lines (`kept`; not the empty line), then to the log writer.
pub fn print_line(line: String, kept: bool) {
    if kept {
        log_line(&line);
    }
    firered_native_prototype::log_out::line(line);
}

pub mod gltf_textures;
pub mod gpu_watch;
pub mod hand_back;
pub mod input_gate;
pub mod motion_probe;
pub mod move_kit;
pub mod name_entry;
pub mod prompt_keys;
pub mod story_smoke_boulders;
pub mod trade_cable;
pub mod welcome;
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
/// A player's game is always the story: FireRed's scripts and the map's scenes run, and the quick start gives nothing.
/// The old Free play mode (the quick start's team, scripts only with MAP SCENES on) has left the game. Set when a game
/// starts or loads; the two switches are not in OPTION.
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
/// What one frame may upload while a cover or a full darkness hides the frames (a long frame there is not seen): 16 times the usual limit, never none.
/// With no limit at all a map's whole load (462 textures, 1.5 GB of the card's memory in 3 s) went to the GPU in a frame or two and the driver ended the run
/// (a graphics exception, the device lost, 12-21).
pub const DARK_ASSET_BYTES_PER_FRAME: usize = 64 << 20;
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
pub const TEST_FLAGS: [&str; 36] = [
    "--capture", "--pad-smoke", "--motion-probe", "--grass-smoke", "--roam-smoke", "--model-sheet",
    "--model-load-probe", "--look-sheet", "--style-sheet", "--bot", "--smoke", "--diagonal-smoke", "--free-smoke",
    "--field-smoke", "--scene-smoke", "--team-smoke", "--service-smoke", "--shop-smoke", "--battle-flow-smoke", "--launcher-smoke",
    "--story-smoke", "--choice-smoke", "--bill-smoke", "--reel", "--own-smoke", "--pc-smoke", "--exhibit-smoke", "--ride-smoke", "--slot-smoke", "--dense-smoke", "--stutter-smoke", "--report-smoke", "--long-run", FORCE,
    // The state-maker (state_maker.rs): no window, never the player's settings. Its other words (--out, --from, --skipped-leg, --bug) only
    // ever come with it, so they are not test flags of their own.
    "--make-state",
    // A start at a story scene (state_maker::scene): it reads and writes no save.
    "--scene",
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

/// The game's last lines (RP-4), kept in memory as they are written: everything the game prints to its
/// error stream goes through [`eprintln!`] (below), which writes the line to stderr and into this store; the report of a problem carries it.
#[derive(Resource, Clone, Default)]
pub struct GameLog(pub std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<String>>>);

/// Lines kept (RP-4).
pub const LINES: usize = 300;

/// The one store of the game's last lines, filled from the first line on (before the app exists).
static LOG: std::sync::OnceLock<GameLog> = std::sync::OnceLock::new();
pub fn game_log() -> &'static GameLog {
    LOG.get_or_init(GameLog::default)
}
/// One line the game printed (the crate's `eprintln!` comes through here).
pub fn log_line(line: &str) {
    for l in line.lines() {
        game_log().push(l);
    }
}

impl GameLog {
    pub fn lines(&self) -> Vec<String> {
        self.0.lock().map(|l| l.iter().cloned().collect()).unwrap_or_default()
    }
    /// Adds one line, dropping the oldest past `LINES`.
    pub fn push(&self, line: &str) {
        if let Ok(mut l) = self.0.lock() {
            l.push_back(line.trim_end().to_string());
            while l.len() > LINES {
                l.pop_front();
            }
        }
    }
}

use std::path::PathBuf;

#[derive(Resource)]
pub struct Preferences {
    /// The player's own switches as the preferences file holds them (#110's read, point 1). A way of playing (a
    /// Story or a Free play game, Y-8) sets the values used while playing, below, and never these: only these are saved.
    pub own: Own,
    pub field_scripts: bool,
    /// Wild Pokémon appear in tall grass: always on in a player's game; the test runs switch it off (no OPTION row).
    pub wild_encounters: bool,
    /// Field speed: 1, 2 or 4 (Z / left stick click cycles it; saved).
    pub game_speed: u8,
    /// The one-time "how to change it back" line after the first speed change (D-24).
    pub speed_hint: SpeedHint,
    /// Wild Pokémon walk in the grass (on, the default) or appear by classic random steps (off).
    pub roaming: bool,
    /// BATTLE STYLE (N-7): SET (true) never offers a change after a trainer's Pokémon faints; SHIFT
    /// (false, FireRed's default) does.
    pub battle_set: bool,
    /// The intro film has been shown on this install (D-1662: ahead of the launcher once).
    pub intro_film_seen: bool,
    /// The version whose line about the player's game files was shown (BL-2928 A3: once per version).
    pub import_line: String,
    /// 0.6.0's AUTOSAVE line, no longer read (AUTOSAVE is a rule, H-16): kept as it was in config.ini.
    pub autosave: bool,
    pub actor_scenes: bool,
    pub red_model: bool,
    pub character_animation: bool,
    pub trainer_models: bool,
    pub pokemon_models: bool,
    pub letsgo_scenery: bool,
    pub effects: bool,
    pub quick_start: bool,
    pub battle_3d: bool,
    pub letsgo_shading: bool,
    pub native_state: bool,
    pub battle_slice: bool,
    pub source_art: bool,
    pub music: bool,
    /// The two volume rows of OPTION SOUND, 0 to 10 (W-3, Z-6).
    pub music_volume: u8,
    pub sound_volume: u8,
    pub free_move: bool,
    pub diagonal: bool,
    pub third_person: bool,
    pub captured: bool,
    pub pitch: f32,
    pub orbit: bool,
    pub smooth: bool,
    pub angle: f32,
    pub menu: bool,
    pub reset_pending: bool,
    /// The launcher is open or closed this frame (BL-3014): the start menu and the Team screen stay shut.
    pub title: bool,
    /// Borderless fullscreen (display.rs).
    pub fullscreen: bool,
    /// The player hid the field text box with F1 / View. Not saved: every run starts with it shown.
    pub hud_hidden: bool,
    /// The fullscreen value config.ini holds. `--fullscreen` / `--windowed` change only
    /// `fullscreen` for that run, so saving another setting does not store the override.
    pub saved_fullscreen: bool,
    /// GPU PREPROCESSING (BL-3098, D-255): Bevy's GPU mesh preprocessing, `gpu_preprocessing=` in config.ini, on
    /// when the line is missing. Read once, before the window is made; a change takes effect at the next start.
    pub gpu_preprocessing: bool,
    /// The value config.ini held when the game started: OPTION says the change waits for the next start.
    pub gpu_preprocessing_at_start: bool,
    /// DENSE PARTICLES (0.11.0 L7, ML-9): fire, smoke, spray and sparks as GPU particles (dense.rs), `dense_particles=` in
    /// config.ini; a missing line is dense::DENSE_DEFAULT (decided by the frame-time counts, dense_smoke.rs).
    pub dense_particles: bool,
    pub path: PathBuf,
}
/// A volume row's value from config.ini: 0 to 10, 10 (full) when the line is missing or not a number.
fn volume_line(ini: &str, key: &str) -> u8 {
    ini.lines().find_map(|l| l.strip_prefix(key)).and_then(|v| v.trim().parse::<u8>().ok()).map_or(10, |v| v.min(10))
}
/// Whether the game starts in borderless fullscreen: the saved `fullscreen=` line when config.ini has one (0 is the player's own
/// choice of a window), else on (a fresh copy's first start, D-1271). Setup's box starts ticked by the same rule.
pub fn fullscreen_from_ini(ini: &str) -> bool {
    ini.lines().find_map(|l| l.trim().strip_prefix("fullscreen=")).map_or(true, |v| v.trim() != "0")
}
impl Preferences {
    pub fn load(path: PathBuf) -> Self {
        let ini = std::fs::read_to_string(&path).unwrap_or_default();
        let own = Own { scenes: ini.contains("actor_scenes=1"), scripts: ini.contains("field_scripts=1"), quick_start: !ini.contains("quick_start=0") };
        Self {
            own,
            field_scripts: own.scripts,
            // Wild Pokémon are part of the game: no row switches them off, and a stored wild_encounters=0 is read as on (0.10.1).
            wild_encounters: true,
            // Every launch starts at 1x: a saved 4x left players stuck fast without knowing why
            // (D-24). An old game_speed= line is ignored, and dropped on the next save.
            game_speed: 1,
            speed_hint: SpeedHint::default(),
            roaming: !ini.contains("roaming=0"),
            battle_set: ini.contains("battle_style=set"),
            autosave: ini.contains("autosave=1"),
            intro_film_seen: ini.contains("intro_film_seen=1"),
            import_line: ini.lines().find_map(|l| l.strip_prefix("import_line=")).unwrap_or_default().trim().to_string(),
            actor_scenes: own.scenes,
            red_model: !ini.contains("red_model=0"),
            character_animation: !ini.contains("character_animation=0"),
            trainer_models: !ini.contains("trainer_models=0"),
            pokemon_models: !ini.contains("pokemon_models=0"),
            letsgo_scenery: !ini.contains("letsgo_scenery=0"),
            effects: !ini.contains("effects=0"),
            quick_start: own.quick_start,
            battle_3d: !ini.contains("battle_3d=0"),
            letsgo_shading: !ini.contains("letsgo_shading=0"),
            native_state: ini.contains("native_state=1"),
            // The practice battle against the rival is for hidden runs and tests, which set this themselves: no key, button or
            // row starts it in a player's game, and a stored battle_slice= is not read (0.10.1, BL-3198).
            battle_slice: false,
            source_art: !ini.contains("source_textures=0"),
            music: ini.contains("music=1"),
            music_volume: volume_line(&ini, "music_volume="),
            sound_volume: volume_line(&ini, "sound_volume="),
            free_move: !ini.contains("free_movement=0"),
            diagonal: !ini.contains("diagonal_movement=0"),
            third_person: !ini.contains("third_person=0"),
            captured: true,
            pitch: firered_native_prototype::riding::CAMERA_PITCH,
            orbit: !ini.contains("camera_rotation=0"),
            smooth: !ini.contains("smooth_movement=0"),
            angle: 0.,
            menu: false,
            reset_pending: false,
            title: false,
            fullscreen: fullscreen_from_ini(&ini),
            hud_hidden: false,
            saved_fullscreen: fullscreen_from_ini(&ini),
            gpu_preprocessing: !ini.contains("gpu_preprocessing=0"),
            gpu_preprocessing_at_start: !ini.contains("gpu_preprocessing=0"),
            dense_particles: dense_setting::from_ini(&ini),
            path,
        }
    }
    /// Switch between windowed and borderless fullscreen, and remember it.
    pub fn toggle_fullscreen(&mut self) {
        self.fullscreen = !self.fullscreen;
        self.saved_fullscreen = self.fullscreen;
        self.save();
    }
    pub fn save(&self) {
        let text = format!(
            "[Prototype]\nfield_scripts={}\nnative_state={}\nbattle_slice={}\nsource_textures={}\nmusic={}\nfree_movement={}\ndiagonal_movement={}\nthird_person={}\ncamera_rotation={}\nsmooth_movement={}\n",
            u8::from(self.own.scripts),
            u8::from(self.native_state),
            u8::from(self.battle_slice),
            u8::from(self.source_art),
            u8::from(self.music),
            u8::from(self.free_move),
            u8::from(self.diagonal),
            u8::from(self.third_person),
            u8::from(self.orbit),
            u8::from(self.smooth)
        );
        let text = format!("{text}actor_scenes={}\nred_model={}\n", u8::from(self.own.scenes), u8::from(self.red_model));
        let text = format!("{text}character_animation={}\ntrainer_models={}\npokemon_models={}\n", u8::from(self.character_animation), u8::from(self.trainer_models), u8::from(self.pokemon_models));
        let text = format!("{text}letsgo_scenery={}\neffects={}\nquick_start={}\nbattle_3d={}\nletsgo_shading={}\n", u8::from(self.letsgo_scenery), u8::from(self.effects), u8::from(self.own.quick_start), u8::from(self.battle_3d), u8::from(self.letsgo_shading));
        let text = format!(
            "{text}fullscreen={}\nwild_encounters={}\nroaming={}\nbattle_style={}\nautosave={}\n",
            u8::from(self.saved_fullscreen),
            u8::from(self.wild_encounters),
            u8::from(self.roaming),
            if self.battle_set { "set" } else { "shift" },
            u8::from(self.autosave)
        );
        let text = format!("{text}gpu_preprocessing={}\nmusic_volume={}\nsound_volume={}\ndense_particles={}\n", u8::from(self.gpu_preprocessing), self.music_volume, self.sound_volume, u8::from(self.dense_particles));
        let text = if self.import_line.is_empty() { text } else { format!("{text}import_line={}
", self.import_line) };
        let text = if self.intro_film_seen { format!("{text}intro_film_seen=1\n") } else { text };
        if let Err(e) = std::fs::write(&self.path, text) {
            eprintln!("Cannot save prototype settings: {e}");
        }
    }
}

/// The DENSE PARTICLES row's saved value (moved out of dense.rs as it was; dense.rs says `pub use` of both).
pub mod dense_setting {
    /// Whether DENSE PARTICLES is on for a player who has no saved choice: decided by the frame-time counts (dense_smoke.rs,
    /// 0.11.0 L7 point 2): on only if no frame costs more than 8 ms over the plain run on this PC (see dense_smoke.rs for the
    /// numbers and what still stalls).
    pub const DENSE_DEFAULT: bool = false;

    /// The row's value from config.ini: the saved line, else [`DENSE_DEFAULT`].
    pub fn from_ini(ini: &str) -> bool {
        if ini.contains("dense_particles=1") {
            true
        } else if ini.contains("dense_particles=0") {
            false
        } else {
            DENSE_DEFAULT
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_keeps_its_last_lines() {
        let log = GameLog::default();
        for i in 0..LINES + 5 {
            log.push(&format!("line {i}\n"));
        }
        let l = log.lines();
        assert_eq!(l.len(), LINES);
        assert_eq!(l[0], "line 5");
        assert_eq!(l.last().unwrap(), &format!("line {}", LINES + 4));
    }

    /// A settings file that cannot be written says so in the game's log (the line the report of a problem carries): the write goes to a folder.
    #[test]
    fn a_failed_save_of_the_settings_writes_its_line_to_the_log() {
        let wanted = "Cannot save prototype settings: ";
        let count = || game_log().lines().iter().filter(|l| l.starts_with(wanted)).count();
        let before = count();
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-app-base-save-fails-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        Preferences::load(dir.to_path_buf()).save();
        assert!(count() > before, "the failed save wrote no line to the log");
    }
    /// D-1271: no `fullscreen` line starts the game in fullscreen; a saved 0 is the player's window and stays.
    #[test]
    fn a_missing_fullscreen_line_is_fullscreen_and_a_saved_zero_stays() {
        assert!(fullscreen_from_ini(""));
        assert!(fullscreen_from_ini("[Prototype]\nmusic=1\n"));
        assert!(fullscreen_from_ini("[Prototype]\nfullscreen=1\n"));
        assert!(!fullscreen_from_ini("[Prototype]\nmusic=1\nfullscreen=0\nautosave=1\n"));
        assert!(!fullscreen_from_ini("fullscreen=0\r\n"));
    }
    /// The DENSE PARTICLES row: the saved line decides, else the default.
    #[test]
    fn the_dense_particles_row_reads_its_saved_line() {
        assert!(dense_setting::from_ini("dense_particles=1
"));
        assert!(!dense_setting::from_ini("dense_particles=0
"));
        assert_eq!(dense_setting::from_ini("music_volume=3
"), dense_setting::DENSE_DEFAULT);
    }
    /// A line written with the game's `eprintln!` is in the store the report reads, one entry a line, in order.
    #[test]
    fn the_games_eprintln_tees_into_the_log() {
        eprintln!("app-base tee test: first {}", 1);
        eprintln!("app-base tee test: second\napp-base tee test: and a third");
        // Only this test's own lines: the log is the whole process's, and another test may print between them (a failed save of the settings does).
        let lines: Vec<String> = game_log().lines().into_iter().filter(|l| l.starts_with("app-base tee test:")).collect();
        assert_eq!(lines, ["app-base tee test: first 1", "app-base tee test: second", "app-base tee test: and a third"]);
    }
}
