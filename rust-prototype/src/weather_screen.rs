//! The field's weather on the picture (field_weather.c, field_weather_effects.c; the numbers are weather.rs): the shade of the forests, the Mansion
//! and Navel Rock's summit, and the horizontal fog of the Pokemon Tower's upper floors and the Lost Cave.
//!
//! - the SHADE is the gamma shift on the palettes (ApplyGammaShift, field_weather.c 442-475), so it is done per palette, which here is per
//!   material (orchestrator call 12-07: per-material = per-palette): the world's materials (the field and Let's Go material: ground, buildings,
//!   trees, water) take the normal table, each channel times `(256 - 16 * index) / 256` (index 3: 208/256); the actors' materials (the player,
//!   NPCs, following Pokemon, the special NPC: the GAMMA_ALT slots of sBasePaletteGammaTypes 93-125) take the alt table, which is the channel
//!   itself for the first three entries (285-296), so they are not shaded at index 3 (this game draws no reflections). The index
//!   steps toward the map's weather every 20 frames (`weather::Gamma`); `drive` writes both factors into the one buffer every field
//!   material reads (`letsgo_material::FadeParams::e`), and the field shader applies the one that is its own. No full-screen pass shades.
//! The scene is one image shown full-window behind the HUD (presentation.rs), as for the poison's mosaic (mosaic.rs): the fog is one
//! full-window node over that picture that reads it and draws it again, in the display's own colours, as FireRed's weather does:
//! - the FOG is BLDALPHA's blend of the fog sprites (OBJ alpha blend): `fog * eva/16 + behind * evb/16`, clipped per channel, eva and evb fading
//!   from (0, 16) to (12, 8) by Weather_UpdateBlend (`weather::FogBlend`), over the lattice the 20 sprites make (`weather::fog_texel`), scrolling one pixel
//!   every 4 frames and moving with the camera. The fog's picture is made from the player's file by Setup (import_battle_art.py weather_fog_art);
//!   a missing one is an import fault and stops here.
//! The HUD and every menu are above it: FireRed's text palettes are not shifted.
use super::battle_screen;
use super::display::SceneTarget;
use super::persistence;
use super::Simulation;
use bevy::asset::uuid_handle;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};
use firered_native_prototype::weather as w;

const SHADER: Handle<Shader> = uuid_handle!("a27e9b04-3c18-4d65-b0f2-5e8d71c3a96b");
const FILE: &str = "battle/weather_fog_horizontal.png";
/// A cell of the map is 16 pixels on FireRed's screen.
const CELL_PX: i32 = 16;

const WGSL: &str = r#"
#import bevy_ui::ui_vertex_output::UiVertexOutput

// the fog's eva and evb (sixteenths as fractions), and whether the fog is there (1) or not (0)
@group(1) @binding(0) var<uniform> look: vec4<f32>;
// the fog layer's place: pos_x and the camera's y offset, in FireRed's pixels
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

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    var d = to_display(textureSampleLevel(scene, scene_sampler, in.uv, 0.0).rgb);
    if (look.z > 0.5) {
        let p = vec2<i32>(floor(in.uv * vec2<f32>(240.0, 160.0)));
        let tx = ((p.x - i32(place.x)) % 64 + 64) % 64;
        let ty = ((p.y - (i32(place.y) & 255)) % 64 + 64) % 64;
        let f = textureLoad(fog, vec2<i32>(tx, ty), 0);
        if (f.a > 0.5) {
            d = min(vec3<f32>(1.0), to_display(f.rgb) * look.x + d * look.y);
        }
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

/// The weather's own clock and state: FireRed's frames, the shade's gamma index, the fog's blend and scroll, and the node showing them.
#[derive(Resource, Default)]
pub(super) struct Weather {
    map: String,
    frames: f64,
    gamma: w::Gamma,
    fog: w::FogBlend,
    /// `fogHScrollOffset`: one more every 4 frames.
    scroll: i32,
    scroll_counter: u32,
    node: Option<(Entity, Handle<WeatherMaterial>)>,
    /// The fog's picture, loaded the first time a fog is shown.
    picture: Option<Handle<Image>>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    s: Res<Simulation>,
    session: Res<persistence::Session>,
    battle: Res<battle_screen::Screen>,
    time: Res<Time<Real>>,
    scene: Res<SceneTarget>,
    server: Res<AssetServer>,
    mut weather: ResMut<Weather>,
    mut materials: ResMut<Assets<WeatherMaterial>>,
    mut line: ResMut<super::letsgo_material::FadeLine>,
    (art, mut standard, mut originals, mut tinted): (
        Option<Res<super::presentation::Art>>,
        ResMut<Assets<StandardMaterial>>,
        Local<std::collections::HashMap<AssetId<StandardMaterial>, Color>>,
        Local<f32>,
    ),
) {
    let (shaded, foggy) = (super::daynight_scene::weather_shade(&s, &session), super::daynight_scene::weather_fog(&s, &session));
    // A map is entered with its own shade already on (FadeInScreenWithWeather: gammaIndex = 3); a fog fades in from clear.
    if weather.map != s.game.map {
        weather.map = s.game.map.clone();
        weather.gamma = w::Gamma::entered(shaded);
    }
    weather.frames += f64::from(time.delta_secs()) * firered_native_prototype::TICK_HZ;
    while weather.frames >= 1. {
        weather.frames -= 1.;
        weather.gamma.frame(shaded);
        weather.fog.frame(foggy);
        weather.scroll_counter += 1;
        if weather.scroll_counter > 3 {
            weather.scroll_counter = 0;
            weather.scroll += 1;
        }
    }
    // The shade goes into the world's and the actors' materials (a battle is not the field's palettes: no shade there).
    let (world, actor) = if battle.active {
        (0., 0.)
    } else {
        (1. - weather.gamma.factor_of(w::Palette::World), 1. - weather.gamma.factor_of(w::Palette::Actor))
    };
    if line.0.e.x != world || line.0.e.y != actor {
        line.0.e = Vec4::new(world, actor, 0., 0.);
    }
    // The kit's own materials (standard materials: the tile kit's ground, cliffs, stone, colours, water) are the same palettes without the Let's
    // Go shader: each is tinted by the normal table's factor in the display's colours (a white tint of that display value, in linear).
    if let Some(art) = art {
        let keep = 1. - world;
        if *tinted != keep {
            *tinted = keep;
            let linear = if keep <= 0.04045 { keep / 12.92 } else { ((keep + 0.055) / 1.055).powf(2.4) };
            for handle in art.world_materials() {
                if let Some(m) = standard.get_mut(&handle) {
                    let base = *originals.entry(handle.id()).or_insert(m.base_color);
                    let c = base.to_linear();
                    m.base_color = Color::LinearRgba(LinearRgba { red: c.red * linear, green: c.green * linear, blue: c.blue * linear, alpha: c.alpha });
                }
            }
        }
    }
    let on = weather.fog.shown() && !battle.active;
    if !on {
        if let Some((node, _)) = weather.node.take() {
            c.entity(node).despawn();
        }
        return;
    }
    let picture = if weather.fog.shown() {
        let picture = weather.picture.get_or_insert_with(|| {
            assert!(
                super::models::asset_root().join(FILE).is_file(),
                "the fog's {FILE} is not in the player's file: Setup makes it from the ROM, so this is an import fault"
            );
            server.load(FILE)
        });
        picture.clone()
    } else {
        Handle::default()
    };
    let at = s.game.position;
    let pos_x = w::fog_pos_x(-at.0 * CELL_PX, weather.scroll);
    let (eva, evb) = (f32::from(weather.fog.eva) / 16., f32::from(weather.fog.evb) / 16.);
    let look = Vec4::new(eva, evb, if weather.fog.shown() { 1. } else { 0. }, 0.);
    let place = Vec4::new(pos_x as f32, (-at.1 * CELL_PX) as f32, 0., 0.);
    match weather.node.as_ref() {
        Some((_, handle)) => {
            if let Some(m) = materials.get_mut(handle) {
                m.look = look;
                m.place = place;
                if weather.fog.shown() && m.fog != picture {
                    m.fog = picture;
                }
            }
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
