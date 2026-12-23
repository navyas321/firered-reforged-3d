//! The quest log's recap in the running game (slice 6d, part 2): the game's `Stage` for `quest_log_screen::Screen`, and the names the sentences need. The recap runs
//! before the field when a save with scenes is loaded (`Recap::begin`, called by the Continue path), and each game frame while it is on `Recap::drive` gives the
//! screen its buttons and the game its recorded keys. While it is on the field's own events do not run (the trainers do not see the player, nothing is met, no door is
//! taken: QL_IsTrainerSightDisabled and the locked controls), and the player's own keys do nothing. The real place and the real story are put back for the final
//! scene (`Rig`). Fades are a count of frames (16 out, 16 in) with the door fade drawn over the arrival; the header and the sentence have
//! FireRed's own strips (`draw`). Everything that decides what happens is in the library (`quest_log_screen`, `quest_log_continue`, `quest_log_stage`), tested there.
use super::persistence::Session;
use bevy::prelude::Local as Local_;
use bevy::prelude::*;
use bevy::asset::uuid_handle;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};
use firered_native_prototype::quest_log_continue::Place;
use firered_native_prototype::quest_log_more::{NamesMore, Pocket};
use firered_native_prototype::quest_log_recap::Button;
use firered_native_prototype::quest_log_screen::{Screen, Stage};
use firered_native_prototype::quest_log_sentences::Names;
use firered_native_prototype::quest_log_snapshot::Snapshot;
use firered_native_prototype::quest_log_stage::{move_of, offset, Move, Rig, Story};
use firered_native_prototype::core::{Data, Events, PokemonStorage, State};
use firered_native_prototype::{Cell, Input};
use fr3d_app_base::Simulation;

/// Frames of the fade out and of the fade in (the GBA's palette fades run 16 steps).
const FADE_FRAMES: u8 = 16;
/// How long the map name stays after the recap (game frames: 3 seconds).
const POPUP_FRAMES: f32 = 180.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Fade {
    #[default]
    Still,
    Out(u8),
    In(u8),
}

/// What the stage keeps between frames.
#[derive(Default)]
struct Local {
    rig: Rig,
    home: Option<(String, Cell, Cell)>,
    snaps: Vec<Snapshot>,
    put: usize,
    header: String,
    say: String,
    fade: Fade,
    dir: Option<(i32, i32)>,
    run: bool,
    walking: bool,
    frames_held: u8,
    a_now: bool,
}

impl Local {
    /// One frame of the fade the stage was told to start: whether it is over.
    fn step_fade(&mut self) -> bool {
        match self.fade {
            Fade::Still => false,
            Fade::Out(n) | Fade::In(n) if n + 1 >= FADE_FRAMES => {
                self.fade = Fade::Still;
                true
            }
            Fade::Out(n) => {
                self.fade = Fade::Out(n + 1);
                false
            }
            Fade::In(n) => {
                self.fade = Fade::In(n + 1);
                false
            }
        }
    }

}

#[derive(Default)]
pub(super) struct Recap {
    screen: Option<Screen>,
    local: Local,
    /// B was pressed since the last frame (set by `keys`).
    b: bool,
}

/// The recap's buttons: B is read from the keyboard here, A is the field's own interact key (read in `drive`).
pub(super) fn keys(keys: Res<ButtonInput<KeyCode>>, mut session: ResMut<Session>) {
    if session.recap.screen.is_some() && (keys.just_pressed(KeyCode::KeyX) || keys.just_pressed(KeyCode::Backspace)) {
        session.recap.b = true;
    }
}

struct Glue<'a> {
    s: &'a mut Simulation,
    events: &'a mut Events,
    notice: &'a mut Option<(String, f32)>,
    st: &'a mut Local,
}

impl Glue<'_> {
    fn refresh(&mut self) {
        // the header and the sentence have their own strips (`draw`): a notice left over from the load must not sit over them
        *self.notice = None;
    }
}

/// FireRed's ShowMapNamePopup(TRUE) at the end of the recap (quest_log.c 1223: only when the scenes ran out): the map's name is the notice for a while; none otherwise.
fn popup_notice(popup: bool, name: &str) -> Option<(String, f32)> {
    popup.then(|| (name.to_string(), POPUP_FRAMES))
}

impl Stage for Glue<'_> {
    fn put_player(&mut self, place: &Place) {
        let map = if place.map.is_empty() { self.s.game.map.clone() } else { place.map.clone() };
        self.s.place(&map, Cell(i32::from(place.x), i32::from(place.y)), None);
        self.s.went_through = true;
        if let Some(snap) = self.st.snaps.get(self.st.put) {
            let mut story = Story { events: &mut self.events, named: &mut self.s.game.flags };
            self.st.rig.enter_scene(&mut story, snap);
        }
        self.st.put += 1;
    }
    fn walk(&mut self, movement: u8) {
        let Some(m) = move_of(movement) else { return };
        let (d, run, walking) = match m {
            Move::Face(d) => (d, false, false),
            Move::Walk(d) => (d, false, true),
            Move::Run(d) | Move::Bike(d) => (d, true, true),
        };
        self.st.dir = Some(offset(d));
        self.st.run = run;
        self.st.walking = walking;
        self.st.frames_held = 0;
    }
    fn gfx(&mut self, _gfx: u8) {}
    fn press(&mut self, input: u32) {
        if input & 1 != 0 {
            self.st.a_now = true;
        }
    }
    fn header(&mut self, text: &str) {
        self.st.header = text.to_string();
        self.refresh();
    }
    fn say(&mut self, text: &str) {
        self.st.say = text.to_string();
        self.refresh();
    }
    fn close_say(&mut self) {
        self.st.say.clear();
        self.refresh();
    }
    fn hold_keys(&mut self, _on: bool) {}
    fn trainer_sight(&mut self, _on: bool) {}
    fn fade_out(&mut self) {
        self.st.fade = Fade::Out(0);
    }
    fn fade_in(&mut self) {
        self.st.fade = Fade::In(0);
    }
    fn run_through(&mut self, _scene: u8) {
        // The real story is put back whole for the final scene (`Rig`): the scenes B cut leave nothing to settle.
    }
    fn put_real_game_back(&mut self) {
        let mut story = Story { events: &mut self.events, named: &mut self.s.game.flags };
        self.st.rig.back(&mut story);
        if let Some((map, cell, facing)) = self.st.home.clone() {
            self.s.place(&map, cell, Some(facing));
            self.s.went_through = true;
        }
        self.st.header.clear();
        self.refresh();
    }
    fn map_name(&self) -> String {
        let section = firered_native_prototype::quest_log_mapsec::id_of(&self.s.world.map(&self.s.game.map).region_section);
        section.and_then(firered_native_prototype::quest_log_mapsec::name_of).unwrap_or_else(|| self.s.game.map.replace('_', " ").to_uppercase())
    }
    fn finish(&mut self, popup: bool) {
        let name = self.map_name();
        *self.notice = popup_notice(popup, &name);
    }
}

impl Recap {
    /// Whether the recap is on (the field's own events are off, the player's keys are not his).
    pub(super) fn active(&self) -> bool {
        self.screen.is_some()
    }

    /// The Continue path: the save's scenes begin their recap. A save with none leaves the game as it is.
    pub(super) fn begin(&mut self, s: &mut Simulation, session: &mut Session) {
        let book = session.state.quest_log.clone();
        let mut local = Local {
            home: Some((s.game.map.clone(), s.game.position, s.game.facing)),
            snaps: book.scenes.iter().map(|x| x.snapshot.clone()).collect(),
            ..Local::default()
        };
        let screen = Screen::begin(&book, &mut Glue { s, events: &mut session.state.events, notice: &mut session.notice, st: &mut local });
        if screen.is_some() {
            self.local = local;
            self.screen = screen;
        }
    }

    /// One game frame of the recap: the buttons go in, the recorded keys come out as the field's controls.
    pub(super) fn drive(&mut self, s: &mut Simulation, session: &mut Session) {
        let Some(mut screen) = self.screen.take() else { return };
        let mut local = std::mem::take(&mut self.local);
        let a = std::mem::take(&mut s.controls.interact);
        let b = std::mem::take(&mut self.b);
        let button = if b { Some(Button::B) } else if a { Some(Button::A) } else { None };
        let fade_done = local.step_fade();
        {
            let names = GameNames::new(&session.data, &session.state);
            let mut glue = Glue { s, events: &mut session.state.events, notice: &mut session.notice, st: &mut local };
            screen.tick(&mut glue, button, fade_done, &names);
        }
        s.controls = Input { direction: local.dir.map(|d| Cell(d.0, d.1)), run: local.run, interact: std::mem::take(&mut local.a_now) };
        s.free_vector = [0., 0.];
        // A step is taken once: the key is let go when the step has begun (or a turn has had its frames).
        local.frames_held = local.frames_held.saturating_add(1);
        if local.dir.is_some() && ((local.walking && s.game.motion.is_some()) || local.frames_held >= 4) {
            local.dir = None;
            local.walking = false;
        }
        if screen.is_done() {
            session.notice = None;
        } else {
            self.screen = Some(screen);
            self.local = local;
        }
    }
}

/// The eight badges as the departed gym's sentence asks them (LoadEvent_DepartedLocation's FlagGet).
fn badges_of(events: &Events) -> Vec<bool> {
    (0..8).map(|n| events.flag_get(super::trainer_card::FIRST_BADGE_FLAG + n)).collect()
}

/// GetMapNameGeneric: the map section's name as FireRed writes it.
fn section_name(id: u8) -> String {
    firered_native_prototype::quest_log_mapsec::name_of(id).unwrap_or_default()
}

/// One dark strip of the recap's screen: where it starts and how tall it is (hundredths of the screen's height) and what it says.
#[derive(Debug, PartialEq)]
struct Strip {
    top: f32,
    height: f32,
    text: Option<String>,
}

/// The recap's strips (quest_log.c sWindowTemplates, on the GBA's 20 rows of tiles).
fn strips(header: &str, say: &str) -> Vec<Strip> {
    if header.is_empty() && say.is_empty() {
        return Vec::new();
    }
    let strip = |top, height, text: &str| Strip { top, height, text: (!text.is_empty()).then(|| text.to_string()) };
    let mut out = vec![strip(0., 10., header), strip(90., 10., "")];
    if !say.is_empty() {
        out.push(strip(70., 30., say));
    }
    out
}

/// The recap's strips on the screen.
#[derive(Component)]
pub(super) struct RecapFrame;

/// Draws the strips while the recap is on, afresh when its header or sentence changes, and takes them down at its end.
pub(super) fn draw(
    mut commands: Commands,
    session: Res<Session>,
    fonts: Option<Res<super::ui_tokens::Fonts>>,
    scene: Option<Res<super::display::SceneTarget>>,
    mut materials: ResMut<Assets<GrayMaterial>>,
    up: Query<Entity, With<RecapFrame>>,
    mut shown: Local_<(String, String)>,
) {
    let local = &session.recap.local;
    let now = if session.recap.active() { (local.header.clone(), local.say.clone()) } else { Default::default() };
    if *shown == now {
        return;
    }
    let Some(fonts) = fonts else { return };
    for e in &up {
        commands.entity(e).despawn();
    }
    let strips = strips(&now.0, &now.1);
    if let (Some(scene), false) = (scene, strips.is_empty()) {
        commands.spawn((
            RecapFrame,
            // over the scene's picture (-100), under the darkness (-98) and every HUD node
            GlobalZIndex(-99),
            MaterialNode(materials.add(GrayMaterial { scene: scene.0.clone() })),
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        ));
    }
    for strip in strips {
        commands
            .spawn((
                RecapFrame,
                GlobalZIndex(super::ui_tokens::FIELD_HUD_Z),
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(0),
                    top: percent(strip.top),
                    width: percent(100),
                    height: percent(strip.height),
                    padding: UiRect::horizontal(percent(1)),
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(Color::srgb(0.06, 0.06, 0.08)),
            ))
            .with_children(|c| {
                if let Some(text) = strip.text {
                    c.spawn((Text::new(text), fonts.font(super::ui_tokens::DIALOGUE), TextColor(Color::WHITE)));
                }
            });
    }
    *shown = now;
}

/// The recap's picture is grey (overworld.c QL_TINT_GRAYSCALE, palette.c TintPalette_GrayScale: 0.3 red, 0.59 green, 0.11 blue of the shown colour).
pub(crate) const GRAY_WGSL: &str = r#"
#import bevy_ui::ui_vertex_output::UiVertexOutput

@group(1) @binding(0) var scene: texture_2d<f32>;
@group(1) @binding(1) var scene_sampler: sampler;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    // the weights are the GBA's, on the colour as shown: the sample is linear
    let shown = pow(textureSample(scene, scene_sampler, in.uv).rgb, vec3<f32>(1.0 / 2.2));
    let grey = dot(shown, vec3<f32>(0.3, 0.59, 0.11));
    return vec4<f32>(vec3<f32>(pow(grey, 2.2)), 1.0);
}
"#;
const GRAY_SHADER: Handle<Shader> = uuid_handle!("7d3f1a9c-2e64-4b0d-9c55-1f8a6b3e4d20");

/// The scene's picture drawn again in grey.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(super) struct GrayMaterial {
    #[texture(0)]
    #[sampler(1)]
    scene: Handle<Image>,
}

impl UiMaterial for GrayMaterial {
    fn fragment_shader() -> ShaderRef {
        GRAY_SHADER.into()
    }
}

pub(super) fn setup(mut shaders: ResMut<Assets<Shader>>) {
    let _ = shaders.insert(GRAY_SHADER.id(), Shader::from_wgsl(GRAY_WGSL, "recap_gray.wgsl"));
}

/// The game's names for the quest log's sentences (FireRed's own spellings where the game has them).
struct GameNames<'a> {
    data: &'a Data,
    player: String,
    rival: String,
    badges: Vec<bool>,
    boxes: PokemonStorage,
}

impl<'a> GameNames<'a> {
    fn new(data: &'a Data, state: &State) -> Self {
        GameNames {
            data,
            player: state.player_name().to_string(),
            rival: state.rival_name().to_string(),
            boxes: state.storage.clone(),
            badges: badges_of(&state.events),
        }
    }

    fn key_of(&self, prefix: &str, id: u16) -> Option<&String> {
        self.data.ids.iter().find(|(k, v)| **v == id && k.starts_with(prefix)).map(|(k, _)| k)
    }
}

impl Names for GameNames<'_> {
    fn species(&self, id: u16) -> String {
        self.data.species_label(id)
    }
    fn item(&self, id: u16) -> String {
        firered_native_prototype::shops::item_name(self.data, id)
    }
    fn map_section(&self, id: u8) -> String {
        section_name(id)
    }
    fn trainer(&self, id: u16) -> String {
        self.key_of("TRAINER_", id).and_then(|k| self.data.trainers.get(k)).map_or_else(String::new, |t| t.name.clone())
    }
    fn trainer_is_rival(&self, id: u16) -> bool {
        self.key_of("TRAINER_", id).and_then(|k| self.data.trainers.get(k)).is_some_and(|t| t.cls.contains("RIVAL") || t.cls.contains("CHAMPION"))
    }
    fn player(&self) -> String {
        self.player.clone()
    }
    fn rival(&self) -> String {
        self.rival.clone()
    }
}

impl NamesMore for GameNames<'_> {
    fn box_name(&self, id: u8) -> String {
        self.boxes.name(usize::from(id)).to_string()
    }
    fn pocket(&self, item: u16) -> Pocket {
        let p = self.data.items.get(&item).map_or("", |i| i.pocket.as_str());
        if p.contains("KEY") {
            Pocket::KeyItems
        } else if p.contains("TM") {
            Pocket::TmCase
        } else if p.contains("BALL") {
            Pocket::PokeBalls
        } else if p.contains("BERRY") {
            Pocket::Berries
        } else {
            Pocket::Items
        }
    }
    fn is_escape_rope(&self, item: u16) -> bool {
        self.data.ids.get("ITEM_ESCAPE_ROPE") == Some(&item)
    }
    fn is_hm(&self, item: u16) -> bool {
        self.data.ids.get("ITEM_HM01").is_some_and(|hm1| item >= *hm1)
    }
    fn tm_move(&self, item: u16) -> String {
        self.data.tm_hm_move(item).map_or_else(String::new, |m| self.move_name(m))
    }
    fn move_name(&self, id: u16) -> String {
        self.data.text.move_name(id).unwrap_or("").to_string()
    }
    fn gym_badge_of(&self, map_section: u8) -> Option<usize> {
        firered_native_prototype::quest_log_mapsec::gym_badge_of(map_section)
    }
    fn has_badge(&self, badge: usize) -> bool {
        self.badges.get(badge).copied().unwrap_or(false)
    }
    fn is_pallet_town(&self, map_section: u8) -> bool {
        firered_native_prototype::quest_log_mapsec::id_of("MAPSEC_PALLET_TOWN") == Some(map_section)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sentences say FireRed's own map names (with their full stops and apostrophes), and a gym left with its badge won is told so.
    #[test]
    fn a_sentence_gets_the_games_map_names_and_the_badges_held() {
        use firered_native_prototype::quest_log_mapsec::id_of;
        assert_eq!(section_name(id_of("MAPSEC_MT_MOON").unwrap()), "MT. MOON");
        assert_eq!(section_name(id_of("MAPSEC_S_S_ANNE").unwrap()), "S.S. ANNE");
        let mut events = Events::default();
        assert_eq!(badges_of(&events), [false; 8]);
        events.flag_set(super::super::trainer_card::FIRST_BADGE_FLAG + 2);
        assert_eq!(badges_of(&events), [false, false, true, false, false, false, false, false]);
    }

    /// FireRed's three windows: a bar across the top with "Previously on your quest", a bar across the bottom (2 of 20 rows each), and while a sentence
    /// is up its window over the lower 6 rows. Nothing once the recap is over.
    #[test]
    fn the_recap_is_framed_by_fireds_bars_with_the_sentence_in_its_window() {
        let strip = |top, height, text: Option<&str>| Strip { top, height, text: text.map(str::to_string) };
        assert_eq!(strips("Previously on your quest", ""), [strip(0., 10., Some("Previously on your quest")), strip(90., 10., None)]);
        assert_eq!(strips("H", "RED used the\nPOTION."), [strip(0., 10., Some("H")), strip(90., 10., None), strip(70., 30., Some("RED used the\nPOTION."))]);
        assert_eq!(strips("", "saved"), [strip(0., 10., None), strip(90., 10., None), strip(70., 30., Some("saved"))], "the final scene's line");
        assert!(strips("", "").is_empty());
    }

    #[test]
    fn a_fade_takes_sixteen_frames_and_then_is_over_once() {
        let mut l = Local { fade: Fade::Out(0), ..Local::default() };
        let mut frames = 0;
        while !l.step_fade() {
            frames += 1;
            assert!(frames < 100);
        }
        assert_eq!(frames + 1, usize::from(FADE_FRAMES));
        assert!(!l.step_fade(), "a fade that is over reports nothing more");
        let mut l = Local { fade: Fade::In(0), ..Local::default() };
        assert_eq!((0..15).filter(|_| l.step_fade()).count(), 0);
        assert!(l.step_fade());
    }

    #[test]
    fn the_map_name_pops_up_once_the_scenes_ran_out_and_not_when_the_recap_was_cut_short() {
        assert_eq!(popup_notice(true, "PEWTER CITY"), Some(("PEWTER CITY".to_string(), POPUP_FRAMES)));
        assert_eq!(popup_notice(false, "PEWTER CITY"), None);
    }
}
