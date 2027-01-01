//! Let's Go field shading (Settings H / `letsgo_shading`, default on).
//! tools/letsgo/gf2glb.py writes each Let's Go material's real texture set and parameters
//! into glTF material extras (`lg`); this swaps those glTF StandardMaterials for
//! `FieldMaterial` (assets/shaders/letsgo_field.wgsl). People and Pokémon are drawn with the classic
//! lighting and their shaded side keeps its colour (classic-colour, the default since D-54). Two hidden
//! switches draw them otherwise: `--char-shading classic` (the 0.4.0 look) and `--char-shading letsgo`
//! (Let's Go's own shading, BL-2946, D-48). Also gives every texture mipmaps and anisotropic filtering,
//! which removes the distant shimmer.
use super::*;
use bevy::math::Affine2;
use bevy::gltf::{GltfAssetLabel, GltfMaterialExtras};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::render::render_resource::{AsBindGroup, DepthBiasState, ShaderType, TextureFormat};
use bevy::shader::ShaderRef;
use std::collections::{HashMap, HashSet};

pub(super) type FieldMaterial = ExtendedMaterial<StandardMaterial, LgExt>;

/// The material's slot 4 holds a picture (bit i of the flags is slot i); the masked flame's first mask picture.
const F_T4: u32 = 16;
/// Rule C (BUG-74a32a17): made rock that carries the ground under it (the importer's second UV set) is lowered in the camera's way, never thinned.
const F_LOWERED: u32 = 64;
/// How high a lowered wall stands over its ground at the line.
#[cfg(test)]
const STUMP: f32 = 0.3;
const LOWERED: Handle<Shader> = bevy::asset::uuid_handle!("5a0c7d31-9e24-4b8f-a1d6-3c58e0f2b946");
pub(super) fn lowered_shader(mut shaders: ResMut<Assets<Shader>>) {
    // (inserted by hand, as mosaic.rs: it is part of the program, no file of an install)
    let _ = shaders.insert(LOWERED.id(), Shader::from_wgsl(include_str!("../shaders/letsgo_lowered.wgsl"), "letsgo_lowered.wgsl"));
}
const F_ON: u32 = 256;
const F_BLEND5: u32 = 512;
const F_SIDE_UV1: u32 = 1024;
const F_CLOUD: u32 = 2048;
/// People and Pokemon shaded the Let's Go way (`--char-shading letsgo`, BL-2946); without it they keep
/// the PBR shading with a rim (D-48).
const F_LETSGO_CHAR: u32 = 4096;
/// Look report pictures (tools/model_sheet.py): a character's colour texture unlit; how much each pixel
/// faces the light.
pub(super) const F_LOOK_ALBEDO: u32 = 8192;
pub(super) const F_LOOK_LIGHT: u32 = 16384;
/// Classic shading whose shaded side keeps its colour (the default, D-54; BL-2954, D-49).
const F_CLASSIC_COLOUR: u32 = 32768;
/// Foliage (Let's Go's tree and tall-grass shaders, BL-3047 LS-14a): shaded as one soft mass the Let's Go
/// way, the shaded side in the material's own shadow colour, rather than leaf card by leaf card.
const F_FOLIAGE: u32 = 65536;
/// An eye material (BL-3222): Let's Go paints the pupil and the lid line near-black into the eye's own picture, so the
/// lighting's additions that do not scale with the colour (the specular highlight, the rim) must not grey them: such a
/// material has no specular and no rim, and is lit by the same sun, ambient light and shadow as the body.
const F_EYE: u32 = 131072;
/// A Pokemon material (BL-3222, the body-material eyes): the lighting's specular and rim do not lift a texel that is
/// painted dark in the picture. Thirteen kinds paint their eyes into a body picture, with no eye material of their own
/// (Let's Go has no separate eye layer or mask for them), so no material name tells their eye; the picture does.
const F_PAINTED_DARKS: u32 = 262144;
/// The encounter grass's own pieces (their tufts are cleared off a battle's strip, BS-2).
const F_GRASS: u32 = 524288;
/// A building's own pieces (the importer's `building` extra): the camera's fade thins them by the building's rule (cutaway.rs, C41).
const F_BUILDING: u32 = 1048576;
/// The player's own materials: SWEET SCENT's red leaves out exactly his sprite's palette (`field_screen::sweet_keep_player`).
const F_SCENT_KEEP: u32 = 2097152;
/// A person's or Pokemon's piece worn in a plain material while SWEET SCENT is on: the shader reddens it with the object palettes' value
/// (`FadeParams::e.y`), as it does every KIND_CHAR material.
const F_SCENT_OBJECT: u32 = 4194304;
/// Leaves (the importer's `foliage` extra, D-862): a tree, a hedge row or a plant is cleared whole as the camera comes up to it, at any height (cutaway.rs).
const F_LEAVES: u32 = 8388608;
/// An overlay decal (`is_overlay_decal`): only the pipeline reads this bit (its depth bias), the shader never does.
const F_DECAL: u32 = 16777216;
/// A room's pool surface (`pool_water`): the sea's water look in a lighter pool tone (letsgo_field.wgsl).
const F_POOL: u32 = 33554432;
/// A Let's Go grass card (`is_grass_card`): lit by its own normal on both faces, casts no shadow (letsgo_field.wgsl).
const F_CARD: u32 = 67108864;
/// A flat ground or paving piece (`is_flat_ground`): the camera-line fade (S-12) never thins it (letsgo_field.wgsl, cutaway::fades_piece).
const F_FLAT: u32 = 134217728;
/// A Let's Go hedge (`is_hedge`: FieldTreeShader01): its leaf cards get the material's own rim colour (letsgo_field.wgsl, foliage_shading); a tree's are as before.
const F_HEDGE: u32 = 268435456;
/// The material is drawn with its picture read from the bottom (`picture_turn`, v -> 1 - v): Rust only, the shader never reads it; the scene
/// animation (scene_anim.rs) reads it so a moving picture keeps its turn.
const F_V_TURNED: u32 = 536870912;

/// 1 on an outdoor object, which Let's Go lights by its own second light (lights.json, default set); it rides `white.z`, which only
/// people, Pokemon and leaves use for anything else.
fn own_light(kind: u32, shader: &str) -> f32 {
    let object = ["FieldObjectShader", "FieldDefaultShader", "FieldWindowShader"].iter().any(|s| shader.starts_with(s));
    if kind == KIND_PLAIN && object && !shader.ends_with("_room") { 1.0 } else { 0.0 }
}
/// The importer's made rock worn as the plain glTF material wore it (`fade_made_rock`): the camera-line fade reaches it and nothing else of the field look does,
/// not F_ON's gain and rim, not SWEET SCENT's red, not the weather's shade, and `toggle` leaves it alone.
const F_PLAIN: u32 = 1 << 30;
/// Whether a Let's Go shader is the hedge's (FieldTreeShader01). A broadleaf tree (04, 05), a conifer (02) and the grass cards are not.
fn is_hedge(shader: &str) -> bool {
    shader == "FieldTreeShader01"
}
/// Whether a field material (gf2glb's "<name>|<texture>") is ground or paving by the importer's kinds table (`scenery_kinds.kind`).
fn is_flat_ground(material: &str) -> bool {
    static KINDS: std::sync::OnceLock<sky_band::Kinds> = std::sync::OnceLock::new();
    KINDS.get_or_init(|| sky_band::Kinds::load().expect("letsgo_kinds.json reads")).is_ground(sky_band::letsgo_name(material))
}
/// A plain object's kind (letsgo_field.wgsl names it the same).
const KIND_PLAIN: u32 = 0;
const KIND_TREE: u32 = 3;
const KIND_BLEND2: u32 = 4;
const KIND_WATER: u32 = 5;
const KIND_WAVE: u32 = 6;
const KIND_SKY: u32 = 7;
const KIND_CHAR: u32 = 8;
const KIND_FIRE: u32 = 9;
/// The gas of Gastly, Koffing and Weezing (BL-2931 E2, D-82): the smoke-mask mesh drawn see-through, its
/// mask atlas as soft edges, the fill's smoke texture in two sliding layers, the kind's own colours.
const KIND_GAS: u32 = 10;
/// Brightness of a fully sun-lit white surface after exposure (see shader `L`).
const LIGHT_REF: f32 = 1.2;
/// x: shadow colour gain, y: rim gain, z: overall gain, w: vertex colour on plain objects.
const TUNE: Vec4 = Vec4::new(1.7, 0.6, 0.93, 1.0);
/// People and Pokemon with `--char-shading letsgo` (BL-2946, D-46). x: the lit side's level against LIGHT_REF (the field's sun and
/// ambient light then draw the lit side at the colour texture's own lightness); y: rim gain (the rim is
/// the surface's colour, as strong as the outline against grass needs); z: overall gain.
const CHAR_TUNE: Vec4 = Vec4::new(0.95, 0.8, 0.93, 1.0);

/// How people and Pokemon are shaded (`char_flags`). By default a Pokemon is classic-colour (D-54: classic lighting, the shaded
/// side's colour from the texture) and a person Let's Go's own way. Hidden switches, with no Settings row: `--char-shading classic` (the
/// 0.4.0 look, grey in the shade) and `--char-shading letsgo` (Let's Go's own shading, D-48).
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub(super) struct CharShading {
    pub letsgo: bool,
    pub classic_colour: bool,
    /// The model effects the import keeps (BL-2931: the gas of Gastly, Koffing and Weezing): drawn by default,
    /// and hidden only with `--no-model-effects`.
    pub effects: bool,
}

impl Default for CharShading {
    fn default() -> Self {
        Self { letsgo: false, classic_colour: true, effects: true }
    }
}

impl CharShading {
    /// From `--char-shading <classic | classic-colour | letsgo>`; without it (or with any other value),
    /// the default.
    pub(super) fn from_args(args: &[String]) -> Self {
        let effects = !args.iter().any(|a| a == "--no-model-effects");
        let shading = match args.iter().position(|a| a == "--char-shading").and_then(|i| args.get(i + 1)).map(String::as_str) {
            Some("classic") => Self { letsgo: false, classic_colour: false, effects },
            Some("letsgo") => Self { letsgo: true, classic_colour: false, effects },
            _ => Self::default(),
        };
        Self { effects, ..shading }
    }

    /// The switch's name, as the pictures and reports record it.
    pub(super) fn name(&self) -> &'static str {
        match (self.letsgo, self.classic_colour) {
            (true, _) => "letsgo",
            (false, true) => "classic-colour",
            (false, false) => "classic",
        }
    }
}

/// The look sheet's picture mode only for one model's materials (its glTF path), so the other people
/// and Pokemon in the picture stay as they are and the subject can be told apart.
#[derive(Resource, Default)]
pub(super) struct LookOnly(pub Option<String>);

/// An eye material, told by its own name in the model: every Let's Go eye material of a Pokemon (Eye, EyeL, EyeR, EyeA,
/// LEye...) and of a person (eye) has "eye" in its name.
fn is_eye_material(name: Option<&str>) -> bool {
    name.is_some_and(|n| n.to_ascii_lowercase().contains("eye"))
}

/// Which shading a person's or a Pokemon's material takes. A person takes Let's Go's own (their colour as bright as the scene's sun-lit white, their
/// shade colour turned away): by the standard lighting they stood in grey shade beside a world lit its own way (BUG-3bfe5ac0). A Pokemon keeps the
/// classic brightness in its own colour. `--char-shading classic` is the 0.4.0 look for both, `letsgo` Let's Go's for both.
fn char_flags(kind: u32, pokemon: bool, shading: &CharShading) -> u32 {
    if kind != KIND_CHAR {
        0
    } else if shading.letsgo || (shading.classic_colour && !pokemon) {
        F_LETSGO_CHAR
    } else if shading.classic_colour {
        F_CLASSIC_COLOUR
    } else {
        0
    }
}

/// Whether a material's painted darks are kept (F_PAINTED_DARKS): a Pokemon's (Let's Go's Pokemon shaders all start with
/// "Poke"), never a person's, whose shader and look were counted and looked at on their own (MR-8).
fn keeps_painted_darks(kind: u32, shader: &str) -> bool {
    kind == KIND_CHAR && shader.starts_with("Poke")
}

/// A grass card: a cut-out (Mask), two-sided material of Let's Go's FieldGrassShader01, 02, 04 or 05. Seen from behind, a card whose stored normal is
/// straight up is lit from below by Bevy's back-face rule (ambient only, no sun), and the card shades its neighbours and the ground, which Let's Go switches
/// off on nearly every grass material: so it is lit by its own normal on both faces (letsgo_field.wgsl) and casts no shadow. Tall grass the player walks
/// in (FieldEncGrassShader) is not a card.
fn is_grass_card(shader: &str, alpha_mode: &AlphaMode, double_sided: bool) -> bool {
    shader.starts_with("FieldGrassShader") && matches!(alpha_mode, AlphaMode::Mask(_)) && double_sided
}

/// Whether the entity of a material with these flags casts no shadow (a grass card).
fn casts_no_shadow(flags: u32) -> bool {
    flags & F_CARD != 0
}

/// Light laid on a floor (Cerulean Cave's pools of crystal light, extras.lg.blend "add", BUG-2ade1ce1) casts no shadow.
fn lights_only(mode: AlphaMode) -> bool {
    matches!(mode, AlphaMode::Add)
}

#[cfg(test)]
mod light_pool_tests {
    use super::*;

    #[test]
    fn a_pool_of_light_is_added_and_casts_no_shadow() {
        let (mode, whole) = lg_blend(&serde_json::json!({"shader": "FieldObjectShader_Emission", "blend": "add"})).unwrap().unwrap();
        assert!(lights_only(mode) && !whole, "added with its alpha, on top of the floor");
        assert!(!lights_only(AlphaMode::Mask(0.5)) && !lights_only(AlphaMode::Blend));
    }

    #[test]
    fn a_material_with_a_blend_we_do_not_know_is_drawn_with_its_own_and_said() {
        let (mode, whole, said) = drawn_blend(&serde_json::json!({"blend": "screen"}), AlphaMode::Mask(0.5));
        assert_eq!((mode, whole), (AlphaMode::Mask(0.5), false));
        assert!(said.is_some_and(|s| s.contains("screen")), "and the log names the blend");
    }
}

/// The blend a material is drawn with (`lg_blend`), its own alpha mode where the file says none; and, where it says one we do not know, its
/// own alpha mode again (the nearest known) with what was said, for the log: no part of a room is hidden for it.
fn drawn_blend(lg: &serde_json::Value, own: AlphaMode) -> (AlphaMode, bool, Option<String>) {
    match lg_blend(lg) {
        Ok(Some((mode, whole))) => (mode, whole, None),
        Ok(None) => (own, false, None),
        Err(e) => (own, false, Some(e)),
    }
}

/// The blend `swap` builds a Let's Go material with: from its data, its kind and its standard material's own. With whether its colour is
/// added whole, and what of its data was not understood.
fn built_blend(lg: &serde_json::Value, kind: u32, blend5: bool, own: AlphaMode) -> (AlphaMode, bool, Option<String>) {
    let mut mode = band_blend(kind, whole_water(kind, own));
    if blend5 {
        mode = band_blend(kind, AlphaMode::Blend);
    }
    drawn_blend(lg, mode)
}

/// The one place both paths of `swap` (made and cached) give a card's entity its missing shadow.
fn card_shadow(c: &mut Commands, entity: Entity, flags: u32) {
    if casts_no_shadow(flags) {
        c.entity(entity).try_insert(bevy::light::NotShadowCaster);
    }
}

/// Which glTF file each character material came from (for LookOnly).
#[derive(Resource, Default)]
pub(super) struct LgOwners(HashMap<AssetId<FieldMaterial>, String>);

/// The look report's picture mode for every character material (0, F_LOOK_ALBEDO or F_LOOK_LIGHT).
#[derive(Resource, Default)]
pub(super) struct LookPass {
    pub mode: u32,
}

#[derive(Clone, Copy, ShaderType, Debug, Default, Reflect)]
pub(super) struct LgParams {
    kind: u32,
    flags: u32,
    discard: f32,
    light_ref: f32,
    shadow: Vec4,
    rim_color: Vec4,
    rim: Vec4,
    base: Vec4,
    deep: Vec4,
    scroll_a: Vec4,
    scroll_b: Vec4,
    tune: Vec4,
    /// x: how far the lit colour is mixed to white (0 none, 1 all white). Only the evolution scene sets it (`set_white`).
    /// y: on the sky dome only, how much of the stars shows (0 to 1, TD-7; `tint_skies` sets it from the hour).
    /// w: on a made world's ground, which second picture is laid over the first (`ground_mix`: 0 none).
    white: Vec4,
    /// A stat change's stripes (FireRed's StatsChangeAnimation) over a character: x how much they show (0 none, 1 all), y how far they
    /// have scrolled (metres), z the length of one tile (metres), w 1 for the downward arrows. The three colours: the field, the
    /// arrows' edge, their middle (linear).
    stripe: Vec4,
    stripe_field: Vec4,
    stripe_edge: Vec4,
    stripe_middle: Vec4,
    /// The highlight's colour and strength (make_zone: `gleam`); zero, none.
    gleam: Vec4,
    /// The material's own mip bias (make_zone: `mip_bias`), added to the level every picture of its is read at; 0 none.
    mip_bias: f32,
    /// A conifer's or flower bush's (FieldTreeShader02) other colours of its program (`conifer`): GreenColor with w 1 (the mark that
    /// this material is drawn by that program), DirlightColor and rimColor02; zero on every other material.
    conifer_green: Vec4,
    conifer_light: Vec4,
    conifer_rim: Vec4,
    /// Let's Go's AutoShadow of an object (`auto_shade`): `auto_colour` = ShadowColor with w its strength (0: none), `auto_range` =
    /// Shadow_Min and Shadow_Max in x and y.
    auto_colour: Vec4,
    auto_range: Vec4,
    /// A pane of glass (FieldWindowShader, `glass`): `glass_top` = Color01 less Color02 with w 1 (the mark), `glass_edge` = Min, Max
    /// and Intensity of its sheen from the side.
    glass_top: Vec4,
    glass_edge: Vec4,
    /// The healing machine's ball or pane, drawn by its own program's law (`own_law`): x the ball's glow strength, y and z the
    /// pane's streak level and size (x there 1: the streak's picture read from the top, OUR READING), w 1 the ball, 2 the pane; zero on
    /// every other material.
    own_law: Vec4,
    /// `near_mark`: 1 on the wall the maker adds to a room (`near_side::FOURTH`), 2 on a room's own shell, else 0.
    fourth: f32,
}

/// S-12: the fade's line, in ONE buffer every field material reads (a = eye and strength, b = head and radius): the system
/// writes it once a frame; no material asset changes, so nothing is prepared again.
#[derive(Clone, Copy, ShaderType, Debug, Default)]
pub(super) struct FadeParams {
    a: Vec4,
    b: Vec4,
    /// A battle on the world's strip (BS-2): c the camera's place on the ground and the strip's half width, d the foe's person's place and
    /// 1 while a battle stands there (0: no clearing). The encounter grass is cleared above the ground along it.
    c: Vec4,
    d: Vec4,
    /// SWEET SCENT's red, 0 to 1: x the world's (the background palettes), y the people's and Pokemon's (the object palettes, a frame later);
    /// written by `field_screen::sweet_tint`, kept by `fade`.
    pub(super) e: Vec4,
    /// The field's weather shade (field_weather.c ApplyGammaShift 442-475), written by `weather_screen::step`, not by `fade`: x how much the
    /// normal gamma table takes off a colour (the world's palettes: ground, buildings, trees), y how much the alt table does (the object events'
    /// palettes: the player, NPCs and Pokemon, the special NPC; 0 at every gamma index this game reaches). Stored as what is taken off, so a
    /// zeroed buffer is no shade.
    pub(super) shade: Vec4,
    /// x how far the fade may thin a solid thing on the line (`fade_most`): the shader's cap, 0.85 under an open sky, 1 in a map with no sky.
    f: Vec4,
    /// xy what a world position is moved by to read the made sea's picture (`sea_place`), set by the rebuild.
    pub(super) sea: Vec4,
    /// People and items near RED that are looked at as he is (cutaway::others): xyz the point, w 1 when used.
    others: [Vec4; firered_native_prototype::cutaway::OTHERS_MOST],
}

/// How far S-12 may thin a solid thing on the eye-to-head line: 85 percent under an open sky (a dither that leaves 15), COMPLETELY in a map
/// with no sky (`Map::closed_over`: a cave, or a closed tileset), where the rock between the camera and RED is a cutaway as Let's Go's own
/// cave models are (D-1017, row look-mt-moon-1f-grey-haze-player-faint): the last 15 percent of the rock that fills the lens at a cave's
/// arrival cell lay over the whole picture as a grey screen-door veil. The dithered edge between 0.6 and 1 of the radius stays (the shader's
/// `near`); only the cap inside it changes. A building keeps its own 0.6. (The fade acts only where the map is not `indoor`, so rooms are
/// unchanged.)
pub(super) fn fade_most(closed_over: bool) -> f32 {
    if closed_over { 1. } else { 0.85 }
}

/// The buffer's bytes (a fixed 320: twenty vectors, twelve of them the lines to the people near RED, one the made sea's place), the same layout the shader reads.
fn fade_bytes(params: FadeParams) -> Vec<u8> {
    bevy::render::storage::ShaderStorageBuffer::from(params).data.unwrap_or_default()
}

#[derive(Resource, Clone, bevy::render::extract_resource::ExtractResource)]
pub(super) struct FadeBuffer(pub Handle<bevy::render::storage::ShaderStorageBuffer>);

/// Whether the player stands in a made room or cave: its added wall goes by where the eye is (`near_side::drawn`), so the eye is
/// written to the shader there though nothing fades.
#[derive(Resource, Clone, Copy, Default)]
pub(super) struct InRoom(pub bool);

/// A room's own wall is drawn from behind too, dark there (the owner: "Stay solid"; letsgo_field.wgsl): in the picture only, so that
/// its shadows and depth are as they were.
fn back_drawn(descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor) {
    if !descriptor.vertex.shader_defs.contains(&"PREPASS_PIPELINE".into()) {
        descriptor.primitive.cull_mode = None;
    }
}

/// The material's mark (`LgParams.fourth`): 1 the wall the maker adds, 2 a room's own shell, 0 the rest.
fn near_mark(material: Option<&str>) -> f32 {
    if is_fourth(material) {
        return 1.;
    }
    // Let's Go's own names of a room's shell: the kind, then its number (`frame01_t011r04`, `wall01_com_fs`, `base_frame01_t008r01`);
    // furniture is `bm_...`
    let shell = material.is_some_and(|n| ["wall", "frame", "base", "window", "wood"].iter().any(|kind| {
        n.strip_prefix(kind).is_some_and(|r| r.trim_start_matches(|c: char| c.is_ascii_lowercase() || c == '_').starts_with(|c: char| c.is_ascii_digit()))
    }));
    if shell { 2. } else { 0. }
}

/// A material of a room's fourth wall.
fn is_fourth(material: Option<&str>) -> bool {
    material.is_some_and(|n| n.ends_with(firered_native_prototype::near_side::FOURTH))
}

impl FromWorld for FadeBuffer {
    fn from_world(world: &mut bevy::ecs::world::World) -> Self {
        let mut buffers = world.resource_mut::<Assets<bevy::render::storage::ShaderStorageBuffer>>();
        let mut buffer = bevy::render::storage::ShaderStorageBuffer::from(FadeParams::default());
        // The GPU buffer is made ONCE from this asset and is never made again (the asset is never written after this): it is written
        // in place from the render world (`upload_fade`), which needs COPY_DST. A storage buffer asset that is written again is a NEW
        // GPU buffer (Bevy 0.17.3 bevy_render storage.rs prepare_asset: create_buffer_with_data on every change), and a material's
        // bind group keeps the buffer it was made with, so the shader would never see the new values.
        buffer.buffer_description.usage = bevy::render::render_resource::BufferUsages::STORAGE | bevy::render::render_resource::BufferUsages::COPY_DST;
        FadeBuffer(buffers.add(buffer))
    }
}

/// The fade's line as the main world last wrote it (`fade` writes a to d, `weather_screen::step` the shade): `clear_near_eye` reads it for the pieces drawn with a
/// standard material, and a copy is extracted to the render world, where `upload_fade` writes it into the shared GPU buffer in place.
#[derive(Resource, Clone, Copy, Default, bevy::render::extract_resource::ExtractResource)]
pub(super) struct FadeLine(pub FadeParams);

/// The fade's way to the shader: the line is extracted each frame and written into the one GPU buffer every field material is bound
/// to, at a fixed length and in place, so no bind group is ever made again and no material is touched.
pub(super) struct FadeUpload;

impl Plugin for FadeUpload {
    fn build(&self, app: &mut App) {
        use bevy::render::extract_resource::ExtractResourcePlugin;
        app.init_resource::<FadeLine>().init_resource::<InRoom>()
            .add_plugins((ExtractResourcePlugin::<FadeLine>::default(), ExtractResourcePlugin::<FadeBuffer>::default()));
        if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
            render.add_systems(bevy::render::Render, upload_fade.in_set(bevy::render::RenderSystems::Prepare));
            render.add_systems(bevy::render::Render, steady_see_through.after(bevy::render::RenderSystems::Queue).before(bevy::render::RenderSystems::PhaseSort));
        }
    }
}

fn upload_fade(
    line: Option<Res<FadeLine>>,
    buffer: Option<Res<FadeBuffer>>,
    gpu: Res<bevy::render::render_asset::RenderAssets<bevy::render::storage::GpuShaderStorageBuffer>>,
    queue: Res<bevy::render::renderer::RenderQueue>,
) {
    let (Some(line), Some(buffer)) = (line, buffer) else { return };
    if let Some(on_gpu) = gpu.get(&buffer.0) {
        queue.write_buffer(&on_gpu.buffer, 0, &fade_bytes(line.0));
    }
}

impl LgExt {
    /// Marks this material as the player's own (SWEET SCENT's red does not touch it).
    pub(super) fn keep_from_scent(&mut self) {
        self.p.flags |= F_SCENT_KEEP;
    }
    /// The pictures the material draws with (the ones it has): a material whose picture has not landed draws with the missing-texture fallback or not at all.
    pub(super) fn pictures(&self) -> impl Iterator<Item = &Handle<Image>> {
        [&self.t0, &self.t1, &self.t2, &self.t3, &self.t4, &self.t5, &self.cloud].into_iter().flatten()
    }
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
#[bind_group_data(LgKey)]
pub(super) struct LgExt {
    /// Let's Go's forest shade card: it casts its shadow and is not itself drawn (`only_casts`). No flag bit is left for it.
    caster: bool,
    #[uniform(100)]
    p: LgParams,
    #[texture(101)]
    #[sampler(102)]
    t0: Option<Handle<Image>>,
    #[texture(103)]
    #[sampler(104)]
    t1: Option<Handle<Image>>,
    #[texture(105)]
    #[sampler(106)]
    t2: Option<Handle<Image>>,
    #[texture(107)]
    #[sampler(108)]
    t3: Option<Handle<Image>>,
    #[texture(109)]
    #[sampler(110)]
    t4: Option<Handle<Image>>,
    #[texture(111)]
    #[sampler(112)]
    t5: Option<Handle<Image>>,
    #[texture(113)]
    #[sampler(114)]
    cloud: Option<Handle<Image>>,
    #[storage(115, read_only)]
    fade: Handle<bevy::render::storage::ShaderStorageBuffer>,
}

/// What a field material's pipeline depends on beyond its shader: whether it is an overlay decal (`is_overlay_decal`).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct LgKey {
    decal: bool,
    lowered: bool,
    caster: bool,
    sea: bool,
    /// A room's own wall (`near_mark` 2).
    shell: bool,
}

impl From<&LgExt> for LgKey {
    fn from(e: &LgExt) -> Self {
        LgKey { decal: e.p.flags & F_DECAL != 0, lowered: e.p.flags & F_LOWERED != 0, caster: e.caster, sea: sea_bias(e.p.kind, e.p.flags) != 0., shell: e.p.fourth == 2. }
    }
}

/// BUG-3e9810ab (Charmander's flame was a flat pale shard): the colour and see-through of a Let's Go flame (KIND_FIRE, the FireCore material:
/// Blend0Tex, Blend1Tex and LerpTex, and the colours the importer writes as `base_color` = BaseColor0, the OUTER colour (Charmander: red) and
/// `deep_color` = LayerColor0, the CORE colour (yellow); 50 of the 52 flame materials are so). Two scrolled pictures give the flame's heat (their
/// mean, as the gas mixes its two smoke pictures); the heat runs from the outer colour (none) to the core colour (full); the LerpTex picture is
/// the flame's shape: its value is the see-through (0 = nothing). The shader's `fire()` (letsgo_field.wgsl) is this rule:
/// `mix(base, deep, saturate(0.5 * (a + b)))` and `saturate(shape)`.
#[allow(dead_code)]
pub(super) fn fire_mix(a: f32, b: f32, shape: f32, outer: [f32; 3], core: [f32; 3]) -> [f32; 4] {
    let heat = (0.5 * (a + b)).clamp(0., 1.);
    let mix = |o: f32, c: f32| o + (c - o) * heat;
    [mix(outer[0], core[0]), mix(outer[1], core[1]), mix(outer[2], core[2]), shape.clamp(0., 1.)]
}

/// The soil layer's edge (route14-entrance-torn, cause A). Let's Go lays its dirt as a second, see-through layer (`<material>|<picture>_soil`, kind 1, blended)
/// over the whole ground, its alpha the vertex's soil weight. Drawn as it is, a weight that steps from 1 to 0.18 over one cell is a straight, soft, one-cell
/// ramp, and the 0.17 to 0.18 weight of the lawn is a faint brown wash over all of it. Here the weight is moved by the grey cloud picture (slot 4) read at the
/// pixel's place in the world, then cut between `SOIL_LO` (no soil) and `SOIL_HI` (all soil): the lawn's 0.18 is clean at the cloud's most, a weight of 1 whole at its
/// least (`SOIL_AMP` is the cloud's whole span), and a border is a ragged line the cloud moves by about a quarter of a cell. It is our rule, in Let's Go's manner, not Let's Go's own formula (which lives in its shader program). The shader's `soil_edge` is this
/// function. Only a layer that has a lawn in it (`soil_layer_has_lawn`) takes it: the floor of a cave, a pier or paving, whose weights are all above `SOIL_LAWN_BELOW`, is
/// ground all over and stays as the importer wrote it.
const F_SOIL: u32 = 1 << 31;
pub(super) const SOIL_LO: f32 = 0.4;
pub(super) const SOIL_HI: f32 = 0.8;
pub(super) const SOIL_AMP: f32 = 0.4;
/// A soil layer with a vertex weighing under this has a lawn in it (the lawn's own weights are 0.06 to 0.18; the lowest of any cave floor, pier or paving is 0.32).
pub(super) const SOIL_LAWN_BELOW: f32 = 0.3;
/// Repeats of the cloud picture per world unit (one cell): one picture over four cells.
pub(super) const SOIL_CLOUD_SCALE: f32 = 0.25;
pub(super) fn soil_edge(a: f32, n: f32) -> f32 {
    let x = a + (n - 0.5) * SOIL_AMP;
    let t = ((x - SOIL_LO) / (SOIL_HI - SOIL_LO)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
/// What a soil pixel's alpha becomes: the weight `a` and the cloud picture's red `n`, which is 0.5 (no move) for a material without the slot-4 picture.
pub(super) fn soil_alpha(flags: u32, a: f32, n: f32) -> f32 {
    soil_edge(a, if flags & F_T4 != 0 { n } else { 0.5 })
}
/// Whether a mesh is the importer's soil layer: ground (kind 1) named `<material>|<picture>_soil` (gf2glb writes only that layer both of this kind and blended).
pub(super) fn is_soil_layer(kind: u32, material_name: &str) -> bool {
    kind == 1 && material_name.ends_with("_soil")
}
/// Whether a soil layer has a lawn in it: some vertex weighs under `SOIL_LO`. A layer without one is ground all over (a cave's floor, a pier, paving).
pub(super) fn soil_layer_has_lawn(weights: impl IntoIterator<Item = f32>) -> bool {
    weights.into_iter().any(|w| w < SOIL_LAWN_BELOW)
}
/// The same material with the soil edge on, or None when it is not a blended kind-1 ground material (or has it already).
pub(super) fn with_soil_edge(m: &FieldMaterial) -> Option<FieldMaterial> {
    if m.extension.p.rim.w > 0.5 {
        return None; // Let's Go's own mask is this layer's edge (soil_mask)
    }
    let p = &m.extension.p;
    (p.kind == 1 && matches!(m.base.alpha_mode, AlphaMode::Blend) && p.flags & F_SOIL == 0).then(|| {
        let mut edged = m.clone();
        edged.extension.p.flags |= F_SOIL;
        edged
    })
}

/// BUG-3e9810ab, design/FIRE-MASK-1221.md: a flame made from Let's Go's FireMask meshes. The importer writes the mask mesh as the flame (kind 9) with its two mask
/// pictures in slots 4 and 5; the shader discards the pixels where the two together fall under a half and fills the rest with the core's colour. A flame with no
/// slot-4 picture is the earlier import's whole shell, drawn as before.
pub(super) fn flame_masked(kind: u32, flags: u32) -> bool {
    kind == KIND_FIRE && flags & F_T4 != 0
}

/// The cut of a masked flame: true where the pixel is kept (the two mask pictures together reach a half), false where it is thrown away. The shader's
/// `fire()` (`discard` under FLAME_CUT 0.5) is this rule.
#[allow(dead_code)]
pub(super) fn flame_cut(m0: f32, m1: f32) -> bool {
    m0.max(m1) >= 0.5
}

/// A Let's Go material that is an overlay decal by its own material data: BlendMode 5 (`values.BlendMode`, written as `extras.lg.blend5`;
/// tools/letsgo/gf2glb.py `blend5=`) on a ground card (FieldGrassShader02, KIND_BLEND2) or an object card (FieldObjectShader, KIND_PLAIN) that is
/// drawn blended (glTF alphaMode BLEND, or KIND_BLEND2's own blend): a soft-edged rock, soil or mark laid on the surface under it, written with no
/// depth; or cut out (alphaMode MASK: `rockmask01`, `roadstone01`, BUG-2f1a9c40), the same laid-on layer with a hard edge, at the ground's own height
/// with triangles of its own. The surface under it can be coplanar (Route 6: road016_1_00_blend03 on road006_00_yuka_001, a height difference of 0.0), and its depth
/// test against that surface then flickered. Water (BlendMode 5 too) is no decal: it is a surface of its own.
fn is_overlay_decal(kind: u32, blend5: bool, mode: AlphaMode) -> bool {
    blend5 && matches!(mode, AlphaMode::Blend | AlphaMode::Mask(_)) && matches!(kind, 0 | KIND_BLEND2)
}

/// The depth bias an overlay decal's pipeline carries (a polygon offset, as the GPU's own coplanar-decal feature: `constant` in the depth
/// format's smallest steps, `slope_scale` times the surface's depth slope): it is pulled toward the camera so it passes the depth test over
/// the coplanar surface everywhere (a blended one still writes no depth).
const DECAL_BIAS: DepthBiasState = DepthBiasState { constant: 4, slope_scale: 2.0, clamp: 0.0 };

/// Where a made world's sea stands in the order of the see-through things: before them all.
/// Past the highest `priority` (3), so no see-through ground of the zone is drawn before it.
const SEA_FIRST: f32 = -8.;
fn sea_bias(kind: u32, flags: u32) -> f32 {
    if kind == KIND_WATER && flags & F_OWN_WATER != 0 { SEA_FIRST } else { 0. }
}

/// The sea's pipeline: what it has drawn hides what comes after it from below.
fn sea_writes_depth(descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor) {
    if let Some(depth) = descriptor.depth_stencil.as_mut() {
        depth.depth_write_enabled = true;
    }
}

/// make_zone's `lg.caster`: a card that only casts a shadow.
fn caster_says(lg: &serde_json::Value) -> bool {
    lg["caster"].as_u64() == Some(1)
}

/// A shade card's pipelines: a pass with a colour to write (the camera's) writes neither colour nor depth; the sun's shadow pass, depth
/// alone, is left as it is, so the card's cut-out picture throws its flecks.
fn only_casts(descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor) {
    let Some(fragment) = descriptor.fragment.as_mut() else { return };
    if fragment.targets.iter().all(Option::is_none) {
        return;
    }
    for target in fragment.targets.iter_mut().flatten() {
        target.write_mask = bevy::render::render_resource::ColorWrites::empty();
    }
    if let Some(depth) = descriptor.depth_stencil.as_mut() {
        depth.depth_write_enabled = false;
    }
}

/// The one shader of the game's read from a file (every other is built in).
pub(super) const FIELD_SHADER: &str = "shaders/letsgo_field.wgsl";

impl MaterialExtension for LgExt {
    fn fragment_shader() -> ShaderRef {
        FIELD_SHADER.into()
    }

    fn specialize(
        _pipeline: &bevy::pbr::MaterialExtensionPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        key: bevy::pbr::MaterialExtensionKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        // (the forward pass, the shadows and the depth prepass alike)
        if key.bind_group_data.lowered {
            descriptor.vertex.shader = LOWERED;
        }
        if key.bind_group_data.caster {
            only_casts(descriptor);
        }
        if key.bind_group_data.sea {
            sea_writes_depth(descriptor);
        }
        if key.bind_group_data.shell {
            back_drawn(descriptor);
        }
        if let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.bias.constant = own_offset(depth.bias.constant);
        }
        if key.bind_group_data.decal {
            if let Some(depth) = descriptor.depth_stencil.as_mut() {
                depth.bias = DECAL_BIAS;
            }
        }
        Ok(())
    }
}

/// Mesh entity already handled (swapped or not a Let's Go material).
#[derive(Component)]
pub(super) struct LgSeen;

/// A Let's Go mesh with no scene file above it: its pictures have nowhere to be read from, so `swap` can never take it (logged once as an
/// error; a smoke run names it and stops, gpu_uploads::loading).
#[derive(Component)]
pub(super) struct LgUnswappable;

/// Images that must clamp (light ramps / toon tables) and the ones already given mips.
#[derive(Resource, Default)]
pub(super) struct LgImages {
    clamp: HashSet<AssetId<Image>>,
    clamped: HashSet<AssetId<Image>>,
    done: HashSet<AssetId<Image>>,
    /// Textures a field material holds, or that a held file's materials name (`register`; their clamp, if any, is registered):
    /// nothing reads them on the CPU again.
    seen: HashSet<AssetId<Image>>,
    /// The textures of materials actually spawned (the drawn maps' and the ring's): their chains are built first.
    shown: HashSet<AssetId<Image>>,
    /// Textures already made GPU-only (BL-3287).
    gpu: HashSet<AssetId<Image>>,
    /// Textures whose chain came in their file (`arrived_with_chain`): a `Modified` of one of these is a second read of its file that
    /// found the first copy still in the main world. A chain `images` built on the CPU is never in it, so its `Modified` (the chain
    /// given back) is left to `images`.
    from_file: HashSet<AssetId<Image>>,
    /// The key of each picture that has left memory for the card since `picture_share` last took them.
    pub(super) noted: Vec<(AssetId<Image>, u128)>,
}

/// Logs the time of a system that took over 3 ms (`[SLOW]`, as `presentation::Slow`), when it ends.
struct Timed(&'static str, std::time::Instant);
impl Timed {
    fn new(name: &'static str) -> Self {
        Timed(name, std::time::Instant::now())
    }
}
impl Drop for Timed {
    fn drop(&mut self) {
        let ms = self.1.elapsed().as_secs_f32() * 1000.;
        super::title_gate::system_time(self.0, ms);
        if ms > 3. {
            eprintln!("[SLOW] t={:.3} {} {ms:.1} ms", super::stutter_smoke::seconds(), self.0);
        }
    }
}

/// Every texture of each glTF file whose scene the game holds, kept as long as a scene of the file is (BL-3287). A texture
/// that only a field material's extras name has no holder once its file is read, and Bevy 0.17 answers a request for a part
/// nothing holds by reading and parsing the whole file again, one read per part asked for: each map file was read once per
/// texture, all at once (the 209 MB Route 2 fills file 28 times: 27 GB at the peak). So no texture is asked for by its label:
/// each is taken while the file's one read still holds it, or in the frame that read lands, before Bevy lets it go
/// (`hold_textures`).
#[derive(Resource, Default)]
pub(super) struct GlbTextures {
    files: HashMap<String, HeldFile>,
    /// What each file's JSON chunk says, kept for the session (held-map-set): a file held again reads nothing.
    infos: GlbInfos,
    /// Files a scene wanted whose facts are still being read: held the frame they are known (`hold_new`), and `swap` waits for them. A
    /// model's scene is new (`Changed<SceneRoot>`) in one frame only, and since its facts are read off the main thread (12-09) they were
    /// not known in it the first time the model was seen: the file was never held, and `swap` asked for each texture its materials name
    /// by label, one whole read of the file for each (4,816 of the 5,976 label reads of the play test's runs of 12-14, up to 12 a model;
    /// `letsgo_swap`'s 4,502 ms frame, BUG-72b2df22, asked for six of Geodude's).
    waiting: HashSet<String>,
    /// glb-read-twice: each wanted file's `Gltf`, from the frame the file is first wanted until none of its scenes is held. While it lives the file's
    /// materials, and through them its pictures, live, so the frame its facts are known `take_texture` finds every picture of the FIRST read; without it
    /// nothing held them once the scenes' materials were swapped, `hold_textures` found none and read the whole file a second time (`again`).
    roots: HashMap<String, Handle<bevy::gltf::Gltf>>,
}
impl GlbTextures {
    /// Keeps the `Gltf` of every file of `wanted` (asked once; a file already kept is left), and lets go of the ones not in `live` when it is given.
    fn keep_roots(&mut self, server: &AssetServer, wanted: &HashSet<String>, live: Option<&HashSet<String>>) {
        for f in wanted {
            // mesh-never-uploaded (SEA-LOST-1221 change 5): the plain file is asked once the server knows its path, that is once the scene's read registered it
            // (Bevy registers it after the read's first await): an earlier ask found no entry and started a second whole read with other settings, whose
            // main-world-only copies of the meshes landed over the first read's. Until then it waits a frame. A file whose scene is loaded and whose plain path
            // stays unknown is never asked here: the old second-read path (`again`) holds it as it did before.
            if !self.roots.contains_key(f) && crate::models::plain_path_known(server, f) {
                self.roots.insert(f.clone(), crate::models::load_glb(server, f.clone().into()));
            }
        }
        if let Some(live) = live {
            self.roots.retain(|f, _| live.contains(f) || wanted.contains(f));
        }
    }

    /// Holds each file of `wanted` and each one still waiting whose facts are known (the file under `root`); a file whose facts are being
    /// read waits for them, and one whose read failed is not held (its materials ask by label, as before). The number of files held now.
    /// `root` is asked only when there is a file to take in: a frame with nothing new asks for nothing (BUG-24511ded).
    fn hold_new(&mut self, wanted: HashSet<String>, root: &dyn Fn() -> std::path::PathBuf) -> usize {
        let mut all = wanted;
        all.extend(std::mem::take(&mut self.waiting));
        let mut held = 0;
        let mut at = None;
        for f in all {
            if self.files.contains_key(&f) {
                continue;
            }
            let root = at.get_or_insert_with(root);
            match self.infos.get(&f, &root.join(f.replace('\\', "/"))) {
                Some(info) => {
                    held += 1;
                    self.files.insert(f, HeldFile { tex: vec![None; info.count], named: info.named, ramps: info.ramps, own: info.own, wraps: info.wraps, ..default() });
                }
                None if self.infos.failed.contains_key(&f) => {}
                None => {
                    self.waiting.insert(f);
                }
            }
        }
        held
    }
}

/// The JSON facts of each glb file (`GlbInfo`), read off the main thread and kept for the session, by path and by the file's length and
/// modified time (a file that changed is read again). held-map-set, 12-09: with the maps drawn held and the rest let go, a crossing
/// holds a map's files anew, and `hold_textures` read and parsed each one's JSON chunk in `PreUpdate`: 52 to 78 ms on the main thread
/// for 15 to 47 files (t0529-792-stutter's `[SLOW] hold_textures parts: counting` lines), and again whenever a map came back. Now the
/// read is a task on the `IoTaskPool` started the first frame the file is wanted, and `hold_textures` takes the file in the frame
/// after it is done. While it is read the main thread only polls the task: the length and time are taken by the task, before its
/// read (12-14: asking the file system for them every frame a read was under way took up to 170 ms a frame on a busy disk, the
/// `counting 0 new files` lines of the play test's runs).
#[derive(Default)]
pub(super) struct GlbInfos {
    known: HashMap<String, (GlbStamp, GlbInfo)>,
    reading: HashMap<String, bevy::tasks::Task<(GlbStamp, Result<GlbInfo, String>)>>,
    /// Files whose read failed (named on stderr when it did): not taken, and not read again until they change or are let go
    /// (`forget_failed`: a map held anew reads its files again, as before the cache).
    failed: HashMap<String, (GlbStamp, String)>,
    /// How many reads were started (each file once, unless it changed or its read failed).
    pub reads: usize,
    /// BUG-26f13216: the question to the file system, "is the file still as it was?", asked off the main thread for a file whose facts (or
    /// failure) are kept: the task takes the stamp, `get` compares it with the kept one when it is ready.
    checking: HashMap<String, bevy::tasks::Task<GlbStamp>>,
    /// What asks the file system for a file's length and time (the real one; a test's slow one).
    stat: Option<fn(&std::path::Path) -> GlbStamp>,
}
/// A file's length and modified time; a missing file has none.
type GlbStamp = Option<(u64, Option<std::time::SystemTime>)>;
fn glb_stamp(path: &std::path::Path) -> GlbStamp {
    std::fs::metadata(path).ok().map(|m| (m.len(), m.modified().ok()))
}
impl GlbInfos {
    /// The facts of the file at `path` (kept under `key`) when they are known for the file as it is now. Else a read is started on the
    /// `IoTaskPool`, or one under way is polled (never waited on, and with no question to the file system), and None: the caller asks
    /// again next frame. A file that changes is read again when it is next held.
    pub fn get(&mut self, key: &str, path: &std::path::Path) -> Option<GlbInfo> {
        if let Some(task) = self.reading.get_mut(key) {
            let (stamp, read) = bevy::tasks::futures::check_ready(task)?;
            self.reading.remove(key);
            return match read {
                Ok(info) => {
                    self.known.insert(key.to_string(), (stamp, info.clone()));
                    Some(info)
                }
                Err(why) => {
                    eprintln!("[glb] ERROR {key}: {why}; its textures are not taken until it changes or its map is held anew");
                    self.failed.insert(key.to_string(), (stamp, why));
                    None
                }
            };
        }
        let stat = self.stat.unwrap_or(glb_stamp);
        // BUG-26f13216 (K20: `hold_textures` 28,473 ms with `counting 0 new files`, the PC 7% busy; the League's 15 to 47 new files a room, each
        // asked of the file system on this thread while the machine's disk was busy): the main thread asks the file system for nothing. A file
        // whose facts or failure are kept is answered from them at once and checked off the thread; a changed file is noticed when the check
        // ends (the kept facts go, and the next ask reads it again), a new file is read by the task, which takes its stamp first.
        if let Some(task) = self.checking.get_mut(key) {
            if let Some(now) = bevy::tasks::futures::check_ready(task) {
                self.checking.remove(key);
                let kept = self.known.get(key).map(|(s, _)| *s).or_else(|| self.failed.get(key).map(|(s, _)| *s));
                if kept.is_some_and(|s| s != now) {
                    self.known.remove(key);
                    self.failed.remove(key);
                }
            }
        }
        let kept = self.known.get(key).map(|(s, i)| (*s, Some(i.clone()))).or_else(|| self.failed.get(key).map(|(s, _)| (*s, None)));
        if let Some((_, facts)) = kept {
            if !self.checking.contains_key(key) {
                let p = path.to_path_buf();
                self.checking.insert(key.to_string(), bevy::tasks::IoTaskPool::get().spawn(async move { stat(&p) }));
            }
            return facts;
        }
        let p = path.to_path_buf();
        self.reads += 1;
        // The length and time first, then the facts: a file that changes after them is read again when next held.
        self.reading.insert(key.to_string(), bevy::tasks::IoTaskPool::get().spawn(async move { (stat(&p), glb_info(&p)) }));
        None
    }
    /// Lets the failed reads of files no scene holds be tried again when they are held anew.
    pub fn forget_failed(&mut self, live: &HashSet<String>) {
        self.failed.retain(|f, _| live.contains(f));
        let (known, failed) = (&self.known, &self.failed);
        self.checking.retain(|k, _| known.contains_key(k) || failed.contains_key(k));
    }
}

#[derive(Default)]
struct HeldFile {
    /// One entry per texture of the file (its JSON chunk says how many); None until taken.
    tex: Vec<Option<Handle<Image>>>,
    /// The file read once more, when a texture was let go before it could be taken.
    again: Option<Handle<bevy::gltf::Gltf>>,
    tries: u8,
    /// A field material waits for one of the textures not taken.
    needed: bool,
    /// The last look at its slots took nothing: it is not looked at again until something changes (`slots_are_looked_up`).
    quiet: bool,
    /// The textures the file's Let's Go materials name, and the light ramps among them (from the file's JSON chunk: no scene
    /// of the file need be spawned to know them).
    named: Vec<usize>,
    ramps: Vec<usize>,
    /// The textures whose picture is a file beside the glb (`GlbInfo::own`).
    own: HashMap<usize, String>,
    /// The file's textures are registered in `LgImages` (`register`).
    registered: bool,
    /// Textures whose load failed: over, not waited for (ssanne-deck-pictures), named once on stderr.
    lost: HashSet<usize>,
    /// The wrap each of those is read with (`ask_picture`).
    wraps: HashMap<usize, [u64; 2]>,
}

/// A file whose textures are all taken and held: what its Let's Go materials name is registered as seen (its ramps as clamped), the
/// same as `swap` does for a material it makes, so a map loaded AHEAD (its scenes are never spawned) has its pixels let go once
/// they are mipped and on the GPU, like every drawn map's, instead of keeping them in memory for as long as the map is ahead.
fn register(file: &mut HeldFile, lg: &mut LgImages) {
    if file.registered {
        return;
    }
    file.registered = true;
    for &i in &file.named {
        if let Some(Some(h)) = file.tex.get(i) {
            lg.seen.insert(h.id());
            if file.ramps.contains(&i) {
                lg.clamp.insert(h.id());
            }
        }
    }
}

/// Whether a held file's texture slots are looked up this frame: not while the server is still reading the file (nothing of it has landed; the lookups only take the
/// asset server's lock, which a crossing's loads hold, and find nothing). And not while it is `quiet`: the last look took nothing and no read has been seen
/// since (BUG-24511ded: four files with 23 textures no material ever asked for were looked up every frame for minutes, 10 ms a frame). A quiet file is looked
/// at again when a material waits for it and may still read it again (`wanted_again`), and every `QUIET_LOOK` frames.
pub(super) fn slots_are_looked_up(file_is_being_read: bool, quiet: bool, wanted_again: bool, tick: u32) -> bool {
    !file_is_being_read && (!quiet || wanted_again || tick % QUIET_LOOK == 0)
}
const QUIET_LOOK: u32 = 120;

/// How many more reads of a file may be made to take a texture that was let go before it was taken.
const GLB_TRIES: u8 = 1;

/// Where a field material's texture comes from.
enum Tex {
    Held(Handle<Image>),
    /// A texture the file does not hold (its material names a number past the file's textures) or whose load failed: no picture, never waited for.
    Gone,
    /// Not taken yet: the file is being read, or read once more.
    Wait,
    /// Not one of the held files' textures (or it could not be taken): asked for by its label.
    Ask,
}

impl HeldFile {
    /// Every texture is taken or over (its load failed): nothing here is waited for any more.
    fn settled(&self) -> bool {
        self.tex.iter().enumerate().all(|(i, t)| t.is_some() || self.lost.contains(&i))
    }
    fn tex(&self, i: usize) -> Tex {
        match self.tex.get(i) {
            Some(Some(h)) => Tex::Held(h.clone()),
            Some(None) if self.lost.contains(&i) => Tex::Gone,
            Some(None) if self.again.is_some() || self.tries < GLB_TRIES => Tex::Wait,
            Some(None) => Tex::Ask,
            // A number past the file's own textures (the deck's tables named Texture3 in a file of one): no such label to ask for, it would never load.
            None => Tex::Gone,
        }
    }
}

/// Where texture `i` of a field material's file comes from (BL-3287): the held file (`HeldFile::tex`); a wait while the file's facts are
/// read (`waiting`: it is held the frame they are known, and the file's one read gives the texture); its label only when the file is not
/// one `hold_textures` holds (not a glb, or its facts could not be read).
fn texture_source(file: Option<&HeldFile>, waiting: bool, i: usize) -> Tex {
    match file {
        Some(f) => f.tex(i),
        None if waiting => Tex::Wait,
        None => Tex::Ask,
    }
}

/// What the server knows texture `i` of `file` by. A picture inside the glb is a labelled part of it. One beside it (`own`: the made world's,
/// stored once for every model that wears it) has no label in Bevy's loader: it is the picture's own file, from the glb's folder.
fn texture_asset(file: &str, own: &HashMap<usize, String>, i: usize) -> bevy::asset::AssetPath<'static> {
    own.get(&i)
        .and_then(|uri| bevy::asset::AssetPath::from(file.to_owned()).resolve_embed(uri).ok())
        .unwrap_or_else(|| GltfAssetLabel::Texture(i).from_asset(file.to_owned()))
}

/// Asks for texture `i` of `file` where the game asks for it itself. A picture beside the file is read with the file's own wrap:
/// Bevy's loader keeps such a picture only while a material of the file holds it, so one that only `extras` names is read here, and
/// read without its wrap it would be clamped.
fn ask_picture(server: &AssetServer, file: &str, own: &HashMap<usize, String>, wraps: &HashMap<usize, [u64; 2]>, i: usize) -> Handle<Image> {
    let path = texture_asset(file, own, i);
    let Some(wrap) = wraps.get(&i).copied() else { return crate::models::load_glb(server, path) };
    server.load_with_settings(path, move |settings: &mut ImageLoaderSettings| {
        let mode = |gl: u64| match gl {
            33071 => ImageAddressMode::ClampToEdge,
            33648 => ImageAddressMode::MirrorRepeat,
            _ => ImageAddressMode::Repeat,
        };
        settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: mode(wrap[0]), address_mode_v: mode(wrap[1]), ..ImageSamplerDescriptor::linear() });
    })
}

/// Whether the load of a texture has failed (the file's read landed without it, or the label is not in the file).
fn texture_failed(server: &AssetServer, texture: bevy::asset::AssetPath<'static>) -> bool {
    server.get_path_id(texture).is_some_and(|id| matches!(server.get_load_state(id), Some(bevy::asset::LoadState::Failed(_))))
}

/// A texture without a read: the handle the file's read holds, or one let go but not yet removed (asked for again
/// it is kept). None when neither: asking for it by label would read the whole file.
fn take_texture(server: &AssetServer, texture: bevy::asset::AssetPath<'static>) -> Option<Handle<Image>> {
    if let Some(h) = server.get_handle::<Image>(texture.clone()) {
        return Some(h);
    }
    let id = server.get_path_id(texture.clone())?;
    matches!(server.get_load_state(id), Some(bevy::asset::LoadState::Loaded)).then(|| server.load(texture))
}

/// The glb files whose scenes are held: the maps' resident scenes, the files asked ahead of a border (`SceneResidency::ahead`: their
/// pictures are taken as they land, so the crossing finds them and reads no file a second time), and the scenes of `roots`.
pub(super) fn held_files<'a>(residency: &'a crate::models::SceneResidency, roots: impl Iterator<Item = &'a Handle<Scene>>) -> HashSet<String> {
    let file_of = |h: &Handle<Scene>| h.path().map(|p| p.without_label().to_string()).filter(|p| p.ends_with(".glb"));
    residency.handles.values().flatten().chain(residency.ahead.values().flatten()).chain(roots).filter_map(file_of).collect()
}

/// A picture whose file failed to load: something is put in its place to draw with.
pub(super) fn stand_in_for_lost_pictures(mut failed: MessageReader<bevy::asset::AssetLoadFailedEvent<Image>>, mut images: ResMut<Assets<Image>>) {
    // A material waits for each of its pictures before it is drawn at all: one that never comes left its meshes out for good.
    for lost in failed.read() {
        if images.get(lost.id).is_none() {
            eprintln!("[TEXTURE] {}: failed to load: drawn white", lost.path);
            let _ = images.insert(lost.id, Image::default());
        }
    }
}

/// Takes and holds the textures of every glTF file whose scene is held (the maps' resident scenes and every spawned scene),
/// and lets a file's go once none of its scenes is held. Runs in `PreUpdate` after Bevy handles the loaded assets and before
/// it removes the ones let go, so a texture let go in the frame its file lands is still there to keep.
pub(super) fn hold_textures(
    server: Res<AssetServer>,
    residency: Res<crate::models::SceneResidency>,
    new_roots: Query<&SceneRoot, Changed<SceneRoot>>,
    all_roots: Query<&SceneRoot>,
    mut held: ResMut<GlbTextures>,
    mut lg_images: ResMut<LgImages>,
    mut tick: Local<u32>,
) {
    let _slow = Timed::new("hold_textures");
    let wanted: HashSet<String> = held_files(&residency, new_roots.iter().map(|r| &r.0));
    held.keep_roots(&server, &wanted, None);
    let t_count = std::time::Instant::now();
    // Each held the frame its JSON facts are known (read off the main thread: `GlbInfos`); a new scene's file waits for them.
    let counted = held.hold_new(wanted, &super::models::asset_root);
    let count_ms = t_count.elapsed().as_secs_f32() * 1000.;
    let t_take = std::time::Instant::now();
    let (mut asked, mut files) = (0usize, 0usize);
    // PAUSE-LEFT-1221 section 6.1: which part of the take holds the time (the asset server's lock is the suspect), named in the `parts` line.
    let (mut clean_ms, mut again_ms) = (0f32, 0f32);
    *tick += 1;
    let t_clean = std::time::Instant::now();
    if *tick % 120 == 0 {
        let live: HashSet<String> = held_files(&residency, all_roots.iter().map(|r| &r.0));
        held.files.retain(|f, _| live.contains(f));
        held.waiting.retain(|f| live.contains(f));
        held.keep_roots(&server, &HashSet::new(), Some(&live));
        held.infos.forget_failed(&live);
        clean_ms = t_clean.elapsed().as_secs_f32() * 1000.;
    }
    for (f, file) in held.files.iter_mut() {
        if file.settled() {
            file.again = None;
            register(file, &mut lg_images);
            continue;
        }
        files += 1;
        // PAUSE-LEFT-1221 section 6.1: a file the server is still reading has none of its textures to take (they land with it), so its slots are not looked up
        // (three takings of the server's one lock each) frame after frame while the read runs: the read is asked about once, and the slots when it has landed.
        let reading = |p: bevy::asset::AssetPath<'static>| server.get_path_ids(p).into_iter().any(|id| matches!(server.get_load_state(id), Some(bevy::asset::LoadState::Loading)));
        let busy = reading(f.clone().into()) || reading(GltfAssetLabel::Scene(0).from_asset(f.clone()));
        let wanted_again = file.needed && file.again.is_none() && file.tries < GLB_TRIES;
        if !slots_are_looked_up(busy, file.quiet, wanted_again, *tick) {
            file.quiet &= !busy;      // a read seen: its textures are taken in the frame it lands
            continue;
        }
        let lost_now = file.lost.clone();
        let mut failed_now = Vec::new();
        let mut took = 0;
        for (i, slot) in file.tex.iter_mut().enumerate().filter(|(i, s)| s.is_none() && !lost_now.contains(i)) {
            asked += 1;
            *slot = take_texture(&server, texture_asset(f, &file.own, i));
            took += usize::from(slot.is_some());
            if slot.is_none() && texture_failed(&server, texture_asset(f, &file.own, i)) {
                failed_now.push(i);
            }
        }
        for i in failed_now {
            if file.lost.insert(i) {
                eprintln!("[TEXTURE] {f}: texture {i} failed to load: counted as over, its material draws without it");
            }
        }
        if file.settled() {
            file.again = None;
            register(file, &mut lg_images);
            continue;
        }
        // Nothing reads the file now and a texture a material waits for was let go before it was taken: read the file once
        // more (its textures are taken while that read holds them); a read that landed without them is not repeated past
        // GLB_TRIES.
        if file.again.take().is_none() && file.needed && file.tries < GLB_TRIES {
            file.tries += 1;
            let t_again = std::time::Instant::now();
            file.again = Some(crate::models::load_glb(&server, f.clone().into()));
            again_ms += t_again.elapsed().as_secs_f32() * 1000.;
        }
        file.quiet = took == 0 && file.again.is_none();
    }
    let total = t_count.elapsed().as_secs_f32() * 1000.;
    if total > 3. {
        eprintln!("[SLOW] t={:.3} hold_textures parts: counting {counted} new files {count_ms:.1} ms, taking {asked} textures of {files} files {:.1} ms (lookups {:.1}, second read {again_ms:.1}, clean {clean_ms:.1})", super::stutter_smoke::seconds(), t_take.elapsed().as_secs_f32() * 1000., (t_take.elapsed().as_secs_f32() * 1000. - again_ms - clean_ms).max(0.));
    }
}

/// What a glb file's JSON chunk says about its textures: how many there are, which its Let's Go materials name, and which of those
/// are light ramps (a tree's second, fourth and fifth, a character's fourth: the ones `swap` clamps).
#[derive(Default, Clone, Debug, PartialEq)]
pub(super) struct GlbInfo {
    count: usize,
    named: Vec<usize>,
    ramps: Vec<usize>,
    /// {texture: its image's `uri`} for the textures whose picture is a file of its own.
    own: HashMap<usize, String>,
    /// {texture: its sampler's (wrapS, wrapT)} for those.
    wraps: HashMap<usize, [u64; 2]>,
}
pub(super) fn glb_info(path: &std::path::Path) -> Result<GlbInfo, String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    let size = f.metadata().map_err(|e| format!("cannot read the size of {}: {e}", path.display()))?.len();
    let mut head = [0u8; 20];
    f.read_exact(&mut head).map_err(|e| format!("{}: no glb header: {e}", path.display()))?;
    if &head[0..4] != b"glTF" {
        return Err(format!("{}: not a glb file", path.display()));
    }
    let len = u32::from_le_bytes([head[12], head[13], head[14], head[15]]) as u64;
    if 20 + len > size {
        return Err(format!("{}: its JSON chunk says {len} bytes, the file has {size}", path.display()));
    }
    let mut json = vec![0u8; len as usize];
    f.read_exact(&mut json).map_err(|e| format!("{}: cannot read its JSON chunk: {e}", path.display()))?;
    let v = serde_json::from_slice::<serde_json::Value>(&json).map_err(|e| format!("{}: its JSON chunk does not parse: {e}", path.display()))?;
    let mut info = GlbInfo { count: v["textures"].as_array().map_or(0, |a| a.len()), ..default() };
    for (i, texture) in v["textures"].as_array().into_iter().flatten().enumerate() {
        let uri = texture["source"].as_u64().and_then(|s| v["images"][s as usize]["uri"].as_str());
        if let Some(uri) = uri.filter(|u| !u.starts_with("data:")) {
            info.own.insert(i, uri.to_owned());
            // (glTF's default is repeat, both ways)
            let sampler = texture["sampler"].as_u64().map(|s| &v["samplers"][s as usize]);
            info.wraps.insert(i, ["wrapS", "wrapT"].map(|way| sampler.and_then(|s| s[way].as_u64()).unwrap_or(10497)));
        }
    }
    for m in v["materials"].as_array().into_iter().flatten() {
        let said = match m["extras"].as_str() {
            Some(text) => serde_json::from_str::<serde_json::Value>(text).unwrap_or_default(),
            None => m["extras"].clone(),
        };
        let lg = &said["lg"];
        if !lg.is_object() {
            continue;
        }
        let slot = |i: usize| lg["tex"].as_array().and_then(|a| a.get(i)).and_then(|x| x.as_i64()).filter(|x| *x >= 0).map(|x| x as usize);
        let kind = lg["kind"].as_u64().unwrap_or(0) as u32;
        for t in (0..6).filter_map(slot).chain(lg["cloud"].as_i64().filter(|x| *x >= 0).map(|x| x as usize)).chain(leaf_mark(&said)) {
            if !info.named.contains(&t) {
                info.named.push(t);
            }
        }
        let ramps: Vec<usize> = match kind {
            KIND_TREE => [1, 3, 4].into_iter().filter_map(slot).collect(),
            KIND_CHAR => slot(3).into_iter().collect(),
            _ if own_shading(lg) > 1.5 => [3, 4].into_iter().filter_map(slot).collect(),
            _ if glint_slot(lg).is_some() => glint_slot(lg).and_then(slot).into_iter().collect(),
            _ => Vec::new(),
        };
        for t in ramps {
            if !info.ramps.contains(&t) {
                info.ramps.push(t);
            }
        }
    }
    Ok(info)
}
/// How many textures a glb file holds, from its JSON chunk alone (the file's pictures and meshes are not read).
/// The donor's cliff pictures (the 1.0.0 look of Kanto's cliffs: the rock picture 3.5 times longer than it is wide). Let's Go's cliff pieces carry two sets of
/// picture coordinates: the ground's (set 0: top-down, a steep face squeezed to a sliver of the picture) and the donor's own side set (TEXCOORD_1: about
/// 1.0 of the picture per metre up and 0.5 along, the picture upright with v turned over, as the Sevii cliffs read it). A material marked `side_uv` 1 whose
/// name starts `cliff` is drawn from the side set on its side faces; tops and every other material keep set 0.
pub(super) fn wants_side_uv(lg: &serde_json::Value, material_name: Option<&str>) -> bool {
    lg["side_uv"].as_u64() == Some(1) && material_name.is_some_and(|n| n.starts_with("cliff"))
}
/// A face is a side when its normal is closer to the horizontal than to the vertical (|ny| < SIDE_NORMAL_Y).
const SIDE_NORMAL_Y: f32 = 0.6;
/// The picture coordinates of a cliff mesh with the side set read on its side faces: `uv1` as (u1, 1 - v1) for each vertex that only side faces use; a vertex
/// a top (or a vertex shared by a side and a top) uses keeps its `uv0`. Same length as `uv0`; computed from the two sets each time, so doing it again changes nothing.
pub(super) fn side_uv_from_second_set(positions: &[[f32; 3]], uv0: &[[f32; 2]], uv1: &[[f32; 2]], indices: &[u32]) -> Vec<[f32; 2]> {
    let mut side = vec![false; positions.len()];
    let mut top = vec![false; positions.len()];
    for tri in indices.chunks_exact(3) {
        let p: Vec<Vec3> = tri.iter().map(|&i| Vec3::from(positions[i as usize])).collect();
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        let len = n.length();
        if len < 1e-12 {
            continue;
        }
        let flags = if n.y.abs() / len < SIDE_NORMAL_Y { &mut side } else { &mut top };
        for &i in tri {
            flags[i as usize] = true;
        }
    }
    (0..uv0.len()).map(|i| if side[i] && !top[i] && i < uv1.len() { [uv1[i][0], 1.0 - uv1[i][1]] } else { uv0[i] }).collect()
}
/// Gives the cliff meshes their side picture (`wants_side_uv`, `side_uv_from_second_set`), once per entity, as soon as its mesh is loaded.
#[derive(Component)]
pub(super) struct SideUvSeen;
pub(super) fn side_uv_cliffs(
    mut c: Commands,
    drawn: Query<(Entity, &Mesh3d, &GltfMaterialExtras, Option<&bevy::gltf::GltfMaterialName>), Without<SideUvSeen>>,
    mut meshes: ResMut<Assets<Mesh>>,
    bounds: Res<super::cpu_copies::MeshBounds>,
) {
    use bevy::mesh::{Indices, VertexAttributeValues as V};
    for (entity, mesh, extras, name) in &drawn {
        let wanted = serde_json::from_str::<serde_json::Value>(&extras.value).is_ok_and(|j| wants_side_uv(&j["lg"], name.map(|n| n.0.as_str())));
        if !wanted {
            c.entity(entity).try_insert(SideUvSeen);
            continue;
        }
        let Some(m) = meshes.get(&mesh.0) else {
            // Its bytes were let go (cpu_copies): the first entity of the mesh changed it already; not read again every frame.
            if bounds.released(mesh.0.id()) {
                c.entity(entity).try_insert(SideUvSeen);
            }
            continue;
        };
        let (Some(V::Float32x3(pos)), Some(V::Float32x2(uv0)), Some(V::Float32x2(uv1))) =
            (m.attribute(Mesh::ATTRIBUTE_POSITION), m.attribute(Mesh::ATTRIBUTE_UV_0), m.attribute(Mesh::ATTRIBUTE_UV_1)) else {
            c.entity(entity).try_insert(SideUvSeen);
            continue;
        };
        let idx: Vec<u32> = match m.indices() {
            Some(Indices::U32(v)) => v.clone(),
            Some(Indices::U16(v)) => v.iter().map(|&i| i as u32).collect(),
            None => (0..pos.len() as u32).collect(),
        };
        let new = side_uv_from_second_set(pos, uv0, uv1, &idx);
        if let Some(m) = meshes.get_mut(&mesh.0) {
            m.insert_attribute(Mesh::ATTRIBUTE_UV_0, new);
        }
        c.entity(entity).try_insert(SideUvSeen);
    }
}

#[cfg(test)]
fn glb_texture_count(path: &std::path::Path) -> usize {
    glb_info(path).map_or(0, |i| i.count)
}

fn v4(v: &serde_json::Value, w: f32) -> Vec4 {
    let a: Vec<f32> = v.as_array().into_iter().flatten().filter_map(|x| x.as_f64()).map(|x| x as f32).collect();
    Vec4::new(*a.first().unwrap_or(&0.), *a.get(1).unwrap_or(&0.), *a.get(2).unwrap_or(&0.), *a.get(3).unwrap_or(&w))
}

/// The field material and the mark that it was made, put on a mesh. The mesh may be gone by the time the command is applied (a crossing lets a scene go in the same frame its
/// meshes are swapped): then nothing is done, where `insert` would panic with "the entity does not exist" (BUG-86ccc40c).
pub(super) fn put_field_material(c: &mut Commands, entity: Entity, handle: Handle<FieldMaterial>) {
    c.entity(entity).remove::<MeshMaterial3d<StandardMaterial>>().try_insert((MeshMaterial3d(handle), LgSeen));
}

/// The water is drawn by a render pipeline of its own, and the engine compiles one only when a mesh of it is first in view, drawing nothing until it is
/// ready: a pond first seen after the start stood as an empty pit (BUG-5e1a7b41). A place's few water meshes are never culled, so they are queued from
/// the load.
pub(super) fn water_ready(mut c: Commands, materials: Res<Assets<FieldMaterial>>, meshes: Query<(Entity, &MeshMaterial3d<FieldMaterial>), Added<MeshMaterial3d<FieldMaterial>>>) {
    for (entity, material) in &meshes {
        if materials.get(&material.0).is_some_and(|m| matches!(m.extension.p.kind, KIND_WATER | KIND_WAVE)) {
            c.entity(entity).try_insert(bevy::camera::visibility::NoFrustumCulling);
        }
    }
}
/// The look program's log only (`--shots`): what a mesh still waits for in `swap`, once in 120 frames. A tool line that names why a
/// PIDGEY in Vermilion's house kept its plain material; put away when that is named.
fn swap_wait_line(shots: bool, tick: u32, material: Option<&str>, path: &str, why: &dyn Fn() -> String) -> Option<String> {
    (shots && tick % 30 == 0).then(|| format!("[swap-wait] {} of {path}: {}", material.unwrap_or("a material"), why()))
}

pub(super) fn swap(
    mut c: Commands,
    meshes: Query<(Entity, &MeshMaterial3d<StandardMaterial>, &GltfMaterialExtras, Option<&bevy::gltf::GltfMaterialName>), (Without<LgSeen>, Without<LgUnswappable>)>,
    parents: Query<&ChildOf>,
    roots: Query<&SceneRoot>,
    standard: Res<Assets<StandardMaterial>>,
    mut field: ResMut<Assets<FieldMaterial>>,
    server: Res<AssetServer>,
    p: Res<Preferences>,
    mut lg_images: ResMut<LgImages>,
    fade_buffer: Res<FadeBuffer>,
    (shading, look, mut owners, under): (Res<CharShading>, Res<LookPass>, ResMut<LgOwners>, Query<(), With<super::zone_scene::UnderSky>>),
    mut glb: ResMut<GlbTextures>,
    mut cache: Local<HashMap<(AssetId<StandardMaterial>, bool), (Handle<FieldMaterial>, u32, u32)>>,
    (mut tick, mut odd_blends): (Local<u32>, Local<HashMap<String, u32>>),
) {
    let _slow = Timed::new("letsgo_swap");
    // A scene let go (BL-3287) takes its glTF materials with it; the field material made from one is let go with it, or
    // its textures would stay.
    *tick += 1;
    if *tick % 120 == 0 {
        cache.retain(|(id, _), _| standard.get(*id).is_some());
    }
    let shots = std::env::args().any(|a| a == "--shots");
    for (entity, material, extras, material_name) in &meshes {
        // A piece's material is shared by every zone that places it, under a roof or not: one field material for each.
        let sky = std::iter::successors(Some(entity), |e| parents.get(*e).ok().map(ChildOf::parent)).take(65).any(|e| under.contains(e));
        if is_fourth(material_name.map(|n| n.0.as_str())) {
            c.entity(entity).try_insert(bevy::light::NotShadowCaster);
        }
        if let Some((handle, kind, flags)) = cache.get(&(material.0.id(), sky)) {
            put_field_material(&mut c, entity, handle.clone());
            card_shadow(&mut c, entity, *flags);
            if field.get(handle).is_some_and(|m| lights_only(m.base.alpha_mode)) {
                c.entity(entity).try_insert(bevy::light::NotShadowCaster);
            }
            if *kind == KIND_SKY {
                c.entity(entity).try_insert((bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver, SkyPart));
            }
            if *kind == KIND_GAS {
                gas_entity(&mut c, entity, shading.effects);
            }
            if flame_masked(*kind, *flags) {
                c.entity(entity).try_insert((bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
            }
            continue;
        }
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&extras.value) else {
            c.entity(entity).try_insert(LgSeen);
            continue;
        };
        let lg = &json["lg"];
        if !lg.is_object() {
            c.entity(entity).try_insert(LgSeen);
            continue;
        }
        // The glTF file this mesh came from: walk up to the SceneRoot.
        let mut at = entity;
        let mut path = None;
        for _ in 0..64 {
            if let Ok(root) = roots.get(at) {
                path = root.0.path().map(|p| p.without_label().into_owned());
                break;
            }
            match parents.get(at) {
                Ok(parent) => at = parent.parent(),
                Err(_) => break,
            }
        }
        let Some(path) = path else {
            error!("Let's Go mesh {entity}: no scene file above it, so its material can never be swapped");
            c.entity(entity).try_insert(LgUnswappable);
            continue;
        };
        let said = |why: &dyn Fn() -> String| {
            if let Some(line) = swap_wait_line(shots, *tick, material_name.map(|n| n.0.as_str()), &path.to_string(), why) {
                eprintln!("{line}");
            }
        };
        let Some(base) = standard.get(&material.0) else {
            said(&|| format!("its standard material {:?} is gone", material.0.id()));
            continue;
        };
        let kind = lg["kind"].as_u64().unwrap_or(0) as u32;
        let slots: Vec<i64> = lg["tex"].as_array().into_iter().flatten().map(|x| x.as_i64().unwrap_or(-1)).collect();
        // Each texture from what holds it (BL-3287); one not taken yet waits, so no request reads the whole file for it, and so does every
        // texture of a file whose facts are still being read (`texture_source`).
        let key = path.to_string();
        let waiting = glb.waiting.contains(&key);
        let file = glb.files.get_mut(&key);
        let (own, wraps) = file.as_ref().map(|f| (f.own.clone(), f.wraps.clone())).unwrap_or_default();
        let mut wanted: Vec<i64> = (0..6).map(|i| *slots.get(i).unwrap_or(&-1)).chain([if sky { lg["cloud"].as_i64().unwrap_or(-1) } else { -1 }]).collect();
        if let Some(mark) = leaf_mark(&json).filter(|_| wanted[1] < 0) {
            wanted[1] = mark as i64;      // a leaf's rim is marked by its HighlightMap, read at slot 1
        }
        let found: Vec<Option<Tex>> = wanted.iter().map(|&i| (i >= 0).then(|| texture_source(file.as_deref(), waiting, i as usize))).collect();
        if found.iter().any(|t| matches!(t, Some(Tex::Wait))) {
            said(&|| {
                let slots: Vec<i64> = wanted.iter().zip(&found).filter(|(_, t)| matches!(t, Some(Tex::Wait))).map(|(&i, _)| i).collect();
                match file.as_deref() {
                    Some(f) => format!("textures {slots:?} not taken (second read under way: {}, reads tried: {}, lost: {:?})", f.again.is_some(), f.tries, f.lost),
                    None => format!("textures {slots:?}: the file's facts are not read yet"),
                }
            });
            if let Some(f) = file {
                f.needed = true;
            }
            continue;
        }
        let mut got: Vec<Option<Handle<Image>>> = wanted.iter().zip(found).map(|(&i, t)| match t? {
            Tex::Held(h) => Some(h),
            Tex::Gone => None,
            _ => Some(ask_picture(&server, &key, &own, &wraps, i as usize)),
        }).collect();
        let cloud = got.pop().flatten();
        let tex = got;
        lg_images.seen.extend(tex.iter().flatten().chain(cloud.iter()).map(|t| t.id()));
        lg_images.shown.extend(tex.iter().flatten().chain(cloud.iter()).map(|t| t.id()));
        if own_shading(lg) > 1.5 {
            lg_images.clamp.extend([&tex[3], &tex[4]].into_iter().flatten().map(|t| t.id()));      // the two ramps are read clamped
        }
        if let Some(at) = glint_slot(lg) {
            lg_images.clamp.extend(tex[at].iter().map(|t| t.id()));
        }
        if kind == KIND_TREE || kind == KIND_CHAR {
            for t in [&tex[1], &tex[3], &tex[4]].into_iter().flatten().filter(|_| kind == KIND_TREE).chain(tex[3].iter().filter(|_| kind == KIND_CHAR)) {
                lg_images.clamp.insert(t.id());
            }
        }
        let mut flags = tex.iter().enumerate().filter(|(_, t)| t.is_some()).fold(0u32, |f, (i, _)| f | 1 << i);
        if p.letsgo_shading { flags |= F_ON; }
        let blend5 = lg["blend5"].as_bool().unwrap_or(false) && matches!(kind, KIND_BLEND2 | KIND_WATER | KIND_WAVE | KIND_FIRE);
        if blend5 { flags |= F_BLEND5; }
        if lg["side_uv"].as_u64() == Some(1) { flags |= F_SIDE_UV1; }
        if cloud.is_some() { flags |= F_CLOUD; }
        flags |= char_flags(kind, keeps_painted_darks(kind, lg["shader"].as_str().unwrap_or("")), &shading);
        if kind == KIND_CHAR { flags |= look.mode; }
        let eye = kind == KIND_CHAR && is_eye_material(material_name.map(|n| n.0.as_str()));
        if eye { flags |= F_EYE; }
        if keeps_painted_darks(kind, lg["shader"].as_str().unwrap_or("")) { flags |= F_PAINTED_DARKS; }
        let shader = lg["shader"].as_str().unwrap_or("");
        if shader.starts_with("FieldTreeShader") || shader.starts_with("FieldEncGrassShader") { flags |= F_FOLIAGE; }
        if shader.starts_with("FieldEncGrassShader") { flags |= F_GRASS; }
        if is_hedge(shader) { flags |= F_HEDGE; }
        flags |= own_water(lg);
        if lg["building"].as_u64() == Some(1) { flags |= F_BUILDING; }
        if lg["foliage"].as_u64() == Some(1) { flags |= F_LEAVES; }
        if material_name.is_some_and(|n| is_flat_ground(&n.0)) { flags |= F_FLAT; }
        flags = tree_bits(kind, shader, flags);
        let discard = lg["discard"].as_f64().unwrap_or(0.) as f32;
        let discard = if kind == KIND_WATER || kind == KIND_WAVE { 0. } else if matches!(base.alpha_mode, AlphaMode::Mask(_)) { discard.clamp(0.0, 0.6).max(if discard > 0. { 0.35 } else { 0. }) } else { 0. };
        let scroll: Vec<f32> = lg["scroll"].as_array().into_iter().flatten().filter_map(|x| x.as_f64()).map(|x| x as f32).collect();
        let sc = |i: usize| *scroll.get(i).unwrap_or(&0.);
        let mut std = base.clone();
        let turn = picture_turn(shader, kind, material_name.map_or("", |n| n.0.as_str()), &path.to_string(), upright());
        if turn { flags |= F_V_TURNED; }
        std.uv_transform = turned_uv_transform(turn, std.uv_transform);
        std.depth_bias += priority_bias(lg) + band_bias(kind) + sea_bias(kind, flags);
        if eye {
            std.reflectance = 0.;
        }
        std.fog_enabled &= takes_haze(kind);
        let (mode, colour_added_whole, unknown) = built_blend(lg, kind, blend5, std.alpha_mode);
        std.alpha_mode = mode;
        if fog_sheet(kind, material_name.map_or("", |n| n.0.as_str())) {
            std.alpha_mode = AlphaMode::Blend;
            flags |= F_FOG_SHEET;
        }
        std.depth_bias += soil_bias(kind, std.alpha_mode);
        std.depth_bias += object_bias(kind, lg["blend5"].as_bool().unwrap_or(false), std.alpha_mode);
        if colour_added_whole {
            std.base_color.set_alpha(0.);
        }
        if let Some(e) = unknown {
            let file = path.path().to_string_lossy().into_owned();
            let so_far = odd_blends.entry(file.clone()).or_insert(0);
            *so_far += 1;
            error!("[blend] {file}: {e}: drawn with its own alpha mode ({so_far} such materials of this file so far)");
        }
        // Use the importer's cutout threshold as the material's own Mask cutoff, so
        // every pass (forward shader, shadows, depth prepass) cuts the same pixels.
        if discard > 0. && matches!(std.alpha_mode, AlphaMode::Mask(_)) {
            std.alpha_mode = AlphaMode::Mask(discard);
        }
        if is_overlay_decal(kind, lg["blend5"].as_bool().unwrap_or(false), std.alpha_mode) {
            flags |= F_DECAL;
        }
        if is_grass_card(shader, &std.alpha_mode, std.double_sided) {
            flags |= F_CARD;
        }
        // A made world's water reads Let's Go's own numbers into fields it has no other use for (`water_fields`).
        let [rim_color, rim, scroll_b] = water_fields(kind, lg, [v4(&lg["rim_color"], 1.), v4(&lg["rim"], own_shading_of(lg)), Vec4::new(sc(4), sc(5), sc(6), sc(7))]);
        let light = lights_only(std.alpha_mode);
        // The ball's glow is its emission as the file has it (the clip moves it so): its strength is the law's own figure.
        if let Some(e) = ball_emission(lg) {
            std.emissive = e;
        }
        // (a shell drawn from both sides by its file shows its own back)
        let mark = Some(near_mark(material_name.map(|n| n.0.as_str()))).filter(|mark| *mark != 2. || std.cull_mode.is_some()).unwrap_or(0.);
        let handle = field.add(FieldMaterial {
            base: std,
            extension: LgExt {
                caster: caster_says(lg),
                p: LgParams {
                    kind,
                    flags,
                    discard,
                    light_ref: LIGHT_REF,
                    shadow: v4(&lg["shadow"], shade_says(lg)),
                    rim_color,
                    rim,
                    base: v4(&lg["base_color"], flat_says(lg)),
                    deep: v4(&lg["deep_color"], edge_says(lg)),
                    scroll_a: water_scroll(kind, lg, Vec4::new(sc(0), sc(1), sc(2), sc(3))),
                    scroll_b,
                    tune: if flags & F_LETSGO_CHAR != 0 { CHAR_TUNE } else { TUNE },
                    white: Vec4::new(0., 0., own_light(kind, shader), ground_mix(lg)),
                    stripe: Vec4::ZERO,
                    stripe_field: Vec4::ZERO,
                    stripe_edge: Vec4::ZERO,
                    stripe_middle: Vec4::ZERO,
                    gleam: gleam_of(lg),
                    mip_bias: mip_bias_of(lg),
                    conifer_green: conifer_colours(&json).filter(|_| tex[1].is_some()).map_or(Vec4::ZERO, |c| Vec3::from(c[0]).extend(1.)),
                    conifer_light: conifer_colours(&json).map_or(Vec4::ZERO, |c| Vec3::from(c[1]).extend(0.)),
                    conifer_rim: conifer_colours(&json).map_or(Vec4::ZERO, |c| Vec3::from(c[2]).extend(0.)),
                    auto_colour: auto_shadow(&json).map_or(Vec4::ZERO, |(colour, [_, _, strength])| Vec3::from(colour).extend(strength)),
                    auto_range: auto_shadow(&json).map_or(Vec4::ZERO, |(_, [min, max, _])| Vec4::new(min, max, 0., 0.)),
                    glass_top: pane(&json).map_or(Vec4::ZERO, |(top, _)| Vec3::from(top).extend(1.)),
                    glass_edge: pane(&json).map_or(Vec4::new(0., 0., 0., if sea_placed(kind, lg, sky) { 1. } else { 0. }), |(_, [min, max, intensity])| Vec4::new(min, max, intensity, 0.)),
                    own_law: own_law(lg),
                    fourth: mark,
                },
                t0: tex[0].clone(),
                t1: tex[1].clone(),
                t2: tex[2].clone(),
                t3: tex[3].clone(),
                t4: tex[4].clone(),
                t5: tex[5].clone(),
                cloud,
                fade: fade_buffer.0.clone(),
            },
        });
        if kind == KIND_CHAR {
            owners.0.insert(handle.id(), path.to_string());
        }
        cache.insert((material.0.id(), sky), (handle.clone(), kind, flags));
        put_field_material(&mut c, entity, handle);
        card_shadow(&mut c, entity, flags);
        if light {
            c.entity(entity).try_insert(bevy::light::NotShadowCaster);
        }
        if kind == KIND_SKY {
            c.entity(entity).try_insert((bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver, SkyPart));
        }
        if !receives_shadows(kind) {
            c.entity(entity).try_insert(bevy::light::NotShadowReceiver);
        }
        if kind == KIND_GAS {
            gas_entity(&mut c, entity, shading.effects);
        }
        if flame_masked(kind, flags) {
            c.entity(entity).try_insert((bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
        }
    }
}

/// The importer's own made rock (stand_in.py: the Sevii islands' and the caves' wall, its flat top, a ledge, a cliff side): glTF materials with NO
/// extras.lg, so `swap` never sees them and the camera-line fade never reached them. A cave wall's flat top lay whole between the camera and RED
/// (BUG cave-wall-top-hides-you: Altering Cave (5,3), Diglett's Cave (6,3) (6,4)). The floors (`sevii_floor*`) are never between them and stay plain.
pub(super) fn is_made_rock(material: &str) -> bool {
    matches!(material, "sevii_wall" | "sevii_wall2" | "sevii_top" | "sevii_ledge" | "sevii_lip") || material.strip_prefix("sevii_cliff_").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The made rock takes a field material of kind 0 with the flag F_PLAIN and nothing else, over its own StandardMaterial unchanged (colour, roughness, normal, UV
/// transform, sidedness, alpha mode): lit by the same `apply_pbr_lighting`, with no rim, gain, scent or weather shade, so it draws as it did, and the fade (S-12) thins it like any wall.
pub(super) fn fade_made_rock(
    mut c: Commands,
    meshes: Query<(Entity, &MeshMaterial3d<StandardMaterial>, &bevy::gltf::GltfMaterialName, Option<&Mesh3d>), (Without<GltfMaterialExtras>, Without<LgSeen>, Without<LgUnswappable>)>,
    geometry: Res<Assets<Mesh>>,
    standard: Res<Assets<StandardMaterial>>,
    mut field: ResMut<Assets<FieldMaterial>>,
    fade_buffer: Res<FadeBuffer>,
    mut cache: Local<HashMap<AssetId<StandardMaterial>, Handle<FieldMaterial>>>,
) {
    for (entity, material, name, mesh) in &meshes {
        if !is_made_rock(&name.0) && !is_fourth(Some(&name.0)) && !firered_native_prototype::cutaway::made_roof(&name.0) && !firered_native_prototype::cutaway::made_dark(&name.0) {
            continue;
        }
        // (a file made before the row carries no ground: its rock is thinned as before)
        let marked = mesh.and_then(|m| geometry.get(&m.0)).is_some_and(|m| m.contains_attribute(Mesh::ATTRIBUTE_UV_1));
        let handle = match cache.get(&material.0.id()) {
            Some(h) => h.clone(),
            None => {
                let Some(base) = standard.get(&material.0) else { continue };
                let mut base = base.clone();
                if firered_native_prototype::cutaway::made_dark(&name.0) {
                    // gate-grey-slab: a black doorway answers no light; the plain material's sheen drew it as a grey slab under the sun.
                    base.base_color = Color::BLACK;
                    base.reflectance = 0.;
                }
                let handle = field.add(FieldMaterial {
                    base,
                    extension: LgExt {
                        p: LgParams {
                            kind: 0,
                            flags: if marked { F_PLAIN | F_LOWERED } else { F_PLAIN },
                            discard: 0.,
                            light_ref: LIGHT_REF,
                            shadow: Vec4::ONE,
                            rim_color: Vec4::ONE,
                            rim: Vec4::ZERO,
                            base: Vec4::ONE,
                            deep: Vec4::new(0., 0., 0., 1.),
                            scroll_a: Vec4::ZERO,
                            scroll_b: Vec4::ZERO,
                            tune: TUNE,
                            white: Vec4::ZERO,
                            stripe: Vec4::ZERO,
                            stripe_field: Vec4::ZERO,
                            stripe_edge: Vec4::ZERO,
                            stripe_middle: Vec4::ZERO,
                            gleam: Vec4::ZERO,
                            mip_bias: 0.,
                            conifer_green: Vec4::ZERO,
                            conifer_light: Vec4::ZERO,
                            conifer_rim: Vec4::ZERO,
                            auto_colour: Vec4::ZERO,
                            auto_range: Vec4::ZERO,
                            glass_top: Vec4::ZERO,
                            glass_edge: Vec4::ZERO,
                            own_law: Vec4::ZERO,
                            fourth: near_mark(Some(&name.0)),
                        },
                        fade: fade_buffer.0.clone(),
                        ..default()
                    },
                });
                cache.insert(material.0.id(), handle.clone());
                handle
            }
        };
        put_field_material(&mut c, entity, handle);
        if is_fourth(Some(&name.0)) {
            c.entity(entity).try_insert(bevy::light::NotShadowCaster);
        }
    }
}

/// FILL-SEA-LOOK-1221: the water each map's own made files draw, by map: the field material of its sea sheet (`<map>_water.glb`: waves and tint) and the plain
/// material of its sea bed (`<map>_bed.glb`: the sand the water is seen over). The sea laid past a map's edge (`presentation::OuterWater`) wears these, so it is the
/// map's own water, not a plain colour; a map whose made water is not drawn (scenery off, or no such file) has none here and keeps the colour.
#[derive(Resource, Default)]
pub(super) struct MadeWater {
    sea: HashMap<String, Handle<FieldMaterial>>,
    bed: HashMap<String, Handle<StandardMaterial>>,
    /// the area of a zone's own sheet at each height (hundredths of a cell), and the cells of the zone its sheet covers (`cells_under`)
    level: HashMap<String, std::collections::BTreeMap<i32, f32>>,
    reach: HashMap<String, std::collections::HashSet<(i32, i32)>>,
    /// the height of a zone's own sea at every cell corner it reaches, and the lowest own water over every cell it lies on, whole or
    /// in part (`water_under`)
    corner: HashMap<String, super::zone_scene::Corners>,
    low: HashMap<String, HashMap<(i32, i32), f32>>,
    /// the foam strip's material of a map's made `<map>_foam.glb` (water-edge-unmade-maps: a pond of a map with no made files wears its donor's)
    foam: HashMap<String, Handle<FieldMaterial>>,
}
impl MadeWater {
    pub(super) fn foam_of(&self, map: &str) -> Option<&Handle<FieldMaterial>> {
        self.foam.get(map)
    }
    pub(super) fn sea_of(&self, map: &str) -> Option<&Handle<FieldMaterial>> {
        self.sea.get(map)
    }
    pub(super) fn bed_of(&self, map: &str) -> Option<&Handle<StandardMaterial>> {
        self.bed.get(map)
    }
    /// The height most of a zone's water stands at (of two with one area, the lower).
    pub(super) fn level_of(&self, map: &str) -> Option<f32> {
        let most = self.level.get(map)?.iter().rev().max_by(|a, b| a.1.total_cmp(b.1))?;
        Some(*most.0 as f32 / 100.)
    }
}
/// Notes the flat faces of a zone's own sheet, each with its area seen from above: the sea past the edge lies at the height most of the
/// water stands at. The lowest the sheet is seen at was Route 13's little river, half a cell under its sea: a ruled line where the two
/// met (BUG-5e1a7c5e).
pub(super) fn note_zone_level(made: &mut MadeWater, zone: &str, points: &[Vec3], triangles: &[u32]) {
    let heights = made.level.entry(zone.to_string()).or_default();
    for t in triangles.chunks_exact(3) {
        let Some(p) = t.iter().map(|&i| points.get(i as usize).copied()).collect::<Option<Vec<_>>>() else { continue };
        let (low, high) = (p[0].y.min(p[1].y).min(p[2].y), p[0].y.max(p[1].y).max(p[2].y));
        if high - low > 0.01 {
            continue;      // the slope from one water to another is neither
        }
        let area = ((p[1].x - p[0].x) * (p[2].z - p[0].z) - (p[2].x - p[0].x) * (p[1].z - p[0].z)).abs() / 2.;
        *heights.entry((low * 100.).round() as i32).or_default() += area;
    }
}

/// The cells (cell x, z spans x to x + 1) that lie wholly under the triangles, seen from above: the far sea is left out over those
/// alone and reaches under every edge of the zone's sheet. By a cell's middle, a cell the sheet covered half of was left out and the
/// half beside it showed the bed (Route 13's brown slivers, BUG-5e1a7c5e).
pub(super) fn cells_under(positions: &[[f32; 3]], triangles: &[u32]) -> std::collections::HashSet<(i32, i32)> {
    const AT: [f32; 5] = [0.02, 0.26, 0.5, 0.74, 0.98];
    let mut hit: HashMap<(i32, i32), u32> = HashMap::new();
    for t in triangles.chunks_exact(3) {
        let Some(mut p) = t.iter().map(|&i| positions.get(i as usize).map(|p| [p[0], p[2]])).collect::<Option<Vec<_>>>() else { continue };
        let side = |a: [f32; 2], b: [f32; 2], q: [f32; 2]| (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]);
        let turn = side(p[0], p[1], p[2]);
        if turn.abs() < 1e-6 {
            continue;
        }
        if turn < 0. {
            p.swap(1, 2);
        }
        let ends = |a: usize| (p.iter().map(|q| q[a]).fold(f32::MAX, f32::min).floor() as i32, p.iter().map(|q| q[a]).fold(f32::MIN, f32::max).ceil() as i32);
        let ((x0, x1), (z0, z1)) = (ends(0), ends(1));
        for z in z0..z1 {
            for x in x0..x1 {
                for (i, dz) in AT.iter().enumerate() {
                    for (k, dx) in AT.iter().enumerate() {
                        let q = [x as f32 + dx, z as f32 + dz];
                        if (0..3).all(|e| side(p[e], p[(e + 1) % 3], q) >= -1e-4) {
                            *hit.entry((x, z)).or_default() |= 1 << (i * 5 + k);
                        }
                    }
                }
            }
        }
    }
    hit.into_iter().filter(|(_, bits)| *bits == (1 << 25) - 1).map(|(cell, _)| cell).collect()
}

/// The height of the faces at every cell corner they reach, and the lowest they are found at over each cell's 25 points and four
/// corners; where two faces meet, the lower.
pub(super) fn water_under(points: &[[f32; 3]], triangles: &[u32]) -> (super::zone_scene::Corners, HashMap<(i32, i32), f32>) {
    const AT: [f32; 7] = [0., 0.02, 0.26, 0.5, 0.74, 0.98, 1.];
    let (mut corners, mut lows) = (super::zone_scene::Corners::new(), HashMap::new());
    let lower = |h: &mut f32, y: f32| *h = h.min(y);
    for t in triangles.chunks_exact(3) {
        let Some(mut p) = t.iter().map(|&i| points.get(i as usize).copied()).collect::<Option<Vec<_>>>() else { continue };
        let side = |a: [f32; 3], b: [f32; 3], q: [f32; 2]| (b[0] - a[0]) * (q[1] - a[2]) - (b[2] - a[2]) * (q[0] - a[0]);
        let mut turn = side(p[0], p[1], [p[2][0], p[2][2]]);
        if turn.abs() < 1e-6 {
            continue;
        }
        if turn < 0. {
            p.swap(1, 2);
            turn = -turn;
        }
        let ends = |a: usize| (p.iter().map(|q| q[a]).fold(f32::MAX, f32::min).floor() as i32, p.iter().map(|q| q[a]).fold(f32::MIN, f32::max).ceil() as i32);
        let ((x0, x1), (z0, z1)) = (ends(0), ends(2));
        for z in z0..z1 {
            for x in x0..x1 {
                for dz in AT {
                    for dx in AT {
                        let (on_x, on_z) = (dx == 0. || dx == 1., dz == 0. || dz == 1.);
                        // (the 25 points and the four corners, not the rest of the rim)
                        if on_x != on_z {
                            continue;
                        }
                        let q = [x as f32 + dx, z as f32 + dz];
                        let w = [side(p[1], p[2], q), side(p[2], p[0], q), side(p[0], p[1], q)];
                        if w.iter().any(|w| *w < -1e-4) {
                            continue;
                        }
                        let y = (w[0] * p[0][1] + w[1] * p[1][1] + w[2] * p[2][1]) / turn;
                        lows.entry((x, z)).and_modify(|h| lower(h, y)).or_insert(y);
                        if on_x {
                            corners.entry((x + i32::from(dx == 1.), z + i32::from(dz == 1.))).and_modify(|h| lower(h, y)).or_insert(y);
                        }
                    }
                }
            }
        }
    }
    (corners, lows)
}

/// The map of a made foam file: `letsgo/route22_foam.glb` is the foam of `route22`.
pub(super) fn foam_file(path: &str) -> Option<&str> {
    path.rsplit(['/', '\\']).next()?.strip_suffix(".glb")?.strip_suffix("_foam")
}
/// The map and the kind of a made water file: `letsgo/route20_water.glb` is the sea sheet of `route20` (false), `..._bed.glb` its bed (true).
pub(super) fn water_file(path: &str) -> Option<(&str, bool)> {
    let name = path.rsplit(['/', '\\']).next()?.strip_suffix(".glb")?;
    name.strip_suffix("_water").map(|m| (m, false)).or_else(|| name.strip_suffix("_bed").map(|m| (m, true)))
}
/// Whether a scene file is a made water's bed (`<map>_bed.glb`): the ground seen through the water, which takes no shadow.
pub(super) fn bed_takes_no_shadow(path: &str) -> bool {
    matches!(water_file(path), Some((_, true)))
}
/// Notes the material of each made sea sheet and bed as `swap` gives it (first one of a map's file wins).
pub(super) fn record_made_water(
    mut c: Commands,
    new: Query<(Entity, Option<&MeshMaterial3d<FieldMaterial>>, Option<&MeshMaterial3d<StandardMaterial>>), Or<(Added<LgSeen>, Added<MeshMaterial3d<StandardMaterial>>)>>,
    parents: Query<&ChildOf>,
    roots: Query<&SceneRoot>,
    stood: Query<&super::zone_scene::Stood>,
    open: Query<(), With<super::zone_scene::OpenWater>>,
    shapes: Query<&Mesh3d>,
    places: Query<&GlobalTransform>,
    mut made: ResMut<MadeWater>,
    materials: Option<Res<Assets<FieldMaterial>>>,
    meshes: Option<Res<Assets<Mesh>>>,
) {
    for (entity, field, standard) in &new {
        let mut at = entity;
        let mut path = None;
        let mut zone = None;
        for _ in 0..64 {
            if let Ok(root) = roots.get(at) {
                path = root.0.path().map(|p| p.without_label().to_string());
                zone = stood.get(at).ok().map(|s| s.0.clone());
                break;
            }
            match parents.get(at) {
                Ok(parent) => at = parent.parent(),
                Err(_) => break,
            }
        }
        let Some(path) = path else { continue };
        // fuchsia-pond-patch: the sand a made water is seen over takes no shadow, as the water takes none (`receives_shadows`): a building's hard shadow on the bed showed
        // through the see-through sheet as a dark patch with straight edges.
        if bed_takes_no_shadow(&path) {
            c.entity(entity).try_insert(bevy::light::NotShadowReceiver);
        }
        note_made_water(&mut made, &path, field.map(|h| &h.0), standard.map(|h| &h.0));
        if let Some((zone, h, m)) = field.and_then(|h| Some((zone.as_ref()?, &h.0, materials.as_ref()?.get(&h.0)?))) {
            // (only a sheet placed by the world runs on past its zone's edge with no line)
            let placed_sea = m.extension.p.glass_edge.w > 0.5;
            // (a harbour is lit as a room, so its sheet is not placed by the world, and it is still the sea the crossing wears:
            // BUG-5e1a7c7d)
            if wears_the_crossing(placed_sea, open.contains(at), m.extension.p.flags, m.extension.p.kind) {
                note_zone_water(&mut made, zone, h, m.extension.p.kind);
            }
            // the sheet's heights and the cells it covers, for the sea laid past the zone's edge and the bed under it (which also
            // stays under the zone's other water: a river, a fall)
            let name = zone.split(' ').next().unwrap_or_default();
            let shape = shapes.get(entity).ok().and_then(|shape| meshes.as_ref()?.get(&shape.0));
            let points = shape.and_then(|shape| shape.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3());
            if m.extension.p.kind == KIND_WATER
                && (placed_sea || at_zone_origin(zone))
                && let (Some(shape), Some(points), Ok(seen), Ok(root)) = (shape, points, places.get(entity), places.get(at))
            {
                let world: Vec<Vec3> = points.iter().map(|p| seen.transform_point(Vec3::from(*p))).collect();
                let file = root.affine().inverse();
                let own: Vec<[f32; 3]> = world.iter().map(|p| file.transform_point3(*p).to_array()).collect();
                let triangles: Vec<u32> = shape.indices().map_or_else(|| (0..own.len() as u32).collect(), |i| i.iter().map(|i| i as u32).collect());
                // (the file's x and z, the world's height)
                let laid: Vec<[f32; 3]> = own.iter().zip(&world).map(|(own, world)| [own[0], world.y, own[2]]).collect();
                let (corners, lows) = water_under(&laid, &triangles);
                let low = made.low.entry(name.to_string()).or_default();
                for (cell, y) in lows {
                    low.entry(cell).and_modify(|h| *h = h.min(y)).or_insert(y);
                }
                if placed_sea {
                    note_zone_level(&mut made, name, &world, &triangles);
                    made.reach.entry(name.to_string()).or_default().extend(cells_under(&own, &triangles));
                    let corner = made.corner.entry(name.to_string()).or_default();
                    for (at, y) in corners {
                        corner.entry(at).and_modify(|h| *h = h.min(y)).or_insert(y);
                    }
                }
            }
        }
    }
}
/// Whether a zone's water is noted for the sea past its edge and the crossing: a sheet placed by the world, or under a zone's
/// open sky its own sheet or its torn strip.
fn wears_the_crossing(placed_sea: bool, open: bool, flags: u32, kind: u32) -> bool {
    placed_sea || open && (flags & F_OWN_WATER != 0 || kind == KIND_WAVE)
}
/// Whether the piece of this `zone_scene::Stood` key stands at its zone's origin.
fn at_zone_origin(stood: &str) -> bool {
    let parts: Vec<&str> = stood.split(' ').collect();
    // (the zone's origin as the game places it: a file's 0 stands half a cell off, world_zone::placed)
    let origin = firered_native_prototype::world_zone::placed([0.; 3]).map(|v| format!("{v:.3}"));
    parts.len() > 4 && parts[2..5] == origin
}
/// The water of a made zone's own sheet, for the sea carried past its `sea` sides. `stood` is the piece's `zone_scene::Stood` key
/// (`<zone> <file> <x> <y> <z> ...`): the sheet is the water laid at the zone's origin; a placed thing's water is not the zone's sea.
pub(super) fn note_zone_water(made: &mut MadeWater, stood: &str, field: &Handle<FieldMaterial>, kind: u32) {
    let parts: Vec<&str> = stood.split(' ').collect();
    if kind == KIND_WATER && at_zone_origin(stood) {
        made.sea.entry(parts[0].to_string()).or_insert_with(|| field.clone());
    }
    // (its torn strip, for the SEAGALLOP's hull: BUG-5e1a7c7d)
    if kind == KIND_WAVE && at_zone_origin(stood) {
        made.foam.entry(parts[0].to_string()).or_insert_with(|| field.clone());
    }
}

/// berry-pond-again: notes the material of a made water file's mesh: a sheet's field material, a bed's own material (a made bed has no Let's Go extras, so `swap` never
/// marks it and it keeps the glTF's standard material: it is noted when it is spawned, not only when `swap` marks it). First one of a map wins.
pub(super) fn note_made_water(made: &mut MadeWater, path: &str, field: Option<&Handle<FieldMaterial>>, standard: Option<&Handle<StandardMaterial>>) {
    if let (Some(map), Some(h)) = (foam_file(path), field) {
        made.foam.entry(map.to_string()).or_insert_with(|| h.clone());
    }
    match (water_file(path), field, standard) {
        (Some((map, false)), Some(h), _) => {
            made.sea.entry(map.to_string()).or_insert_with(|| h.clone());
        }
        (Some((map, true)), _, Some(h)) => {
            made.bed.entry(map.to_string()).or_insert_with(|| h.clone());
        }
        _ => {}
    }
}
/// berry-pond-again: whether every picture a field look names (the five of a water, and its cloud) has been read: a sheet dressed in a look whose pictures are still
/// loading drew long smeared pale blotches (the shader's own bands with no ripple pictures), so it keeps the plain colour until they are in.
pub(super) fn look_pictures_loaded(m: &FieldMaterial, images: &Assets<Image>) -> bool {
    let e = &m.extension;
    [&e.t0, &e.t1, &e.t2, &e.t3, &e.t4, &e.t5, &e.cloud].into_iter().flatten().all(|h| images.get(h).is_some())
}
/// Gives the water laid past a map's edge its map's own made water once that is drawn: the sheet the sea's field material (as the map's own sea), the bed the map's
/// sand and shown. Until then (and for good where the map has none) the plain colour stays.
pub(super) fn outer_water_look(
    mut c: Commands,
    laid: Query<(Entity, &super::presentation::OuterWater), Without<LgSeen>>,
    foam: Query<(Entity, &super::presentation::OuterFoam), Without<LgSeen>>,
    made: Res<MadeWater>,
    field: Res<Assets<FieldMaterial>>,
    images: Res<Assets<Image>>,
    mut far: Query<(Entity, &super::presentation::OuterWater, Ref<super::presentation::FarSea>, &Mesh3d, &mut Transform)>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut sloped: Local<HashMap<Entity, [i64; 3]>>,
) {
    // The far sea lies with the zone's own sheet, and leaves out what that sheet covers.
    for (entity, water, sea, shape, mut at) in &mut far {
        if !made.is_changed() && !sea.is_added() {
            continue;
        }
        // the own water of every drawn zone, in the place's frame
        let (mut own, mut low) = (super::zone_scene::Corners::new(), HashMap::<(i32, i32), f32>::new());
        for (zone, by) in &sea.zones {
            for (&(x, z), &y) in made.corner.get(zone).into_iter().flatten() {
                own.entry((x + by.0, z + by.1)).and_modify(|h| *h = h.min(y)).or_insert(y);
            }
            for (&(x, z), &y) in made.low.get(zone).into_iter().flatten() {
                low.entry((x + by.0, z + by.1)).and_modify(|h| *h = h.min(y)).or_insert(y);
            }
        }
        let pins = super::zone_scene::sea_pins(&sea.carried, &own);
        let hundredth = |y: f32| (y * 100.).round() as i64;
        let mut heights = pins.values().map(|y| hundredth(*y));
        let first = heights.next();
        let mut sloping = heights.any(|y| Some(y) != first);
        // (one pinned height, or none: as high as most of the look zone's water)
        let flat = pins.values().next().copied().or_else(|| made.level_of(&water.map));
        if water.bed && !sloping {
            // ... unless water lower than that lies over one of the bed's cells
            let under = flat.unwrap_or(sea.level);
            sloping = sea.cells.iter().any(|&(x, z)| (z - 1..=z + 1).any(|z| (x - 1..=x + 1).any(|x| low.get(&(x, z)).is_some_and(|y| hundredth(*y) < hundredth(under)))));
        }
        if !sloping && let Some(level) = flat {
            // (at the zone's own height: the covered cells are left out, so the two sheets share their edge; a hair under it, a thin
            // pale line ran along that edge, BUG-5e1a7bcd)
            at.translation.y = level - sea.level;
        }
        let Some(meshes) = meshes.as_mut() else { continue };
        if water.bed && !sloping {
            continue;
        }
        let covered: std::collections::HashSet<(i32, i32)> = sea
            .zones
            .iter()
            .flat_map(|(zone, at)| made.reach.get(zone).into_iter().flatten().map(move |&(x, z)| (x + at.0, z + at.1)))
            .collect();
        // the bed stays under the covered cells too
        let cells: Vec<(i32, i32)> = sea.cells.iter().copied().filter(|cell| water.bed || !covered.contains(cell)).collect();
        if sloping {
            // two heights or more: each corner its own, made again only when the water noted has changed
            let sum = |ys: &mut dyn Iterator<Item = &f32>| ys.map(|y| hundredth(*y)).sum::<i64>();
            let seen = [(pins.len() + low.len() + cells.len()) as i64, sum(&mut pins.values()), sum(&mut low.values())];
            if cells.is_empty() {
                c.entity(entity).try_insert(Visibility::Hidden);
            } else if sloped.insert(entity, seen) != Some(seen) {
                at.translation.y = 0.;
                let surface = super::zone_scene::sea_heights(&cells, &pins, flat.unwrap_or(sea.level));
                let mesh = if water.bed {
                    super::presentation::far_bed_at(&cells, &super::zone_scene::bed_heights(&cells, &surface, &own, &low))
                } else {
                    super::presentation::far_sheet_at(&cells, &surface)
                };
                let _ = meshes.insert(shape.0.id(), mesh);
            }
            continue;
        }
        let laid = meshes.get(&shape.0).map_or(0, |m| m.count_vertices() / 4);
        if cells.len() < laid {
            if cells.is_empty() {
                c.entity(entity).try_insert(Visibility::Hidden);
            } else {
                let _ = meshes.insert(shape.0.id(), super::presentation::far_sheet(sea.level, &cells));
            }
        }
    }
    // the foam ring of a pond with no made files: hidden until its donor's foam look is recorded and its pictures are in
    for (entity, ring) in &foam {
        if let Some(h) = made.foam_of(&ring.map).filter(|h| field.get(*h).is_some_and(|m| look_pictures_loaded(m, &images))) {
            c.entity(entity).remove::<MeshMaterial3d<StandardMaterial>>().try_insert((MeshMaterial3d(h.clone()), Visibility::Inherited, LgSeen, bevy::light::NotShadowReceiver));
        }
    }
    for (entity, water) in &laid {
        if water.bed {
            if let Some(h) = made.bed_of(&water.map) {
                c.entity(entity).try_insert((MeshMaterial3d(h.clone()), Visibility::Inherited, LgSeen, bevy::light::NotShadowReceiver));
            } else if made.sea_of(&water.map).is_some() {
                // a made zone's sheet lies over its ground's own bed, which no file of water names: the plain bed shows under the sea
                // laid past its edge. Over nothing that sea was bluer, along a straight line (BUG-5e1a7bcd).
                c.entity(entity).try_insert((Visibility::Inherited, LgSeen, bevy::light::NotShadowReceiver));
            }
        } else if let Some(h) = made.sea_of(&water.map).filter(|h| field.get(*h).is_some_and(|m| look_pictures_loaded(m, &images))) {
            c.entity(entity)
                .remove::<MeshMaterial3d<StandardMaterial>>()
                .try_insert((MeshMaterial3d(h.clone()), LgSeen, bevy::light::NotShadowReceiver));
        }
    }
}

/// A room's pool (Misty's gym, presentation.rs RC-27) takes the sea's water look: its ripples, body and soft highlight, in a lighter pool tone, see-through to the
/// pool's floor and sides. The surface is built by the game over the room's water cells (not a mesh of the room model), so no glTF extras mark it for `swap`;
/// this gives each such surface one shared field material of the water kind, without textures (the shader's own bands and ripples).
pub(super) fn pool_water(
    mut c: Commands,
    pools: Query<Entity, (With<super::presentation::PoolWater>, Without<LgSeen>)>,
    mut field: ResMut<Assets<FieldMaterial>>,
    fade_buffer: Res<FadeBuffer>,
    p: Res<Preferences>,
    mut shared: Local<Option<Handle<FieldMaterial>>>,
) {
    for entity in &pools {
        let handle = shared.get_or_insert_with(|| {
            field.add(FieldMaterial {
                base: StandardMaterial { base_color: Color::srgba(0.55, 0.85, 0.92, 0.8), perceptual_roughness: 0.3, reflectance: 0.5, alpha_mode: AlphaMode::Blend, ..default() },
                extension: LgExt {
                    caster: false,
                    p: LgParams {
                        kind: KIND_WATER,
                        flags: F_POOL | if p.letsgo_shading { F_ON } else { 0 },
                        discard: 0.,
                        light_ref: LIGHT_REF,
                        shadow: Vec4::ONE,
                        rim_color: Vec4::ONE,
                        rim: Vec4::ZERO,
                        base: Vec4::ONE,
                        deep: Vec4::ONE,
                        scroll_a: Vec4::new(0.6, 0.4, -0.5, 0.7),
                        scroll_b: Vec4::ZERO,
                        tune: TUNE,
                        white: Vec4::ZERO,
                        stripe: Vec4::ZERO,
                        stripe_field: Vec4::ZERO,
                        stripe_edge: Vec4::ZERO,
                        stripe_middle: Vec4::ZERO,
                        gleam: Vec4::ZERO,
                        mip_bias: 0.,
                        conifer_green: Vec4::ZERO,
                        conifer_light: Vec4::ZERO,
                        conifer_rim: Vec4::ZERO,
                        auto_colour: Vec4::ZERO,
                        auto_range: Vec4::ZERO,
                        glass_top: Vec4::ZERO,
                        glass_edge: Vec4::ZERO,
                        own_law: Vec4::ZERO,
                        fourth: 0.,
                    },
                    t0: None,
                    t1: None,
                    t2: None,
                    t3: None,
                    t4: None,
                    t5: None,
                    cloud: None,
                    fade: fade_buffer.0.clone(),
                },
            })
        });
        c.entity(entity)
            .remove::<MeshMaterial3d<StandardMaterial>>()
            .try_insert((MeshMaterial3d(handle.clone()), LgSeen, bevy::light::NotShadowReceiver));
    }
}

/// S1 point 1 / S3 (the owner on Route 19's sea): water takes no hard shadow. A person's or a Pokemon's cast shadow lay on the sea as on a floor; Let's
/// Go's water (the sheet and its foam) is a see-through surface that the shadows of what stands in it do not mark.
pub(super) fn receives_shadows(kind: u32) -> bool {
    !matches!(kind, KIND_WATER | KIND_WAVE)
}
/// A gas mesh casts and takes no shadow (D-82 X-3) and is hidden only with `--no-model-effects`.
fn gas_entity(c: &mut Commands, entity: Entity, effects: bool) {
    c.entity(entity).try_insert((bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
    if !effects {
        c.entity(entity).try_insert(Visibility::Hidden);
    }
}

/// S2: Let's Go draws its water blended (its shader mixes the wave pictures over what lies under it); the converter's glb says MASK, which cut the sheet
/// into holes (what lay under it showed through a wave-shaped lattice, and a pond whose bed was cut showed the void). The water is drawn whole.
pub(crate) fn whole_water(kind: u32, mode: AlphaMode) -> AlphaMode {
    if kind == KIND_WATER && matches!(mode, AlphaMode::Mask(_)) { AlphaMode::Blend } else { mode }
}

/// The blend a Brilliant Diamond material is drawn with, which glTF cannot say: `extras.lg.blend`, written by tools/letsgo/bdsp_reader.py from
/// the material's own blend state (tools/letsgo/bdsp_eyes.py BLEND_STATES). `add` is Unity's (SrcAlpha, One): AlphaMode::Add, colour times
/// alpha added. `add_one` is (One, One), the colour added whole: AlphaMode::Premultiplied with the material's alpha 0 (the `true`), so the
/// colour is added and nothing behind is dimmed. No key: the glTF alpha mode as written. Any other value is an error, named.
fn lg_blend(lg: &serde_json::Value) -> Result<Option<(AlphaMode, bool)>, String> {
    match &lg["blend"] {
        serde_json::Value::Null => Ok(None),
        serde_json::Value::String(s) => match s.as_str() {
            "add" => Ok(Some((AlphaMode::Add, false))),
            "add_one" => Ok(Some((AlphaMode::Premultiplied, true))),
            other => Err(format!("extras.lg.blend {other:?} is not a blend the importer writes")),
        },
        other => Err(format!("extras.lg.blend {other} is not a blend name")),
    }
}

/// The pace of a made world's sheet, in pictures a second: its three pictures' (u, v). Every sheet runs Let's Go's loop of 80 seconds
/// (read from the clips of three of its rooms: `tex01` 0 to -3, `tex02` 0 to -2, `tex03` 0 to +2) unless its material says `rate`.
/// The file's `scroll` numbers are no speeds: they are where that loop stood when the place was saved.
pub(super) fn water_rate(lg: &serde_json::Value) -> [f32; 6] {
    let said: Vec<f32> = lg["rate"].as_array().into_iter().flatten().filter_map(|x| x.as_f64()).map(|x| x as f32).collect();
    said.try_into().unwrap_or_else(|_| [-3., -3., -2., -2., 2., 2.].map(|turns: f32| turns / 80.))
}

/// The sheet's first two paces (`scroll_a`) for a made world's water; `file` for every other material.
fn water_scroll(kind: u32, lg: &serde_json::Value, file: Vec4) -> Vec4 {
    if kind != KIND_WATER || own_water(lg) == 0 {
        return file;
    }
    let [a, b, c, d, ..] = water_rate(lg);
    Vec4::new(a, b, c, d)
}

/// Whether this material is a made world's sheet of water: its pace is the shader's own, so no scene's clip slides it as well.
pub(super) fn own_sheet(m: &FieldMaterial) -> bool {
    m.extension.p.kind == KIND_WATER && m.extension.p.flags & F_OWN_WATER != 0
}

/// A made world's water (`water_own`), from Let's Go's own numbers: `scroll_b` = the third pace (u, v; `water_rate`) and the two net
/// colours; `rim.xyz` = the mirrored sky's Min, Max and Strength; `rim_color` = the light colour. A made file from before these keys
/// keeps about today's look: its third slide runs against the first, the nets add no light, and the crests are faint.
pub(super) fn water_params(lg: &serde_json::Value) -> (Vec4, [f32; 3], [f32; 3]) {
    let numbers = |key: &str| -> Vec<f32> { lg[key].as_array().into_iter().flatten().filter_map(|x| x.as_f64()).map(|x| x as f32).collect() };
    let (rate, nets, fleck, light) = (water_rate(lg), numbers("net_color"), numbers("fleck"), numbers("light_color"));
    let at = |list: &[f32], i: usize, or: f32| list.get(i).copied().unwrap_or(or);
    (Vec4::new(rate[4], rate[5], at(&nets, 0, 0.), at(&nets, 1, 0.)),
     [at(&fleck, 0, 0.6), at(&fleck, 1, 1.), at(&fleck, 2, 0.25)],
     [at(&light, 0, 1.), at(&light, 1, 1.), at(&light, 2, 1.)])
}

/// The three fields a made world's water gives a second meaning (`water_params`): `[rim_color, rim, scroll_b]` as given for every
/// other material; the material's kind and its own water say which meaning they hold.
fn water_fields(kind: u32, lg: &serde_json::Value, fields: [Vec4; 3]) -> [Vec4; 3] {
    if kind != KIND_WATER || own_water(lg) == 0 {
        return fields;
    }
    let (scroll_b, f, l) = water_params(lg);
    [Vec4::new(l[0], l[1], l[2], 1.), Vec4::new(f[0], f[1], f[2], fields[1].w), scroll_b]
}

/// Where the cloud picture is read for a place on the ground: the shader's `cloud_factor`.
/// Let's Go's field shader lays `LightProjMap` along the directional light: across it `(z, 0, -x)` of the light's way, up it their cross,
/// with no time in it (the program has none, and every material's and every field animation's translate is 0, so the shadows stand).
/// `CLOUD_ACROSS` and `CLOUD_HIGH` are its `LightProjMapScaleU/V` (0.5) and 1 per 1000 of its units, a cell being 100 of them.
#[allow(dead_code)]
pub(super) fn cloud_uv(at: [f32; 3], travel: [f32; 3]) -> [f32; 2] {
    let travel = Vec3::from(travel);
    let right = Vec3::new(travel.z, 0., -travel.x);
    let s = Vec3::new(CLOUD_ACROSS * at[0], CLOUD_HIGH * at[1] + 0.001, CLOUD_ACROSS * at[2]);
    [1. + s.dot(right), 1. - s.dot(travel.cross(right))]
}

const CLOUD_ACROSS: f32 = 0.05;
const CLOUD_HIGH: f32 = 0.1;

/// How much of its lit colour a place keeps under the cloud: the shader's `cloud_factor`.
#[allow(dead_code)]
pub(super) fn cloud_shade(cloud: f32, open: f32, ambient: f32) -> f32 {
    let lit = |sun: f32| ambient + (1. - ambient) * sun;
    lit(open.min(cloud)) / lit(open).max(1e-4)
}

/// How much of its edge light a surface keeps where the place is lit at `level` of the full light: the shader's `edge_level`. Added
/// light goes inside the hour's light, as Let's Go's own programs have it (a Pokemon's was added whole at dusk, at night and in caves).
#[allow(dead_code)]
pub(super) fn edge_level(level: f32) -> f32 {
    level.min(1.)
}

/// Where a water picture is read `t` seconds on: moved by its pace (`water_rate`).
#[allow(dead_code)]
pub(super) fn water_uv(uv: [f32; 2], rate: [f32; 2], t: f32) -> [f32; 2] {
    [uv[0] + rate[0] * t, uv[1] + rate[1] * t]
}

/// Let's Go's camera looks down 48 degrees (measured), ours 32: the difference, in radians.
#[allow(dead_code)]
pub(super) const WATER_EYE_LIFT: f32 = 0.279;

/// The `ndv` the sky's share is taken at: the eye over the sheet raised by `lift` radians, straight down at most.
#[allow(dead_code)]
pub(super) fn water_eye(ndv: f32, lift: f32) -> f32 {
    (ndv.clamp(0., 1.).asin() + lift).min(std::f32::consts::FRAC_PI_2).sin()
}

/// How much of the mirrored sky the water shows at `ndv` (the eye against the sheet's own normal): the shader's `sky_share`.
#[allow(dead_code)]
pub(super) fn water_sky_share(ndv: f32, fleck: [f32; 3]) -> f32 {
    let [low, high, strength] = fleck;
    ((1. - ndv - low) / (high.max(low) - low).max(1e-4)).clamp(0., 1.) * strength
}

/// Where the sheet's four pictures are read `t` seconds on: the two nets, then the two light pictures.
#[allow(dead_code)]
pub(super) fn water_reads(uv: [f32; 2], first: [f32; 2], third: [f32; 2], t: f32) -> [[f32; 2]; 4] {
    let (a, b) = (water_uv(uv, first, t), water_uv(uv, third, t));
    let times = |p: [f32; 2], k: f32| [p[0] * k, p[1] * k];
    [times(a, 2.), b, times(a, 3.), times(b, 2.)]
}

/// Where the sky picture is read: `view_x` is the x of the way from the water to the eye.
#[allow(dead_code)]
pub(super) fn water_sky_uv(uv: [f32; 2], view_x: f32) -> [f32; 2] {
    [uv[0] * 0.1 - 0.5 * view_x, uv[1] * 0.1]
}

/// The way up of the water's waves in the world, from the normal picture's two reads (values as the picture holds them): Let's Go's
/// program adds them, times 2 minus 1, on tangent +x, bitangent -z, normal up.
#[allow(dead_code)]
pub(super) fn water_wave(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    let t: [f32; 3] = std::array::from_fn(|i| (a[i] + b[i]) * 2. - 1.);
    let long = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt().max(1e-4);
    [t[0] / long, t[2] / long, -t[1] / long]
}

/// How far the water turns to its deeper blue in a wave's hollow (the program's (3, 1, 5.5) term).
#[allow(dead_code)]
pub(super) fn water_deep(n: [f32; 3]) -> f32 {
    ((1. - (n[0] * 3. + n[1] + n[2] * 5.5) - 0.938) / (1. - 0.938)).clamp(0., 1.)
}

/// The thin white streak on a wave's crest (the program's (5, 1, 9.5) term).
#[allow(dead_code)]
pub(super) fn water_glint(n: [f32; 3]) -> f32 {
    1. - ((1. - (n[0] * 5. + n[1] + n[2] * 9.5) - 0.757) * 4.118).clamp(0., 1.)
}

/// The shader's water colour (`own_water_colour`): the lighter blue, the deeper in a wave's hollow (`water_deep`), each net's colour
/// as light, the two light pictures' product as white, the sky picture by its share (`water_sky_share`), all times the vertex colour;
/// the glint (`water_glint`) is added after that, so it stays white on any water. The see-through is the vertex's.
#[allow(dead_code, clippy::too_many_arguments)]
pub(super) fn water_colour(deep: [f32; 3], base: [f32; 3], nets: [f32; 2], net_colours: [f32; 2], crests: [f32; 2],
                           light: [f32; 3], sky: [f32; 3], sky_weight: f32, vertex: [f32; 4], hollow: f32, glint: f32) -> [f32; 4] {
    let white = crests[0] * crests[1];
    let lit = |i: usize| {
        let body = base[i] + (deep[i] - base[i]) * hollow + nets[0] * net_colours[0] + nets[1] * net_colours[1] + white * light[i];
        ((body + (sky[i] - body) * sky_weight).clamp(0., 1.) * vertex[i] + glint).clamp(0., 1.)
    };
    [lit(0), lit(1), lit(2), vertex[3]]
}

/// Where the white band's picture is read `t` seconds on, as Let's Go's own program reads it (wave_com.bnsh_fsh): its two layers, each less
/// its own offsets (`at`: u, v, u, v), from the bottom of the picture (1 - v), both slid along the strip at `BAND_RATE`; across the strip
/// nothing moves (BUG-da3d236c).
#[allow(dead_code)]
pub(super) fn band_uv(uv: [f32; 2], offsets: [f32; 4], t: f32) -> ([f32; 2], [f32; 2]) {
    let at = |u: f32, v: f32| [uv[0] - u - t * BAND_RATE, 1.0 - uv[1] + v];
    (at(offsets[0], offsets[1]), at(offsets[2], offsets[3]))
}

/// The white band's added light: its two layers' colours summed, times the vertex's colour, times both covers summed (no cap) and the
/// vertex's alpha (BUG-5e1a7bd0).
#[allow(dead_code)]
pub(super) fn band_light(c1: [f32; 3], a1: f32, c2: [f32; 3], a2: f32, vertex: [f32; 4]) -> [f32; 3] {
    let cover = (a1 + a2) * vertex[3];
    std::array::from_fn(|i| (c1[i] + c2[i]) * vertex[i] * cover)
}

/// Let's Go writes the white band with alpha 0 over one, one less the alpha: added light. Ours is drawn premultiplied with alpha 0.
pub(crate) fn band_blend(kind: u32, mode: AlphaMode) -> AlphaMode {
    if kind == KIND_WAVE && matches!(mode, AlphaMode::Blend | AlphaMode::Mask(_)) { AlphaMode::Premultiplied } else { mode }
}

/// An arena's fog sheet (`fog01_*`, Let's Go's FieldWaterShader02 as its surf's white band is, BUG-5e1a7c7a): mixed over what lies
/// behind, never added: summed as the band it washed the Mansion's arena out to white, where Let's Go's own is dim.
pub(crate) fn fog_sheet(kind: u32, name: &str) -> bool {
    kind == KIND_WAVE && name.starts_with("fog")
}

/// The fog sheet's colour and cover: its two layers' means, times the vertex's (the shader's `foam_surface`, the sheet's arm).
#[allow(dead_code)]
pub(super) fn fog_light(c1: [f32; 3], a1: f32, c2: [f32; 3], a2: f32, vertex: [f32; 4]) -> [f32; 4] {
    let colour: [f32; 3] = std::array::from_fn(|i| (c1[i] + c2[i]) * 0.5 * vertex[i]);
    [colour[0], colour[1], colour[2], (a1 + a2) * 0.5 * vertex[3]]
}

/// A fog sheet's own bit: a band has no water of its own, so the water's is free on it.
const F_FOG_SHEET: u32 = F_OWN_WATER;

/// Picture widths a second the white band slides along its strip: Let's Go's own clips of it move Tex01 and Tex02_Translate_U by 0.25.
const BAND_RATE: f32 = 0.25;

/// 2.0.0: a made world's water says its material holds the water's two colours (make_zone: `water_own`): the shader then draws the deep and
/// the shallow water in them (`lg.deep`, `lg.base`) in place of ours. No other import says it.
const F_OWN_WATER: u32 = 128;
fn own_water(lg: &serde_json::Value) -> u32 {
    if lg["water_own"].as_u64() == Some(1) { F_OWN_WATER } else { 0 }
}

/// Whether a water's picture is placed by the world (the shader's `sea_place`): a made sea under the open sky. A river's or a pool's
/// sheet with a pace of its own (`rate`), a room's water and the older maps' keep their own coordinates.
fn sea_placed(kind: u32, lg: &serde_json::Value, sky: bool) -> bool {
    kind == KIND_WATER && own_water(lg) != 0 && sky && lg["rate"].is_null()
}

/// The sea's picture coordinates of a point of the view's frame, where `sea` moves it into the frame its zones share: a sheet runs its
/// picture at 1/6 a cell, v turned. The shader's `sea_place` is the same rule.
pub(super) fn sea_place(world: [f32; 2], sea: [f32; 2]) -> [f32; 2] {
    [(world[0] + sea[0]) / 6., -(world[1] + sea[1]) / 6.]
}

/// make_zone's `lg.mip_bias`: Let's Go's MipMapBias of the material, 0 when it names none.
fn mip_bias_of(lg: &serde_json::Value) -> f32 {
    lg["mip_bias"].as_f64().unwrap_or(0.) as f32
}

/// 2.0.0: a made world's soil layer whose edges are Let's Go's own (make_zone: `soil_mask`): the shader takes its alpha down where BlendTex (slot 5,
/// at the second coordinates) lays grass over it. 1 is carried in `rim.w`, which no kind reads otherwise (every flag bit is taken).
fn soil_mask(lg: &serde_json::Value) -> f32 {
    if lg["soil_mask"].as_u64() == Some(1) { 1. } else { 0. }
}

/// 2.0.0: what `rim.w` carries for a made world's material: 1 its soil layer's mask (soil_mask), 2 Let's Go's object shading (`toon`).
fn own_shading(lg: &serde_json::Value) -> f32 {
    if lg["toon"].as_u64() == Some(1) { 2. } else { soil_mask(lg) }
}

/// `rim.w` of a material: as `own_shading`, but -1 where Let's Go's program adds the rim colour plain and shades it with the leaf (the
/// hedge, the broadleaf crowns, the second grass card's).
fn own_shading_of(lg: &serde_json::Value) -> f32 {
    let own = own_shading(lg);
    match lg["shader"].as_str() {
        Some("FieldTreeShader01" | "FieldTreeShader04" | "FieldTreeShader05" | "FieldGrassShader02") if own == 0. => -1.,
        _ => own,
    }
}

/// 2.0.0: what `shadow.w` says, which no kind reads otherwise: 2 the file carries the shade tint (make_zone: `tint`), 1 it does not.
fn shade_says(lg: &serde_json::Value) -> f32 {
    if lg["tint"].as_u64() == Some(1) { 2. } else { 1. }
}

/// 2.0.0: a made material's highlight colour and strength (make_zone: `gleam`), zero where it has none.
fn gleam_of(lg: &serde_json::Value) -> Vec4 {
    let at = |i: usize| lg["gleam"][i].as_f64().unwrap_or(0.) as f32;
    Vec4::new(at(0), at(1), at(2), at(3))
}

/// The healing machine's own laws (make_zone: `ball`, `pane`), as `LgParams::own_law` holds them.
fn own_law(lg: &serde_json::Value) -> Vec4 {
    let at = |key: &str, i: usize| lg[key][i].as_f64().unwrap_or(0.) as f32;
    if lg["ball"].is_array() {
        Vec4::new(at("ball", 0), 0., 0., 1.)
    } else if lg["pane"].is_array() {
        Vec4::new(f32::from(u8::from(lg["streak_from_top"].as_u64() == Some(1))), at("pane", 0), at("pane", 1), 2.)
    } else {
        Vec4::ZERO
    }
}

fn ball_emission(lg: &serde_json::Value) -> Option<LinearRgba> {
    let at = |i: usize| lg["ball"][i].as_f64().unwrap_or(0.) as f32;
    lg["ball"].is_array().then(|| LinearRgba::new(at(1), at(2), at(3), 1.))
}

/// Let's Go's own program for the healing machine's balls (letsgo_field.wgsl `machine_own`): the picture, plus its rim colour where
/// the face turns from the eye, mixed by the emission's mask toward that times the strength plus the emission. No room light.
#[allow(dead_code, clippy::too_many_arguments)]
pub(super) fn ball_glow(picture: [f32; 3], mask: f32, rim_colour: [f32; 3], [min, max, strength]: [f32; 3], v_dot_n: f32, intensity: f32, emission: [f32; 3], glows: f32) -> [f32; 3] {
    let rim = ((1. - v_dot_n - min) / (max - min).max(1e-4)).clamp(0., 1.) * strength;
    std::array::from_fn(|i| {
        let c = picture[i] + mask * rim_colour[i] * rim;
        c + (intensity * c + emission[i] - c) * glows
    })
}

/// Where the screen pane's program reads its streak: by the model's second set, the face's way and the way to the eye.
#[allow(dead_code)]
pub(super) fn streak_uv(second: [f32; 2], normal: [f32; 3], eye: [f32; 3], level: f32, size: f32) -> [f32; 2] {
    [size * second[0] + normal[0] + level * (1. - eye[0]), normal[2] + level * (1. - eye[2]) - size * second[1]]
}

/// 2.0.0: what `deep.w` says, which no kind reads otherwise: 2 a cliff's edge band (make_zone: `edge`), 1 anything else.
fn edge_says(lg: &serde_json::Value) -> f32 {
    if lg["edge"].as_u64() == Some(1) { 2. } else { 1. }
}

/// 2.0.0: what `base.w` says, which no kind reads otherwise: 2 the shadow ramp is flat white (make_zone: `flat`), 1 it is not.
fn flat_says(lg: &serde_json::Value) -> f32 {
    if lg["flat"].as_u64() == Some(1) { 2. } else { 1. }
}

/// 2.0.0: the slot of a flat-ramp rock's or cliff's light ramp (make_zone puts it in 2, which no cliff's shading reads otherwise).
fn glint_slot(lg: &serde_json::Value) -> Option<usize> {
    (lg["flat"].as_u64() == Some(1) && lg["kind"].as_u64() == Some(2)).then_some(2)
}

/// 2.0.0, BUG-352e0dbe: Let's Go's ground lays a second picture over the first by its blend picture (GrassBlendTex, slot 4): a made world's
/// grass layer says 1 (GrassTex02, slot 1), its soil layer 2 (GroundTex02, slot 3), and an object material with a see-through second picture 3
/// (slot 1) (make_zone: `mix`), and a battle arena's floor 5 (slot 1, the blend picture at the second coordinates; battle_floor). Carried in
/// `white.w`, which nothing else writes. An object's second picture of light (`mix` 4, slot 2) is below zero, so none of the readers that ask
/// above takes it.
fn ground_mix(lg: &serde_json::Value) -> f32 {
    match lg["mix"].as_u64() {
        Some(1) => 1.,
        Some(2) => 2.,
        Some(3) => 3.,
        Some(4) => -1.,
        Some(5) => 4.,
        Some(6) => 5.,
        _ => 0.,
    }
}

/// Let's Go's own ground, the twin of the shader's `ground_whole`: `n` the blend picture's red mixes each pair, the mask's alpha says where the
/// grass lies (the vertex tint never does), its colour and the tint multiply, and Alpha_light shows as far as the vertex is see-through.
#[cfg(test)]
pub(super) fn lg_ground(grass: [[f32; 3]; 2], soil: [[f32; 3]; 2], n: f32, mask: [f32; 4], tint: [f32; 4], alpha_light: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| {
        let of = |pair: [[f32; 3]; 2]| pair[0][i] + (pair[1][i] - pair[0][i]) * n;
        let lay = of(soil) + (of(grass) - of(soil)) * mask[3];
        mask[i] * tint[i] * lay + alpha_light[i] * (1. - tint[3])
    })
}

/// The twin of the shader's `flat_shading`: a face's colour under its shadow colour, and a cliff's light colour where its ramp says (`high`).
#[cfg(test)]
pub(super) fn flat_lit(col: [f32; 3], shadow: [f32; 3], light: [f32; 3], high: f32, open: f32, lawn_top: bool) -> [f32; 3] {
    let high = if lawn_top { 0. } else { high };
    std::array::from_fn(|i| col[i] * (shadow[i] + (1. - shadow[i]) * open) + col[i] * light[i] * high * open)
}

/// The twin of the shader's rim strength: the file's, held to 0 to 1, times the game's own.
#[cfg(test)]
pub(super) fn rim_strength(file_strength: f32, tune: f32, flat: bool, lawn_top: bool) -> f32 {
    if flat && lawn_top { 0. } else { file_strength.clamp(0., 1.) * tune }
}

/// 2.0.0: a made world's material says its draw priority (make_zone: `priority`, 1 to 3): of two surfaces lying in one place the higher is drawn
/// over the lower, and of two blended ones it is drawn after. As `depth_bias`, which is both. No other import says it.
fn priority_bias(lg: &serde_json::Value) -> f32 {
    lg["priority"].as_u64().unwrap_or(0) as f32
}

/// BUG-5e1a7bec: a blended ground layer (the arena's sand over its lawn) lies on the ground, under whatever else is see-through. The
/// sort is by one point of each mesh, so where the sand's middle was nearer than the veil a move darkens the field with, the sand was
/// drawn over the darkness. Far enough back in the sort that nothing in a view comes before it (a made world's `priority` still orders
/// two of them).
const SOIL_FIRST: f32 = -1000.;

fn soil_bias(kind: u32, mode: AlphaMode) -> f32 {
    if kind == 1 && matches!(mode, AlphaMode::Blend) { SOIL_FIRST } else { 0. }
}

/// BUG-5e1a7c70: a see-through object laid on the ground (a cave mouth's light) is drawn after the ground's own see-through bands:
/// a band drawn over it showed its dark edge as a line. Under 1, so the polygon offset is as it was.
const OBJECT_OVER_GROUND: f32 = 0.5;
fn object_bias(kind: u32, blend5: bool, mode: AlphaMode) -> f32 {
    if kind == 0 && matches!(mode, AlphaMode::Blend) && is_overlay_decal(kind, blend5, mode) { OBJECT_OVER_GROUND } else { 0. }
}

/// BUG-5e1a7c70: every piece of a made place loads at one point, so its see-through pieces have one sort distance; the engine's sort is
/// stable and keeps the order it was handed, which the visibility threads change from picture to picture. Equal ones are put in one order
/// (by entity) ahead of it.
fn ties_in_order<T>(items: &mut [T], of: impl Fn(&T) -> u64) {
    items.sort_by_key(of);
}

fn steady_see_through(mut phases: ResMut<bevy::render::render_phase::ViewSortedRenderPhases<bevy::core_pipeline::core_3d::Transparent3d>>) {
    use bevy::render::render_phase::PhaseItem;
    for phase in phases.values_mut() {
        ties_in_order(&mut phase.items, |item| item.main_entity().id().to_bits());
    }
}

#[cfg(test)]
mod steady_order_tests {
    use super::*;

    /// BUG-5e1a7c70: the light's floor and the cliff's edge bands of a cave's mouth have one sort distance (every piece of a place
    /// loads at one point) and were drawn in the order they were handed, which changes from picture to picture.
    #[test]
    fn see_through_pieces_at_one_depth_keep_one_order_over_a_hundred_frames_with_the_eye_still() {
        let pieces = [(-9.5f32, 11u64), (-9.5, 4), (-9.5, 7), (-20., 30), (-9.5, 2)];
        let drawn = |frame: usize| {
            let mut handed = pieces.to_vec();
            handed.rotate_left(frame % pieces.len());
            if frame % 3 == 0 {
                handed.reverse();
            }
            ties_in_order(&mut handed, |p| p.1);
            handed.sort_by(|a, b| a.0.total_cmp(&b.0)); // the engine's own sort: by distance, stable
            handed.iter().map(|p| p.1).collect::<Vec<_>>()
        };
        let first = drawn(0);
        assert_eq!(first[0], 30, "distance still says the order");
        for frame in 1..100 {
            assert_eq!(drawn(frame), first, "frame {frame}");
        }
        let lines: Vec<&str> = include_str!("letsgo_material.rs").lines().map(str::trim).collect();
        assert!(lines.contains(&"render.add_systems(bevy::render::Render, steady_see_through.after(bevy::render::RenderSystems::Queue).before(bevy::render::RenderSystems::PhaseSort));"), "and the game's own frame puts them in order");
    }

    #[test]
    fn a_light_laid_on_the_floor_is_drawn_after_the_ground_s_see_through_bands() {
        assert!(object_bias(0, true, AlphaMode::Blend) > soil_bias(2, AlphaMode::Blend) + priority_bias(&serde_json::json!({})), "the cave mouth's light");
        assert!(object_bias(0, true, AlphaMode::Blend) < band_bias(KIND_WAVE), "and still under the bank's band");
        for (kind, blend5, mode) in [(2, false, AlphaMode::Blend), (0, false, AlphaMode::Blend), (KIND_WATER, true, AlphaMode::Blend), (0, true, AlphaMode::Mask(0.5))] {
            assert_eq!(object_bias(kind, blend5, mode), 0., "kind {kind} blend5 {blend5} {mode:?}");
        }
    }
}

/// `depth_bias` is also a polygon offset in the pipeline, which would push such a layer behind the ground it lies on: none for it.
fn own_offset(constant: i32) -> i32 {
    if constant < SOIL_FIRST as i32 / 2 { 0 } else { constant }
}

/// The bank's white band (Let's Go's wave kind) lies a few millimetres over the water's sheet; both are blended and placed at one point, so
/// nothing said which is drawn after: where the sheet was, it covered the foam.
fn band_bias(kind: u32) -> f32 {
    // A sheet of water is drawn before every other blended surface (the sort is by one point of each mesh, so glass standing in it
    // was painted out), the bank's band after it.
    match kind {
        KIND_WATER => -64.,
        KIND_WAVE => 8.,
        _ => 0.,
    }
}

/// Whether a tree is drawn from its second picture as a colour ramp, read by height: a Let's Go broadleaf tree
/// (FieldTreeShader04 or 05) is, whatever the file's `tex1` says; a conifer (02), a hedge (01) or anything else is not.
fn uses_ramp(shader: &str) -> bool {
    matches!(shader, "FieldTreeShader04" | "FieldTreeShader05")
}

/// A material's flag bits with the ramp bit (bit 1) cleared when the material is a tree that does not use a ramp: a conifer's
/// second picture is another colour picture (S-6), read as a ramp it drew the conifers grey-white.
/// A conifer's or flower bush's (FieldTreeShader02) GreenColor, DirlightColor and rimColor02, as its file says them.
fn conifer_colours(said: &serde_json::Value) -> Option<[[f32; 3]; 3]> {
    if said["lg"]["shader"].as_str() != Some("FieldTreeShader02") {
        return None;
    }
    let colors = &said["lg_world"]["colors"];
    colors["GreenColor"].as_array()?;
    Some(["GreenColor", "DirlightColor", "rimColor02"].map(|name| std::array::from_fn(|i| colors[name].get(i).and_then(serde_json::Value::as_f64).unwrap_or(0.) as f32)))
}

/// A made object's AutoShadow as its file says it: ShadowColor, then Shadow_Min, Shadow_Max and Shadow_Strangth; None where the
/// switch is off. The switches are the material's own over the ones it shares (`common`).
fn auto_shadow(said: &serde_json::Value) -> Option<([f32; 3], [f32; 3])> {
    let world = &said["lg_world"];
    let on = world["switches"]["AutoShadow"].as_bool().or_else(|| world["common"]["switches"]["AutoShadow"].as_bool());
    if on != Some(true) {
        return None;
    }
    let value = |name: &str, or: f64| world["values"][name].as_f64().unwrap_or(or) as f32;
    let colour = std::array::from_fn(|i| world["colors"]["ShadowColor"].get(i).and_then(serde_json::Value::as_f64).unwrap_or(1.) as f32);
    Some((colour, [value("Shadow_Min", 0.), value("Shadow_Max", 1.), value("Shadow_Strangth", 1.)]))
}

/// How much of its ShadowColor a face takes by AutoShadow, `normal` in the world (the shader's `auto_shade`): Let's Go's own fixed
/// way, (-1, 1, 1): a face looking up, south or west takes none, one looking east, north or down all of it.
#[allow(dead_code)]
pub(super) fn auto_shade(normal: [f32; 3], min: f32, max: f32, strength: f32) -> f32 {
    let toward = -normal[0] + normal[1] + normal[2];
    (((1. - toward).clamp(0., 1.) - min) / (max.max(min) - min).max(1e-4)).clamp(0., 1.) * strength
}

/// What an object's picture is multiplied by (the shader's `object_shading`): AutoShadow's ShadowColor by the share `taken` the face
/// gives it, and the light's Shadow_Color where `lit` says shade, but only on what AutoShadow left. The two colours one on the other
/// stood the S.S. Anne's shaded side 2.4 times darker than Let's Go's picture of it (BUG-06b96b5f's family).
#[allow(dead_code)]
pub(super) fn one_shade(auto: [f32; 3], taken: f32, shadow: [f32; 3], lit: f32) -> [f32; 3] {
    let held = lit.max(taken);
    std::array::from_fn(|i| (1. + (auto[i] - 1.) * taken) * (shadow[i] + (1. - shadow[i]) * held))
}

/// A pane's (FieldWindowShader) Color01 less Color02, then Min, Max and Intensity, as its file says them. The base picture is Color02
/// and the pane already (make_zone: `glass_picture`), so the program's gradient is the difference laid on it.
fn pane(said: &serde_json::Value) -> Option<([f32; 3], [f32; 3])> {
    if !said["lg"]["shader"].as_str().is_some_and(|s| s.starts_with("FieldWindowShader")) {
        return None;
    }
    let world = &said["lg_world"];
    let either = |part: &str, name: &str| world[part].get(name).or_else(|| world["common"][part].get(name)).cloned();
    let colour = |name: &str| either("colors", name).map(|c| std::array::from_fn::<f32, 3, _>(|i| c.get(i).and_then(serde_json::Value::as_f64).unwrap_or(0.) as f32));
    let value = |name: &str| either("values", name).and_then(|v| v.as_f64()).unwrap_or(0.) as f32;
    let (one, two) = (colour("Color01")?, colour("Color02")?);
    Some((std::array::from_fn(|i| one[i] - two[i]), [value("Min"), value("Max"), value("Intensity")]))
}

/// Let's Go's own program for FieldWindowShader, before its shade and the hour (the shader's `window_shading`): `base` is Color02 and
/// the pane's picture; toward the picture's v = 0 it takes Color01, from the side it whitens by Min, Max and Intensity, and glass
/// west of the eye (`to_eye_x` over 0) takes the sine of that.
#[allow(dead_code)]
pub(super) fn glass(base: [f32; 3], v: f32, v_dot_n: f32, to_eye_x: f32, top: [f32; 3], edge: [f32; 3]) -> [f32; 3] {
    let [min, max, intensity] = edge;
    let side = ((1. - v_dot_n - min) / (max.max(min) - min).max(1e-4)).clamp(0., 1.) * intensity;
    std::array::from_fn(|i| base[i] + (1. - v.clamp(0., 1.)) * top[i] + side + to_eye_x.sin().max(0.))
}

/// What FieldTreeShader02 draws with, from its material.
#[allow(dead_code)]
pub(super) struct Conifer {
    pub green: [f32; 3],
    pub shade: [f32; 3],
    pub rim_colour: [f32; 3],
    pub light: [f32; 3],
    pub rim_two: [f32; 3],
    /// RimLight_Min, RimLight_Max, RimLight_Strength.
    pub rim: [f32; 3],
}

/// Let's Go's own program for FieldTreeShader02 (the shader's `conifer_shading`): the dark body (Texture01), plus, only where the mask of
/// the tufts' tips (Texture02) has them, the edge light, a second edge term and the light the light table gives; where the vertex's alpha
/// is 0 it is GreenColor instead (a bush's white stamens); all of it times the shade mix.
#[allow(dead_code)]
pub(super) fn conifer(body: [f32; 3], mask: f32, vertex: [f32; 4], c: &Conifer, v_dot_n: f32, table_light: f32, lit: f32) -> [f32; 3] {
    let [min, max, strength] = c.rim;
    let rim = ((1. - v_dot_n - min) / (max.max(min) - min).max(1e-4)).clamp(0., 1.) * strength;
    let rim_two = 1. - ((1. - v_dot_n) / 0.6).clamp(0., 1.);
    std::array::from_fn(|i| {
        let sum = body[i] + mask * (c.rim_colour[i] * rim + c.rim_two[i] * rim_two + c.light[i] * table_light);
        let seen = c.green[i] + (vertex[i] * sum - c.green[i]) * vertex[3];
        seen * (c.shade[i] + (1. - c.shade[i]) * lit)
    })
}

/// Let's Go's own program for a leaf under FieldObjectShader (the shader's `object_shading`): the rim colour is added plain to the
/// picture, at the file's own band and strength, where the material's HighlightMap marks it; the shade then dims the sum.
#[allow(dead_code)]
pub(super) fn leaf(body: [f32; 3], rim_colour: [f32; 3], [min, max, strength]: [f32; 3], mask: f32, v_dot_n: f32, shade: [f32; 3], lit: f32) -> [f32; 3] {
    let rim = ((1. - v_dot_n - min) / (max.max(min) - min).max(1e-4)).clamp(0., 1.) * strength;
    std::array::from_fn(|i| (body[i] + rim_colour[i] * rim * mask) * (shade[i] + (1. - shade[i]) * lit))
}

/// The picture a leaf's rim is marked by: the HighlightMap of a made world's plant under the object shader (the made file lists it
/// with its other pictures, and gives it no slot of its own).
pub(super) fn leaf_mark(said: &serde_json::Value) -> Option<usize> {
    let lg = &said["lg"];
    if lg["foliage"].as_u64() != Some(1) || own_shading(lg) <= 1.5 {
        return None;
    }
    said["lg_world"]["maps"].as_array()?.iter().find(|m| m["slot"] == "HighlightMap")?["texture"].as_u64().map(|t| t as usize)
}

fn tree_bits(kind: u32, shader: &str, flags: u32) -> u32 {
    if kind == KIND_TREE && !uses_ramp(shader) { flags & !(1 << 1) } else { flags }
}

/// Whether a mesh of this material takes nothing from its vertex colours (a broadleaf tree: its colour is its ramp's).
pub(super) fn wants_plain_vertices(lg: &serde_json::Value) -> bool {
    uses_ramp(lg["shader"].as_str().unwrap_or(""))
}

/// Takes `ATTRIBUTE_COLOR` off a mesh; true when there was one to take off.
pub(super) fn plain_vertices(mesh: &mut Mesh) -> bool {
    mesh.remove_attribute(Mesh::ATTRIBUTE_COLOR).is_some()
}

/// Marks a mesh entity `plain_broadleaf_trees` has seen.
#[derive(Component)]
pub(super) struct PlainSeen;
pub(super) fn plain_broadleaf_trees(
    mut c: Commands,
    drawn: Query<(Entity, &Mesh3d, &GltfMaterialExtras), Without<PlainSeen>>,
    mut meshes: ResMut<Assets<Mesh>>,
    bounds: Res<super::cpu_copies::MeshBounds>,
) {
    for (entity, mesh, extras) in &drawn {
        let wanted = serde_json::from_str::<serde_json::Value>(&extras.value).is_ok_and(|j| wants_plain_vertices(&j["lg"]));
        if !wanted {
            c.entity(entity).try_insert(PlainSeen);
            continue;
        }
        let Some(m) = meshes.get(&mesh.0) else {
            if bounds.released(mesh.0.id()) {
                c.entity(entity).try_insert(PlainSeen);
            }
            continue;
        };
        if m.attribute(Mesh::ATTRIBUTE_COLOR).is_some() {
            if let Some(m) = meshes.get_mut(&mesh.0) {
                plain_vertices(m);
            }
        }
        c.entity(entity).try_insert(PlainSeen);
    }
}

/// Marks a mesh entity `soil_lawns` has seen; `SoilLawn` marks one whose soil layer has a lawn in it; `SoilEdged` one `soil_edge_material` has dealt with.
#[derive(Component)]
pub(super) struct SoilSeen;
#[derive(Component)]
pub(super) struct SoilLawn;
#[derive(Component)]
pub(super) struct SoilEdged;

/// The soil weights of a mesh (the alpha of its vertex colours), None when it has none in a form read here.
fn soil_weights(m: &Mesh) -> Option<Vec<f32>> {
    match m.attribute(Mesh::ATTRIBUTE_COLOR) {
        Some(bevy::mesh::VertexAttributeValues::Float32x4(c)) => Some(c.iter().map(|v| v[3]).collect()),
        _ => None,
    }
}

/// Finds the soil layers that have a lawn in them, from each one's own vertex colours (the made file is not changed). Like `plain_broadleaf_trees` it reads the
/// mesh once, as soon as it is loaded, before `cpu_copies` lets its bytes go; a mesh whose bytes are gone is left as it is (no soil edge).
pub(super) fn soil_lawns(
    mut c: Commands,
    drawn: Query<(Entity, &Mesh3d, &GltfMaterialExtras, Option<&bevy::gltf::GltfMaterialName>), Without<SoilSeen>>,
    meshes: Res<Assets<Mesh>>,
    bounds: Res<super::cpu_copies::MeshBounds>,
) {
    for (entity, mesh, extras, name) in &drawn {
        let Some(name) = name.map(|n| n.0.as_str()).filter(|n| n.ends_with("_soil")) else {
            c.entity(entity).try_insert(SoilSeen);
            continue;
        };
        let said = serde_json::from_str::<serde_json::Value>(&extras.value).unwrap_or_default();
        let kind = said["lg"]["kind"].as_u64().unwrap_or(0) as u32;
        // lawn-band (BUG-352e0dbe): a made world's zone (`lg_world`) holds Let's Go's own blend weights, drawn as they are.
        if said.get("lg_world").is_some() || !is_soil_layer(kind, name) {
            c.entity(entity).try_insert(SoilSeen);
            continue;
        }
        let Some(m) = meshes.get(&mesh.0) else {
            if bounds.released(mesh.0.id()) {
                c.entity(entity).try_insert(SoilSeen);
            }
            continue;
        };
        if soil_weights(m).is_some_and(soil_layer_has_lawn) {
            c.entity(entity).try_insert(SoilLawn);
        }
        c.entity(entity).try_insert(SoilSeen);
    }
}

/// Gives each soil layer with a lawn the material with the soil edge on (`with_soil_edge`): one such material for each field material, shared by every
/// layer that wears it (a lawn's neighbour layer of the same file that is ground all over keeps the plain one).
pub(super) fn soil_edge_material(
    mut c: Commands,
    lawns: Query<(Entity, &MeshMaterial3d<FieldMaterial>), (With<SoilLawn>, Without<SoilEdged>)>,
    mut field: ResMut<Assets<FieldMaterial>>,
    mut owners: ResMut<LgOwners>,
    mut twins: Local<HashMap<AssetId<FieldMaterial>, Handle<FieldMaterial>>>,
    mut tick: Local<u32>,
) {
    *tick = tick.wrapping_add(1);
    if *tick % 120 == 0 {
        twins.retain(|id, _| field.get(*id).is_some());
    }
    for (entity, material) in &lawns {
        let from = material.0.id();
        let handle = match twins.get(&from) {
            Some(h) => h.clone(),
            None => {
                let Some(edged) = field.get(&material.0).and_then(with_soil_edge) else {
                    c.entity(entity).try_insert(SoilEdged);
                    continue;
                };
                let handle = field.add(edged);
                if let Some(owner) = owners.0.get(&from).cloned() {
                    owners.0.insert(handle.id(), owner);
                }
                twins.insert(from, handle.clone());
                handle
            }
        };
        c.entity(entity).try_insert((MeshMaterial3d(handle), SoilEdged));
    }
}

/// PICTURES-FROM-THE-BOTTOM-1221, point 1: the Let's Go field shaders whose models count V from the bottom of the picture (every Let's Go model does;
/// glTF and the game count from the top). A tiled plain picture (ground, cliff, rock, water, forest shadow, arena floor) cannot tell which way is right and
/// is left alone; so are people and effects (kind), whatever their shader is called. The sky dome is turned: its picture has a bottom, the clouds.
fn turned_family(shader: &str, kind: u32) -> bool {
    let family = ["FieldObjectShader", "FieldDefaultShader", "FieldWindowShader", "FieldTreeShader", "FieldGrassShader", "FieldEncGrassShader"];
    family.iter().any(|f| shader.starts_with(f)) && matches!(kind, 0 | KIND_TREE | KIND_BLEND2 | KIND_SKY)
}

/// Point 2: a grass card or tuft picture is a bake the importer already turned (gf2glb `_cut_card_texture`, `decoration_texture`, `_tuft_atlas_texture`);
/// gf2glb names it `<material>|<picture>__cards` or `__tufts`.
fn baked_upside_down(material_name: &str) -> bool {
    let picture = material_name.split_once('|').map_or("", |(_, p)| p);
    picture.ends_with("__cards") || picture.ends_with("__tufts")
}

/// Point 3: the files the importer wrote with V already from the top. The kit pack's models (kit.json, rooms.json pieces and slice-models.json
/// things whose source is `buildmodel/...`) went through `whole_model`, which turns them; the door models, the riser skirts and the border strips
/// lay their own coordinates from the top.
#[derive(Default, Debug)]
pub(super) struct Upright {
    files: HashSet<String>,
}

/// Name endings of the files the importer lays from the top: `<map>_doors.glb`, `<map>_skirt.glb`, `<map>_border.glb`.
pub(super) const UPRIGHT_ENDINGS: [&str; 3] = ["_doors.glb", "_skirt.glb", "_border.glb"];

impl Upright {
    /// Reads the three lists under `assets` (kit.json, rooms.json, slice-models.json); a list that is missing or does not read adds nothing and
    /// logs one line.
    pub(super) fn load(assets: &std::path::Path) -> Self {
        let mut files = HashSet::new();
        let read = |rel: &str| -> Option<serde_json::Value> {
            let text = match std::fs::read_to_string(assets.join(rel)) {
                Ok(t) => t,
                Err(e) => {
                    warn!("picture turn: {rel} does not read ({e}); its pieces are turned as any other file");
                    return None;
                }
            };
            serde_json::from_str(&text).map_err(|e| warn!("picture turn: {rel} is not json ({e})")).ok()
        };
        let from_kit = |row: &serde_json::Value| row["source"].as_str().is_some_and(|s| s.starts_with("buildmodel/"));
        if let Some(kit) = read("letsgo/kit/kit.json") {
            for row in kit.as_object().into_iter().flat_map(|o| o.values()) {
                if let (true, Some(path)) = (from_kit(row), row["path"].as_str()) {
                    files.insert(path.replace('\\', "/"));
                }
            }
        }
        if let Some(rooms) = read("letsgo/rooms/rooms.json") {
            for room in rooms["rooms"].as_object().into_iter().flat_map(|o| o.values()) {
                for piece in room["pieces"].as_object().into_iter().flat_map(|o| o.values()) {
                    if let (true, Some(path)) = (from_kit(piece), piece["path"].as_str()) {
                        files.insert(path.replace('\\', "/"));
                    }
                }
            }
        }
        if let Some(rows) = read("models/slice-models.json") {
            for row in rows.as_array().into_iter().flatten() {
                if let (true, Some(file)) = (row["letsgo_pack"].as_str().is_some_and(|p| p.ends_with("buildmodel.gfpak")), row["file"].as_str()) {
                    files.insert(file.replace('\\', "/"));
                }
            }
        }
        Self { files }
    }

    /// Whether the importer wrote the glTF file at asset path `path` with V from the top already.
    pub(super) fn written_upright(&self, path: &str) -> bool {
        let path = path.replace('\\', "/");
        UPRIGHT_ENDINGS.iter().any(|e| path.ends_with(e)) || self.files.contains(&path)
    }
}

/// Whether a field material is drawn with its picture turned (`picture_turn`): scene_anim.rs keeps the turn on a moving picture.
/// A field material's rim colour, and its setting by a scene's clip.
pub(super) fn rim_of(m: &FieldMaterial) -> Vec3 {
    m.extension.p.rim_color.truncate()
}
pub(super) fn set_rim(m: &mut FieldMaterial, rim: Vec3) {
    m.extension.p.rim_color = rim.extend(m.extension.p.rim_color.w);
}

pub(super) fn v_turned(m: &FieldMaterial) -> bool {
    m.extension.p.flags & F_V_TURNED != 0
}

/// A field material drawn with its picture turned, for the scene animation's tests.
#[cfg(test)]
pub(super) fn turned_material_for_tests() -> FieldMaterial {
    let mut m = FieldMaterial { base: StandardMaterial::default(), extension: LgExt::default() };
    m.extension.p.flags |= F_V_TURNED;
    m
}

/// The lists, read once from the install's assets.
fn upright() -> &'static Upright {
    static UPRIGHT: std::sync::OnceLock<Upright> = std::sync::OnceLock::new();
    UPRIGHT.get_or_init(|| Upright::load(&super::models::asset_root()))
}

/// Whether a material of `shader` and `kind`, named `material_name` (`<name>|<picture>`), in the glTF file at asset path `path`, is drawn with its
/// picture read from the bottom (v -> 1 - v). The only place the question is answered.
pub(super) fn picture_turn(shader: &str, kind: u32, material_name: &str, path: &str, upright: &Upright) -> bool {
    turned_family(shader, kind) && !baked_upside_down(material_name) && !upright.written_upright(path)
}

/// `picture_turn` for material `index` of the glb file `glb` at asset path `path`, from the file's own words.
pub(super) fn turns_material(glb: &[u8], index: usize, path: &str) -> bool {
    let json: Option<serde_json::Value> = glb.get(12..16).and_then(|n| n.try_into().ok())
        .and_then(|n| glb.get(20..20 + u32::from_le_bytes(n) as usize)).and_then(|j| serde_json::from_slice(j).ok());
    let Some(material) = json.as_ref().map(|j| &j["materials"][index]) else { return false };
    let lg = &material["extras"]["lg"];
    picture_turn(lg["shader"].as_str().unwrap_or(""), lg["kind"].as_u64().unwrap_or(0) as u32, material["name"].as_str().unwrap_or(""), path, upright())
}

/// The picture transform a material is drawn with: with `turn`, (u, v) -> (u, 1 - v) after any transform the file gave; else the one it has.
pub(super) fn turned_uv_transform(turn: bool, current: Affine2) -> Affine2 {
    if !turn {
        return current;
    }
    Affine2::from_cols(Vec2::new(1.0, 0.0), Vec2::new(0.0, -1.0), Vec2::new(0.0, 1.0)) * current
}

/// How far the camera's view of the player is faded through scenery (S-12): the radius round the line from the eye to the
/// player's head, and how quickly the fade comes in (seconds).
const FADE_RADIUS: f32 = 1.7;
/// Half the width of the strip of encounter grass a battle clears (the row's own half width, with a little over).
const CLEAR_HALF_WIDTH: f32 = 1.6;
const FADE_SECONDS: f32 = 0.15;

/// S-12: what stands between the camera and the player is drawn faded (a dither that leaves about 15 percent), on every
/// outdoor map, by one rule in the field shader: a piece of scenery above the player's waist and within FADE_RADIUS of
/// the line from the eye to the head. Nothing here knows a piece: the camera keeps its distance, and the pieces on the
/// line thin out. This system keeps the line (`FadeLine`) each frame; `upload_fade` writes it into the one buffer every field material reads.
pub(super) fn fade(
    time: Res<Time<Real>>,
    p: Res<Preferences>,
    s: Res<Simulation>,
    camera: Query<&GlobalTransform, With<SceneCamera>>,
    battle: Res<battle_screen::Screen>,
    scenery: Res<super::models::Scenery>,
    field: Option<Res<field_screen::Field>>,
    near: Option<Res<InRoom>>,
    mut line: ResMut<FadeLine>,
    mut strength: Local<f32>,
    mut last: Local<Option<FadeParams>>,
) {
    // (A battle on the world keeps the field's fade: what stands between the camera and RED thins out, BS-8.)
    let in_battle = battle.active && !super::battle_stage::world_battle();
    // D-1550: on a made zone nothing is faded, thinned or cut for the player's sake: everything stays solid, and at once.
    let map = s.world.map(&s.game.map);
    let made = !map.heights.is_empty();
    let outdoors = p.third_person && !in_battle && !made && p.letsgo_scenery && !map.indoor;
    // FR3D_NO_FADE (a measuring run): the fade stays off, to time the game without it.
    let goal = if outdoors && std::env::var_os("FR3D_NO_FADE").is_none() { 1. } else { 0. };
    let before = *strength;
    let step = time.delta_secs() / FADE_SECONDS;
    if made {
        *strength = 0.;
    }
    *strength = if *strength < goal { (*strength + step).min(goal) } else { (*strength - step).max(goal) };
    // Idle: nothing to fade now and nothing was the frame before (indoors, in a battle, off): no work at all.
    let clearing = !made && battle.active && super::battle_stage::world_battle();
    // (but a room's rim is cut by the eye this line holds: it is written there too)
    let tabled = near.is_some_and(|n| n.0);
    if *strength == 0. && before == 0. && !clearing && !tabled && last.is_none_or(|l| l.a.w == 0. && l.d.w == 0.) {
        return;
    }
    let Some(eye) = camera.iter().next().map(|t| t.translation()) else { return };
    let head = if battle.active && super::battle_stage::world_battle() {
        super::battle_stage::Layout::of(&battle).person(0) + Vec3::Y * 1.15
    } else {
        s.displayed + Vec3::Y * 1.15
    };
    let (c, d) = if clearing {
        let layout = super::battle_stage::Layout::of(&battle);
        let (red, foe) = (layout.person(0), layout.person(1));
        {
            // (The camera's own eye: the idle arc moves it round the battle, BC-8, and what stands between it and the foe thins out.)
            let lens = if eye.is_finite() { eye } else { layout.eye() };
            (Vec3::new(lens.x, red.y, lens.z).extend(CLEAR_HALF_WIDTH), foe.extend(1.))
        }
    } else {
        (Vec4::ZERO, Vec4::ZERO)
    };
    // (The weather's shade is `weather_screen::step`'s, SWEET SCENT's red `field_screen::sweet_tint`'s: kept as they are.)
    let most = fade_most(s.world.map(&s.game.map).closed_over());
    // D-1146: the eye is inside the building the player has just come out of, below its roof: its pieces near the eye are cleared as leaves are.
    // BUG-da09eb6a: and the building he stands under is cleared the same way.
    let inside = super::presentation::eye_inside_came_out(&scenery, &s.game.map, eye) || super::presentation::stands_under(&scenery, &s.game.map, head);
    // The people and items near RED (on foot, a battle's line is its own): the point looked at is a person's head, a ball's top.
    let heads: Vec<[f32; 3]> = field.as_ref().filter(|_| !clearing && *strength > 0.).map_or_else(Vec::new, |field| {
        field.actors.actors.iter().filter_map(|actor| {
            let (at, _) = field.actors.displayed(actor.object.local_id)?;
            let up = if actor.object.graphics.ends_with("ITEM_BALL") { 0.5 } else { 1.15 };
            Some([at[0], scenery.ground(p.letsgo_scenery, &s.game.map, at[0], at[1]) + up, at[1]])
        }).collect()
    });
    let mut others = [Vec4::ZERO; firered_native_prototype::cutaway::OTHERS_MOST];
    for (slot, head_) in others.iter_mut().zip(firered_native_prototype::cutaway::others(head.to_array(), &heads)) {
        *slot = Vec3::from_array(head_).extend(1.);
    }
    let want = FadeParams { others, a: eye.extend(*strength), b: head.extend(FADE_RADIUS), c, d, e: line.0.e, shade: line.0.shade, sea: line.0.sea, f: Vec4::new(most, if inside { 1. } else { 0. }, if s.world.map(&s.game.map).behavior(s.game.position) == super::world_fill::MB_LADDER { 1. } else { 0. }, 0.) };
    if last.is_some_and(|l| l.a == want.a && l.b == want.b && l.c == want.c && l.d == want.d && l.f == want.f && l.others == want.others) {
        return;
    }
    *last = Some(want);
    // (The line only: the GPU buffer is written in place from it in the render world; no asset and no material changes.)
    line.0 = want;
}

/// A plain piece's standard material in the field material's own shader (kind 0, no flags: the same PBR lighting as it had), so it reads
/// the shared fade buffer as every world material does (SWEET SCENT's red, `FadeParams::e`; the weather's shade, `FadeParams::shade`:
/// `weather_screen::shade_plain`).
pub(super) fn plain(base: &StandardMaterial, fade: &FadeBuffer, object: bool) -> FieldMaterial {
    let flags = if object { F_SCENT_OBJECT } else { 0 };
    FieldMaterial {
        base: base.clone(),
        extension: LgExt { p: LgParams { light_ref: LIGHT_REF, tune: TUNE, flags, ..Default::default() }, fade: fade.0.clone(), ..Default::default() },
    }
}

/// The evolution scene's white (0 to 1): this material's lit colour mixed to white, the same for every kind of material.
pub(super) fn set_white(m: &mut FieldMaterial, amount: f32) {
    m.extension.p.white.x = amount.clamp(0., 1.);
}

/// A stat change's stripes on this material (a character's): `alpha` how much they show (0 takes them off), `scroll` how far they have
/// run and `tile` the length of one tile (metres), `down` the downward arrows, `colours` (sRGB) the field, the edge and the middle.
pub(super) fn set_stripe(m: &mut FieldMaterial, alpha: f32, scroll: f32, tile: f32, down: bool, colours: [[u8; 3]; 3]) {
    let lin = |c: [u8; 3]| {
        let l = bevy::color::LinearRgba::from(bevy::color::Color::srgb_u8(c[0], c[1], c[2]));
        Vec4::new(l.red, l.green, l.blue, 1.)
    };
    m.extension.p.stripe = Vec4::new(alpha.clamp(0., 1.), scroll, tile.max(0.01), if down { 1. } else { 0. });
    m.extension.p.stripe_field = lin(colours[0]);
    m.extension.p.stripe_edge = lin(colours[1]);
    m.extension.p.stripe_middle = lin(colours[2]);
}

/// Settings toggle: flip the shading flag on every field material.
pub(super) fn toggle(p: Res<Preferences>, mut field: ResMut<Assets<FieldMaterial>>, mut last: Local<Option<bool>>) {
    if *last == Some(p.letsgo_shading) {
        return;
    }
    let first = last.is_none();
    *last = Some(p.letsgo_shading);
    if first {
        return;
    }
    for (_, m) in field.iter_mut() {
        if m.extension.p.flags & F_PLAIN != 0 {
            continue;
        }
        if p.letsgo_shading { m.extension.p.flags |= F_ON; } else { m.extension.p.flags &= !F_ON; }
    }
}

/// The look report's picture mode: set it on every character material (or only on LookOnly's model's)
/// when it changes.
pub(super) fn look(look: Res<LookPass>, only: Res<LookOnly>, owners: Res<LgOwners>, mut field: ResMut<Assets<FieldMaterial>>, mut last: Local<(u32, Option<String>)>) {
    if last.0 == look.mode && last.1 == only.0 {
        return;
    }
    *last = (look.mode, only.0.clone());
    let ids: Vec<AssetId<FieldMaterial>> = field.ids().collect();
    for id in ids {
        let mine = only.0.as_ref().is_none_or(|p| owners.0.get(&id) == Some(p));
        let Some(m) = field.get_mut(id) else { continue };
        if m.extension.p.kind == KIND_CHAR {
            let mode = if mine { look.mode } else { 0 };
            m.extension.p.flags = (m.extension.p.flags & !(F_LOOK_ALBEDO | F_LOOK_LIGHT)) | mode;
        }
    }
}

/// A texture's mip chain being built on a worker thread (Bevy's own pattern for work too long for a frame: `examples/async_tasks/
/// async_compute.rs`: a task spawned on `AsyncComputeTaskPool`, polled each frame with `block_on(future::poll_once(..))`). Building the
/// chain of a 2048 x 2048 texture on the main thread took a frame of its own, and a map's file brings dozens of them in one frame.
pub(super) struct MipJob {
    id: AssetId<Image>,
    clamp: bool,
    task: bevy::tasks::Task<(Vec<u8>, u32)>,
}
/// How many mip chains are built at once, and how many bytes of finished chains are given back to the image assets in one frame (each is
/// then copied for the render world and uploaded: `RenderAssetBytesPerFrame` takes it from there; at least one is given back a frame, so a
/// 2048 x 2048 chain (21 MB) is one texture a frame: the number is a floor for the others, not a cap).
///
/// While a texture's job runs its image has no pixels: nothing may `get_mut` a file texture in that time (the render world would be
/// given an empty texture, drawn black until the chain is given back). The clamp loop below skips images with a job for that reason.
const MIP_JOBS: usize = 2;
/// How many textures have a mip chain waiting or being built, and which (the place is not as it will be drawn while one a node of
/// its own binds does: `scenery_loaded`).
#[derive(Resource, Default)]
pub(super) struct MipWork(pub usize, pub std::collections::HashSet<AssetId<Image>>);
const MIP_APPLY_BYTES: usize = 8 << 20;

/// The filtering a texture with its mip chain is drawn with: linear within and between levels, 8x anisotropic; the wrap is the texture's own.
fn chain_sampler(sampler: &ImageSampler) -> ImageSamplerDescriptor {
    let mut d = match sampler {
        ImageSampler::Descriptor(d) => d.clone(),
        ImageSampler::Default => ImageSamplerDescriptor::linear(),
    };
    d.mag_filter = ImageFilterMode::Linear;
    d.min_filter = ImageFilterMode::Linear;
    d.mipmap_filter = ImageFilterMode::Linear;
    d.anisotropy_clamp = 8;
    d
}

/// A picture of a glTF file that arrives with its whole mip chain: every picture the importers write (tools/letsgo/mips.py, row
/// scenery-textures-decoded). Its chain is the one `build_mips` makes and a light ramp's clamp is in the file's own sampler
/// (gf2glb.GLB.clamp_ramps), so nothing is left to do to it on the CPU: it gets the filtering of a chain (`chain_sampler`) and is made
/// GPU-only before the render world first takes it. Bevy moves a GPU-only asset out of the main world when it extracts it
/// (bevy_render 0.17.3 render_asset.rs:285-290) and the render world lets the pixels go once they are written to the GPU, so they are in
/// main memory only from the frame the file's read lands to that frame's extraction: no queue, no copy kept (they used to wait in
/// `images`' queue at full size, 2.03 GB of the Vermilion bike smoke's scenery). The change is made untracked, in PostUpdate after Bevy
/// sends the frame's asset events and before the extraction, so the picture is extracted once, by its `Added`. A file read again (Bevy
/// reads a file a second time when two of its labels are asked for before its first read lands, bevy_asset 0.17.3 server/mod.rs:750-763,
/// and on a reload; `hold_textures` reads a file again when a texture was let go before it could be taken) puts a fresh copy of each
/// picture in its place, with its pixels and both worlds' usage again, and that copy is made GPU-only the same way. In the game the first
/// copy has left the main world at its extraction (`Assets::remove`, render_asset.rs:285-290), so the fresh copy arrives as an `Added`;
/// where the first copy is still there (a second read in the frame of the first, or a world with no render side) it arrives as a
/// `Modified`, which is acted on only for a picture whose chain came in its file (`LgImages::from_file`), never for a chain `images` built
/// on the CPU and gave back (that is a `Modified` too, and its clamp may still be registered after it). A picture without its chain (a .png the game loads by its own path, or a .glb written before this
/// row until Setup makes its group again) is `images`' to mip.
pub(super) fn arrived_with_chain(
    mut events: MessageReader<AssetEvent<Image>>,
    mut images: ResMut<Assets<Image>>,
    mut lg_images: ResMut<LgImages>,
    server: Res<AssetServer>,
) {
    for event in events.read() {
        let (id, again) = match event {
            AssetEvent::Added { id } => (id, false),
            AssetEvent::Modified { id } => (id, true),
            _ => continue,
        };
        if again && !lg_images.from_file.contains(id) {
            continue;
        }
        // `images` has already given this picture its chain (done, and not from its file): an `Added` read after that is not a chain that
        // came in the file (a fast task pool gives the chain back in the frame the event is first seen, before this system runs).
        if !again && lg_images.done.contains(id) && !lg_images.from_file.contains(id) {
            continue;
        }
        let from_glb = server.get_path(*id).is_some_and(|p| {
            p.path().extension().is_some_and(|e| e == "glb") && p.label().is_some_and(|l| l.starts_with("Texture"))
        });
        if !from_glb {
            continue;
        }
        // Gone already: let go in the frame its file landed (nothing holds it), so there is nothing to keep out of memory.
        let Some(image) = images.get_mut_untracked(*id) else { continue };
        // One level: a .glb written before this row, `images`' to mip. Not in the main world: already GPU-only.
        if image.texture_descriptor.mip_level_count < 2 || !image.asset_usage.contains(bevy::asset::RenderAssetUsages::MAIN_WORLD) {
            continue;
        }
        image.sampler = ImageSampler::Descriptor(chain_sampler(&image.sampler));
        image.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
        note_picture(&mut lg_images, *id, image);
        // Done for `images`: never queued, its clamp (if it is a ramp) came with the file, already GPU-only.
        lg_images.done.insert(*id);
        lg_images.clamped.insert(*id);
        lg_images.gpu.insert(*id);
        lg_images.from_file.insert(*id);
    }
}

/// Notes a picture's key as its pixels leave for the card (`picture_share`: equal pictures draw from one texture).
fn note_picture(lg_images: &mut LgImages, id: AssetId<Image>, image: &Image) {
    lg_images.noted.extend(super::picture_share::hash_of(image).map(|key| (id, key)));
}

/// A picture `images` is to build a chain for: an 8-bit colour picture of one level and one layer, its pixels in memory, at least 4 by 4.
fn to_mip(image: &Image) -> bool {
    let fmt = image.texture_descriptor.format;
    let ok_fmt = matches!(fmt, TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm);
    let size = image.texture_descriptor.size;
    let usage_ok = !image.texture_descriptor.usage.contains(bevy::render::render_resource::TextureUsages::RENDER_ATTACHMENT);
    ok_fmt && usage_ok && image.texture_descriptor.mip_level_count == 1 && size.depth_or_array_layers == 1 && image.data.is_some() && size.width >= 4 && size.height >= 4
}

/// A picture taken out of the main world is gone with what was done, and what waits, for it: a chain being built from the old pixels
/// is let go (its task is dropped), so a fresh copy of the same id (its file read again, maybe with its chain) is never given them.
fn forget_removed(id: AssetId<Image>, lg_images: &mut LgImages, queued: &mut std::collections::VecDeque<AssetId<Image>>, jobs: &mut Vec<MipJob>) {
    lg_images.done.remove(&id);
    lg_images.clamped.remove(&id);
    lg_images.gpu.remove(&id);
    lg_images.from_file.remove(&id);
    queued.retain(|q| *q != id);
    jobs.retain(|j| j.id != id);
}

/// Mipmaps + 8x anisotropic filtering for every loaded RGBA8 texture that comes without its chain (one the game loads by its own path);
/// clamp for light ramps. Alpha-tested foliage keeps its coverage in the smaller mips.
pub(super) fn images(
    mut events: MessageReader<AssetEvent<Image>>,
    mut images: ResMut<Assets<Image>>,
    mut lg_images: ResMut<LgImages>,
    server: Res<AssetServer>,
    mut queued: Local<std::collections::VecDeque<AssetId<Image>>>,
    mut jobs: Local<Vec<MipJob>>,
    work: Option<ResMut<MipWork>>,
    mut standard: Option<ResMut<Assets<StandardMaterial>>>,
    mut field: Option<ResMut<Assets<FieldMaterial>>>,
    mut last: Local<HashSet<AssetId<Image>>>,
) {
    let _slow = Timed::new("letsgo_images");
    // The pictures this frame gives the render world anew: the materials that hold them are marked changed in the next frame (`last`). Bevy
    // does not order the materials' preparation after the pictures' (`ErasedRenderAssetPlugin`, AFTER = ()), so marked in this frame a
    // material could be bound to the texture that is about to be replaced; a frame later the card holds the new one, or none yet and the material waits.
    let mut anew: HashSet<AssetId<Image>> = HashSet::new();
    // Ramps registered after their image loaded (not one whose chain is being built: its pixels are with the worker, and the
    // image is given back with its clamp then).
    let pending: Vec<AssetId<Image>> = lg_images.clamp.difference(&lg_images.clamped).copied().filter(|id| !jobs.iter().any(|j| j.id == *id)).collect();
    for id in pending {
        let Some(image) = images.get_mut(id) else { continue };
        let mut d = match &image.sampler { ImageSampler::Descriptor(d) => d.clone(), ImageSampler::Default => ImageSamplerDescriptor::linear() };
        d.address_mode_u = ImageAddressMode::ClampToEdge;
        d.address_mode_v = ImageAddressMode::ClampToEdge;
        image.sampler = ImageSampler::Descriptor(d);
        lg_images.clamped.insert(id);
    }
    // A texture mipped and clamped, held by a material: its pixels are on the GPU, so the copy in memory goes (BL-3287).
    // The pixels are never read again (a scene spawned again reads meshes, not textures).
    let ready: Vec<AssetId<Image>> = lg_images.seen.iter()
        .filter(|id| lg_images.done.contains(id) && !lg_images.gpu.contains(id) && (!lg_images.clamp.contains(id) || lg_images.clamped.contains(id)))
        .copied().collect();
    for id in ready {
        if let Some(image) = images.get_mut(id) {
            image.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
            note_picture(&mut lg_images, id, image);
            lg_images.gpu.insert(id);
            anew.insert(id);
        }
    }
    let mut ids: Vec<AssetId<Image>> = Vec::new();
    for e in events.read() {
        match e {
            // `Added` alone, never `LoadedWithDependencies`: that one is sent in PreUpdate of the frame the file lands, `Added` in its PostUpdate,
            // so a chain started on it took the pixels before the render world had cloned them, and the card got an empty picture (BUG-b68869bf).
            AssetEvent::Added { id } => ids.push(*id),
            // A picture the render world took out of the main world (its extraction, `Assets::remove`) is gone with what was done for it:
            // if its file is read again the fresh copy arrives as an `Added` of the same id, and when it has one level (a .glb written
            // before its pictures carried their chains) it is to be mipped, clamped and made GPU-only again, not skipped as done.
            // (A copy that comes with its chain is `arrived_with_chain`'s, which has no done check.)
            AssetEvent::Removed { id } => {
                // A fresh copy with its chain already in the main world (`arrived_with_chain` ran in PostUpdate, a frame ahead of this
                // event) keeps what it set.
                if images.get(*id).is_some_and(|i| i.texture_descriptor.mip_level_count > 1) {
                    continue;
                }
                forget_removed(*id, &mut lg_images, &mut queued, &mut jobs);
            }
            _ => {}
        }
    }
    for id in ids {
        // Only file / glTF textures (never font atlases or render targets).
        if lg_images.done.contains(&id) || queued.contains(&id) || jobs.iter().any(|j| j.id == id) || server.get_path(id).is_none() {
            continue;
        }
        let Some(image) = images.get(id) else { continue };
        if !to_mip(image) {
            continue;
        }
        queued.push_back(id);
    }
    // Start the chains (the pixels are taken without a change event: the image still shows what it showed, and nothing is made of
    // it by the render world until it is given back).
    while jobs.len() < MIP_JOBS {
        // A texture of a material that is drawn (a map in view, a ring map's hidden scenes) goes before the ones loaded ahead.
        let first = queued.iter().position(|id| lg_images.shown.contains(id)).unwrap_or(0);
        let Some(id) = queued.remove(first) else { break };
        let clamp = lg_images.clamp.contains(&id);
        let Some(image) = images.get_mut_untracked(id) else { continue };
        // Not what it was when it was queued (taken out and read again, now with its chain): not this entry's to mip.
        if !to_mip(image) {
            continue;
        }
        let (w, h) = (image.texture_descriptor.size.width as usize, image.texture_descriptor.size.height as usize);
        let Some(data) = image.data.take() else { continue };
        let task = bevy::tasks::AsyncComputeTaskPool::get().spawn(async move { build_mips(data, w, h) });
        jobs.push(MipJob { id, clamp, task });
    }
    // Give back the finished ones, within the byte budget of a frame.
    let mut given = 0usize;
    let mut i = 0;
    while i < jobs.len() && given < MIP_APPLY_BYTES {
        let Some((all, levels)) = bevy::tasks::block_on(bevy::tasks::futures_lite::future::poll_once(&mut jobs[i].task)) else {
            i += 1;
            continue;
        };
        let MipJob { id, clamp, .. } = jobs.swap_remove(i);
        let Some(image) = images.get_mut(id) else { continue };
        given += all.len();
        image.data = Some(all);
        image.texture_descriptor.mip_level_count = levels;
        let mut d = chain_sampler(&image.sampler);
        if clamp || lg_images.clamp.contains(&id) {
            d.address_mode_u = ImageAddressMode::ClampToEdge;
            d.address_mode_v = ImageAddressMode::ClampToEdge;
            lg_images.clamped.insert(id);
        }
        image.sampler = ImageSampler::Descriptor(d);
        lg_images.done.insert(id);
        anew.insert(id);
        // Held by a material (or registered by its file) and its clamp settled: the pixels go in this same change, so the render world
        // is given the chain once (it was given it again the frame after, when `ready` made the image GPU-only).
        if lg_images.seen.contains(&id) && (!lg_images.clamp.contains(&id) || lg_images.clamped.contains(&id)) {
            image.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
            note_picture(&mut lg_images, id, image);
            lg_images.gpu.insert(id);
        }
    }
    if let Some(mut work) = work {
        work.0 = queued.len() + jobs.len();
        work.1.clear();
        work.1.extend(queued.iter().copied().chain(jobs.iter().map(|j| j.id)));
    }
    let anew = std::mem::replace(&mut *last, anew);
    if !anew.is_empty() {
        if let Some(materials) = standard.as_mut() {
            rebind(materials, |m| standard_pictures(m).any(|h| anew.contains(&h.id())));
        }
        if let Some(materials) = field.as_mut() {
            rebind(materials, |m| standard_pictures(&m.base).chain(m.extension.pictures()).any(|h| anew.contains(&h.id())));
        }
    }
}

/// A material is bound to the texture its picture had on the card when the material was made, and Bevy makes it again only when the material
/// itself changes: each one `holds` names is marked changed (share-black-rooms: a room's walls and floor, made at the door, keep the first binding).
fn rebind<M: Asset>(materials: &mut Assets<M>, holds: impl Fn(&M) -> bool) {
    let held: Vec<AssetId<M>> = materials.iter().filter(|(_, m)| holds(m)).map(|(id, _)| id).collect();
    for id in held {
        materials.get_mut(id);
    }
}

fn standard_pictures(m: &StandardMaterial) -> impl Iterator<Item = &Handle<Image>> {
    [&m.base_color_texture, &m.emissive_texture, &m.metallic_roughness_texture, &m.normal_map_texture, &m.occlusion_texture].into_iter().flatten()
}

/// Box-filtered mip chain; alpha is rescaled per level to keep the >=0.5 coverage of level 0.
fn build_mips(data: Vec<u8>, w: usize, h: usize) -> (Vec<u8>, u32) {
    let coverage = |px: &[u8], scale: f32| px.chunks_exact(4).filter(|p| p[3] as f32 * scale >= 127.5).count() as f32 / (px.len() / 4).max(1) as f32;
    let cut = data.chunks_exact(4).any(|p| p[3] > 8 && p[3] < 247) || data.chunks_exact(4).any(|p| p[3] < 128);
    let target = if cut { coverage(&data, 1.0) } else { 1.0 };
    // The chain is made in the one buffer, each level read from where the one before sits in it.
    let mut out = data;
    out.reserve(out.len() / 3 + 16);
    let mut start = 0usize;
    let (mut lw, mut lh) = (w, h);
    let mut levels = 1;
    while lw > 1 || lh > 1 {
        let (nw, nh) = ((lw / 2).max(1), (lh / 2).max(1));
        let mut next = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                for ch in 0..4 {
                    let mut s = 0u32;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (x * 2 + dx).min(lw - 1);
                        let sy = (y * 2 + dy).min(lh - 1);
                        s += out[start + (sy * lw + sx) * 4 + ch] as u32;
                    }
                    next[(y * nw + x) * 4 + ch] = (s / 4) as u8;
                }
            }
        }
        if cut && target > 0.0 && target < 1.0 {
            let (mut lo, mut hi) = (1.0f32, 4.0f32);
            for _ in 0..12 {
                let mid = (lo + hi) / 2.;
                if coverage(&next, mid) < target { lo = mid } else { hi = mid }
            }
            for p in next.chunks_exact_mut(4) {
                p[3] = (p[3] as f32 * hi).min(255.) as u8;
            }
        }
        out.extend_from_slice(&next);
        start += lw * lh * 4;
        lw = nw;
        lh = nh;
        levels += 1;
    }
    (out, levels)
}

/// What is drawn where the map has nothing: black round a room and a cave, the sky everywhere else.
pub(super) fn outside(indoor: bool, cave: bool) -> Color {
    outside_at(indoor, cave, super::FIELD_SKY)
}
/// The same with the sky of the hour (daynight_scene::DayLook::sky): the day's sky is FIELD_SKY itself.
pub(super) fn outside_at(indoor: bool, cave: bool, sky: Color) -> Color {
    if indoor || cave { Color::BLACK } else { sky }
}
/// Behind a move's own ground there is black, never the sky: EARTHQUAKE's cracks are black in Let's Go and showed bright blue (BUG-5e1a7c13).
pub(super) fn behind_a_move_ground(move_ground: bool, otherwise: Color) -> Color {
    if move_ground { Color::BLACK } else { otherwise }
}
/// Whether the map's own black stands round the picture: a room or a cave on the field (and through a battle's opening, whose rings and smear are the
/// field's picture: `scene_up` is only true once they have covered it), and in a battle too when the battle stands on the map's world (the far stage
/// draws its own set).
pub(super) fn black_round(indoor: bool, scene_up: bool, world_battle: bool) -> bool {
    indoor && (!scene_up || world_battle)
}
#[cfg(test)]
mod outside_tests {
    #[test]
    fn no_sky_round_a_room_or_a_cave() {
        use super::*;
        assert_eq!((outside(true, false), outside(false, true), outside(false, false)), (Color::BLACK, Color::BLACK, crate::FIELD_SKY));
    }

    /// BUG-5e1a7c13: the sky showed through every crack of EARTHQUAKE's floor.
    #[test]
    fn a_move_s_own_ground_has_black_behind_it() {
        use super::*;
        assert_eq!((behind_a_move_ground(true, crate::FIELD_SKY), behind_a_move_ground(false, crate::FIELD_SKY)), (Color::BLACK, crate::FIELD_SKY));
    }

    /// BUG-b441a76a: at the throw the eye looks past the cave arena's wall, into black.
    #[test]
    fn a_cave_arena_is_closed_by_rock_s_colour_past_its_wall() {
        use super::*;
        let rock = Color::srgb(0.4, 0.3, 0.2);
        assert_eq!(past_the_wall(true, false, Some(rock), Color::BLACK), rock, "past the wall");
        assert_eq!(past_the_wall(false, false, Some(rock), Color::BLACK), Color::BLACK, "the field and the opening keep the cave's black");
        assert_eq!(past_the_wall(true, true, Some(rock), Color::BLACK), Color::BLACK, "a battle on the cave's own ground too");
        assert_eq!(past_the_wall(true, false, None, Color::BLACK), Color::BLACK, "an arena with no wall of rock");
    }

    /// `look-oak-lab-sky-above-walls-in-the-batt` (K01 replay, story-06): a trainer's battle in a room opens with rings over the FIELD's picture; the
    /// field's black round the room stays until the far stage is up, never the sky behind the lab's walls while the rings play.
    #[test]
    fn a_rooms_black_stays_through_the_openings_rings() {
        use super::*;
        use super::super::battle_director::{start_beats_from, opening_lines, Director};
        use super::super::battle_stage::scene_is_up;
        let mut d = Director::default();
        d.directing = true;
        d.player.begin(start_beats_from(&opening_lines(Some("BUG CATCHER RICK"), "Weedle"), "Charmander", &[]));
        // The opening runs to its own end (the player has turns to choose: `in_opening` false), a button pressed whenever it waits for one.
        let mut frames: Vec<(bool, Color)> = Vec::new();
        while d.player.in_opening() {
            d.player.step(1. / 60., d.player.waiting_for_button(), false);
            let up = scene_is_up(true, true, d.directing(), d.player.over_field);
            frames.push((d.player.over_field, outside_at(black_round(true, up, false), false, crate::FIELD_SKY)));
        }
        // Every frame the rings are still over the field shows the room's black; every frame after shows the far stage's sky, never the other way.
        let first_clear = frames.iter().position(|(over, _)| !over).expect("the opening's rings clear the field");
        assert!(first_clear > 0, "the opening has frames over the field");
        for (i, (_, clear)) in frames.iter().enumerate() {
            let want = if i < first_clear { Color::BLACK } else { crate::FIELD_SKY };
            assert_eq!(*clear, want, "frame {i}: the first frame off the field is {first_clear}");
        }
        assert!(frames[first_clear..].iter().all(|(over, _)| !over), "the rings do not come back over the field");
    }

    /// A cave's battle on a made place showed a plain pale-blue day behind its arena (Mt. Moon).
    #[test]
    fn a_made_caves_arena_has_dark_behind_it() {
        use super::*;
        assert!(open_arena_under_a_roof(true, true, true), "a made cave or room, its battle's stage up");
        assert!(!open_arena_under_a_roof(false, true, true), "a made route's arena has its sky");
        assert!(!open_arena_under_a_roof(true, false, true), "an old map's far set closes over by itself");
        assert!(!open_arena_under_a_roof(true, true, false), "the field itself is decided as before");
    }

    /// C8: a battle in any room or cave that is not under the open sky (a roof, a dock, a summit) never shows the sky, whether it stands on the map's world (black round it) or on the far set (a cave's
    /// rock or a room's walls).
    #[test]
    fn no_battle_under_the_ground_shows_sky() {
        use super::*;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut under = 0;
        for map in world.maps.iter().filter(|m| (m.indoor || m.map_type == "MAP_TYPE_UNDERGROUND") && !m.open_sky()) {
            under += 1;
            for world_battle in [true, false] {
                if world_battle {
                    let clear = outside_at(black_round(true, true, true), false, crate::FIELD_SKY);
                    assert_eq!(clear, Color::BLACK, "{}: a battle on the world shows the sky colour", map.id);
                } else {
                    assert_ne!(super::super::battle_stage::far_set(map), super::super::battle_stage::FarSet::Outdoor, "{}: the far stage is the outdoor set (its sky)", map.id);
                }
            }
        }
        assert!(under > 100, "the rooms and caves are read: {under}");
    }
}

/// Let's Go cloud sky dome around the field camera (outdoors, Let's Go scenery on).
#[derive(Component)]
pub(super) struct FieldSky;

/// A mesh drawn with the sky dome's material (the field's dome and the far battle stage's): tinted by the hour (`tint_skies`).
#[derive(Component)]
pub(super) struct SkyPart;

/// What the dome's material was last given, in 64ths, so that it is written again only when the hour has moved it a step (S-12: a
/// changed material asset is prepared again by the renderer; the dome is one material, written a few times a minute at most).
#[derive(Clone, Copy, PartialEq)]
pub(super) struct DomeWritten {
    tint: [i32; 3],
    brightness: i32,
    stars: i32,
}

/// The dome follows the hour (TD-7, TD-8): its material is the unlit cloud picture times its base colour times `light_ref`. The base
/// colour gets the hour's tint and `light_ref` the one brightness number the lights are set by (the models are lit by the same
/// number), so the sky and the models dim together. Both are the material's own values times the hour's, so at noon (a white tint and
/// a brightness of 1) the dome is exactly as it was.
pub(super) fn tint_skies(
    look: Res<super::daynight_scene::DayLook>,
    parts: Query<&MeshMaterial3d<FieldMaterial>, With<SkyPart>>,
    added: Query<(), Added<SkyPart>>,
    mut field: ResMut<Assets<FieldMaterial>>,
    mut written: Local<Option<DomeWritten>>,
    mut originals: Local<HashMap<AssetId<FieldMaterial>, (LinearRgba, f32)>>,
) {
    let q = |x: f32| (x.clamp(0., 1.) * 64.).round() as i32;
    let t = look.0.dome_tint;
    let now = DomeWritten { tint: [q(t[0]), q(t[1]), q(t[2])], brightness: q(look.0.brightness), stars: q(look.0.stars) };
    if *written == Some(now) && added.is_empty() {
        return;
    }
    *written = Some(now);
    let tint = Color::srgb(now.tint[0] as f32 / 64., now.tint[1] as f32 / 64., now.tint[2] as f32 / 64.).to_linear();
    let brightness = now.brightness as f32 / 64.;
    for handle in &parts {
        let Some(material) = field.get_mut(&handle.0) else { continue };
        let (base, light_ref) = *originals.entry(handle.0.id()).or_insert_with(|| (material.base.base_color.to_linear(), material.extension.p.light_ref));
        material.base.base_color = Color::LinearRgba(LinearRgba { red: base.red * tint.red, green: base.green * tint.green, blue: base.blue * tint.blue, alpha: base.alpha });
        material.extension.p.light_ref = light_ref * brightness;
        material.extension.p.white.y = now.stars as f32 / 64.;
    }
}

/// A made place's battle stands on a Let's Go arena with no roof and, under one, no far ring and no sky (battle_stage::stage_scenes):
/// what is past it is that arena's dark, never the field's sky.
pub(super) fn open_arena_under_a_roof(closed_over: bool, made: bool, scene_up: bool) -> bool {
    closed_over && made && scene_up
}
/// A battle on a cave's arena: an eye that looks past the rock wall (the throw's) sees the wall's own colour (`rock`, read from
/// the arena's file: battle_stage::wall_colour), not a black hole. None where the arena has no wall: as it was.
pub(super) fn past_the_wall(up: bool, world_battle: bool, rock: Option<Color>, otherwise: Color) -> Color {
    rock.filter(|_| up && !world_battle).unwrap_or(otherwise)
}
pub(super) fn sky(
    mut c: Commands,
    p: Res<Preferences>,
    s: Res<Simulation>,
    battle: Res<battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
    server: Res<AssetServer>,
    camera: Query<&GlobalTransform, With<SceneCamera>>,
    mut domes: Query<(&mut Transform, &mut Visibility), With<FieldSky>>,
    mut spawned: Local<bool>,
    shots: Res<super::world_shots::WorldShots>,
    scenery: Res<super::models::Scenery>,
    mut clear: ResMut<ClearColor>,
    stage: Option<Res<super::battle_stage::StageState>>,
    (look, move_ground): (Res<super::daynight_scene::DayLook>, Option<Res<super::battle_stage::MoveStage>>),
    zones: Option<Res<super::zone_scene::ZoneScenes>>,
    mut seen: Local<(String, bool)>,
) {
    let move_ground = move_ground.is_some_and(|m| m.0);
    // What is outside the map, decided here only, every frame: no sky in a room (RC-14, every indoor map, built or not) nor in
    // a cave (SF-10): black, and the dome is hidden.
    let cave = p.letsgo_scenery && scenery.caves.contains(s.game.map.as_str());
    // (FireRed's own map type: a cave is under the ground whether or not it is drawn from Let's Go's scenery.)
    let map = s.world.map(&s.game.map);
    // S8: a room drawn as one whole Let's Go scene (the S.S. ANNE's deck) is open air: sky and daylight, not the black of a room.
    let open = p.letsgo_scenery && super::zone_scene::open_sky(&mut seen, zones.as_deref(), &s.world, &s.game.map, s.game.position);
    // (a battle on the spot on a ship's deck: its camera is low and looks past the model, where the sky is, not a room's black)
    let deck = p.letsgo_scenery && super::battle_stage::scene_up(&battle, &director) && super::battle_stage::world_battle()
        && super::zone_scene::on_deck(zones.as_deref(), &s.world, &s.game.map, s.game.position);
    let indoor = map.closed_over() && !open && !deck;
    if !shots.probe() {
        // A battle on the far stage has its own sky; a battle on the world of a room or a cave keeps the black (C8: never a sky under the ground).
        // The black stays while the field is what shows: the opening's rings and smear are the FIELD's picture (`scene_up` is false until they have covered it).
        let up = super::battle_stage::scene_up(&battle, &director);
        let dark = cave || open_arena_under_a_roof(indoor, !map.heights.is_empty(), up);
        let want = outside_at(black_round(indoor, up, super::battle_stage::world_battle()), dark, look.sky());
        let want = past_the_wall(up, super::battle_stage::world_battle(), stage.as_deref().and_then(|s| s.behind_the_wall()), want);
        let want = behind_a_move_ground(move_ground, want);
        if clear.0 != want {
            clear.0 = want;
        }
    }
    if !*spawned {
        *spawned = true;
        let base = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets")));
        let file = base.filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into()).join("letsgo/battle/btl_sky.glb");
        if file.exists() {
            c.spawn((FieldSky, SceneRoot(server.load(GltfAssetLabel::Scene(0).from_asset("letsgo/battle/btl_sky.glb"))),
                Transform::default(), Visibility::Hidden));
        }
        return;
    }
    // (A battle on the world keeps the world's sky; the far stage has its own.)
    let show = p.letsgo_scenery && p.letsgo_shading && !indoor && !cave && !move_ground && (!battle.active || super::battle_stage::world_battle()) && !shots.probe();
    let at = camera.iter().next().map(|t| t.translation());
    for (mut t, mut v) in &mut domes {
        let want = if show { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want { *v = want; }
        if let Some(at) = at {
            t.translation = Vec3::new(at.x, at.y - 3., at.z);
        }
    }
}

#[cfg(test)]
mod follower_dusk_tests {
    use firered_native_prototype::daynight::{look_at, Look};

    /// What the hour's light makes of a white surface, red against blue, as the shader adds it up (`char_light`'s `full`).
    fn red_to_blue(l: &Look) -> f32 {
        let of = |i: usize| l.ambient_colour[i] * l.ambient_brightness + l.light_colour[i] * l.light_illuminance / std::f32::consts::PI;
        of(0) / of(2)
    }

    /// BUG: at 18:30 PIKACHU stood pale grey-green behind a warm RED: a Pokemon's classic colour kept only how bright the lit result
    /// was and threw the light's colour away, so it alone was drawn as under white light.
    #[test]
    fn a_pokemons_edge_light_takes_the_hours_level() {
        assert_eq!(super::edge_level(0.3), 0.3);
        assert_eq!(super::edge_level(1.4), 1.);
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let end = shader.find("out.color = vec4<f32>((lit + edge) * lg.tune.z, out.color.a);").expect("where the edge is added");
        let from = shader[..end].rfind("Every rim but a person's").expect("the edge's level");
        let block = &shader[from..end];
        assert!(block.contains("edge *= min(char_light(pbr_input).full / lg.light_ref, vec3<f32>(1.0));"), "{block}");
        assert!(!block.contains("lg.kind != KIND_CHAR"), "a Pokemon is KIND_CHAR: its edge is left out of the hour's level\n{block}");
        assert!(shader.contains("col = (albedo + rim) * level;") || shader.contains("(albedo + rim) * level"), "people's own edge is as it was");
    }

    #[test]
    fn a_follower_takes_the_hours_colour_as_the_player_and_a_townsman_do() {
        // A person is drawn by the light's own colour (`char_shading`): warm at dusk, cool at night. The numbers the follower must take too.
        let (noon, dusk, night) = (red_to_blue(&look_at(12.)), red_to_blue(&look_at(18.5)), red_to_blue(&look_at(22.)));
        assert!((0.95..1.2).contains(&noon) && dusk > 1.25 && night < 0.9, "noon {noon}, dusk {dusk}, night {night}");
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let from = shader.find("fn classic_colour(").expect("the classic colour");
        let body = &shader[from..from + shader[from..].find("\n}\n").expect("its end")];
        assert!(body.contains("let light = char_light(pbr_input).full;") && body.contains("* (light / max(dot(light, LUMA), 1e-4))"), "{body}");
    }
}

#[cfg(test)]
mod tests {
    /// BUG-5e1a7bdf: Seafoam's floor under grass and the cliff top it lies on wear the same two pictures; the top placed its blend picture by
    /// the world, the floor by its first coordinates, and a straight step in tone ran along the floor's edge.
    /// TOXIC washes its foe magenta: the wash is laid as the material's own light (`move_screen::washed`), and the hue rebuild that keeps a
    /// Pokemon's colour takes every hue from the pictures, so a pale foe stayed pale (BUG-ad706e76). The rebuild runs on the light without
    /// the wash, and the wash is added after it. A twin of the sum, in linear light under white light.
    #[test]
    fn a_washed_pokemon_keeps_the_washs_colour() {
        const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];
        let luma = |c: [f32; 3]| c.iter().zip(LUMA).map(|(a, b)| a * b).sum::<f32>();
        let rebuilt = |c: [f32; 3], tint: [f32; 3]| tint.map(|v| v * luma(c) / luma(tint));
        let (tint, wash) = ([0.9, 0.85, 0.8], [0.36_f32, 0.008, 0.17]);
        // The wash is light of its own, added whole whichever way a side faces; the Pokemon's own share of the light (0.2) falls with it, so
        // a shaded side takes the wash's hue no less than a lit one. 1: a side fully lit; 0.3: a side turned from the sun.
        for side in [1.0_f32, 0.3] {
            let own = tint.map(|v| v * 0.2 * side);
            let lit: [f32; 3] = std::array::from_fn(|i| own[i] + wash[i]);
            let washed: [f32; 3] = std::array::from_fn(|i| rebuilt(std::array::from_fn(|k| lit[k] - wash[k]), tint)[i] + wash[i]);
            assert!(washed[0] / washed[1] > 2. && washed[2] / washed[1] > 1.5, "side {side}: {washed:?}");
        }
        // As it stood: the foe's own hue.
        let lit: [f32; 3] = std::array::from_fn(|i| tint[i] * 0.2 + wash[i]);
        assert!(rebuilt(lit, tint)[0] / rebuilt(lit, tint)[1] < 1.1);
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains("let laid = pbr_input.material.emissive.rgb * mix(1.0, view_bindings::view.exposure, pbr_input.material.emissive.a);\n            lit = classic_colour(lit - laid, in, pbr_input) + laid;"));
    }

    #[test]
    fn a_level_cliff_top_that_lays_the_lawn_is_shaded_as_the_ground_beside_it() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains("return kind == KIND_CLIFF && mixed > 0.5 && mixed < 1.5 && normalize(normal).y > 0.99;"));
        assert!(shader.contains("if (lg.kind == 1u || lawn_top(lg.kind, lg.white.w, in.world_normal)) {\n            at = ground_blend_at(in.uv);"));
    }

    /// BUG-5e1a7bdf: seen again on Seafoam B3F. The floor under the grass and the cliff top round it wear the same pictures; the top was
    /// given two lights a ground never gets, its cliff's ramp colour and its rim, and read paler and bluer up to the floor's straight edge.
    #[test]
    fn a_cliff_s_level_lawn_top_is_lit_as_the_ground_beside_it() {
        use super::{flat_lit, rim_strength};
        // Seafoam B3F's own figures, from the made file.
        let (col, shadow, light) = ([0.245, 0.378, 0.537], [0.2345, 0.3613, 0.3916], [0.0165, 0.0930, 0.1643]);
        assert_eq!(flat_lit(col, shadow, light, 1., 1., true), flat_lit(col, shadow, [0.; 3], 0., 1., false), "the top is lit as the ground");
        assert_eq!((rim_strength(1., 0.6, true, true), rim_strength(0., 0.6, true, false)), (0., 0.), "and takes no rim");
        // What stays: a cliff's upright face keeps both, and a top that is not flat shaded keeps its rim.
        assert!(flat_lit(col, shadow, light, 1., 1., false)[2] > 1.16 * col[2]);
        assert_eq!((rim_strength(1., 0.6, true, false), rim_strength(1., 0.6, false, true)), (0.6, 0.6));
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains("if (lg.kind == KIND_CLIFF && (lg.flags & F_T2) != 0u && !lawn_top(lg.kind, lg.white.w, pbr_input.world_normal)) {"));
        assert!(shader.contains("* keep * select(1.0, 0.0, lg.base.w > 1.5 && lawn_top(lg.kind, lg.white.w, in.world_normal));"));
    }

    #[test]
    fn a_healing_balls_colour_is_its_rimmed_picture_mixed_by_its_glow_over_one() {
        let got = super::ball_glow([0.2; 3], 1.0, [0.5, 0.4, 0.4], [0.2, 1.0, 2.0], 0.4, 1.1, [0.6, 0.5, 0.5], 1.0);
        assert!(got.iter().zip([1.37, 1.16, 1.16]).all(|(a, b)| (a - b).abs() < 1e-4), "{got:?}");
    }

    #[test]
    fn the_screens_streak_is_laid_by_the_second_set_and_moves_with_the_eye() {
        let got = super::streak_uv([0.4, 0.3], [0.0, 0.0, 1.0], [0.2, 0.0, 0.98], 1.0, 1.0);
        assert!((got[0] - 1.2).abs() < 1e-4 && (got[1] - 0.72).abs() < 1e-4, "{got:?}");
    }

    #[test]
    fn the_streaks_way_up_is_the_materials_own_word() {
        let lg = |text: &str| serde_json::from_str::<serde_json::Value>(text).expect("made-up words");
        assert_eq!(super::own_law(&lg(r#"{"pane":[0.7,1.2],"streak_from_top":1}"#)), bevy::prelude::Vec4::new(1.0, 0.7, 1.2, 2.0));
    }

    #[test]
    fn only_a_material_that_says_a_ball_or_a_pane_is_drawn_by_their_laws() {
        let lg = |text: &str| serde_json::from_str::<serde_json::Value>(text).expect("made-up words");
        assert_eq!(super::own_law(&lg(r#"{"ball":[1.3,1.0,0.4,0.0]}"#)), bevy::prelude::Vec4::new(1.3, 0.0, 0.0, 1.0));
        assert_eq!(super::own_law(&lg(r#"{"pane":[0.7,1.2]}"#)), bevy::prelude::Vec4::new(0.0, 0.7, 1.2, 2.0));
        assert_eq!(super::own_law(&lg("{}")), bevy::prelude::Vec4::ZERO);
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        assert!(shader.contains("fn machine_own(") && shader.contains("lg.own_law.w < 0.5"), "drawn by their own law and by nothing on top");
    }

    use super::{CharShading, fire_mix, is_eye_material, keeps_painted_darks, tree_bits, uses_ramp, KIND_CHAR, KIND_TREE};

    #[test]
    fn the_cloud_picture_lies_along_the_light_s_way() {
        // The light travels down and north: right is (-0.8, 0, 0), up is (0, 0.64, -0.48).
        let [u, v] = super::cloud_uv([20., 1., 10.], [0., -0.6, -0.8]);
        assert!((u - 0.2).abs() < 1e-5 && (v - 1.17536).abs() < 1e-5, "{u} {v}");
        // Nothing but the place and the light moves it: the same place reads the same texel.
        assert_eq!(super::cloud_uv([20., 1., 10.], [0., -0.6, -0.8]), [u, v]);
    }

    #[test]
    fn a_cloud_takes_the_sun_as_a_cast_shadow_does() {
        // Four tenths of the light is the sky's.
        for (cloud, open, kept) in [(1., 1., 1.), (0., 1., 0.4), (0.5, 1., 0.7), (0.5, 0., 1.), (0.5, 0.3, 1.), (0., 0.5, 0.4 / 0.7)] {
            let got = super::cloud_shade(cloud, open, 0.4);
            assert!((got - kept).abs() < 1e-5, "cloud {cloud} open {open}: {got}");
        }
    }

    #[test]
    fn the_shader_reads_the_cloud_picture_it_is_given() {
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        assert!(shader.contains("@binding(113) var cloud_tex") && shader.contains("textureSampleBias(cloud_tex, cloud_smp,"));
        assert!(shader.contains("out.color.rgb * cloud_factor(in, pbr_input)"));
    }

    #[test]
    fn a_water_material_s_own_numbers_reach_the_shader() {
        let lg = serde_json::json!({"water_own": 1, "net_color": [0.871, 0.776], "fleck": [0.4, 1.0, 1.0], "light_color": [1.0, 0.9, 0.8],
                                    "scroll": [-3.0, -3.0, -2.0, -2.0, 2.0, 2.0]});
        let (scroll_b, fleck, light) = super::water_params(&lg);
        assert_eq!((scroll_b.to_array(), fleck, light), ([0.025, 0.025, 0.871, 0.776], [0.4, 1., 1.], [1., 0.9, 0.8]));
        // A made file from before the keys: it runs the same loop, its crests stay faint.
        let (scroll_b, fleck, light) = super::water_params(&serde_json::json!({"water_own": 1, "scroll": [-3.0, -1.0, -2.0, -2.0, 0.0, 0.0]}));
        assert_eq!((scroll_b.to_array(), fleck, light), ([0.025, 0.025, 0., 0.], [0.6, 1., 0.25], [1.; 3]));
    }

    #[test]
    fn a_material_that_is_not_a_made_world_s_water_keeps_its_rim_and_second_scroll() {
        use bevy::prelude::Vec4;
        let given = [Vec4::new(0.9, 0.8, 0.2, 1.), Vec4::new(0.7, 0., 0., 2.), Vec4::new(1., 2., 3., 4.)];
        let lg = serde_json::json!({"water_own": 1, "net_color": [0.871, 0.776], "fleck": [0.4, 1.0, 1.0], "scroll": [0, 0, 0, 0, 2.0, 2.0]});
        // ground, cliff, a tree, the white band, a flame: and water of the older look
        for kind in [0, 1, 2, 3, 6, 9] {
            assert_eq!(super::water_fields(kind, &lg, given), given, "kind {kind}");
        }
        assert_eq!(super::water_fields(5, &serde_json::json!({"scroll": [1, 1, 1, 1]}), given), given);
        let [light, rim, scroll_b] = super::water_fields(5, &lg, given);
        assert_eq!((light.to_array(), rim.to_array(), scroll_b.to_array()), ([1.; 4], [0.4, 1., 1., 2.], [0.025, 0.025, 0.871, 0.776]));
    }

    #[test]
    fn water_is_its_two_blues_and_white_only_where_two_crests_meet() {
        let of = |crests: [f32; 2]| super::water_colour([0., 0.19, 0.899], [0., 0.292, 1.], [0., 0.], [0.871, 0.776], crests,
                                                         [1.; 3], [0.5; 3], 0., [1.; 4], 0., 0.);
        let flat = of([0., 0.]);
        assert!(flat[0] < 0.05 && flat[2] >= 0.85, "{flat:?}");
        assert!(of([1., 1.])[..3].iter().all(|c| *c >= 0.95), "{:?}", of([1., 1.]));
        assert!((of([0.6, 0.5])[0] - 0.3).abs() < 1e-5, "the product itself is the light added: {:?}", of([0.6, 0.5]));
    }

    #[test]
    fn the_two_blues_and_the_glint_follow_the_waves() {
        use super::{water_colour, water_deep, water_glint, water_wave};
        let at = |green: f32| water_wave([0.5, green, 1.], [0.5, green, 1.]);
        let flat = at(0.5);
        assert!(flat.iter().zip([0.3015, 0.9045, -0.3015]).all(|(g, w)| (g - w).abs() < 1e-3), "{flat:?}");
        assert_eq!((water_deep(flat), water_glint(flat)), (0., 0.), "a flat texel is neither");
        assert!((water_deep(at(0.515)) - 0.17).abs() < 0.02, "{}", water_deep(at(0.515)));
        assert_eq!(water_deep(at(0.56)), 1.);
        assert!((water_glint(at(0.45)) - 0.50).abs() < 0.03, "{}", water_glint(at(0.45)));
        assert_eq!(water_glint(at(0.42)), 1.);
        let sea = |hollow: f32| water_colour([0., 0.190, 0.899], [0., 0.292, 1.], [0.; 2], [0.871, 0.776], [0.; 2], [1.; 3], [0.5; 3], 0., [1.; 4], hollow, 0.);
        assert_eq!(sea(0.), [0., 0.292, 1., 1.]);
        assert!(sea(1.)[..3].iter().zip([0., 0.190, 0.899]).all(|(g, w)| (g - w).abs() < 1e-6), "{:?}", sea(1.));
        let teal = [2. / 255., 117. / 255., 145. / 255., 1.];
        assert_eq!(water_colour([0.; 3], [0.; 3], [0.; 2], [0.; 2], [0.; 2], [1.; 3], [0.; 3], 0., teal, 0., 1.)[..3], [1., 1., 1.], "the glint is not tinted");
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let body = shader.split("fn own_water_colour(").nth(1).expect("own_water_colour").split("\n}\n").next().unwrap();
        for read in ["textureSampleBias(t4_tex, t4_smp, (uv + s1 * t) * 2.0", "textureSampleBias(t4_tex, t4_smp, uv * 0.5 + s2 * t", "vec3<f32>(3.0, 1.0, 5.5)", "vec3<f32>(5.0, 1.0, 9.5)"] {
            assert!(body.contains(read), "{read}: {body}");
        }
    }

    // The next three are read from the text of Let's Go's own water program (FieldWaterShader01's fragment program).
    #[test]
    fn the_sky_s_share_is_the_program_s_fresnel_of_min_max_and_strength() {
        let share = |ndv: f32| super::water_sky_share(ndv, [0.4, 1., 1.]);
        assert_eq!(share(0.9), 0., "looked down on, no sky at all");
        assert!((share(0.3) - 0.5).abs() < 1e-5, "{}", share(0.3));
        assert!((share(0.) - 1.).abs() < 1e-5);
        assert!((super::water_sky_share(0., [0.4, 1., 0.5]) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn the_sky_s_share_is_taken_at_let_s_go_s_camera() {
        let share = |ndv: f32, low: f32| super::water_sky_share(super::water_eye(ndv, super::WATER_EYE_LIFT), [low, 1., 1.]);
        assert_eq!(share(0.530, 0.4), 0., "the sea at the middle of the screen");
        assert!((share(0.259, 0.4) - 0.142).abs() < 0.005, "the sea at the top row: {}", share(0.259, 0.4));
        assert_eq!(share(0.221, 0.6), 0., "the gym's pool shows none of its mirrored floor");
        assert!((super::water_eye(1., super::WATER_EYE_LIFT) - 1.).abs() < 1e-6);
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let body = shader.split("fn own_water_colour(").nth(1).expect("own_water_colour").split("\n}\n").next().unwrap();
        assert!(body.contains("+ WATER_EYE_LIFT, 1.5707964));") && shader.contains("const WATER_EYE_LIFT: f32 = 0.279;"), "{body}");
    }

    #[test]
    fn the_water_s_pictures_are_read_at_the_program_s_repeats() {
        let still = super::water_reads([0.5, 0.25], [0., 0.], [0., 0.], 7.);
        assert_eq!(still, [[1., 0.5], [0.5, 0.25], [1.5, 0.75], [1., 0.5]]);
        // A slide is part of the place that is then repeated.
        let moving = super::water_reads([0., 0.], [1., 0.], [0., 1.], 1.);
        assert_eq!(moving, [[2., 0.], [0., 1.], [3., 0.], [0., 2.]]);
    }

    #[test]
    fn the_sky_is_read_a_tenth_as_often_and_slides_with_the_eye() {
        let [u, v] = super::water_sky_uv([2., 3.], 0.4);
        assert!((u - 0.).abs() < 1e-5 && (v - 0.3).abs() < 1e-5, "{u} {v}");
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let body = shader.split("fn own_water_colour(").nth(1).expect("own_water_colour").split("\n}\n").next().unwrap();
        for read in ["(uv + s1 * t) * 2.0", "(uv + s1 * t) * 3.0", "(uv + s3 * t) * 2.0", "uv * SKY_SCALE - vec2<f32>(0.5 * pbr_input.V.x, 0.0)"] {
            assert!(body.contains(read), "{read}: {body}");
        }
        assert!(shader.contains("const SKY_SCALE: f32 = 0.1;"));
    }

    #[test]
    fn every_sheet_runs_let_s_go_s_loop_whatever_moment_its_file_holds() {
        let family = [-0.0375, -0.0375, -0.025, -0.025, 0.025, 0.025];
        for scroll in [[0.; 6], [-0.545, -0.545, -0.3633, -0.3633, 0.3633, 0.3633], [-3., -3., -2., -2., 2., 2.]] {
            let lg = serde_json::json!({"water_own": 1, "scroll": scroll});
            assert_eq!(super::water_rate(&lg), family, "{scroll:?}");
            assert_eq!(super::water_scroll(5, &lg, bevy::prelude::Vec4::ONE).to_array(), [-0.0375, -0.0375, -0.025, -0.025]);
        }
        let told = [0., -0.25, 0., -0.125, 0., -0.225];
        assert_eq!(super::water_rate(&serde_json::json!({"water_own": 1, "rate": told})), told);
        assert_eq!(super::water_scroll(6, &serde_json::json!({"water_own": 1}), bevy::prelude::Vec4::ONE), bevy::prelude::Vec4::ONE, "the band keeps its file's");
        let [u, v] = super::water_uv([0.1, 0.2], [-0.0375, -0.0375], 80.);
        assert!((u + 2.9).abs() < 1e-5 && (v + 2.8).abs() < 1e-5, "three whole pictures in 80 seconds: {u} {v}");
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        assert!(!shader.contains("WATER_RATE"), "the pace is in the material's numbers");
    }

    #[test]
    fn a_clip_does_not_move_a_made_world_s_water() {
        use super::{FieldMaterial, LgExt, LgParams, F_OWN_WATER, KIND_WATER};
        let of = |kind: u32, flags: u32| FieldMaterial { base: Default::default(), extension: LgExt { p: LgParams { kind, flags, ..Default::default() }, ..Default::default() } };
        assert!(super::own_sheet(&of(KIND_WATER, F_OWN_WATER)));
        assert!(!super::own_sheet(&of(KIND_WATER, 0)) && !super::own_sheet(&of(6, F_OWN_WATER)));
        let play = include_str!("scene_anim.rs");
        assert!(play.contains("letsgo_material::own_sheet("), "the scene's clip leaves the sheet alone");
    }

    #[test]
    fn the_vertex_colour_tints_the_whole_water() {
        let teal = [2. / 255., 117. / 255., 145. / 255., 0.5];
        let [r, g, b, a] = super::water_colour([1.; 3], [1.; 3], [0.; 2], [0.; 2], [1., 1.], [1.; 3], [1.; 3], 0.3, teal, 0., 0.);
        assert_eq!([r, g, b, a], teal);
    }

    /// BUG-5e1a7bd0 (BUG-da3d236c before it): Let's Go's own program (wave_com.bnsh_fsh) reads each layer from the bottom of the picture and
    /// takes the file's offsets off: the V of a translate pair is where the layer lies on the strip, U also where its clip stood (0.25 pictures
    /// a second). The band never slides across its strip.
    #[test]
    fn the_band_is_read_from_the_bottom_less_its_offsets() {
        let offsets = [3.883, -0.04, 3.633, -0.10];
        for t in [0., 4., 25.] {
            let (one, two) = super::band_uv([0.10, 0.154], offsets, t);
            assert!((one[1] - 0.806).abs() < 1e-5 && (two[1] - 0.746).abs() < 1e-5, "{t}: {one:?} {two:?}");
            assert!((one[0] - (-3.783 - 0.25 * t)).abs() < 1e-4 && (two[0] - (-3.533 - 0.25 * t)).abs() < 1e-4, "{t}: {one:?} {two:?}");
        }
        let (one, two) = super::band_uv([0.10, 0.846], offsets, 0.);
        assert!((one[1] - 0.114).abs() < 1e-5 && (two[1] - 0.054).abs() < 1e-5, "up the rock: {one:?} {two:?}");
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        for read in ["in.uv.x - lg.scroll_b.x - t, 1.0 - in.uv.y + lg.scroll_b.y", "in.uv.x - lg.scroll_b.z - t, 1.0 - in.uv.y + lg.scroll_b.w",
                     "BAND_RATE: f32 = 0.25;"] {
            assert!(shader.contains(read), "the foam reads {read}");
        }
    }

    /// BUG-5e1a7bd0: the program sums both layers' colours and both covers with no cap, times the vertex's, and writes alpha 0.
    #[test]
    fn the_bands_two_layers_add_colour_and_cover_with_no_cap() {
        let c = [0.8; 3];
        let near = |got: [f32; 3], want: [f32; 3]| assert!((0..3).all(|i| (got[i] - want[i]).abs() < 1e-5), "{got:?} {want:?}");
        near(super::band_light(c, 0.9, c, 0.9, [1., 1., 1., 0.3]), [0.864; 3]);
        near(super::band_light(c, 0.9, c, 0., [1., 1., 1., 0.3]), [0.432; 3]);
        near(super::band_light(c, 0.9, c, 0.9, [0.5, 1., 1., 0.3]), [0.432, 0.864, 0.864]);
        near(super::band_light([1.; 3], 1., [1.; 3], 1., [1., 1., 1., 0.6]), [2.4; 3]);
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        assert!(!shader.contains("saturate(a1 + a2)"), "the shader caps the covers");
        assert!(shader.contains("(one.rgb + two.rgb) * vc.rgb * ((one.a + two.a) * vc.a)"), "the shader sums as band_light does");
    }

    /// BUG-5e1a7bd0: written with alpha 0 and blended one, one less the alpha: the water behind is kept whole and the white added.
    #[test]
    fn the_white_band_is_added_light() {
        use super::{band_blend, KIND_WATER, KIND_WAVE};
        use bevy::prelude::AlphaMode;
        for mode in [AlphaMode::Blend, AlphaMode::Mask(0.5)] {
            assert_eq!(band_blend(KIND_WAVE, mode), AlphaMode::Premultiplied);
            for kind in [0, KIND_WATER] {
                assert_eq!(band_blend(kind, mode), mode, "kind {kind}");
            }
        }
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("
", "
");
        let wave = shader.find("} else if (lg.kind == KIND_WAVE) {").expect("the band's own colour");
        let branch = &shader[wave..wave + 600];
        assert!(branch.contains("* lg.tune.z, 0.0);"), "alpha 0 is written: {branch}");
    }

    /// BUG-5e1a7bd0: the foam's material says blend5, which set ordinary blending over its added light: at alpha 0 nothing was drawn.
    #[test]
    fn a_wave_with_blend_five_is_still_added_light() {
        use super::{built_blend, KIND_FIRE, KIND_WATER, KIND_WAVE};
        use bevy::prelude::AlphaMode;
        let lg = serde_json::json!({"kind": 6, "blend5": true, "alphaMode": "BLEND"});
        assert_eq!(built_blend(&lg, KIND_WAVE, true, AlphaMode::Blend).0, AlphaMode::Premultiplied);
        for kind in [KIND_WATER, KIND_FIRE] {
            assert_eq!(built_blend(&lg, kind, true, AlphaMode::Blend).0, AlphaMode::Blend, "kind {kind}");
        }
    }

    /// BUG-5e1a7c7a: the Mansion's battle arena was washed out nearly white: its fog sheets were summed and added as the surf's white
    /// band is. A fog sheet is mixed over, its colour never above its picture's; the band itself stays added.
    #[test]
    fn an_arena_s_fog_sheet_is_mixed_over_and_not_added() {
        use super::{band_light, fog_light, fog_sheet, KIND_WAVE, KIND_WATER};
        assert!(fog_sheet(KIND_WAVE, "fog01_btl_house|fog01_btl_house") && fog_sheet(KIND_WAVE, "fog01_btl_grave|fog01_btl_cave"));
        assert!(!fog_sheet(KIND_WAVE, "wave01_btl_sea|wave01_btl_sea") && !fog_sheet(KIND_WATER, "fog01"));
        // the house's own figures: its picture and its outer ring's vertices
        let (c, a, vertex) = ([0.85, 0.80, 0.68], 0.29, [1., 0.95, 0.95, 0.24]);
        let [r, g, b, cover] = fog_light(c, a, c, a, vertex);
        assert!(r <= c[0] && g <= c[1] && b <= c[2], "no brighter than its picture: {r} {g} {b}");
        assert!(cover > 0.03 && cover < 0.12, "a faint haze: {cover}");
        assert!(band_light(c, a, c, a, vertex)[0] > 3. * r * cover, "as a band it added three times as much and more");
        let code = include_str!("letsgo_material.rs").replace("\r\n", "\n");
        assert!(code.contains("flags |= F_FOG_SHEET;"), "where the material is built");
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains("(one.rgb + two.rgb) * 0.5 * vc.rgb, (one.a + two.a) * 0.5 * vc.a"), "the shader mixes as fog_light does");
    }

    /// BUG-5e1a7bd0: a made rock ring's material: added, its four offsets carried, its pictures not turned by the family's flip (the flip
    /// is the band's own read), and not cut where its alpha is low.
    #[test]
    fn a_made_rings_material_is_built_added_with_its_four_offsets() {
        use super::{band_blend, picture_turn, water_fields, whole_water, KIND_WAVE};
        use bevy::prelude::{AlphaMode, Vec4};
        let lg = serde_json::json!({"kind": 6, "blend5": true, "alphaMode": "BLEND", "scroll": [0, 0, 0, 0, 3.883, -0.04, 3.633, -0.041]});
        let given = [Vec4::ZERO, Vec4::ZERO, Vec4::new(3.883, -0.04, 3.633, -0.041)];
        assert_eq!(water_fields(KIND_WAVE, &lg, given)[2], given[2]);
        assert_eq!(band_blend(KIND_WAVE, whole_water(KIND_WAVE, AlphaMode::Blend)), AlphaMode::Premultiplied);
        assert!(!picture_turn("FieldWaterShader02", KIND_WAVE, "wave_com", "letsgo/a_piece.glb", &Default::default()));
        let code = include_str!("letsgo_material.rs");
        // (whole lines of the code, which this test's own quoting of them is not)
        let lines: Vec<&str> = code.lines().map(str::trim).collect();
        assert!(lines.contains(&"let (mode, colour_added_whole, unknown) = built_blend(lg, kind, blend5, std.alpha_mode);"), "where the material is built");
        assert!(lines.iter().any(|l| l.starts_with("let discard = if kind == KIND_WATER || kind == KIND_WAVE { 0. }")), "no cut in a band: the program has none");
    }

    /// BUG-5e1a7bd0: the foam round a sea rock stood dull violet: lit as a solid thing. Let's Go's water program has no light term, so its
    /// white is its own, at the water's level.
    #[test]
    fn the_white_band_is_not_lit_as_a_solid_thing() {
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        let wave = shader.find("} else if (lg.kind == KIND_WAVE) {").expect("the band's own colour");
        assert!(wave < shader.rfind("out.color = apply_pbr_lighting(pbr_input);").unwrap(), "ahead of the lit path");
        let branch = &shader[wave..wave + 600];
        assert!(branch.contains("char_light(pbr_input).full / lg.light_ref") && !branch.contains("apply_pbr_lighting"), "{branch}");
    }

    /// Every blend the Brilliant Diamond importer can write (its BLENDS tuple, read from tools/letsgo/bdsp_eyes.py) builds its own alpha mode, and a
    /// name it does not write is an error, never a silent plain blend.
    #[test]
    fn every_blend_the_bd_importer_writes_is_built_and_no_other() {
        use bevy::prelude::AlphaMode;
        let py = std::fs::read_to_string(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("tools/letsgo/bdsp_eyes.py")).unwrap();
        let line = py.lines().find(|l| l.starts_with("BLENDS = (")).expect("bdsp_eyes.py has a BLENDS line");
        let names: Vec<&str> = line.split('\'').skip(1).step_by(2).collect();
        assert_eq!(names, ["add", "add_one"]);
        let built: Vec<_> = names.iter().map(|n| super::lg_blend(&serde_json::json!({ "blend": n })).unwrap().unwrap()).collect();
        assert_eq!(built, [(AlphaMode::Add, false), (AlphaMode::Premultiplied, true)]);
        assert!(super::lg_blend(&serde_json::json!({ "blend": "premultiplied" })).is_err(), "no battle material is premultiplied");
        assert_eq!(super::lg_blend(&serde_json::json!({ "kind": 8 })), Ok(None));
        assert!(super::lg_blend(&serde_json::json!({ "blend": "multiply" })).unwrap_err().contains("\"multiply\""));
        assert!(super::lg_blend(&serde_json::json!({ "blend": 2 })).is_err());
    }

    /// S-12: the fade runs every frame the camera or RED moves; it must never write a field material (a changed material
    /// asset is prepared again by the renderer, 10 ms a frame on Route 4: measured 15.33 ms against 5.12 ms). Its one write
    /// is the shared buffer. The system's own data access says so: it can write no `Assets<FieldMaterial>`, so no material
    /// is marked changed.
    #[test]
    fn the_fade_touches_no_field_material() {
        use bevy::ecs::system::{IntoSystem, System};
        use bevy::ecs::world::World as EcsWorld;
        let mut world = EcsWorld::new();
        world.init_resource::<bevy::asset::Assets<super::FieldMaterial>>();
        world.init_resource::<super::FadeLine>();
        let materials = world.resource_id::<bevy::asset::Assets<super::FieldMaterial>>().expect("the assets resource");
        let buffers = {
            world.init_resource::<bevy::asset::Assets<bevy::render::storage::ShaderStorageBuffer>>();
            world.resource_id::<bevy::asset::Assets<bevy::render::storage::ShaderStorageBuffer>>().expect("the buffers")
        };
        let mut fade = IntoSystem::into_system(super::fade);
        let access = fade.initialize(&mut world);
        let all = access.combined_access();
        assert!(!all.has_resource_write(materials) && !all.has_resource_read(materials), "the fade must not reach the field materials");
        assert!(!all.has_resource_write(buffers), "the buffer asset is never written again (that makes a new GPU buffer the bind groups do not see)");
        let line = world.resource_id::<super::FadeLine>().expect("the line");
        assert!(all.has_resource_write(line), "its one write is the line the render world copies into the buffer");
    }

    #[test]
    fn painted_darks_are_kept_on_pokemon_only() {
        assert!(keeps_painted_darks(KIND_CHAR, "PokeDefaultShader"));
        assert!(!keeps_painted_darks(KIND_CHAR, "CharaDefaultShader"));
        assert!(!keeps_painted_darks(KIND_TREE, "PokeDefaultShader"));
    }

    #[test]
    fn eye_materials_are_told_by_their_name() {
        for n in ["Eye", "EyeL", "EyeR", "EyeA", "LEye", "REye", "eye"] {
            assert!(is_eye_material(Some(n)), "{n}");
        }
        for n in ["Body", "FireCore", "mouth", "hair"] {
            assert!(!is_eye_material(Some(n)), "{n}");
        }
        assert!(!is_eye_material(None));
    }

    #[test]
    fn classic_colour_is_the_default_and_classic_and_letsgo_are_switches() {
        let of = |a: &[&str]| CharShading::from_args(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(of(&["game.exe"]), CharShading::default());
        assert_eq!(of(&["game.exe"]).name(), "classic-colour");
        assert_eq!(of(&["game.exe", "--char-shading", "classic-colour"]).name(), "classic-colour");
        assert_eq!(of(&["game.exe", "--char-shading", "classic"]), CharShading { letsgo: false, classic_colour: false, effects: true });
        assert_eq!(of(&["game.exe", "--char-shading", "letsgo"]), CharShading { letsgo: true, classic_colour: false, effects: true });
        assert!(of(&["game.exe"]).effects, "the gas is drawn by default");
        assert_eq!(of(&["game.exe", "--no-model-effects", "--char-shading", "classic"]), CharShading { letsgo: false, classic_colour: false, effects: false });
        // A misspelt or missing value keeps the default.
        assert_eq!(of(&["game.exe", "--char-shading", "clasic"]).name(), "classic-colour");
        assert_eq!(of(&["game.exe", "--char-shading"]).name(), "classic-colour");
    }

    /// A Let's Go broadleaf tree (FieldTreeShader04 or 05) is drawn from its ramp whatever its file's `tex1` says (the old test of this
    /// name read the file's word: 820 materials said 'picture' about a ramp they carry, `picture_kind`'s eighth-of-the-width rule misses
    /// the 64 x 256 strip, and were drawn one flat colour). The shader's name decides now; a conifer keeps its second picture as a colour picture.
    #[test]
    fn a_broadleaf_tree_is_drawn_from_its_ramp_whatever_its_file_says() {
        assert!(uses_ramp("FieldTreeShader04") && uses_ramp("FieldTreeShader05"));
        for no in ["FieldTreeShader02", "FieldTreeShader01", "FieldObjectShader", ""] {
            assert!(!uses_ramp(no), "{no:?} is no broadleaf tree");
        }
        assert_eq!(tree_bits(KIND_TREE, "FieldTreeShader05", 0b111), 0b111, "the ramp bit stays");
        assert_eq!(tree_bits(KIND_TREE, "FieldTreeShader04", 0b010), 0b010);
        assert_eq!(tree_bits(KIND_TREE, "FieldTreeShader02", 0b111), 0b101, "a conifer loses the ramp bit");
        assert_eq!(tree_bits(2, "FieldTreeShader02", 0b111), 0b111, "another kind comes back as given");
    }

    /// BUG-3e9810ab: a flame's colour is the OUTER colour (BaseColor0, written as `base_color`: red) at no heat and the CORE colour (LayerColor0,
    /// `deep_color`: yellow) at full heat, in between by the mean of its two pictures; its see-through is its shape picture (nothing where the
    /// shape is 0). Charmander's real colours (the 1.1.0 model's FireCore): 50 of the 52 flame materials carry the red in `base_color`.
    #[test]
    fn a_flame_mixes_its_two_colours_by_heat_and_is_see_through_by_its_shape() {
        let outer = [1.0, 0.0542, 0.0103];
        let core = [0.871, 0.617, 0.0];
        assert_eq!(fire_mix(1., 1., 1., outer, core), [0.871, 0.617, 0.0, 1.0], "full heat: the yellow core, whole");
        assert_eq!(fire_mix(0., 0., 1., outer, core), [1.0, 0.0542, 0.0103, 1.0], "no heat: the red outer colour");
        let mid = fire_mix(1., 0., 1., outer, core);
        assert!((mid[0] - 0.9355).abs() < 1e-4 && (mid[1] - 0.3356).abs() < 1e-4 && (mid[2] - 0.00515).abs() < 1e-4, "half heat is half way: {mid:?}");
        assert_eq!(fire_mix(1., 1., 0., outer, core)[3], 0., "no shape, no flame");
        assert_eq!(fire_mix(2., 2., 2., outer, core), [0.871, 0.617, 0.0, 1.0], "pictures read beyond 1 are held at 1");
    }

    /// The shader's `fire()` is that rule, and a KIND_FIRE material is drawn by it (the gas has its own branch the same way). X
    #[test]
    fn the_shader_draws_a_flame_by_the_same_rule() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let body = shader.split("fn fire(").nth(1).expect("a fire() function").split("\n}\n").next().unwrap();
        assert!(body.contains("mix(lg.base.rgb, lg.deep.rgb, saturate(0.5 * (a + b)))"), "the heat mix: outer (base) to core (deep)");
        assert!(body.contains("saturate(shape)"), "the shape is the see-through");
        assert!(shader.contains("if (lg.kind == KIND_FIRE) {"), "a flame is drawn by fire()");
        for name in ["FIRE_SPEED_A", "FIRE_SPEED_B"] {
            let line = shader.lines().find(|l| l.starts_with(&format!("const {name}"))).expect("the speed constant");
            let y: f32 = line.split("vec2<f32>(").nth(1).unwrap().split(',').nth(1).unwrap().trim().trim_end_matches(");").parse().unwrap();
            assert!(y > 0., "{name}: the pictures flow up the flame (v falls to the tip): {line}");
        }
    }

    /// The shader paints a crown by height (the ramp read at the second coordinates, v from the picture's bottom), the leaf detail at half
    /// strength, with no early return and no `l.turn` in that block: the lines from `let lit` on light it like every other leaf.
    #[test]
    fn the_shader_paints_a_crown_by_height_and_lights_it_like_every_leaf() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let body = shader.split("fn foliage_shading(").nth(1).expect("foliage_shading");
        let body = body.split("\n}\n").next().unwrap();
        let block = body.split("F_T1").nth(1).expect("the ramp block").split("let lit").next().unwrap();
        assert!(block.contains("in.uv_b"), "the ramp is read at the second coordinates: {block}");
        assert!(block.contains("VERTEX_UVS_B"), "only where the mesh has them: {block}");
        assert!(block.contains("1.0 -"), "v counted from the bottom: {block}");
        assert!(block.contains("t1_tex"), "{block}");
        assert!(block.contains("* 0.5"), "the leaf detail at half strength: {block}");
        assert!(!block.contains("return"), "no early return: {block}");
        assert!(!block.contains("l.turn"), "no lookup by light: {block}");
        assert!(body.contains("let lit"), "the light lines follow");
    }

    /// BUG-7a1f75ef: a material whose picture never comes is never made ready, so its mesh is never drawn.
    #[test]
    fn a_picture_that_never_comes_still_leaves_something_to_draw_with() {
        use super::*;
        let mut app = App::new();
        app.add_plugins((bevy::app::TaskPoolPlugin::default(), bevy::asset::AssetPlugin::default())).init_asset::<Image>().add_systems(Update, stand_in_for_lost_pictures);
        let server = app.world().resource::<AssetServer>().clone();
        let lost: Handle<Image> = server.load("no/such/picture.png");
        let asked = std::time::Instant::now();
        while app.world().resource::<Assets<Image>>().get(&lost).is_none() && asked.elapsed() < std::time::Duration::from_secs(180) {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(matches!(server.load_state(&lost), bevy::asset::LoadState::Failed(_)), "the file is not there");
        assert!(app.world().resource::<Assets<Image>>().get(&lost).is_some(), "and there is a picture to draw with");
    }

    /// D-1017: the cap the fade writes for the shader is 85 percent under an open sky and the whole of it in a cave (a map with no sky), read
    /// from the bytes `upload_fade` writes, through the real `fade` system on the real maps: Viridian Forest (a route under the sky) and
    /// Mt. Moon 1F (MAP_TYPE_UNDERGROUND on the cave tileset, not `indoor`, so the fade acts there).
    #[test]
    fn the_fade_may_thin_by_85_percent_under_the_sky_and_completely_in_a_cave() {
        use super::*;

        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for (map, closed, cap, at) in [("viridian_forest", false, 0.85f32, (10., 10.)), ("mt_moon_1f", true, 1.0f32, (18., 36.)), ("navel_rock_summit", false, 0.85f32, (10., 10.))] {
            assert_eq!(world.map(map).closed_over(), closed, "{map}");
            assert!(!world.map(map).indoor, "{map}: the fade acts on it");
            let game = firered_native_prototype::Game::new(&world, map);
            let mut prefs = crate::Preferences::load(Default::default());
            prefs.letsgo_scenery = true;
            prefs.third_person = true;
            let mut app = App::new();
            app.insert_resource(crate::Simulation {
                went_through: false,
                free: firered_native_prototype::free::Controller::new(&game),
                free_vector: [0.; 2],
                free_active: false,
                free_prev: None,
                world: world.clone(),
                game,
                displayed: Vec3::new(at.0, 0., at.1),
                blend: true,
                ticks: 0,
                accumulator: 0.,
                controls: firered_native_prototype::Input::default(),
                moving: false,
                dirty: false,
            })
            .insert_resource(prefs)
            .insert_resource(crate::battle_screen::Screen::new(false))
            .init_resource::<Time<Real>>()
            .init_resource::<super::FadeLine>()
            .init_resource::<Assets<bevy::render::storage::ShaderStorageBuffer>>()
            .init_resource::<super::FadeBuffer>()
            .init_resource::<crate::models::Scenery>()
            .add_systems(Update, super::fade);
            app.world_mut().spawn((crate::SceneCamera, GlobalTransform::from_translation(Vec3::new(at.0, 3.2, at.1 + 4.))));
            app.world_mut().resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_millis(200));
            app.update();
            let bytes = super::fade_bytes(app.world().resource::<super::FadeLine>().0);
            let f = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
            assert_eq!((f(3), f(24), bytes.len()), (1., cap, 320), "{map}: the fade is on and its cap is {cap}");
        }
    }

    /// D-1550 (the owner: "Remove it completely. Everything stays solid"): on a made zone nothing is faded, thinned or cut for the player's
    /// sake, whatever he stands behind: a room's walls and furniture (the lab's cells by the balls, the bedroom's south row), a roof (behind
    /// Pallet's lab), or a person between him and the camera. The old maps fade as before.
    #[test]
    fn a_made_zone_is_never_faded_whatever_the_player_stands_behind() {
        use super::*;
        let present = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let line_of = |map: &str, zone: bool, at: (f32, f32)| {
            let mut world = present.clone();
            if zone {
                let m = world.maps.iter_mut().find(|m| m.id == map).unwrap();
                m.heights = vec![0.; m.width() * m.height()];
            }
            let game = firered_native_prototype::Game::new(&world, map);
            let mut prefs = crate::Preferences::load(Default::default());
            prefs.letsgo_scenery = true;
            prefs.third_person = true;
            let red = Vec3::new(at.0, 0., at.1);
            let mut app = App::new();
            app.insert_resource(crate::Simulation {
                went_through: false,
                free: firered_native_prototype::free::Controller::new(&game),
                free_vector: [0.; 2],
                free_active: false,
                free_prev: None,
                world,
                game,
                displayed: red,
                blend: true,
                ticks: 0,
                accumulator: 0.,
                controls: firered_native_prototype::Input::default(),
                moving: false,
                dirty: false,
            })
            .insert_resource(prefs)
            .insert_resource(crate::battle_screen::Screen::new(false))
            .init_resource::<Time<Real>>()
            .init_resource::<super::FadeLine>()
            .init_resource::<Assets<bevy::render::storage::ShaderStorageBuffer>>()
            .init_resource::<super::FadeBuffer>()
            .init_resource::<crate::models::Scenery>()
            .add_systems(Update, super::fade);
            let eye = red + Vec3::Y * 1.15 + Vec3::new(0., 0.576_f32.sin(), 0.576_f32.cos()) * 4.6;
            app.world_mut().spawn((crate::SceneCamera, GlobalTransform::from_translation(eye)));
            for _ in 0..3 {
                app.world_mut().resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_millis(200));
                app.update();
            }
            app.world().resource::<super::FadeLine>().0
        };
        for (map, at) in [("lab", (8., 4.)), ("lab", (10., 4.)), ("bedroom", (6., 7.)), ("pallet", (16., 9.))] {
            let line = line_of(map, true, at);
            assert_eq!((line.a.w, line.c.w, line.d.w, line.f.w), (0., 0., 0., 0.), "{map} {at:?}: nothing is thinned");
            assert!(line.others.iter().all(|o| o.w == 0.), "{map} {at:?}: nor before anyone else");
        }
        assert_eq!(line_of("pallet", false, (16., 9.)).a.w, 1., "an old map out of doors fades as before");
        assert_eq!(line_of("bedroom", false, (6., 7.)).a.w, 0., "and its rooms do not, as before");
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        assert!(!shader.contains("fade_data.f.w") && !shader.contains("fn window("), "no rule of a made zone's own is left in the shader");
    }

    /// 0.17.0 camera-foliage fade, through the real path: RED walks behind a scenery piece (the camera, RED and the piece in the
    /// world's own systems, no window), `fade` runs, and the piece's place is on the line the shader reads. The line reaches the
    /// GPU buffer in place: the buffer's own asset is never written (that would make a new GPU buffer the materials' bind groups
    /// do not see), the bytes `upload_fade` writes carry the eye, the head and the strength, and a piece drawn with a standard
    /// material on that line is hidden by the same line, until RED walks out from behind it.
    #[test]
    fn a_piece_between_the_camera_and_red_is_on_the_line_the_shader_reads() {
        use super::*;
        use bevy::camera::primitives::Aabb;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let game = firered_native_prototype::Game::new(&world, "viridian_forest");
        let mut prefs = crate::Preferences::load(Default::default());
        prefs.letsgo_scenery = true;
        prefs.third_person = true;
        let mut app = App::new();
        app.insert_resource(crate::Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::new(10., 0., 10.),
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(prefs)
        .insert_resource(crate::battle_screen::Screen::new(false))
        .init_resource::<Time<Real>>()
        .init_resource::<super::FadeLine>()
        .init_resource::<Assets<bevy::render::storage::ShaderStorageBuffer>>()
        .init_resource::<super::FadeBuffer>()
        .init_resource::<crate::models::Scenery>()
        .add_systems(Update, (super::fade, super::clear_near_eye).chain());
        // The camera behind and above RED; a tree between them; another tree far to the side.
        app.world_mut().spawn((crate::SceneCamera, GlobalTransform::from_translation(Vec3::new(10., 3.2, 14.))));
        let tree = |app: &mut App, at: Vec3| {
            app.world_mut()
                .spawn((
                    Mesh3d(Handle::default()),
                    MeshMaterial3d::<StandardMaterial>(Handle::default()),
                    Aabb { center: Vec3A::ZERO, half_extents: Vec3A::new(0.5, 2.5, 0.5) },
                    GlobalTransform::from_translation(at),
                    Visibility::Inherited,
                ))
                .id()
        };
        let between = tree(&mut app, Vec3::new(10., 2.5, 12.));
        let aside = tree(&mut app, Vec3::new(20., 2.5, 12.));
        let buffer = app.world().resource::<super::FadeBuffer>().0.clone();
        let first = app.world().resource::<Assets<bevy::render::storage::ShaderStorageBuffer>>().get(&buffer).unwrap().data.clone();
        let frame = |app: &mut App| {
            app.world_mut().resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_millis(200));
            app.update();
        };
        // The weather's shade (written by weather_screen::step) is not the fade's to change: it survives the fade's frame.
        app.world_mut().resource_mut::<super::FadeLine>().0.shade = Vec4::new(0.1875, 0., 0., 0.);
        // Nor is the sea's place (written by `zone_scene::sea_frames`): the eighth vector, after the fade's cap.
        app.world_mut().resource_mut::<super::FadeLine>().0.sea = Vec4::new(0.25, 0.5, 0., 0.);
        frame(&mut app);
        // What the shader reads: the bytes `upload_fade` writes (a = eye and strength, b = head and radius), a fixed length.
        let bytes = super::fade_bytes(app.world().resource::<super::FadeLine>().0);
        assert_eq!(bytes.len(), first.as_ref().unwrap().len(), "written in place at the buffer's own length");
        let f = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        let (eye, head) = (Vec3::new(f(0), f(1), f(2)), Vec3::new(f(4), f(5), f(6)));
        assert_eq!((eye, f(3)), (Vec3::new(10., 3.2, 14.), 1.), "the camera's eye and the fade's full strength");
        assert_eq!(head, Vec3::new(10., 1.15, 10.), "RED's head");
        assert_eq!((f(20), f(21), bytes.len()), (0.1875, 0., 320), "the shade the weather wrote stays, in the sixth vector of 320 bytes");      // (320: the lines to the people near RED, twelve vectors, and the sea's place)
        assert_eq!((f(28), f(29)), (0.25, 0.5), "the sea's place stays through the fade's frame");
        assert_eq!(f(24), 0.85, "an open-sky map: the fade thins by at most 85 percent");
        // The shader's rule is: scenery within the radius of the line eye-head is thinned. The tree between is on it; the other is not.
        let off = |p: Vec3| {
            let line = head - eye;
            let t = ((p - eye).dot(line) / line.length_squared()).clamp(0., 1.);
            (p - (eye + line * t)).length()
        };
        assert!(off(Vec3::new(10., 2.5, 12.)) < f(7) * 0.6, "the tree between the camera and RED is on the line");
        assert!(off(Vec3::new(20., 2.5, 12.)) > f(7), "the tree to the side is not");
        // The buffer's asset itself was never written.
        let after = app.world().resource::<Assets<bevy::render::storage::ShaderStorageBuffer>>().get(&buffer).unwrap().data.clone();
        assert_eq!(after, first, "the fade never writes the buffer asset: that would be a new GPU buffer the bind groups do not hold");
        // A standard-material piece on the line is hidden by the same line; the one aside is not.
        assert_eq!(*app.world().get::<Visibility>(between).unwrap(), Visibility::Hidden);
        assert_eq!(*app.world().get::<Visibility>(aside).unwrap(), Visibility::Inherited);
        // RED walks out from behind the tree: the line moves off it and it is drawn again.
        app.world_mut().resource_mut::<crate::Simulation>().displayed = Vec3::new(10., 0., 18.);
        let mut cameras = app.world_mut().query_filtered::<&mut GlobalTransform, With<crate::SceneCamera>>();
        for mut c in cameras.iter_mut(app.world_mut()) {
            *c = GlobalTransform::from_translation(Vec3::new(10., 3.2, 22.));
        }
        frame(&mut app);
        assert_eq!(*app.world().get::<Visibility>(between).unwrap(), Visibility::Inherited, "the tree is behind the camera now");
        // vp-scene-not-drawn (candidate, ruled in as a mechanism): a piece hidden on the line while it still wears its glTF material, then given
        // its field material by `swap` (the standard one is removed), leaves this system's query: it must still be shown when the line moves off it.
        app.world_mut().resource_mut::<crate::Simulation>().displayed = Vec3::new(10., 0., 10.);
        for mut c in cameras.iter_mut(app.world_mut()) {
            *c = GlobalTransform::from_translation(Vec3::new(10., 3.2, 14.));
        }
        frame(&mut app);
        assert_eq!(*app.world().get::<Visibility>(between).unwrap(), Visibility::Hidden, "on the line again");
        app.world_mut().entity_mut(between).remove::<MeshMaterial3d<StandardMaterial>>();
        for mut c in cameras.iter_mut(app.world_mut()) {
            *c = GlobalTransform::from_translation(Vec3::new(10., 3.2, 22.));
        }
        app.world_mut().resource_mut::<crate::Simulation>().displayed = Vec3::new(10., 0., 18.);
        frame(&mut app);
        assert_eq!(*app.world().get::<Visibility>(between).unwrap(), Visibility::Inherited, "a piece hidden on the line and then swapped to its field material is shown again");
    }
}
#[cfg(test)]
mod texture_count_tests {
    fn glb_with(json: &[u8], path: &std::path::Path) {
        let mut glb = b"glTF".to_vec();
        glb.extend_from_slice(&2u32.to_le_bytes());
        glb.extend_from_slice(&((20 + json.len()) as u32).to_le_bytes());
        glb.extend_from_slice(&(json.len() as u32).to_le_bytes());
        glb.extend_from_slice(b"JSON");
        glb.extend_from_slice(json);
        std::fs::write(path, &glb).unwrap();
    }
    /// The read `get` started for `key` has ended (the IoTaskPool's thread did it; this only waits for it, the game never does). A read
    /// that has not ended in 10 seconds fails the test, named.
    fn read_done(infos: &super::GlbInfos, key: &str) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while infos.reading.get(key).is_some_and(|task| !task.is_finished()) {
            assert!(std::time::Instant::now() < until, "the read of {key} did not end in 10 s");
            std::thread::yield_now();
        }
    }
    /// crossing-ahead: a file held ahead of a border counts as held, in the frame it lands and at the 120-tick sweep, so its pictures are taken
    /// and kept and the crossing does not read the file a second time; one not held anywhere does not count.
    #[test]
    fn a_files_gltf_is_kept_from_the_first_ask_and_let_go_with_its_scenes() {
        // glb-read-twice: the first holding of a place read its files a second time because nothing kept their pictures once the scenes' materials were
        // swapped; the file's Gltf is kept from the frame it is first wanted (its materials keep the pictures) and let go when no scene holds it.
        use bevy::asset::{AssetApp, AssetServer};
        let mut app = bevy::app::App::new();
        app.add_plugins((bevy::app::TaskPoolPlugin::default(), bevy::asset::AssetPlugin::default()));
        app.init_asset::<bevy::gltf::Gltf>();
        let server = app.world().resource::<AssetServer>().clone();
        let mut held = super::GlbTextures::default();
        let wanted: std::collections::HashSet<String> = ["letsgo/a_0.glb".to_string(), "letsgo/b_0.glb".to_string()].into();
        // (mesh-never-uploaded: a file's Gltf is asked once the server knows its plain path, which the scene's read registers: here it is known)
        let _known: Vec<_> = wanted.iter().map(|f| server.load::<bevy::gltf::Gltf>(f.clone())).collect();
        held.keep_roots(&server, &wanted, None);
        assert_eq!(held.roots.len(), 2, "both files' Gltf are kept the frame they are first wanted");
        let first = held.roots["letsgo/a_0.glb"].id();
        held.keep_roots(&server, &wanted, None);
        assert_eq!(held.roots["letsgo/a_0.glb"].id(), first, "a file already kept is not asked again");
        let live: std::collections::HashSet<String> = ["letsgo/a_0.glb".to_string()].into();
        held.keep_roots(&server, &std::collections::HashSet::new(), Some(&live));
        assert!(held.roots.contains_key("letsgo/a_0.glb") && !held.roots.contains_key("letsgo/b_0.glb"), "the one no scene holds is let go");
    }
    /// mesh-never-uploaded (SEA-LOST-1221 change 5): a file's Gltf is asked only when the server already knows its plain path (the scene's read registered it, so the
    /// ask reads nothing); before that the plain ask started a second read of the whole file with other settings, the main-world-only copies of its meshes landing over
    /// the first. A file whose plain path stays unknown is left to the old second-read path (`again`), never asked here; once the path is known it is kept.
    #[test]
    fn a_root_is_asked_only_when_the_server_knows_the_plain_path() {
        use bevy::asset::{AssetApp, AssetServer};
        let mut app = bevy::app::App::new();
        app.add_plugins((bevy::app::TaskPoolPlugin::default(), bevy::asset::AssetPlugin::default()));
        app.init_asset::<bevy::gltf::Gltf>();
        let server = app.world().resource::<AssetServer>().clone();
        let mut held = super::GlbTextures::default();
        let wanted: std::collections::HashSet<String> = ["letsgo/a_0.glb".to_string()].into();
        for _ in 0..3 {
            held.keep_roots(&server, &wanted, None);
        }
        assert!(held.roots.is_empty(), "the plain path is unknown: no ask, no second read");
        assert!(server.get_path_id("letsgo/a_0.glb").is_none(), "and the ask did not register it either");
        let _scene_read = server.load::<bevy::gltf::Gltf>("letsgo/a_0.glb");
        held.keep_roots(&server, &wanted, None);
        assert!(held.roots.contains_key("letsgo/a_0.glb"), "the path is known: the file's Gltf is kept (each file still read once)");
    }
    #[test]
    fn a_file_held_ahead_of_a_border_is_a_held_file() {
        use bevy::asset::{AssetApp, AssetServer, Handle};
        use bevy::scene::Scene;
        let mut app = bevy::app::App::new();
        app.add_plugins((bevy::app::TaskPoolPlugin::default(), bevy::asset::AssetPlugin::default()));
        app.init_asset::<Scene>();
        let server = app.world().resource::<AssetServer>().clone();
        let mut residency = crate::models::SceneResidency::default();
        residency.ahead.insert("lavender".into(), vec![server.load("letsgo/lavender_0.glb#Scene0")]);
        residency.handles.insert("pallet".into(), vec![server.load("letsgo/pallet_0.glb#Scene0")]);
        let stray: Handle<Scene> = server.load("letsgo/elsewhere_0.glb#Scene0");
        let held = super::held_files(&residency, std::iter::empty());
        assert!(held.contains("letsgo/lavender_0.glb"), "asked ahead: held");
        assert!(held.contains("letsgo/pallet_0.glb"), "drawn: held");
        assert!(!held.contains("letsgo/elsewhere_0.glb"), "{held:?}");
        assert!(super::held_files(&residency, std::iter::once(&stray)).contains("letsgo/elsewhere_0.glb"), "a spawned scene's file is held");
    }
    /// held-map-set (t0529-792-stutter's `[SLOW] hold_textures` lines): a glb file's JSON facts are read once, off the main thread, and
    /// kept for the session. The first ask starts the read and answers None (nothing waits for it), the next after the read answers with
    /// the file's facts; the file asked for again (its map held anew) is not read again; a file that changed (another length) is read
    /// again and answers with its new facts.
    #[test]
    fn a_file_held_again_is_not_read_again_and_a_changed_file_is() {
        bevy::tasks::IoTaskPool::get_or_init(bevy::tasks::TaskPool::new);
        let path = firered_native_prototype::TestPath::new(format!("fr3d_glb_infos_test_{}.glb", firered_native_prototype::test_run_id()));
        glb_with(br#"{"asset":{"version":"2.0"},"textures":[{},{}]}   "#, &path);
        let mut infos = super::GlbInfos::default();
        assert_eq!(infos.get("letsgo/a.glb", &path), None, "the first ask starts the read");
        assert_eq!(infos.reads, 1);
        read_done(&infos, "letsgo/a.glb");
        let first = infos.get("letsgo/a.glb", &path).expect("the read is done");
        assert_eq!(first.count, 2);
        for _ in 0..3 {
            assert_eq!(infos.get("letsgo/a.glb", &path), Some(first.clone()), "held again: the kept facts");
        }
        assert_eq!(infos.reads, 1, "a file held again is not read again");
        // A check still under way from the asks above may read the new file and answer the very next ask: it is let go, so that the check
        // which sees the change is the one that ask starts.
        infos.checking.clear();
        glb_with(br#"{"asset":{"version":"2.0"},"textures":[{},{},{},{},{}]}   "#, &path);
        // The file system is asked off the main thread (BUG-26f13216): the kept facts answer while the check runs, and the file is read again
        // once it has ended and found the file changed.
        assert_eq!(infos.get("letsgo/a.glb", &path), Some(first.clone()), "the kept facts answer while the check runs");
        // (3,000 tries of 10 ms: far past what a loaded PC needs, and an end the test fails on where the change is never seen)
        let mut tries = 0;
        while infos.get("letsgo/a.glb", &path).is_some() {
            tries += 1;
            assert!(tries <= 3000, "the changed file was never seen");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(infos.reads, 2, "a changed file is read again, once");
        read_done(&infos, "letsgo/a.glb");
        assert_eq!(infos.get("letsgo/a.glb", &path).expect("the second read is done").count, 5);
        let _ = std::fs::remove_file(&path);
        // A file that does not read (no glb header) is not taken and not read again while it stays as it is; let go and held anew
        // (`forget_failed`, the live sweep), it is read again.
        let bad = firered_native_prototype::TestPath::new(format!("fr3d_glb_infos_bad_{}.glb", firered_native_prototype::test_run_id()));
        std::fs::write(&bad, b"not a glb file at all").unwrap();
        assert_eq!(infos.get("letsgo/bad.glb", &bad), None);
        assert_eq!(infos.reads, 3);
        read_done(&infos, "letsgo/bad.glb");
        assert_eq!(infos.get("letsgo/bad.glb", &bad), None, "a failed read gives no facts");
        assert!(infos.failed.get("letsgo/bad.glb").is_some_and(|(_, why)| why.contains("not a glb file")), "the failure is kept, named");
        for _ in 0..3 {
            assert_eq!(infos.get("letsgo/bad.glb", &bad), None);
        }
        assert_eq!(infos.reads, 3, "a failed file is not read again while it stays as it is");
        infos.forget_failed(&std::collections::HashSet::new());
        assert_eq!(infos.get("letsgo/bad.glb", &bad), None);
        assert_eq!(infos.reads, 4, "let go and held anew, it is read again");
        // A header that asks for more JSON than the file has is a failure, not a 4 GB allocation.
        let mut glb = b"glTF".to_vec();
        glb.extend_from_slice(&2u32.to_le_bytes());
        glb.extend_from_slice(&40u32.to_le_bytes());
        glb.extend_from_slice(&u32::MAX.to_le_bytes());
        glb.extend_from_slice(b"JSON");
        std::fs::write(&bad, &glb).unwrap();
        let why = super::glb_info(&bad).expect_err("a JSON chunk past the file's end");
        assert!(why.contains("its JSON chunk says 4294967295 bytes, the file has 20"), "{why}");
        let _ = std::fs::remove_file(&bad);
    }
    /// BUG-72b2df22 (`letsgo_swap` 4,502 ms in a Route 25 battle, asking for six of Geodude's textures by label): a model's file is wanted
    /// in the one frame its scene is new, before its facts are read (off the main thread). It waits for them and is held the frame they
    /// are known, though no scene asks for it again; until then `swap` waits for its textures instead of asking for each by label (one
    /// whole read of the file each). A file whose facts cannot be read waits no more, and its textures are asked for by label, as before.
    #[test]
    fn a_new_scene_s_file_is_held_once_its_facts_are_read_and_swap_waits_for_it_meanwhile() {
        use super::Tex;
        use std::collections::HashSet;
        bevy::tasks::IoTaskPool::get_or_init(bevy::tasks::TaskPool::new);
        let dir = firered_native_prototype::TestPath::new(format!("fr3d_hold_new_test_{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        glb_with(br#"{"asset":{"version":"2.0"},"textures":[{},{},{}],"materials":[{"extras":{"lg":{"kind":8,"tex":[0,1,-1,-1,-1,-1]}}}]}  "#, &dir.join("geodude.glb"));
        let mut held = super::GlbTextures::default();
        let new_scene: HashSet<String> = ["geodude.glb".to_string()].into();
        assert_eq!(held.hold_new(new_scene, &|| dir.to_path_buf()), 0, "its facts are not known in the frame its scene is new");
        assert!(held.waiting.contains("geodude.glb"), "the file waits for its facts");
        assert!(matches!(super::texture_source(held.files.get("geodude.glb"), held.waiting.contains("geodude.glb"), 1), Tex::Wait), "swap waits: no label read");
        read_done(&held.infos, "geodude.glb");
        // The frames after: the scene is not new any more, and nothing else wants the file.
        assert_eq!(held.hold_new(HashSet::new(), &|| dir.to_path_buf()), 1, "held the frame its facts are known");
        assert!(held.waiting.is_empty());
        let file = held.files.get("geodude.glb").expect("the file is held");
        assert_eq!((file.tex.len(), file.named.clone()), (3, vec![0, 1]));
        assert!(matches!(super::texture_source(Some(file), false, 1), Tex::Wait), "its textures come from the file's one read");
        assert_eq!(held.infos.reads, 1, "one read of its facts");
        // A file whose facts cannot be read is not held and waits no more: its textures are asked for by label, as before.
        std::fs::write(dir.join("broken.glb"), b"not a glb file").unwrap();
        assert_eq!(held.hold_new(["broken.glb".to_string()].into(), &|| dir.to_path_buf()), 0);
        read_done(&held.infos, "broken.glb");
        assert_eq!(held.hold_new(HashSet::new(), &|| dir.to_path_buf()), 0);
        assert!(!held.waiting.contains("broken.glb") && !held.files.contains_key("broken.glb"), "a failed file waits no more");
        assert!(matches!(super::texture_source(None, false, 0), Tex::Ask), "a file not held: asked for by label");
        let _ = std::fs::remove_dir_all(&dir);
    }
    /// ssanne-deck-pictures: a material that names a texture past the file's own (the deck's tables named Texture3 in a file of one) is not asked for by a
    /// label that is not in the file (it never loaded: "3 materials with a picture still loading", 300 s): the texture is gone, and the file is settled.
    #[test]
    fn a_texture_the_file_does_not_hold_or_that_failed_is_over_not_waited_for() {
        use super::Tex;
        let mut file = super::HeldFile { tex: vec![None], ..Default::default() };
        file.tries = super::GLB_TRIES;
        assert!(matches!(file.tex(3), Tex::Gone), "texture 3 of a file of one is not asked for by label");
        assert!(matches!(file.tex(0), Tex::Ask), "a texture the file holds, let go, is asked for as before");
        assert!(!file.settled(), "a texture not taken and not failed is still waited for");
        file.lost.insert(0);
        assert!(file.settled(), "a texture whose load failed counts as over");
        assert!(matches!(file.tex(0), Tex::Gone));
    }
    /// 2.0.0: the made world's pictures lie beside its models, each once. Such a texture is asked for by its own file's path, which is what
    /// Bevy's glTF loader loaded it under; a picture inside the glb by its label as ever.
    #[test]
    fn a_picture_beside_the_glb_is_asked_for_by_its_own_path() {
        let dir = std::env::temp_dir().join("fr3d-world-own-picture");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("town.glb");
        glb_with(br#"{"asset":{"version":"2.0"},"textures":[{"source":0},{"source":1}],"images":[{"uri":"../pictures/ab.ktx2"},{"bufferView":0}]}  "#, &path);
        let info = super::glb_info(&path).unwrap();
        let file = "letsgo/world/models/town.glb";
        assert_eq!(super::texture_asset(file, &info.own, 0), bevy::asset::AssetPath::from("letsgo/world/pictures/ab.ktx2"), "as paths: Windows writes its own slashes");
        assert_eq!(super::texture_asset(file, &info.own, 1).to_string(), "letsgo/world/models/town.glb#Texture1");
    }
    /// 2.0.0, the flat ponds: a picture beside a model that no material of the file's own holds (the water's nets, the lawn's blend,
    /// the clouds) is let go as the file's read ends, and the game then reads it itself. It must be read with the wrap the file says:
    /// read without, it is clamped, and a picture meant to repeat shows its edge row drawn out into streaks.
    #[test]
    fn a_picture_beside_the_glb_is_read_with_the_wrap_its_file_says() {
        use bevy::asset::AssetApp;
        // A white picture of one point.
        const PNG: [u8; 68] = [137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 11, 73, 68, 65, 84, 120, 156, 99, 248, 15, 4, 0, 9, 251, 3, 253, 251, 94, 107, 43, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130];
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-own-wrap-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).expect("folder");
        for name in ["p.png", "q.png"] {
            std::fs::write(dir.join(name), PNG).expect("picture");
        }
        glb_with(br#"{"asset":{"version":"2.0"},"textures":[{"source":0,"sampler":0},{"source":1,"sampler":1}],"images":[{"uri":"p.png"},{"uri":"q.png"}],"samplers":[{"wrapS":10497,"wrapT":10497},{"wrapS":33071,"wrapT":33648}]}  "#, &dir.join("town.glb"));
        let info = super::glb_info(&dir.join("town.glb")).expect("facts");
        let mut app = bevy::app::App::new();
        app.add_plugins((bevy::MinimalPlugins, bevy::asset::AssetPlugin { file_path: dir.to_string_lossy().into(), ..Default::default() }))
            .init_asset::<bevy::image::Image>()
            .register_asset_loader(bevy::image::ImageLoader::new(bevy::image::CompressedImageFormats::NONE));
        let server = app.world().resource::<bevy::asset::AssetServer>().clone();
        let asked: Vec<_> = (0..2).map(|i| super::ask_picture(&server, "town.glb", &info.own, &info.wraps, i)).collect();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while asked.iter().any(|h| !server.is_loaded(h)) {
            assert!(std::time::Instant::now() < until, "the pictures did not load");
            app.update();
        }
        let wraps: Vec<_> = asked.iter().map(|h| match &app.world().resource::<bevy::asset::Assets<bevy::image::Image>>().get(h).expect("picture").sampler {
            bevy::image::ImageSampler::Descriptor(d) => Some((d.address_mode_u, d.address_mode_v)),
            bevy::image::ImageSampler::Default => None,
        }).collect();
        use bevy::image::ImageAddressMode::{ClampToEdge, MirrorRepeat, Repeat};
        assert_eq!(wraps, [Some((Repeat, Repeat)), Some((ClampToEdge, MirrorRepeat))]);
        drop(app);
        let _ = std::fs::remove_dir_all(&*dir);
    }

    /// 12-14 (`counting 0 new files` up to 170 ms a frame): a read under way is polled without asking the file system for the file's length
    /// and time, which the read took itself. Here the file is gone by the time the read is polled: its facts are given all the same (the
    /// poll asked nothing), where the stamp taken each frame used to see a changed file and read it again.
    #[test]
    fn a_read_under_way_is_polled_without_asking_the_file_system() {
        bevy::tasks::IoTaskPool::get_or_init(bevy::tasks::TaskPool::new);
        let path = firered_native_prototype::TestPath::new(format!("fr3d_glb_poll_test_{}.glb", firered_native_prototype::test_run_id()));
        glb_with(br#"{"asset":{"version":"2.0"},"textures":[{},{},{},{}]}"#, &path);
        let mut infos = super::GlbInfos::default();
        assert_eq!(infos.get("models/a.glb", &path), None, "the first ask starts the read");
        read_done(&infos, "models/a.glb");
        std::fs::remove_file(&path).unwrap();
        assert_eq!(infos.get("models/a.glb", &path).map(|i| i.count), Some(4), "the read's facts, with no question to the file system");
        assert_eq!(infos.reads, 1);
    }
    #[test]
    fn a_glb_s_texture_count_comes_from_its_json_chunk_alone() {
        let json = br#"{"asset":{"version":"2.0"},"textures":[{},{},{}]}   "#;
        let mut glb = b"glTF".to_vec();
        glb.extend_from_slice(&2u32.to_le_bytes());
        glb.extend_from_slice(&((20 + json.len()) as u32).to_le_bytes());
        glb.extend_from_slice(&(json.len() as u32).to_le_bytes());
        glb.extend_from_slice(b"JSON");
        glb.extend_from_slice(json);
        let path = firered_native_prototype::TestPath::new(format!("fr3d_texture_count_test_{}.glb", firered_native_prototype::test_run_id()));
        std::fs::write(&path, &glb).unwrap();
        assert_eq!(super::glb_texture_count(&path), 3);
        assert_eq!(super::glb_texture_count(&path.with_extension("missing")), 0);
        let _ = std::fs::remove_file(&path);
    }
    #[test]
    fn a_glb_s_json_chunk_names_the_textures_its_materials_use_and_the_ramps_among_them() {
        let json = br#"{"asset":{"version":"2.0"},"textures":[{},{},{},{},{},{},{}],"materials":[
            {"extras":{"lg":{"kind":3,"tex":[0,1,-1,3,4,-1]}}},
            {"extras":{"lg":{"kind":8,"tex":[2,-1,-1,5,-1,-1],"cloud":6}}},
            {"extras":{"lg":{"kind":1,"tex":[0,-1,-1,-1,-1,-1]}}},
            {"extras":{}}]}   "#;
        let mut glb = b"glTF".to_vec();
        glb.extend_from_slice(&2u32.to_le_bytes());
        glb.extend_from_slice(&((20 + json.len()) as u32).to_le_bytes());
        glb.extend_from_slice(&(json.len() as u32).to_le_bytes());
        glb.extend_from_slice(b"JSON");
        glb.extend_from_slice(json);
        let path = firered_native_prototype::TestPath::new(format!("fr3d_texture_info_test_{}.glb", firered_native_prototype::test_run_id()));
        std::fs::write(&path, &glb).unwrap();
        let info = super::glb_info(&path).expect("the file reads");
        let (mut named, mut ramps) = (info.named.clone(), info.ramps.clone());
        named.sort();
        ramps.sort();
        assert_eq!((info.count, named, ramps), (7, vec![0, 1, 2, 3, 4, 5, 6], vec![1, 3, 4, 5]));
        let _ = std::fs::remove_file(&path);
    }
}

/// FR3D_FADE_LOG (a measuring run only): says once a second whether the fade is on and which material kinds stand within 4 m of the eye.
pub(super) fn fade_diag(
    time: Res<Time<Real>>,
    p: Res<Preferences>,
    camera: Query<&GlobalTransform, With<SceneCamera>>,
    things: Query<(&GlobalTransform, Option<&MeshMaterial3d<FieldMaterial>>, Option<&MeshMaterial3d<StandardMaterial>>), With<Mesh3d>>,
    fields: Res<Assets<FieldMaterial>>,
    mut last: Local<f32>,
) {
    if std::env::var_os("FR3D_FADE_LOG").is_none() || time.elapsed_secs() - *last < 1. {
        return;
    }
    *last = time.elapsed_secs();
    let Some(eye) = camera.iter().next().map(|t| t.translation()) else { return };
    let mut kinds: HashMap<String, usize> = HashMap::new();
    for (t, f, st) in &things {
        if t.translation().distance(eye) > 4. {
            continue;
        }
        let name = match (f, st) {
            (Some(h), _) => format!("field kind {}", fields.get(&h.0).map_or(99, |m| m.extension.p.kind)),
            (None, Some(_)) => "standard".to_string(),
            _ => "other".to_string(),
        };
        *kinds.entry(name).or_default() += 1;
    }
    eprintln!("FADE-LOG t={:.1} third_person={} letsgo={} eye={:?} near4m={:?}", time.elapsed_secs(), p.third_person, p.letsgo_scenery, eye, kinds);
}

/// Scenery that is NOT drawn with the field material (a standard material: the kit's pieces, the stand-ins, whatever the import
/// gave no Let's Go extras) cannot take the shader's dither, so the same rule is kept here, wherever it is drawn: a piece that
/// reaches the camera's height (or higher), is not a whole map's ground or wall (under 6 m each way), and either holds the eye
/// (within CLEAR_EYE) or stands on the line from the eye to RED's head (up to a metre short of it) is hidden while it does. The eye, the head and
/// whether the fade is on are the fade line's own (`FadeLine`): the field shader and this system read ONE line.
const CLEAR_EYE: f32 = 1.2;
pub(super) fn clear_near_eye(
    line: Res<FadeLine>,
    mut pieces: Query<(Entity, &GlobalTransform, &bevy::camera::primitives::Aabb, &mut Visibility), (With<Mesh3d>, With<MeshMaterial3d<StandardMaterial>>)>,
    mut others: Query<&mut Visibility, (With<Mesh3d>, Without<MeshMaterial3d<StandardMaterial>>)>,
    moved: Query<
        (),
        (With<Mesh3d>, With<MeshMaterial3d<StandardMaterial>>, Or<(Changed<GlobalTransform>, Added<bevy::camera::primitives::Aabb>, Added<MeshMaterial3d<StandardMaterial>>)>),
    >,
    mut hidden: Local<HashSet<Entity>>,
    mut last: Local<Option<FadeParams>>,
) {
    // The same line the shader reads (the fade's strength is a.w: 0 indoors, in a battle's own scene, with the fade off).
    let on = line.0.a.w >= 0.5;
    if !on && hidden.is_empty() {
        return;
    }
    // A piece this system hid that `swap` has since given its field material (the field shader dithers it itself) is shown again. Only the standard
    // pieces are walked each frame: the field-material meshes are most of a map's (a border's trees), and none of them is this system's business.
    hidden.retain(|e| match others.get_mut(*e) {
        Ok(mut vis) => {
            *vis = Visibility::Inherited;
            false
        }
        Err(_) => true,
    });
    // The pieces are walked only when the line or one of them changed: standing still, nothing can have come into the way.
    if last.is_some_and(|l| l.a == line.0.a && l.b == line.0.b) && moved.is_empty() {
        return;
    }
    *last = Some(line.0);
    let (eye, head) = (line.0.a.truncate(), line.0.b.truncate());
    for (e, g, aabb, mut vis) in &mut pieces {
        let mut hide = false;
        if on {
            let m = g.affine().matrix3.abs();
            let centre = g.affine().transform_point3a(aabb.center);
            let half = m * aabb.half_extents;
            let (lo, hi) = (Vec3::from(centre - half), Vec3::from(centre + half));
            if hi.y > eye.y - 0.3 && (hi - lo).max_element() < 12. {
                let inside = |q: Vec3, grow: f32| q.cmpge(lo - Vec3::splat(grow)).all() && q.cmple(hi + Vec3::splat(grow)).all();
                let line = (head - eye).length();
                let on_line = line > 1.5 && (1..=12).any(|i| inside(eye + (head - eye).normalize() * ((line - 1.) * i as f32 / 12.), 0.15));
                hide = inside(eye, CLEAR_EYE) || on_line;
            }
        }
        if hide {
            if hidden.insert(e) {
                *vis = Visibility::Hidden;
            }
        } else if hidden.remove(&e) {
            *vis = Visibility::Inherited;
        }
    }
}
/// BUG-20df8f14: a piece costs the frame once for the camera and again for every shadow cascade that sees it. A small piece far off casts a shadow
/// too thin to see there: beyond FAR_SHADOW from the eye it casts none, and casts it again as the camera comes near. Big pieces keep theirs.
const FAR_SHADOW: f32 = 25.;
const SMALL_PIECE: f32 = 1.5;
/// How far the eye moves before the pieces are looked at again.
const FAR_STEP: f32 = 2.;

/// A piece `far_shadows` took the shadow of (one that never casts is not its business).
#[derive(Component)]
pub(super) struct FarNoShadow;

pub(super) fn far_shadows(
    mut c: Commands,
    line: Res<FadeLine>,
    pieces: Query<
        (Entity, &GlobalTransform, &bevy::camera::primitives::Aabb, Has<FarNoShadow>),
        (With<Mesh3d>, With<MeshMaterial3d<FieldMaterial>>, Or<(With<FarNoShadow>, Without<bevy::light::NotShadowCaster>)>),
    >,
    new: Query<(), (With<Mesh3d>, With<MeshMaterial3d<FieldMaterial>>, Or<(Added<bevy::camera::primitives::Aabb>, Added<MeshMaterial3d<FieldMaterial>>)>)>,
    mut last: Local<Option<Vec3>>,
) {
    // Outdoors in third person only (the fade line's own switch); anywhere else every piece has its shadow back.
    let eye = (line.0.a.w >= 0.5).then(|| line.0.a.truncate());
    match (eye, *last) {
        (None, None) => return,
        (Some(e), Some(l)) if e.distance(l) < FAR_STEP && new.is_empty() => return,
        _ => {}
    }
    *last = eye;
    for (e, g, aabb, taken) in &pieces {
        let half = g.affine().matrix3.abs() * aabb.half_extents;
        let centre = g.affine().transform_point3a(aabb.center);
        let far = eye.is_some_and(|eye| half.max_element() < SMALL_PIECE && Vec3::from(centre).distance(eye) - half.length() > FAR_SHADOW);
        if far && !taken {
            c.entity(e).try_insert((bevy::light::NotShadowCaster, FarNoShadow));
        } else if !far && taken {
            c.entity(e).try_remove::<(bevy::light::NotShadowCaster, FarNoShadow)>();
        }
    }
}

#[cfg(test)]
mod far_shadow_tests {
    use super::*;

    /// A small piece far from the eye casts no shadow and casts it again when the eye comes near; a big one, a near one and one that never cast
    /// are left as they are; with the line off every shadow is back.
    #[test]
    fn a_small_piece_far_off_casts_no_shadow_until_the_eye_comes_near() {
        let mut app = App::new();
        let mut line = FadeLine::default();
        line.0.a = Vec4::new(0., 8., 0., 1.);
        app.insert_resource(line).add_systems(Update, super::far_shadows);
        let mut piece = |at: f32, half: f32| {
            app.world_mut()
                .spawn((
                    Mesh3d(Handle::default()),
                    MeshMaterial3d::<FieldMaterial>(Handle::default()),
                    bevy::camera::primitives::Aabb { center: Vec3A::ZERO, half_extents: Vec3A::splat(half) },
                    GlobalTransform::from_xyz(at, 0., 0.),
                ))
                .id()
        };
        let (far, near, big, never) = (piece(60., 0.5), piece(10., 0.5), piece(60., 4.), piece(60., 0.5));
        app.world_mut().entity_mut(never).insert(bevy::light::NotShadowCaster);
        app.update();
        let casts = |app: &App, e: Entity| app.world().get::<bevy::light::NotShadowCaster>(e).is_none();
        assert_eq!([far, near, big, never].map(|e| casts(&app, e)), [false, true, true, false]);
        app.world_mut().resource_mut::<FadeLine>().0.a = Vec4::new(55., 8., 0., 1.);
        app.update();
        assert_eq!([far, never].map(|e| casts(&app, e)), [true, false]);
        app.world_mut().resource_mut::<FadeLine>().0.a = Vec4::new(0., 8., 0., 1.);
        app.update();
        assert!(!casts(&app, far));
        app.world_mut().resource_mut::<FadeLine>().0.a.w = 0.;
        app.update();
        assert_eq!([far, never].map(|e| casts(&app, e)), [true, false]);
    }
}

#[cfg(test)]
mod water_ready_tests {
    use super::*;

    /// BUG-5e1a7b41: a pond first seen after the start stood empty for a second: the engine compiles a pipeline when a mesh of it is first in view and
    /// draws nothing until then. The water is queued from the load: no view culls it.
    #[test]
    fn water_is_queued_from_the_load_and_other_ground_is_not() {
        let mut app = App::new();
        app.init_resource::<Assets<FieldMaterial>>().add_systems(Update, super::water_ready);
        let of = |app: &mut App, kind: u32| {
            let mut m = FieldMaterial::default();
            m.extension.p.kind = kind;
            let handle = app.world_mut().resource_mut::<Assets<FieldMaterial>>().add(m);
            app.world_mut().spawn(MeshMaterial3d(handle)).id()
        };
        let (water, wave, ground) = (of(&mut app, KIND_WATER), of(&mut app, KIND_WAVE), of(&mut app, 0));
        app.update();
        let kept = |e| app.world().get::<bevy::camera::visibility::NoFrustumCulling>(e).is_some();
        assert_eq!((kept(water), kept(wave), kept(ground)), (true, true, false));
    }
}

#[cfg(test)]
mod near_eye_tests {
    use super::*;

    /// BUG-20df8f14: the walk is over standard pieces alone; what it does is unchanged: a standard piece at the eye is hidden, a field piece there
    /// is never touched, and a hidden piece that got its field material is shown again while the line still holds it.
    #[test]
    fn the_piece_at_the_eye_is_hidden_and_shown_again_once_the_shader_has_it() {
        let mut app = App::new();
        let mut line = FadeLine::default();
        line.0.a = Vec4::new(0., 2., 5., 1.);
        line.0.b = Vec4::new(0., 1., 0., 0.);
        app.insert_resource(line).add_systems(Update, super::clear_near_eye);
        let at_eye = || (Mesh3d(Handle::default()), bevy::camera::primitives::Aabb { center: Vec3A::ZERO, half_extents: Vec3A::ONE }, GlobalTransform::from_xyz(0., 2., 5.), Visibility::Inherited);
        let plain = app.world_mut().spawn((at_eye(), MeshMaterial3d::<StandardMaterial>(Handle::default()))).id();
        let field = app.world_mut().spawn((at_eye(), MeshMaterial3d::<FieldMaterial>(Handle::default()))).id();
        app.update();
        let seen = |app: &App, e: Entity| *app.world().get::<Visibility>(e).unwrap();
        assert_eq!((seen(&app, plain), seen(&app, field)), (Visibility::Hidden, Visibility::Inherited));
        app.world_mut().entity_mut(plain).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d::<FieldMaterial>(Handle::default()));
        app.update();
        assert_eq!(seen(&app, plain), Visibility::Inherited);
    }
}

#[cfg(test)]
mod card_tests {
    use super::*;

    #[test]
    fn ground_and_paving_are_flat_and_a_wall_a_roof_or_a_bench_is_not() {
        for n in ["tile01_01_area07|tile01_01_area07", "asphalt01_area07|asphalt01", "grass01_com_soil01_com"] {
            assert!(is_flat_ground(n), "{n} is flat ground or paving");
        }
        for n in ["wall01_01_area010|wall01_01_area010", "roof01_area04|roof01", "house01_area06", "roadbench02_area07|roadbench02", "tree_a"] {
            assert!(!is_flat_ground(n), "{n} is not");
        }
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains(&format!("const F_FLAT: u32 = {}u;", F_FLAT)), "the shader holds F_FLAT with Rust's value");
    }

    #[test]
    fn a_grass_card_is_a_cut_two_sided_grass_shader() {
        let cut = AlphaMode::Mask(0.85);
        for s in ["FieldGrassShader01", "FieldGrassShader02", "FieldGrassShader04", "FieldGrassShader05"] {
            assert!(is_grass_card(s, &cut, true), "{s} cut and two-sided is a card");
            assert!(!is_grass_card(s, &AlphaMode::Blend, true), "{s} blended is no card (the rock and sand masks)");
            assert!(!is_grass_card(s, &cut, false), "{s} single sided is no card");
            assert!(!is_grass_card(s, &AlphaMode::Opaque, true), "{s} opaque is no card");
        }
        for s in ["FieldEncGrassShader01", "FieldTreeShader05", "FieldGroundShader01", "FieldObjectShader", ""] {
            assert!(!is_grass_card(s, &cut, true), "{s} is not a grass card");
        }
    }

    /// BUG-5e1a7c5d, the owner's "Stay solid": a room's own wall seen from behind is a dark wall, never a hole.
    #[test]
    fn a_room_s_own_wall_is_solid_from_behind() {
        for shell in ["wall01_t004r05", "frame01_t008r04", "base02_t001r02", "window01_t011r04", "wood01_t008r04_2", "wall01_com_fs", "base_frame01_t008r01", "frame02_r025r01"] {
            assert_eq!(super::near_mark(Some(shell)), 2., "{shell}");
        }
        for other in ["bm_shelf01_t001r02", "bm_wall01", "combg01_01", "floor01_t001r02"] {
            assert_eq!(super::near_mark(Some(other)), 0., "{other}");
        }
        assert_eq!(super::near_mark(Some("wall01_t004r05_fourthwall")), 1.);
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains("if (lg.fourth > 1.5 && !is_front) {"), "its back is drawn dark");
    }

    #[test]
    fn the_shader_lights_a_card_by_its_own_normal() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains(&format!("const F_CARD: u32 = {}u;", F_CARD)), "the shader holds F_CARD with Rust's value");
        let body = &shader[shader.find("fn fragment(").expect("fragment")..];
        let from = body.find("pbr_input_from_standard_material").expect("the pbr input line");
        let to = body[from..].find("discard;").expect("the first discard") + from;
        let block = &body[from..to];
        let at = block.find("& F_CARD").expect("a block under F_CARD between the pbr input line and the first discard");
        let after = &block[at..];
        assert!(after.contains("pbr_input.N = normalize(in.world_normal)"), "N from the vertex normal");
        assert!(after.contains("pbr_input.world_normal = normalize(in.world_normal)"), "world_normal from the vertex normal");
    }

    #[test]
    fn a_card_casts_no_shadow_made_or_cached() {
        assert!(casts_no_shadow(F_CARD));
        assert!(casts_no_shadow(F_CARD | F_DECAL));
        assert!(!casts_no_shadow(0));
        assert!(!casts_no_shadow(F_FOLIAGE | F_GRASS | F_POOL));
        // both paths of swap use the helper, and the cache keeps the flags beside the kind
        let src = include_str!("letsgo_material.rs");
        assert!(src.contains(&["(Handle<FieldMaterial>, u32, ", "u32)>>"].concat()), "the cache's value carries the flags");
        assert!(src.matches(&["card_shadow(&mut c,", " entity,"].concat()).count() == 2, "the made path and the cached path both call it");
    }
}
#[cfg(test)]
mod decal_tests {
    use super::*;

    /// A BlendMode 5 ground or object card drawn blended is the decal; water, cut-out cards and cards without BlendMode 5 are not (the census
    /// of the 562 imported files: 23 FieldGrassShader02 and 52 blended FieldObjectShader materials carry BlendMode 5).
    #[test]
    fn a_blend_mode_5_card_laid_on_is_the_decal_blended_or_cut_out_and_nothing_else() {
        for mode in [AlphaMode::Blend, AlphaMode::Mask(0.35)] {
            assert!(is_overlay_decal(KIND_BLEND2, true, mode), "rockmask01: {mode:?}");
            assert!(is_overlay_decal(0, true, mode), "roadstone01: {mode:?}");
            assert!(!is_overlay_decal(KIND_BLEND2, false, mode), "no BlendMode 5");
            for kind in [1, 2, KIND_TREE, KIND_WATER, KIND_WAVE, KIND_SKY, KIND_CHAR, KIND_FIRE] {
                assert!(!is_overlay_decal(kind, true, mode), "kind {kind} is not an overlay decal");
            }
        }
        assert!(!is_overlay_decal(0, true, AlphaMode::Opaque), "a solid surface is no laid-on layer");
    }

    /// The pipeline key reads the decal bit the material was given.
    #[test]
    fn the_pipeline_key_follows_the_decal_bit() {
        let ext = |flags: u32| LgExt { p: LgParams { flags, ..Default::default() }, ..Default::default() };
        assert!(LgKey::from(&ext(F_DECAL | F_BLEND5)).decal);
        assert!(!LgKey::from(&ext(F_BLEND5)).decal);
    }
}

#[cfg(test)]
mod chain_tests {
    use super::*;
    use bevy::asset::io::Reader;
    use bevy::asset::{AssetEventSystems, AssetLoader, AssetPlugin, LoadContext, LoadState, RenderAssetUsages};
    use bevy::gltf::{Gltf, GltfError, GltfLoader, GltfLoaderSettings};
    use std::sync::{Arc, Mutex};

    /// Every picture event the app sent, as the render world's extraction reads them.
    #[derive(Resource, Default)]
    struct Sent(Vec<AssetEvent<Image>>);
    /// Whether `images` runs (a test that must see a picture as its file wrote it, before any chain is built, starts it itself).
    #[derive(Resource)]
    struct ImagesOn(bool);
    /// Pictures announced as new whose pixels were already gone at the end of that frame.
    #[derive(Resource, Default)]
    struct Bare(Vec<AssetId<Image>>);
    fn record(mut events: MessageReader<AssetEvent<Image>>, images: Res<Assets<Image>>, mut sent: ResMut<Sent>, mut bare: ResMut<Bare>) {
        for e in events.read() {
            if let AssetEvent::Added { id } = e {
                if images.get(*id).is_some_and(|i| i.data.is_none()) {
                    bare.0.push(*id);
                }
            }
            sent.0.push(e.clone());
        }
    }

    /// The file's two pictures (leaf, ramp), each held from inside the read that makes it.
    type Kept = Arc<Mutex<[Option<Handle<Image>>; 2]>>;

    /// Bevy's own glTF reader, which also takes a handle of each of the file's two pictures before its read ends
    /// (`LoadContext::get_label_handle`: the handle the read made for that label, so the same picture, no second read). No material holds
    /// a ramp, and a handle taken once the picture has landed can be too late: bevy_asset 0.17.3 drops the read's own handle of a labelled
    /// asset just after sending its `Loaded` (server/mod.rs:818-823), and when that drop is handled before the event (`track_assets` in the
    /// frame the event missed `handle_internal_asset_events`) the picture is removed (server/info.rs:672-720) and its event thrown away
    /// (info.rs:387-389): CI run 48324019825, attempt 1. A handle taken inside the read is held before that drop, whatever the frames.
    struct KeepingGltfLoader {
        gltf: GltfLoader,
        kept: Kept,
    }
    impl AssetLoader for KeepingGltfLoader {
        type Asset = Gltf;
        type Settings = GltfLoaderSettings;
        type Error = GltfError;
        async fn load(&self, reader: &mut dyn Reader, settings: &GltfLoaderSettings, load_context: &mut LoadContext<'_>) -> Result<Gltf, GltfError> {
            let gltf = self.gltf.load(reader, settings, load_context).await?;
            let mut taken: [Option<Handle<Image>>; 2] = [None, None];
            for (i, slot) in taken.iter_mut().enumerate() {
                let label = GltfAssetLabel::Texture(i).to_string();
                *slot = load_context.has_labeled_asset(label.clone()).then(|| load_context.get_label_handle::<Image>(label));
            }
            *self.kept.lock().expect("the test's own lock is never poisoned") = taken;
            Ok(gltf)
        }
        fn extensions(&self) -> &[&str] {
            &["glb"]
        }
    }

    /// An app with Bevy's own glTF reader and asset server and the game's own systems (`images` in Update, `arrived_with_chain` in
    /// PostUpdate after Bevy sends the asset events, as main.rs adds them), and `tree.glb` written by the importer's own writer
    /// (gf2glb.GLB, run here through tools/letsgo/test_mips.py: a 48 x 20 cut-out leaf and a 16 x 4 ramp of a tree material; no
    /// picture file is committed, the push guard keeps every .glb out). `how` is test_mips.py's mode: `--write` as the importers
    /// write now, `--write-old` as they wrote before this row (PNG pictures, no chain, no clamp in the file). The file is asked for
    /// once, as the game asks for a model's (two labels asked for before the first read lands would read it twice, bevy_asset 0.17.3
    /// server/mod.rs:750-763), through `KeepingGltfLoader`, which holds both pictures from inside that read, and the test looks in the
    /// frame it lands. Returns the app, its folder, the file (held: Bevy reloads only a file that is loaded) and the leaf and the ramp.
    /// Frames are run until `done`: the wait is for the thing itself (an asset read by another thread), however long a loaded PC takes; the
    /// minutes are only there so that a picture that never comes fails instead of hanging.
    fn until(app: &mut App, mut done: impl FnMut(&mut App) -> bool) -> bool {
        let started = std::time::Instant::now();
        while started.elapsed() < std::time::Duration::from_secs(180) {
            if done(app) { return true; }
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        done(app)
    }

    fn tree_app(how: &str, images_on: bool) -> (App, firered_native_prototype::TestPath, Handle<Gltf>, Handle<Image>, Handle<Image>) {
        // One folder for each test (two tests read the same kind of file at once and each removes its folder at its end).
        let who: String = std::thread::current().name().unwrap_or("main").chars().filter(|c| c.is_ascii_alphanumeric()).rev().take(40).collect();
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-mips-pictures-{}-{}-{}", firered_native_prototype::test_run_id(), how.trim_start_matches('-'), who));
        std::fs::create_dir_all(&dir).expect("the test makes its own folder");
        // The importer's Python (CI installs numpy and pillow for tools/letsgo's tests before the game's).
        let made = std::process::Command::new("python")
            .args(["-I", "tools/letsgo/test_mips.py", how])
            .arg(dir.join("tree.glb"))
            .current_dir(firered_native_prototype::PROJECT_ROOT)
            .output()
            .expect("python runs the importer's writer");
        assert!(made.status.success(), "the importer's writer made the file: {}", String::from_utf8_lossy(&made.stderr));
        let kept = Kept::default();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }))
            .init_asset::<Image>()
            .init_asset::<Gltf>()
            .init_asset::<bevy::gltf::GltfNode>()
            .init_asset::<bevy::gltf::GltfPrimitive>()
            .init_asset::<bevy::gltf::GltfMesh>()
            .init_asset::<bevy::gltf::GltfSkin>()
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Scene>()
            .register_asset_loader(KeepingGltfLoader {
                gltf: GltfLoader {
                    supported_compressed_formats: bevy::image::CompressedImageFormats::NONE,
                    custom_vertex_attributes: default(),
                    // The game's: ImagePlugin::default_nearest (main.rs).
                    default_sampler: Arc::new(Mutex::new(ImageSamplerDescriptor::nearest())),
                    default_use_model_forward_direction: false,
                },
                kept: kept.clone(),
            })
            .init_resource::<LgImages>()
            .init_resource::<MipWork>()
            .init_resource::<Sent>()
            .init_resource::<Bare>()
            .insert_resource(ImagesOn(images_on))
            .add_systems(Update, images.run_if(|on: Res<ImagesOn>| on.0))
            .add_systems(PostUpdate, arrived_with_chain.after(AssetEventSystems))
            .add_systems(Last, record);
        let server = app.world().resource::<AssetServer>().clone();
        let file: Handle<Gltf> = server.load("tree.glb");
        // The file's read ends by itself: loaded or failed.
        while matches!(server.load_state(&file), LoadState::NotLoaded | LoadState::Loading) {
            app.update();
        }
        assert!(matches!(server.load_state(&file), LoadState::Loaded), "the file loads: {:?}", server.load_state(&file));
        // Its pictures, held from inside its one read (both are pictures of the file: the read made a handle for each label).
        let [leaf, ramp] = kept.lock().expect("the test's own lock is never poisoned").clone();
        let leaf = leaf.expect("the read made the file's picture 0, the leaf");
        let ramp = ramp.expect("the read made the file's picture 1, the ramp");
        assert!(matches!(server.load_state(&leaf), LoadState::Loaded), "the leaf loads: {:?}", server.load_state(&leaf));
        assert!(matches!(server.load_state(&ramp), LoadState::Loaded), "the ramp loads: {:?}", server.load_state(&ramp));
        (app, dir, file, leaf, ramp)
    }

    #[test]
    fn a_picture_the_chain_is_built_for_has_its_pixels_when_the_render_world_first_takes_it() {
        // BUG-b68869bf: the render world clones a picture at the end of the frame its `Added` is sent. `images` took the pixels of one
        // without a chain on `LoadedWithDependencies`, sent earlier in that same frame: the card got an empty picture, drawn black.
        let (mut app, _dir, _file, leaf, _ramp) = tree_app("--write-old", true);
        for _ in 0..3 {
            app.update();
        }
        assert!(app.world().resource::<Sent>().0.iter().any(|e| matches!(e, AssetEvent::Added { id } if *id == leaf.id())), "the leaf was announced");
        assert!(app.world().resource::<Bare>().0.is_empty(), "pictures announced with no pixels: {:?}", app.world().resource::<Bare>().0);
    }

    /// share-black-rooms: a material made before its picture's chain is built is marked changed in the frame after the chain is given back, so that
    /// it is bound to the picture the card then holds. One that holds no such picture is left alone.
    #[test]
    fn a_material_is_marked_changed_when_its_picture_gets_its_chain() {
        let (mut app, dir, _file, leaf, _ramp) = tree_app("--write-old", false);
        // (the chain starts only once the material is held: with it on from the start the chain could come back while the file was
        // still being read, and the mark then fell in the first frame watched, red on a loaded machine)
        let (held, other) = {
            let mut materials = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
            (materials.add(StandardMaterial { base_color_texture: Some(leaf.clone()), ..default() }), materials.add(StandardMaterial::default()))
        };
        app.world_mut().resource_mut::<LgImages>().seen.insert(leaf.id());
        app.insert_resource(ImagesOn(true));
        // Every frame from the switch on is watched: a fast worker gives the chain back in the frame `images` starts it, and an
        // unwatched first frame then showed the chain and the mark together (red on a loaded machine). The wait is by state, not by
        // clock: while the leaf has no chain `images` must still hold the work for it (a worker's thread finishes it in its own time).
        let (mut for_other, mut frames_to_mark) = (false, None);
        loop {
            app.update();
            let chained = app.world().resource::<Assets<Image>>().get(&leaf).is_some_and(|i| i.texture_descriptor.mip_level_count > 1);
            let seen: Vec<AssetEvent<StandardMaterial>> = app.world_mut().resource_mut::<bevy::ecs::message::Messages<AssetEvent<StandardMaterial>>>().drain().collect();
            let for_held = seen.iter().any(|e| *e == AssetEvent::Modified { id: held.id() });
            for_other |= seen.iter().any(|e| *e == AssetEvent::Modified { id: other.id() });
            if let Some(frames) = frames_to_mark.as_mut() {
                *frames += 1;
                assert!(for_held, "the material that holds the leaf is marked changed in the frame after the leaf has its chain");
                break;
            }
            assert!(!for_held, "not in the frame the chain is given back, nor before it: the card may not hold it yet");
            if chained {
                frames_to_mark = Some(0);
            } else {
                assert!(app.world().resource::<MipWork>().0 > 0, "images holds no chain to build while the leaf has none");
                std::thread::yield_now();
            }
        }
        assert_eq!(frames_to_mark, Some(1), "it was marked for the chain, which the leaf has");
        assert!(!for_other, "a material with no picture is not");
        drop(app);
        let _ = std::fs::remove_dir_all(&*dir);
    }

    /// Row scenery-textures-decoded: a picture written by the importers now arrives with its chain. In the frame it arrives it is
    /// RENDER_WORLD only (the usage Bevy's extraction moves out of the main world, bevy_render 0.17.3 render_asset.rs:285-290; this app has
    /// no render world, so the test reads the usage), it was announced once (Added, never Modified: the render world takes it once), its
    /// chain is the game's own `build_mips` of its level 0, its filtering is the chain's (the ramp clamped by its file), and the CPU mip
    /// queue never takes it. Then the file is read again (`AssetServer::reload`) twice: with the first copies still in the main world (each
    /// fresh copy a `Modified`) and with them taken out first, as the game's extraction takes them (each fresh copy an `Added`); either
    /// way each fresh copy (both worlds' usage, the file's own sampler again) is RENDER_WORLD only with the chain's filtering, the ramp
    /// clamped, by the end of the frame it arrives.
    #[test]
    fn a_picture_that_comes_with_its_chain_is_the_render_worlds_alone_the_frame_it_arrives() {
        let (mut app, dir, file, leaf, ramp) = tree_app("--write", true);
        {
            let images = app.world().resource::<Assets<Image>>();
            let picture = images.get(&leaf).expect("the leaf is in the main world until the render world takes it");
            assert_eq!(picture.asset_usage, RenderAssetUsages::RENDER_WORLD, "the frame it arrives, the leaf is the render world's alone");
            let size = picture.texture_descriptor.size;
            assert_eq!((size.width, size.height, picture.texture_descriptor.mip_level_count), (48, 20, 6));
            let data = picture.data.clone().expect("the leaf's pixels came with it");
            let (chain, levels) = build_mips(data[..48 * 20 * 4].to_vec(), 48, 20);
            assert_eq!(levels, 6, "the game's chain of a 48 x 20 picture");
            assert!(chain == data, "the file's chain is the one the game's build_mips makes from its level 0");
            let ImageSampler::Descriptor(d) = &picture.sampler else { panic!("the leaf has its own sampler") };
            assert_eq!((d.mag_filter, d.min_filter, d.mipmap_filter, d.anisotropy_clamp), (ImageFilterMode::Linear, ImageFilterMode::Linear, ImageFilterMode::Linear, 8));
            assert_eq!((d.address_mode_u, d.address_mode_v), (ImageAddressMode::Repeat, ImageAddressMode::Repeat));
            let ramp_picture = images.get(&ramp).expect("the ramp is in the main world until the render world takes it");
            assert_eq!(ramp_picture.asset_usage, RenderAssetUsages::RENDER_WORLD, "the frame it arrives, the ramp is the render world's alone");
            let ImageSampler::Descriptor(r) = &ramp_picture.sampler else { panic!("the ramp has its own sampler") };
            assert_eq!((r.address_mode_u, r.address_mode_v, r.anisotropy_clamp), (ImageAddressMode::ClampToEdge, ImageAddressMode::ClampToEdge, 8));
        }
        let sent = &app.world().resource::<Sent>().0;
        for (name, id) in [("leaf", leaf.id()), ("ramp", ramp.id())] {
            assert_eq!(sent.iter().filter(|e| matches!(e, AssetEvent::Added { id: i } if *i == id)).count(), 1, "the {name} is announced once");
            assert!(!sent.iter().any(|e| matches!(e, AssetEvent::Modified { id: i } if *i == id)), "the {name} is never changed after it arrives");
        }
        // The CPU mip queue: it reads the arrival in the next frame and takes nothing.
        app.update();
        assert_eq!(app.world().resource::<MipWork>().0, 0, "no picture waits for a chain");
        let lg = app.world().resource::<LgImages>();
        assert!(lg.gpu.contains(&leaf.id()) && lg.gpu.contains(&ramp.id()));
        // The file read again, both ways its fresh copies arrive. Each read ends by itself: with a fresh copy of both pictures, or with the
        // file failed. (1) The first copies still in the main world (this app has no render world to take them): each fresh copy is a
        // `Modified`. (2) As in the game, the first copies taken out of the main world first, as Bevy's extraction takes a picture that is
        // the render world's alone (`Assets::remove`, bevy_render 0.17.3 render_asset.rs:285-290): each fresh copy is an `Added`.
        let server = app.world().resource::<AssetServer>().clone();
        for (how, gone_first) in [("Modified", false), ("Added", true)] {
            if gone_first {
                let mut images = app.world_mut().resource_mut::<Assets<Image>>();
                assert!(images.remove(&leaf).is_some() && images.remove(&ramp).is_some(), "the first copies were in the main world to take");
            }
            app.world_mut().resource_mut::<Sent>().0.clear();
            server.reload("tree.glb");
            let arrived = |app: &App, id: AssetId<Image>| {
                app.world().resource::<Sent>().0.iter().any(|e| match e {
                    AssetEvent::Modified { id: i } => !gone_first && *i == id,
                    AssetEvent::Added { id: i } => gone_first && *i == id,
                    _ => false,
                })
            };
            while !(arrived(&app, leaf.id()) && arrived(&app, ramp.id())) && !matches!(server.load_state(&file), LoadState::Failed(_)) {
                app.update();
            }
            let images = app.world().resource::<Assets<Image>>();
            for (name, h) in [("leaf", &leaf), ("ramp", &ramp)] {
                assert!(arrived(&app, h.id()), "the second read's {name} arrived as an {how}");
                let again = images.get(h).expect("the fresh copy is in the main world until the render world takes it");
                assert_eq!(again.asset_usage, RenderAssetUsages::RENDER_WORLD, "the second read's {name} ({how}) is the render world's alone");
                assert!(matches!(&again.sampler, ImageSampler::Descriptor(d) if d.anisotropy_clamp == 8), "the second read's {name} ({how}) has the chain's filtering");
            }
            let ImageSampler::Descriptor(r) = &images.get(&ramp).expect("the ramp").sampler else { panic!("the ramp has its chain's sampler") };
            assert_eq!((r.address_mode_u, r.address_mode_v), (ImageAddressMode::ClampToEdge, ImageAddressMode::ClampToEdge), "the second read's ramp ({how}) is clamped by its file");
        }
        app.update();
        assert_eq!(app.world().resource::<MipWork>().0, 0, "no picture waits for a chain");
        std::fs::remove_dir_all(&dir).expect("the test removes its own folder");
    }

    /// A picture waiting in the queue when its `Removed` arrives, whose fresh copy comes with its chain, is not mipped: the queue and the
    /// builders forget the id, and what is started from a stale entry is checked against the picture that is there now.
    #[test]
    fn a_queued_picture_taken_out_and_read_again_with_its_chain_is_not_mipped_twice() {
        let id: AssetId<Image> = AssetId::Uuid { uuid: bevy::asset::uuid::Uuid::from_u128(0x867) };
        let other: AssetId<Image> = AssetId::Uuid { uuid: bevy::asset::uuid::Uuid::from_u128(0x868) };
        let mut lg = LgImages::default();
        let mut queued: std::collections::VecDeque<AssetId<Image>> = [other, id].into();
        let mut jobs: Vec<MipJob> = Vec::new();
        lg.done.insert(id);
        lg.from_file.insert(id);
        forget_removed(id, &mut lg, &mut queued, &mut jobs);
        assert_eq!(queued.iter().copied().collect::<Vec<_>>(), vec![other], "the removed picture no longer waits");
        assert!(!lg.done.contains(&id) && !lg.from_file.contains(&id));
        // The fresh copy with its chain (what a file written with #793's recipe gives), under the same id, is not a picture to mip.
        let mut fresh = Image::new_fill(
            bevy::render::render_resource::Extent3d { width: 8, height: 8, depth_or_array_layers: 1 },
            bevy::render::render_resource::TextureDimension::D2,
            &[1, 2, 3, 255],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        assert!(to_mip(&fresh), "a one-level picture is to be mipped");
        fresh.texture_descriptor.mip_level_count = 4;
        assert!(!to_mip(&fresh), "a picture that has its chain is not");
    }

    /// Row find-old-glb-reread-stays-in-main-world: a .glb written before its pictures carried their chains, whose pictures were mipped by
    /// `images` and made GPU-only (and so taken out of the main world by the render world's extraction), is read again (a reload, Bevy's
    /// double read, `hold_textures`' second read): the fresh copy has one level again and the same id. It is mipped, clamped (the ramp,
    /// registered) and made GPU-only again, not left in the main world at full size because `done` still held the id.
    #[test]
    fn an_old_picture_read_again_after_its_extraction_is_mipped_and_made_gpu_only_again() {
        let (mut app, dir, file, leaf, ramp) = tree_app("--write-old", true);
        {
            // The ramp is held by a material (seen) and clamps, as `register` says for a field material's texture.
            let mut lg = app.world_mut().resource_mut::<LgImages>();
            lg.seen.insert(leaf.id());
            lg.seen.insert(ramp.id());
            lg.clamp.insert(ramp.id());
        }
        let ids = [leaf.id(), ramp.id()];
        let settled = |app: &App| {
            let lg = app.world().resource::<LgImages>();
            ids.iter().all(|id| lg.done.contains(id) && lg.gpu.contains(id))
        };
        until(&mut app, |app| settled(app));
        assert!(settled(&app), "the first read's pictures were mipped and made GPU-only");
        // The render world's extraction takes the GPU-only copies out of the main world (Assets::remove): a Removed each.
        {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            assert!(images.remove(&leaf).is_some() && images.remove(&ramp).is_some(), "the first copies were in the main world to take");
        }
        app.update();
        app.update();
        {
            let lg = app.world().resource::<LgImages>();
            assert!(ids.iter().all(|id| !lg.done.contains(id) && !lg.gpu.contains(id) && !lg.clamped.contains(id)), "what was done for a picture is forgotten with it");
        }
        // The file read again: each fresh copy is a one-level Added of the same id.
        let server = app.world().resource::<AssetServer>().clone();
        app.world_mut().resource_mut::<Sent>().0.clear();
        server.reload("tree.glb");
        let arrived = |app: &App, id: AssetId<Image>| app.world().resource::<Sent>().0.iter().any(|e| matches!(e, AssetEvent::Added { id: i } if *i == id));
        until(&mut app, |app| arrived(app, leaf.id()) && arrived(app, ramp.id()));
        assert!(arrived(&app, leaf.id()) && arrived(&app, ramp.id()), "both pictures arrived again: {:?}", server.load_state(&file));
        until(&mut app, |app| settled(app));
        assert!(settled(&app), "the second read's pictures were mipped and made GPU-only again");
        let images = app.world().resource::<Assets<Image>>();
        for (name, h) in [("leaf", &leaf), ("ramp", &ramp)] {
            let again = images.get(h).expect("the fresh copy is in the main world until the render world takes it");
            assert!(again.texture_descriptor.mip_level_count > 1, "the second read's {name} has its chain");
            assert_eq!(again.asset_usage, RenderAssetUsages::RENDER_WORLD, "the second read's {name} is the render world's alone, not left in the main world");
        }
        let ImageSampler::Descriptor(r) = &images.get(&ramp).expect("the ramp").sampler else { panic!("the ramp has its chain's sampler") };
        assert_eq!((r.address_mode_u, r.address_mode_v), (ImageAddressMode::ClampToEdge, ImageAddressMode::ClampToEdge), "the second read's ramp is clamped");
        std::fs::remove_dir_all(&dir).expect("the test removes its own folder");
    }

    /// A .glb written before this row (PNG pictures, one level, no clamp in the file) still goes through `images`: its chains are built on
    /// the CPU and given back (a `Modified`, which `arrived_with_chain` leaves alone: the chain did not come in the file), so a picture
    /// no material holds yet keeps both worlds' usage, and a light ramp a material takes after its chain came back is clamped then, and
    /// only then made GPU-only.
    #[test]
    fn a_picture_written_before_its_chain_is_mipped_by_images_and_clamped_when_registered_late() {
        // `images` does not run while the file loads: it builds chains on the task pool, and a fast pool would give one back before the
        // assertion below (CI run 48430726079: six levels). The test starts it after the assertion, handing it the events of the file's
        // two pictures the app already sent (a system that starts late would have lost them), so the order is the test's own.
        let (mut app, dir, _file, leaf, ramp) = tree_app("--write-old", false);
        assert_eq!(app.world().resource::<Assets<Image>>().get(&leaf).expect("the leaf arrived").texture_descriptor.mip_level_count, 1);
        let arrived: Vec<AssetEvent<Image>> = app.world().resource::<Sent>().0.iter()
            .filter(|e| matches!(e, AssetEvent::Added { id } | AssetEvent::LoadedWithDependencies { id } if *id == leaf.id() || *id == ramp.id())).cloned().collect();
        assert!(!arrived.is_empty(), "the file's pictures were announced");
        for e in arrived {
            app.world_mut().write_message(e);
        }
        app.world_mut().resource_mut::<ImagesOn>().0 = true;
        // The chains are built on the task pool and given back by `images`: this ends once both are given back, or stops by name the
        // first frame `images` holds no work while one is not back.
        let back = |app: &App| {
            let lg = app.world().resource::<LgImages>();
            lg.done.contains(&leaf.id()) && lg.done.contains(&ramp.id())
        };
        app.update();
        while !back(&app) {
            assert!(app.world().resource::<MipWork>().0 > 0, "images holds no chain to build while a picture of the file has none");
            app.update();
        }
        {
            let images = app.world().resource::<Assets<Image>>();
            let lg = app.world().resource::<LgImages>();
            for (name, h) in [("leaf", &leaf), ("ramp", &ramp)] {
                let picture = images.get(h).expect("the picture is in the main world");
                assert!(picture.texture_descriptor.mip_level_count > 1, "the {name}'s chain was built");
                assert_eq!(picture.asset_usage, RenderAssetUsages::default(), "no material holds the {name}: it keeps both worlds' usage");
                assert!(!lg.from_file.contains(&h.id()) && !lg.gpu.contains(&h.id()), "the {name}'s chain did not come in its file");
            }
            let ImageSampler::Descriptor(r) = &images.get(&ramp).expect("the ramp").sampler else { panic!("the ramp has its chain's sampler") };
            assert_eq!(r.address_mode_u, ImageAddressMode::Repeat, "the ramp is not clamped before it is registered");
        }
        // A material takes the ramp after its chain came back, as `register` does for the textures a field material names: held (`seen`)
        // and to be clamped. In the next frame `images` clamps it and then, its clamp settled, makes it GPU-only.
        {
            let mut lg = app.world_mut().resource_mut::<LgImages>();
            lg.seen.insert(ramp.id());
            lg.clamp.insert(ramp.id());
        }
        app.update();
        let images = app.world().resource::<Assets<Image>>();
        let late = images.get(&ramp).expect("the ramp");
        let ImageSampler::Descriptor(r) = &late.sampler else { panic!("the ramp has its chain's sampler") };
        assert_eq!((r.address_mode_u, r.address_mode_v), (ImageAddressMode::ClampToEdge, ImageAddressMode::ClampToEdge), "the ramp is clamped once registered");
        assert_eq!(late.asset_usage, RenderAssetUsages::RENDER_WORLD, "held and clamped, the ramp is the render world's alone");
        assert_eq!(images.get(&leaf).expect("the leaf").asset_usage, RenderAssetUsages::default(), "the leaf, held by nothing, keeps both worlds' usage");
        std::fs::remove_dir_all(&dir).expect("the test removes its own folder");
    }

    /// The order the flaky test above depended on, made by hand: `images` has already given a chainless picture its chain (done, many levels, both
    /// worlds' usage) when `arrived_with_chain` reads the picture's `Added`: that is no chain that came in the file, so it is left alone.
    #[test]
    fn a_picture_images_already_mipped_is_not_taken_for_one_whose_chain_came_in_its_file() {
        let (mut app, dir, _file, leaf, _ramp) = tree_app("--write-old", false);
        {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            let picture = images.get_mut_untracked(&leaf).expect("the leaf arrived");
            picture.texture_descriptor.mip_level_count = 6;
        }
        app.world_mut().resource_mut::<LgImages>().done.insert(leaf.id());
        app.world_mut().write_message(AssetEvent::Added { id: leaf.id() });
        app.update();
        let lg = app.world().resource::<LgImages>();
        assert!(!lg.from_file.contains(&leaf.id()) && !lg.gpu.contains(&leaf.id()), "a chain `images` built is not one that came in the file");
        let picture = app.world().resource::<Assets<Image>>().get(&leaf).expect("the leaf");
        assert_eq!(picture.asset_usage, RenderAssetUsages::default(), "it keeps both worlds' usage: no material holds it");
        std::fs::remove_dir_all(&dir).expect("the test removes its own folder");
    }

    /// S3: water (the sheet and its foam) takes no hard shadow; everything else keeps taking it.
    #[test]
    fn water_and_its_foam_take_no_shadows_and_other_kinds_do() {
        use super::{receives_shadows, whole_water, KIND_WATER, KIND_WAVE};
        use bevy::prelude::AlphaMode;
        assert_eq!(whole_water(KIND_WATER, AlphaMode::Mask(0.5)), AlphaMode::Blend, "the sea is drawn whole, not cut into holes");
        assert!(!receives_shadows(KIND_WATER) && !receives_shadows(KIND_WAVE));
        for kind in [0u32, 1, 2, 3, 4, 7, 8, 10] {
            assert!(receives_shadows(kind), "kind {kind} keeps its shadows");
        }
    }
}

#[cfg(test)]
mod side_uv_tests {
    use super::{side_uv_from_second_set, wants_side_uv};

    fn lg(side: u64) -> serde_json::Value {
        serde_json::json!({"kind": 1, "side_uv": side})
    }

    /// kanto-cliff-uv: only a material the importer marked `side_uv` 1 and named `cliff...` is drawn from the side set; rock, ground and an unmarked cliff are not.
    #[test]
    fn only_a_marked_cliff_material_takes_the_side_set() {
        assert!(wants_side_uv(&lg(1), Some("cliff01_com_grass01_com")));
        assert!(!wants_side_uv(&lg(0), Some("cliff01_com_grass01_com")), "a cliff not marked keeps set 0");
        assert!(!wants_side_uv(&lg(1), Some("rock01_com_soil01_com")), "a marked rock is not a cliff");
        assert!(!wants_side_uv(&lg(1), Some("grass01_com_soil01_com")));
        assert!(!wants_side_uv(&lg(1), None));
    }

    /// A wall facing +z (a side) takes (u1, 1 - v1); a floor triangle (a top) keeps set 0; a vertex a side and a top both use keeps set 0 too.
    #[test]
    fn a_side_face_reads_the_second_set_and_a_top_keeps_the_first() {
        let pos = vec![
            [0., 0., 0.], [1., 0., 0.], [0., 1., 0.],      // 0..2: a wall in the plane z=0 (normal along z)
            [5., 0., 0.], [6., 0., 0.], [5., 0., 1.],      // 3..5: a floor (normal up)
            [9., 0., 0.], [10., 0., 0.], [9., 1., 0.], [9., 0., 1.],   // 6..9: 6 is shared by a wall (6,7,8) and a floor (6,9,7)
        ];
        let uv0: Vec<[f32; 2]> = (0..pos.len()).map(|i| [i as f32 * 0.01, 0.9]).collect();
        let uv1: Vec<[f32; 2]> = (0..pos.len()).map(|i| [0.5 * i as f32, 0.25]).collect();
        let idx = [0, 1, 2, 3, 5, 4, 6, 7, 8, 6, 9, 7];
        let out = side_uv_from_second_set(&pos, &uv0, &uv1, &idx);
        assert_eq!(out.len(), uv0.len());
        for i in 0..3 {
            assert_eq!(out[i], [0.5 * i as f32, 0.75], "the wall's vertex {i}: (u1, 1 - v1)");
        }
        for i in 3..6 {
            assert_eq!(out[i], uv0[i], "the floor's vertex {i} keeps set 0");
        }
        assert_eq!(out[6], uv0[6], "a vertex a top also uses keeps set 0");
        assert_eq!(out[7], uv0[7], "the other floor/wall shared vertex keeps set 0");
        assert_eq!(out[8], [0.5 * 8., 0.75], "the wall's own vertex takes the side set");
    }

    /// Doing it twice on the same two sets gives the same result (a mesh two entities draw is not turned twice).
    #[test]
    fn the_side_picture_is_the_same_when_done_again() {
        let pos = vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
        let uv0 = vec![[0.1, 0.1], [0.2, 0.1], [0.1, 0.2]];
        let uv1 = vec![[0.0, 0.0], [0.5, 0.0], [0.0, 1.0]];
        let once = side_uv_from_second_set(&pos, &uv0, &uv1, &[0, 1, 2]);
        let twice = side_uv_from_second_set(&pos, &once, &uv1, &[0, 1, 2]);
        assert_eq!(once, twice);
        assert_eq!(once[2], [0.0, 0.0]);
    }
}

#[cfg(test)]
mod plain_tree_tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues as V};

    fn coloured() -> Mesh {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]]);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 0., 1.]; 3]);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.], [1., 0.], [0., 1.]]);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.1, 0.], [0.2, 0.5], [0.3, 1.]]);
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1., 1., 1., 1.], [0., 0., 0., 1.], [0., 0., 0., 0.]]);
        m.insert_indices(Indices::U32(vec![0, 1, 2]));
        m
    }

    fn lg(shader: &str) -> serde_json::Value {
        serde_json::json!({"shader": shader})
    }

    /// A broadleaf tree takes neither colour nor alpha from its vertices; everything else of the mesh stays; doing it again writes nothing.
    #[test]
    fn a_broadleaf_tree_takes_nothing_from_its_vertex_colours() {
        let mut m = coloured();
        let before = coloured();
        assert!(plain_vertices(&mut m), "there were colours to take off");
        assert!(m.attribute(Mesh::ATTRIBUTE_COLOR).is_none());
        for a in [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_NORMAL, Mesh::ATTRIBUTE_UV_0, Mesh::ATTRIBUTE_UV_1] {
            assert_eq!(format!("{:?}", m.attribute(a.id)), format!("{:?}", before.attribute(a.id)), "{} is as it was", a.name);
        }
        assert!(matches!(m.indices(), Some(Indices::U32(v)) if v == &[0, 1, 2]));
        assert!(!plain_vertices(&mut m), "a second call finds none");
        for yes in ["FieldTreeShader04", "FieldTreeShader05"] {
            assert!(wants_plain_vertices(&lg(yes)), "{yes}");
        }
        for no in ["FieldTreeShader02", "FieldTreeShader01", "FieldObjectShader", "FieldGrassShader04"] {
            assert!(!wants_plain_vertices(&lg(no)), "{no}");
        }
    }

    fn extras(shader: &str, tex1: Option<&str>) -> GltfMaterialExtras {
        let mut j = serde_json::json!({"lg": {"shader": shader}});
        if let Some(t) = tex1 {
            j["lg"]["tex1"] = t.into();
        }
        GltfMaterialExtras { value: j.to_string() }
    }

    #[test]
    fn a_pane_is_drawn_by_lets_gos_glass_program() {
        let (one, two) = ([0.627f32, 0.793, 1.0], [0.373f32, 0.774, 1.0]);
        let top: [f32; 3] = std::array::from_fn(|i| one[i] - two[i]);
        let of = |v: f32, ndv: f32, x: f32| super::glass(two, v, ndv, x, top, [0.494, 1., 1.]);
        let near = |got: [f32; 3], want: [f32; 3]| assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 2e-3), "{got:?}, want {want:?}");
        near(of(1., 1., 0.), two);
        near(of(0., 1., 0.), one);
        near(of(0.5, 1., 0.), [0.5, 0.7835, 1.0]);
        near(of(1., 0.25, 0.), two.map(|c| c + 0.506));
        near(of(1., 1., 0.3), two.map(|c| c + 0.2955));
        near(of(1., 1., -0.3), two);
    }

    #[test]
    fn a_pane_takes_its_own_path_in_the_shader() {
        let said = serde_json::json!({"lg": {"shader": "FieldWindowShader"}, "lg_world": {"colors": {"Color01": [0.627, 0.793, 1.0], "Color02": [0.373, 0.774, 1.0]},
            "values": {"Min": 0.494, "Max": 1.0, "Intensity": 1.0}}});
        let (top, edge) = super::pane(&said).expect("a pane");
        assert!((top[0] - 0.254).abs() < 1e-3 && edge == [0.494, 1., 1.], "{top:?} {edge:?}");
        assert_eq!(super::pane(&serde_json::json!({"lg": {"shader": "FieldDefaultShader"}})), None);
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains("} else if (lg.glass_top.w > 0.5) {\n        out.color = vec4<f32>(window_shading(in, pbr_input)"), "not apply_pbr_lighting");
        assert!(shader.contains("&& lg.glass_top.w < 0.5) {"), "the general edge light adds nothing to glass");
    }

    #[test]
    fn a_face_turned_from_lets_gos_way_takes_its_auto_shadow() {
        use super::auto_shade;
        let at = |n: [f32; 3]| auto_shade(n, 0., 1., 1.);
        for (normal, want) in [([0., 1., 0.], 0.), ([0., 0., 1.], 0.), ([-1., 0., 0.], 0.), ([1., 0., 0.], 1.), ([0., 0., -1.], 1.), ([0., -1., 0.], 1.), ([0.6, 0.8, 0.], 0.8), ([0.5, 0.7071, 0.5], 0.2929)] {
            assert!((at(normal) - want).abs() < 1e-3, "{normal:?}: {}", at(normal));
        }
        assert_eq!(auto_shade([0.5, 0.7071, 0.5], 0.3, 1., 1.), 0., "Viridian Gym's roof starts later");
        assert!((auto_shade([0.6, 0.8, 0.], 0.3, 1., 1.) - 0.714).abs() < 1e-3);
        assert_eq!(auto_shade([1., 0., 0.], 0., 1., 0.5), 0.5);
        let roof = [0.361f32, 0.434, 0.445].map(|c| 1. + (c - 1.) * at([0.6, 0.8, 0.]));
        assert!(roof.iter().zip([0.489, 0.547, 0.556]).all(|(g, w)| (g - w).abs() < 2e-3), "{roof:?}");
    }

    #[test]
    fn auto_shadow_is_read_from_the_file_and_drawn_under_an_open_sky_only() {
        let said = |own: serde_json::Value, shared: bool| serde_json::json!({"lg_world": {"switches": own, "common": {"switches": {"AutoShadow": shared}},
            "values": {"Shadow_Min": 0, "Shadow_Max": 1.0, "Shadow_Strangth": 1.0}, "colors": {"ShadowColor": [0.361, 0.434, 0.445]}}});
        assert_eq!(super::auto_shadow(&said(serde_json::json!({}), true)), Some(([0.361, 0.434, 0.445], [0., 1., 1.])));
        assert_eq!(super::auto_shadow(&said(serde_json::json!({"AutoShadow": false}), true)), None, "its own switch wins");
        assert_eq!(super::auto_shadow(&said(serde_json::json!({}), false)), None);
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let body = shader.split("fn object_shading(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(body.contains("if (fade_data.f.x < 1.0) {\n        col = col * mix(vec3<f32>(1.0), lg.auto_colour.rgb, auto_shade(normalize(in.world_normal)));"), "{body}");
    }

    /// The ship's own two colours: a face turned from both lights takes one of them, not their product.
    #[test]
    fn a_face_auto_shadow_has_taken_is_not_shaded_a_second_time() {
        let (auto, shadow) = ([0.2345, 0.3613, 0.3916], [0.1754, 0.2702, 0.2929]);
        assert!(super::one_shade(auto, 1., shadow, 0.).iter().zip(auto).all(|(a, b)| (a - b).abs() < 1e-6), "shaded by both: once");
        assert_eq!(super::one_shade(auto, 0., shadow, 0.), shadow, "in a cast shadow only: the light's shade as before");
        assert!(super::one_shade(auto, 1., shadow, 1.).iter().zip(auto).all(|(a, b)| (a - b).abs() < 1e-6));
        assert_eq!(super::one_shade(auto, 0., shadow, 1.), [1.; 3]);
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let body = shader.split("fn object_shading(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(body.contains("mix(lg.shadow.rgb, vec3<f32>(1.0), max(object_lit(l), taken))"), "{body}");
    }

    /// Let's Go's own program for FieldTreeShader02, with the files' own numbers (a flower bush, a route's fir, Pewter's fir).
    #[test]
    fn a_conifer_is_drawn_by_lets_gos_program() {
        let near = |got: [f32; 3], want: [f32; 3]| assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 2e-3), "{got:?}, want {want:?}");
        let flower = super::Conifer { green: [1.; 3], shade: [0.235, 0.362, 0.392], rim_colour: [0.234, 0.425, 0.], light: [0.046, 0.379, 0.184], rim_two: [0.; 3], rim: [0., 1., 0.] };
        let leaf = [0., 0.35, 0.15];
        near(super::conifer(leaf, 0., [1.; 4], &flower, 1., 0., 0.), [0., 0.127, 0.059]);      // in shade it is a dark leaf, never white
        near(super::conifer(leaf, 0., [1., 1., 1., 0.], &flower, 1., 0., 1.), [1.; 3]);      // the stamens
        near(super::conifer(leaf, 0., [1., 1., 1., 0.5], &flower, 1., 0., 1.), [0.5, 0.675, 0.575]);
        let route = super::Conifer { green: [0.022, 0.113, 0.053], shade: [0.123, 0.264, 0.286], rim_colour: [0.56, 6.90, 1.99], light: [0.0877, 0.3662, 0.0900], rim_two: [0.; 3], rim: [0.3448, 0.9074, 0.2469] };
        let body = [0.02, 0.07, 0.04];
        near(super::conifer(body, 1., [1.; 4], &route, 0., 0., 1.), [0.158, 1.773, 0.530]);      // edge on, at a tip
        near(super::conifer(body, 1., [1.; 4], &route, 1., 1., 1.), [0.1077, 0.4362, 0.1300]);      // face on, where the light table says
        near(super::conifer(body, 0., [1.; 4], &route, 0., 1., 1.), body);      // nothing is added without the mask
        near(super::conifer(body, 0., [1.; 4], &route, 1., 0., 0.), [0.02 * 0.123, 0.07 * 0.264, 0.04 * 0.286]);      // and shade is Shadow_Color, not GreenColor
    }

    #[test]
    fn a_conifers_colours_reach_its_program_and_its_shade_is_no_longer_green_color() {
        let said = |shader: &str| serde_json::json!({"lg": {"shader": shader}, "lg_world": {"colors": {"GreenColor": [0.022, 0.113, 0.053], "DirlightColor": [0.3, 0.5, 0.], "rimColor02": [0., 0.1, 0.]}}});
        assert_eq!(super::conifer_colours(&said("FieldTreeShader02")), Some([[0.022, 0.113, 0.053], [0.3, 0.5, 0.], [0., 0.1, 0.]]));
        assert_eq!(super::conifer_colours(&said("FieldTreeShader05")), None, "a broadleaf tree is painted by its ramp");
        assert_eq!(super::conifer_colours(&serde_json::json!({"lg": {"shader": "FieldTreeShader02"}})), None, "a file that says none");
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(!shader.contains("mix(lg.deep.rgb, col, high)"), "GreenColor is no shade");
        let body = shader.split("fn conifer_shading(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(body.contains("textureSampleBias(t1_tex, pbr_bindings::base_color_sampler"), "the mask of the tips, read as the first picture is: {body}");
        assert!(body.contains("mask * (lg.rim_color.rgb * rim + lg.conifer_rim.rgb * rim_two + lg.conifer_light.rgb * table_light)"), "{body}");
        assert!(body.contains("mix(lg.conifer_green.rgb, vertex.rgb * sum, vertex.a) * mix(lg.shadow.rgb, vec3<f32>(1.0), lit)"), "{body}");
        assert!(shader.contains("&& !own_water && lg.conifer_green.w < 0.5"), "the general edge light adds nothing more");
    }

    /// A kit tree (file says 'picture'), a Pallet tree (file says nothing) and a map tree come out the same: no colours; a conifer keeps its own.
    #[test]
    fn a_kit_tree_a_pallet_tree_and_a_map_tree_come_out_the_same() {
        let mut app = App::new();
        #[derive(Resource, Default)]
        struct Edits(usize);
        fn count(mut r: MessageReader<AssetEvent<Mesh>>, mut n: ResMut<Edits>) {
            n.0 += r.read().filter(|e| matches!(e, AssetEvent::Modified { .. })).count();
        }
        app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<Mesh>().init_resource::<Edits>().init_resource::<super::cpu_copies::MeshBounds>().add_systems(Update, (plain_broadleaf_trees, count).chain());
        let (kit, pallet, conifer);
        {
            let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
            kit = meshes.add(coloured());
            pallet = meshes.add(coloured());
            conifer = meshes.add(coloured());
        }
        let mk = |app: &mut App, h: &Handle<Mesh>, e: GltfMaterialExtras| app.world_mut().spawn((Mesh3d(h.clone()), e)).id();
        let ents = [
            mk(&mut app, &kit, extras("FieldTreeShader04", Some("picture"))),
            mk(&mut app, &kit, extras("FieldTreeShader04", Some("picture"))),
            mk(&mut app, &pallet, extras("FieldTreeShader05", None)),
            mk(&mut app, &conifer, extras("FieldTreeShader02", Some("picture"))),
        ];
        app.update();
        {
            let meshes = app.world().resource::<Assets<Mesh>>();
            assert!(meshes.get(&kit).unwrap().attribute(Mesh::ATTRIBUTE_COLOR).is_none());
            assert!(meshes.get(&pallet).unwrap().attribute(Mesh::ATTRIBUTE_COLOR).is_none());
            assert!(matches!(meshes.get(&conifer).unwrap().attribute(Mesh::ATTRIBUTE_COLOR), Some(V::Float32x4(_))), "a conifer keeps its colours");
        }
        for e in ents {
            assert!(app.world().entity(e).contains::<PlainSeen>(), "{e:?} has the marker");
        }
        // Run again: nothing is written (a mesh edited again would send a change event).
        app.update();
        let before = app.world().resource::<Edits>().0;
        assert!(before >= 2, "the first run edited the two broadleaf meshes ({before})");
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Edits>().0, before, "no mesh is written again");
    }
}

#[cfg(test)]
mod picture_turn_tests {
    use super::*;

    const FAMILIES: [(&str, u32); 10] = [
        ("FieldObjectShader", 0), ("FieldObjectShader_Emission", 0), ("FieldObjectShader_room", 0), ("FieldDefaultShader", 0), ("FieldWindowShader", 0),
        ("FieldTreeShader01", KIND_TREE), ("FieldTreeShader02", KIND_TREE), ("FieldTreeShader04", KIND_TREE), ("FieldTreeShader05", KIND_TREE),
        ("FieldGrassShader02", KIND_BLEND2),
    ];

    fn turn_of(shader: &str, kind: u32, name: &str, path: &str, up: &Upright) -> bool {
        picture_turn(shader, kind, name, path, up)
    }

    fn at_quarter(turn: bool) -> Vec2 {
        turned_uv_transform(turn, Affine2::IDENTITY).transform_point2(Vec2::new(0.25, 0.1))
    }

    /// 1. Every plain Let's Go family counts V from the bottom: a scene's material is turned, (0.25, 0.1) is read at (0.25, 0.9).
    #[test]
    fn every_plain_let_s_go_family_is_read_from_the_bottom() {
        for (shader, kind) in FAMILIES {
            let name = if kind == KIND_BLEND2 { "soil12_com|soil12_com__rockmask01_com__mask" } else { "wall01_area02|wall01_area02" };
            let turn = turn_of(shader, kind, name, "letsgo/viridian_5.glb", &Upright::default());
            assert!(turn, "{shader} is turned");
            assert!((at_quarter(turn) - Vec2::new(0.25, 0.9)).length() < 1e-6, "{shader}: {:?}", at_quarter(turn));
        }
    }

    /// 2. A conifer reads its picture from the bottom and still has no ramp (its second picture is a colour picture).
    #[test]
    fn a_conifer_is_read_from_the_bottom_and_still_has_no_ramp() {
        assert!(turn_of("FieldTreeShader02", KIND_TREE, "tree08_01|tree08_01", "letsgo/celadon_3.glb", &Upright::default()));
        assert!(!uses_ramp("FieldTreeShader02"));
        assert!(!uses_ramp("FieldTreeShader01"));
        assert_eq!(tree_bits(KIND_TREE, "FieldTreeShader02", 0b10), 0);
        assert_eq!(tree_bits(KIND_TREE, "FieldTreeShader01", 0b10), 0);
    }

    /// 3. A grass card or tuft picture is a bake the importer turned: left as written.
    #[test]
    fn a_baked_grass_card_is_left_as_written() {
        for (shader, name) in [
            ("FieldGrassShader01", "grass01_com|grass01_com__grassdecoration01_com__cards"),
            ("FieldGrassShader02", "grass01_com_plane02|grass01_com__grassdecoration01_com__cards"),
            ("FieldGrassShader04", "grass08_1_com|grass08_1_com__tufts"),
            ("FieldGrassShader05", "grass08_2_com|grass08_2_com__tufts"),
        ] {
            assert!(!turn_of(shader, KIND_BLEND2, name, "letsgo/route24_0.glb", &Upright::default()), "{shader} {name}");
        }
        let own = Affine2::from_scale_angle_translation(Vec2::new(2.0, 3.0), 0.0, Vec2::new(0.5, 0.0));
        assert_eq!(turned_uv_transform(false, own), own);
    }

    /// The sky dome's picture has a bottom (its clouds) and top (deep blue), counted from the bottom like every Let's Go model's: read as
    /// written, the clouds stood overhead and the horizon was deep blue.
    #[test]
    fn the_sky_dome_is_turned_like_every_lets_go_model() {
        assert!(turn_of("FieldObjectShader", KIND_SKY, "cloud01_btl_sky|cloud01_btl_sky", "letsgo/battle/btl_sky.glb", &Upright::default()));
    }

    /// 4. Ground, cliff, rock, water, forest shadow and arena floor are tiled: left as written.
    #[test]
    fn ground_cliff_rock_water_and_sky_are_left_as_written() {
        for (shader, kind) in [
            ("FieldGroundShader01", 0), ("FieldCliffShader01", 0), ("FieldCliffShader02", 0), ("FieldRockShader", 0), ("FieldRockShader02", 0),
            ("FieldWaterShader01", KIND_WATER), ("FieldWaterShader02", KIND_WAVE), ("FieldForestShadowShader", 0), ("FieldBattleShader01", 0),
        ] {
            assert!(!turn_of(shader, kind, "x|x", "letsgo/viridian_5.glb", &Upright::default()), "{shader} kind {kind}");
        }
    }

    fn lists() -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("fr3d_upright_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("letsgo/kit")).unwrap();
        std::fs::create_dir_all(root.join("letsgo/rooms")).unwrap();
        std::fs::create_dir_all(root.join("models")).unwrap();
        std::fs::write(root.join("letsgo/kit/kit.json"), r#"{"boulder": {"path": "letsgo/kit/boulder.glb", "source": "buildmodel/kairiki_rock"},
            "signpost": {"path": "letsgo/kit/signpost.glb", "source": "area02/road001_00:sign"}}"#).unwrap();
        std::fs::write(root.join("letsgo/rooms/rooms.json"), r#"{"rooms": {"Center": {"pieces": {
            "machine": {"path": "letsgo/rooms/center_machine.glb", "source": "buildmodel/pc_machine:machine"},
            "table": {"path": "letsgo/rooms/lab_table.glb", "source": "t001r03/t001r0302_00:table"}}}}}"#).unwrap();
        std::fs::write(root.join("models/slice-models.json"), r#"[
            {"key": "thing_fossil", "file": "models/thing_fossil/thing_fossil.glb", "letsgo_pack": "bin/archive/field/buildmodel.gfpak"},
            {"key": "thing_exhibit", "file": "models/thing_exhibit/thing_exhibit.glb", "letsgo_pack": "bin/field/model/t003r01/t003r0101_00.gfbmdl"}]"#).unwrap();
        root
    }

    /// 5. A file the importer wrote upright is not turned again, a file of the same material and shader written as read is: only the file decides.
    #[test]
    fn a_file_the_importer_wrote_upright_is_not_turned_again() {
        let root = lists();
        let up = Upright::load(&root);
        for path in ["letsgo/kit/boulder.glb", "letsgo/rooms/center_machine.glb", "models/thing_fossil/thing_fossil.glb"] {
            assert!(!turn_of("FieldObjectShader", 0, "m|m", path, &up), "{path}");
        }
        for path in ["letsgo/kit/signpost.glb", "letsgo/rooms/lab_table.glb", "models/thing_exhibit/thing_exhibit.glb"] {
            assert!(turn_of("FieldObjectShader", 0, "m|m", path, &up), "{path}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 6. Door panels, riser skirts and border strips lay their own coordinates from the top; the map's own files are turned.
    #[test]
    fn door_panels_riser_skirts_and_border_strips_are_not_turned() {
        for path in ["letsgo/celadon_doors.glb", "letsgo/cerulean_skirt.glb", "letsgo/viridian_border.glb"] {
            assert!(!turn_of("FieldObjectShader", 0, "m|m", path, &Upright::default()), "{path}");
        }
        for path in ["letsgo/celadon_10.glb", "letsgo/celadon_fills.glb", "letsgo/celadon_things.glb", "letsgo/celadon_bank.glb", "letsgo/battle/btl_N_grass.glb"] {
            assert!(turn_of("FieldObjectShader", 0, "m|m", path, &Upright::default()), "{path}");
        }
    }

    /// 7. People, Pokemon and other games' models are untouched.
    #[test]
    fn people_pokemon_and_other_games_models_are_untouched() {
        assert!(!turn_of("FieldObjectShader", KIND_CHAR, "m|m", "models/red/red.glb", &Upright::default()));
        for shader in ["PokemonShader", "CharaShader", "", "BdspObjectShader", "EffectShader"] {
            assert!(!turn_of(shader, 0, "m|m", "models/x/x.glb", &Upright::default()), "{shader}");
        }
    }

    /// 8. The turn comes after a file's own transform, once; without it the transform is as it was.
    #[test]
    fn the_turn_comes_after_a_files_own_transform_and_once() {
        let own = Affine2::from_scale_angle_translation(Vec2::new(2.0, 3.0), 0.0, Vec2::new(0.5, 0.0));
        let p = own.transform_point2(Vec2::new(0.25, 0.1));
        assert!((turned_uv_transform(true, own).transform_point2(Vec2::new(0.25, 0.1)) - Vec2::new(p.x, 1.0 - p.y)).length() < 1e-6);
        assert_eq!(turned_uv_transform(false, own), own);
    }

    /// 9. A cliff's side set is turned once: the rule leaves cliff kinds alone and the side picture still reads (u1, 1 - v1).
    #[test]
    fn a_cliff_side_is_turned_once() {
        assert!(!turn_of("FieldCliffShader01", 0, "cliff01_com_grass01_com|cliff01_com", "letsgo/route24_0.glb", &Upright::default()));
        let lg = serde_json::json!({"side_uv": 1});
        assert!(wants_side_uv(&lg, Some("cliff01_com_grass01_com|cliff01_com")));
        let pos = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
        let out = side_uv_from_second_set(&pos, &[[0.5, 0.5]; 3], &[[0.3, 0.2]; 3], &[0, 1, 2]);
        assert_eq!(out[0], [0.3, 0.8], "a side face reads (u1, 1 - v1) and nothing turns it again");
    }

    /// 10. A missing list adds nothing and stops nothing: a map scene is still turned.
    #[test]
    fn a_missing_list_turns_nothing_extra_and_stops_nothing() {
        let up = Upright::load(&std::env::temp_dir().join(format!("fr3d_no_lists_{}", std::process::id())));
        assert!(up.files.is_empty());
        assert!(turn_of("FieldObjectShader", 0, "m|m", "letsgo/viridian_5.glb", &up));
        assert!(!turn_of("FieldObjectShader", 0, "m|m", "letsgo/viridian_doors.glb", &up), "the name endings need no list");
    }

    /// The ramp is read at the second coordinates, not the leaf picture's: the shader's ramp block never reads `in.uv `, so the flip cannot move it.
    #[test]
    fn the_ramp_block_does_not_read_the_first_coordinates() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let body = shader.split("fn foliage_shading(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let block = body.split("F_T1").nth(1).unwrap().split("let lit").next().unwrap();
        assert!(!block.contains("in.uv "), "{block}");
        assert!(!block.contains("in.uv)"), "{block}");
    }

    /// trees-glare-mint (BUG seen beside Let's Go): a crown's rim is the leaf's own colour times the material's rim colour, as every other rim here.
    /// Let's Go's conifers carry rim colours far over 1 (green 6.9): multipliers of a dark leaf. Added alone they painted the firs a pale mint.
    #[test]
    fn a_crown_s_rim_is_its_own_colour_times_the_materials_rim_colour() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let block = shader.split("var edge = rim;").nth(1).expect("the rim block").split("out.color = vec4<f32>((lit + edge)").next().unwrap();
        let crown = block.split("F_FOLIAGE").nth(1).expect("a branch for foliage");
        assert!(crown.contains("edge = rim * pbr_input.material.base_color.rgb;"), "times the surface's colour: {crown}");
        assert!(block.contains("(lg.flags & F_GRASS) == 0u"), "a tree's crown, not the encounter grass: {block}");
    }

    /// material-parts (a): `lg.rim` is the file's (RimLight_Min, RimLight_Max, RimLight_Strength; strength 0 with the RimLight switch off).
    /// The strength is the third. A person's or a Pokemon's triple is ours (char2glb.py) and keeps its first.
    #[test]
    fn a_shaded_face_takes_no_more_of_its_rim_than_of_its_light() {
        // A reading from three measured houses: Let's Go's shaded walls and roof read the shade colour with nothing added on them.
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let block = shader.split("var edge = rim;").nth(1).expect("the rim block").split("out.color = vec4<f32>((lit + edge)").next().unwrap();
        assert!(block.contains("if (lg.kind == 0u && lg.rim.w > 1.5 && !plant) {") && block.contains("edge = rim * object_lit(char_light(pbr_input));"), "the rim times the lit share: {block}");
        // (the surface's line as it reads since the shadow colour is used once, with no name of its own)
        assert!(shader.contains("let base = col * mix(lg.shadow.rgb, vec3<f32>(1.0), max(object_lit(l), taken));"), "the surface is shaded by the light's share, more only where AutoShadow already shaded it");
    }

    #[test]
    fn the_rims_strength_is_the_files_strength_setting_not_its_lowest_value() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains("let file_strength = select(lg.rim.z, lg.rim.x, lg.kind == KIND_CHAR);"), "the strength setting, but for people and Pokemon");
        assert!(shader.contains("let strength = clamp(file_strength, 0.0, 1.0) * lg.tune.y"), "and it is what the rim is drawn at");
    }

    /// `l.turn` is 1 less the half-lambert (0: facing the light). The shade tint and the highlight stepped on it as it stood, so the
    /// tint lay on the side turned to the light (a brown wall or floor went olive) and the highlight on the side turned away.
    #[test]
    fn the_shade_tint_and_the_highlight_know_which_side_the_light_is_on() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        for name in ["fn shade_tinted(", "fn gleam("] {
            let body = shader.split(name).nth(1).expect(name).split("\n}\n").next().unwrap();
            assert!(body.contains("min(smoothstep(0.35, 0.65, 1.0 - l.turn), l.open)"), "{name} {body}");
        }
    }

    /// A sign's board in a tree's shadow was almost black where Let's Go's stays brown wood: Shadow_Color was taken to the power 2.2 before
    /// it was multiplied in, about the colour laid on twice. In the shade a surface is its picture times the material's shadow colour, once.
    #[test]
    fn a_shaded_object_is_its_picture_times_the_materials_shadow_colour_once() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let body = shader.split("fn object_shading(").nth(1).expect("object_shading").split("\n}\n").next().unwrap();
        let line = body.lines().find(|l| l.trim_start().starts_with("let base = col * mix(")).expect("the shade line");
        let tint = line.split("mix(").nth(1).unwrap().split(", vec3<f32>(1.0), object_lit(l))").next().expect("lit by object_lit");
        // What the shader multiplies the picture by with no light of its own left: the colour, or a `let` of the body's that makes it.
        let said = body.lines().find_map(|l| l.trim().strip_prefix(&format!("let {tint} = "))).unwrap_or(tint);
        let power = said.split("vec3<f32>(").nth(1).map_or(1.0, |n| n.split(')').next().unwrap().parse::<f32>().unwrap());
        assert!(said.contains("lg.shadow.rgb"), "{said}");
        // A made-up board (0.40, 0.22, 0.08) with the Forest sign's kind of Shadow_Color: shaded it keeps 0.18, 0.27, 0.29 of each.
        let shaded = [(0.40f32, 0.18f32), (0.22, 0.27), (0.08, 0.29)].map(|(col, shadow)| (col * shadow.powf(power), col * shadow));
        for (drawn, wanted) in shaded {
            assert!((drawn - wanted).abs() < 1e-6, "{drawn} for {wanted}: {said}");
        }
    }

    /// A Pokemon or person in a tree's or house's shade reads as Let's Go draws one (its Viridian Forest: a white shirt at 0.44 of the
    /// same shirt in the sun, linear), darker than the shadow colour alone; a model's own shadow on itself does not take it.
    #[test]
    fn a_model_in_a_trees_shade_is_as_dark_as_lets_go_draws_it() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let number = |name: &str| -> f32 {
            let line = shader.lines().find(|l| l.starts_with(&format!("const {name}: f32 = "))).unwrap_or_else(|| panic!("no {name}"));
            line.split("= ").nth(1).unwrap().split(';').next().unwrap().parse().unwrap()
        };
        let shaded = number("DERIVED_DARK") * number("CAST_DIM");
        assert!((shaded - 0.44).abs() < 0.01, "shade / sun = {shaded}");
        let body = shader.split("fn char_shading(").nth(1).expect("char_shading").split("\n}\n").next().unwrap();
        assert!(body.contains("* mix(CAST_DIM, 1.0, far_open(pbr_input));"), "{body}");
        let far = shader.split("fn far_open(").nth(1).expect("far_open").split("\n}\n").next().unwrap();
        assert!(far.contains("direction_to_light.xyz * SELF_CLEAR") && number("SELF_CLEAR") >= 1.0, "looked up beyond the model itself: {far}");
    }

    /// SUPERPOWER's gold (BUG-5e1a7bf6): a move's tint multiplies the material's colour, and a Pokemon's or person's shaded side is drawn
    /// from its shadow picture. Without the material's colour on that picture too, the side the camera sees of the user stayed grey.
    #[test]
    fn a_moves_tint_takes_the_shaded_side_of_a_model_too() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        for of in ["fn pokemon_colour(", "fn char_shading("] {
            let body = shader.split(of).nth(1).expect(of).split("\n}\n").next().unwrap();
            assert!(body.contains("sdw = textureSampleBias(t1_tex, t1_smp, uv, lg.mip_bias).rgb * pbr_bindings::material.base_color.rgb;"), "{body}");
        }
    }

    /// material-parts (b): a made material that carries Let's Go's shade tint says so (make_zone: `tint`), and the shader lays it on the
    /// shaded side of what the standard lighting draws (cliffs, rocks, ground), its hue only.
    #[test]
    fn a_material_that_carries_the_shade_tint_has_it_on_its_shaded_side() {
        assert_eq!((shade_says(&serde_json::json!({"tint": 1})), shade_says(&serde_json::json!({}))), (2., 1.));
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let lit = shader.split("out.color = apply_pbr_lighting(pbr_input);").nth(1).expect("the standard lighting").split("if (lg.kind == KIND_WATER) {").next().unwrap();
        assert!(lit.contains("if (lg.shadow.w > 1.5) {") && lit.contains("shade_tinted(out.color.rgb, pbr_input)"), "{lit}");
    }

    /// material-parts (c): a made material that names a highlight picture and a light colour says `gleam` (make_zone: the colour and the
    /// strength), and the shader adds it where the picture says, on the lit side.
    /// The file's rim is told by where it begins and ends (RimLight_Min, RimLight_Max): outside that it adds nothing. A cube of the
    /// angle alone washed the Center's counter top pale (its rim begins at 0.8).
    #[test]
    fn a_made_objects_rim_light_lies_between_the_files_two_edges() {
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        assert!(shader.contains("smoothstep(lg.rim.x, lg.rim.y, 1.0 - ndv)"), "the object's rim by the file's edges");
    }

    /// BUG-3bfe5ac0: a person stood in grey shade indoors and out, lit by the standard lighting while the made world is lit its own way. A person is
    /// drawn by Let's Go's character shading (lit: their own colour as bright as the scene's sun-lit white; turned away: their shade colour).
    #[test]
    fn a_person_is_lit_lets_gos_way_and_a_pokemon_keeps_its_colour_shading() {
        use super::{char_flags, CharShading, F_CLASSIC_COLOUR, F_LETSGO_CHAR, KIND_CHAR, KIND_TREE};
        let by_default = CharShading::default();
        assert_eq!(char_flags(KIND_CHAR, false, &by_default), F_LETSGO_CHAR, "a person");
        assert_eq!(char_flags(KIND_CHAR, true, &by_default), F_CLASSIC_COLOUR, "a Pokemon");
        assert_eq!(char_flags(KIND_TREE, false, &by_default), 0);
        let classic = CharShading { letsgo: false, classic_colour: false, effects: true };
        assert_eq!((char_flags(KIND_CHAR, false, &classic), char_flags(KIND_CHAR, true, &classic)), (0, 0), "--char-shading classic");
        let letsgo = CharShading { letsgo: true, classic_colour: false, effects: true };
        assert_eq!((char_flags(KIND_CHAR, false, &letsgo), char_flags(KIND_CHAR, true, &letsgo)), (F_LETSGO_CHAR, F_LETSGO_CHAR));
    }

    /// BUG-3bfe5ac0 (the owner, 12-24: "green looks like it's shaded with extra grey at night"): people, Pokemon, trees and leaves are lit by
    /// the scene's own lights, which carry the night, so nothing darkens them a second time: they stand as the ground beside them does.
    #[test]
    fn a_model_takes_the_night_once_as_the_ground_beside_it_does() {
        use firered_native_prototype::daynight::{ground_brightness, look_at, Look, NOON};
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        assert!(!shader.contains("1.0 - lg.white.z"), "the shader darkens a lit model again");
        let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        // What char_light's `full` sums, the one light level people, Pokemon and trees are drawn at: the ambient light and every directional light over pi.
        let full = |l: &Look| luma(l.ambient_colour) * l.ambient_brightness + luma(l.light_colour) * l.light_illuminance / std::f32::consts::PI;
        for hour in [0., 3., 19., 20., 22., 23.] {
            let look = look_at(hour);
            let model = full(&look) / full(&look_at(NOON));
            let ratio = model / ground_brightness(&look);
            assert!((0.8..1.35).contains(&ratio), "{hour}: a model at {model}, the ground at {}", ground_brightness(&look));
        }
    }

    #[test]
    fn a_material_s_highlight_picture_is_added_in_its_light_colour_on_the_lit_side() {
        assert_eq!(gleam_of(&serde_json::json!({"gleam": [0.1, 0.2, 0.3, 1.2]})), Vec4::new(0.1, 0.2, 0.3, 1.2));
        assert_eq!(gleam_of(&serde_json::json!({})), Vec4::ZERO);
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        // A flat shadow ramp (material-parts e) has a way of its own, and it keeps the highlight.
        assert_eq!(shader.matches("+ gleam(in, pbr_input)").count(), 3, "on object shading, on a flat ramp's way and on the standard lighting");
        let body = shader.split("fn gleam(").nth(1).expect("gleam").split("\n}\n").next().unwrap();
        assert!(body.contains("lg.gleam.rgb * lg.gleam.w") && body.contains("t3_tex") && body.contains("t5_tex") && body.contains("l.open"), "{body}");
    }

    /// material-parts (d): a cliff's top takes its second ground as the lawn does (make_zone: `mix` on a cliff), and the edge band's own
    /// layer (`edge`) is the ground times BorderTex, as far as its alpha says, at the second coordinates.
    #[test]
    fn a_house_roof_reads_its_shade_table_by_lets_gos_own_light() {
        // Pitched roofs read the toon table against the shadow light and came out lit where Let's Go shades them: its objects
        // (LightSetNo 2) are lit by the second light of lights.json's default set, which travels (0.536618, -0.768723, -0.348003).
        for s in ["FieldObjectShader", "FieldDefaultShader", "FieldWindowShader"] {
            assert_eq!(own_light(0, s), 1.0, "{s}");
        }
        assert_eq!(own_light(0, "FieldObjectShader_room"), 0.0, "a room keeps the sun's");
        assert_eq!(own_light(2, "FieldCliffShader01"), 0.0);
        assert_eq!(own_light(KIND_CHAR, "FieldObjectShader"), 0.0);
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains("const LIGHT2_TO: vec3<f32> = vec3<f32>(-0.536618, 0.768723, 0.348003);"), "the way to that light");
        assert!(shader.contains("let own = fade_data.f.x < 1.0 && (lg.kind == KIND_TREE || (lg.kind == 0u && lg.white.z > 0.5));"), "an object under an open sky only");
        assert!(shader.contains("0.5 + 0.5 * dot(pbr_input.N, select((*light).direction_to_light.xyz, LIGHT2_TO, own))"));
    }

    #[test]
    fn a_tree_is_lit_by_lets_gos_own_light_and_its_rim_counts_either_face() {
        // trees-by-design (BUG-557b7d3c), R4: a tree's shade table is read against its own light (LightSetNo 2); and a leaf face
        // whose normal points away gets an edge, not the whole rim.
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains("let own = fade_data.f.x < 1.0 && (lg.kind == KIND_TREE || (lg.kind == 0u && lg.white.z > 0.5));"), "trees too");
        assert!(shader.contains("let facing_eye = dot(normalize(pbr_input.N), normalize(pbr_input.V));\n        let ndv = saturate(select(facing_eye, abs(facing_eye), (lg.flags & F_FOLIAGE) != 0u));"), "a leaf's turn to the eye is absolute");
    }

    #[test]
    fn a_rocks_rim_is_lit_at_the_places_own_level() {
        // Mt. Moon: every rock wore a bright yellow outline: the rim was added whole in a cave lit at 0.3. The same rim glows wherever a
        // place is dim: the 89 cave zones (Mt. Moon, Rock Tunnel, Victory Road, the Sevii caves) and every town, route and wood at night;
        // on rocks, objects, trees and grass cards alike. Rooms (the Tower's floors too) are lit evenly and unchanged; a person's rim is theirs.
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let line = "edge *= min(char_light(pbr_input).full / lg.light_ref, vec3<f32>(1.0));";
        assert!(shader.contains(line), "every rim but a person's goes down with the light of its place");
        assert!(shader.find(line) < shader.find("out.color = vec4<f32>((lit + edge) * lg.tune.z, out.color.a);"), "before the rim is added");
    }

    #[test]
    fn a_cliff_takes_its_second_ground_and_its_edge_band() {
        assert_eq!((edge_says(&serde_json::json!({"edge": 1})), edge_says(&serde_json::json!({}))), (2., 1.));
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains("if ((lg.kind == 1u || lg.kind == KIND_CLIFF || lg.kind == KIND_BLEND2) && lg.white.w > 0.5 && lg.white.w < 4.5) {"), "the second ground on a cliff's top");
        let band = shader.split("if (lg.deep.w > 1.5) {").nth(1).expect("the edge band").split('}').next().unwrap();
        assert!(band.contains("textureSampleBias(t5_tex, t5_smp, in.uv_b, lg.mip_bias)") && band.contains("base_color.rgb * band.rgb, band.a"), "{band}");
    }

    /// material-parts (e): where a material's shadow ramp is flat white (make_zone: `flat`), Let's Go shades no face by its direction:
    /// the picture stands as bright as the sun-lit white and only a cast shadow tints it.
    #[test]
    fn a_flat_shadow_ramp_leaves_no_face_darker_for_its_direction() {
        assert_eq!((flat_says(&serde_json::json!({"flat": 1})), flat_says(&serde_json::json!({}))), (2., 1.));
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains("} else if (lg.base.w > 1.5) {"), "a way of its own, ahead of the standard lighting");
        let body = shader.split("fn flat_shading(").nth(1).expect("flat_shading").split("\n}\n").next().unwrap();
        assert!(body.contains("mix(lg.shadow.rgb, vec3<f32>(1.0), l.open)") && body.contains("l.full / lg.light_ref"), "{body}");
        // (Changed with the rocks' light ramp: a light colour is ADDED on faces turned at the light, so the turn is read for that term alone;
        // nothing is taken from a face for its direction.)
        assert!(body.contains("return (base + col * lg.deep.rgb * high * l.open) * (l.full / lg.light_ref);"), "{body}");
        let without: String = body.lines().filter(|line| !line.contains("high = srgb_encode(textureSampleLevel(t2_tex")).collect();
        assert!(!without.contains("l.turn") && !without.contains("l.facing"), "nothing of the face's direction: {body}");
    }

    /// material-parts, the light ramp: a rock or a cliff with a flat shadow ramp that names a light ramp has it in slot 2 (make_zone), read
    /// clamped, and adds its light colour (`deep`) where the ramp says: on faces turned almost straight at the light.
    #[test]
    fn a_rock_s_light_ramp_adds_its_light_colour_where_it_says() {
        assert_eq!(glint_slot(&serde_json::json!({"flat": 1, "kind": 2})), Some(2));
        assert_eq!((glint_slot(&serde_json::json!({"kind": 2})), glint_slot(&serde_json::json!({"flat": 1, "kind": 0}))), (None, None));
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let body = shader.split("fn flat_shading(").nth(1).expect("flat_shading").split("\n}\n").next().unwrap();
        assert!(body.contains("textureSampleLevel(t2_tex, t2_smp") && body.contains("1.0 - l.turn") && body.contains("col * lg.deep.rgb * high * l.open"), "{body}");
    }

    /// The Center counter's gold ball is its material's second picture, laid over the first at the second coordinates.
    #[test]
    fn a_made_world_s_second_picture_is_laid_over_the_first() {
        assert_eq!(super::ground_mix(&serde_json::json!({"mix": 3})), 3.);
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let block = shader.split("if (lg.kind == 0u && lg.white.w > 2.5) {").nth(1).expect("the second picture").split("\n    }").next().unwrap();
        assert!(block.contains("textureSampleBias(t1_tex, t1_smp, vec2<f32>(in.uv_b.x, 1.0 - in.uv_b.y), lg.mip_bias)"), "{block}");
        assert!(block.contains("over.a"), "laid by its own alpha: {block}");
    }

    /// A plant's rim colour (green) and a grass card's (teal) were added alone, as the firs' was.
    #[test]
    fn a_plant_s_and_a_grass_card_s_rim_is_their_own_colour_times_the_materials() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let block = shader.split("var edge = rim;").nth(1).expect("the rim block").split("out.color = vec4<f32>((lit + edge)").next().unwrap();
        let plant = block.split("let plant =").nth(1).expect("what a plant is").split(';').next().unwrap();
        assert!(plant.contains("F_LEAVES") && plant.contains("lg.rim.w > 1.5"), "the made world's leaves, not every object: {plant}");
        assert!(plant.contains("F_CARD"), "the grass cards: {plant}");
        assert!(block.contains("|| plant)"), "takes the crown's way: {block}");
    }

    /// A leaf under the object shader takes Let's Go's rim: added plain, marked by its HighlightMap, shaded with the leaf.
    #[test]
    fn a_broadleaf_crown_of_the_fifth_program_adds_its_rim_plain_and_shades_it() {
        use super::own_shading_of;
        for yes in ["FieldTreeShader01", "FieldTreeShader04", "FieldTreeShader05", "FieldGrassShader02"] {
            assert_eq!(own_shading_of(&serde_json::json!({"shader": yes})), -1.0, "{yes}: the mark the shader reads");
        }
        // The firs' masked program, the first grass card's (no rim in it) and an object are as before.
        for no in ["FieldTreeShader02", "FieldGrassShader01", "FieldObjectShader"] {
            assert_eq!(own_shading_of(&serde_json::json!({"shader": no})), 0.0, "{no}");
        }
        assert_eq!(own_shading_of(&serde_json::json!({"shader": "FieldTreeShader04", "toon": 1})), 2.0, "object shading keeps its own mark");
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let crown = shader.split("fn foliage_shading(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let (before_shade, _) = crown.split_once("let sdw = col * tint * FOLIAGE_SHADE;").expect("the shade");
        assert!(before_shade.contains("var added = lg.rim_color.rgb * band;") && before_shade.contains("col = col + added;"), "added plain (a hedge's times its vertex colour), ahead of the shade: {before_shade}");
        assert!(shader.contains("edge = vec3<f32>(0.0);      // this crown's rim is in its own colour"), "and not a second time");
    }

    #[test]
    fn a_leaf_s_rim_is_added_plain_and_shaded_with_it() {
        let (body, rim_colour, band) = ([0.02, 0.07, 0.04], [0.0, 0.53, 0.381], [0.511, 1.0, 1.0]);
        let shadow = [0.109, 0.216, 0.231];
        let lit = leaf(body, rim_colour, band, 1.0, 0.2, shadow, 1.0);
        let shaded = leaf(body, rim_colour, band, 1.0, 0.2, shadow, 0.0);
        assert!((lit[1] - 0.383).abs() < 0.002, "{lit:?}");
        assert!((shaded[1] - 0.083).abs() < 0.002, "{shaded:?}");
        assert_eq!(leaf(body, rim_colour, band, 0.0, 0.2, shadow, 1.0), body, "no rim where the mark has none");
        let said = serde_json::json!({"lg": {"foliage": 1, "toon": 1, "kind": 0}, "lg_world": {"maps": [{"slot": "Texture01", "texture": 9}, {"slot": "HighlightMap", "texture": 10}]}});
        assert_eq!(leaf_mark(&said), Some(10));
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let body = shader.split("fn object_shading(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let (before_shade, _) = body.split_once("let base = col * mix(lg.shadow.rgb").expect("the shade");
        assert!(before_shade.contains("F_LEAVES") && before_shade.contains("col + lg.rim_color.rgb * band * mark"), "added plain, ahead of the shade: {before_shade}");
        assert!(shader.contains("edge = vec3<f32>(0.0);      // a leaf's rim is in its own colour"), "and not a second time, times the leaf's colour");
    }

    /// vp-hedge-cards (G8): a hedge (FieldTreeShader01) is the one foliage that takes the material's own rim colour, and the shader adds it from
    /// `rim_color` at the edge facing away, at the leaf's level; a tree (04, 05), a conifer (02) and the grass cards keep what they had.
    #[test]
    fn a_hedge_takes_the_materials_rim_colour_and_a_tree_does_not() {
        assert!(is_hedge("FieldTreeShader01"), "the hedge");
        for no in ["FieldTreeShader02", "FieldTreeShader04", "FieldTreeShader05", "FieldEncGrassShader01", "FieldObjectShader", ""] {
            assert!(!is_hedge(no), "{no} is not a hedge");
        }
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains(&format!("const F_HEDGE: u32 = {}u;", F_HEDGE)), "the shader holds F_HEDGE with Rust's value");
        // Restated: the hedge's own program adds its rim in the band between the file's edges, plain, times the vertex colour, and then
        // shades (it was the rim times the leaf's level with a power of 3, after the shade).
        let body = shader.split("fn foliage_shading(").nth(1).expect("foliage_shading").split("\n}\n").next().unwrap();
        let (before_shade, after) = body.split_once("let sdw = col * tint * FOLIAGE_SHADE;").expect("the shade");
        assert!(before_shade.contains("added = added * in.color.rgb;") && before_shade.contains("F_HEDGE"), "times the vertex colour: {before_shade}");
        assert!(!after.contains("lg.rim_color"), "and not after the shade: {after}");
    }

    /// wall-ornaments-missing: an object's second picture (slot 2, the maker's: TextureBlendType 2) is multiplied over its first, as strongly as
    /// its own alpha, on the second coordinates. (Its pictures are white where they say nothing: dirt and shadow sheets, one all white; laid in the
    /// first's place they painted Silph's marble floor white.)
    #[test]
    fn an_objects_second_picture_is_multiplied_over_its_first() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let (head, rest) = shader.split_once("let over = textureSampleBias(t2_tex, t2_smp, vec2<f32>(in.uv_b.x, 1.0 - in.uv_b.y), lg.mip_bias);").expect("the second picture's read");
        assert!(head.rsplit("\n    if ").next().unwrap().starts_with("(lg.kind == 0u && (lg.flags & F_T2) != 0u)"), "an object with slot 2 only");
        assert!(rest.split("\n    }\n").next().unwrap().contains("pbr_input.material.base_color.rgb * mix(vec3<f32>(1.0), over.rgb, over.a)"), "multiplied, by its alpha");
    }

    /// floor-light-added: a second picture of TextureBlendType 1 is light on black (the gate houses' window light, the Mansion carpet's glow):
    /// added to the first, so its black adds nothing.
    #[test]
    fn an_objects_second_picture_of_light_is_added_to_its_first() {
        assert_eq!(super::ground_mix(&serde_json::json!({"mix": 4})), -1., "below zero: every other reader of white.w asks above");
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let rest = shader.split_once("let over = textureSampleBias(t2_tex, t2_smp, vec2<f32>(in.uv_b.x, 1.0 - in.uv_b.y), lg.mip_bias);").expect("the second picture's read").1;
        let block = rest.split("\n    }\n").next().unwrap();
        let added = block.split_once("if (lg.white.w < -0.5) {").expect("a way of its own").1;
        assert!(added.contains("pbr_input.material.base_color.rgb + over.rgb * over.a"), "{block}");
    }

    /// trees-mint (seen beside Let's Go: crowns and firs far lighter and harsher): a crown is shaded by its material's own table, read by
    /// the half-lambert, and in shade the leaf is multiplied by the material's Shadow_Color; ours lit every face turned half to the sun in full.
    /// (Changed for the dark bush: the table is the ShadowToonTable alone. A lightToonTable is a highlight, black but at its lit end, and read
    /// as the shade it drew a fir all in shade, near black.)
    #[test]
    fn a_crown_is_shaded_by_its_materials_shadow_table_never_its_light_table() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let body = shader.split("fn foliage_shading(").nth(1).expect("foliage_shading").split("\n}\n").next().unwrap();
        let (head, rest) = body.split_once("(lg.flags & F_T3) != 0u").expect("a branch for a crown with a shadow table");
        assert!(head.rsplit('\n').next().unwrap().contains("KIND_TREE"), "a tree only, not the grass or the hedge");
        let crown = rest.split("\n    }\n").next().unwrap();
        assert!(crown.contains("1.0 - l.turn"), "read by the half-lambert, a cast shadow included: {crown}");
        assert!(crown.contains("t3_tex") && !crown.contains("t4_tex"), "the shadow table alone: {crown}");
        assert!(crown.contains("mix(lg.shadow.rgb, vec3<f32>(1.0), high)"), "shade is the file's Shadow_Color times the leaf: {crown}");
        assert!(crown.contains("level"), "in the scene's light: {crown}");
    }
}

#[cfg(test)]
mod flame_mask_tests {
    use super::*;

    /// BUG-3e9810ab (design/FIRE-MASK-1221.md): a flame made from Let's Go's mask meshes is cut by its two mask pictures; the shader's `fire()` is `flame_cut`.
    #[test]
    fn a_flame_is_kept_where_the_two_masks_together_reach_a_half() {
        assert!(flame_cut(1., 1.));
        assert!(flame_cut(1., 0.));
        assert!(flame_cut(0., 1.));
        assert!(!flame_cut(0.4, 0.4));
    }

    /// BUG-3e9810ab: Charmander's flame was a shard. Of Let's Go's two mask pictures the first (FireCoreA1) is the flame's body (48 of 100 pixels reach a half)
    /// and the second (FireCoreA2) is sparse (5 of 100); the cut asked for both, so what stayed was 1 to 4 pixels in 100 of the tail. Either one keeps the pixel.
    #[test]
    fn a_flame_keeps_the_pixels_of_either_mask_so_its_body_is_not_cut_to_a_shard() {
        assert!(flame_cut(0.9, 0.1), "the body mask reaches a half, the sparse one does not: kept");
        assert!(flame_cut(0.1, 0.9), "the sparse mask alone keeps its spots");
        assert!(flame_cut(0.5, 0.0), "exactly a half is kept");
        assert!(!flame_cut(0.49, 0.49), "neither reaches a half: thrown away");
        assert!(!flame_cut(0., 0.));
    }

    /// Only a flame that carries a mask picture (slot 4) is the masked one; a flame made before has none, and the gas keeps its own way.
    #[test]
    fn a_flame_with_a_mask_picture_is_the_masked_one_and_nothing_else_is() {
        assert!(flame_masked(KIND_FIRE, F_T4));
        assert!(flame_masked(KIND_FIRE, F_T4 | 3));
        assert!(!flame_masked(KIND_FIRE, 3), "a flame of the earlier import (no mask picture) is drawn as it was");
        assert!(!flame_masked(KIND_GAS, F_T4));
        assert!(!flame_masked(0, F_T4));
    }

    /// The shader draws the masked flame: it discards by the two mask pictures, slides them by `scroll_b`, takes the colour pictures at the second UV set scaled by
    /// `scroll_a`; the gas holds none of it.
    #[test]
    fn the_shader_cuts_the_flame_by_its_masks_and_colours_it_at_the_second_uv_set() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let body = shader.split("fn fire(").nth(1).expect("a fire() function").split("\n}\n").next().unwrap();
        for word in ["discard", "t4_tex", "t5_tex", "in.uv_b", "lg.scroll_a", "lg.scroll_b", "FLAME_CUT"] {
            assert!(body.contains(word), "fire() holds {word}");
        }
        assert!(shader.contains("const FLAME_CUT: f32 = 0.5;"), "the cut is the same half as flame_cut");
        let gas = shader.split("fn gas(").nth(1).expect("a gas() function").split("\n}\n").next().unwrap();
        for word in ["FLAME_CUT", "scroll_b"] {
            assert!(!gas.contains(word), "gas() has no {word}");
        }
        assert!(body.contains("if ((lg.flags & F_T4) != 0u)"), "the cut is only for a flame with a mask picture");
    }

    /// The masked flame leaves the blended phase and the shadow passes: the pipeline key did not grow, and swap gives the entity no shadow.
    #[test]
    fn a_masked_flame_adds_nothing_to_the_pipeline_key_and_swap_gives_it_no_shadow() {
        let plain = LgExt::default();
        let flame = LgExt { p: LgParams { flags: F_T4 | 3, ..Default::default() }, ..Default::default() };
        assert_eq!(LgKey::from(&flame).decal, LgKey::from(&plain).decal);
        let src = include_str!("letsgo_material.rs");
        assert!(src.matches("flame_masked(kind, ").count() >= 2, "the made path and the cached path both give the masked flame no shadow");
        assert!(src.contains("NotShadowReceiver"));
    }

    /// The shared F_T4 bit is the shader's.
    #[test]
    fn the_shader_holds_f_t4_with_rusts_value() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains(&format!("const F_T4: u32 = {}u;", F_T4)));
    }
}

/// Whether the distance haze is laid over a material of this kind: over everything but the sky's dome, which is the far end of
/// it and shows its picture's own colours (BUG-5e1a7c84: battle skies stood 91,127,228 for the file's 10,61,209).
fn takes_haze(kind: u32) -> bool {
    kind != KIND_SKY
}

#[cfg(test)]
mod sky_haze_tests {
    use super::{takes_haze, KIND_SKY, KIND_TREE, KIND_WATER};

    #[test]
    fn the_sky_alone_takes_no_haze() {
        assert!(!takes_haze(KIND_SKY));
        assert!([0, KIND_TREE, KIND_WATER].into_iter().all(takes_haze));
        let code = include_str!("letsgo_material.rs");
        assert!(code.lines().any(|l| l.trim() == "std.fog_enabled &= takes_haze(kind);"), "the built material takes the rule");
    }
}

#[cfg(test)]
mod cliff_rim_tests {
    /// BUG-5e1a7c85: a yellow band on every rock's feet and sides. The programs' line between the file's edges, the three files' edges.
    #[test]
    fn a_rocks_rim_lies_between_the_files_edges_inside_the_shade() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains("edge_of = saturate((1.0 - ndv - lg.rim.x) / max(max(lg.rim.x, lg.rim.y) - lg.rim.x, 1e-4));"));
        assert!(shader.contains("edge = rim * mix(lg.shadow.rgb, vec3<f32>(1.0), char_light(pbr_input).open);"));
        assert!(shader.contains("edge = edge * in.color.rgb;"));
        let share = |turned: f32, min: f32, max: f32| ((turned - min) / (max.max(min) - min).max(1e-4)).clamp(0.0, 1.0);
        // (1 - V.N 0.6, a face well turned: the cliff file's 0.63 adds nothing, where pow 3 added 0.216)
        assert_eq!(share(0.6, 0.63, 1.0), 0.0);
        assert!((share(0.6, 0.33, 1.0) - 0.403).abs() < 0.001 && (share(0.6, 0.5, 1.0) - 0.2).abs() < 1e-6);
        assert_eq!(share(1.0, 0.63, 1.0), 1.0);
    }
}

#[cfg(test)]
mod made_rock_tests {
    use super::*;

    /// BUG cave-wall-top-hides-you: the importer's made rock (a wall, its flat top, a ledge, a cliff side) has no extras.lg, so `swap` never took it and
    /// the camera-line fade never reached it. `fade_made_rock` gives it a field material of kind 0 with its own picture; floors stay as they are.
    #[test]
    fn the_made_rock_is_taken_by_the_fade_and_the_floor_is_not() {
        use bevy::gltf::GltfMaterialName;
        for rock in ["sevii_wall", "sevii_wall2", "sevii_top", "sevii_ledge", "sevii_lip", "sevii_cliff_0", "sevii_cliff_12"] {
            assert!(super::is_made_rock(rock), "{rock}");
        }
        for other in ["sevii_floor", "sevii_floor_sand", "sevii_cliff_", "sevii_cliffs", "rock01_com", "sevii_cliff_x", ""] {
            assert!(!super::is_made_rock(other), "{other:?}");
        }
        let mut app = App::new();
        app.init_resource::<Assets<StandardMaterial>>().init_resource::<Assets<FieldMaterial>>().init_resource::<Assets<Mesh>>().insert_resource(FadeBuffer(Handle::default()));
        let picture: Handle<Image> = Handle::default();
        let top = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial { base_color_texture: Some(picture.clone()), ..default() });
        let floor = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        let a = app.world_mut().spawn((MeshMaterial3d(top.clone()), GltfMaterialName("sevii_top".into()))).id();
        let b = app.world_mut().spawn((MeshMaterial3d(top.clone()), GltfMaterialName("sevii_top".into()))).id();
        let f = app.world_mut().spawn((MeshMaterial3d(floor), GltfMaterialName("sevii_floor".into()))).id();
        app.add_systems(Update, super::fade_made_rock);
        app.update();
        let w = app.world();
        let (fa, fb) = (w.get::<MeshMaterial3d<FieldMaterial>>(a).expect("the top takes a field material"), w.get::<MeshMaterial3d<FieldMaterial>>(b).unwrap());
        assert_eq!(fa.0, fb.0, "one material for one source material");
        assert!(w.get::<MeshMaterial3d<StandardMaterial>>(a).is_none() && w.get::<LgSeen>(a).is_some());
        let made = w.resource::<Assets<FieldMaterial>>().get(&fa.0).unwrap();
        assert_eq!((made.extension.p.kind, made.extension.p.flags), (0, F_PLAIN), "kind 0 and the plain flag, no F_ON gain or rim");
        let base = app.world().resource::<Assets<StandardMaterial>>().get(&top).unwrap();
        assert_eq!((made.base.base_color_texture.clone(), made.base.perceptual_roughness, made.base.double_sided, made.base.uv_transform), (base.base_color_texture.clone(), base.perceptual_roughness, base.double_sided, base.uv_transform), "the plain material's own values");
        assert!(w.get::<MeshMaterial3d<StandardMaterial>>(f).is_some() && w.get::<MeshMaterial3d<FieldMaterial>>(f).is_none(), "the floor stays plain");
    }

    /// gate-grey-slab: the black doorway of a cave gate (and the dark box behind a building's way) drew as a grey slab: its plain material took the sun's
    /// sheen over its near-black colour. The doorway is black at every hour: nothing of it answers the light.
    #[test]
    fn a_ways_dark_inside_is_black_under_any_light() {
        use bevy::gltf::GltfMaterialName;
        let mut app = App::new();
        app.init_resource::<Assets<StandardMaterial>>().init_resource::<Assets<FieldMaterial>>().init_resource::<Assets<Mesh>>().insert_resource(FadeBuffer(Handle::default()));
        let file = StandardMaterial { base_color: Color::linear_rgb(0.02, 0.02, 0.02), perceptual_roughness: 1., double_sided: true, ..default() };
        let dark = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(file);
        let e = app.world_mut().spawn((MeshMaterial3d(dark), GltfMaterialName("dark_inside".into()))).id();
        app.add_systems(Update, super::fade_made_rock);
        app.update();
        let handle = app.world().get::<MeshMaterial3d<FieldMaterial>>(e).expect("a field material: the fade still thins it").0.clone();
        let made = app.world().resource::<Assets<FieldMaterial>>().get(&handle).unwrap();
        assert_eq!((made.base.base_color.to_linear(), made.base.reflectance, made.base.double_sided), (LinearRgba::BLACK, 0., true));
    }

    /// Viridian Forest's floor lay as bright as a lawn: Let's Go's shade card hangs over the trees and only casts, its holes the sun's flecks.
    /// A made world's sea and the see-through layers of its ground stand at one place in the order of what is see-through (all the
    /// meshes of a zone's model have its origin), so a floor's see-through layer under the water was drawn over it in squares. The sea
    /// is drawn first of them and writes its depth: what lies under it is then behind it, and what is above it is drawn over it.
    #[test]
    fn a_see_through_layer_under_the_made_sea_is_not_drawn_over_it() {
        use bevy::render::render_resource::{CompareFunction, DepthStencilState, RenderPipelineDescriptor, TextureFormat};
        let flags = own_water(&serde_json::json!({"water_own": 1}));
        // Before every see-through ground, one of the highest priority too (1 to 3).
        assert!(sea_bias(KIND_WATER, flags) < -priority_bias(&serde_json::json!({"priority": 3})));
        assert_eq!((sea_bias(KIND_WATER, 0), sea_bias(1, flags)), (0., 0.), "the older maps' water and the ground are as they were");
        let sea = LgExt { p: LgParams { kind: KIND_WATER, flags, ..Default::default() }, ..Default::default() };
        assert!(LgKey::from(&sea).sea, "it has a pipeline of its own");
        assert!(!LgKey::from(&LgExt::default()).sea);
        let depth = DepthStencilState { format: TextureFormat::Depth32Float, depth_write_enabled: false, depth_compare: CompareFunction::Greater, stencil: default(), bias: default() };
        let mut d = RenderPipelineDescriptor { depth_stencil: Some(depth), ..Default::default() };
        sea_writes_depth(&mut d);
        assert!(d.depth_stencil.expect("depth").depth_write_enabled);
    }

    /// Drawn first, the sea changes nothing for a see-through thing above it (a fall's spray, glass, a bridge's rail): those keep their
    /// place in the order and their pipelines, and against the sea's depth they pass, being nearer than its surface to a camera over it.
    #[test]
    fn a_see_through_piece_above_the_made_sea_is_as_it_was() {
        let flags = own_water(&serde_json::json!({"water_own": 1}));
        for kind in [0, KIND_BLEND2, KIND_WAVE, KIND_FIRE] {
            assert_eq!(sea_bias(kind, flags), 0., "kind {kind} keeps its place");
            assert!(!LgKey::from(&LgExt { p: LgParams { kind, flags, ..Default::default() }, ..Default::default() }).sea, "kind {kind} writes no depth of the sea's");
        }
    }

    #[test]
    fn a_shade_card_casts_its_shadow_and_is_not_drawn() {
        use bevy::render::render_resource::{ColorTargetState, ColorWrites, CompareFunction, DepthStencilState, FragmentState, RenderPipelineDescriptor, TextureFormat};
        assert!(LgKey::from(&LgExt { caster: caster_says(&serde_json::json!({"caster": 1})), ..Default::default() }).caster);
        assert!(!caster_says(&serde_json::json!({})));
        let depth = DepthStencilState { format: TextureFormat::Depth32Float, depth_write_enabled: true, depth_compare: CompareFunction::Greater, stencil: default(), bias: default() };
        let drawn = |colour: bool| {
            let targets = if colour { vec![Some(ColorTargetState { format: TextureFormat::Rgba16Float, blend: None, write_mask: ColorWrites::ALL })] } else { Vec::new() };
            let mut d = RenderPipelineDescriptor { fragment: Some(FragmentState { targets, ..Default::default() }), depth_stencil: Some(depth.clone()), ..Default::default() };
            only_casts(&mut d);
            (d.fragment.unwrap().targets.into_iter().flatten().map(|t| t.write_mask).collect::<Vec<_>>(), d.depth_stencil.unwrap().depth_write_enabled)
        };
        assert_eq!(drawn(true), (vec![ColorWrites::empty()], false), "the camera sees nothing of it");
        assert_eq!(drawn(false), (vec![], true), "the sun's shadow pass writes its depth");
    }

    /// Rule C (BUG-74a32a17): made rock that carries its ground is lowered and not thinned; the rule of the vertex stage, held here as the shader writes it.
    #[test]
    fn made_rock_with_its_ground_is_lowered_never_thinned() {
        use bevy::gltf::GltfMaterialName;
        let mut app = App::new();
        app.init_resource::<Assets<StandardMaterial>>().init_resource::<Assets<FieldMaterial>>().init_resource::<Assets<Mesh>>().insert_resource(FadeBuffer(Handle::default()));
        let wall = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        let mesh = Mesh::from(Rectangle::new(1., 1.)).with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.0f32, 0.0]; 4]);
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(mesh);
        let e = app.world_mut().spawn((MeshMaterial3d(wall), GltfMaterialName("sevii_wall".into()), Mesh3d(mesh))).id();
        app.add_systems(Update, super::fade_made_rock);
        app.update();
        let handle = app.world().get::<MeshMaterial3d<FieldMaterial>>(e).expect("a field material").0.clone();
        let made = app.world().resource::<Assets<FieldMaterial>>().get(&handle).unwrap();
        assert_eq!(made.extension.p.flags, F_PLAIN | F_LOWERED);
        assert!(LgKey::from(&made.extension).lowered, "its pipelines take the lowering vertex stage");
        // a wall 2.0 high over ground 0.5: at the line a stump, out of the way untouched, and two vertices at one place keep their order
        let low = |y: f32, a: f32| y.min(0.5 + STUMP + (1. - a) * (y - 0.5));
        assert!(low(2.0, 1.0) <= 0.5 + STUMP + 1e-6 && low(2.0, 0.0) == 2.0 && low(0.5, 1.0) == 0.5);
        assert!(low(2.0, 0.6) > low(1.88, 0.6));
        let shader = include_str!("../shaders/letsgo_lowered.wgsl").replace("\r\n", "\n");
        assert!(shader.contains("local.y = min(local.y, foot + STUMP + (1.0 - amount_at(over.xz)) * (local.y - foot));") && shader.contains(&format!("const STUMP: f32 = {STUMP};")));
        let field = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(field.contains("(lg.flags & F_LOWERED) == 0u && lg.kind != KIND_CHAR") && field.contains(&format!("const F_LOWERED: u32 = {F_LOWERED}u;")));
        let data = |s: &str| s[s.find("struct FadeData {").unwrap()..].split("\n}\n").next().unwrap().to_owned();
        assert_eq!(data(&shader), data(&field), "one layout for the one buffer");
    }

    /// The Options row for Let's Go shading turns F_ON on every field material; the made rock is not drawn the Let's Go way, so it keeps its plain look.
    #[test]
    fn the_shading_row_leaves_the_made_rock_plain_and_the_shader_holds_the_flag() {
        let mut ext = LgExt::default();
        ext.p.flags = F_PLAIN;
        let src = include_str!("letsgo_material.rs");
        assert!(src.contains("if m.extension.p.flags & F_PLAIN != 0 {"), "toggle skips the plain flag");
        assert_eq!(ext.p.flags & F_ON, 0);
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains(&format!("const F_PLAIN: u32 = {}u;", F_PLAIN)));
        assert!(shader.contains("(lg.flags & (F_SCENT_KEEP | F_PLAIN)) == 0u"), "no SWEET SCENT red on it");
        assert!(shader.contains("select(fade_data.shade.x, fade_data.shade.y, lg.kind == KIND_CHAR) * select(1.0, 0.0, (lg.flags & F_PLAIN) != 0u)"), "no weather shade on it");
    }
}

#[cfg(test)]
mod made_water_tests {
    use super::*;

    /// FILL-SEA-LOOK-1221: which file is a map's made sea sheet or bed.
    #[test]
    fn the_bed_under_a_made_water_takes_no_shadow_and_nothing_else_does() {
        assert!(bed_takes_no_shadow("letsgo/fuchsia_bed.glb"));
        assert!(bed_takes_no_shadow("letsgo\\route21_north_bed.glb"));
        assert!(!bed_takes_no_shadow("letsgo/fuchsia_water.glb"), "the sheet takes none by its kind");
        assert!(!bed_takes_no_shadow("letsgo/fuchsia_0.glb"), "the ground keeps its shadows");
        assert!(!bed_takes_no_shadow("letsgo/fuchsia_bank.glb"));
    }

    /// BUG-5e1a7c5e, Route 13: a big sea half a cell over a little river: the sea past the edge is at the sea's height, whichever is seen first.
    #[test]
    fn a_zone_s_water_lies_at_the_height_most_of_it_stands_at() {
        let flat = |x: f32, y: f32, w: f32| [Vec3::new(x, y, 0.), Vec3::new(x + w, y, 0.), Vec3::new(x, y, w)];
        let points: Vec<Vec3> = [flat(0., -1., 2.), flat(10., -0.5, 8.), [Vec3::new(2., -1., 0.), Vec3::new(3., -0.5, 0.), Vec3::new(2., -1., 40.)]].concat();
        let mut made = MadeWater::default();
        note_zone_level(&mut made, "road013", &points, &(0..9).collect::<Vec<u32>>());
        assert_eq!(made.level_of("road013"), Some(-0.5));
        assert_eq!(made.level_of("road014"), None);
    }

    #[test]
    fn a_made_water_file_names_its_map_and_kind() {
        assert_eq!(water_file("letsgo/route20_water.glb"), Some(("route20", false)));
        assert_eq!(water_file("letsgo\\route21_north_bed.glb"), Some(("route21_north", true)));
        assert_eq!(water_file("letsgo/route20_0.glb"), None);
        assert_eq!(water_file("letsgo/route20_foam.glb"), None);
        assert_eq!(water_file("route20_water.png"), None);
    }

    /// The material choice: the map's own made water when it is drawn, nothing (the plain colour stays) for a map without it, and never another map's.
    #[test]
    fn the_sea_past_an_edge_takes_its_own_maps_water_or_keeps_the_colour() {
        let mut made = MadeWater::default();
        assert!(made.sea_of("route12").is_none() && made.bed_of("route12").is_none(), "scenery off or no made water: the colour stays");
        let assets = Assets::<FieldMaterial>::default();
        let (a, b) = (assets.reserve_handle(), assets.reserve_handle());
        made.sea.insert("route12".into(), a.clone());
        made.sea.insert("route13".into(), b.clone());
        assert_eq!(made.sea_of("route12"), Some(&a));
        assert_eq!(made.sea_of("route13"), Some(&b));
        assert!(made.sea_of("route14").is_none());
        assert!(made.bed_of("route12").is_none(), "a sheet is not a bed");
    }
}

#[cfg(test)]
mod soil_edge_tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};

    fn ground(kind: u32, blend: bool) -> FieldMaterial {
        let mut m = FieldMaterial { base: StandardMaterial::default(), extension: LgExt::default() };
        m.extension.p.kind = kind;
        if blend {
            m.base.alpha_mode = AlphaMode::Blend;
        }
        m
    }

    /// 1. Only a blended ground material (kind 1) takes the soil edge: an opaque ground, blended grass cards (kind 4) and kind 2 do not; a second go changes nothing.
    #[test]
    fn soil_flag_only_on_blended_ground() {
        let m = with_soil_edge(&ground(1, true)).expect("blended ground takes it");
        assert_eq!(m.extension.p.flags & F_SOIL, F_SOIL);
        assert!(with_soil_edge(&m).is_none(), "already on");
        assert!(with_soil_edge(&ground(1, false)).is_none(), "opaque ground");
        assert!(with_soil_edge(&ground(4, true)).is_none(), "kind 4");
        assert!(with_soil_edge(&ground(2, true)).is_none(), "kind 2");
        assert!(is_soil_layer(1, "grass01_com_soil01_com|soil01_com_soil"));
        assert!(!is_soil_layer(1, "grass01_com_soil01_com|grass01_com"));
        assert!(!is_soil_layer(4, "grass01_com|grass01_com_soil"));
    }

    /// 2. The lawn's weight is no soil and a whole weight is all soil, wherever the cloud is.
    #[test]
    fn soil_edge_ends() {
        for n in [0.0, 0.5, 1.0] {
            assert_eq!(soil_edge(0.18, n), 0.0, "lawn at cloud {n}");
            assert_eq!(soil_edge(0.0, n), 0.0);
            assert_eq!(soil_edge(1.0, n), 1.0, "soil at cloud {n}");
        }
    }

    /// 3. A heavier weight never gives less soil.
    #[test]
    fn soil_edge_rises() {
        for n in [0.0, 0.3, 0.5, 0.9] {
            let mut last = 0.0;
            for i in 0..=20 {
                let v = soil_edge(i as f32 * 0.05, n);
                assert!(v >= last, "a {} at cloud {n}: {v} < {last}", i as f32 * 0.05);
                last = v;
            }
        }
    }

    /// 4. At a border weight the cloud moves the line: a darker cloud gives less soil, a lighter one more.
    #[test]
    fn soil_edge_cloud_moves_the_line() {
        let (lo, mid, hi) = (soil_edge(0.6, 0.0), soil_edge(0.6, 0.5), soil_edge(0.6, 1.0));
        assert!(lo < mid && mid < hi, "{lo} {mid} {hi}");
    }

    /// 5. A material without the slot-4 picture reads the cloud as 0.5, whatever the sample was.
    #[test]
    fn soil_edge_without_cloud() {
        for n in [0.0, 1.0] {
            assert_eq!(soil_alpha(0, 0.6, n), soil_edge(0.6, 0.5));
            assert_eq!(soil_alpha(F_T4, 0.6, n), soil_edge(0.6, n));
        }
    }

    /// 6. The shader holds the same numbers as this file.
    #[test]
    fn shader_holds_the_same_numbers() {
        let wgsl = include_str!("../shaders/letsgo_field.wgsl");
        for line in [
            format!("const F_SOIL: u32 = {}u;", F_SOIL),
            format!("const SOIL_LO: f32 = {:?};", SOIL_LO),
            format!("const SOIL_HI: f32 = {:?};", SOIL_HI),
            format!("const SOIL_AMP: f32 = {:?};", SOIL_AMP),
            format!("const SOIL_CLOUD_SCALE: f32 = {:?};", SOIL_CLOUD_SCALE),
        ] {
            assert!(wgsl.contains(&line), "the shader lacks `{line}`");
        }
        assert!(wgsl.contains("smoothstep(SOIL_LO, SOIL_HI, a + (n - 0.5) * SOIL_AMP)"), "the shader's rule is soil_edge");
    }

    /// 7. A layer with a vertex under SOIL_LAWN_BELOW has a lawn; a cave's, a pier's or a paving's (lowest weight 0.32 to 1) has none, and none is no lawn.
    #[test]
    fn only_a_layer_with_a_lawn_in_it_has_one() {
        assert!(soil_layer_has_lawn([1.0, 0.18, 1.0]));
        assert!(soil_layer_has_lawn([0.06]));
        assert!(!soil_layer_has_lawn([0.32, 1.0, 0.5]));
        assert!(!soil_layer_has_lawn([1.0, 1.0]));
        assert!(!soil_layer_has_lawn(Vec::<f32>::new()));
    }

    fn layer(alphas: [f32; 3]) -> Mesh {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0., 0., 0.], [1., 0., 0.], [0., 0., 1.]]);
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, alphas.iter().map(|a| [1., 1., 1., *a]).collect::<Vec<[f32; 4]>>());
        m.insert_indices(Indices::U32(vec![0, 1, 2]));
        m
    }

    /// 8. In a map file with one soil material over a lawn layer and a cave-floor layer, only the lawn layer gets the edge; the shared material is not changed.
    #[test]
    fn the_systems_give_the_edge_to_the_lawn_layer_only() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<Mesh>().init_asset::<FieldMaterial>()
            .init_resource::<super::cpu_copies::MeshBounds>().init_resource::<LgOwners>()
            .add_systems(Update, (soil_lawns, soil_edge_material).chain());
        let (lawn, floor) = {
            let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
            (meshes.add(layer([0.18, 1.0, 0.18])), meshes.add(layer([0.5, 1.0, 1.0])))
        };
        let shared = app.world_mut().resource_mut::<Assets<FieldMaterial>>().add(ground(1, true));
        let name = || bevy::gltf::GltfMaterialName("grass01_com_soil01_com|soil01_com_soil".to_string());
        let extras = || GltfMaterialExtras { value: serde_json::json!({"lg": {"kind": 1}}).to_string() };
        let spawn = |app: &mut App, mesh: &Handle<Mesh>| app.world_mut().spawn((Mesh3d(mesh.clone()), MeshMaterial3d(shared.clone()), extras(), name())).id();
        let (a, b, c) = (spawn(&mut app, &lawn), spawn(&mut app, &floor), spawn(&mut app, &lawn));
        app.update();
        app.update();
        let flags_of = |app: &App, e: Entity| {
            let h = app.world().entity(e).get::<MeshMaterial3d<FieldMaterial>>().unwrap().0.clone();
            app.world().resource::<Assets<FieldMaterial>>().get(&h).unwrap().extension.p.flags
        };
        assert_eq!(flags_of(&app, a) & F_SOIL, F_SOIL, "the lawn layer has the edge");
        assert_eq!(flags_of(&app, c) & F_SOIL, F_SOIL, "so has the second lawn layer");
        assert_eq!(flags_of(&app, b) & F_SOIL, 0, "the cave floor stays as it was");
        assert_eq!(app.world().resource::<Assets<FieldMaterial>>().get(&shared).unwrap().extension.p.flags & F_SOIL, 0, "the shared material is not changed");
        let ha = app.world().entity(a).get::<MeshMaterial3d<FieldMaterial>>().unwrap().0.id();
        let hc = app.world().entity(c).get::<MeshMaterial3d<FieldMaterial>>().unwrap().0.id();
        assert_eq!(ha, hc, "one edged material for both lawn layers");
    }

    /// lawn-band (BUG-352e0dbe): a zone of the made world (its materials carry `lg_world`) holds Let's Go's own blend weights in its vertex
    /// colours: our edge rule, which cuts a weight between SOIL_LO and SOIL_HI, turned Pallet's 0.72 to 0.91 into the whole second ground, a
    /// hard yellow band along the path.
    #[test]
    fn a_made_worlds_ground_keeps_lets_gos_own_blend_weights() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<Mesh>().init_asset::<FieldMaterial>()
            .init_resource::<super::cpu_copies::MeshBounds>().init_resource::<LgOwners>()
            .add_systems(Update, (soil_lawns, soil_edge_material).chain());
        let lawn = app.world_mut().resource_mut::<Assets<Mesh>>().add(layer([0.18, 0.72, 0.91]));
        let shared = app.world_mut().resource_mut::<Assets<FieldMaterial>>().add(ground(1, true));
        let extras = GltfMaterialExtras { value: serde_json::json!({"lg": {"kind": 1}, "lg_world": {"colors": {}}}).to_string() };
        let name = bevy::gltf::GltfMaterialName("grass01_com_grass04_com_soil".to_string());
        let made = app.world_mut().spawn((Mesh3d(lawn), MeshMaterial3d(shared.clone()), extras, name)).id();
        app.update();
        app.update();
        let h = app.world().entity(made).get::<MeshMaterial3d<FieldMaterial>>().unwrap().0.clone();
        assert_eq!(app.world().resource::<Assets<FieldMaterial>>().get(&h).unwrap().extension.p.flags & F_SOIL, 0, "its weights are drawn as they are");
    }
}

#[cfg(test)]
mod crossing_lookup_tests {
    use super::*;

    /// A file still being read has its slots left alone (the crossing frame, with the next map's files in flight, takes no lookup of its own for them); a file whose read has landed is looked up.
    #[test]
    fn a_file_being_read_is_not_looked_up_and_a_landed_one_is() {
        assert!(!slots_are_looked_up(true, false, true, 0));
        assert!(slots_are_looked_up(false, false, false, 1));
    }

    /// BUG-24511ded: with nothing new, a held file costs a look every `QUIET_LOOK` frames and the folder is not asked for at all.
    #[test]
    fn a_frame_with_nothing_new_makes_no_call() {
        let looks = (1..=480).filter(|&t| slots_are_looked_up(false, true, false, t)).count();
        assert_eq!(looks, 4, "a file whose last look took nothing");
        assert!(slots_are_looked_up(false, true, true, 1), "a material waits and the file may be read again");
        let asked = std::cell::Cell::new(0);
        let root = || {
            asked.set(asked.get() + 1);
            std::path::PathBuf::from("assets")
        };
        let mut held = GlbTextures::default();
        held.files.insert("kept.glb".to_string(), HeldFile::default());
        for _ in 0..100 {
            assert_eq!(held.hold_new(["kept.glb".to_string()].into(), &root), 0);
            assert_eq!(held.hold_new(Default::default(), &root), 0);
        }
        assert_eq!(asked.get(), 0, "the asset folder was asked for in a frame with no new file");
    }
}

#[cfg(test)]
mod despawned_mesh_tests {
    use super::*;

    /// A mesh let go before its material command is applied is passed over, as a crossing does when it lets a scene go in the frame its meshes are swapped.
    #[test]
    fn a_material_for_a_mesh_that_is_gone_is_passed_over_not_a_panic() {
        let mut app = App::new();
        let e = app.world_mut().spawn_empty().id();
        app.world_mut().despawn(e);
        let mut commands = app.world_mut().commands();
        put_field_material(&mut commands, e, Handle::default());
        app.world_mut().flush();
        assert!(app.world().get_entity(e).is_err(), "still gone, and nothing was made of it");
    }

    /// Every kind (BUG-86ccc40c): an entity met in a query may be let go in the same frame (a map crossing lets its scenery and people go), so no command puts a
    /// component on one with `insert`, which panics on it; `try_insert` passes it over.
    #[test]
    fn no_command_inserts_on_an_entity_that_may_be_gone() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src");
        let mut left = vec![];
        let mut dirs = vec![src];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    dirs.push(path);
                    continue;
                }
                if path.extension().is_none_or(|x| x != "rs") {
                    continue;
                }
                let text: String = std::fs::read_to_string(&path).unwrap().lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
                for (at, found) in text.match_indices(".entity(") {
                    let mut depth = 1;
                    let mut rest = &text[at + found.len()..];
                    let close = rest.char_indices().find(|(_, c)| {
                        depth += match c { '(' => 1, ')' => -1, _ => 0 };
                        depth == 0
                    });
                    rest = close.map_or("", |(i, _)| rest[i + 1..].trim_start());
                    if rest.starts_with(".remove::<") {
                        rest = rest.find("()").map_or("", |i| rest[i + 2..].trim_start());
                    }
                    if rest.starts_with(".insert(") {
                        left.push(format!("{}:{}", path.file_name().unwrap().to_string_lossy(), text[..at].matches('\n').count() + 1));
                    }
                }
            }
        }
        assert!(left.is_empty(), "{} plain inserts on an entity: {left:?}", left.len());
    }

    /// The other systems that mark a mesh they were handed: one let go in the same frame (queued before the mark is applied) is passed over too.
    #[test]
    fn a_mark_for_a_mesh_that_is_gone_is_passed_over_too() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>().init_resource::<super::super::cpu_copies::MeshBounds>();
        let e = app.world_mut().spawn((Mesh3d(Handle::default()), GltfMaterialExtras { value: "{}".into() })).id();
        let let_go = move |mut c: Commands| c.entity(e).despawn();
        app.add_systems(Update, (let_go, plain_broadleaf_trees).chain_ignore_deferred());
        app.update();
        assert!(app.world().get_entity(e).is_err());
    }
}

#[cfg(test)]
mod made_water_look_tests {
    use super::*;

    fn look(first: Option<Handle<Image>>) -> FieldMaterial {
        let mut m = FieldMaterial { base: StandardMaterial::default(), extension: LgExt::default() };
        m.extension.t0 = first;
        m
    }

    /// BUG-5e1a7c7d: a harbour room's sheet reads its picture by its own coordinates (a room's water is not placed by the world), and it
    /// is still the zone's sea where the zone's file says sky.
    #[test]
    fn a_room_s_water_under_the_sky_is_noted_as_its_zone_s_sea() {
        for open in [true, false] {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), bevy::scene::ScenePlugin)).init_asset::<FieldMaterial>().init_resource::<MadeWater>().add_systems(Update, record_made_water);
            let mut m = look(None);
            (m.extension.p.kind, m.extension.p.flags) = (KIND_WATER, F_OWN_WATER);
            let sheet = app.world_mut().resource_mut::<Assets<FieldMaterial>>().add(m);
            let scene: Handle<Scene> = app.world().resource::<AssetServer>().load("pieces/aa.glb#Scene0");
            let piece = firered_native_prototype::world_zone::Placed { file: "pieces/aa.glb".into(), at: firered_native_prototype::world_zone::placed([0.; 3]), turn: 0., scale: [1.; 3], shown_when: Vec::new() };
            let key = super::super::zone_scene::stood_key("two_island_harbor", &piece, firered_native_prototype::Cell::default());
            let root = app.world_mut().spawn((SceneRoot(scene), super::super::zone_scene::Stood(key))).id();
            if open {
                app.world_mut().entity_mut(root).insert(super::super::zone_scene::OpenWater);
            }
            app.world_mut().spawn((ChildOf(root), MeshMaterial3d(sheet.clone()), LgSeen));
            app.update();
            assert_eq!(app.world().resource::<MadeWater>().sea_of("two_island_harbor"), open.then_some(&sheet), "open {open}");
        }
    }

    /// berry-pond-again: a made bed has no Let's Go extras, so it keeps its standard material and is noted by it; a sheet by its field material.
    #[test]
    fn a_made_bed_is_noted_by_its_standard_material_and_a_sheet_by_its_field_one() {
        let mut made = MadeWater::default();
        let fields = Assets::<FieldMaterial>::default();
        let standards = Assets::<StandardMaterial>::default();
        let (f, s) = (fields.reserve_handle(), standards.reserve_handle());
        note_made_water(&mut made, "letsgo/route22_bed.glb", None, Some(&s));
        note_made_water(&mut made, "letsgo/route22_water.glb", Some(&f), None);
        note_made_water(&mut made, "letsgo/route22_0.glb", Some(&f), Some(&s));
        assert_eq!(made.bed_of("route22"), Some(&s), "the bed's plain material is its look");
        assert_eq!(made.sea_of("route22"), Some(&f));
        assert!(made.sea_of("route20").is_none() && made.bed_of("route20").is_none(), "the ground file of a map notes nothing");
    }

    /// BUG-5e1a7c7d step 3: the SEAGALLOP's hull wears the torn strip of the harbour it leaves (`wave_com`, kind 6, at the
    /// zone's origin), which lies in the world as the zone's sheet does and holds no water of its own.
    #[test]
    fn a_harbour_s_torn_strip_is_noted_for_the_crossing() {
        let mut made = MadeWater::default();
        let f = Handle::<FieldMaterial>::default();
        let origin = firered_native_prototype::world_zone::placed([0.; 3]);
        let stood = format!("two_island_harbor pieces/a.glb {:.3} {:.3} {:.3}", origin[0], origin[1], origin[2]);
        note_zone_water(&mut made, &stood, &f, KIND_WAVE);
        assert_eq!(made.foam_of("two_island_harbor"), Some(&f));
        assert!(made.sea_of("two_island_harbor").is_none(), "the strip is not the sheet's look");
        assert!(wears_the_crossing(false, true, 0, KIND_WAVE), "a harbour's strip, lit as a room");
        assert!(wears_the_crossing(false, true, F_OWN_WATER, KIND_WATER) && wears_the_crossing(true, false, 0, KIND_WATER));
        assert!(!wears_the_crossing(false, false, F_OWN_WATER, KIND_WATER) && !wears_the_crossing(false, true, 0, KIND_WATER));
    }

    /// water-edge-unmade-maps: a donor's foam strip is noted by its file's field material, a foam file's map is read from its name, and the donor's foam file is held with its water.
    #[test]
    fn a_made_foam_file_is_noted_by_its_field_material() {
        let mut made = MadeWater::default();
        let fields = Assets::<FieldMaterial>::default();
        let f = fields.reserve_handle();
        assert_eq!(foam_file("letsgo/route22_foam.glb"), Some("route22"));
        assert_eq!(foam_file("letsgo/route22_water.glb"), None);
        note_made_water(&mut made, "letsgo/route22_foam.glb", Some(&f), None);
        assert_eq!(made.foam_of("route22"), Some(&f));
        assert!(made.sea_of("route22").is_none(), "foam is not the sheet's look");
        let scenes: std::collections::HashMap<String, Vec<String>> = [("route22".to_string(), vec!["letsgo/route22_0.glb".to_string(), "letsgo/route22_foam.glb".to_string(), "letsgo/route22_water.glb".to_string()])].into();
        assert!(super::super::presentation::donor_water_files_for_test(&["berry_forest".to_string()], &scenes).contains(&"letsgo/route22_foam.glb".to_string()), "the donor's foam file is held with its water");
    }

    #[test]
    fn a_look_is_loaded_when_every_picture_it_names_is_in() {
        let mut images = Assets::<Image>::default();
        let h = images.reserve_handle();
        assert!(look_pictures_loaded(&look(None), &images), "a look that names no picture has none to wait for");
        assert!(!look_pictures_loaded(&look(Some(h.clone())), &images), "a picture still loading");
        let _ = images.insert(h.id(), Image::default());
        assert!(look_pictures_loaded(&look(Some(h)), &images));
    }

    #[test]
    fn the_sea_carried_past_a_zone_s_edge_wears_the_zone_s_own_water() {
        let mut materials = Assets::<FieldMaterial>::default();
        let (sheet, band) = (materials.add(look(None)), materials.add(look(None)));
        let mut made = MadeWater::default();
        // (a made zone's sheet is a piece, pieces/<hash>.glb, laid at the zone's origin: its root's `Stood` names the zone)
        let stood = |zone: &str, file: &str, x: f32, z: f32| {
            let at = firered_native_prototype::world_zone::placed([x, 0., z]);
            let piece = firered_native_prototype::world_zone::Placed { file: file.into(), at, turn: 0., scale: [1.; 3], shown_when: Vec::new() };
            super::super::zone_scene::stood_key(zone, &piece, firered_native_prototype::Cell::default())
        };
        note_zone_water(&mut made, &stood("rock", "pieces/aa.glb", 4., 7.), &sheet, KIND_WATER);
        note_zone_water(&mut made, &stood("route19", "pieces/bb.glb", 0., 0.), &band, KIND_WAVE);
        assert!(made.sea_of("rock").is_none() && made.sea_of("route19").is_none(), "a placed thing's water and a band are no sea");
        note_zone_water(&mut made, &stood("route19", "pieces/bb.glb", 0., 0.), &sheet, KIND_WATER);
        assert_eq!(made.sea_of("route19"), Some(&sheet));
    }

    /// The Memorial Pillar's water is a piece its made file lays at the zone's zero (the row is that file's own): the key the game keeps for
    /// it, the zone drawn here or as a neighbour, is read as the zone's own sheet (BUG-5e1a7b36: the sea past its sides stayed plain).
    #[test]
    fn a_water_piece_at_the_made_file_s_zero_is_the_zone_s_own_sheet() {
        let folder = std::env::temp_dir().join(format!("sea-strip-key-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("models")).unwrap();
        std::fs::write(folder.join("models").join("memorial_pillar.json"),
            r#"{"pieces":[{"model":"pieces/b59371913cdf7fc65e6331ae.glb","at":[0,0,0],"turn":0,"scale":[1,1,1]}],"water":1}"#).unwrap();
        for offset in [firered_native_prototype::Cell(0, 0), firered_native_prototype::Cell(-24, 60)] {
            let drawn = firered_native_prototype::world_zone::drawing(&folder, "memorial_pillar", offset).unwrap();
            let key = super::super::zone_scene::stood_key("memorial_pillar", &drawn[0], offset);
            let sheet = Assets::<FieldMaterial>::default().add(look(None));
            let mut made = MadeWater::default();
            note_zone_water(&mut made, &key, &sheet, KIND_WATER);
            assert_eq!(made.sea_of("memorial_pillar"), Some(&sheet), "{key}");
        }
        std::fs::remove_dir_all(&folder).ok();
    }

    /// BUG-5e1a7c7d: the crossing wears the water of the harbour it leaves, which is that room's own sheet: a made sea under the sky, at
    /// the zone's zero.
    #[test]
    fn a_harbour_room_s_sea_is_recorded_under_the_room_s_name() {
        assert!(sea_placed(KIND_WATER, &serde_json::json!({"water_own": 1}), true));
        let piece = firered_native_prototype::world_zone::Placed { file: "pieces/aa.glb".into(), at: firered_native_prototype::world_zone::placed([0.; 3]), turn: 0., scale: [1.; 3], shown_when: Vec::new() };
        let sheet = Assets::<FieldMaterial>::default().add(look(None));
        let mut made = MadeWater::default();
        note_zone_water(&mut made, &super::super::zone_scene::stood_key("two_island_harbor", &piece, firered_native_prototype::Cell::default()), &sheet, KIND_WATER);
        assert_eq!(made.sea_of("two_island_harbor"), Some(&sheet));
    }

    /// Six Island and Birth Island: the sea changed colour along the zone's edge. Inside it the sheet lies over the made bed, past it over
    /// nothing, because a made zone records its sheet and no bed (BUG-5e1a7bcd).
    #[test]
    fn the_sea_past_a_made_zone_s_edge_has_its_bed_under_it() {
        let mut app = App::new();
        app.init_resource::<MadeWater>().init_resource::<Assets<FieldMaterial>>().init_resource::<Assets<Image>>().add_systems(Update, outer_water_look);
        let bed = app.world_mut().spawn((super::super::presentation::OuterWater { map: "six_island".into(), bed: true }, Visibility::Hidden)).id();
        app.update();
        assert_eq!(app.world().get::<Visibility>(bed), Some(&Visibility::Hidden), "no water of its own: no bed");
        let handle = app.world_mut().resource_mut::<Assets<FieldMaterial>>().add(look(None));
        note_zone_water(&mut app.world_mut().resource_mut::<MadeWater>(), &format!("six_island a {} 1", firered_native_prototype::world_zone::placed([0.; 3]).map(|v| format!("{v:.3}")).join(" ")), &handle, KIND_WATER);
        app.update();
        assert_eq!(app.world().get::<Visibility>(bed), Some(&Visibility::Inherited));
    }

    /// The sheet laid for a map that borrows a donor's water is dressed plain first; it takes the donor's look when it is recorded AND its pictures are in, not before.
    #[test]
    fn a_sheet_made_before_its_donors_look_wears_it_once_recorded_and_loaded() {
        let mut app = App::new();
        app.init_resource::<MadeWater>().init_resource::<Assets<FieldMaterial>>().init_resource::<Assets<Image>>().add_systems(Update, outer_water_look);
        let sheet = app.world_mut().spawn(super::super::presentation::OuterWater { map: "route22".into(), bed: false }).id();
        app.update();
        assert!(app.world().get::<LgSeen>(sheet).is_none(), "no look recorded: the plain colour stays");
        let picture = app.world_mut().resource::<Assets<Image>>().reserve_handle();
        let handle = app.world_mut().resource_mut::<Assets<FieldMaterial>>().add(look(Some(picture.clone())));
        app.world_mut().resource_mut::<MadeWater>().sea.insert("route22".into(), handle.clone());
        app.update();
        assert!(app.world().get::<LgSeen>(sheet).is_none(), "recorded, but its pictures are still loading: not dressed in blotches");
        let _ = app.world_mut().resource_mut::<Assets<Image>>().insert(picture.id(), Image::default());
        app.update();
        assert!(app.world().get::<LgSeen>(sheet).is_some(), "recorded and loaded: dressed");
        assert_eq!(app.world().get::<MeshMaterial3d<FieldMaterial>>(sheet).map(|m| m.0.clone()), Some(handle));
    }
}

#[cfg(test)]
mod own_water_tests {
    #[test]
    fn a_made_world_s_water_asks_for_its_own_colours_by_a_bit_the_shader_reads() {
        let lg = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
        assert_eq!(super::own_water(&lg(r#"{"water_own":1}"#)), super::F_OWN_WATER);
        assert_eq!(super::own_water(&lg(r#"{"kind":5}"#)), 0, "the scenery's water stays as it is");
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        assert!(shader.contains(&format!("const F_OWN_WATER: u32 = {}u;", super::F_OWN_WATER)));
        // (Changed with the water drawn by its own function: the two colours are mixed there, no longer handed to the older water.)
        assert!(shader.contains("let own_water = lg.kind == KIND_WATER && (lg.flags & F_OWN_WATER) != 0u;"));
        assert!(shader.contains("mix(lg.base.rgb, lg.deep.rgb, hollow)"));
    }

    #[test]
    fn a_made_world_s_water_shows_its_flecks_from_the_third_slot() {
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        // (Changed with the water drawn by its own function: the third slot is its crests, two slides of it, read by this water alone.)
        assert!(shader.contains("if (lg.kind == KIND_WATER && !own_water)"), "the made world's water alone");
        assert!(shader.contains("if ((lg.flags & F_T2) != 0u)"), "and only with a picture");
        assert!(shader.contains("textureSampleBias(t2_tex, t2_smp, (uv + s3 * t) * 2.0, lg.mip_bias)"));
    }
}

#[cfg(test)]
mod priority_tests {
    #[test]
    fn a_made_world_s_higher_priority_is_drawn_over_a_lower_one() {
        let bias = |text: &str| super::priority_bias(&serde_json::from_str::<serde_json::Value>(text).unwrap());
        assert_eq!((bias(r#"{"priority":1}"#), bias(r#"{"priority":3}"#)), (1., 3.));
        assert_eq!(bias(r#"{"kind":1}"#), 0., "the scenery's materials stay as they are");
    }
}

#[cfg(test)]
mod soil_mask_tests {
    use super::*;

    /// 2.0.0, BUG-3276ea69: Route 1 was dirt everywhere: the grass lies over the soil by BlendTex's alpha, and the game did not read it.
    #[test]
    fn a_made_world_s_soil_is_opened_by_its_blend_picture_and_takes_no_edge_of_ours() {
        let flagged = serde_json::json!({"soil_mask": 1, "rim": [0.5, 1.0, 0.0]});
        assert_eq!(v4(&flagged["rim"], soil_mask(&flagged)).w, 1.);
        assert_eq!(soil_mask(&serde_json::json!({})), 0.);
        let mut layer = FieldMaterial {
            base: StandardMaterial { alpha_mode: AlphaMode::Blend, ..default() },
            extension: LgExt { p: LgParams { kind: 1, ..Default::default() }, fade: Default::default(), ..Default::default() },
        };
        assert!(with_soil_edge(&layer).is_some(), "an importer's soil layer takes our edge");
        layer.extension.p.rim.w = 1.;
        assert!(with_soil_edge(&layer).is_none(), "Let's Go's own mask is the edge");
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        assert!(shader.contains("if (lg.kind == 1u && lg.rim.w > 0.5) {"));
        assert!(shader.contains("pbr_input.material.base_color.a *= 1.0 - textureSampleBias(t5_tex, t5_smp, in.uv_b, lg.mip_bias).a;"));
    }
}

#[cfg(test)]
mod ground_mix_tests {
    use super::*;

    /// cave-walls-colour: a cliff's top is darkened by its vertex colours (Mt. Moon: half), and the second ground laid over it without
    /// them was as light as the walls. The same for a battle floor's far ring.
    #[test]
    fn a_second_ground_keeps_the_vertex_shade_of_a_cliff_top_and_a_battle_floor() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let block = shader.split("second = textureSampleBias(t1_tex, t1_smp, in.uv, lg.mip_bias).rgb;").nth(1).expect("the second ground").split("mix(pbr_input.material.base_color.rgb, second, n)").next().unwrap();
        assert!(block.contains("#ifdef VERTEX_COLORS") && block.contains("if (lg.kind == KIND_CLIFF || lg.kind == 1u || lg.white.w > 3.5) {") && block.contains("second = second * in.color.rgb;"), "{block}");
    }

    /// Pallet's lawn was one pale picture: Let's Go lays GrassTex02 over GrassTex01 (GroundTex02 over GroundTex01 in the soil) by GrassBlendTex.
    #[test]
    fn a_made_world_s_ground_lays_its_second_picture_by_its_blend_picture() {
        let of = |v: serde_json::Value| ground_mix(&v);
        assert_eq!((of(serde_json::json!({"mix": 1})), of(serde_json::json!({"mix": 2})), of(serde_json::json!({}))), (1., 2., 0.));
        // Read with one kind of line end: a checkout may write two bytes for it, and the lines below are matched across a break.
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        // A cliff's top takes the second ground as a ground does (material-parts d), so the line names both kinds.
        // (A grass card takes it too since the dark leaves on the lawns: it names the same two pictures and blend picture.)
        // (A whole ground, mix 6, has its own rule; a ground reads the blend picture by its own coordinates.)
        assert!(shader.contains("if ((lg.kind == 1u || lg.kind == KIND_CLIFF || lg.kind == KIND_BLEND2) && lg.white.w > 0.5 && lg.white.w < 4.5) {"), "only a ground, a cliff or a card that says so");
        assert!(shader.contains("const KIND_BLEND2: u32 = 4u;") && KIND_BLEND2 == 4);
        assert!(shader.contains("var at = in.world_position.xz * GROUND_MIX_SCALE;") && shader.contains("srgb_encode(textureSampleBias(t4_tex, t4_smp, at, lg.mip_bias).rgb).r"), "the blend picture's own value");
        assert!(shader.contains("if (lg.white.w > 3.5) {\n            at = in.uv_b;"), "a battle floor's at its second coordinates");
        // (5, not 4: a made world's object names its second picture of light 4.)
        assert_eq!(of(serde_json::json!({"mix": 5})), 4.);
        assert!(shader.contains("second = textureSampleBias(t1_tex, t1_smp, in.uv, lg.mip_bias).rgb;") && shader.contains("second = textureSampleBias(t3_tex, t3_smp, in.uv, lg.mip_bias).rgb;"));
    }
}

#[cfg(test)]
mod toon_tests {
    use super::*;

    /// 2.0.0, BUG-11729a3a: the rooms' walls were nearly black: Let's Go lights an object by its own two ramps, and the game did not.
    #[test]
    fn a_made_world_s_object_is_shaded_by_its_ramps() {
        assert_eq!(own_shading(&serde_json::json!({"toon": 1})), 2.);
        assert_eq!(own_shading(&serde_json::json!({"soil_mask": 1})), 1.);
        assert_eq!(own_shading(&serde_json::json!({})), 0.);
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        assert!(shader.contains("fn object_shading("));
        assert!(shader.contains("lg.kind == 0u && lg.rim.w > 1.5"));
    }
}

#[cfg(test)]
mod foam_order_tests {
    /// Of the sheet and the band over it, both blended and at one point, the band is drawn after: `depth_bias` is what says so.
    #[test]
    fn the_banks_white_band_is_drawn_after_the_water_under_it() {
        use super::{band_bias, priority_bias, KIND_WATER, KIND_WAVE};
        assert!(band_bias(KIND_WAVE) > priority_bias(&serde_json::json!({"priority": 3})), "over any sheet's own priority");
        // (Changed with the gym's glass walkway: the water itself is now drawn before the other blended surfaces.)
        assert_eq!(band_bias(0), 0.);
    }

    /// Let's Go's Cerulean Cave draws its water a dull slate blue, dimmed with the cave: no sheet keeps its full colours under a roof. A
    /// place lit whole (Seafoam, Icefall) has full light to give it (zone_scene `an_ice_cave_is_lit_whole_and_every_other_cave_is_not`).
    #[test]
    fn water_is_dimmed_with_its_cave_like_the_floor() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let branch = shader.split("} else if (own_water) {").nth(1).and_then(|rest| rest.split("} else if").next()).expect("the water's branch");
        assert!(!branch.contains("fade_data") && !branch.contains("max(light.r") && !branch.contains("level = 1.0"), "no roof keeps the water bright: {branch}");
        assert!(branch.contains("let light = char_light(pbr_input).full / lg.light_ref;") && branch.contains("water.rgb * light * lg.tune.z"), "the place's own level");
    }

    #[test]
    fn water_takes_the_same_light_level_as_every_other_surface() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains("let light = char_light(pbr_input).full / lg.light_ref;") && shader.contains("out.color = vec4<f32>(water.rgb * light * lg.tune.z, water.a);"), "the sea's light level");
    }

    /// Cerulean gym: the glass walkway stands 0.28 over the pool and both are blended; the pool, one wide sheet, was drawn after the
    /// tiles behind its middle and painted them out (dim shapes under a pale pool). Water is drawn before every other blended surface.
    #[test]
    fn water_is_drawn_before_the_glass_that_stands_in_it() {
        use super::{band_bias, KIND_WATER};
        assert!(band_bias(KIND_WATER) <= -64., "{}", band_bias(KIND_WATER));
    }
}

#[cfg(test)]
mod mip_bias_tests {
    use super::*;

    /// Let's Go's ground, cliffs and many objects name MipMapBias -2: their pictures are read two levels sharper (make_zone: `mip_bias`). Read at the
    /// game's own level the lawn's grain was lost.
    #[test]
    fn a_materials_own_mip_bias_is_read_with_every_picture_of_its() {
        assert_eq!(mip_bias_of(&serde_json::json!({"mip_bias": -2})), -2.);
        assert_eq!(mip_bias_of(&serde_json::json!({})), 0.);
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        assert!(!shader.contains("textureSample(t") && !shader.contains("textureSample(cloud"), "a picture read at the game's level alone");
        assert!(shader.contains("textureSampleBias(pbr_bindings::base_color_texture") && shader.contains("view.mip_bias + lg.mip_bias"), "the first picture");
    }
}

#[cfg(test)]
mod lawn_tests {
    use super::*;

    const WHITE: [f32; 4] = [1.; 4];

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    fn shader_of_the_lawn() -> String {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        shader.split("fn ground_whole(").nth(1).expect("one rule for a whole ground").split("\n}").next().unwrap().to_owned()
    }

    /// BUG-352e0dbe: Let's Go's ground program: the vertex colour is a painted tint and the mask picture alone says where soil lies. Ours read
    /// its red as a soil weight and laid half a path over bright grass (a pale stripe along every path).
    #[test]
    fn the_mask_alone_says_where_soil_lies() {
        let (grass, soil) = ([[0.2, 0.6, 0.1]; 2], [[0.5, 0.4, 0.3]; 2]);
        let tint = [0.51, 0.76, 1.0, 1.0];
        let shaded = |of: [f32; 3]| [of[0] * tint[0], of[1] * tint[1], of[2] * tint[2]];
        assert!(close(lg_ground(grass, soil, 0.5, [1., 1., 1., 0.], tint, [0.; 3]), shaded(soil[0])));
        assert!(close(lg_ground(grass, soil, 0.5, [1., 1., 1., 1.], tint, [0.; 3]), shaded(grass[0])));
    }

    #[test]
    fn both_pictures_of_a_pair_take_the_tint_and_the_mask_s_colour() {
        let got = lg_ground([[1., 0., 0.], [0., 1., 0.]], [[0.; 3]; 2], 0.25, [0.5, 0.5, 0.5, 1.], [0.8, 0.8, 0.8, 1.], [0.; 3]);
        assert!(close(got, [0.75 * 0.4, 0.25 * 0.4, 0.]), "{got:?}");
        let rule = shader_of_the_lawn();
        assert!(rule.contains("mask.rgb * in.color.rgb * mix(soil.rgb, grass.rgb, mask.a)"), "{rule}");
    }

    #[test]
    fn alpha_light_shows_as_far_as_the_vertex_is_clear() {
        let dark = [[0.; 3]; 2];
        assert!(close(lg_ground(dark, dark, 0., WHITE, [1., 1., 1., 0.5], [0.2, 0.4, 0.6]), [0.1, 0.2, 0.3]));
        assert!(close(lg_ground(dark, dark, 0., WHITE, WHITE, [0.2, 0.4, 0.6]), [0.; 3]));
        assert!(shader_of_the_lawn().contains("lg.deep.rgb * (1.0 - in.color.a)"));
    }

    /// The blend picture is read at the ground's first coordinates x 0.3, not by the place in the world.
    #[test]
    fn a_ground_reads_its_blend_picture_by_its_own_coordinates() {
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains("const GROUND_BLEND_REPEAT: f32 = 0.3;"));
        assert!(shader_of_the_lawn().contains("ground_blend_at(in.uv)") && !shader_of_the_lawn().contains("world_position"));
        let old = shader.split("var second: vec3<f32>;").next().unwrap().rsplit("lg.white.w > 0.5").next().unwrap().to_owned();
        assert!(old.contains("if (lg.kind == 1u || lawn_top(lg.kind, lg.white.w, in.world_normal)) {\n            at = ground_blend_at(in.uv);"), "{old}");
    }

    #[test]
    fn a_whole_ground_s_mark_is_its_own() {
        assert_eq!(ground_mix(&serde_json::json!({"mix": 6})), 5.);
    }
}

#[cfg(test)]
mod swap_wait_tests {
    /// A player's log does not grow: the line is the look program's alone, and once in 30 frames (a wait of a second is said: a send-out's flame, BUG-5e1a7be0).
    #[test]
    fn swap_wait_line_is_said_to_the_look_program_only_and_seldom() {
        let why = || "textures [2] not taken".to_string();
        assert_eq!(super::swap_wait_line(false, 120, Some("Body"), "models/x.glb", &why), None);
        assert_eq!(super::swap_wait_line(true, 121, Some("Body"), "models/x.glb", &why), None);
        assert_eq!(super::swap_wait_line(true, 150, Some("Body"), "models/x.glb", &why).as_deref(), Some("[swap-wait] Body of models/x.glb: textures [2] not taken"));
    }
}

#[cfg(test)]
#[path = "letsgo_material_sea_place_tests.rs"]
mod sea_place_by_world_tests;

#[cfg(test)]
#[path = "letsgo_material_soil_sort_tests.rs"]
mod soil_sort_tests;
