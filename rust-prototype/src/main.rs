#![cfg_attr(not(test), windows_subsystem = "windows")]
/// Every line the game prints also goes into the memory of its last lines that a report of a problem carries (RP-4, report.rs): the
/// game's one `eprintln!` is the base package's (app-base), which stands in for std's in every module of this program.
#[macro_use]
extern crate fr3d_app_base;
mod asset_read;
mod zone_effects;
mod battle_weather;
mod camera_glide;
mod cell_screen;
mod zone_scene;
mod bag_draw;
mod item_balls;
mod boxes_screen;
mod ride_field;
mod field_fx_draw;
mod field_move_use;
mod follow_field;
mod surf_field;
mod flight_field;
mod bag_screen;
mod escape_scene;
mod itemfinder_scene;
mod vs_seeker_scene;
mod fishing_scene;
mod choice_screen;
mod slot_screen;
mod slot_smoke;
mod choice_smoke;
mod bill_smoke;
mod reel;
mod pc_smoke;
mod teleporter_screen;
mod ferry_screen;
mod ss_anne_screen;
mod push_pose;
mod truck_draw;
mod desk_egg;
mod desk_egg_shape;
mod battle_director;
mod battle_flow_smoke;
mod battle_sight;
mod battle_strip;
mod battle_onlookers;
mod sound_proof;
mod battle_screen;
use fr3d_app_base::hand_back;
mod item_flow;
mod cpu_copies;
mod picture_share;
mod gpu_surface;
use fr3d_app_base::gpu_watch;
mod battle_stage;
mod move_look;
mod made_light;
mod made_material;
mod made_play;
mod scene_depth;
mod bend_layer;
mod screen_layer;
mod move_screen;
use fr3d_app_base::move_kit;
mod looks_smoke;
mod trainer_look;
mod display;
mod letsgo_material;
mod world_material;
mod material_moves;
#[cfg(all(test, feature = "shader-check"))]
mod shader_compile;
mod evolution_screen;
use fr3d_app_base::trade_cable;
mod trade_cable_screen;
mod trade_scene;
mod hatch_screen;
mod after_catch;
mod closing_card;
mod ui_cries;
mod scripted_battle;
mod teachy_tv;
mod teachy_tv_bag;
mod teachy_tv_battle;
mod heal_screen;
mod pc_screen;
mod exhibit;
mod daynight_scene;
mod braille_window;
mod weather_screen;
mod field_hud;
mod field_screen;
mod legend_look;
mod gamepad;
use fr3d_app_base::input_gate;
mod menu_sounds;
mod music;
#[cfg(test)]
mod map_census;
mod script_music;
mod sound_device;
mod billboard;
mod models;
mod door_panels;
mod scene_anim;
mod files;
mod imports;
mod intro_film_play;
mod launcher;
mod launcher_smoke;
mod report_smoke;
mod party_balls;
mod title_gate;
mod battle_blur;
mod battle_wipes;
mod teachy_tv_screen;
mod story_smoke;
mod sun_log;
mod story_order;
mod state_maker;
mod story_buy;
mod story_heal;
use fr3d_app_base::story_smoke_boulders;
mod story_smoke_cascade;
mod story_smoke_flute;
mod story_smoke_soul;
mod story_smoke_marsh;
mod story_smoke_thunder;
mod story_smoke_league;
mod story_smoke_sevii;
mod story_smoke_after;
mod story_smoke_volcano;
// The play test's route (playtest-route.json) and the watcher that writes a bug's record the moment it is hit (0.18.0). The route's readers
// for the runner and the state-maker come with their own pieces.
#[allow(dead_code)]
mod story_route;
mod story_legs_static;
mod story_winnable;
mod story_watch;
mod story_smoke_rainbow;
mod menu_repeat;
use fr3d_app_base::prompt_keys;
// The look's numbers shared with Setup (SETUP-new-look.md SL-9); the game reads ui_tokens, a test keeps them equal.
#[allow(dead_code)]
mod palette;
mod dex_model;
mod fade;
mod mosaic;
#[cfg(test)]
mod first_frame_tests;
mod feedback;
mod darkness;
mod battle_start;
mod versus_backdrop;
mod scenery_fit;
mod crossing_log;
mod gpu_uploads;
mod scenery_loaded;
mod softlock;
mod persistence;
mod recap;
mod quest_tell;
#[cfg(test)]
mod rules_parity_bin;
mod presentation;
mod slice_start;
mod setup_marker;
mod story_bot;
mod smoke;
mod smoke_clock;
use fr3d_app_base::motion_probe;
mod grass_smoke;
mod roaming;
mod shiny_sparkle;
mod size_aura;
mod roam_smoke;
mod walk_stills;
mod script_stills;
mod talk_stills;
mod model_sheet;
mod model_probe;
mod look_sheet;
mod dense;
mod dense_smoke;
mod walk_check;
mod long_run;
mod world_shots;
mod far_land;
mod world_fill;
mod portraits;
mod start_menu;
mod screens_up;
mod style_sheet;
mod ui_icons;
mod ui_parts;
mod ui_tokens;
mod list_window;
use fr3d_app_base::name_entry;
mod mon_pic;
mod money_sign;
// Oak's welcome (0.10.0 S-3): its steps (welcome) and its screen (welcome_screen).
use fr3d_app_base::welcome;
mod stage_scale;
mod bindings;
mod controls_screen;
mod scene_chain;
mod welcome_screen;
mod option_screen;
mod pokedex_screen;
mod pokemon_screen;
mod team_screen;
mod level_up_panel;
mod hall_of_fame_screen;
mod help_filter;
mod help_maps;
mod help_flow;
mod help_screen;
mod help_system;
mod help_tables;
mod help_texts;
mod league_light;
mod town_map_screen;
mod diploma_screen;
mod trainer_card;
mod easy_chat_draw;
mod mail_card;
mod fame_screen;
mod report;
mod team_smoke;
mod service_smoke;
mod shop_draw;
mod shop_screen;
mod shop_smoke;
mod ride_smoke;
mod stutter_smoke;
mod own_smoke;
mod exhibit_smoke;
mod smoke_report;
mod flat_check;
mod sky_band;
mod still_camera;
mod pick;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bevy::{
    asset::AssetApp,
    prelude::*,
    render::view::screenshot::Screenshot,
    winit::{UpdateMode, WinitSettings},
};
use firered_native_prototype::{Cell, Game, Input, TICK_HZ, World};
use std::path::PathBuf;
use fr3d_app_base::{FIELD_SKY, Hud, Own, PlayerPart, Preferences, DARK_ASSET_BYTES_PER_FRAME, RENDER_ASSET_BYTES_PER_FRAME, SceneCamera, Simulation, SpeedHint, TEST_FLAGS, TextPanel, cell_position, font_safe, next_game_speed, test_run};

/// Whether this run uses GPU preprocessing (BL-3098, D-255): the player's setting, unless the hidden
/// `--no-gpu-preprocessing` switch (BL-3081's measurements) turns it off for this run.
fn gpu_preprocessing_on(setting: bool, hidden_off: bool) -> bool {
    setting && !hidden_off
}
/// This run's choice from the settings and the command line. It only reads the settings: the hidden switch is
/// never written back, and the game never changes the setting by itself (D-255).
fn gpu_preprocessing_for_run(p: &Preferences, args: &[String]) -> bool {
    gpu_preprocessing_on(p.gpu_preprocessing, args.iter().any(|a| a == "--no-gpu-preprocessing"))
}
/// BL-3117: GPU PREPROCESSING off is the CPU path everywhere. `PbrPlugin::use_gpu_instance_buffer_builder: false`
/// only moves the mesh instances to the CPU: on a card with compute shaders Bevy 0.17 still gives every 3D view's
/// opaque and alpha-mask phases GPU batch sets (core_3d extract_core_3d_camera_phases: the card's
/// GpuPreprocessingSupport), and the CPU batcher (no_gpu_preprocessing::batch_and_prepare_binned_render_phase)
/// puts nothing in those ("Dynamic uniform batch sets should be used when GPU preprocessing is off"). So no solid
/// part was drawn and only the blended ones (sorted, batched apart) were: 142 of 151 portraits empty, the 9 drawn
/// exactly the kinds with fire or wings. With the setting off this says the card has no GPU preprocessing, after
/// the render plugins have read it, so each view's phases are the CPU path's own. Holds whether the setting is off.
struct CpuPreprocessingEverywhere(bool);
impl Plugin for CpuPreprocessingEverywhere {
    fn build(&self, _: &mut App) {}
    fn finish(&self, app: &mut App) {
        if !self.0 {
            return;
        }
        use bevy::render::batching::gpu_preprocessing::{GpuPreprocessingMode, GpuPreprocessingSupport};
        if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
            render.insert_resource(GpuPreprocessingSupport { max_supported_mode: GpuPreprocessingMode::None });
        }
    }
}
/// The next value of a volume row: left and right step by one without wrapping; A, Space and Enter step up and
/// come round from 10 to 0.
pub(crate) fn next_volume(value: u8, direction: i8, wraps: bool) -> u8 {
    let v = i16::from(value.min(10)) + i16::from(direction.signum());
    if v > 10 { if wraps { 0 } else { 10 } } else { v.max(0) as u8 }
}
/// Whether the field holds the player, so that his keys and stick move nobody, in grid and free movement alike: a
/// script is running; a trainer has seen him (FireRed locks the field from the "!" to the battle, trainer_see.c); or a
/// map is being entered and no line is up (a line that is up, the whiteout's, still takes its A).
fn player_is_held(script_running: bool, trainer_has_seen: bool, entering: bool, line_up: bool) -> bool {
    script_running || trainer_has_seen || (entering && !line_up)
}


#[derive(Resource)]
struct Capture {
    path: Option<String>,
    frame: u32,
    /// Seconds of real time before the picture (--capture-after), else frame 160.
    after: Option<f32>,
    /// The frame the picture was asked for.
    shot_frame: Option<u32>,
}
/// Coloured lines after the text box's text (the Team screen's slots: a fainted one is greyed).
#[derive(Component)]
struct HudLine(usize);
/// The text box's speaker chip and its name (presentation.rs).
#[derive(Component)]
struct SpeakerChip;
#[derive(Component)]
struct SpeakerText;
/// The text box's text colour, and the grey of a fainted Pokemon's line.
// The text box's ink (step L7: the parts' colours).
const HUD_TEXT: Color = ui_tokens::INK;
const HUD_GREY: Color = ui_tokens::INK_SOFT;
/// The corner badge shown while the game runs faster than 1x (D-24), and its text.
#[derive(Component)]
struct SpeedBadge;
#[derive(Component)]
struct SpeedBadgeText;
/// Whether the field text box is on screen this frame (hud() decides, battle_stage::hud_style applies).
#[derive(Resource)]
struct TextBoxShown(bool);

/// What a film's bot run keeps of a player's own game, each by its flag and off without it: `--free-move` (free movement, a player's
/// default, in place of the grid) and `--roaming` (wild Pokémon in the grass and walking about). Arrows move him smoothly under
/// `--free-move`: `walk <way> <n>` counts the cells entered, `walkto <x> <y>` arrives at a cell.
fn film_flags(args: &[String], prefs: &mut Preferences) {
    let has = |flag: &str| args.iter().any(|a| a == flag);
    if !has("--bot") {
        return;
    }
    if has("--free-move") {
        prefs.free_move = true;
        prefs.third_person = true;
    }
    if has("--roaming") {
        prefs.wild_encounters = true;
        prefs.roaming = true;
    }
}

/// MOVE FREELY walks the player by `free::Controller`: only with the third-person camera. One place says it; the walking and OPTION both ask here.
pub(crate) fn free_walk_active(free_move: bool, third_person: bool) -> bool {
    free_move && third_person
}
/// DIAGONAL STEPS changes a step only on the grid walk (not while `free_walk_active`) with the third-person camera, whose direction it widens.
pub(crate) fn diagonal_steps_apply(third_person: bool, free_active: bool) -> bool {
    third_person && !free_active
}
/// SMOOTH MOVEMENT changes how a step is drawn only on the grid walk (not while `free_walk_active`).
pub(crate) fn smooth_movement_applies(free_active: bool) -> bool {
    !free_active
}

/// The game that stands behind the launcher is nobody's choice: a player picks a save or a new game on the title, and each pick makes
/// its own session. So the one behind it writes nothing (QUIT on the title must not leave an AUTOSAVE of it), and the quick start's
/// 1 / 2 / 3 on the title gives it nothing.
fn stand_behind_the_launcher(session: &mut persistence::Session, p: &mut Preferences) {
    session.active = false;
    p.quick_start = false;
}

/// A player's game always runs the story (FREE PLAY has left the game): FireRed's scripts and the map's scenes, and no quick start. Not the
/// player's own switches: config.ini's values are read and written back unchanged, and nothing a player plays obeys them.
fn play_the_story(p: &mut Preferences) {
    (p.field_scripts, p.actor_scenes, p.quick_start) = (true, true, false);
}

/// A session just made takes the game's place (a load, a new game, the next scene): the field, the battle and the walk begin again.
fn swap_in(p: &mut Preferences, s: &mut Simulation, field: &mut field_screen::Field, battle: &mut battle_screen::Screen, session: &mut persistence::Session) {
    play_the_story(p);
    field.reset_world(s);
    *field = field_screen::Field::new(session.state.rng.next16()).on(&s.world);
    battle.active = false;
    s.free = firered_native_prototype::free::Controller::new(&s.game);
    s.free_vector = [0., 0.];
    let (map, cell, facing) = (s.game.map.clone(), s.game.position, s.game.facing);
    s.place(&map, cell, Some(facing));
    s.dirty = true;
}

/// The box is up only while there is something in it: a line, a notice, a hint. A running script that walks the player or
/// waits for an effect has none up (FireRed's closemessage and the message box exist only while a message is printed).
fn text_box_needed(p: &Preferences, s: &Simulation, session: &persistence::Session, _field: &field_screen::Field) -> bool {
    p.menu
        || s.game.dialogue.is_some()
        || slice_start::needs_starter(p, session)
        || !session.error.is_empty()
        || p.speed_hint.left > 0.
        || session.notice.is_some()
}
/// The field is free: no script runs and nothing is in the box. The controls bar, the hint and the calm moments of
/// loading belong to a free field; a script that walks the player, plays an effect or waits has none of them, and no
/// empty box either (FireRed shows neither during a scene).
fn field_free(p: &Preferences, s: &Simulation, session: &persistence::Session, field: &field_screen::Field) -> bool {
    !field.active() && !session.recap.active() && !text_box_needed(p, s, session, field)
}

/// The height the player is drawn at: what he stands on at his place (`Scenery::stand`: the ground the map draws, or on a water cell the
/// water's surface, BUG-6d255100) and what lifts him there (a jump's arc, free movement's own height). The one answer for a played step, a
/// grid step and a script's step. A step (`step`: its cells and how far it has gone) that begins or ends on water he floats on goes from the
/// one height to the other over the step: the jump onto the water and off it, never a jump at the cell's edge.
fn drawn_y(scenery: Option<&models::Scenery>, on: bool, map: &firered_native_prototype::Map, x: f32, z: f32, rise: f32, step: Option<(Cell, Cell, f32)>) -> f32 {
    let Some(s) = scenery else { return rise };
    if let Some((from, to, t)) = step {
        let at = |c: Cell| s.afloat_on(on, map, c.0 as f32, c.1 as f32);
        if at(from).is_some() || at(to).is_some() {
            let (a, b) = (s.stand(on, map, from.0 as f32, from.1 as f32), s.stand(on, map, to.0 as f32, to.1 as f32));
            return rise + a + (b - a) * t;
        }
    }
    rise + s.stand(on, map, x, z)
}
/// The step under way on the map he is on, for `drawn_y`: its cells and how far it has gone (`t`).
fn step_of(game: &Game, t: Option<f32>) -> Option<(Cell, Cell, f32)> {
    game.motion.as_ref().filter(|m| m.target_map == game.map).map(|m| (m.from, m.to, t.unwrap_or_else(|| m.progress())))
}
#[cfg(test)]
mod surfer_float_tests {
    use super::*;

    /// A Let's Go scenery of one map for the test: its ground flat at `ground`, the files' water drawn at `top` on every one of FireRed's
    /// water cells, the map's scenes standing at 0.6.
    fn scenery(world: &World, id: &str, ground: f32, top: f32) -> models::Scenery {
        let m = world.map(id);
        let mut h = models::Heights::new(1, m.width(), m.height(), vec![ground; m.width() * m.height()]);
        for z in 0..m.height() as i32 {
            for x in 0..m.width() as i32 {
                if m.water(Cell(x, z)) {
                    h.water_top.insert((x, z), top);
                }
            }
        }
        let mut sc = models::Scenery::default();
        sc.heights.insert(id.into(), h);
        sc.bases.insert(id.into(), 0.6);
        sc
    }
    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    /// BUG-6d255100 (K19.1): RED surfing at Route 23 (10, 95) was drawn on the ground, the bed under the sea (1.37 in the 0.20.5 import's files,
    /// the sea's surface 2.75), so he, his LAPRAS and the camera were 1.38 under the water; at Pallet's pond (K18.1) on the land the model draws
    /// over its cells, 0.5 over the water. FireRed draws the surfer on the water: on a water cell he stands on the surface of the water the map
    /// draws (Scenery::stand, the camera with him); on land on the ground; a jump onto the water or off it goes from the one to the other over
    /// the jump, never by a jump at the cell's edge; a water cell the map draws no water on, and the scenery off, keep the ground.
    #[test]
    fn a_surfer_his_carrier_and_the_camera_stand_on_the_surface_of_the_water_the_map_draws() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("route23");
        assert!(m.water(Cell(10, 95)), "K19.1's place is water");
        let sc = scenery(&world, "route23", 1.37, 2.75);
        let y = |x: f32, z: f32, rise: f32, step| drawn_y(Some(&sc), true, m, x, z, rise, step);
        assert!(near(y(10., 95., 0., None), 2.75 + 0.6), "on the sea's surface, not on its bed: {}", y(10., 95., 0., None));
        let ways = [Cell(1, 0), Cell(-1, 0), Cell(0, 1), Cell(0, -1)];
        let (land, sea) = (0..m.height() as i32)
            .flat_map(|z| (0..m.width() as i32).map(move |x| Cell(x, z)))
            .filter(|c| m.walkable(*c) && !m.water(*c))
            .find_map(|c| ways.iter().map(|d| Cell(c.0 + d.0, c.1 + d.1)).find(|n| m.water(*n)).map(|n| (c, n)))
            .expect("land beside Route 23's water");
        assert!(near(y(land.0 as f32, land.1 as f32, 0., None), 1.37 + 0.6), "on land, on the ground");
        let at = |t: f32| (land.0 as f32 + (sea.0 - land.0) as f32 * t, land.1 as f32 + (sea.1 - land.1) as f32 * t);
        for t in [0., 0.25, 0.49, 0.51, 0.75, 1.] {
            let (x, z) = at(t);
            let rise = firered_native_prototype::jump_rise(true, t);
            let want = rise + 1.97 + (3.35 - 1.97) * t;
            assert!(near(y(x, z, rise, Some((land, sea, t))), want), "the jump onto the water at {t}: {} against {want}", y(x, z, rise, Some((land, sea, t))));
            let (x, z) = at(1. - t);
            assert!(near(y(x, z, rise, Some((sea, land, t))), rise + 3.35 + (1.97 - 3.35) * t), "the jump off it at {t}");
        }
        assert!(near(drawn_y(Some(&sc), false, m, 10., 95., 0., None), 0.), "the Let's Go scenery off: FireRed's own flat field, as before");
        let mut dry = scenery(&world, "route23", 1.37, 2.75);
        dry.heights.get_mut("route23").unwrap().water_top.remove(&(10, 95));
        assert!(near(drawn_y(Some(&dry), true, m, 10., 95., 0., None), 1.97), "a water cell the map draws no water on: the ground");
        // Pallet's pond: the land its model draws over the pond's cells stands 0.5 over the water; he goes down onto the water.
        let pallet = world.map("pallet");
        assert!(pallet.water(Cell(10, 19)), "FireRed's pond is x 7-10, rows 17-19");
        let sc = scenery(&world, "pallet", 0.0, -0.5);
        assert!(near(drawn_y(Some(&sc), true, pallet, 10., 19., 0., None), -0.5 + 0.6), "on Pallet's pond, not on the land over it");
    }

    /// BUG-6d255100: which water a surfer and a swimmer float on (Scenery::afloat): a pond's level on its cells (S-17, the game's own sheet); else
    /// the higher of the files' water top (moved as the scene is, C32) and the harbour's sea; a swimmer's water line is on it too (C36).
    #[test]
    fn the_water_floated_on_is_the_ponds_else_the_higher_of_the_files_top_and_the_harbours_sea() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut sc = scenery(&world, "route23", 1.37, 2.75);
        assert!(near(sc.afloat(true, "route23", 10., 95.).unwrap(), 3.35));
        assert!(near(sc.surface(true, "route23", 10., 95.), 3.35), "a swimmer's water line is on the drawn water, not the ground less a pool's depth");
        assert_eq!(sc.afloat(false, "route23", 10., 95.), None, "the scenery off");
        assert_eq!(sc.afloat(true, "pallet", 10., 19.), None, "a map with no height file");
        let h = sc.heights.get_mut("route23").unwrap();
        h.moved = vec![0.25; h.columns() * h.rows()];
        assert!(near(sc.afloat(true, "route23", 10., 95.).unwrap(), 3.6), "the files' water is moved with the scene");
        sc.heights.get_mut("route23").unwrap().water = Some(3.0);
        assert!(near(sc.afloat(true, "route23", 10., 95.).unwrap(), 3.6), "the files' water over the harbour's sea");
        sc.heights.get_mut("route23").unwrap().water = Some(4.0);
        assert!(near(sc.afloat(true, "route23", 10., 95.).unwrap(), 4.6), "the harbour's sea over the files' water");
        sc.heights.get_mut("route23").unwrap().ponds = vec![(2.0, vec![(10, 95)])];
        assert!(near(sc.afloat(true, "route23", 10., 95.).unwrap(), 2.6), "a pond's own sheet on its cells");
        let h = sc.heights.get_mut("route23").unwrap();
        h.ponds.clear();
        h.water = None;
        h.water_top.clear();
        assert_eq!(sc.afloat(true, "route23", 10., 95.), None, "no water drawn");
        assert!(near(sc.surface(true, "route23", 10., 95.), 1.37 + 0.6 - firered_native_prototype::swim::POOL_DEPTH), "a room's pool, as before");
    }
    /// A made zone's height on a water cell is the water's surface (what one surfs on, where its sheet lies): a swimmer's water line is there,
    /// not a room pool's depth under it (the Cerulean Gym's swimmer lay under her pool, only the top of her head out).
    #[test]
    fn a_swimmer_in_a_made_zone_floats_on_its_water_not_under_it() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut gym = world.map("cerulean_gym").clone();
        let width = gym.width();
        let wet = (0..gym.height()).flat_map(|z| (0..width).map(move |x| Cell(x as i32, z as i32))).find(|c| gym.water(*c)).unwrap();
        gym.heights = vec![0.; width * gym.height()];
        gym.heights[wet.1 as usize * width + wet.0 as usize] = -0.28;
        let mut sc = models::Scenery::default();
        sc.zones.insert("gym".into(), gym);
        let (x, z) = (wet.0 as f32, wet.1 as f32);
        assert!(near(sc.surface(true, "gym", x, z), -0.28), "the zone's water, not {}", sc.surface(true, "gym", x, z));
        assert!(near(sc.surface(true, "gym", x + 0.4, z), -0.28), "the sheet is flat up to the cell's edge");
    }
}
/// Where a game started on Route 1 (`--route`, the field smokes) puts the player: the Pallet end of the route.
const ROUTE1_START: Cell = Cell(12, 36);
fn main() {
    let args: Vec<String> = std::env::args().collect();
    // `--long-run-report <dir>`: the verdict on the files a long run left (also one that died), no window (long_run.rs).
    if let Some(dir) = args.iter().position(|a| a == "--long-run-report").and_then(|i| args.get(i + 1)) {
        std::process::exit(long_run::report_dir(std::path::Path::new(dir)));
    }
    // The panic hook comes first, before the asset threads or any pool exist: a panic on any thread of the game (the IO and compute pools too)
    // writes its entry into crash-log.txt.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if gpu_watch::ending() {
            loop {
                std::thread::park();
            }
        }
        // The guard of the swap chain texture runs Bevy's acquire and names its panic itself (`gpu_surface`).
        if gpu_surface::guarding() {
            return;
        }
        // A panic of presenting the texture, or of a surface torn down under a frame (wgpu's `Surface::present`): written down, and the game ends
        // with the exit code of a lost device, never an abort.
        let text = gpu_surface::panic_text(info.payload());
        if firered_native_prototype::surface_guard::is_surface_panic(&text) {
            gpu_surface::end(&format!("the surface failed: {text}"));
        }
        // An entry in crash-log.txt first (a windowed game's standard error is seen by nobody), then the default report, after the
        // lines the game gave before the panic (log_out.rs).
        firered_native_prototype::crash_log::record_panic(info);
        firered_native_prototype::log_out::flush();
        default_hook(info);
    }));
    // The game's log lines are written by a thread of their own (log_out.rs): no system waits for the disk. Every way out of main, the
    // panic hook and every exit write the lines given before them first.
    firered_native_prototype::log_out::start();
    let _log = firered_native_prototype::log_out::FlushOnDrop;
    // BL-3081: the start's moment and kind, for a device lost in a test's first seconds; and no panic text from
    // other threads while that ends the game.
    gpu_watch::mark_start(test_run(&args));
    let base = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    // A long run keeps the game's crash log in its own folder, where its verdict reads it (long_run.rs).
    let long_dir = args.iter().position(|a| a == "--long-run").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    if args.iter().any(|a| a == "--long-run") && long_dir.as_ref().is_none_or(|d| d.to_string_lossy().starts_with("--")) {
        eprintln!("long-run: --long-run wants a folder");
        firered_native_prototype::log_out::exit(2);
    }
    if let Some(d) = &long_dir {
        if let Err(e) = std::fs::create_dir_all(d) {
            eprintln!("long-run: {}: {e}", d.display());
            firered_native_prototype::log_out::exit(2);
        }
    }
    firered_native_prototype::crash_log::set_dir(long_dir.as_deref().unwrap_or(&base));
    // The play test's watcher: a story-smoke run's panic is written down (story-fault.json) before the game dies.
    if args.iter().any(|a| a == "--story-smoke") {
        story_watch::arm_panic_hook(&base);
    }
    // BL-3107: Setup at work in this folder: say so and close, before any window (never in a test run).
    if setup_marker::stop_if_updating(&base, test_run(&args)) {
        return;
    }
    // A smoke's old result file goes before anything can fail, so it cannot pass for this run's.
    smoke_report::clear(&base, &args);
    let asset_root = if base.join("assets").is_dir() {
        base.join("assets")
    } else {
        PathBuf::from("assets")
    };
    let path = firered_native_prototype::data_file(&base, "world.json");
    let data_from = std::time::Instant::now();
    // A shot run plays no story, yet its pictures show the people a new game's story shows (Data::new_game_people).
    let people = args.iter().any(|a| a == "--shots").then(|| {
        use firered_native_prototype::{actors, core, field};
        actors::Data::source().new_game_people(&core::Data::source(), &field::Data::source()).expect("a new game's people")
    });
    // 2.0.0: the made world Setup makes is read where it stands (world_zone::folder); FR3D_WORLD_ZONES names another folder, "0" none.
    let zones = firered_native_prototype::world_zone::folder(std::env::var_os(firered_native_prototype::world_zone::SETTING), &asset_root);
    let world = match firered_native_prototype::world_zone::places(zones.as_deref(), &path, &|map, n| n.always_there() || people.as_ref().is_some_and(|p| p.contains(&(map.to_string(), n.local_id)))) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("World data error: {e}");
            firered_native_prototype::log_out::exit(1)
        }
    };
    let world_ms = data_from.elapsed().as_millis();
    let battle_from = std::time::Instant::now();
    // E-1d (D-370): every battle is the battle engine's, on FireRed's own scripts (battle_all.json beside
    // world.json). Without it there is no battle, so the game stops here as for the world's data.
    match firered_native_prototype::battle_data::BattleData::load(&path.with_file_name("battle_all.json")) {
        Ok(all) => firered_native_prototype::engine::enable(all),
        Err(e) => {
            eprintln!("Battle data error: {e}");
            firered_native_prototype::log_out::exit(1)
        }
    }
    let battle_ms = battle_from.elapsed().as_millis();
    let intro_from = std::time::Instant::now();
    // S-3: Oak's welcome, FireRed's texts and names (intro.json beside world.json); a Story game cannot start without it.
    let intro = match firered_native_prototype::intro::Intro::load(&path.with_file_name("intro.json")) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("Intro data error: {e}");
            firered_native_prototype::log_out::exit(1)
        }
    };
    let intro_ms = intro_from.elapsed().as_millis();
    let shops_from = std::time::Instant::now();
    // S-6: the marts and the shop's words (shops.json beside world.json); a clerk's `pokemart` cannot open without it.
    let shops = match firered_native_prototype::shops::Shops::load(&path.with_file_name("shops.json")) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Shop data error: {e}");
            firered_native_prototype::log_out::exit(1)
        }
    };
    title_gate::note(format!(
        "data {} ms (world {world_ms}, battle {battle_ms}, intro {intro_ms}, shops {})",
        data_from.elapsed().as_millis(),
        shops_from.elapsed().as_millis()
    ));
    // 0.18.0 (the play test): `--make-state <route file>#<leg> --out <path>` makes a state a leg starts from, and ends, before any window.
    if let Some(code) = state_maker::run(&args, &world, &intro) {
        firered_native_prototype::log_out::exit(code);
    }
    // D-1522: the moves Setup made as their own games made them (letsgo_effects/made).
    firered_native_prototype::made_move::install(&asset_root);
    // O4 (MO-37, MO-39): a player with Let's Go has its effects manifest Setup made on this PC (assets/letsgo_effects): the rows it dresses are
    // installed before anything draws. With FireRed alone there is no manifest and every row plays as the file has it.
    if let Some(fx) = firered_native_prototype::letsgo_dress::read(&asset_root) {
        let rows = firered_native_prototype::letsgo_dress::dress_all(firered_native_prototype::move_looks::looks(), &fx);
        let (pictures, _) = firered_native_prototype::letsgo_dress::needed(&rows);
        move_kit::set_external(pictures.iter().map(|s| format!("{}{s}", firered_native_prototype::letsgo_dress::PICTURE_PREFIX)).collect());
        firered_native_prototype::move_looks::install_dress(rows);
    }
    if args.iter().any(|v| v == "--check") {
        persistence::check_world(&world, &base).expect("Native field startup/integration");
        field_screen::check_walking(&world).expect("Native walking encounters/Repel integration");
        field_screen::check_whiteout(&world).expect("Whiteout: the player can walk again (BL-2926)");
        field_screen::check_first_battle(&world).expect("A battle on the engine: the Oak-lab rival's first turn (E-1d)");
        firered_native_prototype::actors::check(&world).expect("Native actors startup/integration");
        for file in world
            .maps
            .iter()
            .map(|m| format!("textures/{}_ground.png", m.id))
            .chain(
                ["roof", "wall", "lab_roof", "lab_wall", "window", "door"]
                    .into_iter()
                    .map(|s| format!("textures/{s}.png")),
            )
            .chain(
                // Battle sprites and music come only from the player's ROM; `--no-rom-assets` checks an
                // install without them (setup's automated test on CI).
                [
                    "battle/charmander.png".to_string(),
                    "battle/squirtle.png".to_string(),
                    "music/pallet.wav".to_string(),
                    "music/route1.wav".to_string(),
                ]
                .into_iter()
                .filter(|_| !args.iter().any(|a| a == "--no-rom-assets")),
            )
        {
            let bytes =
                std::fs::read(asset_root.join(&file)).expect("Packaged original assets missing");
            assert!(
                if file.ends_with(".png") {
                    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
                } else {
                    bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE")
                },
                "Invalid asset {file}"
            );
        }
        println!(
            "Validated {} maps: collision, spawns, props, NPCs and warp destinations",
            world.maps.len()
        );
        return;
    }
    let capture = args
        .iter()
        .position(|a| a == "--capture")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // Scripted virtual-controller check, see gamepad::pad_smoke.
    let pad_smoke = args.iter().any(|a| a == "--pad-smoke");
    // Per-frame movement recording, see motion_probe.
    let probe = args.iter().position(|a| a == "--motion-probe").and_then(|i| args.get(i + 1)).cloned();
    // Walks Route 1 tall grass until a wild battle starts, see grass_smoke.
    let grass_smoke = args.iter().any(|a| a == "--grass-smoke");
    // Roaming Pokémon end to end, see roam_smoke.
    let roam_smoke = args.iter().any(|a| a == "--roam-smoke");
    // Every battle ending through the director, see battle_flow_smoke (W4).
    let battle_flow = args.iter().any(|a| a == "--battle-flow-smoke");
    // 0.11.0 L1: every move's look, played in a hidden battle, see looks_smoke.
    // The picture runs (`--battle-looks-pictures`, `--battle-looks-sheet`) are this smoke playing for stills: they start it too.
    let battle_looks = args.iter().any(|a| matches!(a.as_str(), "--battle-looks-smoke" | "--battle-looks-pictures" | "--battle-looks-sheet"));
    // `--trainer-look`: stills of one trainer battle on a made map, see trainer_look; a wrong argument stops the run here, named.
    let trainer_ask = match trainer_look::asked(&args) {
        Ok(ask) => ask,
        Err(e) => {
            eprintln!("{e}");
            firered_native_prototype::log_out::exit(1)
        }
    };
    let trainer_looking = trainer_ask.is_some();
    // The Team screen end to end, see team_smoke (T7).
    let team_smoke = args.iter().any(|a| a == "--team-smoke");
    // The nurse, Mom and shop clerks with story scripts off, see service_smoke (T6).
    let service_smoke = args.iter().any(|a| a == "--service-smoke");
    // S-6: a Story game's clerk across her counter, the shop's BUY and SELL, a full bag and the five-ball net.
    let shop_smoke = args.iter().any(|a| a == "--shop-smoke");
    // Riding in the field, played with real key events (R6), see ride_smoke.
    let ride_smoke = args.iter().any(|a| a == "--ride-smoke");
    // The frame time of every frame over borders and doors, as the player walks them, see stutter_smoke.
    let stutter_smoke = args.iter().any(|a| a == "--stutter-smoke");
    // 0.12.0 (own scenes): a Story game's gift from the girl in Cerulean City, see own_smoke.
    let own_smoke = args.iter().any(|a| a == "--own-smoke");
    // 0.10.5: the Pewter Museum's fossil exhibits read as a player reads them, see exhibit_smoke.
    let exhibit_smoke = args.iter().any(|a| a == "--exhibit-smoke");
    // The Game Corner's slot machine, played as a player plays it, see slot_smoke.
    let slot_smoke = args.iter().any(|a| a == "--slot-smoke");
    // 0.10.1 (LP-14): FireRed's own scripts ask for lists, the one part draws and the keys answer them.
    let choice_smoke = args.iter().any(|a| a == "--choice-smoke");
    // Bill's scene in the Sea Cottage, see bill_smoke.
    let bill_smoke = args.iter().any(|a| a == "--bill-smoke");
    // `--promo <folder>`, the bill smoke's take (bill_smoke::promo_dir): asked for wrongly, the run stops here, named.
    // `--reel <shot>` (reel.rs) films with the same folder, size and step; asked for wrongly, the run stops here too.
    let reel_film = match reel::film(&args) {
        Ok(film) => film,
        Err(e) => {
            eprintln!("--reel: {e}");
            firered_native_prototype::log_out::exit(1)
        }
    };
    let promo = match (&reel_film, bill_smoke::promo_dir(&args)) {
        (Some(film), _) => Some(film.dir.clone()),
        (None, Ok(dir)) => dir,
        (None, Err(e)) => {
            eprintln!("--promo: {e}");
            firered_native_prototype::log_out::exit(1)
        }
    };
    // The Center's PC, see pc_smoke.
    let pc_smoke = args.iter().any(|a| a == "--pc-smoke");
    // The launcher's own run (BL-3014 T2d), with saves in a fresh folder of its own.
    let launcher_smoke = args.iter().any(|a| a == "--launcher-smoke");
    let launcher_run = launcher_smoke::LauncherSmoke::new(launcher_smoke, base.join("launcher-smoke-result.json"), base.join("launcher-smoke-saves"));
    // SEND IT and REPORT A PROBLEM through the real path, see report_smoke: saves in a fresh folder of its own.
    let report_smoke = args.iter().any(|a| a == "--report-smoke");
    let report_run = report_smoke::ReportSmoke::new(report_smoke, base.join("report-smoke-result.json"), base.join("report-smoke-saves"), base.clone());
    if report_smoke {
        report::set_send_seam(base.clone());
    }
    let model_sheet = args.iter().position(|a| a == "--model-sheet").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let model_probe = args.iter().position(|a| a == "--model-load-probe").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    // Before/after pictures of the character shading, see look_sheet (BL-2946).
    let look_sheet = args.iter().position(|a| a == "--look-sheet").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    // Frame-time counts and stills of the dense particles on the battle stage (0.11.0 L7), see dense_smoke.
    let dense_smoke = args.iter().position(|a| a == "--dense-smoke").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    // Pictures of the menu parts and the start menu (BL-2976, menu look step L1), see style_sheet.
    let style_sheet = args.iter().position(|a| a == "--style-sheet").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let roam_mode = roam_smoke::Mode::parse(args.iter().position(|a| a == "--roam-smoke").and_then(|i| args.get(i + 1)).map(String::as_str));
    let roam_seed: u32 = args.iter().position(|a| a == "--roam-seed").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok())
        .unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos() | 1));
    let grass_mode = grass_smoke::Mode::parse(
        args.iter().position(|a| a == "--grass-smoke").and_then(|i| args.get(i + 1)).map(String::as_str),
    );
    let smoke = args
        .iter()
        .any(|a| a == "--smoke" || a == "--diagonal-smoke" || a == "--free-smoke");
    let interior = args.iter().any(|a| a == "--interior");
    let field_smoke = args.iter().any(|a| a == "--field-smoke");
    let scene_smoke = args.iter().any(|a| a == "--scene-smoke");
    let field_dialogue = args.iter().any(|a| a == "--field-dialogue");
    let route = field_smoke || field_dialogue || args.iter().any(|a| a == "--route");
    let bot = story_bot::Bot::from_args();
    // QA: --map <id> starts on any imported map (its spawn cell).
    let start_map = args.iter().position(|a| a == "--map").and_then(|i| args.get(i + 1)).cloned();
    // With the zones on, a game that names no map starts where the made world says (its index).
    // Where the old places stand instead of the made world (no zone has heights), it starts nowhere of its own.
    let zone_start = zones.as_deref().filter(|_| world.maps.iter().any(|m| !m.heights.is_empty())).and_then(|folder| firered_native_prototype::world_zone::read(folder).ok()).map(|made| {
        let (zone, cell) = made.start;
        (world.laid.as_ref().map_or(zone.clone(), |laid| laid.place_at(&zone, cell).to_owned()), cell)
    });
    let mut game = Game::new(
        &world,
        if let Some(m) = start_map.as_deref() {
            m
        } else if let Some((zone, _)) = &zone_start {
            zone
        } else if interior {
            "home"
        } else if route {
            "route1"
        } else {
            "pallet"
        },
    );
    // The game's own start cells (D-1026): a map's computed `spawn` (tools/import_world.py) is for tools and tests; where a player starts is not moved
    // by that rule. Pallet Town (the fly spot), the home (the whiteout spot) and the bedroom (the new game's cell) are FireRed's own cells and the
    // computed spawn is exactly them; Route 1's start stays at the Pallet end, where it has always been.
    if start_map.is_none() && !interior && route {
        game.position = ROUTE1_START;
    }
    if let (None, Some((_, cell))) = (&start_map, &zone_start) {
        game.position = *cell;
    }
    // QA: --cell <x> <y> starts on that cell of the map (a proof that starts at a person).
    if let Some(i) = args.iter().position(|a| a == "--cell") {
        if let (Some(x), Some(y)) = (args.get(i + 1).and_then(|v| v.parse().ok()), args.get(i + 2).and_then(|v| v.parse().ok())) {
            game.position = Cell(x, y);
        }
    }
    if field_smoke || field_dialogue {
        let npc = world
            .map("route1")
            .npcs
            .iter()
            .find(|n| n.script == "Route1_EventScript_MartClerk")
            .expect("Original clerk");
        game.position = npc.at.offset(Cell(0, 1));
        game.facing = Cell(0, -1);
        if field_dialogue {
            game.field_scripts = true;
            game.interact(&world);
        }
    }
    if args.iter().any(|a| a == "--dialogue") {
        game.position = Cell(3, 11);
        game.facing = Cell(0, -1);
        game.interact(&world);
    }
    if args.iter().any(|a| a == "--diagonal-view") {
        game.position = Cell(11, 9);
        game.facing = Cell(1, -1);
    }
    let mut prefs = Preferences::load(base.join("config.ini"));
    // A door opens before the step into it (door_anim.rs) where the install has a panel for it: the importer's per-door records say which
    // (a map with none keeps its doors as they were); a game with Let's Go's scenery off draws no panel, so none opens.
    if prefs.letsgo_scenery {
        game.door_cells = models::door_cells_of_install(&world);
    }
    if field_smoke || field_dialogue || args.iter().any(|a| a == "--field-scripts") {
        prefs.field_scripts = true;
    }
    // `--scene <list>#<id>`: the game at a story scene's start, its scripts and scenes on as a player has them.
    let scene_start = args.iter().position(|a| a == "--scene").and_then(|i| args.get(i + 1)).cloned();
    // A comma list (or a file of ids) plays in this one start (scene_chain.rs): the game starts on the first.
    let (scenes, scene_start) = match scene_start.as_deref().map(scene_chain::Scenes::new) {
        Some(Ok((scenes, first))) => (Some(scenes), Some(first)),
        Some(Err(e)) => {
            eprintln!("[scene] refused: {e}");
            firered_native_prototype::log_out::exit(1)
        }
        None => (None, None),
    };
    if scene_smoke || scene_start.is_some() || args.iter().any(|a| a == "--actor-scenes") {
        prefs.actor_scenes = true;
        prefs.field_scripts = true;
    }
    if scene_smoke {
        game.position = Cell(4, 15);
        game.facing = Cell(1, 0);
    }
    let qa = test_run(&args);
    if qa
        && !field_smoke
        && !field_dialogue
        && !scene_smoke
        && scene_start.is_none()
        && !args.iter().any(|a| a == "--field-scripts")
        && !args.iter().any(|a| a == "--actor-scenes")
    {
        prefs.field_scripts = false;
    }
    if qa && !scene_smoke && scene_start.is_none() && !args.iter().any(|a| a == "--actor-scenes") {
        prefs.actor_scenes = false;
    }
    if args.iter().any(|a| a == "--story-smoke") {
        // Y-10: the story smoke walks by the grid's rules (route.rs), tile by tile as FireRed does.
        prefs.free_move = false;
        // It plays as a player does: wild Pokémon in the grass and walking about, as a player has them by default
        // (every other test run turns them off so a random battle cannot derail it).
        prefs.wild_encounters = true;
        prefs.roaming = true;
    }
    if bot.enabled {
        // The bot plays the real story on the grid, like the original.
        prefs.field_scripts = true;
        prefs.actor_scenes = true;
        prefs.quick_start = args.iter().any(|a| a == "--quick-start");
        prefs.free_move = false;
        prefs.third_person = !args.iter().any(|a| a == "--bot-classic"); // same mouse camera as the real game
        prefs.menu = false;
    }
    // --save-report <file> [--save-now] (the update test): load the save in the folder as the game does
    // on start, write what it holds, optionally save it again in this version's format, and exit before
    // any window opens.
    let save_report = args.iter().position(|a| a == "--save-report").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    // Progress loads on start, always (T1); test runs never touch the player's save.
    // The launcher's saves (BL-3014): the game opens on the newest save, behind the launcher; the update
    // test (--save-report) and test runs on SAVE 1 as before.
    let saves = if launcher_smoke { launcher_run.saves.clone() } else if report_smoke { report_run.saves.clone() } else { base.clone() };
    let start_save = if qa || save_report.is_some() { files::Slot::Manual(1) } else { files::newest(&saves, &world).unwrap_or(files::Slot::Manual(1)) };
    let mut persistence = if start_save == files::Slot::Autosave {
        persistence::Session::open_from_autosave(&files::path(&saves, files::Slot::Manual(1)), &mut game, &world)
    } else {
        persistence::Session::open_with_seed(files::path(&saves, start_save), !qa || save_report.is_some() || launcher_smoke || report_smoke, &mut game, &world, persistence::new_game_seed(&args))
    };
    if let Some(spec) = &scene_start {
        persistence = state_maker::scene(spec, &mut game, &world, &intro).unwrap_or_else(|e| {
            eprintln!("[scene] refused: {e}");
            firered_native_prototype::log_out::exit(1)
        });
    }
    // E-2b (D-360): a test run on FireRed original's rules (a new game starts on Modern), so a smoke such as
    // --battle-flow-smoke runs once under each preset. Test runs only; a player's save keeps its own rules.
    if test_run(&args) && args.iter().any(|a| a == "--rules-firered") {
        persistence.state.rules = Some(firered_native_prototype::core::Rules::firered());
    }
    if let Some(out) = save_report {
        let mut report = persistence.report(&game);
        if args.iter().any(|a| a == "--save-now") {
            report["saved"] = match persistence.save_now(&game) {
                Ok(line) => serde_json::json!(line),
                Err(e) => serde_json::json!(format!("failed: {e}")),
            };
        }
        let _ = std::fs::write(out, serde_json::to_string_pretty(&report).unwrap_or_default());
        return;
    }
    // The build and the import recipes on disk go into every crash-log entry, with the game's last 50 log lines.
    firered_native_prototype::crash_log::set_build(smoke_report::COMMIT, &imports::recipes_on_disk(&asset_root));
    firered_native_prototype::crash_log::set_log_source(|n| {
        let all = report::game_log().lines();
        all[all.len().saturating_sub(n)..].to_vec()
    });
    // A marker the last run left means it did not end by itself (a stack overflow or an abort no hook can catch, a kill, a power loss): an entry
    // now, and the launcher says so with REPORT A PROBLEM. A test run keeps no marker (smokes start many games from one folder).
    let closed_unexpectedly = if qa { None } else { firered_native_prototype::crash_log::mark_running(&base, &firered_native_prototype::crash_log::utc_now()) };
    if let Some(last) = &closed_unexpectedly {
        // The lines are the crashed run's own, kept by its panic hook (none after a kill or an overflow, which run no hook).
        let kept = firered_native_prototype::crash_log::take_saved_log(&base);
        firered_native_prototype::crash_log::record_with_log("closed unexpectedly", &format!("the last start ({last}) did not end by itself: a stack overflow, an abort, a kill or a power loss"), &kept);
    }
    // Players start on the launcher; test runs never see it (H-15), except with --launcher (its captures).
    let mut title_screen = launcher::Launcher::default();
    if !qa || launcher_smoke || report_smoke || args.iter().any(|a| a == "--launcher") {
        title_screen.open_on(saves.clone(), &world);
        if !qa {
            stand_behind_the_launcher(&mut persistence, &mut prefs);
        }
    }
    // The intro film (intro_film_play.rs): a player's runs only, ahead of the launcher at every start.
    let launcher_flag = args.iter().any(|a| a == "--launcher");
    let film = intro_film_play::Film {
        allowed: !qa && !launcher_flag,
        pending: firered_native_prototype::intro_film::plays_at_start(qa, launcher_flag),
        stills: args.iter().position(|a| a == "--film-stills").and_then(|i| Some(intro_film_play::Stills {
            dir: args.get(i + 1)?.into(),
            left: firered_native_prototype::intro_film::stills_asked(args.get(i + 2)?),
            since: 0,
        })),
        ..default()
    };
    if (closed_unexpectedly.is_some() && !qa) || report_smoke {
        title_screen.closed_unexpectedly(base.clone());
    }
    // FireRed's own part of Setup never made (no battle pictures, music or item pictures): the player is told, at every start it is true.
    if !qa && persistence.notice.is_none() {
        if let Some(line) = imports::never_made(&asset_root) {
            persistence.notice = Some((line, 10.));
        }
    }
    // BL-2928 A3: once per version, one line when an older import is still waiting after the update.
    if !qa && persistence.notice.is_none() && prefs.import_line != env!("CARGO_PKG_VERSION") {
        if let Some(line) = imports::still_missing(&asset_root) {
            persistence.notice = Some((line, 600.));
            prefs.import_line = env!("CARGO_PKG_VERSION").into();
            prefs.save();
        }
    }
    // An install whose scenery files are not all there draws plain blocks where they are missing: the player is told why, at every start it is true.
    if !qa && persistence.notice.is_none() {
        if let Some(line) = imports::stale_scenery(&asset_root) {
            persistence.notice = Some((line, 600.));
        }
    }
    // The same for a file the item pictures need (D-592): the picture is blank, never another in its place, and the player is told.
    if !qa && persistence.notice.is_none() {
        if let Some(line) = imports::stale_items(&asset_root) {
            persistence.notice = Some((line, 600.));
        }
    }
    let pos = cell_position(game.position);
    // (the bot never grabs Ben's mouse)
    prefs.captured = capture.is_none() && !smoke && !field_smoke && !scene_smoke && !bot.enabled && !pad_smoke && probe.is_none() && !grass_smoke && !roam_smoke && !battle_flow && !battle_looks && !trainer_looking && !team_smoke && !service_smoke && !shop_smoke && !choice_smoke && !slot_smoke && !own_smoke && !exhibit_smoke && !bill_smoke && reel_film.is_none() && !pc_smoke && !launcher_smoke && look_sheet.is_none() && dense_smoke.is_none() && style_sheet.is_none();
    // A picture of the wild Pokémon walking in the grass (README): a capture run with --roaming keeps
    // them on, as a player has them by default. A touch would start a battle, so the picture is taken
    // standing still.
    let capture_roaming = capture.is_some() && args.iter().any(|a| a == "--roaming");
    // A random wild battle would derail any other scripted test run.
    // The story smoke plays as a player does and keeps both on (above).
    let story_smoke = args.iter().any(|a| a == "--story-smoke");
    if qa && !grass_smoke && !roam_smoke && !capture_roaming && !story_smoke {
        prefs.wild_encounters = false;
    }
    // Roaming Pokémon only in the roaming smoke; the grass smoke tests the classic path.
    if qa && !roam_smoke && !capture_roaming && !story_smoke {
        prefs.roaming = false;
    }
    if capture_roaming {
        prefs.wild_encounters = true;
        prefs.roaming = true;
    }
    if roam_smoke {
        prefs.path = base.join("roam-smoke-config.ini");
        prefs.wild_encounters = true;
        prefs.roaming = !roam_mode.baseline();
        // Route 22 checks the shaking-grass marker, which a player without Let's Go models sees; with
        // all 151 imported no kind lacks a model, so this mode draws markers on purpose.
        if roam_mode == roam_smoke::Mode::Route22 {
            prefs.pokemon_models = false;
        }
        prefs.quick_start = true;
        // The strip of the ESCAPE ROPE and of fishing is taken from the game's own field camera, behind RED.
        prefs.third_person = matches!(roam_mode, roam_smoke::Mode::Escape | roam_smoke::Mode::Fish | roam_smoke::Mode::Dig);
        prefs.free_move = false;
        prefs.menu = false;
    }
    if roam_mode == roam_smoke::Mode::ScriptWalk {
        // The way the game is played: the third-person camera and free movement.
        prefs.third_person = true;
        prefs.free_move = true;
    }
    if team_smoke {
        // Grid movement, nothing to start a battle meanwhile.
        prefs.path = base.join("team-smoke-config.ini");
        prefs.quick_start = true;
        prefs.third_person = false;
        prefs.free_move = false;
        prefs.menu = false;
        prefs.wild_encounters = false;
        prefs.roaming = false;
        prefs.hud_hidden = false;
    }
    if launcher_smoke {
        prefs.path = base.join("launcher-smoke-config.ini");
        prefs.quick_start = true;
        prefs.third_person = false;
        prefs.free_move = false;
        prefs.menu = false;
        prefs.wild_encounters = false;
        prefs.roaming = false;
        prefs.hud_hidden = false;
    }
    if service_smoke {
        // Grid movement (the smoke switches to free movement for one talk), nothing to start a battle.
        prefs.path = base.join("service-smoke-config.ini");
        prefs.quick_start = true;
        // The strips of CUT, the ship's leaving and the REPEL are taken from the game's own camera, behind RED.
        prefs.third_person = args.iter().any(|a| a == "--cut-only" || a == "--anne-only" || a == "--repel-only");
        prefs.free_move = false;
        prefs.menu = false;
        prefs.wild_encounters = false;
        prefs.roaming = false;
        prefs.hud_hidden = false;
    }
    if shop_smoke || choice_smoke || slot_smoke || own_smoke || bill_smoke || reel_film.is_some() || exhibit_smoke || pc_smoke || ride_smoke {
        // Grid movement, the scripts on (--field-scripts), no starter to choose, nothing to start a battle.
        prefs.path = base.join(if ride_smoke { "ride-smoke-config.ini" } else if pc_smoke { "pc-smoke-config.ini" } else if bill_smoke { "bill-smoke-config.ini" } else if reel_film.is_some() { "reel-config.ini" } else if exhibit_smoke { "exhibit-smoke-config.ini" } else if own_smoke { "own-smoke-config.ini" } else if slot_smoke { "slot-smoke-config.ini" } else if choice_smoke { "choice-smoke-config.ini" } else { "shop-smoke-config.ini" });
        prefs.quick_start = false;
        prefs.third_person = false;
        prefs.free_move = false;
        prefs.menu = false;
        prefs.wild_encounters = false;
        prefs.roaming = false;
        prefs.hud_hidden = false;
        // BILL's scene is seen from the player's own camera, which leaves him for the machines and comes back.
        prefs.third_person = bill_smoke || pc_smoke || ride_smoke || args.iter().any(|a| a == "--gym-beams");
        // The reel's shot: the HUD hidden, the third-person camera, the scenery, its roamers (reel::set_prefs).
        if let Some(film) = &reel_film {
            reel::set_prefs(&mut prefs, film.shot);
        }
        // BILL's take (--bill-smoke --promo) is filmed with the HUD hidden too.
        reel::hide_hud_when_filming(&mut prefs, promo.is_some());
    }
    if args.iter().any(|a| a == "--long-run") {
        // The long run (long_run.rs): a player's settings, grid movement, battles from the grass, the START menu; its own config file.
        prefs.path = base.join("long-run-config.ini");
        prefs.quick_start = true;
        prefs.free_move = false;
        prefs.menu = false;
        prefs.wild_encounters = true;
        prefs.roaming = false;
    }
    if stutter_smoke {
        // The player's own way of playing: free movement, the third-person camera, every setting as a player has it, nothing
        // that starts a battle (the walk must not be stopped).
        prefs.path = base.join("stutter-smoke-config.ini");
        prefs.quick_start = true;
        prefs.third_person = true;
        prefs.free_move = true;
        prefs.menu = false;
        prefs.wild_encounters = false;
        prefs.roaming = true;
    }
    if battle_flow || battle_looks || trainer_looking {
        prefs.path = base.join("battle-flow-config.ini");
        prefs.quick_start = true;
        prefs.third_person = false;
        prefs.free_move = false;
        prefs.menu = false;
        // `--battle-looks-dense on|off`: the row DENSE PARTICLES for this run (the player's own saved choice is left alone).
        if battle_looks {
            prefs.dense_particles = args.iter().position(|a| a == "--battle-looks-dense").and_then(|i| args.get(i + 1)).is_some_and(|v| v == "on");
        }
    }
    if style_sheet.is_some() {
        // The player's own camera on Route 1 behind the start menu; nothing moving.
        prefs.path = base.join("style-sheet-config.ini");
        prefs.quick_start = true;
        prefs.third_person = true;
        prefs.free_move = true;
        prefs.menu = false;
        prefs.wild_encounters = false;
        prefs.roaming = false;
        prefs.pokemon_models = true;
    }
    if dense_smoke.is_some() {
        // The battle stage with two models, the player's own settings left alone: the smoke sets the row itself.
        prefs.path = base.join("dense-smoke-config.ini");
        prefs.quick_start = true;
        prefs.third_person = true;
        prefs.free_move = true;
        prefs.menu = false;
        prefs.wild_encounters = false;
        prefs.roaming = false;
        prefs.pokemon_models = true;
        prefs.character_animation = true;
        prefs.battle_3d = true;
        // On from the start, as a player who turned it on has it: the battle's start draws the warm-up; the smoke itself
        // turns it off for the plain run.
        prefs.dense_particles = true;
    }
    if look_sheet.is_some() {
        // The player's own camera (behind him, free movement), every model drawn, nothing else moving.
        prefs.path = base.join("look-sheet-config.ini");
        prefs.quick_start = true;
        prefs.third_person = true;
        prefs.free_move = true;
        prefs.menu = false;
        prefs.wild_encounters = false;
        prefs.roaming = false;
        prefs.pokemon_models = true;
        prefs.red_model = true;
        prefs.character_animation = true;
        prefs.battle_3d = true;
        prefs.letsgo_shading = true;
    }
    if model_sheet.is_some() || model_probe.is_some() {
        // The look report needs models and their idle animations, whatever the player's config says.
        prefs.path = base.join("model-sheet-config.ini");
        prefs.pokemon_models = true;
        prefs.character_animation = true;
        prefs.menu = false;
    }
    if grass_smoke {
        // Grid movement with the fixed camera, as the original: up is north.
        prefs.path = base.join("grass-smoke-config.ini");
        prefs.wild_encounters = grass_mode != grass_smoke::Mode::Off;
        prefs.quick_start = true;
        // Grid movement finds the battle; the whiteout smoke switches to free movement (the
        // player's default) when its battle starts, so the whiteout lands in free movement.
        prefs.third_person = false;
        prefs.free_move = false;
        prefs.menu = false;
    }
    if let Some(speed) = args.iter().position(|a| a == "--game-speed").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()) {
        prefs.game_speed = speed;
    }
    if probe.is_some() {
        // The movement a player has by default (free, third-person camera), or the grid with --grid.
        prefs.path = base.join("motion-probe-config.ini");
        prefs.quick_start = true;
        prefs.third_person = true;
        prefs.free_move = !args.iter().any(|a| a == "--grid");
        prefs.menu = false;
    }
    if pad_smoke {
        // Settings toggles in the smoke must never rewrite the player's config.ini.
        prefs.path = base.join("pad-smoke-config.ini");
        // Force what the smoke exercises so no check can be skipped by the player's config.
        prefs.battle_slice = true;
        prefs.quick_start = true;
        prefs.third_person = true;
        prefs.orbit = true;
        prefs.menu = false;
    }
    if args.iter().any(|a| a == "--classic") || smoke || field_smoke || scene_smoke {
        prefs.third_person = false;
    }
    if smoke {
        prefs.free_move = false;
    }
    let free_smoke = args.iter().any(|a| a == "--free-smoke");
    if free_smoke {
        prefs.third_person = true;
        prefs.free_move = true;
    }
    let diagonal_smoke = args.iter().any(|a| a == "--diagonal-smoke");
    if diagonal_smoke {
        prefs.third_person = true;
        prefs.diagonal = true;
    }
    film_flags(&args, &mut prefs);
    if args.iter().any(|a| a == "--plain-art") {
        prefs.source_art = false;
    }
    prefs.menu = args.iter().any(|a| a == "--settings");
    // --fullscreen / --windowed pick the window mode for this run; test runs stay windowed.
    let force_fullscreen = args.iter().any(|a| a == "--fullscreen");
    if force_fullscreen {
        prefs.fullscreen = true;
    } else if qa || args.iter().any(|a| a == "--windowed") {
        prefs.fullscreen = false;
    }
    let start_mode = display::startup_mode(prefs.fullscreen);
    // GPU PREPROCESSING (BL-3098, D-255): read before the window is made. A test run follows the config.ini of its
    // own copy, as most settings do (only the window mode is forced for tests).
    let gpu_preprocessing = gpu_preprocessing_for_run(&prefs, &args);
    if args.iter().any(|a| a == "--orbit") {
        prefs.angle = 2.2;
    }
    let mut free = firered_native_prototype::free::Controller::new(&game);
    if args.iter().any(|a| a == "--free-view") {
        free.position = [10.17, 9.71];
        free.yaw = std::f32::consts::PI + 0.31;
        prefs.angle = 0.31;
    }
    // QA capture helper: --at <x> <z> <yaw> places the free-move player and camera.
    if let Some(i) = args.iter().position(|a| a == "--at") {
        let v: Vec<f32> = args[i + 1..].iter().take(3).filter_map(|a| a.parse().ok()).collect();
        if v.len() == 3 {
            free.position = [v[0], v[1]];
            game.position = Cell(v[0].round() as i32, v[1].round() as i32);
            free.yaw = v[2];
            prefs.angle = v[2] + std::f32::consts::PI;
        }
    }
    let battle_smoke = args.iter().any(|a| a == "--battle-smoke");
    let mut battle = battle_screen::Screen::new(args.iter().any(|a| a == "--battle"));
    if args.iter().any(|a| a == "--battle-turns") {
        battle.active = true;
        battle
            .battle
            .play(&battle.data, 1)
            .expect("Battle fixture AI");
        battle
            .battle
            .play(&battle.data, 0)
            .expect("Battle fixture AI");
    }
    if args
        .iter()
        .any(|a| a == "--battle-win" || a == "--battle-loss")
    {
        battle.active = true;
        let slot = usize::from(args.iter().any(|a| a == "--battle-loss"));
        while battle.battle.winner.is_none() {
            battle
                .battle
                .play(&battle.data, slot)
                .expect("Battle end fixture");
        }
    }
    if battle_smoke {
        prefs.battle_slice = true;
        // The rival battle is built from the save (BL-3113): the smoke's new game gets the quick start's CHARMANDER.
        if persistence.state.party.is_empty() {
            slice_start::give(&mut persistence, 1).expect("battle smoke's starter");
        }
    }
    // ResetMenuAndMonGlobals seeds transient wild RNG on session initialization.
    let field = field_screen::Field::new(persistence.state.rng.next16()).on(&world);
    // A player's start: not a test run, not asked to be fullscreen. Test runs keep the window hidden so they never flash up or take
    // focus on a PC someone is using (the controller smoke feeds synthetic input and needs no focus); a test run asked to be
    // fullscreen has to be shown. Every run that TEST_FLAGS calls a test run is hidden, so a new test mode is hidden without being
    // added here (the story smoke was missing from the list below and drew on the screen). A player's start is made hidden too and
    // shown when the loading screen is whole (BUG-09b8d42a: shown at once it stood blank while the start's work ran).
    let player_start = !force_fullscreen
        && !test_run(&args)
        && capture.is_none()
        && !smoke
        && !battle_smoke
        && !field_smoke
        && !scene_smoke
        && !pad_smoke
        && probe.is_none()
        && !grass_smoke
        && model_sheet.is_none()
        && model_probe.is_none()
        && look_sheet.is_none()
        && dense_smoke.is_none()
        && style_sheet.is_none()
        && !roam_smoke
        && !battle_flow
        && !battle_looks
        && !trainer_looking
        && !team_smoke
        && !service_smoke
        && !shop_smoke
        && !ride_smoke
        && !own_smoke
        && !exhibit_smoke
        && !choice_smoke
        && !slot_smoke
        && !bill_smoke
        && !pc_smoke
        && !launcher_smoke;
    App::new()
        .insert_resource(field_screen::Replay::new(
            field_smoke || scene_smoke,
            base.join(if scene_smoke {
                "scene-smoke-result.json"
            } else {
                "field-smoke-result.json"
            }),
            scene_smoke,
        ))
        .insert_resource(field)
        .insert_resource(persistence)
        .insert_resource(title_screen)
        .insert_resource(welcome_screen::WelcomeScreen::new(intro))
        .insert_resource(shop_screen::ShopScreen::new(shops))
        .init_resource::<shop_draw::ShopDraw>()
        .init_resource::<mon_pic::MonPic>()
        .insert_resource(launcher_run)
        .add_systems(PreUpdate, launcher_smoke::drive.after(gamepad::translate))
        .insert_resource(report_run)
        .add_systems(PreUpdate, report_smoke::drive.after(gamepad::translate).before(report::controls))
        .insert_resource(story_smoke::StorySmoke::new(args.iter().any(|a| a == "--story-smoke"), base.join("story-smoke-result.json"), base.join("story-smoke-saves")))
        .add_systems(PreUpdate, story_smoke::forget_due_still.before(story_smoke::drive))
        .add_systems(PreUpdate, story_smoke::drive.after(gamepad::translate))
        .insert_resource(story_watch::StoryWatch::new(args.iter().any(|a| a == "--story-smoke"), base.clone()))
        .add_systems(PreUpdate, story_watch::watch.after(story_smoke::drive))
        .insert_resource(battle)
        .insert_resource(battle_screen::Replay::new(
            battle_smoke,
            base.join("battle-smoke-result.json"),
        ))
        .insert_resource(Simulation {
            went_through: false,
            free,
            free_vector: [0., 0.],
            free_active: free_walk_active(prefs.free_move, prefs.third_person),
            free_prev: None,
            world,
            game,
            displayed: pos,
            blend: !args.iter().any(|a| a == "--no-blend"),
            ticks: 0,
            accumulator: 0.,
            controls: Input::default(),
            moving: false,
            dirty: true,
        })
        // Every test run is silent (smokes, the controller smoke, the story bot, captures): they run
        // hidden on a PC someone may be using or streaming from. music::SoundGate also keeps any hidden
        // window silent, in case a test run is missing from TEST_FLAGS.
        .insert_resource(music::Music::new(asset_root.clone(), qa))
        .insert_resource(sound_device::SoundPlayer::new(asset_root.join("music/sound"), qa))
        .insert_resource(prefs)
        .insert_resource(bot)
        .insert_resource(Capture {
            path: capture.clone(),
            frame: 0,
            // --capture-after <seconds>: the picture after that much time (wild Pokémon take a few
            // seconds to come out of the grass); otherwise on frame 160.
            after: args.iter().position(|a| a == "--capture-after").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<f32>().ok()),
            shot_frame: None,
        })
        .insert_resource(gamepad::PadSmoke::new(pad_smoke, base.join("pad-smoke-result.json")))
        .insert_resource(MaxFps(args.iter().position(|a| a == "--max-fps").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<f64>().ok()).filter(|n| *n >= 1.)))
        .add_systems(Last, max_fps)
        .insert_resource(smoke::Replay::new(
            smoke,
            base.join("smoke-result.json"),
            diagonal_smoke,
            free_smoke,
        ))
        .insert_resource(ClearColor(FIELD_SKY))
        .init_resource::<presentation::WorldShift>()
        .init_resource::<presentation::SettledMeshes>()
        .init_resource::<presentation::SettleQueue>()
        .init_resource::<letsgo_material::MadeWater>()
        .init_resource::<presentation::BorderTrees>()
        .init_resource::<presentation::TerrainAhead>()
        .init_resource::<presentation::Pace>()
        .init_resource::<presentation::SceneAhead>()
        .init_resource::<presentation::BorderAhead>()
        .init_resource::<presentation::Gust>()
        .init_resource::<presentation::CameraClose>()
        .insert_resource(WinitSettings {
            focused_mode: UpdateMode::Continuous,
            unfocused_mode: UpdateMode::Continuous,
        })
        // Each asset file is read into a buffer of its own size (asset_read.rs); before DefaultPlugins, which would take Bevy's.
        .register_asset_source(bevy::asset::io::AssetSourceId::Default, asset_read::source(&asset_root))
        .add_plugins(
            DefaultPlugins
                // An effect model's third set of picture places (made_material.rs).
                .set(bevy::gltf::GltfPlugin::default().add_custom_vertex_attribute("UV2", made_material::ATTRIBUTE_UV2))
                .set(bevy::log::LogPlugin { custom_layer: report::log_layer, fmt_layer: report::fmt_layer, ..default() })
                // GPU PREPROCESSING (BL-3098): decided above, before the window is made.
                .set(bevy::pbr::PbrPlugin { use_gpu_instance_buffer_builder: gpu_preprocessing, ..default() })
                .set(AssetPlugin {
                    file_path: asset_root.to_string_lossy().into_owned(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "FireRed Reforged 3D".into(),
                        // `--narrow` (hidden runs): the smallest window the pictures of the bar are taken at (960x540); `--promo` (bill_smoke's
                        // take for the showcase reel): PROMO_SIZE in pixels whatever the desktop's scaling (its scale factor held at 1).
                        resolution: if std::env::args().any(|a| a == "--narrow") {
                            (960, 540).into()
                        } else if promo.is_some() {
                            bevy::window::WindowResolution::new(bill_smoke::PROMO_SIZE.0, bill_smoke::PROMO_SIZE.1).with_scale_factor_override(1.)
                        } else {
                            (1280, 720).into()
                        },
                        mode: start_mode,
                        // `--no-vsync` (hidden): frames not held to the display's refresh, so a frame-time
                        // measurement sees the real cost (the look sheet's `--crowd`).
                        present_mode: if args.iter().any(|a| a == "--no-vsync") {
                            bevy::window::PresentMode::AutoNoVsync
                        } else {
                            bevy::window::PresentMode::default()
                        },
                        // Every window is made hidden (`title_gate::made_visible`): a test run's stays hidden, and a player's start
                        // is shown by `title_gate::show_window` once the loading screen is whole (`player_start` above).
                        visible: title_gate::made_visible(force_fullscreen),
                        ..default()
                    }),
                    ..default()
                })
                .set(ImagePlugin::default_nearest()),
        )
        // Default features are disabled; glTF scene cloning needs these types
        // registered explicitly, including entity-mapped joints and targets.
        .register_type::<Transform>()
        .register_type::<GlobalTransform>()
        .register_type::<bevy::transform::components::TransformTreeChanged>()
        .register_type::<Visibility>()
        .register_type::<InheritedVisibility>()
        .register_type::<ViewVisibility>()
        .register_type::<Name>()
        .register_type::<ChildOf>()
        .register_type::<Children>()
        .register_type::<Mesh3d>()
        .register_type::<MeshMaterial3d<StandardMaterial>>()
        .register_type::<bevy::camera::primitives::Aabb>()
        .register_type::<bevy::mesh::skinning::SkinnedMesh>()
        .register_type::<AnimationPlayer>()
        .register_type::<bevy::animation::AnimationTarget>()
        .register_type::<bevy::gltf::GltfMeshName>()
        .register_type::<bevy::gltf::GltfMaterialName>()
        .register_type::<bevy::gltf::GltfExtras>()
        .register_type::<bevy::gltf::GltfMeshExtras>()
        .register_type::<bevy::gltf::GltfMaterialExtras>()
        .register_type::<bevy::gltf::GltfSceneExtras>()
        .add_systems(Startup, gpu_watch::watch)
        .add_plugins(gpu_watch::PipelineLog)
        .add_plugins(gpu_surface::SurfaceGuard)
        // The title and its music wait until the first full frame is ready (title_gate.rs); test runs and the launcher's own captures do not wait.
        .add_plugins(gpu_uploads::GpuUploadsPlugin(qa))
        .add_systems(Last, flat_check::release_shots)
        .insert_resource(film)
        .add_plugins(title_gate::TitleGatePlugin(launcher_smoke || (!qa && !args.iter().any(|a| a == "--launcher"))))
        .insert_resource(title_gate::ShowWindow::new(player_start))
        .insert_resource(gpu_watch::Forced(
            args.iter().position(|a| a == gpu_watch::FORCE).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()),
        ))
        .add_systems(PostUpdate, gpu_watch::no_indirect_drawing.run_if({
            let on = args.iter().any(|a| a == gpu_watch::NO_INDIRECT);
            move || on
        }))
        .add_systems(Startup, presentation::setup)
        .add_systems(Startup, models::setup)
        .insert_resource(zone_scene::ZoneScenes::new(zones.as_deref(), &asset_root))
        .add_systems(Startup, zone_scene::heights.after(models::setup))
        .add_systems(PostUpdate, sun_log::log.run_if(sun_log::wanted).after(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate))
        .add_systems(PostUpdate, zone_scene::hold_plain_neighbours.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate))
        .add_systems(PostUpdate, zone_scene::show_things.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate))
        .add_systems(PostUpdate, zone_scene::show_gates.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate))
        .add_systems(PostUpdate, zone_scene::show_appearing.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate))
        .add_systems(PostUpdate, zone_scene::open_doors.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate))
        .add_systems(Startup, battle_screen::setup)
        .add_systems(Startup, battle_stage::setup)
        .add_systems(Startup, battle_director::setup)
        .init_resource::<battle_director::Director>()
        .add_plugins(MaterialPlugin::<letsgo_material::FieldMaterial>::default())
        .add_plugins(material_moves::MaterialMovesPlugin)
        .add_systems(Startup, letsgo_material::lowered_shader)
        // A made move's two-colour particles.
        .add_plugins(made_material::plugin())
        .add_plugins(made_material::program_plugin())
        .add_plugins(scene_depth::SceneDepthPlugin)
        .add_plugins(bend_layer::BendLayerPlugin)
        .add_plugins(screen_layer::ScreenLayerPlugin)
        .add_plugins(made_material::glow_plugin())
        .add_plugins(made_material::bend_plugin())
        .add_plugins(made_light::plugin())
        .add_systems(Startup, made_light::setup)
        .add_systems(Startup, made_material::setup)
        // The field poison's mosaic pulse (BL-3217).
        .add_plugins(bevy::ui_render::prelude::UiMaterialPlugin::<mosaic::MosaicMaterial>::default())
        .add_systems(Startup, mosaic::setup)
        .init_resource::<mosaic::Mosaic>()
        // Darkness in a dark map: a pool of light round RED, the exits marked (0.15.0, R-1). After the frame's transforms are
        // propagated, so the pool sits on RED exactly as the camera draws him.
        .add_plugins(bevy::ui_render::prelude::UiMaterialPlugin::<darkness::DarkMaterial>::default())
        .add_systems(Startup, darkness::setup)
        .add_systems(PostUpdate, darkness::update.after(bevy::transform::TransformSystems::Propagate))
        // A battle's start over the field's picture (BL-3233).
        .add_plugins(bevy::ui_render::prelude::UiMaterialPlugin::<battle_start::StartMaterial>::default())
        .add_systems(Startup, battle_start::setup)
        .add_plugins(versus_backdrop::plugin())
        .add_systems(Startup, versus_backdrop::setup)
        .init_resource::<battle_start::StartFx>()
        // After DefaultPlugins, so its finish comes after theirs (BL-3117).
        .add_plugins(CpuPreprocessingEverywhere(!gpu_preprocessing))
        // The battle looks smoke names what the render world did beside a slow frame (stutter_smoke::machine_beside).
        .add_plugins(stutter_smoke::RenderMarks(stutter_smoke || battle_looks))
        // A map's Let's Go scenes load a few at a time after a crossing, and their meshes and textures each cost the frame they are put on
        // the GPU in whole (PrepareAssets: 100 ms and more in one frame): given at most this much a frame, they wait a few frames instead.
        .insert_resource(bevy::render::render_asset::RenderAssetBytesPerFrame::new(RENDER_ASSET_BYTES_PER_FRAME))
        // The particle library and the OPTION row's setting (after DefaultPlugins: it reads the render device in finish).
        .add_plugins(dense::DensePlugin)
        .insert_resource(dense_smoke::DenseSmoke::new(dense_smoke.clone(), base.join("dense-smoke-result.json")))
        .add_systems(PreUpdate, dense_smoke::drive.after(gamepad::translate))
        .init_resource::<letsgo_material::LgImages>()
        .init_resource::<letsgo_material::GlbTextures>()
        .init_resource::<letsgo_material::FadeBuffer>()
        .add_plugins(letsgo_material::FadeUpload)
        .insert_resource(letsgo_material::CharShading::from_args(&args))
        .init_resource::<letsgo_material::LookOnly>()
        .init_resource::<letsgo_material::LgOwners>()
        .init_resource::<letsgo_material::LookPass>()
        // Controllers become key presses before any Update system reads input.
        .init_resource::<gamepad::Pad>()
        .init_resource::<team_screen::Team>()
        .init_resource::<start_menu::StartMenu>()
        .init_resource::<screens_up::ScreensUp>()
        .init_resource::<field_hud::BoxPrinter>()
        .add_systems(PreUpdate, screens_up::sample.after(gamepad::translate))
        .init_resource::<pokemon_screen::PokemonScreen>()
        .init_resource::<hand_back::HandBack>()
        .init_resource::<bag_screen::BagScreen>()
        .init_resource::<escape_scene::EscapeScene>()
        .init_resource::<itemfinder_scene::ItemfinderScene>()
        .init_resource::<vs_seeker_scene::VsSeekerScene>()
        .init_resource::<escape_scene::PlayerLift>()
        .init_resource::<fishing_scene::FishingScene>()
        .init_resource::<bag_draw::BagDraw>()
        .init_resource::<trainer_card::TrainerCard>()
        .init_resource::<fame_screen::FameScreen>()
        .init_resource::<town_map_screen::TownMapScreen>()
        .init_resource::<diploma_screen::DiplomaScreen>()
        .init_resource::<help_screen::HelpScreen>()
        .init_resource::<hall_of_fame_screen::HallOfFameScreen>()
        .init_resource::<pokedex_screen::PokedexScreen>()
        .init_resource::<option_screen::OptionScreen>()
        .init_resource::<field_hud::FieldHud>()
        .init_resource::<choice_screen::ChoiceDraw>()
        .init_resource::<slot_screen::SlotDraw>()
        .init_resource::<evolution_screen::Evolution>()
        .init_resource::<evolution_screen::ClockHeld>()
        .init_resource::<evolution_screen::Stage>()
        .init_resource::<trade_cable_screen::CableUi>()
        .init_resource::<trade_scene::TradeScene>()
        .init_resource::<hatch_screen::HatchStage>()
        .init_resource::<boxes_screen::BoxesScreen>()
        .init_resource::<ride_field::RideAsk>()
        .init_resource::<ride_field::SelectPicker>()
        .add_plugins(bevy::ui_render::prelude::UiMaterialPlugin::<battle_wipes::SliceMaterial>::default())
        .add_systems(Startup, battle_wipes::setup)
        .insert_resource(TextBoxShown(true))
        .add_systems(PreUpdate, gamepad::translate.after(bevy::input::InputSystems))
        // F11 / Alt+Enter fullscreen, 1080p+ scene render target, HUD scale (display.rs).
        .add_systems(PreUpdate, display::hotkeys.after(gamepad::translate))
        .insert_resource(motion_probe::MotionProbe::new(
            probe.clone(),
            motion_probe::clock_fps(
                args.iter().position(|a| a == "--fps").map(|i| {
                    let v = args.get(i + 1).unwrap_or_else(|| panic!("--fps needs a number of frames a second after it"));
                    let fps = v.parse::<f64>().unwrap_or_else(|e| panic!("--fps {v}: not a number of frames a second ({e})"));
                    // 0, a negative number, NaN or infinity is no frame rate: stop with its name, never run on the real clock unsaid.
                    assert!(fps.is_finite() && fps > 0., "--fps {v}: a number of frames a second is finite and above 0");
                    fps
                }),
                team_smoke,
            ),
        ))
        .add_systems(Startup, motion_probe::fixed_frame_time)
        .add_systems(PreUpdate, motion_probe::hold_keys.after(gamepad::translate))
        .add_systems(PostUpdate, motion_probe::record)
        .add_plugins(money_sign::MoneySignPlugin)
        .insert_resource(grass_smoke::GrassSmoke::new(grass_smoke, grass_mode, base.join("grass-smoke-result.json")))
        .add_systems(PreUpdate, grass_smoke::drive.after(gamepad::translate))
        .insert_resource(roaming::Roamers::new(if roam_smoke { 1234 } else { roam_seed }))
        .insert_resource(roam_smoke::RoamSmoke::new(roam_smoke, roam_mode, base.join("roam-smoke-result.json")))
        .insert_resource(walk_stills::WalkStills::new((roam_mode == roam_smoke::Mode::Stills).then(|| {
            args.iter().position(|a| a == "--roam-smoke").and_then(|i| args.get(i + 2)).map_or_else(|| base.join("walk-stills"), PathBuf::from)
        }), base.join("roam-smoke-result.json")))
        .add_systems(PreUpdate, walk_stills::drive.after(gamepad::translate))
        .init_resource::<models::SeaStage>()
        .insert_resource({
            // --roam-smoke script-walk <dir> <map> <x> <y> <dx> <dy>
            let at = |n: usize| args.iter().position(|a| a == "--roam-smoke").and_then(|i| args.get(i + n)).cloned();
            let place = (roam_mode == roam_smoke::Mode::ScriptWalk).then(|| {
                let num = |n: usize| at(n).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
                (at(3).unwrap_or_default(), Cell(num(4), num(5)), Cell(num(6), num(7)))
            });
            let dir = (roam_mode == roam_smoke::Mode::ScriptWalk).then(|| at(2).map_or_else(|| base.join("script-walk"), PathBuf::from));
            let battle = match at(8).as_deref() {
                Some("battle-trainer") => Some(script_stills::BattleKind::Trainer(at(9).and_then(|v| v.parse().ok()).unwrap_or(116))),
                Some("battle-wild") => Some(script_stills::BattleKind::Wild),
                Some("battle-roam") => Some(script_stills::BattleKind::WildRoam),
                _ => None,
            };
            script_stills::ScriptStills::new(dir, place, at(8).as_deref() == Some("played"), at(8).as_deref() == Some("stand"), battle, base.join("roam-smoke-result.json"))
        })
        .add_systems(PreUpdate, script_stills::drive.after(gamepad::translate))
        .insert_resource(talk_stills::TalkStills::new((roam_mode == roam_smoke::Mode::Talk).then(|| {
            args.iter().position(|a| a == "--roam-smoke").and_then(|i| args.get(i + 2)).map_or_else(|| base.join("talk-stills"), PathBuf::from)
        }), base.join("roam-smoke-result.json")))
        .add_systems(PreUpdate, talk_stills::drive.after(gamepad::translate))
        .init_resource::<exhibit::View>()
        // Day and night (0.20.0): the clock, the hour's light on the sun, the ambient light, the haze and the dome. After the field (it
        // says whether the player can walk) and the exhibit (its dimming); before the sky, the haze's fog and the dome are written.
        .init_resource::<daynight_scene::DayLook>()
        .init_resource::<daynight_scene::Walking>()
        .init_resource::<daynight_scene::Indoors>()
        .init_resource::<daynight_scene::LightDim>()
        // The field's weather on the picture (weather_screen.rs): the shade of the forests, the Mansion and Navel Rock's summit, and the fog of the Pokemon Tower and the Lost Cave.
        .init_resource::<weather_screen::Weather>()
        .add_plugins(bevy::ui_render::prelude::UiMaterialPlugin::<weather_screen::WeatherMaterial>::default())
        .add_systems(Startup, weather_screen::setup)
        .init_resource::<zone_scene::ZonesAhead>()
        .init_resource::<presentation::LatePeople>()
        .add_observer(zone_scene::count_piece)
        .init_resource::<zone_scene::ZoneSolid>()
        .init_resource::<zone_scene::ZoneFog>()
        .init_resource::<zone_scene::ZoneSun>()
        .insert_resource(daynight_scene::HourPin(reel::hour(&args, reel_film.as_ref().map(|f| f.shot))))
        .init_resource::<heal_screen::Heal>()
        .add_systems(Startup, move_look::setup)
        .add_systems(PostUpdate, move_look::draw.after(bevy::transform::TransformSystems::Propagate).after(bevy::camera::visibility::VisibilitySystems::CheckVisibility))
        .add_systems(PostUpdate, move_look::marks.after(bevy::transform::TransformSystems::Propagate))
        .add_plugins(bevy::ui_render::prelude::UiMaterialPlugin::<feedback::FeedbackMaterial>::default())
        .add_systems(Startup, feedback::setup)
        .init_resource::<feedback::Kept>()
        .init_resource::<pc_screen::PcDraw>()
        .insert_resource(model_sheet::Sheet::new(model_sheet.clone()))
        .insert_resource(model_probe::Probe::new(model_probe.clone()))
        .insert_resource(look_sheet::LookSheet::new(look_sheet.clone()))
        // Pictures of the world from given places and camera directions (--capture <dir> --shots <file>).
        .insert_resource(world_shots::WorldShots::from_args(&args))
        .init_resource::<world_shots::ViewOverride>()
        .add_systems(PreUpdate, world_shots::drive.after(gamepad::translate))
        // The real player's walk along given legs (--capture <dir> --walk <file>, S-10).
        .insert_resource(walk_check::Walk::from_args(&args))
        .insert_resource(scene_chain::Running(scenes))
        .insert_resource(long_run::LongRun::from_args(&args))
        .add_systems(PreUpdate, long_run::drive.after(gamepad::translate))
        .add_systems(PreUpdate, walk_check::drive.after(gamepad::translate))
        .insert_resource(style_sheet::StyleSheet::new(style_sheet.clone()))
        .add_systems(Startup, (style_sheet::setup, ui_icons::setup))
        .init_resource::<portraits::Portraits>()
        .init_resource::<item_balls::ItemPictures>()
        .init_resource::<portraits::BoxPortraits>()
        .add_systems(PreUpdate, style_sheet::drive.after(gamepad::translate))
        .add_systems(PreUpdate, look_sheet::drive.after(gamepad::translate))
        .add_systems(PreUpdate, roam_smoke::drive.after(gamepad::translate))
        .insert_resource(battle_flow_smoke::BattleFlowSmoke::new(
            battle_flow,
            base.join("battle-flow-smoke-result.json"),
            args.iter().position(|a| a == "--battle-flow-cases").and_then(|i| args.get(i + 1)).map(String::as_str),
        ))
        .add_systems(PreUpdate, battle_flow_smoke::drive.after(gamepad::translate))
        .add_systems(PostUpdate, battle_flow_smoke::watch_growth)
        .insert_resource(looks_smoke::LooksSmoke::new(battle_looks, base.join("battle-looks-smoke-result.json")))
        .add_systems(PreUpdate, looks_smoke::drive.after(gamepad::translate))
        .add_systems(Last, smoke_clock::hold_for_stills.after(flat_check::release_shots).run_if(move || battle_flow || battle_looks || trainer_looking))
        .insert_resource(trainer_look::TrainerLook::new(trainer_ask, base.clone()))
        .add_systems(PreUpdate, trainer_look::drive.after(gamepad::translate))
        .insert_resource(team_smoke::TeamSmoke::new(team_smoke, base.join("team-smoke-result.json")))
        .add_systems(PreUpdate, (team_smoke::drive, team_smoke::hold_scene).chain().after(gamepad::translate))
        .insert_resource(service_smoke::ServiceSmoke::new(service_smoke, base.join("service-smoke-result.json")))
        .add_systems(PreUpdate, service_smoke::drive.after(gamepad::translate))
        .insert_resource(ride_smoke::RideSmoke::new(ride_smoke, base.join("ride-smoke-result.json")))
        .add_systems(PreUpdate, ride_smoke::drive.after(gamepad::translate))
        .add_systems(Last, (ride_smoke::shot_log, ride_smoke::growth_log))
        .add_systems(Last, models::mount_report)
        .insert_resource(stutter_smoke::StutterSmoke::new(stutter_smoke, base.join("stutter-smoke-result.json")))
        .add_systems(PreUpdate, stutter_smoke::drive.after(gamepad::translate))
        .add_systems(PostUpdate, (stutter_smoke::count_roots, stutter_smoke::mark_post).chain().before(bevy::transform::TransformSystems::Propagate))
        .add_systems(Last, stutter_smoke::mark_last)
        .insert_resource(shop_smoke::ShopSmoke::new(shop_smoke, base.join("shop-smoke-result.json")))
        .add_systems(PreUpdate, shop_smoke::drive.after(gamepad::translate))
        .insert_resource(own_smoke::OwnSmoke::new(own_smoke, base.join("own-smoke-result.json")))
        .add_systems(PreUpdate, own_smoke::drive.after(gamepad::translate))
        .insert_resource(exhibit_smoke::ExhibitSmoke::new(exhibit_smoke, base.join("exhibit-smoke-result.json")))
        .add_systems(PreUpdate, exhibit_smoke::drive.after(gamepad::translate))
        .insert_resource(slot_smoke::SlotSmoke::new(slot_smoke, base.join("slot-smoke-result.json")))
        .add_systems(PreUpdate, slot_smoke::drive.after(gamepad::translate))
        .insert_resource(choice_smoke::ChoiceSmoke::new(choice_smoke, base.join("choice-smoke-result.json")))
        .add_systems(PreUpdate, choice_smoke::drive.after(gamepad::translate))
        .insert_resource(bill_smoke::BillSmoke::new(bill_smoke, base.join("bill-smoke-result.json"), promo.clone()))
        .add_systems(PreUpdate, bill_smoke::drive.after(gamepad::translate))
        .insert_resource(match reel::SoundCapture::from_args(&args, promo.as_ref()) {
            Ok(capture) => capture,
            Err(e) => {
                eprintln!("{e}");
                firered_native_prototype::log_out::exit(1)
            }
        })
        .insert_resource(reel::ReelState::new(reel_film.as_ref(), base.join("reel-result.json")))
        .add_systems(PreUpdate, reel::drive.after(gamepad::translate))
        .add_systems(PreUpdate, reel::act.after(reel::drive))
        .add_systems(PreUpdate, reel::card.after(reel::drive))
        .insert_resource(pc_smoke::PcSmoke::new(pc_smoke, base.join("pc-smoke-result.json")))
        .add_systems(PreUpdate, pc_smoke::drive.after(gamepad::translate))
        .init_resource::<teleporter_screen::TeleporterDraw>()
        .init_resource::<cell_screen::CellPlay>()
        .init_resource::<ss_anne_screen::ShipDraw>()
        .init_resource::<ferry_screen::FerryDraw>()
        .add_systems(Last, persistence::on_exit)
        // E-2: the base stats follow the rules before anything this frame reads a Pokemon's stats.
        .add_systems(PreUpdate, persistence::follow_rules)
        .add_systems(PreUpdate, persistence::follow_shoes)
        .init_resource::<models::ModelCache>()
        .init_resource::<menu_repeat::MenuRepeat>()
        .init_resource::<dex_model::DexModel>()
        .init_resource::<fade::Fade>()
        .init_resource::<battle_blur::Blur>()
        .init_resource::<battle_wipes::Wipe>()

        .init_resource::<easy_chat_draw::EasyChatDraw>()
        .init_resource::<mail_card::MailCard>()
        .insert_resource(softlock::Mode { fault_run: qa })
        .init_resource::<after_catch::DexPage>()
        .init_resource::<script_music::ScriptMusic>()
        .init_resource::<models::KindGraphs>()
        .insert_resource(models::Warmer::new(model_sheet.is_none() && model_probe.is_none() && !args.iter().any(|a| a == "--no-warm")))
        .init_resource::<models::CryHeard>()
        .init_resource::<follow_field::Follow>()
        .init_resource::<follow_field::DayCareScene>()
        .init_resource::<field_fx_draw::FxState>()
        .insert_resource(report::game_log().clone())
        .init_resource::<report::ReportScreen>()
        .add_systems(PreUpdate, report::controls.after(gamepad::translate).after(launcher_smoke::drive))
        .add_plugins(cpu_copies::HandOver)
        // The crossing and long-frame lines (after DefaultPlugins: it times the render world too).
        .add_plugins(crossing_log::install)
        .add_plugins(bevy::ui_render::prelude::UiMaterialPlugin::<recap::GrayMaterial>::default())
        .add_systems(Startup, recap::setup)
        .add_systems(Last, fade::drawn)
        .add_systems(bevy::app::SpawnScene, stutter_smoke::mark_scene_start.before(bevy::scene::scene_spawner_system))
        .add_systems(bevy::app::SpawnScene, stutter_smoke::mark_scene_end.after(bevy::scene::scene_spawner_system))
        .add_systems(PreUpdate, letsgo_material::hold_textures.after(bevy::asset::handle_internal_asset_events).before(bevy::asset::AssetTrackingSystems))
        .add_systems(PostUpdate, letsgo_material::arrived_with_chain.after(bevy::asset::AssetEventSystems))
        .init_resource::<cpu_copies::MeshBounds>()
        .add_plugins(cpu_copies::GpuWatch { on: qa })
        .add_plugins(picture_share::PictureShare)
        .insert_resource(sky_band::SkyBand::new(qa && !stutter_smoke))
        .add_systems(PostUpdate, world_material::roof_shadows.after(bevy::transform::TransformSystems::Propagate).after(bevy::camera::visibility::VisibilitySystems::CalculateBounds).before(bevy::camera::visibility::VisibilitySystems::CheckVisibility))
        .add_systems(PostUpdate, sky_band::note.after(bevy::camera::visibility::VisibilitySystems::CalculateBounds).before(cpu_copies::release))
        .add_systems(PostUpdate, (cpu_copies::release, cpu_copies::restore).chain().after(bevy::camera::visibility::VisibilitySystems::CalculateBounds).after(bevy::asset::AssetEventSystems))
        .init_resource::<letsgo_material::MipWork>()
        .init_resource::<scenery_loaded::SceneryLoaded>()
        .add_systems(PostUpdate, display::pointer)
        .add_plugins(update_systems)
        .run();
    // The game ended by itself: no marker is left for the next start to find.
    firered_native_prototype::crash_log::clear_running(&base);
}
/// Every system of the Update schedule, in one place: the game adds it, and a test builds the same schedule with no window, so
/// that no two orders that contradict each other can pass the suite and stop the game at its first frame.
fn update_systems(app: &mut App) {
    app
        .add_systems(Update, story_smoke::take_still.after(hud))
        .add_systems(Update, gamepad::pad_smoke)
        // `--max-fps <n>` (test runs, from tools/run-smoke.ps1): the smokes count frames, and were written
        // at the display's 240 a second; without a cap and without vsync they ran at 300 to 400 and a wait
        // of a few frames no longer outlasted a step (BL-3019).
        .add_systems(Update, (intro_film_play::drive.before(launcher::controls).before(launcher::mouse).before(launcher::draw), intro_film_play::cards.after(intro_film_play::drive), intro_film_play::stills.after(intro_film_play::drive), intro_film_play::fight.after(intro_film_play::drive).after(battle_director::run).before(battle_stage::update).before(models::update), intro_film_play::bits.after(intro_film_play::fight)))
        .add_systems(Update, (gpu_watch::force, gpu_watch::memory_minute))
        .add_systems(Update, presentation::animate_water)
        .add_systems(Update, presentation::unsettle_modified_scenes)
        .add_systems(Update, models::dress_player.before(models::update))
        .add_systems(Update, made_light::apply.after(made_play::draw))
        .add_systems(Update, made_light::shadows.after(made_play::draw))
        .add_systems(Update, mosaic::update.after(roaming::update))
        .add_systems(Update, (battle_start::update.after(battle_director::run), battle_start::warm))
        .add_systems(Update, dense::follow_option)
        .add_systems(Update, screens_up::shut_for_battle.before(roaming::update).before(models::update))
        .add_systems(Update, hall_of_fame_screen::draw)
        .add_systems(Update, party_balls::draw.after(battle_screen::cards))
        .add_systems(Update, league_light::apply)
        .add_systems(Update, after_catch::draw)
        .add_systems(Update, closing_card::draw)
        .add_systems(Update, (ui_cries::summary, ui_cries::dex, ui_cries::learned_fanfare))
        .add_systems(Update, keep_region_section)
        .add_systems(Update, trade_cable_screen::draw.after(evolution_screen::update))
        .add_systems(Update, evolution_screen::stage.after(evolution_screen::update))
        .add_systems(Update, trade_scene::update.after(evolution_screen::stage))
        .add_systems(Update, hatch_screen::update.after(evolution_screen::update))
        .add_systems(Update, hatch_screen::stage.after(hatch_screen::update))
        .add_systems(Update, hatch_screen::draw.after(evolution_screen::draw))
        // The party screen draws after the keys that change HP (the use frame shows the old HP, the next one the first step: party_menu.c
        // 1674-1717), never before them by the scheduler's chance.
        .add_systems(Update, ((start_menu::portraits_for_team, launcher::draw, welcome_screen::draw, mon_pic::draw, mon_pic::slide, start_menu::draw, pokemon_screen::draw.after(team_screen::controls).after(bag_screen::controls), bag_draw::draw, shop_draw::draw, trainer_card::draw).chain(), (fame_screen::draw, town_map_screen::draw, diploma_screen::draw, help_screen::open_from_menu, help_screen::draw, slot_screen::draw, pokedex_screen::draw, option_screen::draw, field_hud::draw, choice_screen::draw, choice_screen::place, evolution_screen::draw, boxes_screen::draw).chain()).chain())
        .add_systems(Update, dex_model::update.after(pokedex_screen::draw))
        .add_systems(Update, braille_window::draw.after(hud).before(panel_cue))
        .add_systems(Update, (panel_cue.after(hud).before(font_safe_text), ui_parts::bob_wait_cues.after(panel_cue), ui_parts::pulse_move_halos))
        .add_systems(Update, battle_stage::track_safe_bottom)
        .add_systems(Update, fade::update_after_every_warp())
        .add_systems(Update, (field_screen::sweet_tint, field_screen::sweet_tint_plain, field_screen::sweet_keep_player))
        .add_systems(Update, battle_blur::update)
        // The white bars and the slice a TEACHY TV lesson's battle begins with (battle_wipes.rs).
        .add_systems(Update, battle_wipes::update)
        // The TEACHY TV's frame behind its list (teachy_tv_screen.rs).
        .add_systems(Update, teachy_tv_screen::update)
        .add_systems(Update, script_music::draw.after(field_screen::update))
        .add_systems(Update, (grass_smoke::lose, grass_smoke::check))
        .add_systems(Update, (models::swim_rings, models::swim_tubes).after(models::update))
        .add_systems(Update, models::sea_rafts.after(models::update))
        .add_systems(Update, models::afloat_casts_no_shadow.after(models::update))
        .add_systems(Update, walk_stills::capture.after(models::update))
        .add_systems(Update, door_panels::animate.after(models::update))
        .add_systems(Update, script_stills::capture.after(models::update))
        .add_systems(Update, battle_stage::strip_census_run)
        .add_systems(Update, talk_stills::capture.after(models::update))
        .add_systems(Update, (weather_screen::step, weather_screen::shade_plain, weather_screen::fog_layer).chain().after(field_screen::update).after(field_screen::sweet_tint_plain))
        .add_systems(Update, zone_scene::play_machines.after(field_screen::update))
        .add_systems(Update, zone_scene::retry_failed_zone_files.after(field_screen::update))
        .add_systems(Update, zone_scene::ask_zones_ahead.after(presentation::rebuild))
        // (before the rebuild: what a crossing leaves behind is not despawned in the crossing's own frame)
        .add_systems(Update, zone_scene::let_leaving_go.before(presentation::rebuild))
        .add_systems(Update, zone_scene::give_zone_scenes.after(presentation::rebuild))
        .add_systems(Update, zone_scene::make_zones_ahead.after(zone_scene::ask_zones_ahead))
        .add_systems(Update, presentation::make_late_people.after(presentation::rebuild))
        .add_systems(Update, zone_scene::zone_solid.after(field_screen::update))
        .add_systems(Update, zone_scene::fog_by_depth)
        .add_systems(Update, zone_scene::zone_fog.after(zone_scene::zone_sun).after(daynight_scene::haze).after(presentation::effects))
        .add_systems(Update, zone_scene::zone_sun.after(field_screen::update).before(daynight_scene::shine))
        .add_systems(Update, zone_scene::zone_sounds.after(field_screen::update))
        .add_systems(
            Update,
            (daynight_scene::gate, daynight_scene::where_am_i, daynight_scene::clock, daynight_scene::shine, daynight_scene::haze, daynight_scene::exit_light, letsgo_material::tint_skies)
                .chain()
                .after(field_screen::update)
                .after(exhibit::drive)
                .before(presentation::effects)
                .before(letsgo_material::sky),
        )
        .add_systems(Update, (exhibit::track, exhibit::drive, exhibit::see_through).chain().after(field_screen::update).before(presentation::animate))
        .add_systems(Update, heal_screen::update.after(models::update))
        .add_systems(Update, move_look::hold_look_files.before(move_look::warm))
        .add_systems(Update, move_look::warm)
        .add_systems(Update, battle_stage::arena_warm::warm_arena.after(battle_stage::update))
        .add_systems(Update, made_play::warm_models.after(move_look::hold_look_files))
        .add_systems(Update, made_play::warm_particles.after(move_look::hold_look_files))
        .add_systems(Update, made_play::hold_for_parts.after(made_play::warm_models))
        .add_systems(Update, move_look::widen_grey_pictures)
        .add_systems(Update, (battle_stage::sync, battle_stage::hold_reveal).chain().after(battle_director::run).before(battle_stage::update).before(move_look::body).before(models::update))
        .add_systems(Update, move_look::body.after(battle_director::run).before(models::update))
        .add_systems(Update, (shiny_sparkle::battle_stars, shiny_sparkle::field_stars).after(battle_director::run).after(roaming::update))
        .add_systems(Update, size_aura::field_auras.after(roaming::update))
        .add_systems(Update, (move_screen::keep_warm, move_screen::update, move_screen::apply_wash, move_screen::apply_stripes).chain().after(move_look::body).after(battle_stage::camera).before(models::update))
        .add_systems(Update, move_look::models_on_look.after(move_look::body))
        .add_systems(Update, made_play::draw.after(battle_stage::camera).before(move_screen::update))
        .init_resource::<battle_stage::MoveStage>()
        .add_systems(Update, battle_stage::move_stage.after(made_play::draw))
        .add_systems(Update, made_play::pose.after(made_play::draw))
        .add_systems(Update, made_play::glow.before(letsgo_material::swap))
        .add_systems(Update, made_play::wear_programs.before(letsgo_material::swap))
        .add_systems(Update, made_play::program_pose.after(made_play::draw))
        // The screen's feedback of a made move (feedback.rs).
        .add_systems(Update, feedback::update.after(made_play::draw))
        .add_systems(Update, made_play::glare)
        .add_systems(Update, (zone_effects::draw, battle_weather::draw).after(made_play::draw))
        .add_systems(Update, cell_screen::update.after(presentation::animate).after(battle_stage::camera).after(zone_effects::draw).after(models::update).after(models::ride_mount).after(models::follower_ball).before(teleporter_screen::update))
        .add_systems(Update, move_look::tint_look_models.after(move_look::models_on_look))
        .add_systems(Update, pc_screen::update.after(models::update))
        .add_systems(Update, scene_chain::drive)
        .add_systems(Update, (item_balls::set_up, item_balls::draw_while_shown))
        .add_systems(Update, (portraits::update, portraits::box_feed, portraits::box_update))
        .add_systems(Update, cell_screen::seen_where_they_go.after(cell_screen::update))
        .add_systems(Update, cell_screen::wall_behind_stage.after(cell_screen::update))
        .add_systems(Update, cell_screen::shift_moved.after(cell_screen::update))
        .add_systems(Update, cell_screen::find_players.before(cell_screen::update))
        .add_systems(Update, teleporter_screen::update.after(models::update))
        .add_systems(Update, ss_anne_screen::update.after(models::update))
        .add_systems(Update, truck_draw::update.after(models::update))
        .add_systems(PostUpdate, push_pose::update.after(bevy::app::AnimationSystems).before(bevy::transform::TransformSystems::Propagate))
        .add_systems(Update, desk_egg::update.after(models::update))
        .add_systems(Update, ferry_screen::update.after(presentation::animate).after(battle_stage::camera))
        .add_systems(Update, roam_smoke::check)
        .add_systems(Update, model_sheet::run.after(models::update))
        .add_systems(Update, easy_chat_draw::draw)
        .add_systems(Update, (mail_card::update, mail_card::draw).chain())
        .add_systems(Update, softlock::watch)
        .add_systems(Update, models::cache.after(models::update))
        .add_systems(Update, models::watch_loads.before(fade::update))
        .add_systems(Update, models::warm.after(models::cache))
        .add_systems(Update, models::late_clips.before(models::update))
        .add_systems(Update, models::ride_mount.after(models::update))
        .add_systems(Update, models::part_shows.after(models::update))
        .add_systems(Update, models::ride_clock.after(models::update).after(models::ride_mount))
        .add_systems(Update, |sim: Res<Simulation>, mut last: Local<String>| {
            // crash-log.txt says which map the player was on.
            if *last != sim.game.map {
                last.clone_from(&sim.game.map);
                firered_native_prototype::crash_log::set_map(&last);
            }
        })
        .add_systems(Update, (models::eye_scan, models::face_scan, models::cry_listen, models::face_play, models::film_faces, models::sleep_eyes, models::sleep_zzz).chain().after(models::update))
        .add_systems(Update, (models::iris_scan, models::iris_play).chain().after(models::update))
        .add_systems(Update, field_fx_draw::update.after(field_screen::update))
        .add_systems(Update, follow_field::observe.after(advance).after(field_screen::update).before(models::update))
        .add_systems(Update, follow_field::talk.after(input).before(advance))
        .add_systems(Update, models::follower_model.after(follow_field::observe))
        .add_systems(Update, models::follower_ball.after(follow_field::observe).after(models::update))
        .add_systems(Update, ride_field::keep.before(models::update))
        .add_systems(Update, surf_field::drive.after(advance).before(models::update))
        .add_systems(Update, field_move_use::drive.after(advance).before(surf_field::drive))
        .add_systems(Update, (flight_field::drive.after(surf_field::drive).before(models::update), flight_field::clouds, flight_field::frame_log))
        .add_systems(Update, models::follow_scenery_flag.before(field_screen::update))
        .add_systems(Update, models::fill_bases.after(models::follow_scenery_flag))
        .add_systems(Update, models::follow_scenery_blocks.after(models::follow_scenery_flag).before(field_screen::update))
        .add_systems(Update, (report::press, report::draw))
        .add_systems(Update, model_probe::run.after(models::cache))
        .add_systems(Update, (display::apply, speed_badge))
        // A LOAD GAME / CONTINUE runs inside `input` (it sets the map and marks the world dirty): the scenes of that map are asked for after it, the same frame,
        // so `rebuild` finds them (a rebuild with none drew the map without its trees and gate houses: look-viridian-forest-drawn-without-trees).
        .add_systems(Update, presentation::keep_scenes.after(input).before(presentation::rebuild).run_if(title_gate::world_may_start))
        .add_systems(Update, fade::upload_limit.after(fade::update))
        .add_systems(Update, fade::tell_the_game.after(fade::update))
        .add_systems(Update, (recap::keys, recap::draw))
        .add_systems(Update, presentation::border_trees.after(presentation::rebuild))
        // #746 (Opus read): the ahead work (terrain, pieces and people, border fill) runs after everything that moves the player and marks the
        // simulation dirty (advance, field_screen::update: the chain up to persistence::update) and before the rebuild, so on a crossing's frame
        // all three see it dirty and return: that frame does only the crossing, and the ahead work for the new map starts on the next one.
        .add_systems(Update, presentation::note_pace.after(persistence::update).before(presentation::build_ahead).before(presentation::build_ahead_scenery).before(presentation::build_ahead_border))
        .add_systems(Update, presentation::build_ahead.after(persistence::update).before(stutter_smoke::mark_rebuild_start))
        .add_systems(Update, presentation::build_ahead_scenery.after(persistence::update).before(stutter_smoke::mark_rebuild_start))
        .add_systems(Update, presentation::far_lawn_look)
        .add_systems(Update, presentation::build_ahead_border.after(persistence::update).before(stutter_smoke::mark_rebuild_start))
        .add_systems(Update, presentation::hide_ahead_pieces.after(presentation::build_ahead_scenery))
        .add_systems(Update, presentation::release_pieces.after(presentation::rebuild))
        .add_systems(Update, presentation::settle_queued.after(presentation::release_pieces))
        .add_systems(Update, stutter_smoke::mark_rebuild_start.before(presentation::rebuild))
        .add_systems(Update, stutter_smoke::mark_rebuild_end.after(presentation::rebuild))
        .add_systems(Update, legend_look::update.after(presentation::animate))
        .add_systems(Update, letsgo_material::stand_in_for_lost_pictures)
        .add_systems(Update, scenery_fit::fit.after(presentation::rebuild))
        .add_systems(Update, scenery_loaded::track.after(scenery_fit::fit).after(presentation::release_pieces))
        .add_systems(Update, scenery_loaded::tour_counts.after(scenery_loaded::track))
        .add_systems(Update, scene_anim::play.after(letsgo_material::swap))
        .add_systems(Update, letsgo_material::water_ready.after(letsgo_material::swap))
        .add_systems(Update, letsgo_material::side_uv_cliffs.after(letsgo_material::swap))
        .add_systems(Update, letsgo_material::fade_made_rock.after(letsgo_material::swap))
        .add_systems(Update, letsgo_material::plain_broadleaf_trees.after(letsgo_material::swap))
        .add_systems(Update, (letsgo_material::soil_lawns, letsgo_material::soil_edge_material).chain().after(letsgo_material::swap))
        .add_systems(Update, (letsgo_material::swap, letsgo_material::pool_water, letsgo_material::toggle, letsgo_material::look, letsgo_material::images, letsgo_material::sky, letsgo_material::fade, presentation::exit_pane_view, letsgo_material::fade_diag, letsgo_material::clear_near_eye, letsgo_material::far_shadows).chain())
        .add_systems(Update, (world_material::shadows, world_material::cave_shadows.after(daynight_scene::where_am_i)).chain())
        .add_systems(Update, (letsgo_material::record_made_water, letsgo_material::outer_water_look).chain().after(letsgo_material::swap))
        .add_systems(Update, frame_chain());
}

/// The frame's systems in the order they run. Its own function so that a test can initialise the schedule with no window: a
/// system ordered against its own place in the chain stops the game at its first frame.
fn frame_chain() -> bevy::ecs::schedule::ScheduleConfigs<bevy::ecs::system::ScheduleSystem> {
    (
        (story_bot::run, smoke::replay).chain(),
        battle_screen::replay,
        field_screen::replay,
        ((help_screen::input, help_screen::over_screens, menu_sounds::update).chain(), hand_back::new_frame, menu_repeat::repeat, boxes_screen::pc, boxes_screen::controls, team_screen::controls, (bag_screen::controls, bag_screen::demo_sync).chain(), (escape_scene::drive, itemfinder_scene::drive, vs_seeker_scene::drive, ride_field::handle).chain(), fishing_scene::drive, shop_screen::controls, (trainer_card::controls, fame_screen::demo, fame_screen::controls, town_map_screen::controls, hall_of_fame_screen::controls).chain(), pokedex_screen::controls, option_screen::controls, evolution_screen::update, launcher::mouse, (launcher::controls, launcher::title_cry).chain(), welcome_screen::controls, start_menu::save_menu_mouse, start_menu::controls, input).chain(),
        (slice_start::update, slice_start::auto).chain(),
        (battle_screen::controls, field_screen::send_in, scripted_battle::drive, teachy_tv_battle::drive, after_catch::drive, after_catch::effects, battle_director::run).chain(),
        (field_screen::note_device, choice_screen::controls.after(menu_repeat::repeat), slot_screen::controls.after(menu_repeat::repeat), advance, sound_device::advance).chain(),
        field_screen::update,
        roaming::update,
        persistence::update,
        presentation::rebuild.run_if(title_gate::world_may_start),
        presentation::animate,
        presentation::effects,
        (battle_stage::update, battle_stage::clear_strip, battle_stage::ghost_board, battle_stage::battle_boards, battle_stage::camera, battle_stage::lens_pieces, battle_stage::backdrop, billboard::follower_board, billboard::face, models::hands, models::person_boxes, battle_stage::ball, battle_stage::ball_model, battle_stage::shade_ball).chain(),
        presentation::sway,
        models::update,
        (music::update, sound_device::output).chain(),
        hud,
        (battle_screen::draw, battle_screen::log_box_fit, battle_screen::forget_panel, level_up_panel::draw, battle_screen::caught_mark, battle_screen::cards, battle_screen::chooser_hint, battle_screen::fit_command_bar, battle_stage::hud_style).chain(),
        (
            font_safe_text,
            font_safe_spans,
            // After every system that shows or hides UI panels, before the capture.
            screenshot_without_ui.run_if(|| std::env::args().any(|a| a == "--no-hud")),
            capture_frame,
        )
            .chain(),
    )
        .chain()
}
fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut p: ResMut<Preferences>,
    time: Res<Time>,
    mut exit: MessageWriter<AppExit>,
    mouse: Res<AccumulatedMouseMotion>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut window: Single<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut battle: ResMut<battle_screen::Screen>,
    mut field: ResMut<field_screen::Field>,
    mut session: ResMut<persistence::Session>,
    pad: Res<gamepad::Pad>,
    director: Res<battle_director::Director>,
    (team, mut menu, bag, card, town_map, dex, evo, boxes, mut report_screen, hall_of_fame): (Res<team_screen::Team>, ResMut<start_menu::StartMenu>, Res<bag_screen::BagScreen>, Res<trainer_card::TrainerCard>, Res<town_map_screen::TownMapScreen>, Res<pokedex_screen::PokedexScreen>, Res<evolution_screen::Evolution>, Res<boxes_screen::BoxesScreen>, ResMut<report::ReportScreen>, Res<hall_of_fame_screen::HallOfFameScreen>),
    (mut title_screen, mut welcome, fame, picker, printer): (ResMut<launcher::Launcher>, ResMut<welcome_screen::WelcomeScreen>, Res<fame_screen::FameScreen>, Res<ride_field::SelectPicker>, Res<field_hud::BoxPrinter>),
    // (the catalog is optional: the screens' own tests run this system with none)
    catalog: Option<Res<models::Catalog>>,
) {
    // The launcher's choice (BL-3014 T2): a save to play, a new game, or quit. Done here, where the world is.
    if let Some(launcher::Act::Title { save }) = title_screen.pending {
        // RETURN TO TITLE (H-13): FireRed's YES saves first; then the launcher, its cards read again.
        title_screen.pending = None;
        if save && field_screen::may_save(&field, &s.game, battle.active, director.returning()) {
            let saved = session.save_now(&s.game);
            let frames = if saved.is_ok() { crate::persistence::SAVE_LINE_FRAMES } else { crate::persistence::NOTE_FRAMES };
            session.notice = Some((saved.unwrap_or_else(|e| format!("Could not save: {e}")), frames));
        }
        let world = s.world.clone();
        title_screen.open_on(session.folder(), &world);
    }
    // QUIT THE GAME from EXIT (BL-3060): FireRed's YES saves first; then the game closes.
    // A save that fails keeps the game open, with the reason shown.
    if let Some(launcher::Act::Leave { save }) = title_screen.pending {
        title_screen.pending = None;
        match if save && field_screen::may_save(&field, &s.game, battle.active, director.returning()) { session.save_now(&s.game).map(|_| ()) } else { Ok(()) } {
            Ok(()) => {
                exit.write(AppExit::Success);
            }
            Err(e) => session.notice = Some((format!("Could not save: {e}"), crate::persistence::NOTE_FRAMES)),
        }
    }
    if let Some(act) = title_screen.pending.take() {
        let world = s.world.clone();
        let base = title_screen.base.clone();
        match act {
            launcher::Act::Quit | launcher::Act::Title { .. } | launcher::Act::Leave { .. } => {
                exit.write(AppExit::Success);
            }
            launcher::Act::Load(files::Slot::Autosave) => {
                *session = persistence::Session::open_from_autosave(&files::path(&base, files::Slot::Manual(1)), &mut s.game, &world);
            }
            launcher::Act::Load(slot) => {
                *session = persistence::Session::open(files::path(&base, slot), true, &mut s.game, &world);
            }
            launcher::Act::New => {
                // H-7: overwrites nothing now. The new game's first autosave replaces the AUTOSAVE; where that
                // held a game no SAVE has, the launcher asked first (V3-4). SAVE proposes the first empty save.
                let empty = (1..=files::MANUAL).find(|n| !files::path(&base, files::Slot::Manual(*n)).exists()).unwrap_or(1);
                // V-8 (0.9.0 C-2): every new game, Story or Free play, begins where FireRed's does, in the player's
                // room upstairs, as the intro import says (Session::begin).
                *session = persistence::Session::begin(files::path(&base, files::Slot::Manual(empty)), &mut s.game, &world, welcome.intro());
                // S-3: a Story game begins with Oak's welcome, which names the player and the rival; BOY or GIRL is asked where both
                // models are installed (Y-7). Its draw is FireRed's Random() for an empty player name.
                welcome.open(welcome_screen::two_models(|key| catalog.as_ref().is_some_and(|c| c.has(key))), session.state.rng.next16());
            }
        }
        if !matches!(act, launcher::Act::Quit | launcher::Act::Title { .. } | launcher::Act::Leave { .. }) {
            swap_in(&mut p, &mut s, &mut field, &mut battle, &mut session);
            // An old save turned into a story save says so, in the field's text box, waiting for A.
            if let Some(pages) = session.converted_card() {
                s.game.dialogue = Some((String::new(), pages, 0));
            }
            // The quest log (6d): a save with scenes plays its recap before the field; any other save goes straight to it.
            if matches!(act, launcher::Act::Load(_)) {
                let mut recap = std::mem::take(&mut session.recap);
                recap.begin(&mut s, &mut session);
                session.recap = recap;
            }
        }
        title_screen.open = false;
        title_screen.just_changed = true;
    }
    p.title = title_screen.blocks_field() || welcome.blocks_field();
    if p.title {
        s.controls = Input::default();
        s.free_vector = [0., 0.];
        // The mouse is free on the launcher (H-14); a click into the game captures it again, as always.
        p.captured = false;
        window.1.visible = true;
        window.1.grab_mode = CursorGrabMode::None;
        return;
    }
    // The POKéMON screen, the Bag or the start menu is open, or changed this frame: it had the keys, and
    // the world stands still (D-40, BL-2977, BL-2979). The Easy Chat screen too: Tab is its START (OK), so no settings panel opens over it.
    if team.blocks_field() || menu.blocks_field() || bag.blocks_field() || card.blocks_field() || town_map.blocks_field() || dex.blocks_field() || evo.blocks_field() || boxes.blocks_field() || fame.blocks_field() || report_screen.blocks_field() || hall_of_fame.blocks_field() || picker.blocks_field() || field.easy_chat_open() {
        s.controls = Input::default();
        s.free_vector = [0., 0.];
        return;
    }
    // No panel opens from a battle's start until its buttons are up (BL-3233: the opening never freezes over one).
    if keys.just_pressed(KeyCode::Tab) && !director.opening() {
        p.menu = !p.menu;
        p.reset_pending = false;
    }
    // F (RT on a controller; FireRed's R button) opens the HELP SYSTEM in the field, in the context of the map (help_screen::open_from_menu reads the request).
    // The help is off where FireRed turns it off (help_system::enabled_at): the title, a battle and its transition, a hatching or evolution, a script. The other screens
    // never reach here (they hold the field above).
    let moment = help_system::Moment { title: p.title, battle_or_transition: battle.active || director.opening(), hatching_or_evolving: evo.blocks_field(), scripted: help_system::script_keeps_help_off(field_free(&p, &s, &session, &field), s.game.dialogue.is_some()) };
    if keys.just_pressed(team_screen::NICKNAME_KEY) && !p.menu && help_system::enabled_at(moment) {
        menu.help_request = true;
    }
    // F1 (View on a controller) hides or shows the text box while exploring. It has no effect
    // while the box is needed (a dialogue, a choice, settings), which always show it.
    if keys.just_pressed(KeyCode::F1) && field_free(&p, &s, &session, &field) {
        p.hud_hidden = !p.hud_hidden;
    }
    // A script is running, or a map is being entered (its entry scripts and scenes not yet looked at): the player's keys
    // move nobody, in either way of moving (FireRed gives no step before a map's entry scripts have run).
    // (A line that is up while a map is entered, the whiteout's, still takes its A: the hold waits behind it.)
    // (A trainer who has seen the player holds him too, BL-3223: the "!", the walk up and the talk are one scene, and
    // the player moved through it in free movement, which the script's own lock does not stop.)
    if player_is_held(field.active(), field.sighting(), field.entering(), s.game.dialogue.is_some()) {
        if p.menu && keys.just_pressed(KeyCode::Escape) {
            p.menu = false;
        }
        if !p.menu {
            s.controls = Input::default();
            s.free_vector = [0., 0.];
            return;
        }
    }
    if keys.just_pressed(KeyCode::Escape) {
        if battle.active && !p.menu {
            // A world battle returns by itself (W2, design B-1); only the practice battle leaves on Esc.
            if !battle.integrated && (!battle.battle.is_wild || battle.battle.winner.is_some()) {
                battle.active = false;
                p.captured = false;
            }
        } else if s.game.dialogue.is_some() {
            s.game.cancel_dialogue();
        } else if p.menu {
            p.menu = false;
        } else if p.third_person && p.captured {
            p.captured = false;
        }
        // Nothing else: Esc (or a controller's B) with nothing open never closes the game; only EXIT's own question does.
    }
    if buttons.just_pressed(MouseButton::Left) && !p.menu {
        p.captured = true;
    }
    if keys.just_pressed(KeyCode::KeyZ) && !p.menu && !battle.active {
        p.game_speed = next_game_speed(p.game_speed);
        if !p.speed_hint.given {
            p.speed_hint = SpeedHint { given: true, left: 6. };
        }
    }
    if p.speed_hint.left > 0. {
        p.speed_hint.left -= time.delta_secs();
    }
    if keys.just_pressed(KeyCode::KeyB) && !p.menu && p.battle_slice && !battle.active && field_screen::field_takes_keys(&field, &s.game) {
        // The rival practice battle from the save (BL-3113, D-296); no team Pokémon able to battle: one line, no battle.
        match battle_screen::Screen::practice(&session) {
            Ok(practice) => *battle = practice,
            Err(line) => session.notice = Some((line, crate::persistence::NOTE_FRAMES)),
        }
    }
    let grab = p.third_person && p.captured && !p.menu && !battle.active && window.0.focused;
    window.1.visible = !grab;
    window.1.grab_mode = if grab {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };
    if grab && p.orbit {
        p.angle -= mouse.delta.x * 0.003;
        p.pitch = (p.pitch + mouse.delta.y * 0.003).clamp(0.05, 1.2);
    }
    s.free_vector = [0., 0.];
    s.controls = Input {
        interact: s.controls.interact,
        ..Default::default()
    };
    // F5 saves while exploring (V3-8): this game's own current save, with no menu and no question; with no save
    // of its own yet, SAVE's menu opens. A test run's own file is saved as before. Not under a warp's black, where no key acts
    // (the save made on quitting is not held).
    if keys.just_pressed(KeyCode::F5) && !p.menu && !s.game.screen_held && field_screen::may_save(&field, &s.game, battle.active, director.returning()) {
        if start_menu::quick_save_direct(&session) {
            let saved = session.save_now(&s.game);
            session.say_saved(&saved);
        } else if !menu.open {
            menu.open = true;
            menu.just_changed = true;
            menu.open_save(&session);
        }
    }
    if p.menu {
        s.controls = Input::default();
        // OPTION's row changed this frame (option_screen; the gamepad module reads the keys).
        let pick = pad.option_pick;
        if pick == Some(KeyCode::Digit1) {
            p.orbit = !p.orbit;
            p.save();
        }
        if pick == Some(KeyCode::Digit2) {
            p.smooth = !p.smooth;
            p.save();
        }
        if pick == Some(KeyCode::Digit3) {
            p.third_person = !p.third_person;
            p.captured = true;
            p.save();
        }
        if pick == Some(KeyCode::Digit4) {
            p.diagonal = !p.diagonal;
            p.save();
        }
        if pick == Some(KeyCode::Digit5) {
            p.free_move = !p.free_move;
            p.save();
        }
        if pick == Some(KeyCode::Digit6) {
            p.source_art = !p.source_art;
            s.dirty = true;
            p.save();
        }
        if pick == Some(KeyCode::Digit7) {
            p.music = !p.music;
            p.save();
        }
        // The two volume rows (W-3, Z-6): left and right step, A comes round.
        if matches!(pick, Some(KeyCode::F21 | KeyCode::F22)) {
            let (direction, wraps) = if pad.option_dir == 0 { (1, true) } else { (pad.option_dir, false) };
            if pick == Some(KeyCode::F21) {
                p.music_volume = next_volume(p.music_volume, direction, wraps);
            } else {
                p.sound_volume = next_volume(p.sound_volume, direction, wraps);
            }
            p.save();
        }
        // GAME SPEED (BL-3025 point 10): the same steps as Z on the field; never saved (D-24).
        if pick == Some(KeyCode::KeyZ) {
            p.game_speed = next_game_speed(p.game_speed);
        }
        // The RULES group (BL-2989 G1): the preset row sets every rule; a rule row on its own.
        if pick == Some(KeyCode::F13) {
            let r = session.state.rules();
            session.switch_rules(&mut s.game, r.step_preset(i32::from(pad.option_dir)));
        }
        if pick == Some(KeyCode::F14) {
            let mut r = session.state.rules();
            r.boxes_from_menu = !r.boxes_from_menu;
            session.state.rules = Some(r);
        }
        if pick == Some(KeyCode::F15) {
            let mut r = session.state.rules();
            r.remember_moves = !r.remember_moves;
            session.state.rules = Some(r);
        }
        if pick == Some(KeyCode::F16) {
            let mut r = session.state.rules();
            r.split = !r.split;
            session.state.rules = Some(r);
        }
        if pick == Some(KeyCode::KeyO) {
            p.battle_set = !p.battle_set;
            p.save();
        }
        if pick == Some(KeyCode::F17) {
            let mut r = session.state.rules();
            r.autosave = Some(!r.autosave());
            session.state.rules = Some(r);
        }
        if pick == Some(KeyCode::F27) {
            let mut r = session.state.rules();
            r.catch_formula = Some(!r.catch_formula());
            session.state.rules = Some(r);
        }
        if pick == Some(KeyCode::F25) {
            let mut r = session.state.rules();
            r.exp_share = Some(!r.exp_share());
            session.state.rules = Some(r);
        }
        // ABILITIES (BL-3151, AB-1): today's forms or FireRed's, one row.
        if pick == Some(KeyCode::F26) {
            let mut r = session.state.rules();
            r.abilities = Some(!r.abilities());
            session.state.rules = Some(r);
        }
        // POISON IN THE FIELD (BL-3217): FireRed's step poison, or none.
        if pick == Some(KeyCode::F28) {
            let mut r = session.state.rules();
            r.poison_field = Some(!r.poison_in_field());
            session.state.rules = Some(r);
        }
        // NICKNAME AFTER A CATCH (CT-3): FireRed's question after every catch, or none.
        if pick == Some(KeyCode::F30) {
            let mut r = session.state.rules();
            r.nickname_catch = Some(!r.nickname_after_catch());
            session.state.rules = Some(r);
        }
        // REGIONAL FORMS (FV-2): the Alolan forms and their traders, or FireRed's Kanto kinds alone.
        if pick == Some(KeyCode::F32) {
            let mut r = session.state.rules();
            r.regional_forms = Some(!r.regional_forms());
            session.state.rules = Some(r);
        }
        // WILD SIZE AND AURA (SZ-6): wild Pokemon in five sizes with an aura on the largest and smallest, or every one average.
        if pick == Some(KeyCode::F10) {
            let mut r = session.state.rules();
            r.wild_size = Some(!r.wild_size());
            session.state.rules = Some(r);
        }
        // TRAINERS and WILD POKEMON (0.19.0 TA-1, TA-2): SMART or ORIGINAL, SENSIBLE or ORIGINAL.
        if pick == Some(KeyCode::KanaMode) {
            let mut r = session.state.rules();
            r.smart_trainers = Some(!r.smart_trainers());
            session.state.rules = Some(r);
        }
        if pick == Some(KeyCode::IntlYen) {
            let mut r = session.state.rules();
            r.sensible_wild = Some(!r.sensible_wild());
            session.state.rules = Some(r);
        }
        // DAY AND NIGHT (0.20.0, TD-1): GAME TIME, PC CLOCK, ALWAYS DAY; left goes back, right and A go on.
        if pick == Some(KeyCode::F9) {
            let mut r = session.state.rules();
            r.day_night = Some(if pad.option_dir < 0 { r.day_night().previous() } else { r.day_night().next() });
            session.state.rules = Some(r);
        }
        // FREE PREMIER BALL (BL-3276): a PREMIER BALL thrown in for every ten POKé BALLS bought, or none.
        if pick == Some(KeyCode::F31) {
            let mut r = session.state.rules();
            r.premier_bonus = Some(!r.premier_ball_bonus());
            session.state.rules = Some(r);
        }
        // The Modern rows: TMs not used up, no bag limit, a REPEL asked for again.
        if pick == Some(KeyCode::F2) {
            let mut r = session.state.rules();
            r.tms_kept = Some(!r.tms_kept());
            session.state.rules = Some(r);
        }
        if pick == Some(KeyCode::F3) {
            let mut r = session.state.rules();
            r.bag_unlimited = Some(!r.bag_unlimited());
            session.state.rules = Some(r);
        }
        if pick == Some(KeyCode::F4) {
            let mut r = session.state.rules();
            r.repel_again = Some(!r.repel_again());
            session.state.rules = Some(r);
        }
        // BADGE STAT BOOSTS: FireRed's tenth from the badges in battle, or none.
        if pick == Some(KeyCode::F7) {
            let mut r = session.state.rules();
            r.badge_boost = Some(!r.badge_boost());
            session.state.rules = Some(r);
        }
        // BATTLE SCENES (MO-26): FULL, PLAIN, OFF, FULL.
        if pick == Some(KeyCode::Convert) {
            let mut r = session.state.rules();
            r.battle_scenes = Some(firered_native_prototype::big_moments::Scenes::from_index(r.battle_scenes()).next().index());
            session.state.rules = Some(r);
        }
        // TEXT SPEED: SLOW, MID, FAST, INSTANT, SLOW.
        if pick == Some(KeyCode::IntlRo) {
            let mut r = session.state.rules();
            r.text_speed = Some((r.text_speed() + 1) % 4);
            session.state.rules = Some(r);
        }
        // BATTLE CAMERA (BC-24): DYNAMIC or STATIC.
        if pick == Some(KeyCode::NonConvert) {
            let mut r = session.state.rules();
            r.battle_camera = Some(1 - r.battle_camera());
            session.state.rules = Some(r);
        }
        // MEGA EVOLUTION (MG-1): stones and the KEY STONE work in battle, or do nothing.
        if pick == Some(KeyCode::F33) {
            let mut r = session.state.rules();
            r.mega = Some(!r.mega_evolution());
            session.state.rules = Some(r);
        }
        // BREEDING (BR-6, ST-13, HA-15): each of the later games' egg rules is its own row; ON is Modern's, OFF is FireRed's.
        if pick == Some(KeyCode::F35) {
            let mut r = session.state.rules();
            r.egg_nature = Some(!r.egg_nature());
            session.state.rules = Some(r);
        }
        if pick == Some(KeyCode::Lang1) {
            let mut r = session.state.rules();
            r.egg_ivs = Some(!r.egg_ivs());
            session.state.rules = Some(r);
        }
        if pick == Some(KeyCode::Lang2) {
            let mut r = session.state.rules();
            r.egg_mother_moves = Some(!r.egg_mother_moves());
            session.state.rules = Some(r);
        }
        if pick == Some(KeyCode::Lang3) {
            let mut r = session.state.rules();
            r.egg_ball = Some(!r.egg_ball());
            session.state.rules = Some(r);
        }
        if pick == Some(KeyCode::Lang4) {
            let mut r = session.state.rules();
            r.egg_ability = Some(!r.egg_ability());
            session.state.rules = Some(r);
        }
        if pick == Some(KeyCode::Lang5) {
            let mut r = session.state.rules();
            r.egg_cycles = Some(!r.egg_cycles());
            session.state.rules = Some(r);
        }
        // MASTER TRAINERS (MT-1): Let's Go's Master Trainers after the Hall of Fame, or none. Its own key: F35 is EGG NATURE's.
        if pick == Some(KeyCode::F6) {
            let mut r = session.state.rules();
            r.master_trainers = Some(!r.master_trainers());
            session.state.rules = Some(r);
        }
        // AUTOSAVE is a rule (H-16): the preset row and its own row both change it.
        session.autosave = session.state.rules().autosave();
        if pick == Some(KeyCode::KeyJ) {
            p.roaming = !p.roaming;
            p.save();
        }
        if pick == Some(KeyCode::KeyV) {
            p.red_model = !p.red_model;
            p.save();
        }
        if pick == Some(KeyCode::KeyA) {
            p.character_animation = !p.character_animation;
            p.save();
        }
        if pick == Some(KeyCode::KeyT) {
            p.trainer_models = !p.trainer_models;
            p.save();
        }
        if pick == Some(KeyCode::KeyP) {
            p.pokemon_models = !p.pokemon_models;
            p.save();
        }
        if pick == Some(KeyCode::KeyH) {
            p.letsgo_shading = !p.letsgo_shading;
            p.save();
        }
        if pick == Some(KeyCode::KeyG) {
            p.battle_3d = !p.battle_3d;
            p.save();
        }
        if pick == Some(KeyCode::KeyK) {
            p.effects = !p.effects;
            p.save();
        }
        if pick == Some(KeyCode::KeyL) {
            p.letsgo_scenery = !p.letsgo_scenery;
            // The doors that open are the ones the scenery draws a panel for: the list follows the setting (door_anim.rs).
            s.game.door_cells = if p.letsgo_scenery { models::door_cells_of_install(&s.world) } else { Default::default() };
            s.dirty = true;
            p.save();
        }
        if pick == Some(KeyCode::KeyF) {
            p.toggle_fullscreen();
        }
        // GPU PREPROCESSING (BL-3098): saved now, used from the next start; the running game is unchanged.
        if pick == Some(KeyCode::F20) {
            p.gpu_preprocessing = !p.gpu_preprocessing;
            p.save();
        }
        // DENSE PARTICLES (L7): takes effect at once for the effects started after it (dense::follow_option).
        if pick == Some(KeyCode::F34) {
            p.dense_particles = !p.dense_particles;
            p.save();
        }
        // I'm stuck (BL-2926): the last place you healed, with no money lost, through the same move
        // a whiteout uses, so any future way of getting stuck has a way out. A script that is running
        // or waiting ends first (BL-2932): moved but still locked was no way out.
        // RETURN TO TITLE (H-13): FireRed's save question over the game, then the launcher.
        // REPORT A PROBLEM (RP-2): OPTION closes, and the report is made a few frames later, so its picture
        // shows the game as it was before OPTION opened, not the menu.
        if pick == Some(KeyCode::F19) {
            p.menu = false;
            report_screen.pending = 3;
        }
        // CONTROLS GUIDE (BL-3250): OPTION closes and the guide's pages open over the field, as a new game opens them.
        if pick == Some(KeyCode::F29) && !battle.active && !title_screen.open && welcome.welcome.is_none() {
            p.menu = false;
            welcome.open_guide();
        }
        if pick == Some(KeyCode::F18) && !battle.active && !title_screen.open {
            p.menu = false;
            title_screen.ask_return(field_screen::may_save(&field, &s.game, battle.active, director.returning()));
        }
        if pick == Some(KeyCode::KeyU) && !battle.active {
            field.abandon(&mut s, &mut session.state);
            match s.world.respawn(session.state.respawn) {
                Ok((map, cell)) => {
                    let home = map == "home";
                    s.place(&map, cell, (!home).then_some(Cell(0, -1)));
                }
                Err(e) => session.error = e,
            }
            p.menu = false;
        }
        return;
    }
    // During a battle, and while the field fades back in after one, the player does not move.
    if battle.active || director.returning() {
        s.controls = Input::default();
        return;
    }
    if p.orbit {
        let turn = u8::from(keys.pressed(KeyCode::KeyE)) as f32
            - u8::from(keys.pressed(KeyCode::KeyQ)) as f32;
        p.angle += turn * time.delta_secs() * 1.6;
        // Right stick looks around like the mouse (same signs), no cursor capture needed.
        if p.third_person && pad.look != Vec2::ZERO {
            p.angle -= pad.look.x * time.delta_secs() * 2.4;
            p.pitch = (p.pitch - pad.look.y * time.delta_secs() * 1.2).clamp(0.05, 1.2);
        }
        if keys.just_pressed(KeyCode::KeyR) {
            p.angle = 0.;
            p.pitch = firered_native_prototype::riding::CAMERA_PITCH;
        }
    }
    // text.c: A while a line prints only speeds the printing up; the page turns on a press once the line is all on the box.
    if (keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter)) && !printer.printing() {
        s.controls.interact = true;
    }
    let held = |a, b| i32::from(keys.pressed(a) || keys.pressed(b));
    let x = held(KeyCode::ArrowRight, KeyCode::KeyD) - held(KeyCode::ArrowLeft, KeyCode::KeyA);
    let z = held(KeyCode::ArrowDown, KeyCode::KeyS) - held(KeyCode::ArrowUp, KeyCode::KeyW);
    s.free_vector = firered_native_prototype::free::camera_vector(
        x,
        z,
        if p.third_person { p.angle } else { 0. },
    );
    s.controls.direction = firered_native_prototype::camera_direction(
        x,
        z,
        if p.third_person { p.angle } else { 0. },
        p.diagonal && diagonal_steps_apply(p.third_person, free_walk_active(p.free_move, p.third_person)),
    );
    s.game.allow_diagonal = p.diagonal && diagonal_steps_apply(p.third_person, free_walk_active(p.free_move, p.third_person));
    s.controls.run = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
}
/// What one game tick looked like from outside, for the quest log's recording hook (quest_log_hook.rs).
fn quest_observed(s: &Simulation) -> firered_native_prototype::quest_log_hook::Observed {
    use firered_native_prototype::quest_log_hook::{dir_of, Observed};
    let g = &s.game;
    Observed {
        map: g.map.clone(),
        x: g.position.0,
        y: g.position.1,
        facing: dir_of(g.facing.0, g.facing.1),
        moving: g.motion.is_some(),
        held: s.controls.direction.and_then(|d| dir_of(d.0, d.1)),
        run: s.controls.run,
        bike: g.mount.is_some(),
        pressed_a: s.controls.interact,
        locked: g.script_locked,
    }
}
/// Runs the game ticks the clock holds (`advance`). On the tick a step ended, `step_events` runs at once, before the next tick moves anyone
/// (FireRed runs the step's events on the tick it ends: field_control_avatar.c 137-142: the coord trigger, the encounter roll, the step
/// counters, on the cell he stands on). It returns true when it started something that takes the frame (a script, a dialogue, a battle, or
/// an error): the frame's ticks stop there, and the ticks still due wait for the next frame. A frame that ran on into the tick that begins
/// the next step (a held key does, on the very next tick) therefore passes no cell without its events, and nothing else stops a frame: the
/// ticks due in a frame all run, whatever the game's speed.
fn run_ticks<S: std::ops::DerefMut<Target = Simulation>>(s: &mut S, mut step_events: impl FnMut(&mut S) -> bool, mut each_tick: impl FnMut(&Simulation)) {
    while s.accumulator >= 1. / TICK_HZ {
        s.accumulator -= 1. / TICK_HZ;
        s.ticks += 1;
        let before = s.game.map.clone();
        let ended = s.game.step_ended_at;
        let controls = s.controls;
        let vector = s.free_vector;
        let active = s.free_active;
        s.free_prev = Some([s.free.position[0], s.free.position[1], s.free.height]);
        let Simulation {
            game, world, free, ..
        } = &mut **s;
        if active {
            free.tick(game, world, vector, controls.run, controls.interact);
        } else {
            game.tick(world, controls);
        }
        each_tick(&**s);
        s.controls.interact = false;
        if s.game.map != before {
            s.dirty = true;
            s.free_prev = None; // a warp is drawn as a cut, not a slide
            // A door or stair (not a walk across a map's edge) ends in the one move function (BL-2935).
            let seam = s.world.map(&before).connections.iter().any(|c| c.map == s.game.map);
            if !seam {
                let (map, cell, facing) = (s.game.map.clone(), s.game.position, s.game.facing);
                s.place(&map, cell, Some(facing));
                s.went_through = true;
                // A way through ends this frame's steps: the keys held at the door move nobody on the new map before its
                // entry scripts have been looked at (the fade is only a picture over the game), so a scene's walk starts
                // on the cell the player came in on (BL-3197).
                s.accumulator = 0.;
                break;
            }
        }
        // The move invariant (BL-2935), checked in every test run's build: free movement never leaves the
        // player's tile behind (the whiteout fault left it on the old map, where every step was blocked).
        if s.free_active {
            let (f, g) = (s.free.position, s.game.position);
            debug_assert!(
                // The tile follows the position a step behind at a tile's edge (1.51 seen on Route 1), so
                // two tiles: the fault this catches left free movement many tiles away or on another map.
                (f[0] - g.0 as f32).abs() <= 2.0 && (f[1] - g.1 as f32).abs() <= 2.0,
                "BL-2935 move invariant: free movement at {f:?}, the player's tile {g:?} on {}",
                s.game.map
            );
        }
        // A step ended on this tick: its events run now, on the cell he stands on, before the next tick. Where they started something, this
        // frame's ticks stop (the rest wait for the next frame).
        if s.game.step_ended_at != ended && step_events(s) {
            break;
        }
    }
}

fn advance(
    mut s: ResMut<Simulation>,
    p: Res<Preferences>,
    time: Res<Time>,
    replay: Res<smoke::Replay>,
    mut battle: ResMut<battle_screen::Screen>,
    scenery: Res<models::Scenery>,
    up: Res<screens_up::ScreensUp>,
    (mut field, mut session, roamers, mut sound, field_replay): (
        ResMut<field_screen::Field>,
        ResMut<persistence::Session>,
        Res<roaming::Roamers>,
        ResMut<sound_device::SoundPlayer>,
        Res<field_screen::Replay>,
    ),
) {
    s.ticks = 0;
    if up.0 || battle.active {
        return;
    }
    let free_mode = free_walk_active(p.free_move, p.third_person);
    if free_mode != s.free_active && !s.game.busy() {
        s.free = firered_native_prototype::free::Controller::new(&s.game);
        s.free_active = free_mode;
        s.free_prev = None;
    }
    s.accumulator += if replay.enabled {
        1. / TICK_HZ
    } else {
        time.delta_secs_f64().min(0.25) * f64::from(p.game_speed)
    };
    // The step's events run in the loop, on the tick a step ended: one owner for a step the loop ran. `started` (a script started earlier
    // in this frame) is the loop's own flag: the stop rule ends the frame's ticks on the call that started something, so it is false here
    // by construction. What still reaches `field_screen::update`'s own call, which keeps its `last_step_cell` guard (a cell is handled
    // once, by whichever sees it first): a step the loop did not run (free movement, where the player moves by `free.tick` and no step
    // ends: the cell changes), a placement (a warp, a door, a load: the cell is new on the frame `update` sees it), and a frame whose
    // ticks stopped on a started script (its events end with the script).
    let mut started = false;
    // The quest log (slice 5b): what each tick looked like from outside, fed to the recording hook once the frame's ticks have run.
    let mut seen: Vec<firered_native_prototype::quest_log_hook::Observed> = Vec::new();
    // The quest log's recap (6d): while it is on, its recorded keys drive the player and none of the field's own events run (no trainer sees him, nothing is met).
    let recap_on = session.recap.active();
    if recap_on {
        let mut recap = std::mem::take(&mut session.recap);
        recap.drive(&mut s, &mut session);
        session.recap = recap;
    }
    run_ticks(&mut s, |s| {
        if recap_on {
            return false;
        }
        started = field_screen::tick_step_events(&mut field, s, &mut session, &p, &field_replay, &mut battle, &roamers, &mut sound, started);
        started
    }, |s| seen.push(quest_observed(s)));
    {
        let persistence::Session { quest, state, .. } = &mut *session;
        for o in seen.iter().filter(|_| !recap_on) {
            quest.observe(&mut state.quest_log, o);
        }
    }
    for o in &seen {
        quest_tell::map_moved(&mut session, |m| firered_native_prototype::quest_log_mapsec::id_of(&s.world.map(m).region_section).unwrap_or(0xFF), o);
    }
    // The game advances in 59.7 Hz ticks, but the screen refreshes at 60-240 Hz. Drawing the last
    // tick's position showed the player standing still for 1-3 frames and then jumping, against a
    // camera that eases every frame: seen as doubled edges (BL-2867). Draw between the last two
    // ticks instead, by how far the clock is into the next one. Scripted replays keep exact ticks.
    let between = (!replay.enabled && s.blend).then(|| (s.accumulator * TICK_HZ).clamp(0., 1.) as f32);
    if s.free_active {
        let now = [s.free.position[0], s.free.position[1], s.free.height];
        let [x, z, height] = match (between, s.free_prev) {
            // A jump of more than a few steps in one tick is a reset, not movement: no slide.
            (Some(a), Some(prev)) if (now[0] - prev[0]).hypot(now[1] - prev[1]) < 1.0 => {
                [0, 1, 2].map(|i| prev[i] + (now[i] - prev[i]) * a)
            }
            _ => now,
        };
        s.displayed = Vec3::new(x, drawn_y(Some(&*scenery), p.letsgo_scenery, s.world.map(&s.game.map), x, z, height, step_of(&s.game, None)), z);
        s.moving = s.free.moving;
        return;
    }
    s.moving = s.game.busy();
    s.displayed = cell_position(s.game.position);
    s.displayed.y = drawn_y(Some(&*scenery), p.letsgo_scenery, s.world.map(&s.game.map), s.displayed.x, s.displayed.z, 0., None);
    if let Some(m) = &s.game.motion {
        if m.target_map == s.game.map {
            let t = match between {
                Some(a) => ((m.ticks as f32 + a) / m.duration as f32).min(1.),
                None => m.progress(),
            };
            let mut displayed = if p.smooth && smooth_movement_applies(s.free_active) {
                cell_position(m.from).lerp(cell_position(m.to), t)
            } else {
                cell_position(m.to)
            };
            displayed.y = drawn_y(Some(&*scenery), p.letsgo_scenery, s.world.map(&s.game.map), displayed.x, displayed.z, firered_native_prototype::jump_rise(m.jump, t), step_of(&s.game, Some(t)));
            s.displayed = displayed;
        }
    }
}
/// Current value of the setting a settings-menu key toggles.
fn setting_on(p: &Preferences, key: KeyCode) -> bool {
    match key {
        KeyCode::Digit1 => p.orbit,
        KeyCode::Digit2 => p.smooth,
        KeyCode::Digit3 => p.third_person,
        KeyCode::Digit4 => p.diagonal,
        KeyCode::Digit5 => p.free_move,
        KeyCode::Digit6 => p.source_art,
        KeyCode::Digit7 => p.music,
        KeyCode::Digit9 => p.native_state,
        KeyCode::Digit0 => p.field_scripts,
        KeyCode::KeyJ => p.roaming,
        KeyCode::KeyO => p.battle_set,
        KeyCode::KeyV => p.red_model,
        KeyCode::KeyA => p.character_animation,
        KeyCode::KeyT => p.trainer_models,
        KeyCode::KeyP => p.pokemon_models,
        KeyCode::KeyL => p.letsgo_scenery,
        KeyCode::KeyK => p.effects,
        KeyCode::KeyY => p.quick_start,
        KeyCode::KeyG => p.battle_3d,
        KeyCode::KeyH => p.letsgo_shading,
        KeyCode::KeyF => p.fullscreen,
        KeyCode::F20 => p.gpu_preprocessing,
        KeyCode::F34 => p.dense_particles,
        _ => false,
    }
}
/// The item PC's quantity box says "<question><amount>" (`field_screen` builds the page with `item_pc::amount_text`): the pages with the page `index`
/// cut to the question, the question and the amount. `amount` None (the quantity is not asked): the page whole and no amount. A page that does not
/// end with the amount the game says it has is a fault in the game's own page and stops here.
fn item_pc_keyed(pages: &[String], index: usize, page: &str, amount: Option<&str>) -> (Vec<String>, String, String) {
    let Some(amount) = amount else { return (pages.to_vec(), page.to_string(), String::new()) };
    let question = page.strip_suffix(amount).unwrap_or_else(|| panic!("the item PC's quantity page {page:?} does not end with its amount {amount:?}"));
    let mut keyed = pages.to_vec();
    keyed[index] = question.to_string();
    (keyed, question.to_string(), amount.to_string())
}
/// What the field's box shows: the page as far as the printer has printed it, and the game's own lines (the speed hint, a notice, an
/// error: `body[said..]`) whole after it. They were shown with the whole page at once while the printer kept running, so A only sped up
/// what was already on screen.
fn with_printed_page(printed: String, body: &str, said: usize, box_of_a_line: bool) -> String {
    if box_of_a_line {
        return printed;
    }
    let mut shown = printed;
    if let Some(rest) = body.get(said..).filter(|r| !r.is_empty()) {
        add_line(&mut shown, rest.trim_start_matches('\n'));
    }
    shown
}
/// One more line for the text box (no empty first line when the box holds only this one).
fn add_line(body: &mut String, line: &str) {
    if !body.is_empty() {
        body.push('\n');
    }
    body.push_str(line);
}
/// Where the field's text panel stands, as (left, left margin, width): FireRed's dialogue box (cut to its type,
/// centred) for a line of FireRed's, the wide panel for the game's own longer lines.
fn text_panel_place(box_of_a_line: bool) -> (Val, Val, Val) {
    if box_of_a_line {
        (Val::Percent(50.), Val::Px(-ui_tokens::TEXT_BOX_W / 2.), Val::Px(ui_tokens::TEXT_BOX_W))
    } else {
        (Val::Percent(4.), Val::Px(0.), Val::Percent(92.))
    }
}

fn hud(
    mut s: ResMut<Simulation>,
    p: Res<Preferences>,
    session: Res<persistence::Session>,
    mut hud_text: Single<(&mut Text, &mut TextFont), With<Hud>>,
    fonts: Option<Res<ui_tokens::Fonts>>,
    pad: Res<gamepad::Pad>,
    (field, mut shown, team, menu): (Res<field_screen::Field>, ResMut<TextBoxShown>, Res<team_screen::Team>, Res<start_menu::StartMenu>),
    mut spans: Query<(&HudLine, &mut TextSpan, &mut TextColor)>,
    (mut chip, mut speaker, mut panel): (
        Query<&mut Node, (With<SpeakerChip>, Without<TextPanel>)>,
        Query<&mut Text, (With<SpeakerText>, Without<Hud>)>,
        Query<&mut Node, (With<TextPanel>, Without<SpeakerChip>)>,
    ),
    (time, keys, replay, mut printer): (Res<Time>, Res<ButtonInput<KeyCode>>, Res<smoke::Replay>, ResMut<field_hud::BoxPrinter>),
    view: Option<Res<exhibit::View>>,
) {
    // The text box shows only while there is something to read (D-102); the field's place, keys and hint
    // are field_hud's. The start menu and the POKéMON screen cover it (BL-2977, BL-2978).
    // Every text shown in FireRed's dialogue box goes through the one paging, whatever made it (Y-17): two lines at a time.
    if let Some((_, pages, _)) = &s.game.dialogue {
        let scrolled = firered_native_prototype::intro::scroll_all(pages);
        if scrolled != *pages {
            if let Some((_, pages, _)) = s.game.dialogue.as_mut() {
                *pages = scrolled;
            }
        }
    }
    // (while the Center's machine is watched no box is over it, as in Let's Go)
    let show = text_box_needed(&p, &s, &session, &field) && !menu.open && !team.open && !p.menu && !p.title && view.is_none_or(|v| v.framed.is_none());
    if shown.0 != show {
        shown.0 = show;
    }
    // While a controller is the last input used, prompts name its buttons.
    let pad_ui = pad.shows_pad();
    let mut body = if p.menu {
        // OPTION draws its own screen (option_screen); the text box is hidden.
        String::new()
    } else if slice_start::needs_starter(&p, &session) && s.game.dialogue.is_none() {
        format!(
            "{}\n{}\nThen explore Pallet Town and Route 1: tall grass has wild Pokemon. {}: OPTION",
            s.world.map(&s.game.map).name,
            if pad_ui {
                gamepad::starter_choices(&pad)
            } else {
                "Choose your partner:   1  Bulbasaur     2  Charmander     3  Squirtle".into()
            },
            if pad_ui { pad.name(bevy::input::gamepad::GamepadButton::Start) } else { "Tab" }
        )
    } else if let Some((_, lines, i)) = &s.game.dialogue {
        // The answers and Continue are in the prompt bar under the box (field_hud::reading).
        field_hud::reading(&lines[*i], pad_ui, &pad, field.choice()).0
    } else {
        String::new()
    };
    // The page's speaker (field_hud::speaker_split): "NAME: ..." gives the chip and loses the prefix; BLUE and RED show the save's names.
    let split = s.game.dialogue.as_ref().filter(|_| !p.menu).map(|(name, lines, i)| field_hud::speaker_split(name, &lines[*i], session.state.player_name(), session.state.rival_name()));
    if let Some((_, rest)) = &split {
        body = field_hud::reading(rest, pad_ui, &pad, field.choice()).0;
    }
    // A braille sign's page is drawn from FireRed's own braille font by braille_window, not as text.
    if s.game.dialogue.as_ref().and_then(|(_, pages, i)| pages.get(*i)).is_some_and(|page| firered_native_prototype::braille::cells_of(page).is_some()) {
        body.clear();
    }
    let said = body.len();
    if p.speed_hint.left > 0. && !p.menu {
        let l3 = if pad_ui { pad.name(bevy::input::gamepad::GamepadButton::LeftThumb) } else { "L3" };
        add_line(&mut body, &format!("Game speed {}x. Hold {l3}, or press Z, to change it.", p.game_speed));
    }
    if let Some((line, _)) = &session.notice {
        add_line(&mut body, line);
    }
    if !session.error.is_empty() {
        add_line(&mut body, &session.error);
    }
    // The panel is FireRed's dialogue box, cut to its type and centred, while one of FireRed's lines is said and
    // nothing else is in it. The game's own lines (the first Pokemon's choice, the speed hint, a notice, an error)
    // are longer than any line FireRed's box shows: they keep the wide panel (BL-3214).
    let box_of_a_line = s.game.dialogue.is_some() && !p.menu && body.len() == said;
    let (left, margin, width) = text_panel_place(box_of_a_line);
    for mut node in &mut panel {
        if node.left != left || node.margin.left != margin || node.width != width {
            node.left = left;
            node.margin.left = margin;
            node.width = width;
        }
    }
    // FireRed's lines are set in the dialogue type (Y-17); the hints and notices keep the small one.
    let (text, font) = &mut *hud_text;
    if let (Some(fonts), true) = (&fonts, s.game.dialogue.is_some() && !p.menu) {
        let want = fonts.font(ui_tokens::DIALOGUE).with_line_height(bevy::text::LineHeight::RelativeToFont(ui_tokens::DIALOGUE_LINE));
        if font.font_size != want.font_size || font.font != want.font {
            **font = want;
        }
    } else if font.font_size != 19. || font.font != Handle::default() {
        **font = TextFont { font_size: 19., ..default() };
    }
    // TEXT SPEED: FireRed's printer (talk.rs Typed) prints the dialogue's page a letter at a time, game frame by game frame on the
    // field's own clock (`advance`: the game speed, or a replay's one frame an update). One script text is one message with one printer
    // across its pages; a new text (other pages, or the box shown again) is a new printer. A hint or notice in the box widens it and
    // shows it whole while the page's printer goes on.
    let speed = session.state.rules().text_speed();
    firered_native_prototype::talk::set_speed(speed);
    let body = match s.game.dialogue.as_ref().filter(|_| !p.menu) {
        Some((_, pages, i)) => {
            // text.c JOY_HELD / JOY_NEW (A_BUTTON | B_BUTTON): B speeds the printer up as A does (a pad's B is Space in the dialogue: gamepad.rs).
            let held = keys.pressed(KeyCode::Space) || keys.pressed(KeyCode::Enter) || keys.pressed(KeyCode::Backspace);
            let new_press = keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Backspace);
            let dt = if replay.enabled { (1. / TICK_HZ) as f32 } else { time.delta_secs().min(0.25) * f32::from(p.game_speed) };
            // The item PC (item_pc.c): the quantity question and the lists' lines (the storages' descriptions, "X is selected.", the WITHDRAW and
            // DEPOSIT headers) are printed at once (speed 0), and the amount is in a window of its own, so an arrow that changes it is not a new
            // message either: the printer is given the question alone and the amount is drawn after it. The top menu's own line is typed at TEXT SPEED.
            let (keyed, question, amount) = item_pc_keyed(pages, *i, &body[..said], field.item_pc_amount().as_deref());
            let mut printed = printer.print_message(field.messages, &keyed, *i, &question, dt, if field.item_pc_at_once() { firered_native_prototype::talk::INSTANT_SETTING } else { speed }, new_press, held);
            printed.push_str(&amount);
            with_printed_page(printed, &body, said, box_of_a_line)
        }
        None => {
            printer.clear();
            body
        }
    };
    if text.0 != body {
        text.0 = body;
    }
    // The speaker's chip, while someone speaks.
    let name = split.as_ref().map_or("", |(chip, _)| chip.as_str());
    for mut t in &mut speaker {
        if t.0 != name {
            t.0 = name.to_string();
        }
    }
    let display = if name.is_empty() { Display::None } else { Display::Flex };
    for mut n in &mut chip {
        if n.display != display {
            n.display = display;
        }
    }
    // The Team screen's slots and PC line follow, each in its own colour.
    let lines: Vec<(String, bool)> = Vec::new();
    for (line, mut span, mut color) in &mut spans {
        let (want, grey) = lines.get(line.0).map_or((String::new(), false), |(t, g)| (font_safe(&format!("\n{t}")), *g));
        if span.0 != want {
            span.0 = want;
        }
        let c = if grey { HUD_GREY } else { HUD_TEXT };
        if color.0 != c {
            color.0 = c;
        }
    }
}
/// The button's cue in the text panel's corner while a line waits for it (BL-3226): a battle line the director holds for the
/// button, or a field line of a person (no list under it; the prompt bar says Continue). One part draws it
/// (`ui_parts::wait_cue`, as for every box where a line waits); it is drawn again only when what it shows changes.
fn panel_cue(
    mut c: Commands,
    panel: Single<Entity, With<TextPanel>>,
    (s, p, pad, field, battle, director, shown): (
        Res<Simulation>,
        Res<Preferences>,
        Res<gamepad::Pad>,
        Res<field_screen::Field>,
        Res<battle_screen::Screen>,
        Res<battle_director::Director>,
        Res<TextBoxShown>,
    ),
    (fonts, icons): (Option<Res<ui_tokens::Fonts>>, Option<Res<ui_icons::Icons>>),
    log_box: Query<Entity, With<battle_screen::LogBox>>,
    cues: Query<(Entity, &ChildOf), With<ui_parts::WaitCue>>,
    mut drawn: Local<Option<(String, Entity)>>,
) {
    // The battle's own text box while a battle shows (the field's panel is hidden then), else the field's panel.
    let target = if battle.active { log_box.single().ok() } else { Some(*panel) };
    let pad_ui = pad.shows_pad();
    let want = if battle.active {
        (battle.integrated && director.waiting_for_button()).then(|| field_hud::confirm_key(pad_ui, &pad))
    } else if shown.0 && !p.menu && !p.title {
        s.game.dialogue.as_ref().filter(|_| field.choice().is_none() && field.waits_for_button()).map(|_| field_hud::confirm_key(pad_ui, &pad))
    } else {
        None
    };
    let want = want.zip(target);
    if *drawn == want {
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    for (cue, parent) in &cues {
        if parent.parent() == *panel || log_box.get(parent.parent()).is_ok() {
            c.entity(cue).despawn();
        }
    }
    if let Some((label, to)) = &want {
        let kit = ui_parts::Kit { fonts: &fonts, icons: &icons, mock: false };
        c.entity(*to).with_children(|b| ui_parts::wait_cue(b, &kit, label));
    }
    *drawn = want;
}
/// Shows the speed badge in the top-right corner while the field runs faster than 1x (D-24).
fn speed_badge(
    p: Res<Preferences>,
    battle: Res<battle_screen::Screen>,
    mut badge: Single<&mut Visibility, With<SpeedBadge>>,
    mut text: Single<&mut Text, With<SpeedBadgeText>>,
) {
    let want = if p.game_speed > 1 && !battle.active { Visibility::Inherited } else { Visibility::Hidden };
    if **badge != want {
        **badge = want;
    }
    let label = format!("{}x", p.game_speed);
    if text.0 != label {
        text.0 = label;
    }
}
/// The bundled UI font has no accented glyphs; show "Pokemon" instead of a missing box.
fn font_safe_spans(mut q: Query<&mut TextSpan, Changed<TextSpan>>) {
    for mut t in &mut q {
        if t.0.contains(['\u{2640}', '\u{2642}']) {
            let fixed = font_safe(&t.0);
            if fixed != t.0 {
                t.0 = fixed;
            }
        }
    }
}
fn font_safe_text(mut q: Query<&mut Text, Changed<Text>>) {
    for mut t in &mut q {
        if t.0.contains(['\u{2640}', '\u{2642}']) {
            let fixed = font_safe(&t.0);
            if fixed != t.0 {
                t.0 = fixed;
            }
        }
    }
}
#[cfg(test)]
mod test_run_tests {
    use super::{TEST_FLAGS, test_run};

    /// The game once stopped at its first frame: a system of the frame's chain was also ordered after one that the chain puts behind
    /// it. No suite built the schedule, so nothing saw it. This builds the whole Update schedule the game adds, with no window.
    #[test]
    fn every_system_of_the_update_schedule_can_be_put_in_order() {
        let mut app = bevy::app::App::new();
        app.add_plugins(super::update_systems);
        app.world_mut().schedule_scope(bevy::app::Update, |world, schedule| {
            if let Err(e) = schedule.initialize(world) {
                panic!("the Update schedule cannot be built: {e:?}");
            }
        });
    }

    #[test]
    fn every_test_flag_makes_a_silent_test_run_and_play_does_not() {
        let run = |a: &[&str]| test_run(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        for flag in TEST_FLAGS {
            assert!(run(&["game.exe", flag]), "{flag} is not a test run");
        }
        assert!(run(&["game.exe", "--battle-smoke"]) && run(&["game.exe", "--battle-turns"]));
        assert!(run(&["game.exe", "--check"]), "the install check shows no message box");
        assert!(!run(&["game.exe"]));
        assert!(!run(&["game.exe", "--fullscreen"]) && !run(&["game.exe", "--windowed"]));
    }
}

#[cfg(test)]
mod gpu_preprocessing_tests {
    use super::{Preferences, display, gpu_preprocessing_for_run, gpu_preprocessing_on, option_screen, setting_on};
    use bevy::prelude::KeyCode;

    /// The Workhorse's review: with the setting at 1, the hidden `--no-gpu-preprocessing` wins for the run, and
    /// the setting is never written back from it (the game never changes it by itself, D-255).
    #[test]
    fn the_hidden_switch_wins_for_one_run_and_is_never_saved() {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-gpu-hidden-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.ini");
        std::fs::write(&path, "[Prototype]\ngpu_preprocessing=1\n").unwrap();
        let p = Preferences::load(path.clone());
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(!gpu_preprocessing_for_run(&p, &args(&["game.exe", "--launcher-smoke", "--no-gpu-preprocessing"])));
        assert!(gpu_preprocessing_for_run(&p, &args(&["game.exe", "--launcher-smoke"])));
        assert!(p.gpu_preprocessing, "the switch left the setting as it was");
        assert!(Preferences::load(path.clone()).gpu_preprocessing);
        p.save();
        assert!(std::fs::read_to_string(&path).unwrap().contains("gpu_preprocessing=1\n"), "and saving keeps 1");
        // A test run follows its own copy's config.ini: off there is off.
        std::fs::write(&path, "[Prototype]\ngpu_preprocessing=0\n").unwrap();
        assert!(!gpu_preprocessing_for_run(&Preferences::load(path.clone()), &args(&["game.exe", "--launcher-smoke"])));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BL-3098: the start decision, all four cases: on only when the setting is on and the hidden switch is
    /// not given.
    #[test]
    fn the_start_uses_the_setting_unless_the_hidden_switch_is_given() {
        assert!(gpu_preprocessing_on(true, false));
        assert!(!gpu_preprocessing_on(true, true));
        assert!(!gpu_preprocessing_on(false, false));
        assert!(!gpu_preprocessing_on(false, true));
    }

    /// D-1271: a config.ini with no `fullscreen` line starts the game in fullscreen (a fresh copy); a saved 0 is the player's own
    /// window and stays; the OPTION row FULLSCREEN shows what the game is in and stays in step with the F11 / Alt+Enter / hold-View
    /// toggle both ways, which is the one that saves `fullscreen=`.
    #[test]
    fn a_fresh_copy_starts_fullscreen_and_the_option_row_follows_the_toggle() {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-fullscreen-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.ini");
        // No file at all, then a file with other lines only.
        let mut p = Preferences::load(path.clone());
        assert!(p.fullscreen && p.saved_fullscreen, "no config.ini: fullscreen");
        assert_eq!(display::startup_mode(p.fullscreen), bevy::window::WindowMode::BorderlessFullscreen(bevy::window::MonitorSelection::Primary));
        std::fs::write(&path, "[Prototype]\nmusic=1\n").unwrap();
        assert!(Preferences::load(path.clone()).fullscreen, "no fullscreen line: fullscreen");
        // The player's own choices.
        std::fs::write(&path, "[Prototype]\nfullscreen=0\n").unwrap();
        let mut p0 = Preferences::load(path.clone());
        assert!(!p0.fullscreen && !p0.saved_fullscreen, "a saved 0 stays a window");
        assert_eq!(display::startup_mode(p0.fullscreen), bevy::window::WindowMode::Windowed);
        std::fs::write(&path, "[Prototype]\nfullscreen=1\n").unwrap();
        assert!(Preferences::load(path.clone()).fullscreen);
        // OPTION has the row, in DISPLAY, and its value is the game's own state.
        let row = option_screen::all().find(|r| r.label == "FULLSCREEN").expect("the FULLSCREEN row");
        assert_eq!(row.key, KeyCode::KeyF);
        assert!(option_screen::GROUPS.iter().any(|(g, rows)| *g == "DISPLAY" && rows.iter().any(|r| r.label == "FULLSCREEN")));
        // The row and the key toggle are one: the toggle (display::hotkeys, hold View's F12, the row) changes the row and the file.
        std::fs::write(&path, "[Prototype]\nfullscreen=0\n").unwrap();
        p0 = Preferences::load(path.clone());
        assert!(!setting_on(&p0, KeyCode::KeyF));
        p0.toggle_fullscreen();
        assert!(setting_on(&p0, KeyCode::KeyF));
        assert!(std::fs::read_to_string(&path).unwrap().contains("fullscreen=1\n"));
        p0.toggle_fullscreen();
        assert!(!setting_on(&p0, KeyCode::KeyF));
        assert!(std::fs::read_to_string(&path).unwrap().contains("fullscreen=0\n"));
        p.save();
        assert!(std::fs::read_to_string(&path).unwrap().contains("fullscreen=1\n"), "a fresh copy's first save keeps fullscreen");
    }

    /// BL-3098: `gpu_preprocessing=` round-trips through config.ini; a missing line is on; OPTION's row reads it.
    #[test]
    fn the_setting_round_trips_and_a_missing_line_is_on() {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-gpu-pre-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.ini");
        std::fs::write(&path, "[Prototype]\nfullscreen=0\n").unwrap();
        let mut p = Preferences::load(path.clone());
        assert!(p.gpu_preprocessing && p.gpu_preprocessing_at_start, "a missing line is on");
        assert!(setting_on(&p, KeyCode::F20));
        p.gpu_preprocessing = false;
        p.save();
        assert!(std::fs::read_to_string(&path).unwrap().contains("gpu_preprocessing=0\n"));
        let p = Preferences::load(path.clone());
        assert!(!p.gpu_preprocessing && !p.gpu_preprocessing_at_start && !setting_on(&p, KeyCode::F20));
        let mut p = p;
        p.gpu_preprocessing = true;
        p.save();
        assert!(Preferences::load(path.clone()).gpu_preprocessing);
        assert!(std::fs::read_to_string(&path).unwrap().contains("gpu_preprocessing=1\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod font_safe_tests {
    /// The string literals on one line of Rust, comments and char literals left out.
    fn literals(line: &str) -> Vec<String> {
        let chars: Vec<char> = line.chars().collect();
        let (mut out, mut cur, mut in_str, mut esc, mut i) = (Vec::new(), String::new(), false, false, 0);
        while i < chars.len() {
            let c = chars[i];
            if in_str {
                if esc {
                    esc = false;
                    cur.push(c);
                } else if c == '\\' {
                    esc = true;
                } else if c == '"' {
                    in_str = false;
                    out.push(std::mem::take(&mut cur));
                } else {
                    cur.push(c);
                }
            } else if c == '/' && chars.get(i + 1) == Some(&'/') {
                break;
            } else if c == '\'' && chars.get(i + 1) == Some(&'\\') {
                i += 3;
            } else if c == '\'' && chars.get(i + 2) == Some(&'\'') {
                i += 2;
            } else if c == '"' {
                in_str = true;
            }
            i += 1;
        }
        out
    }

    /// Whatever font_safe leaves of a text the game can show must have a glyph in the UI font, Poppins
    /// (BL-2961 U-3; before it, D-43's ASCII-only font). Checks the strings in the game's code, every string in every data file (map
    /// names, people's lines, kinds, moves, items) and every original field text decoded as the field
    /// shows it. (It would have caught the yen sign's box.) Not covered: names the player types, which
    /// the game has no way to enter yet.
    #[test]
    fn every_character_the_game_shows_has_a_glyph() {
        let mut bad: std::collections::BTreeMap<char, String> = Default::default();
        let bold = ttf_parser::Face::parse(super::ui_tokens::POPPINS_BOLD, 0).unwrap();
        let medium = ttf_parser::Face::parse(super::ui_tokens::POPPINS_MEDIUM, 0).unwrap();
        // The sign is a glyph of the signs fonts (money_sign.rs), in both weights.
        let signs_bold = ttf_parser::Face::parse(super::money_sign::SIGNS_BOLD, 0).unwrap();
        let signs_medium = ttf_parser::Face::parse(super::money_sign::SIGNS_MEDIUM, 0).unwrap();
        for sign in [firered_native_prototype::POKE_DOLLAR, firered_native_prototype::MALE_SIGN, firered_native_prototype::FEMALE_SIGN] {
            assert!(signs_bold.glyph_index(sign).is_some() && signs_medium.glyph_index(sign).is_some(), "{sign:?}");
        }
        let mut check = |text: &str, from: &str| {
            let lacks = |c: &char| ![firered_native_prototype::POKE_DOLLAR, firered_native_prototype::MALE_SIGN, firered_native_prototype::FEMALE_SIGN].contains(c) && !c.is_control() && (bold.glyph_index(*c).is_none() || medium.glyph_index(*c).is_none());
            for c in super::font_safe(text).chars().filter(lacks) {
                bad.entry(c).or_insert_with(|| format!("{from}: {text}"));
            }
        };
        // The game's sources are in the program (src) and in the base package (app-base/src).
        for entry in ["src", "app-base/src"].iter().flat_map(|d| std::fs::read_dir(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join(d)).unwrap()) {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "rs") {
                for line in std::fs::read_to_string(&path).unwrap().lines() {
                    for s in literals(line) {
                        check(&s, &path.display().to_string());
                    }
                }
            }
        }
        // The decompilation keeps unused Japanese debug messages; the English game never shows them.
        let japanese = |c: char| matches!(c, '\u{3000}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}');
        // Every string in every data file the game reads: map names in the text box, people's and signs'
        // lines, kinds, moves, items. Anything read from them could be shown.
        let mut files = 0;
        for entry in std::fs::read_dir(firered_native_prototype::game_data("")).unwrap() {
            let path = entry.unwrap().path();
            if !path.extension().is_some_and(|e| e == "json") {
                continue;
            }
            files += 1;
            let from = path.display().to_string();
            let mut stack: Vec<serde_json::Value> =
                vec![serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()];
            while let Some(v) = stack.pop() {
                match v {
                    serde_json::Value::String(s) if !s.chars().any(japanese) => check(&s, &from),
                    serde_json::Value::Array(a) => stack.extend(a),
                    serde_json::Value::Object(o) => {
                        for (k, x) in o {
                            if !k.chars().any(japanese) {
                                check(&k, &from);
                            }
                            stack.push(x);
                        }
                    }
                    _ => {}
                }
            }
        }
        assert!(files >= 10, "only {files} data files found");
        // Map names, as the text box shows them.
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for m in &world.maps {
            check(&m.name, &format!("world.json {} name", m.id));
        }
        // Original field texts, decoded as the field shows them.
        let field = firered_native_prototype::field::Data::source();
        let mut shown = 0;
        for (address, raw) in &field.texts {
            if raw.chars().any(japanese) {
                continue;
            }
            if let Ok(pages) = super::field_screen::decode_pages(raw, &[], &["RED".to_string(), "BLUE".to_string()]) {
                shown += 1;
                for page in pages {
                    check(&page, &format!("field text {address}"));
                }
            }
        }
        assert!(shown > 1000, "only {shown} field texts decoded");
        assert!(bad.is_empty(), "characters the UI font lacks: {bad:#?}");
    }

    #[test]
    fn the_ui_font_writes_pokemon_with_its_accent() {
        // The stopgap is gone (BL-2961): é, the ellipsis and curly quotes are written as they are.
        assert_eq!(super::font_safe("Here, take some POKé BALLS."), "Here, take some POKé BALLS.");
        assert_eq!(super::font_safe("POKéMON and Pokémon…"), "POKéMON and Pokémon…");
        assert_eq!(super::font_safe("“Hi” ‘there’"), "“Hi” ‘there’");
        assert_eq!(super::font_safe("It cost 500! NIDORAN\u{2640} and NIDORAN\u{2642}"), "It cost 500! NIDORAN\u{E002} and NIDORAN\u{E001}");
    }
}
/// `--no-hud` (screenshots, store art): hide every UI panel (text box, battle panels) so only the
/// 3D scene shows. The scene itself is a full-window UI image, so that one root stays visible.
/// Only for that one run; normal play always shows the text box.
fn screenshot_without_ui(mut roots: Query<(&mut Visibility, Has<ImageNode>), (With<Node>, Without<ChildOf>, Without<feedback::FeedbackPass>)>) {
    for (mut visibility, is_scene) in &mut roots {
        let want = if is_scene { Visibility::Inherited } else { Visibility::Hidden };
        if *visibility != want {
            *visibility = want;
        }
    }
}
/// The most frames a second a test run draws (`--max-fps`), or no limit.
#[derive(Resource)]
struct MaxFps(Option<f64>);

/// Holds the frame back until its share of the second has passed.
fn max_fps(cap: Res<MaxFps>, mut last: Local<Option<std::time::Instant>>) {
    if let (Some(fps), Some(at)) = (cap.0, *last) {
        let want = std::time::Duration::from_secs_f64(1. / fps);
        // The time left is worked out once per turn: reading the clock twice let it pass the limit between
        // the two readings.
        while let Some(left) = want.checked_sub(at.elapsed()).filter(|d| !d.is_zero()) {
            // Sleep for most of it, then turn in place: a sleep alone overshoots by up to a millisecond.
            if left > std::time::Duration::from_micros(1500) {
                std::thread::sleep(left - std::time::Duration::from_micros(1000));
            } else {
                std::hint::spin_loop();
            }
        }
    }
    *last = Some(std::time::Instant::now());
}

fn capture_frame(mut c: ResMut<Capture>, mut commands: Commands, mut exit: MessageWriter<AppExit>, time: Res<Time<Real>>, shots: Res<world_shots::WorldShots>, walk: Res<walk_check::Walk>) {
    // With --shots the capture folder takes a sheet of pictures (world_shots), with --walk the walk's log, not the one picture.
    if c.path.is_none() || shots.active() || walk.active() {
        return;
    }
    c.frame += 1;
    let due = match c.after {
        Some(secs) => time.elapsed_secs() >= secs && c.frame >= 160,
        None => c.frame == 160,
    };
    if due && c.shot_frame.is_none() {
        c.shot_frame = Some(c.frame);
        let path = c.path.clone().unwrap();
        commands
            .spawn(Screenshot::primary_window())
            .observe(flat_check::on_captured(path));
    }
    // Leave enough frames for GPU readback and PNG writing.
    if c.shot_frame.is_some_and(|f| c.frame == f + 40) {
        // A flat picture is a failed capture (flat_check): the exit code says so.
        exit.write(flat_check::exit_code());
    }
}

#[cfg(test)]
mod palette_tests {
    use super::{palette as p, ui_tokens as t};
    use bevy::color::ColorToPacked;
    use bevy::prelude::Color;

    /// Setup draws with palette.rs; the game with ui_tokens.rs. They must be the same look (SL-9).
    #[test]
    fn setup_s_palette_is_the_game_s_look() {
        let same = |a: [u8; 4], b: Color| {
            let c = b.to_srgba().to_u8_array();
            assert_eq!(a, c, "palette {a:?} vs token {c:?}");
        };
        same(p::INK, t::INK);
        same(p::INK_SOFT, t::INK_SOFT);
        same(p::PAPER, t::PAPER);
        same(p::PAPER_2, t::PAPER_2);
        same(p::SCREEN_TOP, t::SCREEN_TOP);
        same(p::SCREEN_BOTTOM, t::SCREEN_BOTTOM);
        same(p::FLAME, t::FLAME);
        same(p::FLAME_2, t::FLAME_2);
        same(p::FLAME_DARK, t::FLAME_DARK);
        same(p::SLATE, t::SLATE);
        same(p::LEAF, t::LEAF);
        same(p::REFUSE, t::HP_LOW);
        same(p::TRACK, t::TRACK);
        same(p::BAR, t::BAR);
        same(p::SHADOW_WARM, t::SHADOW_WARM);
        assert_eq!(p::PANEL_RADIUS, t::PANEL_RADIUS);
    }
}

#[cfg(test)]
mod play_tests {
    use super::{Preferences, play_the_story, stand_behind_the_launcher};

    /// Hole 1 of the FREE PLAY removal: the game behind the launcher is never written (no AUTOSAVE on QUIT from the title, no
    /// SAVE), and the quick start is off, so 1 / 2 / 3 on the title give it nothing.
    #[test]
    fn the_game_behind_the_launcher_is_never_written() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-behind-launcher-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::create_dir_all(&dir);
        let save = dir.join("native-state.json");
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let mut session = crate::persistence::Session::open(save.clone(), true, &mut game, &world);
        let mut p = Preferences::load(std::env::temp_dir().join("fr3d-no-config-for-launcher.ini"));
        p.quick_start = true;
        stand_behind_the_launcher(&mut session, &mut p);
        assert!(!p.quick_start, "no starter prompt behind the title");
        assert!(session.save_recovery(&game).is_ok());
        assert!(session.save_now(&game).is_err(), "SAVE is refused");
        let written: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
        assert!(written.is_empty(), "nothing written: {written:?}");
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }

    /// FREE PLAY has left the game: whatever the player's switches say, a player's game has FireRed's scripts, the map's scenes and no quick start.
    #[test]
    fn a_player_s_game_always_runs_the_story() {
        let mut p = Preferences::load(std::env::temp_dir().join("fr3d-no-config-for-play.ini"));
        for (scenes, scripts, quick) in [(false, false, true), (true, false, true), (false, true, false)] {
            p.own.scenes = scenes;
            (p.field_scripts, p.actor_scenes, p.quick_start) = (scripts, scenes, quick);
            play_the_story(&mut p);
            assert_eq!((p.field_scripts, p.actor_scenes, p.quick_start), (true, true, false), "own scenes {scenes}");
        }
    }

    /// #110's read, point 1: MAP SCENES off in config.ini, a story game, back to the title and on again: the preferences file, saved on
    /// the way, is unchanged (the scripts, the scenes and the quick start as the player's file has them).
    #[test]
    fn a_story_game_never_changes_the_player_s_switches() {
        let path = firered_native_prototype::TestPath::new(format!("fr3d-play-prefs-{}.ini", firered_native_prototype::test_run_id()));
        std::fs::write(&path, "[Prototype]\nfield_scripts=0\nactor_scenes=0\nquick_start=1\n").unwrap();
        let mut p = Preferences::load(path.clone());
        p.save();
        let before = std::fs::read_to_string(&path).unwrap();
        play_the_story(&mut p);
        assert!(p.actor_scenes && p.field_scripts);
        p.save();
        play_the_story(&mut p);
        p.save();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "the preferences file is unchanged");
        assert!(before.contains("actor_scenes=0"));
        let _ = std::fs::remove_file(&path);
    }
}

/// GetCurrentRegionMapSectionId: the map section the player stands in, kept where the core rules read it (the place a Pokemon is met,
/// and the extra friendship when it grows fond there).
fn keep_region_section(s: Res<Simulation>) {
    firered_native_prototype::core::set_region_section(firered_native_prototype::town_map::section_of(&s.world, &s.game.map));
}

/// A frame that holds two game ticks runs the events of a step on the tick the step ended (`run_ticks`'s hook, before the next tick moves the
/// player): the field's step events look at the cell he stands on once a frame and only while no step is under way, so a frame that ran on
/// into the next step's first tick would pass the cell without them. The frame's ticks stop where an event started something.
#[cfg(test)]
mod tick_frame_tests {
    use super::*;
    use firered_native_prototype::{collision, Collision, Motion, EAST};

    /// Route 1 with the player on the last tick of a step east onto `to` (three open cells in a row), a key held east, and `ticks` ticks of time due.
    fn route_1_ending_a_step(ticks: f64, left: u8) -> (Simulation, Cell) {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("route1");
        let (w, h) = (m.width() as i32, m.height() as i32);
        let from = (0..h)
            .flat_map(|y| (0..w).map(move |x| Cell(x, y)))
            .find(|c| {
                let (b, e) = (c.offset(EAST), c.offset(EAST).offset(EAST));
                [*c, b, e].iter().all(|p| m.walkable(*p) && m.behavior(*p) == m.behavior(*c))
                    && collision(&world, "route1", *c, 0, EAST) == Collision::None
                    && collision(&world, "route1", b, 0, EAST) == Collision::None
            })
            .expect("three open cells in a row on Route 1");
        let to = from.offset(EAST);
        let mut game = Game::new(&world, "route1");
        game.position = from;
        game.facing = EAST;
        game.motion = Some(Motion { from, to, target_map: "route1".into(), ticks: 16 - left, duration: 16, jump: false });
        let s = Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0., 0.],
            free_active: false,
            free_prev: None,
            world,
            game,
            displayed: Vec3::ZERO,
            blend: false,
            ticks: 0,
            accumulator: ticks / TICK_HZ,
            controls: Input { direction: Some(EAST), run: false, interact: false },
            moving: false,
            dirty: false,
        };
        (s, to)
    }

    /// A walk over a map's edge starts no darkness (#2169): only a way through does.
    #[test]
    fn a_walk_over_a_border_starts_no_darkness() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let north = firered_native_prototype::Cell(0, -1);
        let x = (0..world.map("pallet").width() as i32)
            .find(|x| collision(&world, "pallet", Cell(*x, 0), 0, north) == Collision::None)
            .expect("Pallet's north edge is open somewhere");
        let (mut s, _) = route_1_ending_a_step(40.5, 1);
        s.game = Game::new(&world, "pallet");
        s.game.position = Cell(x, 0);
        s.game.facing = north;
        s.free = firered_native_prototype::free::Controller::new(&s.game);
        s.world = world;
        s.controls = Input { direction: Some(north), run: false, interact: false };
        let mut s = Box::new(s);
        run_ticks(&mut s, |_| false, |_| {});
        assert_ne!(s.game.map, "pallet", "he walked over the edge");
        assert!(!s.went_through, "a walk over a border is no way through");
    }

    /// What the step-events hook saw: where he stood and how many ticks the game had run, when it was called.
    #[derive(Debug, PartialEq)]
    struct Call {
        at: Cell,
        ticks: u64,
        step_ended_at: u64,
        moving: bool,
    }

    /// Runs one frame of `ticks` ticks of time (a half tick over) that ends a step on its first tick, the hook answering `stops` each time.
    fn frame(ticks: f64, left: u8, stops: bool) -> (Box<Simulation>, Cell, Vec<Call>, u64) {
        let (s, to) = route_1_ending_a_step(ticks + 0.5, left);
        let mut s = Box::new(s);
        let before = s.game.ticks;
        let mut calls = Vec::new();
        run_ticks(&mut s, |s| {
            calls.push(Call { at: s.game.position, ticks: s.game.ticks, step_ended_at: s.game.step_ended_at, moving: s.game.motion.is_some() });
            stops
        }, |_| {});
        let ran = s.game.ticks - before;
        (s, to, calls, ran)
    }

    /// The hook (a recorder: the real `step_events` is not run here) is called once, on the tick the step ended, with no step under way, at the
    /// game's own speed (1 tick a frame: only one tick is due, so this shows the call is made, and once) and at 4x (4 ticks a frame: the frame
    /// runs on into the next step's ticks, the held key begins it on the very next tick, and every tick due runs). The line stopped the frame
    /// on the step's end and ran one tick a frame, so only the 4x case separates the two loops.
    #[test]
    fn a_steps_events_are_called_once_on_the_tick_it_ended_and_every_tick_due_runs_at_4x() {
        for speed in [1u64, 4] {
            let (s, to, calls, ran) = frame(speed as f64, 1, false);
            assert_eq!(calls.len(), 1, "{speed}x: the step's events run once");
            let c = &calls[0];
            assert_eq!((c.at, c.moving), (to, false), "{speed}x: on the cell the step ended on, with no step under way");
            assert_eq!(c.ticks, c.step_ended_at, "{speed}x: on the tick the step ended, before the next tick");
            assert_eq!(ran, speed, "{speed}x: every tick due ran");
            if speed > 1 {
                assert!(s.game.motion.is_some(), "{speed}x: the held key began the next step after the events");
            }
        }
    }

    /// Where the events started something (a script, a dialogue, a battle) the frame's ticks stop there and the rest wait for the next frame.
    #[test]
    fn a_step_that_started_something_stops_the_frames_ticks() {
        let (s, to, calls, ran) = frame(4., 1, true);
        assert_eq!(calls.len(), 1);
        assert_eq!((ran, s.game.position, s.game.motion.is_none()), (1, to, true), "the frame ended on the step's own tick");
        assert!(s.accumulator >= 1. / TICK_HZ, "the ticks still due are kept for the next frame");
    }

    #[test]
    fn a_frame_in_the_middle_of_a_step_runs_all_its_ticks() {
        let (s, _, calls, ran) = frame(2., 6, false);
        assert_eq!((ran, calls.len()), (2, 0), "no step ended: both ticks run in the frame and no step event runs");
        assert!(s.accumulator < 1. / TICK_HZ);
    }
}

#[cfg(test)]
mod with_printed_page_tests {
    use super::with_printed_page;

    /// A hint or notice in the box: the page part is what the printer has printed, the hint lines come whole after it.
    #[test]
    fn a_hint_comes_whole_after_the_printed_part_of_the_page() {
        let page = "Hello there!\nHow are you?";
        let body = format!("{page}\nGame speed 2x. Hold L3, or press Z, to change it.\nSaved.");
        let said = page.len();
        let shown = with_printed_page("Hello th".to_string(), &body, said, false);
        assert_eq!(shown, "Hello th\nGame speed 2x. Hold L3, or press Z, to change it.\nSaved.");
        assert!(!shown.contains("How are you?"), "the rest of the page is not shown before it is printed");
        // Printed whole: the page, then the lines.
        assert_eq!(with_printed_page(page.to_string(), &body, said, false), body);
        // Nothing printed yet: the lines alone.
        assert_eq!(with_printed_page(String::new(), &body, said, false), "Game speed 2x. Hold L3, or press Z, to change it.\nSaved.");
    }

    /// A box of one FireRed line and nothing else is the printer's text alone; a box with no page shows its lines as they are.
    #[test]
    fn a_box_of_a_line_is_the_printed_text_alone() {
        assert_eq!(with_printed_page("Hel".to_string(), "Hello", 5, true), "Hel");
        assert_eq!(with_printed_page(String::new(), "Saved.", 0, false), "Saved.");
    }
}

/// TEXT SPEED on the item PC's quantity box (item_pc.c 960-964 prints the question at once and the amount in a window of its own, and 973 the amount
/// again at each arrow; the deposit's are item_menu.c 1314 and 1318): the question is shown whole at every amount, the amount apart.
#[cfg(test)]
mod item_pc_question_tests {
    use super::item_pc_keyed;
    use firered_native_prototype::item_pc::amount_text;
    use firered_native_prototype::core::{Data, Slot, State, PC_ITEMS_COUNT};
    use firered_native_prototype::item_pc::{Flow, Out};
    use firered_native_prototype::talk::{FRAME_SECS, INSTANT_SETTING};

    /// The game's own question: the item PC's flow, from the BAG with five POTIONs, deposit (rows 0, 1, 0), as `Flow::out` gives it.
    fn game_question() -> String {
        let data = Data::source();
        let mut state = State::new(&data, 42, 1234);
        state.pc_items = vec![Slot::default(); PC_ITEMS_COUNT];
        let State { bag, events, .. } = &mut state;
        assert!(bag.add(&data, events, data.ids["ITEM_POTION"], 5));
        let mut flow = Flow::new(true);
        for row in [0, 1, 0] {
            flow.answer(row, &data, &mut state);
        }
        let Out::Ask { question, .. } = flow.out(&data, &state) else { panic!("the quantity is asked: {:?}", flow.phase) };
        question
    }
    /// The page field_screen.rs makes of it: the question and `amount_text`.
    fn page(n: u16) -> String {
        format!("{}{}", game_question(), amount_text(n))
    }

    #[test]
    fn the_amount_is_split_off_the_question_only_while_asking() {
        let p = page(2);
        let a = amount_text(2);
        let (keyed, q, amount) = item_pc_keyed(&[p.clone()], 0, &p, Some(&a));
        assert_eq!((keyed, q, amount), (vec![game_question()], game_question(), "  \u{d7}002".to_string()));
        let (keyed, q, amount) = item_pc_keyed(&[p.clone()], 0, &p, None);
        assert_eq!((keyed, q, amount), (vec![p.clone()], p, String::new()));
    }

    #[test]
    #[should_panic(expected = "does not end with its amount")]
    fn a_quantity_page_without_its_amount_stops() {
        item_pc_keyed(&["Take out items from the PC.".to_string()], 0, "Take out items from the PC.", Some("  \u{d7}002"));
    }

    /// The game prints the question at once (speed 0): every press shows it whole and unchanged, whatever the amount is.
    #[test]
    fn the_question_is_shown_whole_at_once_at_every_amount() {
        let mut printer = crate::field_hud::BoxPrinter::default();
        for n in [1u16, 1, 2, 3, 10] {
            let (pages, question, amount) = item_pc_keyed(&[page(n)], 0, &page(n), Some(&amount_text(n)));
            let printed = printer.print(&pages, 0, &question, FRAME_SECS, INSTANT_SETTING, false, false);
            assert_eq!((printed, amount), (game_question(), amount_text(n)), "amount {n}");
        }
    }
}

/// TEXT SPEED: the same pages shown twice in a row are two messages when the field counted two (a repeated message, the same item PC line
/// twice): the second is printed again from its first letter, not passed on as the first's finished page.
#[cfg(test)]
mod message_identity_tests {
    use firered_native_prototype::talk::{FRAME_SECS, MID_SETTING};

    #[test]
    fn the_same_pages_under_a_new_message_count_are_printed_again() {
        let pages = vec!["Hello there, this is a long enough line to print.".to_string()];
        let mut fresh = crate::field_hud::BoxPrinter::default();
        fresh.print_message(1, &pages, 0, &pages[0], FRAME_SECS, MID_SETTING, false, false);
        let first_frame = fresh.progress().0;
        let mut printer = crate::field_hud::BoxPrinter::default();
        for _ in 0..30 {
            printer.print_message(1, &pages, 0, &pages[0], FRAME_SECS, MID_SETTING, false, false);
        }
        let before = printer.progress().0;
        assert!(before > first_frame, "the first message has printed on past its first frame: {before} letters");
        printer.print_message(1, &pages, 0, &pages[0], FRAME_SECS, MID_SETTING, false, false);
        assert!(printer.progress().0 >= before, "the same message count goes on");
        printer.print_message(2, &pages, 0, &pages[0], FRAME_SECS, MID_SETTING, false, false);
        assert_eq!(printer.progress().0, first_frame, "a new message count starts again from the first letter: exactly what a fresh printer shows after one frame");
    }
}

#[cfg(test)]
mod scene_order_tests {
    /// look-viridian-forest-drawn-without-trees: the schedule main() builds asks for a map's scenes after `input` (which runs a LOAD GAME and sets the
    /// map) and before `rebuild`; the order is read from the source that builds it.
    #[test]
    fn keep_scenes_runs_after_input_and_before_rebuild() {
        let src = include_str!("main.rs");
        let line = src.lines().find(|l| l.contains(".add_systems(Update, presentation::keep_scenes")).expect("main() adds keep_scenes to the schedule");
        assert!(line.contains("keep_scenes.after(input).before(presentation::rebuild)"), "keep_scenes must follow input and precede rebuild: {line}");
    }

    /// The systems that dress the world (Let's Go's materials, water, sky, the fade at the eye) are in the schedule, one after another: the line that
    /// holds them went once with two systems beside them (c03ebb2e7e5), every suite stayed green and no place was dressed.
    #[test]
    fn the_worlds_materials_are_put_on_by_the_schedule() {
        let src = include_str!("main.rs");
        let line = src.lines().find(|l| l.contains(".add_systems(Update, (letsgo_material::swap,")).expect("main() adds letsgo_material::swap to the schedule");
        let mut at = 0;
        for system in ["swap", "pool_water", "toggle", "look", "images", "sky", "fade", "fade_diag", "clear_near_eye", "far_shadows"] {
            let name = format!("letsgo_material::{system}");
            let next = line[at..].match_indices(&name).find(|(i, _)| line[at + i + name.len()..].starts_with([',', ')'])).map(|(i, _)| at + i);
            at = next.unwrap_or_else(|| panic!("{name} is in the chain, after the one before it: {line}"));
        }
        assert!(line.contains("presentation::exit_pane_view") && line.trim_end().ends_with(".chain())"), "{line}");
    }

    /// BUG look|any|tree-kit-black-crowns: a broadleaf tree takes no colour from its vertices (design SMALL-TREE change 2). The system that
    /// strips them, `plain_broadleaf_trees`, had its own test but was never added to the schedule, so the kit's trees (94 to 98 percent black
    /// vertices, 20 percent alpha 0) and Route 1's own were drawn dark teal and with holes. The schedule is read from the source.
    #[test]
    fn broadleaf_trees_are_made_plain_by_the_schedule() {
        let src = include_str!("main.rs");
        let line = src.lines().find(|l| l.contains(".add_systems(Update, letsgo_material::plain_broadleaf_trees")).expect("main() adds plain_broadleaf_trees to the schedule");
        assert!(line.contains("plain_broadleaf_trees.after(letsgo_material::swap)"), "plain_broadleaf_trees must follow swap, as side_uv_cliffs does: {line}");
    }
}

// The tests' program holds a console, so that the helpers the tests start open no window of their own; the game holds none.
#[cfg(all(test, windows))]
mod window_tests {
    #[test]
    fn the_test_program_is_no_window_program() {
        let exe = std::fs::read(std::env::current_exe().expect("this program")).expect("read");
        let header = u32::from_le_bytes(exe[0x3c..0x40].try_into().expect("four")) as usize;
        // The optional header's Subsystem: 2 a window program, 3 a console one.
        assert_eq!(u16::from_le_bytes(exe[header + 92..header + 94].try_into().expect("two")), 3);
        assert!(include_str!("main.rs").starts_with("#![cfg_attr(not(test), windows_subsystem = \"windows\")]"), "the game stays a window program");
    }
}

#[cfg(test)]
mod film_flags_tests {
    use super::{Preferences, film_flags};

    /// A film's bot walks on the grid with nobody in the grass; a player's default is free movement. Each is asked for by its own flag.
    #[test]
    fn a_film_keeps_free_movement_and_the_walking_pokemon_only_when_asked() {
        let made = |args: &[&str]| {
            let mut p = Preferences::load(std::path::PathBuf::from("no-such-config.ini"));
            (p.free_move, p.third_person, p.wild_encounters, p.roaming) = (false, false, false, false);
            film_flags(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>(), &mut p);
            (p.free_move, p.third_person, p.wild_encounters, p.roaming)
        };
        assert_eq!(made(&["game", "--bot", "walk.txt"]), (false, false, false, false), "a standing film script plays as before");
        assert_eq!(made(&["--bot", "w", "--free-move"]), (true, true, false, false));
        assert_eq!(made(&["--bot", "w", "--roaming"]), (false, false, true, true));
        assert_eq!(made(&["--capture", "x.png", "--free-move"]), (false, false, false, false), "the flags are the film program's");
    }
}
