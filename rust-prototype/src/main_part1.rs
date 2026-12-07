//! A part of `main.rs` moved out of it whole (tools/split_hot_files.py): nothing here changed but visibility.
use super::*;


#[derive(Resource)]
pub(crate) struct Simulation {
    /// A door, stair or scripted warp was just taken: fade.rs darkens and lifts (BL-2859 V-6).
    pub(crate) went_through: bool,
    pub(crate) free: firered_native_prototype::free::Controller,
    pub(crate) free_vector: [f32; 2],
    pub(crate) free_active: bool,
    /// Free-movement position (x, z, height) before the latest tick, for drawing between ticks.
    pub(crate) free_prev: Option<[f32; 3]>,
    pub(crate) world: World,
    pub(crate) game: Game,
    pub(crate) displayed: Vec3,
    /// Draw between ticks (BL-2867); `--no-blend` turns it off for the motion probe's comparison.
    pub(crate) blend: bool,
    /// Game ticks run this frame (roaming Pokémon advance on the same ticks).
    pub(crate) ticks: u32,
    pub(crate) accumulator: f64,
    pub(crate) controls: Input,
    pub(crate) moving: bool,
    pub(crate) dirty: bool,
}
#[derive(Resource)]
pub(crate) struct Preferences {
    /// The player's own switches as the preferences file holds them (#110's read, point 1). A way of playing (a
    /// Story or a Free play game, Y-8) sets the values used while playing, below, and never these: only these are saved.
    pub(crate) own: Own,
    pub(crate) field_scripts: bool,
    /// Wild Pokémon appear in tall grass: always on in a player's game; the test runs switch it off (no OPTION row).
    pub(crate) wild_encounters: bool,
    /// Field speed: 1, 2 or 4 (Z / left stick click cycles it; saved).
    pub(crate) game_speed: u8,
    /// The one-time "how to change it back" line after the first speed change (D-24).
    pub(crate) speed_hint: SpeedHint,
    /// Wild Pokémon walk in the grass (on, the default) or appear by classic random steps (off).
    pub(crate) roaming: bool,
    /// BATTLE STYLE (N-7): SET (true) never offers a change after a trainer's Pokémon faints; SHIFT
    /// (false, FireRed's default) does.
    pub(crate) battle_set: bool,
    /// The version whose line about the player's game files was shown (BL-2928 A3: once per version).
    pub(crate) import_line: String,
    /// 0.6.0's AUTOSAVE line, no longer read (AUTOSAVE is a rule, H-16): kept as it was in config.ini.
    pub(crate) autosave: bool,
    pub(crate) actor_scenes: bool,
    pub(crate) red_model: bool,
    pub(crate) character_animation: bool,
    pub(crate) trainer_models: bool,
    pub(crate) pokemon_models: bool,
    pub(crate) letsgo_scenery: bool,
    pub(crate) effects: bool,
    pub(crate) quick_start: bool,
    pub(crate) battle_3d: bool,
    pub(crate) letsgo_shading: bool,
    pub(crate) native_state: bool,
    pub(crate) battle_slice: bool,
    pub(crate) source_art: bool,
    pub(crate) music: bool,
    /// The two volume rows of OPTION SOUND, 0 to 10 (W-3, Z-6).
    pub(crate) music_volume: u8,
    pub(crate) sound_volume: u8,
    pub(crate) free_move: bool,
    pub(crate) diagonal: bool,
    pub(crate) third_person: bool,
    pub(crate) captured: bool,
    pub(crate) pitch: f32,
    pub(crate) orbit: bool,
    pub(crate) smooth: bool,
    pub(crate) angle: f32,
    pub(crate) menu: bool,
    pub(crate) reset_pending: bool,
    /// The launcher is open or closed this frame (BL-3014): the start menu and the Team screen stay shut.
    pub(crate) title: bool,
    /// Borderless fullscreen (display.rs).
    pub(crate) fullscreen: bool,
    /// The player hid the field text box with F1 / View. Not saved: every run starts with it shown.
    pub(crate) hud_hidden: bool,
    /// The fullscreen value config.ini holds. `--fullscreen` / `--windowed` change only
    /// `fullscreen` for that run, so saving another setting does not store the override.
    pub(crate) saved_fullscreen: bool,
    /// GPU PREPROCESSING (BL-3098, D-255): Bevy's GPU mesh preprocessing, `gpu_preprocessing=` in config.ini, on
    /// when the line is missing. Read once, before the window is made; a change takes effect at the next start.
    pub(crate) gpu_preprocessing: bool,
    /// The value config.ini held when the game started: OPTION says the change waits for the next start.
    pub(crate) gpu_preprocessing_at_start: bool,
    /// DENSE PARTICLES (0.11.0 L7, ML-9): fire, smoke, spray and sparks as GPU particles (dense.rs), `dense_particles=` in
    /// config.ini; a missing line is dense::DENSE_DEFAULT (decided by the frame-time counts, dense_smoke.rs).
    pub(crate) dense_particles: bool,
    pub(crate) path: PathBuf,
}
/// Whether this run uses GPU preprocessing (BL-3098, D-255): the player's setting, unless the hidden
/// `--no-gpu-preprocessing` switch (BL-3081's measurements) turns it off for this run.
pub(crate) fn gpu_preprocessing_on(setting: bool, hidden_off: bool) -> bool {
    setting && !hidden_off
}
/// This run's choice from the settings and the command line. It only reads the settings: the hidden switch is
/// never written back, and the game never changes the setting by itself (D-255).
pub(crate) fn gpu_preprocessing_for_run(p: &Preferences, args: &[String]) -> bool {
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
/// What one frame may upload of meshes and textures to the GPU (the soft limit of `RenderAssetBytesPerFrame`: an asset is never cut).
pub(crate) const RENDER_ASSET_BYTES_PER_FRAME: usize = 4 << 20;
pub(crate) struct CpuPreprocessingEverywhere(pub(crate) bool);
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
/// The next field speed after `speed`: 1x -> 2x -> 4x -> 1x.
/// A volume row's value from config.ini: 0 to 10, 10 (full) when the line is missing or not a number.
pub(crate) fn volume_line(ini: &str, key: &str) -> u8 {
    ini.lines().find_map(|l| l.strip_prefix(key)).and_then(|v| v.trim().parse::<u8>().ok()).map_or(10, |v| v.min(10))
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
pub(crate) fn player_is_held(script_running: bool, trainer_has_seen: bool, entering: bool, line_up: bool) -> bool {
    script_running || trainer_has_seen || (entering && !line_up)
}

pub(crate) fn next_game_speed(speed: u8) -> u8 {
    match speed {
        1 => 2,
        2 => 4,
        _ => 1,
    }
}

impl Preferences {
    pub(crate) fn load(path: PathBuf) -> Self {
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
            pitch: 0.42,
            orbit: !ini.contains("camera_rotation=0"),
            smooth: !ini.contains("smooth_movement=0"),
            angle: 0.,
            menu: false,
            reset_pending: false,
            title: false,
            fullscreen: ini.contains("fullscreen=1"),
            hud_hidden: false,
            saved_fullscreen: ini.contains("fullscreen=1"),
            gpu_preprocessing: !ini.contains("gpu_preprocessing=0"),
            gpu_preprocessing_at_start: !ini.contains("gpu_preprocessing=0"),
            dense_particles: dense::from_ini(&ini),
            path,
        }
    }
    /// Switch between windowed and borderless fullscreen, and remember it.
    pub(crate) fn toggle_fullscreen(&mut self) {
        self.fullscreen = !self.fullscreen;
        self.saved_fullscreen = self.fullscreen;
        self.save();
    }
    pub(crate) fn save(&self) {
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
        if let Err(e) = std::fs::write(&self.path, text) {
            eprintln!("Cannot save prototype settings: {e}");
        }
    }
}
#[derive(Resource)]
pub(crate) struct Capture {
    pub(crate) path: Option<String>,
    pub(crate) frame: u32,
    /// Seconds of real time before the picture (--capture-after), else frame 160.
    pub(crate) after: Option<f32>,
    /// The frame the picture was asked for.
    pub(crate) shot_frame: Option<u32>,
}
#[derive(Component)]
pub(crate) struct PlayerPart(pub(crate) Vec3);
#[derive(Component)]
pub(crate) struct SceneCamera;
#[derive(Component)]
pub(crate) struct Hud;
/// Coloured lines after the text box's text (the Team screen's slots: a fainted one is greyed).
#[derive(Component)]
pub(crate) struct HudLine(pub(crate) usize);
/// The field's text panel (presentation.rs): FireRed's dialogue box while a line is said, the game's own wide panel
/// for its hints, notices and errors (BL-3214).
#[derive(Component)]
pub(crate) struct TextPanel;
/// The text box's speaker chip and its name (presentation.rs).
#[derive(Component)]
pub(crate) struct SpeakerChip;
#[derive(Component)]
pub(crate) struct SpeakerText;
/// The text box's text colour, and the grey of a fainted Pokemon's line.
// The text box's ink (step L7: the parts' colours).
/// The colour behind the field (the sky where the dome does not reach); black in a cave (SF-10, letsgo_material::sky).
pub(crate) const FIELD_SKY: Color = Color::srgb(137. / 255., 201. / 255., 225. / 255.);
pub(crate) const HUD_TEXT: Color = ui_tokens::INK;
pub(crate) const HUD_GREY: Color = ui_tokens::INK_SOFT;
/// The corner badge shown while the game runs faster than 1x (D-24), and its text.
#[derive(Component)]
pub(crate) struct SpeedBadge;
#[derive(Component)]
pub(crate) struct SpeedBadgeText;
/// After the first game-speed change in a session, the text box says once how to change it back.
#[derive(Default, Clone, Copy)]
pub(crate) struct SpeedHint {
    pub(crate) given: bool,
    /// Seconds the line still shows.
    pub(crate) left: f32,
}
/// Whether the field text box is on screen this frame (hud() decides, battle_stage::hud_style applies).
#[derive(Resource)]
pub(crate) struct TextBoxShown(pub(crate) bool);
/// The text box always shows while it carries something to read or answer.
/// Y-8 (0.10.0 S-3): the game is played as its save says. Story: FireRed's scripts and the map's scenes run, and the
/// quick start gives nothing (Y-9). Free play: as before 0.10.0: the quick start's team; the scripts run only with
/// MAP SCENES on (ADVANCED), which needs them. Set when a game starts or loads; the two switches are not in OPTION.
/// The player's own switches that a way of playing overrides while it is played: MAP SCENES, and the scripts and
/// quick start values the file holds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Own {
    pub(crate) scenes: bool,
    pub(crate) scripts: bool,
    pub(crate) quick_start: bool,
}

/// How a game is played is read from its save (Y-8), into the values used while playing, never into the player's own
/// switches: a Story game has FireRed's scripts and the map's scenes and no quick start; a Free play game has the quick
/// start, and the scripts and scenes as the player's MAP SCENES says (as before 0.10.0). OPTION shows the rows the way
/// of playing obeys (point 2: MAP SCENES only in Free play).
pub(crate) fn follow_play(p: &mut Preferences, play: firered_native_prototype::core::Play) {
    let story = play == firered_native_prototype::core::Play::Story;
    (p.field_scripts, p.actor_scenes, p.quick_start) = if story { (true, true, false) } else { (p.own.scenes, p.own.scenes, true) };
    option_screen::set_story(story);
}

/// The box is up only while there is something in it: a line, a notice, a hint. A running script that walks the player or
/// waits for an effect has none up (FireRed's closemessage and the message box exist only while a message is printed).
pub(crate) fn text_box_needed(p: &Preferences, s: &Simulation, session: &persistence::Session, _field: &field_screen::Field) -> bool {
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
pub(crate) fn field_free(p: &Preferences, s: &Simulation, session: &persistence::Session, field: &field_screen::Field) -> bool {
    !field.active() && !text_box_needed(p, s, session, field)
}
impl Simulation {
    /// Moves the player to another place (BL-2926): map, tile, facing and height. A movement in
    /// progress is cancelled, the free-movement position is rebuilt from the tile (a whiteout that
    /// set only the tile left free movement on the old map, where every step was blocked), and the
    /// screen cuts to the new place instead of sliding there. Every way to another place goes through
    /// here (BL-2935): doors and stairs, scripted warps, whiteout, I'm stuck and loading a save.
    pub(crate) fn place(&mut self, map: &str, cell: Cell, facing: Option<Cell>) {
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
/// Command-line flags that make a run a test run: silent, with test settings (every `--battle...` flag
/// is one too). Keep every test mode here: `test_run` decides from this list alone.
pub(crate) const TEST_FLAGS: [&str; 32] = [
    "--capture", "--pad-smoke", "--motion-probe", "--grass-smoke", "--roam-smoke", "--model-sheet",
    "--model-load-probe", "--look-sheet", "--style-sheet", "--bot", "--smoke", "--diagonal-smoke", "--free-smoke",
    "--field-smoke", "--scene-smoke", "--team-smoke", "--service-smoke", "--shop-smoke", "--battle-flow-smoke", "--launcher-smoke",
    "--story-smoke", "--choice-smoke", "--bill-smoke", "--own-smoke", "--pc-smoke", "--exhibit-smoke", "--ride-smoke", "--slot-smoke", "--dense-smoke", "--stutter-smoke", gpu_watch::FORCE,
    // The state-maker (state_maker.rs): no window, never the player's settings. Its other words (--out, --from, --skipped-leg, --bug) only
    // ever come with it, so they are not test flags of their own.
    "--make-state",
];

/// A test run (TEST_FLAGS, or any `--battle...` flag): silent, never the player's settings.
pub(crate) fn test_run(args: &[String]) -> bool {
    args.iter().any(|a| TEST_FLAGS.contains(&a.as_str()) || a.starts_with("--battle"))
}

/// The height the player is drawn at: the ground the map draws at his place and what lifts him there (a jump's arc,
/// free movement's own height). The one answer for a played step, a grid step and a script's step.
pub(crate) fn drawn_y(scenery: Option<&models::Scenery>, on: bool, map: &str, x: f32, z: f32, rise: f32) -> f32 {
    rise + scenery.map_or(0., |s| s.ground(on, map, x, z))
}
pub(crate) fn cell_position(p: Cell) -> Vec3 {
    Vec3::new(p.0 as f32, 0., p.1 as f32)
}
pub(crate) fn input(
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
    (mut title_screen, mut welcome, fame, picker): (ResMut<launcher::Launcher>, ResMut<welcome_screen::WelcomeScreen>, Res<fame_screen::FameScreen>, Res<ride_field::SelectPicker>),
) {
    // The launcher's choice (BL-3014 T2): a save to play, a new game, or quit. Done here, where the world is.
    if let Some(launcher::Act::Title { save }) = title_screen.pending {
        // RETURN TO TITLE (H-13): FireRed's YES saves first; then the launcher, its cards read again.
        title_screen.pending = None;
        if save && field_screen::may_save(&field, &s.game, battle.active, director.returning()) {
            let line = session.save_now(&s.game).unwrap_or_else(|e| format!("Could not save: {e}"));
            session.notice = Some((line, 4.));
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
            Err(e) => session.notice = Some((format!("Could not save: {e}"), 4.)),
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
            launcher::Act::New(play) => {
                // H-7: overwrites nothing now. The new game's first autosave replaces the AUTOSAVE; where that
                // held a game no SAVE has, the launcher asked first (V3-4). SAVE proposes the first empty save.
                let empty = (1..=files::MANUAL).find(|n| !files::path(&base, files::Slot::Manual(*n)).exists()).unwrap_or(1);
                // V-8 (0.9.0 C-2): every new game, Story or Free play, begins where FireRed's does, in the player's
                // room upstairs, as the intro import says (Session::begin).
                *session = persistence::Session::begin(files::path(&base, files::Slot::Manual(empty)), &mut s.game, &world, play, welcome.intro());
                // S-3: a Story game begins with Oak's welcome, which names the player and the rival. One player
                // model so far: no BOY or GIRL (Y-7). Its draw is FireRed's Random() for an empty player name.
                if play == firered_native_prototype::core::Play::Story {
                    welcome.open(false, session.state.rng.next16());
                }
            }
        }
        if !matches!(act, launcher::Act::Quit | launcher::Act::Title { .. } | launcher::Act::Leave { .. }) {
            // Y-8: the game is played as its save says, Story or Free play.
            follow_play(&mut p, session.state.play());
            field.reset_world(&mut s);
            *field = field_screen::Field::new(session.state.rng.next16());
            battle.active = false;
            s.free = firered_native_prototype::free::Controller::new(&s.game);
            s.free_vector = [0., 0.];
            let (map, cell, facing) = (s.game.map.clone(), s.game.position, s.game.facing);
            s.place(&map, cell, Some(facing));
            s.dirty = true;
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
    // the world stands still (D-40, BL-2977, BL-2979).
    if team.blocks_field() || menu.blocks_field() || bag.blocks_field() || card.blocks_field() || town_map.blocks_field() || dex.blocks_field() || evo.blocks_field() || boxes.blocks_field() || fame.blocks_field() || report_screen.blocks_field() || hall_of_fame.blocks_field() || picker.blocks_field() {
        s.controls = Input::default();
        s.free_vector = [0., 0.];
        return;
    }
    // No panel opens from a battle's start until its buttons are up (BL-3233: the opening never freezes over one).
    if keys.just_pressed(KeyCode::Tab) && !director.opening() {
        p.menu = !p.menu;
        p.reset_pending = false;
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
            Err(line) => session.notice = Some((line, 4.)),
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
    // of its own yet, SAVE's menu opens. A test run's own file is saved as before.
    if keys.just_pressed(KeyCode::F5) && !p.menu && field_screen::may_save(&field, &s.game, battle.active, director.returning()) {
        if start_menu::quick_save_direct(&session) {
            let line = session.save_now(&s.game).unwrap_or_else(|e| format!("Could not save: {e}"));
            session.notice = Some((line, 4.));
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
        // MAP SCENES, the player's own switch: a Free play game follows it at once (the scenes need FireRed's scripts).
        // A Story game does not show the row and does not obey it (#110's read, point 2).
        if pick == Some(KeyCode::KeyM) && session.state.play() == firered_native_prototype::core::Play::Free {
            p.own.scenes = !p.own.scenes;
            (p.actor_scenes, p.field_scripts) = (p.own.scenes, p.own.scenes);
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
            let (map, cell) = s.world.respawn(session.state.respawn);
            let home = map == "home";
            s.place(&map, cell, (!home).then_some(Cell(0, -1)));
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
            p.pitch = 0.42;
        }
    }
    if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) {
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
        p.third_person && p.diagonal,
    );
    s.game.allow_diagonal = p.third_person && p.diagonal;
    s.controls.run = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
}
