#![windows_subsystem = "windows"]
/// Every line the game prints also goes into the memory of its last lines that a report of a problem
/// carries (RP-4, report.rs). Defined before the modules, so it stands in for std's in all of them.
macro_rules! eprintln {
    () => { ::std::eprintln!() };
    ($($t:tt)*) => {{
        let line = format!($($t)*);
        ::std::eprintln!("{line}");
        $crate::report::log_line(&line);
    }};
}
mod bag_draw;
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
mod pc_smoke;
mod teleporter_screen;
mod ferry_screen;
mod ss_anne_screen;
mod truck_draw;
mod desk_egg;
mod battle_director;
mod battle_flow_smoke;
mod battle_strip;
mod sound_proof;
mod battle_screen;
mod hand_back;
mod item_flow;
mod gpu_surface;
mod gpu_watch;
mod battle_stage;
mod move_look;
mod move_screen;
mod move_kit;
mod looks_smoke;
mod display;
mod letsgo_material;
mod evolution_screen;
mod trade_cable;
mod trade_cable_screen;
mod trade_scene;
mod hatch_screen;
mod after_catch;
mod closing_card;
mod scripted_battle;
mod heal_screen;
mod pc_screen;
mod exhibit;
mod daynight_scene;
mod field_hud;
mod field_screen;
mod legend_look;
mod gamepad;
mod input_gate;
mod menu_sounds;
mod music;
mod script_music;
mod sound_device;
mod billboard;
mod models;
mod files;
mod imports;
mod launcher;
mod launcher_smoke;
mod party_balls;
mod title_gate;
mod battle_blur;
mod story_smoke;
mod state_maker;
mod story_smoke_boulders;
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
mod story_watch;
mod story_smoke_rainbow;
mod menu_repeat;
mod prompt_keys;
// The look's numbers shared with Setup (SETUP-new-look.md SL-9); the game reads ui_tokens, a test keeps them equal.
#[allow(dead_code)]
mod palette;
mod dex_model;
mod fade;
mod mosaic;
mod darkness;
mod battle_start;
mod versus_backdrop;
mod scenery_fit;
mod persistence;
mod presentation;
mod slice_start;
mod setup_marker;
mod story_bot;
mod smoke;
mod motion_probe;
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
mod world_shots;
mod world_fill;
mod portraits;
mod start_menu;
mod style_sheet;
mod ui_icons;
mod ui_parts;
mod ui_tokens;
mod list_window;
mod name_entry;
mod mon_pic;
mod money_sign;
// Oak's welcome (0.10.0 S-3): its steps (welcome) and its screen (welcome_screen).
mod welcome;
mod stage_scale;
mod bindings;
mod controls_screen;
mod welcome_screen;
mod option_screen;
mod pokedex_screen;
mod pokemon_screen;
mod team_screen;
mod level_up_panel;
mod hall_of_fame_screen;
mod league_light;
mod town_map_screen;
mod trainer_card;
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
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    winit::{UpdateMode, WinitSettings},
};
use firered_native_prototype::{Cell, Game, Input, TICK_HZ, World};
use std::path::PathBuf;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    // BL-3081: the start's moment and kind, for a device lost in a test's first seconds; and no panic text from
    // other threads while that ends the game.
    gpu_watch::mark_start(test_run(&args));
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
        // An entry in crash-log.txt first (a windowed game's standard error is seen by nobody), then the default report.
        firered_native_prototype::crash_log::record_panic(info);
        default_hook(info);
    }));
    let base = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    firered_native_prototype::crash_log::set_dir(&base);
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
    let path = if base.join("data/world.json").exists() {
        base.join("data/world.json")
    } else {
        PathBuf::from("data/world.json")
    };
    let world = match World::load(&path) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("World data error: {e}");
            std::process::exit(1)
        }
    };
    // E-1d (D-370): every battle is the battle engine's, on FireRed's own scripts (battle_all.json beside
    // world.json). Without it there is no battle, so the game stops here as for the world's data.
    match firered_native_prototype::battle_data::BattleData::load(&path.with_file_name("battle_all.json")) {
        Ok(all) => firered_native_prototype::engine::enable(all),
        Err(e) => {
            eprintln!("Battle data error: {e}");
            std::process::exit(1)
        }
    }
    // S-3: Oak's welcome, FireRed's texts and names (intro.json beside world.json); a Story game cannot start without it.
    let intro = match firered_native_prototype::intro::Intro::load(&path.with_file_name("intro.json")) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("Intro data error: {e}");
            std::process::exit(1)
        }
    };
    // S-6: the marts and the shop's words (shops.json beside world.json); a clerk's `pokemart` cannot open without it.
    let shops = match firered_native_prototype::shops::Shops::load(&path.with_file_name("shops.json")) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Shop data error: {e}");
            std::process::exit(1)
        }
    };
    // 0.18.0 (the play test): `--make-state <route file>#<leg> --out <path>` makes a state a leg starts from, and ends, before any window.
    if let Some(code) = state_maker::run(&args, &world, &intro) {
        std::process::exit(code);
    }
    let asset_root = if base.join("assets").is_dir() {
        base.join("assets")
    } else {
        PathBuf::from("assets")
    };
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
    // The Center's PC, see pc_smoke.
    let pc_smoke = args.iter().any(|a| a == "--pc-smoke");
    // The launcher's own run (BL-3014 T2d), with saves in a fresh folder of its own.
    let launcher_smoke = args.iter().any(|a| a == "--launcher-smoke");
    let launcher_run = launcher_smoke::LauncherSmoke::new(launcher_smoke, base.join("launcher-smoke-result.json"), base.join("launcher-smoke-saves"));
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
    let mut game = Game::new(
        &world,
        if let Some(m) = start_map.as_deref() {
            m
        } else if interior {
            "home"
        } else if route {
            "route1"
        } else {
            "pallet"
        },
    );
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
    if field_smoke || field_dialogue || args.iter().any(|a| a == "--field-scripts") {
        prefs.field_scripts = true;
    }
    if scene_smoke || args.iter().any(|a| a == "--actor-scenes") {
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
        && !args.iter().any(|a| a == "--field-scripts")
        && !args.iter().any(|a| a == "--actor-scenes")
    {
        prefs.field_scripts = false;
    }
    if qa && !scene_smoke && !args.iter().any(|a| a == "--actor-scenes") {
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
    let saves = if launcher_smoke { launcher_run.saves.clone() } else { base.clone() };
    let start_save = if qa || save_report.is_some() { files::Slot::Manual(1) } else { files::newest(&saves, &world).unwrap_or(files::Slot::Manual(1)) };
    let mut persistence = if start_save == files::Slot::Autosave {
        persistence::Session::open_from_autosave(&files::path(&saves, files::Slot::Manual(1)), &mut game, &world)
    } else {
        persistence::Session::open_with_seed(files::path(&saves, start_save), !qa || save_report.is_some() || launcher_smoke, &mut game, &world, persistence::new_game_seed(&args))
    };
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
    // Players start on the launcher; test runs never see it (H-15), except with --launcher (its captures).
    let mut title_screen = launcher::Launcher::default();
    if !qa || launcher_smoke || args.iter().any(|a| a == "--launcher") {
        title_screen.open_on(saves.clone(), &world);
    }
    // BL-2928 A3: once per version, one line when an older import is still waiting after the update.
    if !qa && persistence.notice.is_none() && prefs.import_line != env!("CARGO_PKG_VERSION") {
        if let Some(line) = imports::still_missing(&asset_root) {
            persistence.notice = Some((line, 10.));
            prefs.import_line = env!("CARGO_PKG_VERSION").into();
            prefs.save();
        }
    }
    let pos = cell_position(game.position);
    // (the bot never grabs Ben's mouse)
    prefs.captured = capture.is_none() && !smoke && !field_smoke && !scene_smoke && !bot.enabled && !pad_smoke && probe.is_none() && !grass_smoke && !roam_smoke && !battle_flow && !battle_looks && !team_smoke && !service_smoke && !shop_smoke && !choice_smoke && !slot_smoke && !own_smoke && !exhibit_smoke && !bill_smoke && !pc_smoke && !launcher_smoke && look_sheet.is_none() && dense_smoke.is_none() && style_sheet.is_none();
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
    if shop_smoke || choice_smoke || slot_smoke || own_smoke || bill_smoke || exhibit_smoke || pc_smoke || ride_smoke {
        // Grid movement, the scripts on (--field-scripts), no starter to choose, nothing to start a battle.
        prefs.path = base.join(if ride_smoke { "ride-smoke-config.ini" } else if pc_smoke { "pc-smoke-config.ini" } else if bill_smoke { "bill-smoke-config.ini" } else if exhibit_smoke { "exhibit-smoke-config.ini" } else if own_smoke { "own-smoke-config.ini" } else if slot_smoke { "slot-smoke-config.ini" } else if choice_smoke { "choice-smoke-config.ini" } else { "shop-smoke-config.ini" });
        prefs.quick_start = false;
        prefs.third_person = false;
        prefs.free_move = false;
        prefs.menu = false;
        prefs.wild_encounters = false;
        prefs.roaming = false;
        prefs.hud_hidden = false;
        // BILL's scene is seen from the player's own camera, which leaves him for the machines and comes back.
        prefs.third_person = bill_smoke || pc_smoke || ride_smoke || args.iter().any(|a| a == "--gym-beams");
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
    if battle_flow || battle_looks {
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
    let field = field_screen::Field::new(persistence.state.rng.next16());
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
        .insert_resource(story_smoke::StorySmoke::new(args.iter().any(|a| a == "--story-smoke"), base.join("story-smoke-result.json"), base.join("story-smoke-saves")))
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
            free_active: prefs.free_move && prefs.third_person,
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
        .add_systems(Update, gamepad::pad_smoke)
        // `--max-fps <n>` (test runs, from tools/run-smoke.ps1): the smokes count frames, and were written
        // at the display's 240 a second; without a cap and without vsync they ran at 300 to 400 and a wait
        // of a few frames no longer outlasted a step (BL-3019).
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
        .init_resource::<presentation::RingScenes>()
        .init_resource::<presentation::BorderTrees>()
        .init_resource::<presentation::TerrainAhead>()
        .init_resource::<presentation::SceneAhead>()
        .init_resource::<presentation::Gust>()
        .init_resource::<presentation::CameraClose>()
        .insert_resource(WinitSettings {
            focused_mode: UpdateMode::Continuous,
            unfocused_mode: UpdateMode::Continuous,
        })
        .add_plugins(
            DefaultPlugins
                .set(bevy::log::LogPlugin { custom_layer: report::log_layer, ..default() })
                // GPU PREPROCESSING (BL-3098): decided above, before the window is made.
                .set(bevy::pbr::PbrPlugin { use_gpu_instance_buffer_builder: gpu_preprocessing, ..default() })
                .set(AssetPlugin {
                    file_path: asset_root.to_string_lossy().into_owned(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "FireRed Reforged 3D".into(),
                        // `--narrow` (hidden runs): the smallest window the pictures of the bar are taken at (960x540).
                        resolution: if std::env::args().any(|a| a == "--narrow") { (960, 540) } else { (1280, 720) }.into(),
                        mode: start_mode,
                        // `--no-vsync` (hidden): frames not held to the display's refresh, so a frame-time
                        // measurement sees the real cost (the look sheet's `--crowd`).
                        present_mode: if args.iter().any(|a| a == "--no-vsync") {
                            bevy::window::PresentMode::AutoNoVsync
                        } else {
                            bevy::window::PresentMode::default()
                        },
                        // Test runs keep the window hidden so they never flash up or take focus
                        // on a PC someone is using (the controller smoke feeds synthetic input and
                        // needs no focus). A test run asked to be fullscreen has to be shown. Every run that
                        // TEST_FLAGS calls a test run is hidden, so a new test mode is hidden without being
                        // added here (the story smoke was missing from the list below and drew on the screen).
                        visible: force_fullscreen
                            || (!test_run(&args)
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
                                && !launcher_smoke),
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
        .add_plugins(title_gate::TitleGatePlugin(!qa && !launcher_smoke && !args.iter().any(|a| a == "--launcher")))
        .insert_resource(gpu_watch::Forced(
            args.iter().position(|a| a == gpu_watch::FORCE).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()),
        ))
        .add_systems(Update, gpu_watch::force)
        .add_systems(PostUpdate, gpu_watch::no_indirect_drawing.run_if({
            let on = args.iter().any(|a| a == gpu_watch::NO_INDIRECT);
            move || on
        }))
        .add_systems(Startup, presentation::setup)
        .add_systems(Update, presentation::animate_water)
        .add_systems(Startup, models::setup)
        .add_systems(Startup, battle_screen::setup)
        .add_systems(Startup, battle_stage::setup)
        .add_systems(Startup, battle_director::setup)
        .init_resource::<battle_director::Director>()
        .add_plugins(MaterialPlugin::<letsgo_material::FieldMaterial>::default())
        // The field poison's mosaic pulse (BL-3217).
        .add_plugins(bevy::ui_render::prelude::UiMaterialPlugin::<mosaic::MosaicMaterial>::default())
        .add_systems(Startup, mosaic::setup)
        .add_systems(Update, mosaic::update.after(roaming::update))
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
        .add_systems(Update, (battle_start::update.after(battle_director::run), battle_start::warm))
        .init_resource::<battle_start::StartFx>()
        // After DefaultPlugins, so its finish comes after theirs (BL-3117).
        .add_plugins(CpuPreprocessingEverywhere(!gpu_preprocessing))
        .add_plugins(stutter_smoke::RenderMarks(stutter_smoke))
        // A map's Let's Go scenes load a few at a time after a crossing, and their meshes and textures each cost the frame they are put on
        // the GPU in whole (PrepareAssets: 100 ms and more in one frame): given at most this much a frame, they wait a few frames instead.
        .insert_resource(bevy::render::render_asset::RenderAssetBytesPerFrame::new(RENDER_ASSET_BYTES_PER_FRAME))
        // The particle library and the OPTION row's setting (after DefaultPlugins: it reads the render device in finish).
        .add_plugins(dense::DensePlugin)
        .add_systems(Update, dense::follow_option)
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
        .init_resource::<hall_of_fame_screen::HallOfFameScreen>()
        .add_systems(Update, hall_of_fame_screen::draw)
        .add_systems(Update, party_balls::draw.after(battle_screen::cards))
        .add_systems(Update, league_light::apply)
        .init_resource::<pokedex_screen::PokedexScreen>()
        .init_resource::<option_screen::OptionScreen>()
        .init_resource::<field_hud::FieldHud>()
        .init_resource::<choice_screen::ChoiceDraw>()
        .init_resource::<slot_screen::SlotDraw>()
        .init_resource::<evolution_screen::Evolution>()
        .add_systems(Update, after_catch::draw)
        .add_systems(Update, closing_card::draw)
        .add_systems(Update, keep_region_section)
        .init_resource::<evolution_screen::Stage>()
        .init_resource::<trade_cable_screen::CableUi>()
        .init_resource::<trade_scene::TradeScene>()
        .add_systems(Update, trade_cable_screen::draw.after(evolution_screen::update))
        .add_systems(Update, evolution_screen::stage.after(evolution_screen::update))
        .add_systems(Update, trade_scene::update.after(evolution_screen::stage))
        .init_resource::<hatch_screen::HatchStage>()
        .add_systems(Update, hatch_screen::update.after(evolution_screen::update))
        .add_systems(Update, hatch_screen::stage.after(hatch_screen::update))
        .add_systems(Update, hatch_screen::draw.after(evolution_screen::draw))
        .init_resource::<boxes_screen::BoxesScreen>()
        .init_resource::<ride_field::RideAsk>()
        .init_resource::<ride_field::SelectPicker>()
        .add_systems(Update, (start_menu::portraits_for_team, launcher::draw, welcome_screen::draw, mon_pic::draw, mon_pic::slide, start_menu::draw, pokemon_screen::draw, bag_draw::draw, shop_draw::draw, trainer_card::draw, fame_screen::draw, town_map_screen::draw, slot_screen::draw, pokedex_screen::draw, option_screen::draw, field_hud::draw, choice_screen::draw, choice_screen::place, evolution_screen::draw, boxes_screen::draw).chain())
        .add_systems(Update, dex_model::update.after(pokedex_screen::draw))
        .add_systems(Update, (panel_cue.after(hud).before(font_safe_text), ui_parts::bob_wait_cues.after(panel_cue), ui_parts::pulse_move_halos))
        .add_systems(Update, battle_stage::track_safe_bottom)
        .add_systems(Update, fade::update.after(advance))
        .add_systems(Update, battle_blur::update)
        .add_systems(Update, script_music::draw.after(field_screen::update))
        .insert_resource(TextBoxShown(true))
        .add_systems(PreUpdate, gamepad::translate.after(bevy::input::InputSystems))
        // F11 / Alt+Enter fullscreen, 1080p+ scene render target, HUD scale (display.rs).
        .add_systems(PreUpdate, display::hotkeys.after(gamepad::translate))
        .insert_resource(motion_probe::MotionProbe::new(
            probe.clone(),
            args.iter().position(|a| a == "--fps").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()),
        ))
        .add_systems(Startup, motion_probe::fixed_frame_time)
        .add_systems(PreUpdate, motion_probe::hold_keys.after(gamepad::translate))
        .add_systems(PostUpdate, motion_probe::record)
        .add_plugins(money_sign::MoneySignPlugin)
        .insert_resource(grass_smoke::GrassSmoke::new(grass_smoke, grass_mode, base.join("grass-smoke-result.json")))
        .add_systems(PreUpdate, grass_smoke::drive.after(gamepad::translate))
        .add_systems(Update, (grass_smoke::lose, grass_smoke::check))
        .insert_resource(roaming::Roamers::new(if roam_smoke { 1234 } else { roam_seed }))
        .insert_resource(roam_smoke::RoamSmoke::new(roam_smoke, roam_mode, base.join("roam-smoke-result.json")))
        .insert_resource(walk_stills::WalkStills::new((roam_mode == roam_smoke::Mode::Stills).then(|| {
            args.iter().position(|a| a == "--roam-smoke").and_then(|i| args.get(i + 2)).map_or_else(|| base.join("walk-stills"), PathBuf::from)
        }), base.join("roam-smoke-result.json")))
        .add_systems(PreUpdate, walk_stills::drive.after(gamepad::translate))
        .add_systems(Update, walk_stills::capture.after(models::update))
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
                _ => None,
            };
            script_stills::ScriptStills::new(dir, place, at(8).as_deref() == Some("played"), at(8).as_deref() == Some("stand"), battle, base.join("roam-smoke-result.json"))
        })
        .add_systems(PreUpdate, script_stills::drive.after(gamepad::translate))
        .add_systems(Update, script_stills::capture.after(models::update))
        .add_systems(Update, battle_stage::strip_census_run)
        .insert_resource(talk_stills::TalkStills::new((roam_mode == roam_smoke::Mode::Talk).then(|| {
            args.iter().position(|a| a == "--roam-smoke").and_then(|i| args.get(i + 2)).map_or_else(|| base.join("talk-stills"), PathBuf::from)
        }), base.join("roam-smoke-result.json")))
        .add_systems(PreUpdate, talk_stills::drive.after(gamepad::translate))
        .add_systems(Update, talk_stills::capture.after(models::update))
        .init_resource::<exhibit::View>()
        // Day and night (0.20.0): the clock, the hour's light on the sun, the ambient light, the haze and the dome. After the field (it
        // says whether the player can walk) and the exhibit (its dimming); before the sky, the haze's fog and the dome are written.
        .init_resource::<daynight_scene::DayLook>()
        .init_resource::<daynight_scene::Walking>()
        .init_resource::<daynight_scene::Indoors>()
        .init_resource::<daynight_scene::LightDim>()
        .insert_resource(daynight_scene::HourPin::from_args(&args))
        .add_systems(
            Update,
            (daynight_scene::gate, daynight_scene::where_am_i, daynight_scene::clock, daynight_scene::shine, daynight_scene::haze, daynight_scene::exit_light, letsgo_material::tint_skies, letsgo_material::dim_models)
                .chain()
                .after(field_screen::update)
                .after(exhibit::drive)
                .before(presentation::effects)
                .before(letsgo_material::sky),
        )
        .add_systems(Update, (exhibit::track, exhibit::drive, exhibit::see_through).chain().after(field_screen::update).before(presentation::animate))
        .init_resource::<heal_screen::Heal>()
        .add_systems(Update, heal_screen::update.after(models::update))
        .add_systems(Startup, move_look::setup)
        .add_systems(Update, move_look::warm)
        .add_systems(Update, move_look::widen_grey_pictures)
        .add_systems(Update, battle_stage::sync.after(battle_director::run).before(battle_stage::update).before(move_look::body).before(models::update))
        .add_systems(Update, move_look::body.after(battle_director::run).before(models::update))
        .add_systems(Update, (shiny_sparkle::battle_stars, shiny_sparkle::field_stars).after(battle_director::run).after(roaming::update))
        .add_systems(Update, size_aura::field_auras.after(roaming::update))
        .add_systems(Update, (move_screen::update, move_screen::apply_wash, move_screen::apply_stripes).chain().after(move_look::body).after(battle_stage::camera).before(models::update))
        .add_systems(PostUpdate, move_look::draw.after(bevy::transform::TransformSystems::Propagate).after(bevy::camera::visibility::VisibilitySystems::CheckVisibility))
        .add_systems(PostUpdate, move_look::marks.after(bevy::transform::TransformSystems::Propagate))
        .add_systems(Update, move_look::models_on_look.after(move_look::body))
        .init_resource::<pc_screen::PcDraw>()
        .add_systems(Update, pc_screen::update.after(models::update))
        .insert_resource(model_sheet::Sheet::new(model_sheet.clone()))
        .insert_resource(model_probe::Probe::new(model_probe.clone()))
        .insert_resource(look_sheet::LookSheet::new(look_sheet.clone()))
        // Pictures of the world from given places and camera directions (--capture <dir> --shots <file>).
        .insert_resource(world_shots::WorldShots::from_args(&args))
        .init_resource::<world_shots::ViewOverride>()
        .add_systems(PreUpdate, world_shots::drive.after(gamepad::translate))
        // The real player's walk along given legs (--capture <dir> --walk <file>, S-10).
        .insert_resource(walk_check::Walk::from_args(&args))
        .add_systems(PreUpdate, walk_check::drive.after(gamepad::translate))
        .insert_resource(style_sheet::StyleSheet::new(style_sheet.clone()))
        .add_systems(Startup, (style_sheet::setup, ui_icons::setup))
        .init_resource::<portraits::Portraits>()
        .init_resource::<portraits::BoxPortraits>()
        .add_systems(Update, (portraits::update, portraits::box_feed, portraits::box_update))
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
        .insert_resource(team_smoke::TeamSmoke::new(team_smoke, base.join("team-smoke-result.json")))
        .add_systems(PreUpdate, team_smoke::drive.after(gamepad::translate))
        .insert_resource(service_smoke::ServiceSmoke::new(service_smoke, base.join("service-smoke-result.json")))
        .add_systems(PreUpdate, service_smoke::drive.after(gamepad::translate))
        .insert_resource(ride_smoke::RideSmoke::new(ride_smoke, base.join("ride-smoke-result.json")))
        .add_systems(PreUpdate, ride_smoke::drive.after(gamepad::translate))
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
        .insert_resource(bill_smoke::BillSmoke::new(bill_smoke, base.join("bill-smoke-result.json")))
        .add_systems(PreUpdate, bill_smoke::drive.after(gamepad::translate))
        .insert_resource(pc_smoke::PcSmoke::new(pc_smoke, base.join("pc-smoke-result.json")))
        .add_systems(PreUpdate, pc_smoke::drive.after(gamepad::translate))
        .init_resource::<teleporter_screen::TeleporterDraw>()
        .add_systems(Update, teleporter_screen::update.after(models::update))
        .init_resource::<ss_anne_screen::ShipDraw>()
        .add_systems(Update, ss_anne_screen::update.after(models::update))
        .add_systems(Update, truck_draw::update.after(models::update))
        .add_systems(Update, desk_egg::update.after(models::update))
        .init_resource::<ferry_screen::FerryDraw>()
        .add_systems(Update, ferry_screen::update.after(presentation::animate).after(battle_stage::camera))
        .add_systems(Update, roam_smoke::check)
        .add_systems(Update, model_sheet::run.after(models::update))
        .add_systems(Last, persistence::on_exit)
        // E-2: the base stats follow the rules before anything this frame reads a Pokemon's stats.
        .add_systems(PreUpdate, persistence::follow_rules)
        .add_systems(PreUpdate, persistence::follow_shoes)
        .init_resource::<models::ModelCache>()
        .init_resource::<menu_repeat::MenuRepeat>()
        .init_resource::<dex_model::DexModel>()
        .init_resource::<fade::Fade>()
        .init_resource::<battle_blur::Blur>()

        .init_resource::<after_catch::DexPage>()
        .init_resource::<script_music::ScriptMusic>()
        .init_resource::<models::KindGraphs>()
        .insert_resource(models::Warmer::new(model_sheet.is_none() && model_probe.is_none() && !args.iter().any(|a| a == "--no-warm")))
        .add_systems(Update, models::cache.after(models::update))
        .add_systems(Update, models::watch_loads.before(fade::update))
        .add_systems(Update, models::warm.after(models::cache))
        .add_systems(Update, models::late_clips.before(models::update))
        .add_systems(Update, models::ride_mount.after(models::update))
        .add_systems(Update, |sim: Res<Simulation>, mut last: Local<String>| {
            // crash-log.txt says which map the player was on.
            if *last != sim.game.map {
                last.clone_from(&sim.game.map);
                firered_native_prototype::crash_log::set_map(&last);
            }
        })
        .init_resource::<follow_field::Follow>()
        .init_resource::<field_fx_draw::FxState>()
        .add_systems(Update, field_fx_draw::update.after(field_screen::update))
        .add_systems(Update, follow_field::observe.after(advance).after(field_screen::update).before(models::update))
        .add_systems(Update, follow_field::talk.after(input).before(advance))
        .add_systems(Update, models::follower_model.after(follow_field::observe))
        .add_systems(Update, models::follower_ball.after(follow_field::observe).after(models::update))
        .add_systems(Update, ride_field::keep.before(models::update))
        .add_systems(Update, surf_field::drive.after(advance).before(models::update))
        .add_systems(Update, field_move_use::drive.after(advance).before(surf_field::drive))
        .add_systems(Update, (flight_field::drive.after(surf_field::drive).before(models::update), flight_field::clouds, flight_field::widen.before(presentation::rebuild), flight_field::frame_log))
        .add_systems(Update, models::follow_scenery_flag.before(field_screen::update))
        .add_systems(Update, models::fill_bases.after(models::follow_scenery_flag))
        .insert_resource(report::game_log().clone())
        .add_systems(Update, (report::press, report::draw))
        .init_resource::<report::ReportScreen>()
        .add_systems(PreUpdate, report::controls.after(gamepad::translate).after(launcher_smoke::drive))
        .add_systems(Update, model_probe::run.after(models::cache))
        .add_systems(Update, (display::apply, speed_badge))
        .add_systems(Update, presentation::keep_scenes.before(presentation::rebuild))
        .add_systems(Update, presentation::keep_instances.after(presentation::rebuild))
        .add_systems(Update, presentation::border_trees.after(presentation::rebuild))
        .add_systems(Update, presentation::build_ahead.after(presentation::rebuild))
        .add_systems(Update, presentation::build_ahead_scenery.after(presentation::rebuild))
        .add_systems(Update, presentation::hide_ahead_pieces.after(presentation::build_ahead_scenery))
        .add_systems(Update, presentation::release_pieces.after(presentation::rebuild))
        .add_systems(Last, fade::drawn)
        .add_systems(Update, stutter_smoke::mark_rebuild_start.before(presentation::rebuild))
        .add_systems(Update, stutter_smoke::mark_rebuild_end.after(presentation::rebuild).before(presentation::keep_instances))
        .add_systems(bevy::app::SpawnScene, stutter_smoke::mark_scene_start.before(bevy::scene::scene_spawner_system))
        .add_systems(bevy::app::SpawnScene, stutter_smoke::mark_scene_end.after(bevy::scene::scene_spawner_system))
        .add_systems(Update, legend_look::update.after(presentation::animate))
        .add_systems(PreUpdate, letsgo_material::hold_textures.after(bevy::asset::handle_internal_asset_events).before(bevy::asset::AssetTrackingSystems))
        .add_systems(Update, scenery_fit::fit.after(presentation::rebuild))
        .add_systems(PostUpdate, display::pointer)
        .add_systems(Update, (letsgo_material::swap, letsgo_material::toggle, letsgo_material::look, letsgo_material::images, letsgo_material::sky, letsgo_material::fade, letsgo_material::fade_diag, letsgo_material::clear_near_eye).chain())
        .add_systems(
            Update,
            (
                (story_bot::run, smoke::replay).chain(),
                battle_screen::replay,
                field_screen::replay,
                (menu_sounds::update, hand_back::new_frame, menu_repeat::repeat, boxes_screen::pc, boxes_screen::controls, team_screen::controls, bag_screen::controls, (escape_scene::drive, itemfinder_scene::drive, vs_seeker_scene::drive, ride_field::handle).chain(), fishing_scene::drive, shop_screen::controls, (trainer_card::controls, fame_screen::demo, fame_screen::controls, town_map_screen::controls, hall_of_fame_screen::controls).chain(), pokedex_screen::controls, option_screen::controls, evolution_screen::update, launcher::mouse, launcher::controls, welcome_screen::controls, start_menu::save_menu_mouse, start_menu::controls, input).chain(),
                (slice_start::update, slice_start::auto).chain(),
                (battle_screen::controls, field_screen::send_in, scripted_battle::drive, after_catch::drive, after_catch::effects, battle_director::run).chain(),
                (field_screen::note_device, choice_screen::controls.after(menu_repeat::repeat), slot_screen::controls.after(menu_repeat::repeat), advance, sound_device::advance).chain(),
                field_screen::update,
                roaming::update,
                persistence::update,
                presentation::rebuild,
                presentation::animate,
                presentation::effects,
                (battle_stage::update, battle_stage::clear_strip, battle_stage::ghost_board, battle_stage::battle_boards, battle_stage::camera, battle_stage::backdrop, billboard::face, models::hands, battle_stage::ball, battle_stage::ball_model).chain(),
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
                .chain(),
        )
        .run();
}

// tools/split_hot_files.py: the parts of this file (a part is a whole group of its items; nothing else changed).
#[path = "main_part1.rs"]
mod main_part1;
#[allow(unused_imports)]
pub(crate) use main_part1::*;
#[path = "main_part3.rs"]
mod main_part3;
#[allow(unused_imports)]
pub(crate) use main_part3::*;
#[cfg(test)]
#[path = "main_test_run_tests.rs"]
mod test_run_tests;

#[cfg(test)]
#[path = "main_gpu_preprocessing_tests.rs"]
mod gpu_preprocessing_tests;

#[cfg(test)]
#[path = "main_font_safe_tests.rs"]
mod font_safe_tests;

#[cfg(test)]
#[path = "main_palette_tests.rs"]
mod palette_tests;

#[cfg(test)]
#[path = "main_play_tests.rs"]
mod play_tests;
