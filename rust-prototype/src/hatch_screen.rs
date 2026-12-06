//! The egg's hatching scene (BR-8), FireRed's own order (src/egg_hatch.c): the screen fades in on the egg; it wobbles three times with
//! SE_BALL at the beats, shell pieces flying at the first and third; stands still; the screen goes white (SE_EGG_HATCH, more pieces) and
//! the Pokemon stands where the egg was, rising a little as the white drains; its cry, MUS_EVOLVED and "X hatched from the EGG!"; then
//! "Would you like to nickname the newly hatched X?" with YES and NO, and the naming screen. The times, the shards and the Pokemon the egg
//! becomes are `hatch.rs`; this file draws them. The egg is a smooth egg mesh painted with FireRed's own egg colours (the imported
//! palette): a pale shell with green spots. The shell pieces are small pieces of that shell, thrown by FireRed's own table and gravity.
//!
//! The scene's state lives in `Evolution::hatch` (one scene at a time: the field waits, the music reads `Evolution::theme`). The script's
//! `special EggHatch` starts it (field_screen.rs); the Pokemon is made when the scene starts, as FireRed makes it before the first frame.
use super::evolution_screen::{self, Evolution};
use super::name_entry::{Entry, Outcome, POKEMON_NAME_MAX};
use super::persistence::Session;
use super::sound_device::SoundPlayer;
use super::ui_icons::Icons;
use super::ui_parts::{self as parts, Kit, ListView};
use super::ui_tokens::{self as t, Accent, Fonts};
use bevy::camera::{RenderTarget, visibility::RenderLayers};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::window::PrimaryWindow;
use firered_native_prototype::hatch::{self, Cue, Shard, SHARDS};
use firered_native_prototype::sound::CryMode;

/// Where the hatch stage stands (a place of its own, far from every map and from the evolution stage), on the stage's render layer.
const AT: Vec3 = Vec3::new(6000., 0., 8000.);
const SLOT: usize = 16;
/// One GBA pixel in metres: the 240 x 160 screen is 2.4 m by 1.6 m, the egg (FireRed's 32 pixels) about a third of a metre.
const PX: f32 = 0.01;
/// The camera: 45 degrees up and down, far enough that 160 pixels fill the picture's height.
const DISTANCE: f32 = 0.8 / 0.414_213_57;
/// Where the Pokemon stands (the egg's middle, 75 pixels down, and its height as fitted).
const MON_HEIGHT: f32 = 0.5;
const MON_FEET: f32 = -0.25;
/// MUS_EVOLUTION comes in 60 frames after the intro (the task's frame count at its state 1).
const SONG_AT: u32 = 60;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Step {
    /// The frames of the scene.
    Scene,
    /// "X hatched from the EGG!" until A.
    Hatched,
    /// "Would you like to nickname the newly hatched X?" with YES and NO (the cursor: 0 YES, 1 NO).
    Ask(usize),
    /// The naming screen.
    Name(Entry),
}

/// One shell piece flying: its flight and where it began.
#[derive(Clone, Copy, Debug)]
pub(super) struct Flying {
    pub shard: Shard,
}

#[derive(Clone, Debug)]
pub(super) struct HatchRun {
    pub slot: usize,
    pub species: u16,
    /// The kind's name (the Pokemon's nickname while it has none).
    pub name: String,
    /// Seconds of the scene so far, and the frame whose cues have been done (None before the first).
    pub secs: f32,
    pub done_frame: Option<u32>,
    pub step: Step,
    pub shards: Vec<Flying>,
    /// How many shell pieces have been thrown (the table's index of the next), and the draw of which piece each one is.
    pub thrown: usize,
    pub draw: u32,
    pub intro: bool,
    pub fanfare_waits: bool,
}

impl HatchRun {
    /// A scene for the egg in party slot `slot`, which has just become `species` (`hatch::hatch`).
    pub fn new(slot: usize, species: u16, name: String, seed: u32) -> Self {
        Self { slot, species, name, secs: 0., done_frame: None, step: Step::Scene, shards: Vec::new(), thrown: 0, draw: seed | 1, intro: false, fanfare_waits: false }
    }

    /// The scene's frame now.
    pub fn frame(&self) -> u32 {
        (self.secs * 60.) as u32
    }

    /// The song the scene wants (music.rs): silence while the intro plays, FireRed's evolution song from its frame 60 until the egg is
    /// gone, and silence again (the music stops when the Pokemon comes, before its cry and the fanfare).
    pub fn theme(&self) -> &'static str {
        if self.step == Step::Scene && self.frame() >= SONG_AT && self.frame() < hatch::starts().burst { "song-264" } else { super::music::NO_SONG }
    }

    /// The next pseudo-random number for a shell piece (Random() % 4's stand-in: a linear generator; the picture of a piece only).
    fn next_piece(&mut self) -> u8 {
        self.draw = self.draw.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        ((self.draw >> 16) % 4) as u8
    }

    /// The nickname line and the one the Pokemon comes with.
    pub fn line(&self, data: &firered_native_prototype::core::Data) -> String {
        let text = |key: &str, fallback: &str| data.text.item_words.get(key).cloned().unwrap_or_else(|| fallback.to_string());
        match &self.step {
            Step::Scene => String::new(),
            Step::Hatched => text("gText_HatchedFromEgg", "{STR_VAR_1} hatched from the EGG!").replace("{STR_VAR_1}", &self.name),
            Step::Ask(_) | Step::Name(_) => text("gText_NickHatchPrompt", "Would you like to nickname the newly\nhatched {STR_VAR_1}?").replace("{STR_VAR_1}", &self.name),
        }
    }

    /// One frame of the scene's own part: the cues of each frame passed, the shell pieces' flight. True when the scene is over.
    pub fn tick(&mut self, sound: &mut SoundPlayer, dt: f32) -> bool {
        self.secs += dt.min(0.1);
        let now = self.frame().min(hatch::starts().end);
        let from = self.done_frame.map_or(0, |f| f + 1);
        for frame in from..=now {
            if frame == 1 && !self.intro {
                self.intro = true;
                // MUS_EVOLUTION_INTRO at the task's first frame (egg_hatch.c CB2_LoadEggHatch / Task_EggHatch state 1).
                if let Some(n) = firered_native_prototype::sound::song_number("MUS_EVOLUTION_INTRO") {
                    sound.sounds.effect_number(n);
                }
            }
            for cue in hatch::cues(frame) {
                match cue {
                    Cue::Ball => sound.sounds.effect("SE_BALL"),
                    Cue::Hatch => sound.sounds.effect("SE_EGG_HATCH"),
                    Cue::Shards(n) => {
                        for _ in 0..n {
                            let piece = self.next_piece();
                            let shard = Shard::new(self.thrown, piece);
                            self.thrown += 1;
                            self.shards.push(Flying { shard });
                        }
                    }
                }
            }
            for f in &mut self.shards {
                f.shard.step();
            }
            self.done_frame = Some(frame);
        }
        now >= hatch::starts().end
    }

    /// One frame of the scene's whole run. `a` is a new press of A or B, `presses` the naming screen's, `up` and `down` the cursor's. Returns
    /// the nickname's answer once it is over: Some(None) for none, Some(Some(name)) for one. The Pokemon's cry and fanfare are made here.
    pub fn advance(&mut self, sound: &mut SoundPlayer, dt: f32, input: &Input) -> Option<Option<String>> {
        match &mut self.step {
            Step::Scene => {
                if self.tick(sound, dt) {
                    // The music stops as the Pokemon is shown; then its cry, then MUS_EVOLVED with the line (egg_hatch.c EGG_HATCH_STATE).
                    sound.sounds.stop_effect("MUS_EVOLUTION_INTRO");
                    sound.sounds.cry(self.species, CryMode::Normal, 0);
                    self.fanfare_waits = true;
                    self.step = Step::Hatched;
                }
            }
            Step::Hatched => {
                if input.ok || input.back {
                    // The fanfare is always heard: a button before the cry was over plays it now.
                    if std::mem::take(&mut self.fanfare_waits) {
                        sound.sounds.hook("evolved");
                    }
                    self.step = Step::Ask(0);
                }
            }
            Step::Ask(cursor) => {
                if input.up || input.down {
                    *cursor = usize::from(input.down);
                } else if input.ok {
                    if *cursor == 0 {
                        self.step = Step::Name(Entry::new("", POKEMON_NAME_MAX));
                    } else {
                        return Some(None);
                    }
                } else if input.back {
                    return Some(None);
                }
            }
            Step::Name(entry) => {
                for press in &input.presses {
                    match entry.press(*press) {
                        Outcome::Open => {}
                        Outcome::Done(name) => return Some(name.and_then(|n| nickname(&n, &self.name))),
                        Outcome::Cancelled => return Some(None),
                    }
                }
            }
        }
        if self.fanfare_waits && !sound.sounds.cry_waiting() && self.step == Step::Hatched {
            self.fanfare_waits = false;
            sound.sounds.hook("evolved");
        }
        None
    }
}

/// What the player pressed this frame.
#[derive(Default)]
pub(super) struct Input {
    pub ok: bool,
    pub back: bool,
    pub up: bool,
    pub down: bool,
    pub presses: Vec<super::name_entry::Press>,
}

/// The nickname the player typed, or None (left empty, or just the kind's own name).
fn nickname(typed: &str, species_name: &str) -> Option<String> {
    let typed = typed.trim();
    (!typed.is_empty() && !typed.eq_ignore_ascii_case(species_name)).then(|| typed.to_string())
}

/// Starts the scene for the egg in party slot `slot` (`special EggHatch`): the egg becomes its Pokemon now (AddHatchedMonToParty), and the
/// scene shows the egg become it.
pub(super) fn start(evolution: &mut Evolution, session: &mut Session, slot: usize) -> Result<(), String> {
    let Session { data, state, .. } = session;
    firered_native_prototype::hatch::hatch(data, state, slot)?;
    let mon = &state.party[slot];
    let name = super::team_screen::species_name(data, mon.species);
    evolution.hatch = Some(HatchRun::new(slot, mon.species, name, mon.personality));
    Ok(())
}

/// Plays the scene: the clock, the answers, and the end (the nickname is set and the field gets its script back).
pub(super) fn update(mut evo: ResMut<Evolution>, mut session: ResMut<Session>, keys: Res<ButtonInput<KeyCode>>, mut typed: MessageReader<KeyboardInput>, time: Res<Time<Real>>, mut sound: ResMut<SoundPlayer>, mut hand: ResMut<super::hand_back::HandBack>) {
    let typed: Vec<KeyboardInput> = typed.read().cloned().collect();
    let evo = &mut *evo;
    let Some(run) = evo.hatch.as_mut() else { return };
    let pressed = |codes: &[KeyCode]| codes.iter().any(|k| keys.just_pressed(*k));
    let input = Input {
        ok: pressed(&[KeyCode::Space, KeyCode::Enter]),
        back: pressed(&[KeyCode::ShiftLeft, KeyCode::Escape, KeyCode::Backspace]),
        up: pressed(&[KeyCode::ArrowUp, KeyCode::KeyW]),
        down: pressed(&[KeyCode::ArrowDown, KeyCode::KeyS]),
        presses: if matches!(run.step, Step::Name(_)) { super::team_screen::name_presses(&keys, &typed) } else { Vec::new() },
    };
    if let Some(answer) = run.advance(&mut sound, time.delta_secs(), &input) {
        if let Some(name) = answer {
            if let Some(m) = session.state.party.get_mut(run.slot) {
                m.nickname = Some(name);
            }
        }
        evo.hatch = None;
        evo.just_closed = true;
        hand.by_key();
    }
}

// ---- The stage ---------------------------------------------------------------------------------------------------------
struct Parts {
    image: Handle<Image>,
    camera: Entity,
    light: Entity,
    egg: Entity,
    mon: evolution_screen::Actor,
    shards: Vec<Entity>,
    spots: Vec<Entity>,
}

#[derive(Resource, Default)]
pub(super) struct HatchStage {
    parts: Option<Parts>,
}

impl HatchStage {
    pub fn image(&self) -> Option<Handle<Image>> {
        self.parts.as_ref().map(|p| p.image.clone())
    }
}

#[derive(Component)]
pub(super) struct HatchBlack;
#[derive(Component)]
pub(super) struct HatchWhite;

fn colour(c: [u8; 3]) -> Color {
    Color::srgb_u8(c[0], c[1], c[2])
}

/// A GBA pixel's place on the stage (x across, y down from the top) as a world place.
fn at(x: f32, y: f32) -> Vec3 {
    AT + Vec3::new((x - 120.) * PX, (80. - y) * PX, 0.)
}

/// The directions of the egg's spots on its front, as (sideways, up) shares of its half-width and half-height.
const SPOTS: [(f32, f32, f32); 7] = [(-0.55, 0.45, 0.07), (0.5, 0.55, 0.06), (0.0, 0.05, 0.08), (-0.6, -0.3, 0.06), (0.55, -0.2, 0.075), (-0.1, -0.62, 0.06), (0.15, 0.78, 0.045)];
/// The egg's half-width and half-height in metres.
const EGG_W: f32 = 0.15;
const EGG_H: f32 = 0.19;

#[allow(clippy::too_many_arguments)]
pub(super) fn stage(
    mut c: Commands,
    mut st: ResMut<HatchStage>,
    evo: Res<Evolution>,
    session: Res<Session>,
    catalog: Option<Res<super::models::Catalog>>,
    server: Res<AssetServer>,
    (mut images, mut meshes, mut mats): (ResMut<Assets<Image>>, ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut transforms: Query<&mut Transform>,
    window: Query<&Window, With<PrimaryWindow>>,
) {
    let layers = RenderLayers::layer(super::portraits::LAYER_BASE + SLOT);
    let Some(run) = evo.hatch.as_ref() else {
        if let Some(p) = st.parts.take() {
            for e in [p.camera, p.light, p.egg, p.mon.entity].into_iter().chain(p.shards) {
                c.entity(e).despawn();
            }
        }
        return;
    };
    if st.parts.is_none() {
        let aspect = window.single().map_or(16. / 9., |w| (w.width() / w.height().max(1.)).clamp(1., 3.));
        let (h_px, w_px) = (720u32, ((720. * aspect).round() as u32).clamp(720, 2160));
        let image = images.add(Image::new_target_texture(w_px, h_px, TextureFormat::Rgba8UnormSrgb));
        let (shell, spot, shade) = hatch::egg_colours(&session.data);
        let sphere = meshes.add(Sphere::new(0.5));
        let card = meshes.add(Rectangle::new(1., 1.));
        let shell_mat = mats.add(StandardMaterial { base_color: colour(shell), perceptual_roughness: 0.55, ..default() });
        let spot_mat = mats.add(StandardMaterial { base_color: colour(spot), perceptual_roughness: 0.6, ..default() });
        let shard_mat = mats.add(StandardMaterial { base_color: colour(shade), perceptual_roughness: 0.6, ..default() });
        // The egg: an ellipsoid, a little narrower at the top, with its spots on its front.
        let egg = c.spawn((Transform::from_translation(at(120., 75.)), Visibility::Inherited, layers.clone())).id();
        c.spawn((Mesh3d(sphere.clone()), MeshMaterial3d(shell_mat), Transform::from_scale(Vec3::new(EGG_W * 2., EGG_H * 2., EGG_W * 2.)), layers.clone(), ChildOf(egg)));
        c.spawn((Mesh3d(sphere.clone()), MeshMaterial3d(shard_mat.clone()), Transform::from_translation(Vec3::new(0., EGG_H * 0.52, 0.)).with_scale(Vec3::new(EGG_W * 1.45, EGG_H * 1.1, EGG_W * 1.45)), layers.clone(), ChildOf(egg)));
        let spots = SPOTS
            .iter()
            .map(|(sx, sy, r)| {
                // On the ellipsoid's front: z from x and y.
                let z = (1. - sx * sx - sy * sy).max(0.05).sqrt();
                c.spawn((Mesh3d(sphere.clone()), MeshMaterial3d(spot_mat.clone()), Transform::from_translation(Vec3::new(sx * EGG_W, sy * EGG_H, z * EGG_W * 0.93)).with_scale(Vec3::new(*r * 2.4, *r * 2.4, *r * 0.9)), layers.clone(), ChildOf(egg))).id()
            })
            .collect();
        let shards = (0..SHARDS)
            .map(|i| {
                let size = [0.05, 0.065, 0.04, 0.055][i % 4];
                c.spawn((Mesh3d(sphere.clone()), MeshMaterial3d(if i % 2 == 0 { shard_mat.clone() } else { mats.add(StandardMaterial { base_color: colour(shell), ..default() }) }), Transform::from_translation(AT + Vec3::new(0., -2000., 0.)).with_scale(Vec3::new(size, size * 0.55, size * 0.3)), layers.clone())).id()
            })
            .collect();
        let key = session.state.party.get(run.slot).map_or_else(|| super::models::species_form_key(&session.data, run.species, 0), |m| super::models::pokemon_key(&session.data, m));
        let mon = evolution_screen::spawn_actor(&mut c, catalog.as_deref(), &server, &mut mats, &card, &layers, &key, AT + Vec3::new(0., -2000., 0.));
        let camera = c
            .spawn((
                Camera3d::default(),
                Camera { target: RenderTarget::Image(image.clone().into()), order: -4, clear_color: ClearColorConfig::Custom(Color::srgb(0.62, 0.78, 0.92)), ..default() },
                Transform::from_translation(AT + Vec3::new(0., 0., DISTANCE)).looking_at(AT, Vec3::Y),
                Projection::Perspective(PerspectiveProjection { fov: 45_f32.to_radians(), near: 0.05, far: 100., ..default() }),
                Tonemapping::None,
                Msaa::Sample4,
                layers.clone(),
            ))
            .id();
        let light = c.spawn((DirectionalLight { illuminance: 5200., shadows_enabled: false, ..default() }, Transform::from_translation(AT + Vec3::new(-2., 4., 5.)).looking_at(AT, Vec3::Y), layers.clone())).id();
        st.parts = Some(Parts { image, camera, light, egg, mon, shards, spots });
    }
    let Some(p) = st.parts.as_mut() else { return };
    let frame = run.frame();
    let starts = hatch::starts();
    // The egg: its place with the wobble, its lean; gone from the burst.
    if let Ok(mut tf) = transforms.get_mut(p.egg) {
        if hatch::egg_shown(frame) {
            tf.translation = at(120. + hatch::egg_offset(frame) as f32, 75.);
            tf.rotation = Quat::from_rotation_z(hatch::tilt(frame));
            tf.scale = Vec3::ONE;
        } else {
            tf.translation = AT + Vec3::new(0., -2000., 0.);
        }
    }
    let _ = &p.spots;
    // The shell pieces: where they began is above the egg, (120, 60).
    for (i, e) in p.shards.iter().enumerate() {
        if let Ok(mut tf) = transforms.get_mut(*e) {
            match run.shards.get(i).filter(|f| f.shard.alive) {
                Some(f) => {
                    let (x, y) = f.shard.offset();
                    tf.translation = at(120. + x, 60. + y) + Vec3::Z * 0.2;
                    tf.rotation = Quat::from_rotation_z(frame as f32 * 0.35 + i as f32);
                }
                None => tf.translation = AT + Vec3::new(0., -2000., 0.),
            }
        }
    }
    // The Pokemon: from the burst, standing where the egg was and rising a pixel a frame for ten.
    if p.mon.base.is_none() {
        p.mon.base = transforms.get(p.mon.entity).ok().map(|t| t.scale);
    }
    if let (Some(base), Ok(mut tf)) = (p.mon.base, transforms.get_mut(p.mon.entity)) {
        match hatch::mon_rise(frame).filter(|_| run.step == Step::Scene || frame >= starts.burst) {
            Some(rise) => {
                let k = MON_HEIGHT / p.mon.height.max(0.05);
                let lift = if p.mon.picture.is_some() { p.mon.height * 0.5 * k } else { 0. };
                tf.translation = AT + Vec3::new(0., MON_FEET + lift + rise as f32 * PX, 0.1);
                tf.scale = base * k;
            }
            None => tf.translation = AT + Vec3::new(0., -2000., 0.),
        }
    }
    let _ = &p.camera;
}

/// Draws the picture, the black and the white over it, and the scene's words and questions.
pub(super) fn draw(
    mut c: Commands,
    evo: Res<Evolution>,
    session: Res<Session>,
    stage: Res<HatchStage>,
    mut black: Query<&mut BackgroundColor, (With<HatchBlack>, Without<HatchWhite>)>,
    mut white: Query<&mut BackgroundColor, (With<HatchWhite>, Without<HatchBlack>)>,
    (fonts, icons): (Option<Res<Fonts>>, Option<Res<Icons>>),
    mut shown: Local<Option<(Entity, String)>>,
    pad: Res<super::gamepad::Pad>,
    portraits: Res<super::portraits::Portraits>,
    server: Res<AssetServer>,
) {
    let Some(run) = evo.hatch.clone() else {
        if let Some((e, _)) = shown.take() {
            c.entity(e).despawn();
        }
        return;
    };
    // The fades move every frame without a new picture.
    let frame = run.frame();
    let (b, w) = if run.step == Step::Scene { (hatch::black(frame), hatch::white(frame)) } else { (0., 0.) };
    for mut bg in &mut black {
        bg.0 = Color::srgba(0., 0., 0., b);
    }
    for mut bg in &mut white {
        bg.0 = Color::srgba(1., 1., 1., w);
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let line = run.line(&session.data);
    let cue = super::field_hud::confirm_key(pad.shows_pad(), &pad);
    let state = format!("{:?} {line} {} {cue}", run.step, stage.image().is_some());
    if shown.as_ref().is_some_and(|(_, s)| *s == state) {
        return;
    }
    if let Some((e, _)) = shown.take() {
        c.entity(e).despawn();
    }
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let full = Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() };
    let image = stage.image();
    let species_key = super::models::species_key(&session.data, run.species);
    let root = c
        .spawn((full.clone(), BackgroundColor(Color::srgb(0.62, 0.78, 0.92)), GlobalZIndex(t::MENU_Z)))
        .with_children(|root| {
            if let Some(image) = image {
                root.spawn((ImageNode::new(image), full.clone()));
            }
            root.spawn((full.clone(), BackgroundColor(Color::srgba(1., 1., 1., 0.)), HatchWhite));
            root.spawn((full.clone(), BackgroundColor(Color::srgba(0., 0., 0., 1.)), HatchBlack));
            match &run.step {
                Step::Scene => {}
                Step::Hatched => {
                    root.spawn(Node { position_type: PositionType::Absolute, left: px(0.), right: px(0.), bottom: px(t::TEXT_BOX_BOTTOM), justify_content: JustifyContent::Center, ..default() })
                        .with_children(|b| parts::text_box(b, &kit, None, &line, t::TEXT_BOX_W, Some(&cue)));
                }
                Step::Ask(cursor) => {
                    root.spawn(Node { position_type: PositionType::Absolute, left: px(0.), right: px(0.), bottom: px(t::TEXT_BOX_BOTTOM), justify_content: JustifyContent::Center, ..default() })
                        .with_children(|b| parts::text_box(b, &kit, None, &line, t::TEXT_BOX_W, None));
                    let rows = [("YES".to_string(), String::new()), ("NO".to_string(), String::new())];
                    let view = ListView { rows: &rows, columns: 1, first: 0, shown: 2, cursor: *cursor, arrows: (false, false) };
                    parts::choice_panel(root, &kit, &view, Accent::Teal, (percent(70.), percent(46.)), (), |_| ());
                }
                Step::Name(entry) => {
                    let picture = portraits.of_kind(&server, &species_key);
                    root.spawn(Node { width: percent(100.), height: percent(100.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }).with_children(|centre| {
                        parts::panel(centre, Node { padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), align_items: AlignItems::Center, ..default() }, |p| {
                            p.spawn(kit.text(t::TITLE, format!("{}'s nickname?", run.name), t::INK));
                            parts::text_entry(p, &kit, entry, Accent::Flame, Some(picture));
                        });
                    });
                }
            }
        })
        .id();
    *shown = Some((root, state));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound() -> SoundPlayer {
        SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true)
    }

    /// The scene throws FireRed's nineteen pieces, rattles four times, and plays the hatch sound once, the song after its intro, silence once
    /// the Pokemon stands there; and it ends on the frame the table says.
    #[test]
    fn the_scene_runs_its_table() {
        let mut run = HatchRun::new(0, 1, "BULBASAUR".into(), 77);
        let mut sound = sound();
        assert_eq!(run.theme(), super::super::music::NO_SONG);
        let mut ended = None;
        let mut song = (None, None);
        for frame in 0..400u32 {
            if run.tick(&mut sound, 1. / 60.) {
                ended = Some(frame);
                break;
            }
            if run.theme() == "song-264" {
                song = (song.0.or(Some(frame)), Some(frame));
            }
        }
        assert_eq!(run.thrown, SHARDS);
        let asked = sound.sounds.take_requests();
        let count = |name: &str| asked.iter().filter(|r| matches!(r, firered_native_prototype::sound::Request::Effect(n) if Some(*n) == firered_native_prototype::sound::song_number(name))).count();
        assert_eq!((count("SE_BALL"), count("SE_EGG_HATCH"), count("MUS_EVOLUTION_INTRO")), (4, 1, 1));
        assert_eq!(song.0, Some(SONG_AT));
        assert!(song.1.unwrap() < hatch::starts().burst);
        assert!(ended.is_some_and(|f| f.abs_diff(hatch::starts().end) <= 1), "{ended:?}");
    }

    /// After the scene: the line waits for A, then YES opens the naming screen and NO answers no nickname; B answers no.
    #[test]
    fn the_questions_follow_the_scene() {
        let mut sound = sound();
        let mut run = HatchRun::new(0, 1, "BULBASAUR".into(), 3);
        run.step = Step::Hatched;
        let none = Input::default();
        assert_eq!(run.advance(&mut sound, 0.016, &none), None);
        assert_eq!(run.step, Step::Hatched, "a line waits for its button");
        run.advance(&mut sound, 0.016, &Input { ok: true, ..default() });
        assert_eq!(run.step, Step::Ask(0));
        run.advance(&mut sound, 0.016, &Input { down: true, ..default() });
        assert_eq!(run.step, Step::Ask(1));
        assert_eq!(run.advance(&mut sound, 0.016, &Input { ok: true, ..default() }), Some(None));
        run.step = Step::Ask(0);
        run.advance(&mut sound, 0.016, &Input { ok: true, ..default() });
        assert!(matches!(run.step, Step::Name(_)));
        run.step = Step::Ask(0);
        assert_eq!(run.advance(&mut sound, 0.016, &Input { back: true, ..default() }), Some(None));
        assert_eq!(nickname("  ", "BULBASAUR"), None);
        assert_eq!(nickname("bulbasaur", "BULBASAUR"), None);
        assert_eq!(nickname("BULBY", "BULBASAUR"), Some("BULBY".into()));
    }
}
