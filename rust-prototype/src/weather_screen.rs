//! The field's weather on the picture (field_weather.c, field_weather_effects.c; the numbers are weather.rs): the shade of the forests, the Mansion
//! and Navel Rock's summit, and the horizontal fog of the Pokemon Tower's upper floors and the Lost Cave.
//!
//! The weather runs on the field's own game frames (`Field::game_frames`, one a pass of the field's TICK_HZ loop), as Task_WeatherMain is a
//! task of the overworld's frame. `step` runs them; a map's arrival is the weather's start (ResumeMap: StartWeather, then the weather's init).
//!
//! - the SHADE is the gamma shift on the palettes (ApplyGammaShift, field_weather.c 442-475), so it is done per palette, which here is per
//!   material (orchestrator call 12-07: per-material = per-palette), in the field shader's last step, on the colour as the display shows it:
//!   the world's materials (ground, buildings, trees, water) take the normal table, each channel times `(256 - 16 * index) / 256` (index 3:
//!   208/256); the actors' materials (the player, NPCs, following Pokemon, the special NPC: the GAMMA_ALT slots of sBasePaletteGammaTypes
//!   93-125) take the alt table, which is the channel itself for the first three entries (285-296), so they are not shaded at index 3. The
//!   index steps toward the map's weather every 20 frames (`weather::Gamma`); `step` writes both factors into the one buffer every field
//!   material reads (`letsgo_material::FadeParams::shade`). The tile kit's own pieces (standard materials: the kit's ground, cliffs, stone,
//!   colours and water) are the map's palettes too: while the map is shaded each wears its material in the field shader (`shade_plain`,
//!   `letsgo_material::plain`, the same PBR lighting), so the same last step shades it; afterwards the standard material is put back.
//!   No full-screen pass shades.
//! The scene is one image shown full-window behind the HUD (presentation.rs), as for the poison's mosaic (mosaic.rs): the fog is one
//! full-window node over that picture that reads it and draws it again, in the display's own colours, as FireRed's weather does:
//! - the FOG is BLDALPHA's blend of the fog sprites (OBJ alpha blend): `fog * eva/16 + behind * evb/16`, clipped per channel, over the
//!   lattice the 20 sprites make (`weather::fog_texel`). A fog map is arrived at in the full fog and a map left is left without it
//!   (`weather::Fog::entered`); on the map a script's weather fades it by Weather_UpdateBlend. It scrolls one pixel every 4 frames and moves
//!   with the camera's sprite offset, which follows the player as he is drawn, pixel by pixel (`layer`). The fog's picture is made from the
//!   player's file by Setup (import_battle_art.py weather_fog_art); a missing one is an import fault and stops here.
//! The HUD and every menu are above it: FireRed's text palettes are not shifted.
use super::battle_screen;
use super::display::SceneTarget;
use super::field_screen::Field;
use super::letsgo_material::{self, FadeBuffer, FadeLine, FieldMaterial};
use super::persistence;
use super::Simulation;
use bevy::asset::uuid_handle;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};
use firered_native_prototype::weather as w;
use std::collections::{HashMap, HashSet};

const SHADER: Handle<Shader> = uuid_handle!("a27e9b04-3c18-4d65-b0f2-5e8d71c3a96b");
const FILE: &str = "battle/weather_fog_horizontal.png";
/// A cell of the map is 16 pixels on FireRed's screen.
const CELL_PX: f32 = 16.;

pub(crate) const WGSL: &str = r#"
#import bevy_ui::ui_vertex_output::UiVertexOutput

// the fog's eva and evb (sixteenths as fractions)
@group(1) @binding(0) var<uniform> look: vec4<f32>;
// the fog layer's place: pos_x and the camera's y offset (taken to a byte), in FireRed's pixels
@group(1) @binding(1) var<uniform> place: vec4<f32>;
@group(1) @binding(2) var scene: texture_2d<f32>;
@group(1) @binding(3) var scene_sampler: sampler;
@group(1) @binding(4) var fog: texture_2d<f32>;

// The picture is blended and multiplied in what the display shows (the colours as they are written), as the GBA does.
fn to_display(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055), c * 12.92, c <= vec3<f32>(0.0031308));
}
fn to_linear(d: vec3<f32>) -> vec3<f32> {
    return select(pow((d + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)), d / 12.92, d <= vec3<f32>(0.04045));
}
// The texel (0 to 63) of a 64-pixel copy of the fog picture at `v` pixels past the lattice's start (weather::fog_texel).
fn wrap64(v: f32) -> i32 {
    return i32(floor(v - 64.0 * floor(v / 64.0)));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    var d = to_display(textureSampleLevel(scene, scene_sampler, in.uv, 0.0).rgb);
    let p = floor(in.uv * vec2<f32>(240.0, 160.0));
    let f = textureLoad(fog, vec2<i32>(wrap64(p.x - place.x), wrap64(p.y - place.y)), 0);
    if (f.a > 0.5) {
        d = min(vec3<f32>(1.0), to_display(f.rgb) * look.x + d * look.y);
    }
    return vec4<f32>(to_linear(d), 1.0);
}
"#;

/// The weather over the scene's picture.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(super) struct WeatherMaterial {
    #[uniform(0)]
    look: Vec4,
    #[uniform(1)]
    place: Vec4,
    #[texture(2)]
    #[sampler(3)]
    scene: Handle<Image>,
    #[texture(4)]
    fog: Handle<Image>,
}

impl UiMaterial for WeatherMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub(super) fn setup(mut shaders: ResMut<Assets<Shader>>) {
    let _ = shaders.insert(SHADER.id(), Shader::from_wgsl(WGSL, "weather.wgsl"));
}

/// A place made as Let's Go made it draws FireRed's fog on its floor, under the people and behind the walls; the plain blocks keep the
/// screen's layer.
fn under_the_people(made: bool) -> bool {
    made
}

/// The floor sheet's colour, added (premultiplied): the fog at eva/16 of itself over evb/16 of the floor behind it. The sheet is unlit, so
/// its own colour takes the place's light `level` (a cave's is 0.3): unlit at full strength it was a white sheet on the floor.
fn floor_tint(blend: w::FogBlend, level: f32) -> LinearRgba {
    let eva = f32::from(blend.eva) / 16. * level;
    LinearRgba::new(eva, eva, eva, 1. - f32::from(blend.evb) / 16.)
}

/// The fog on a made place's floor: the sheet, its material, and the map and size it was laid for.
struct Sheet {
    entity: Entity,
    material: Handle<StandardMaterial>,
    map: String,
}

/// How high over the floor the sheet lies, in cells.
const SHEET_LIFT: f32 = 0.03;

/// The sheet is drawn ahead of every other see-through thing, as the ground's veil of a move is (`move_screen.rs` VEIL_FIRST): they are
/// ordered by one point each, and from some looks the fog, its point the room's middle, was drawn over the black skin of a room's way out
/// and left the floor's end hard (BUG-5e1a7c82). As a raster bias it is under a hundredth of the sheet's lift.
const FOG_FIRST: f32 = -100.;

/// The weather's state: the map it started on, the field frame it has run to, the shade's gamma index, the fog, and the node showing it.
#[derive(Resource, Default)]
pub(super) struct Weather {
    map: String,
    /// The field's game frame the weather has run to (`Field::game_frames`).
    frame: u64,
    gamma: w::Gamma,
    fog: w::Fog,
    node: Option<(Entity, Handle<WeatherMaterial>)>,
    /// Whether the map stood on is drawn from a made zone.
    made: bool,
    sheet: Option<Sheet>,
    /// The fog's picture, loaded the first time a fog is shown.
    picture: Option<Handle<Image>>,
    /// The field was left last frame for a battle or a screen of its own (`left_the_field`).
    away: bool,
}

/// The screens that leave the field in FireRed (their own main callback: the battle, the BAG, POKEMON, the POKeDEX, the TRAINER CARD, the
/// boxes, the town map, the HALL OF FAME, the Hall of Fame's record, an evolution, OPTION: start_menu.c 531-532 and option_menu.c 511).
/// The way back from each is CB2_ReturnToField, whose
/// ResumeMap (overworld.c 2103-2119) starts the weather again (StartWeather, then the weather's InitAll).
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct LeftTheField<'w> {
    battle: Res<'w, battle_screen::Screen>,
    team: Res<'w, super::team_screen::Team>,
    bag: Res<'w, super::bag_screen::BagScreen>,
    card: Res<'w, super::trainer_card::TrainerCard>,
    dex: Res<'w, super::pokedex_screen::PokedexScreen>,
    boxes: Res<'w, super::boxes_screen::BoxesScreen>,
    town_map: Res<'w, super::town_map_screen::TownMapScreen>,
    hall: Res<'w, super::hall_of_fame_screen::HallOfFameScreen>,
    fame: Res<'w, super::fame_screen::FameScreen>,
    evolution: Res<'w, super::evolution_screen::Evolution>,
    /// OPTION is up (`Preferences::menu`, set by the start menu's OPTION).
    prefs: Res<'w, super::Preferences>,
}

impl LeftTheField<'_> {
    fn now(&self) -> bool {
        self.battle.active
            || self.team.blocks_field()
            || self.bag.blocks_field()
            || self.card.blocks_field()
            || self.dex.blocks_field()
            || self.boxes.blocks_field()
            || self.town_map.blocks_field()
            || self.hall.blocks_field()
            || self.fame.blocks_field()
            || self.evolution.blocks_field()
            || self.prefs.menu
    }
}

impl Weather {
    /// The weather of `map` is up on the screen: the weather has taken the map in (its shade is there at once, FadeInScreenWithWeather), and a
    /// fog has its node over the scene and its picture loaded. A fog picture that failed to load is a named error.
    pub(super) fn shown_on(&self, map: &str, server: &AssetServer) -> Result<bool, String> {
        if self.map != map {
            return Ok(false);
        }
        if !self.fog.shown() {
            return Ok(true);
        }
        let Some(picture) = &self.picture else { return Ok(false) };
        match server.get_load_state(picture) {
            Some(bevy::asset::LoadState::Loaded) => Ok(self.node.is_some()),
            Some(bevy::asset::LoadState::Failed(e)) => Err(format!("the fog's {FILE} failed to load: {e}")),
            _ => Ok(false),
        }
    }
}

/// The weather's frames, run on the field's own: once after the field's update, the weather runs every game frame the field ran.
/// - A map's arrival (SetSavedWeatherFromCurrMapHeader, then ResumeMap's StartWeather and the weather's init): the map's header is the
///   weather again, unless a script's weather was put in force on this very map (a save loaded there: ResumePausedWeather, the script's
///   weather being in the save); the shade is there at once (FadeInScreenWithWeather: gammaIndex = 3) and so is the fog (FogHorizontal_InitAll).
/// - The return to the field from a battle or a screen of its own (`LeftTheField`): ResumeMap's StartWeather starts the map's weather
///   again as on arrival (the shade at once, the fog from FogHorizontal_InitAll).
/// - The map a script's `doweather` put its weather in force on is the map the field is on when the update that ran it is over.
/// - The shade's two factors go into the buffer every field material reads (no shade in a battle: its scene is not the field's palettes).
pub(super) fn step(
    s: Res<Simulation>,
    mut session: ResMut<persistence::Session>,
    field: Res<Field>,
    left: LeftTheField,
    mut weather: ResMut<Weather>,
    mut line: ResMut<FadeLine>,
    (zones, preferences, mut misted): (Option<Res<super::zone_scene::ZoneScenes>>, Res<super::Preferences>, Local<(String, bool)>),
) {
    // A made zone with Let's Go's own mist (read once for each place) has no FireRed fog drawn over it.
    if misted.0 != s.game.map {
        let folder = zones.as_deref().filter(|_| preferences.letsgo_scenery).and_then(|z| z.0.as_ref()).map(|(folder, _)| folder);
        let zone = super::zone_scene::shown(s.world.map(&s.game.map), s.world.laid.as_deref(), s.game.position).into_iter().next();
        let own = folder.zip(zone).is_some_and(|(folder, (zone, _))| !firered_native_prototype::world_zone::firered_fog(folder, &zone, true));
        weather.made = folder.is_some();
        *misted = (s.game.map.clone(), own);
    }
    let battle = &left.battle;
    let away = left.now();
    let back = std::mem::replace(&mut weather.away, away) && !away;
    if back && weather.map == s.game.map {
        let (shaded, foggy) = (super::daynight_scene::weather_shade(&s, &session), super::daynight_scene::weather_fog(&s, &session) && !misted.1);
        let weather = &mut *weather;
        weather.frame = field.game_frames;
        weather.gamma = w::Gamma::entered(shaded);
        weather.fog = w::Fog::entered(foggy);
    }
    let state = &mut session.state;
    if weather.map != s.game.map {
        if state.weather_map != s.game.map {
            (state.weather, state.weather_next, state.weather_map) = (None, None, String::new());
        }
        let (shaded, foggy) = (super::daynight_scene::weather_shade(&s, &session), super::daynight_scene::weather_fog(&s, &session) && !misted.1);
        let weather = &mut *weather;
        weather.map = s.game.map.clone();
        weather.frame = field.game_frames;
        weather.gamma = w::Gamma::entered(shaded);
        weather.fog = w::Fog::entered(foggy);
    } else if state.weather.is_some() && state.weather_map.is_empty() {
        state.weather_map = s.game.map.clone();
    }
    let (shaded, foggy) = (super::daynight_scene::weather_shade(&s, &session), super::daynight_scene::weather_fog(&s, &session) && !misted.1);
    while weather.frame < field.game_frames {
        weather.frame += 1;
        weather.gamma.frame(shaded);
        weather.fog.frame(foggy);
    }
    let (world, actor) = if battle.active {
        (0., 0.)
    } else {
        (1. - weather.gamma.factor_of(w::Palette::World), 1. - weather.gamma.factor_of(w::Palette::Actor))
    };
    if line.0.shade.x != world || line.0.shade.y != actor {
        line.0.shade = Vec4::new(world, actor, 0., 0.);
    }
}

/// A piece of the tile kit wearing its material in the field shader while the map is shaded: what it wore, to put back.
#[derive(Component)]
pub(super) struct ShadePlain(Handle<StandardMaterial>);

/// The tile kit's own pieces (the map's palettes drawn with standard materials: `presentation::Art::world_materials`) take the shade in the
/// field shader's last step, as every other world material does: while the gamma index is above 0 each such piece wears its material in the
/// field shader (`letsgo_material::plain`, kind 0: the normal table); a change to the standard material (the water's moving texture) is
/// copied into the one it wears; once the index is back at 0 the standard material is put back, unless SWEET SCENT's red is on: the piece
/// then stays in the field shader (it reads the red too) and is handed to the scent's own (`field_screen::ScentPlain`), which puts the
/// standard material back when the scent is over. (A piece the scent wrapped first already reads the shade; when the scent puts it back
/// while the map is shaded, this system runs after it in the same frame and wraps it again: main.rs.)
#[allow(clippy::too_many_arguments)]
pub(super) fn shade_plain(
    mut c: Commands,
    weather: Res<Weather>,
    field: Res<Field>,
    art: Option<Res<super::presentation::Art>>,
    fade: Option<Res<FadeBuffer>>,
    standard: Res<Assets<StandardMaterial>>,
    mut wrapped: ResMut<Assets<FieldMaterial>>,
    mut changed: MessageReader<AssetEvent<StandardMaterial>>,
    (pieces, worn): (Query<(Entity, &MeshMaterial3d<StandardMaterial>), Without<ShadePlain>>, Query<(Entity, &ShadePlain)>),
    mut cache: Local<HashMap<AssetId<StandardMaterial>, Handle<FieldMaterial>>>,
) {
    if weather.gamma.index > 0 {
        let art = art.expect("the map is shaded and the presentation's Art is not there: the kit's pieces cannot take the shade");
        let fade = fade.expect("the map is shaded and the fade buffer is not there: the kit's pieces cannot take the shade");
        for event in changed.read() {
            if let AssetEvent::Modified { id } = event {
                if let (Some(h), Some(base)) = (cache.get(id), standard.get(*id)) {
                    if let Some(m) = wrapped.get_mut(h) {
                        m.base = base.clone();
                    }
                }
            }
        }
        let world: HashSet<AssetId<StandardMaterial>> = art.world_materials().iter().map(Handle::id).collect();
        for (e, m) in &pieces {
            if !world.contains(&m.0.id()) {
                continue;
            }
            let base = standard.get(&m.0).unwrap_or_else(|| panic!("a kit piece's standard material {:?} is not in the assets: it cannot take the shade", m.0.id()));
            let handle = cache.entry(m.0.id()).or_insert_with(|| wrapped.add(letsgo_material::plain(base, &fade, false))).clone();
            c.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().try_insert((MeshMaterial3d(handle), ShadePlain(m.0.clone())));
        }
    } else {
        changed.clear();
        if !worn.is_empty() {
            for (e, kept) in &worn {
                if field.sweet_use.is_some() {
                    c.entity(e).remove::<ShadePlain>().try_insert(super::field_screen::ScentPlain(kept.0.clone()));
                } else {
                    c.entity(e).remove::<(MeshMaterial3d<FieldMaterial>, ShadePlain)>().try_insert(MeshMaterial3d(kept.0.clone()));
                }
            }
            cache.clear();
        }
    }
}

/// The fog layer's two values for the shader: `look` (eva, evb as fractions) and `place` (`fogHScrollPosX`, and the camera's y offset taken
/// to a byte, in FireRed's pixels). The camera's sprite offset is the player as he is drawn (`displayed`, in cells: 16 pixels each), so the
/// fog moves pixel by pixel as he walks (field_weather_effects.c 1332: `fogHScrollPosX = (gSpriteCoordOffsetX - fogHScrollOffset) & 0xFF`;
/// FogHorizontalSpriteCallback's `y2 = (u8)gSpriteCoordOffsetY`).
fn layer(fog: &w::Fog, displayed: Vec3) -> (Vec4, Vec4) {
    let look = Vec4::new(f32::from(fog.blend.eva) / 16., f32::from(fog.blend.evb) / 16., 0., 0.);
    let place = Vec4::new(w::fog_pos_x(-displayed.x * CELL_PX, fog.scroll), w::fog_offset_y(-displayed.z * CELL_PX), 0., 0.);
    (look, place)
}

/// The sheet on the floor: as wide as the map, the fog picture repeating every 64 of FireRed's pixels (four cells) and scrolling as the
/// screen's layer does; it lies at the height the player stands at.
fn lay_sheet(c: &mut Commands, level: f32, s: &Simulation, server: &AssetServer, weather: &mut Weather, meshes: &mut Assets<Mesh>, sheets: &mut Assets<StandardMaterial>, moved: &mut Query<&mut Transform>) {
    let map = s.world.map(&s.game.map);
    let size = Vec2::new(map.width() as f32, map.height() as f32);
    let tint = floor_tint(weather.fog.blend, level);
    let slide = -(weather.fog.scroll as f32) / 64.;
    let cells = CELL_PX / 64.;
    let uv = bevy::math::Affine2 { matrix2: bevy::math::Mat2::from_diagonal(size * cells), translation: Vec2::new(slide, 0.) };
    let at = Vec3::new(size.x / 2. - 0.5, s.displayed.y + SHEET_LIFT, size.y / 2. - 0.5);
    match &weather.sheet {
        Some(sheet) => {
            if let Some(m) = sheets.get_mut(&sheet.material) {
                m.base_color = tint.into();
                m.uv_transform = uv;
            }
            if let Ok(mut t) = moved.get_mut(sheet.entity) {
                t.translation = at;
            }
        }
        None => {
            let picture = server.load_with_settings(FILE, |settings: &mut bevy::image::ImageLoaderSettings| {
                settings.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
                    address_mode_u: bevy::image::ImageAddressMode::Repeat,
                    address_mode_v: bevy::image::ImageAddressMode::Repeat,
                    ..bevy::image::ImageSamplerDescriptor::linear()
                });
            });
            let material = sheets.add(StandardMaterial { base_color: tint.into(), base_color_texture: Some(picture), unlit: true, alpha_mode: AlphaMode::Premultiplied, uv_transform: uv, depth_bias: FOG_FIRST, ..default() });
            let mesh = meshes.add(Plane3d::new(Vec3::Y, size / 2.).mesh());
            let entity = c.spawn((Mesh3d(mesh), MeshMaterial3d(material.clone()), Transform::from_translation(at), bevy::light::NotShadowCaster)).id();
            weather.sheet = Some(Sheet { entity, material, map: s.game.map.clone() });
        }
    }
}

/// The fog's node over the scene's picture: there exactly while the fog's sprites are (not in a battle, whose scene is its own).
pub(super) fn fog_layer(
    mut c: Commands,
    s: Res<Simulation>,
    battle: Res<battle_screen::Screen>,
    scene: Res<SceneTarget>,
    server: Res<AssetServer>,
    mut weather: ResMut<Weather>,
    mut materials: ResMut<Assets<WeatherMaterial>>,
    (mut meshes, mut sheets): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut moved: Query<&mut Transform>,
    (zone, indoors): (Option<Res<super::zone_scene::ZoneSun>>, Option<Res<super::daynight_scene::Indoors>>),
) {
    let under = under_the_people(weather.made);
    if !weather.fog.shown() || battle.active || !under || weather.sheet.as_ref().is_some_and(|sh| sh.map != s.game.map) {
        if let Some(sheet) = weather.sheet.take() {
            c.entity(sheet.entity).despawn();
        }
    }
    if !weather.fog.shown() || battle.active || under {
        if let Some((node, _)) = weather.node.take() {
            c.entity(node).despawn();
        }
        if !(weather.fog.shown() && !battle.active) {
            return;
        }
        let level = firered_native_prototype::daynight::place_level(zone.as_ref().and_then(|z| z.2), indoors.is_some_and(|i| i.0), false, false);
        lay_sheet(&mut c, level, &s, &server, &mut weather, &mut meshes, &mut sheets, &mut moved);
        return;
    }
    let picture = weather
        .picture
        .get_or_insert_with(|| {
            assert!(
                super::models::asset_root().join(FILE).is_file(),
                "the fog's {FILE} is not in the player's file: Setup makes it from the ROM, so this is an import fault"
            );
            server.load(FILE)
        })
        .clone();
    let (look, place) = layer(&weather.fog, s.displayed);
    match weather.node.as_ref() {
        Some((_, handle)) => {
            let m = materials.get_mut(handle).expect("the fog layer's material is gone while its node is up");
            m.look = look;
            m.place = place;
        }
        None => {
            let material = materials.add(WeatherMaterial { look, place, scene: scene.0.clone(), fog: picture });
            let node = c
                .spawn((
                    MaterialNode(material.clone()),
                    Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() },
                    // Over the scene (-100), under the field's HUD and every menu.
                    GlobalZIndex(-99),
                ))
                .id();
            weather.node = Some((node, material));
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn blend_of(eva: u8, evb: u8) -> w::FogBlend {
        let mut blend = w::FogBlend::default();
        blend.set(eva, evb);
        blend
    }

    /// In a place made as Let's Go made it the fog lies on the floor, under the people and behind the walls (FireRed blends its fog
    /// sprites with the map only: the people stand clear over them), at FireRed's own blend: 12/16 of the fog over 8/16 of the floor.
    /// Elsewhere it is the screen's layer, as before.
    #[test]
    fn a_made_places_fog_lies_under_the_people_at_firereds_blend() {
        assert!(!under_the_people(false), "the plain blocks keep the screen's layer");
        assert!(under_the_people(true));
        let tint = floor_tint(blend_of(12, 8), 1.);
        assert_eq!((tint.red, tint.green, tint.blue, tint.alpha), (0.75, 0.75, 0.75, 0.5), "added: fog 12/16, the floor behind 1 - 0.5");
        assert_eq!(floor_tint(blend_of(0, 16), 1.).alpha, 0., "no fog, the floor as it is");
    }

    /// BUG: in the Lost Cave the floor was a white sheet: the sheet is unlit, so it stayed as bright as day in a cave lit at 0.3 of it.
    /// The fog is as bright as the place it lies in.
    #[test]
    fn a_caves_fog_is_as_dim_as_the_cave() {
        let tint = floor_tint(blend_of(12, 8), 0.3);
        assert!((tint.red - 0.225).abs() < 1e-6 && (tint.blue - 0.225).abs() < 1e-6, "{tint:?}");
        assert_eq!(tint.alpha, 0.5, "the floor behind keeps FireRed's half");
    }

    /// BUG-5e1a7c82: LOST CAVE's floor ended in a hard line at a way out. The sheet as `lay_sheet` lays it carries the bias that draws it
    /// ahead of the other see-through things.
    #[test]
    fn the_laid_fog_sheet_is_drawn_ahead_of_the_other_see_through_things() {
        use bevy::ecs::system::RunSystemOnce;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let game = firered_native_prototype::Game::new(&world, "pallet");
        let mut app = App::new();
        app.add_plugins((bevy::app::TaskPoolPlugin::default(), bevy::asset::AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_resource::<Weather>()
            .insert_resource(Simulation {
                went_through: false,
                free: firered_native_prototype::free::Controller::new(&game),
                free_vector: [0.; 2],
                free_active: false,
                free_prev: None,
                world,
                game,
                displayed: Vec3::ZERO,
                blend: true,
                ticks: 0,
                accumulator: 0.,
                controls: firered_native_prototype::Input::default(),
                moving: false,
                dirty: false,
            });
        app.world_mut()
            .run_system_once(|mut c: Commands, server: Res<AssetServer>, s: Res<Simulation>, mut weather: ResMut<Weather>, mut meshes: ResMut<Assets<Mesh>>, mut sheets: ResMut<Assets<StandardMaterial>>, mut moved: Query<&mut Transform>| {
                lay_sheet(&mut c, 1., &s, &server, &mut weather, &mut meshes, &mut sheets, &mut moved)
            })
            .expect("the sheet is laid");
        let handle = app.world().resource::<Weather>().sheet.as_ref().expect("a sheet").material.clone();
        assert_eq!(app.world().resource::<Assets<StandardMaterial>>().get(&handle).expect("its material").depth_bias, FOG_FIRST);
    }

    /// Whether the fog sheet of a `wide` by `deep` room is drawn before a way out's black skin standing at `skin` with its bias of 0.5, from
    /// every look and pitch: the engine sorts by the view depth of one point plus the bias, the lower drawn first.
    fn fog_is_first(wide: f32, deep: f32, skin: Vec3) {
        let fog = Vec3::new(wide / 2. - 0.5, SHEET_LIFT, deep / 2. - 0.5);
        for look in 0..360 {
            for step in 1..=24 {
                let (sin, cos) = (look as f32).to_radians().sin_cos();
                let pitch = step as f32 * 0.05;
                let ahead = Vec3::new(-sin * pitch.cos(), -pitch.sin(), -cos * pitch.cos());
                let (sheet, black) = (-ahead.dot(fog) + FOG_FIRST, -ahead.dot(skin) + 0.5);
                assert!(sheet < black, "{wide} by {deep}, skin at {skin}, look {look}, pitch {pitch}: {sheet} {black}");
            }
        }
    }

    #[test]
    fn the_fog_is_drawn_before_a_way_out_s_dark_from_every_look() {
        fog_is_first(11., 11., Vec3::ZERO);
    }

    #[test]
    fn the_fog_is_drawn_first_in_the_largest_map_with_fog_weather() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let largest = world.maps.iter().filter(|m| m.weather == w::FOG).max_by_key(|m| m.width() + m.height()).expect("a map with fog");
        let (wide, deep) = (largest.width() as f32, largest.height() as f32);
        for skin in [Vec3::ZERO, Vec3::new(wide, 0., 0.), Vec3::new(0., 0., deep), Vec3::new(wide, 0., deep)] {
            fog_is_first(wide, deep, skin);
        }
    }

    /// The same bias in the depth buffer (reverse Z, near plane 0.1, 32-bit float) moves the sheet a small part of its lift at 30 cells.
    #[test]
    fn the_fog_s_bias_moves_the_sheet_far_less_than_its_lift() {
        let (near, far) = (0.1f32, 30f32);
        let step = 2f32.powi((near / far).log2().floor() as i32 - 23);
        let moved = far * far / near * step * FOG_FIRST.abs();
        assert!(moved < SHEET_LIFT / 10., "{moved}");
    }

    /// The test app's part: the weather's resources and its two systems after the field's update, as main.rs has them; the kit's one
    /// material (`Art::world_materials`) is returned.
    pub(in crate) fn add(app: &mut App) -> Handle<StandardMaterial> {
        let mut standard = Assets::<StandardMaterial>::default();
        let kit = standard.add(StandardMaterial::default());
        app.insert_resource(standard)
            .init_resource::<Assets<FieldMaterial>>()
            .init_resource::<Assets<bevy::render::storage::ShaderStorageBuffer>>()
            .add_message::<AssetEvent<StandardMaterial>>()
            .init_resource::<FadeLine>()
            .init_resource::<Weather>()
            .init_resource::<super::super::bag_screen::BagScreen>()
            .init_resource::<super::super::trainer_card::TrainerCard>()
            .init_resource::<super::super::pokedex_screen::PokedexScreen>()
            .init_resource::<super::super::town_map_screen::TownMapScreen>()
            .init_resource::<super::super::hall_of_fame_screen::HallOfFameScreen>()
            .init_resource::<super::super::fame_screen::FameScreen>()
            .insert_resource(super::super::presentation::Art::kit_only(kit.clone()))
            .add_systems(Update, (step, shade_plain).chain().after(super::super::field_screen::update));
        app.init_resource::<FadeBuffer>();
        kit
    }

    pub(in crate) fn shade(app: &App) -> Vec4 {
        app.world().resource::<FadeLine>().0.shade
    }

    pub(in crate) fn fog(app: &App) -> w::Fog {
        app.world().resource::<Weather>().fog
    }

    pub(in crate) fn layer_of(app: &App, displayed: Vec3) -> (Vec4, Vec4) {
        layer(&app.world().resource::<Weather>().fog, displayed)
    }
}
