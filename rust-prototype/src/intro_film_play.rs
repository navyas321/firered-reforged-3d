//! FireRed's intro film as it plays (D-1662, D-1669; its numbers: intro_film.rs): ahead of the launcher at every start of the game, and again
//! when the launcher is left alone; any key or button skips it. Its clock is real time, never the game speed's.

use super::{battle_screen::Screen, launcher::Launcher, ui_tokens as t};
use bevy::prelude::*;
use firered_native_prototype::intro_film as numbers;

#[derive(Resource, Default)]
pub(super) struct Film {
    /// This run may show the film: a player's, never a test's.
    pub allowed: bool,
    /// It starts at the loading screen's lift.
    pub pending: bool,
    pub playing: bool,
    pub seconds: f64,
    /// How long the launcher's first page has been left alone.
    pub idle: f64,
    /// `--film-stills <folder> <frames>`: a picture of the window at each frame, then the game ends; no press skips that film.
    pub stills: Option<Stills>,
}

pub(super) struct Stills {
    pub dir: std::path::PathBuf,
    pub left: Vec<u32>,
    /// Frames of the window drawn since the last picture was asked for: the file is written in them.
    pub since: u32,
}

/// Takes `--film-stills`' pictures as the film reaches them.
pub(super) fn stills(mut c: Commands, mut film: ResMut<Film>, mut exit: MessageWriter<AppExit>) {
    let frame = film.frame();
    let Some(s) = film.stills.as_mut() else { return };
    if let Some(at) = frame.and_then(|f| numbers::still_due(&mut s.left, f)) {
        let path = s.dir.join(format!("film-{at}.png"));
        c.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(path));
        s.since = 0;
    } else if s.left.is_empty() {
        s.since += 1;
        if s.since == 120 {
            exit.write(AppExit::Success);
        }
    }
}

impl Film {
    /// The film's frame, at FireRed's 60 a second; None while none plays.
    pub fn frame(&self) -> Option<u32> {
        self.playing.then(|| (self.seconds * 60.) as u32)
    }
    fn start(&mut self, launcher: &mut Launcher) {
        (self.playing, self.seconds, self.idle) = (true, 0., 0.);
        launcher.film_on();
    }
}

pub(super) fn drive(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    pads: Query<&Gamepad>,
    mut moved: MessageReader<bevy::window::CursorMoved>,
    gate: Option<Res<super::title_gate::TitleGate>>,
    mut film: ResMut<Film>,
    mut launcher: ResMut<Launcher>,
) {
    let moving = moved.read().count() > 0;
    if !film.allowed || !super::title_gate::allows(gate.as_deref()) {
        return;
    }
    if std::mem::take(&mut film.pending) {
        film.start(&mut launcher);
        return;
    }
    let pad = pads.iter().any(|p| p.get_just_pressed().next().is_some());
    let pressed = pad || keys.get_just_pressed().next().is_some() || buttons.get_just_pressed().next().is_some();
    let pressed = pressed && film.stills.is_none();
    if film.playing {
        film.seconds += time.delta_secs_f64();
        if pressed || film.frame().is_some_and(|f| f >= numbers::LENGTH) {
            (film.playing, film.idle) = (false, 0.);
            launcher.film_over();
        }
        return;
    }
    if !launcher.on_entries() || pressed || moving {
        film.idle = 0.;
        return;
    }
    film.idle += time.delta_secs_f64();
    if numbers::replay_due((film.idle * 60.) as u32) {
        film.start(&mut launcher);
    }
}

/// The README's notice: card 1, where FireRed has its copyright screen.
const NOTICE: &str = "This is an unofficial fan project and is not for sale. Pokémon is © Nintendo / Creatures Inc. / Game Freak / The Pokémon Company. This project is not affiliated with or endorsed by them. No copyrighted game files are included.";
/// Small lights drawn at once, at the most.
const LIGHTS: usize = 24;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Root,
    Ground,
    Notice,
    NameBox,
    Name,
    Flame,
    Sub,
    Star,
    Light(usize),
    Bar(bool),
    White,
    Black,
    /// Without a stage: the two flat pictures.
    Flat(usize),
}

/// The flat cards of shots 1 to 5, over the hidden launcher and under the loading screen; the bars stay to the end.
pub(super) fn cards(
    mut c: Commands,
    film: Res<Film>,
    screen: Res<Screen>,
    server: Res<AssetServer>,
    fonts: Option<Res<t::Fonts>>,
    mut images: ResMut<Assets<Image>>,
    mut parts: Query<(Entity, &Part, &mut Node, Option<&mut BackgroundColor>, Option<&mut TextColor>, Option<&mut ImageNode>)>,
) {
    let Some(frame) = film.frame() else {
        for (e, part, ..) in &parts {
            if *part == Part::Root {
                c.entity(e).despawn();
            }
        }
        return;
    };
    if parts.is_empty() {
        let Some(fonts) = fonts else { return };
        let glow = images.add(super::evolution_screen::glow_image(64, 1.6));
        let full = Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() };
        let centre = Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: px(14.), ..full.clone() };
        let at = Node { position_type: PositionType::Absolute, ..default() };
        c.spawn((Part::Root, full.clone(), GlobalZIndex(t::MENU_Z + 200))).with_children(|p| {
            p.spawn((Part::Ground, full.clone(), BackgroundColor(Color::BLACK)));
            p.spawn((Part::Light(usize::MAX), Node { display: Display::None, ..at.clone() }, ImageNode::new(glow.clone())));
            for i in 0..LIGHTS {
                p.spawn((Part::Light(i), Node { display: Display::None, ..at.clone() }, ImageNode::new(glow.clone())));
            }
            p.spawn((Part::Star, Node { display: Display::None, ..at.clone() }, ImageNode::new(glow.clone())));
            p.spawn((Part::NameBox, centre.clone())).with_children(|p| {
                p.spawn((Part::Name, Node::default(), Text::new("FIRERED"), fonts.font(t::CLOSING_NAME), TextColor(t::FLAME_2)));
                p.spawn((Part::Flame, Node { width: px(t::CLOSING_LINE_W), height: px(t::CLOSING_LINE_H), ..default() }, BackgroundColor(t::FLAME)));
                p.spawn((Part::Sub, Node::default(), Text::new("R E F O R G E D   3 D"), fonts.font(t::CLOSING_SUB), TextColor(t::PAPER)));
            });
            p.spawn(centre).with_children(|p| {
                p.spawn((Part::Notice, Node { max_width: percent(60.), ..default() }, Text::new(NOTICE), TextLayout::new_with_justify(bevy::text::Justify::Center), fonts.font(t::CLOSING_SUB), TextColor(t::PAPER)));
            });
            // Where there is no stage, FireRed's own two battle pictures, as Setup made them from the player's file.
            for (i, name, foe) in [(0, "gengar", false), (1, "nidorino", true)] {
                p.spawn((Part::Flat(i), Node { display: Display::None, ..at.clone() }, ImageNode::new(server.load(super::battle_screen::sprite_path(name, foe)))));
            }
            p.spawn((Part::White, full.clone(), BackgroundColor(Color::NONE)));
            p.spawn((Part::Black, full.clone(), BackgroundColor(Color::NONE)));
            for top in [true, false] {
                let mut bar = Node { position_type: PositionType::Absolute, width: percent(100.), ..default() };
                if top {
                    bar.top = px(0.);
                } else {
                    bar.bottom = px(0.);
                }
                p.spawn((Part::Bar(top), bar, BackgroundColor(Color::BLACK)));
            }
        });
        return;
    }
    let (name, lights) = (numbers::name_alpha(frame), numbers::sparkles(frame));
    let star = (frame >= numbers::start_of(3)).then(|| numbers::star(frame - numbers::start_of(3))).flatten();
    // A light's middle at FireRed's (x, y), `size` of its 240 across.
    let place = |node: &mut Node, spot: Option<(f32, f32)>, size: f32| match spot {
        Some((x, y)) => {
            node.display = Display::Flex;
            (node.width, node.height) = (percent(size / 2.4), percent(size / 1.6));
            (node.left, node.top) = (percent((x - size / 2.) / 2.4), percent((y - size / 2.) / 1.6));
        }
        None => node.display = Display::None,
    };
    let faded = |colour: Color, a: f32| colour.with_alpha(a);
    for (_, part, mut node, ground, text, image) in &mut parts {
        match *part {
            // (the ground stays where no fight is drawn over it)
            Part::Ground => node.display = if screen.film.is_none() { Display::Flex } else { Display::None },
            Part::Flat(i) => {
                let (slid, (toward, up)) = (numbers::slid(frame), numbers::nidorino_off(frame));
                let spot = if i == 0 { (72. + slid.0, 96.) } else { (168. + slid.1 - toward, 72. - up) };
                place(&mut node, (screen.film.is_none() && frame >= numbers::start_of(7)).then_some(spot), 64.);
            }
            Part::Notice => {
                if let Some(mut colour) = text {
                    colour.0 = faded(t::PAPER, numbers::notice_alpha(frame));
                }
            }
            Part::Name | Part::Sub => {
                if let Some(mut colour) = text {
                    colour.0 = faded(if *part == Part::Name { t::FLAME_2 } else { t::PAPER }, name);
                }
            }
            Part::Flame => {
                if let Some(mut colour) = ground {
                    colour.0 = faded(t::FLAME, name);
                }
            }
            Part::Star => place(&mut node, star, 16.),
            Part::Light(i) => {
                let light = lights.get(i);
                place(&mut node, light.map(|l| (l.0, l.1)), 6.);
                if let (Some(mut image), Some(l)) = (image, light) {
                    image.color = Color::WHITE.with_alpha(l.2);
                }
            }
            Part::Bar(_) => node.height = percent(numbers::bar(frame) * 100.),
            Part::White => {
                if let Some(mut colour) = ground {
                    colour.0 = Color::WHITE.with_alpha(numbers::white(frame));
                }
            }
            Part::Black => {
                if let Some(mut colour) = ground {
                    colour.0 = Color::BLACK.with_alpha(numbers::black(frame));
                }
            }
            Part::Root | Part::NameBox => {}
        }
    }
}

/// Shot 6 on: a real battle of GENGAR and NIDORINO on the stage, made with an RNG of its own; the session is only read.
fn start_fight(screen: &mut Screen, session: &super::persistence::Session) -> Result<(), String> {
    screen.follow_rules(session.state.rules().split);
    let mut rng = firered_native_prototype::core::Rng { state: 0x0005_EED5, calls: 0 };
    let mut mon = |name: &str| {
        let id = session.data.id(&format!("SPECIES_{name}"))?;
        let mon = firered_native_prototype::core::Pokemon::create(&session.data, &mut rng, id, 30, 32, None, firered_native_prototype::core::OtId::Player, 0)?;
        firered_native_prototype::battle::Mon::from_pokemon(&screen.data, &session.data, &mon)
    };
    let (gengar, nidorino) = (mon("GENGAR")?, mon("NIDORINO")?);
    screen.battle = firered_native_prototype::battle::Battle::wild(&screen.data, gengar, nidorino, 255, 1);
    screen.battle.begin()?;
    screen.opening = Vec::new();
    screen.trainer_graphics = None;
    screen.trainer_pic = None;
    screen.foe_people.clear();
    screen.integrated = true;
    screen.team = None;
    screen.switch_to = None;
    screen.bag = None;
    screen.demo = None;
    screen.lesson = None;
    screen.learn.clear();
    screen.evolve_after.clear();
    screen.active = true;
    Ok(())
}

/// The fight of shots 6 to 14: started, moved on FireRed's own paths, and taken away with the film.
pub(super) fn fight(
    film: Res<Film>,
    mut screen: ResMut<Screen>,
    mut director: ResMut<super::battle_director::Director>,
    session: Res<super::persistence::Session>,
    p: Res<super::Preferences>,
    stages: Res<super::battle_stage::Stages>,
    catalog: Option<Res<super::models::Catalog>>,
    mut sound: Option<ResMut<super::sound_device::SoundPlayer>>,
    mut before: Local<u32>,
    mut c: Commands,
    camera: Query<Entity, With<super::SceneCamera>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut sky: Local<Option<(Entity, Handle<StandardMaterial>)>>,
) {
    // Without a stage no battle plays: the cry is the one thing of it left to sound.
    let now = film.frame().unwrap_or(0);
    let cry = numbers::cue_frame(numbers::Cue::Cry);
    if screen.film.is_none() && (*before..now).contains(&cry) {
        if let (Some(sound), Ok(species)) = (sound.as_mut(), session.data.id("SPECIES_NIDORINO")) {
            sound.sounds.cry(species, firered_native_prototype::sound::CryMode::Doubles, 63);
        }
    }
    *before = now;
    let Some(frame) = film.frame().filter(|&f| f >= numbers::start_of(6)) else {
        if screen.film.is_some() {
            (screen.film, screen.active) = (None, false);
        }
        if let Some((panel, _)) = sky.take() {
            c.entity(panel).despawn();
        }
        return;
    };
    if screen.film.is_none() {
        if screen.active || !super::battle_stage::enabled(&p, &stages) {
            return;
        }
        if let Err(e) = start_fight(&mut screen, &session) {
            eprintln!("[intro-film] no fight: {e}");
            return;
        }
    }
    screen.film = Some(frame);
    // The white sky of the leap: a panel behind everything the stage holds, square to the camera.
    if sky.is_none() {
        if let Ok(eye) = camera.single() {
            let material = materials.add(StandardMaterial { base_color: Color::NONE, unlit: true, fog_enabled: false, alpha_mode: AlphaMode::Blend, ..default() });
            let panel = c.spawn((Mesh3d(meshes.add(Rectangle::new(80., 50.))), MeshMaterial3d(material.clone()), Transform::from_xyz(0., 0., -30.), ChildOf(eye))).id();
            *sky = Some((panel, material));
        }
    }
    if let Some(mut material) = sky.as_ref().and_then(|(_, m)| materials.get_mut(m)) {
        material.base_color = Color::WHITE.with_alpha(numbers::behind_white(frame));
    }
    let Some(catalog) = catalog else { return };
    // FireRed's offsets are pixels of a 64 px sprite: n px is n/64 of the Pokemon's own height.
    let px = |b: usize| {
        let key = director.player.kind_on(b, director.directing(), &screen.battle);
        if catalog.has(&key) { catalog.height(&key) / 64. } else { 1. / 64. }
    };
    let (own, foe) = (px(0), px(1));
    let (slid, (toward, up)) = (numbers::slid(frame), numbers::nidorino_off(frame));
    director.player.slide[0] = Vec3::new(slid.0 * own, 0., 0.);
    director.player.slide[1] = Vec3::new(slid.1 * foe, 0., 0.);
    director.player.body[1] = Vec3::new(0., up * foe, toward * foe);
    director.player.body[0] = Vec3::new(0., numbers::bob(frame) * own, 0.);
    // (the leap's own path is the body's: the look's lunge does not add to it)
    director.player.lunge[1] = 0.;
    director.player.running = [slid.0 != 0., slid.1 != 0., false, false];
}

/// The clump of grass that crosses the lens and the dust where NIDORINO slides: made here, taken away with the film.
pub(super) fn bits(
    film: Res<Film>,
    screen: Res<Screen>,
    director: Res<super::battle_director::Director>,
    mut c: Commands,
    camera: Query<Entity, With<super::SceneCamera>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut made: Local<Option<(Entity, Vec<(Entity, Handle<StandardMaterial>)>)>>,
    server: Res<AssetServer>,
    files: Res<Assets<bevy::gltf::Gltf>>,
    parts_of: Res<Assets<bevy::gltf::GltfMesh>>,
    mut clump: Local<Option<(Handle<bevy::gltf::Gltf>, bool)>>,
    mut parts: Query<(&mut Transform, &mut Visibility)>,
) {
    let (Some(frame), Some(_)) = (film.frame(), screen.film) else {
        *clump = None;
        if let Some((tuft, puffs)) = made.take() {
            c.entity(tuft).despawn();
            for (e, _) in puffs {
                c.entity(e).despawn();
            }
        }
        return;
    };
    if made.is_none() {
        let Ok(eye) = camera.single() else { return };
        let tuft = c.spawn((Transform::default(), Visibility::Hidden, ChildOf(eye))).id();
        let ball = meshes.add(Sphere::new(0.5));
        let puffs = (0..14)
            .map(|_| {
                let material = materials.add(StandardMaterial { base_color: Color::NONE, unlit: true, fog_enabled: false, alpha_mode: AlphaMode::Blend, ..default() });
                (c.spawn((Mesh3d(ball.clone()), MeshMaterial3d(material.clone()), Transform::default(), Visibility::Hidden)).id(), material)
            })
            .collect();
        *made = Some((tuft, puffs));
        return;
    }
    let Some((tuft, puffs)) = made.as_ref() else { return };
    // The clump is the arena's own tuft, hung on once its file is read.
    match clump.as_ref() {
        None => *clump = Some((server.load("letsgo/battle/btl_N_grass.glb"), false)),
        Some((file, false)) => {
            let piece = files.get(file).and_then(|f| f.named_meshes.get(numbers::TUFT_MESH)).and_then(|m| parts_of.get(m)).and_then(|m| m.primitives.first());
            if let Some((mesh, material)) = piece.and_then(|p| Some((p.mesh.clone(), p.material.as_ref()?))) {
                if let Some(skin) = materials.get(material).cloned() {
                    let (scale, at) = numbers::tuft_fit(numbers::TUFT_BOX.0, numbers::TUFT_BOX.1);
                    let skin = materials.add(StandardMaterial { unlit: true, fog_enabled: false, cull_mode: None, ..skin });
                    c.spawn((Mesh3d(mesh), MeshMaterial3d(skin), Transform::from_translation(at.into()).with_scale(Vec3::splat(scale)), ChildOf(*tuft)));
                    let file = file.clone();
                    *clump = Some((file, true));
                }
            }
        }
        Some(_) => {}
    }
    if let Ok((mut at, mut seen)) = parts.get_mut(*tuft) {
        let x = numbers::tuft(frame);
        *seen = if x.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        at.translation = Vec3::new(x.unwrap_or(0.) * 0.9, -0.3, -1.2);
    }
    // The dust stands where NIDORINO slides: at its feet on the stage.
    let feet = super::battle_stage::Layout::of(&screen).battler(1) + director.player.slide[1];
    let feet = Vec3::new(feet.x, feet.y, feet.z + director.player.body[1].z);
    let alive = numbers::puffs(frame);
    for (k, (e, material)) in puffs.iter().enumerate() {
        let Ok((mut at, mut seen)) = parts.get_mut(*e) else { continue };
        let piece = alive.iter().find(|p| p.0 == k as u32).and_then(|p| firered_native_prototype::field_fx::piece(firered_native_prototype::field_fx::Kind::Dust, p.0, 14, p.1));
        match piece {
            Some(piece) => {
                *seen = Visibility::Inherited;
                // (a puff stays near the feet: the field's ring is as wide as a rock's)
                *at = Transform::from_translation(feet + Vec3::from(piece.offset) * 0.45).with_scale(Vec3::splat(piece.size));
                if let Some(m) = materials.get_mut(material) {
                    m.base_color = Color::srgba(piece.colour[0], piece.colour[1], piece.colour[2], piece.alpha);
                }
            }
            None => *seen = Visibility::Hidden,
        }
    }
}

#[cfg(test)]
mod first_start_tests {
    use super::*;

    fn run(film: Film, launcher: Launcher, key: Option<KeyCode>, seconds: f32) -> App {
        let mut app = App::new();
        let mut time = Time::<Real>::default();
        time.advance_by(std::time::Duration::from_secs_f32(seconds));
        let mut keys = ButtonInput::<KeyCode>::default();
        if let Some(key) = key { keys.press(key); }
        app.insert_resource(time).insert_resource(keys).init_resource::<ButtonInput<MouseButton>>().insert_resource(film).insert_resource(launcher)
            .add_message::<bevy::window::CursorMoved>().add_systems(Update, drive);
        app.update();
        app
    }

    #[test]
    fn the_film_plays_at_the_first_start_as_the_loading_screen_lifts() {
        let app = run(Film { allowed: true, pending: true, ..Default::default() }, Launcher::default(), None, 0.);
        assert!(app.world().resource::<Film>().frame().is_some());
    }

    #[test]
    fn any_button_skips_the_film() {
        let app = run(Film { allowed: true, playing: true, seconds: 3., ..Default::default() }, Launcher::default(), Some(KeyCode::KeyQ), 0.016);
        assert!(app.world().resource::<Film>().frame().is_none());
    }

    #[test]
    fn the_launcher_left_alone_for_45_seconds_plays_the_film_again() {
        let mut launcher = Launcher::default();
        launcher.open = true;
        let app = run(Film { allowed: true, idle: 44.99, ..Default::default() }, launcher, None, 0.05);
        assert!(app.world().resource::<Film>().frame().is_some());
    }
}
