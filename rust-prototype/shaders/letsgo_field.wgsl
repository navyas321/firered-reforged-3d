// Stand-in for the original assets/shaders/letsgo_field.wgsl, which was never
// published: the repo's .gitignore excludes assets/, so the author's file is unknown.
// Without any shader every Let's Go material (ground, houses, characters, battle stages) fails
// to render, because letsgo_material::swap always moves glTF materials with `lg` extras onto
// FieldMaterial and only toggles the F_ON flag.
//
// What this version does:
// - every material goes through Bevy's standard PBR lighting; tools/letsgo/gf2glb.py already
//   bakes the ground split, cliffs and tree ramps into the glTF base colour, so this matches
//   the importer's own approximation;
// - honours the importer's alpha-test threshold (`discard`);
// - draws the sky dome unlit (still through post-lighting processing);
// - with Settings H (F_ON) adds the material's own rim colour and the overall gain (`tune`);
// - people are shaded the Let's Go way (letsgo_material::char_flags), and with `--char-shading letsgo` (hidden) Pokemon too,
//   instead of with PBR (BL-2946): the lit side is the colour texture, the shaded side the shadow-colour
//   texture (t1), the back the shadow colour times the material's deep-shadow colour, blended by the
//   material's light table (t3) at the sun's angle and shadow. A material without a shadow-colour
//   texture (people) gets one derived from its colour: darker and more saturated, by the median
//   relation of Let's Go's own shadow textures to their colour textures. The rim is the surface's own
//   colour times the material's rim colour, never plain white.
// - by default (BL-2954 / D-49) Pokemon
//   keep the classic lighting's brightness at every pixel, so shadows fall exactly as in classic, but
//   take their colour from their own texture: on the lit side its hue and saturation, on the shaded side
//   the same hue with the saturation raised as Let's Go's own shadow textures raise it; the rim keeps
//   classic's brightness in the texture's own colour. Classic greys the shade because colourless light (the white rim, the reflections)
//   is added on top of a dimmed texture.
// It does not reproduce Let's Go's multi-layer blends; a made world's water scrolls and is put together from its own numbers.
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
}
// Only fragment_shader() is overridden, so this file runs in the forward pass; the PREPASS branch
// is the standard Bevy template kept for safety.
#ifdef PREPASS_PIPELINE
#import bevy_pbr::{
    prepass_io::{VertexOutput, FragmentOutput},
    pbr_deferred_functions::deferred_output,
}
#else
#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::PbrInput,
    pbr_types,
    pbr_bindings,
    mesh_view_bindings as view_bindings,
    mesh_view_bindings::globals,
    mesh_view_types,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    shadows,
}
#endif

// Must match LgParams in src/letsgo_material.rs.
struct LgParams {
    kind: u32,
    flags: u32,
    alpha_cut: f32, // LgParams.discard (`discard` is a WGSL keyword)
    light_ref: f32,
    shadow: vec4<f32>,
    rim_color: vec4<f32>,
    rim: vec4<f32>,
    base: vec4<f32>,
    deep: vec4<f32>,
    scroll_a: vec4<f32>,
    scroll_b: vec4<f32>,
    tune: vec4<f32>,
    white: vec4<f32>, // x: mix of the lit colour to white (the evolution scene); y: the stars' strength (sky dome only); z: how much darker a model is drawn (night)
    // A stat change's stripes (FireRed's StatsChangeAnimation) over a character: x how much they show, y how far they have scrolled
    // (metres), z one tile's length (metres), w 1 for the downward arrows; then the field, the arrows' edge and their middle.
    stripe: vec4<f32>,
    stripe_field: vec4<f32>,
    stripe_edge: vec4<f32>,
    stripe_middle: vec4<f32>,
    gleam: vec4<f32>, // rgb: the highlight's colour (lightColor); w: its strength; 0 none (make_zone `gleam`)
    mip_bias: f32, // Let's Go's MipMapBias of the material; 0 none (make_zone `mip_bias`)
    conifer_green: vec4<f32>, // FieldTreeShader02: rgb GreenColor; w 1 marks the material (letsgo_material.rs `conifer`)
    conifer_light: vec4<f32>, // rgb DirlightColor
    conifer_rim: vec4<f32>, // rgb rimColor02
    auto_colour: vec4<f32>, // AutoShadow: rgb ShadowColor, w Shadow_Strangth (0: none)
    auto_range: vec4<f32>, // x Shadow_Min, y Shadow_Max
    glass_top: vec4<f32>, // FieldWindowShader: rgb Color01 - Color02; w 1 marks the material (letsgo_material.rs `glass`)
    glass_edge: vec4<f32>, // x Min, y Max, z Intensity
    own_law: vec4<f32>, // the healing machine's ball (w 1: x glow strength) or screen pane (w 2: y streak level, z size)
    fourth: f32, // 1 on a room's fourth wall (LgParams.fourth)
}

// TD-7: a field of stars over the dome, by direction (so they stand still in the world while the camera turns): one possible star
// to a cell of about 2.2 degrees, kept for about one cell in nine, at a jittered place, a few different sizes and brightnesses,
// none under the horizon (and fading in just above it).
fn star_hash(p: vec2<f32>) -> vec3<f32> {
    var q = fract(vec3<f32>(p.x * 0.1031, p.y * 0.1030, p.x * 0.0973));
    q = q + dot(q, q.yzx + 33.33);
    return fract((q.xxy + q.yzz) * q.zyx);
}
fn stars(d: vec3<f32>) -> f32 {
    let size = 0.039;
    let g = vec2<f32>(atan2(d.z, d.x), asin(clamp(d.y, -1.0, 1.0))) / size;
    let cell = floor(g);
    let h = star_hash(cell);
    if (h.x < 0.89) {
        return 0.0;
    }
    let at = vec2<f32>(0.2 + 0.6 * h.y, 0.2 + 0.6 * h.z);
    let dist = length(fract(g) - at);
    let radius = mix(0.07, 0.17, h.y);
    let twinkle = 0.75 + 0.25 * sin(globals.time * (1.0 + 3.0 * h.z) + h.x * 40.0);
    return smoothstep(radius, radius * 0.3, dist) * mix(0.5, 1.0, h.z) * twinkle * smoothstep(0.02, 0.15, d.y);
}

// The tile of FireRed's stat stripes (graphics/battle_anims/masks/stat.png, 32 by 32 pixels, two arrows across): a field with
// arrows pointing up (or down), an edge round each and a lighter middle. Drawn here as the arrow shape, in the palette's own colours.
fn stat_stripes(uv: vec2<f32>, down: bool) -> vec3<f32> {
    let x = fract(uv.x * 2.0) * 16.0;
    var y = fract(uv.y) * 32.0;
    if (down) {
        y = 32.0 - y;
    }
    let d = abs(x - 8.0);
    var m = -1.0;
    if (d <= 8.0) {
        let line = 4.0 + 1.1 * d;
        m = min(y - line, line + 8.0 - y);
    }
    m = max(m, min(2.5 - d, min(y - 4.0, 26.0 - y)));
    var col = lg.stripe_field.rgb;
    if (m > 0.0) {
        col = mix(lg.stripe_edge.rgb, lg.stripe_middle.rgb, smoothstep(0.0, 3.0, m));
    }
    return col;
}

// S-12: ONE buffer shared by every field material (letsgo_material::fade writes it once a frame, no material changes).
struct FadeData {
    a: vec4<f32>, // xyz the camera's eye, w the fade's strength
    b: vec4<f32>, // xyz the player's head, w the radius round the line from the eye to it
    c: vec4<f32>, // a battle on the world: xyz the camera's place on the ground, w the strip's half width
    d: vec4<f32>, // xyz the foe's person's place, w 1 while the battle's strip clears the encounter grass
    e: vec4<f32>, // x how far everything is faded toward red (SWEET SCENT: BeginNormalPaletteFade), 0 to 1
    shade: vec4<f32>, // the field weather's shade (field_weather.c ApplyGammaShift): x taken off by the normal gamma table (the world), y by the alt table (object events)
    f: vec4<f32>, // x how far a solid thing on the line may be thinned: 0.85 under an open sky, 1 in a map with no sky (letsgo_material::fade_most)
    sea: vec4<f32>, // xy what a world position is moved by to read the made sea's picture (zone_scene::sea_frames)
    others: array<vec4<f32>, 12>, // people and items near RED that are looked at as he is (cutaway::others): xyz the point, w 1 when used
}
@group(#{MATERIAL_BIND_GROUP}) @binding(115) var<storage, read> fade_data: FadeData;

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> lg: LgParams;
// A room's open side follows the eye (near_side.rs, BUG-5e1a7c5d): four words (the grid's width, rows, whether the rule is on, one
// spare), then one a cell, cell (x, z) at (x + 1) + (z + 1) * NEAR_SIDE: near_side::packed's bits.
@group(#{MATERIAL_BIND_GROUP}) @binding(116) var<storage, read> near_table: array<u32>;
const NEAR_HEAD: u32 = 4u;
const NEAR_SIDE: i32 = 128;
const NEAR_LOW: f32 = 0.25;

// near_side::drawn, turned about: whether this point of a face is not drawn for the eye.
fn near_cut(p: vec3<f32>, n: vec3<f32>, eye: vec3<f32>, fourth: bool) -> bool {
    if (near_table[2] != 1u) {
        return fourth;
    }
    if (fourth && eye.z > p.z) {
        return true;
    }
    let grid = vec2<i32>(i32(near_table[0]), i32(near_table[1]));
    let at = vec2<i32>(floor(p.xz - n.xz * 0.01 + vec2<f32>(0.5)));
    let c = clamp(at, vec2<i32>(-1), grid);
    let word = near_table[NEAR_HEAD + u32(c.x + 1 + (c.y + 1) * NEAR_SIDE)];
    let xk = word & 3u;
    let zk = (word >> 10u) & 1u;
    if (xk == 0u && zk == 0u) {
        return false;
    }
    if (p.y - (f32((word >> 19u) & 255u) - 64.0) / 16.0 <= NEAR_LOW) {
        return false;
    }
    let e = eye.xz + vec2<f32>(0.5);
    let xe = f32((word >> 2u) & 255u) - 2.0;
    let ze = f32((word >> 11u) & 255u) - 2.0;
    let across = xk == 0u || (xk == 1u && e.x < xe) || (xk == 2u && e.x > xe);
    return across && (zk == 0u || e.y < ze);
}
// Water (KIND_WATER): t0..t3 = Let's Go's four wave pictures, t4 = its normal map (the sea's glints).
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var t0_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var t0_smp: sampler;
// Characters: t1 = shadow-colour texture (ColSdw0Tex), t3 = light table (LightTblTex).
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var t1_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var t1_smp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var t3_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(108) var t3_smp: sampler;
// Gas (KIND_GAS): t2 = the mask atlas (Mask0Texture), t4 and t5 = the fill's two smoke textures.
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var t2_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var t2_smp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(109) var t4_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(110) var t4_smp: sampler;
// The cloud picture Let's Go lays over its field along the light (LightProjMap): given only to a model under the open sky.
@group(#{MATERIAL_BIND_GROUP}) @binding(113) var cloud_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(114) var cloud_smp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(111) var t5_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(112) var t5_smp: sampler;

// Texture-present bits (1 << slot) and switches; must match src/letsgo_material.rs.
const F_T0: u32 = 1u;
const F_T1: u32 = 2u;
const F_T3: u32 = 8u;
const F_ON: u32 = 256u;
const F_LETSGO_CHAR: u32 = 4096u;
const F_LOOK_ALBEDO: u32 = 8192u;
const F_LOOK_LIGHT: u32 = 16384u;
const F_CLASSIC_COLOUR: u32 = 32768u;
const F_CLOUD: u32 = 2048u;
const F_FOLIAGE: u32 = 65536u;
const F_EYE: u32 = 131072u;
const F_PAINTED_DARKS: u32 = 262144u;
const F_GRASS: u32 = 524288u;
const F_BUILDING: u32 = 1048576u;
// The player's own materials (letsgo_material.rs F_SCENT_KEEP): SWEET SCENT's red leaves out exactly his sprite's palette.
const F_SCENT_KEEP: u32 = 2097152u;
// The importer's made rock worn as the plain material wore it (letsgo_material.rs F_PLAIN): neither SWEET SCENT's red nor the weather's shade.
const F_PLAIN: u32 = 1073741824u;
// A person's or Pokemon's material drawn with a plain material (letsgo_material.rs F_SCENT_OBJECT): SWEET SCENT reddens it as an object.
const F_SCENT_OBJECT: u32 = 4194304u;
// Leaves (letsgo_material.rs F_LEAVES, D-862): a tree, hedge or potted plant, cleared whole in front of the lens at any height.
const F_LEAVES: u32 = 8388608u;
const F_POOL: u32 = 33554432u;
// A Let's Go grass card (letsgo_material.rs is_grass_card): lit by its own normal on both faces.
const F_CARD: u32 = 67108864u;
// A flat ground or paving piece (letsgo_material.rs F_FLAT): the camera-line fade below never thins it, unless it lies within 0.6 of his head or above (a ledge's grass top between a high camera and him, cutaway::flat_spared).
const F_FLAT: u32 = 134217728u;
// The soil layer's edge (letsgo_material.rs F_SOIL and soil_edge, which this is): a ground's second, see-through layer takes its alpha (the soil weight) moved by the
// grey cloud picture (slot 4, 0.5 when absent) read at the pixel's place in the world, then cut between SOIL_LO and SOIL_HI.
const F_SOIL: u32 = 2147483648u;
const SOIL_LO: f32 = 0.4;
const SOIL_HI: f32 = 0.8;
const SOIL_AMP: f32 = 0.4;
const SOIL_CLOUD_SCALE: f32 = 0.25;
// 2.0.0: repeats of the ground's blend picture per world unit (one cell): one picture over eight cells. Our scale: the material names none.
const GROUND_MIX_SCALE: f32 = 0.125;
// Let's Go reads a ground's blend picture at its first coordinates times this.
const GROUND_BLEND_REPEAT: f32 = 0.3;
// A Let's Go hedge (letsgo_material.rs F_HEDGE, FieldTreeShader01): its cards take the material's rim colour (foliage_shading).
const F_HEDGE: u32 = 268435456u;
// The same bit marks exactly the Pokemon materials (letsgo_material::keeps_painted_darks: kind CHAR, a shader starting "Poke"):
// the colour-pop rule below is theirs.
const F_POKEMON: u32 = 262144u;
const KIND_TREE: u32 = 3u;
const KIND_BLEND2: u32 = 4u;
const KIND_WATER: u32 = 5u;
const KIND_WAVE: u32 = 6u;
const KIND_SKY: u32 = 7u;
const KIND_CHAR: u32 = 8u;
const KIND_CLIFF: u32 = 2u;
const KIND_GAS: u32 = 10u;
const KIND_FIRE: u32 = 9u;
const F_T2: u32 = 4u;
const F_T4: u32 = 16u;
const F_T5: u32 = 32u;
// Rule C: made rock whose vertex stage lowers it (letsgo_lowered.wgsl); the camera-line fade never thins it.
const F_LOWERED: u32 = 64u;
// 2.0.0: a made world's water, drawn from its material's own numbers (letsgo_material::own_water, water_params).
const F_OWN_WATER: u32 = 128u;
// Let's Go's camera looks down 48 degrees, ours 32: the difference, in radians (letsgo_material::WATER_EYE_LIFT).
const WATER_EYE_LIFT: f32 = 0.279;
// The white band's slide (letsgo_material::BAND_RATE), in picture widths a second. The sheet's own pace is in its material's numbers
// (letsgo_material::water_rate).
const BAND_RATE: f32 = 0.25;
// The game turns the picture of this material (letsgo_material::picture_turn).
const F_V_TURNED: u32 = 536870912u;
// Gas: how see-through at most, its colours' gain against the sun-lit white level, and the two smoke layers'
// speeds in texture widths per second (slow, in different directions).
const GAS_ALPHA: f32 = 0.95;
const GAS_GAIN: f32 = 1.6;
// The near side of the gas shell: this see-through against its far side.
const GAS_NEAR_SIDE: f32 = 0.2;
const GAS_SPEED_A: vec2<f32> = vec2<f32>(0.035, -0.06);
const GAS_SPEED_B: vec2<f32> = vec2<f32>(-0.05, -0.1);
// The flame's v runs 0 at the tip to 1 at the base (Charmander: v against height -1.000). The pictures are read at uv + speed * time, so a positive y
// moves their content toward v = 0, the tip: the flame flows up.
const FIRE_SPEED_A: vec2<f32> = vec2<f32>(0.0, 0.4);
const FIRE_SPEED_B: vec2<f32> = vec2<f32>(0.05, 0.7);
// A masked flame (design/FIRE-MASK-1221.md): the pixel is thrown away where its two mask pictures together fall under this (letsgo_material::flame_cut).
const FLAME_CUT: f32 = 0.5;
const PI: f32 = 3.141592653589793;
const LUMA: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);
// In a cast shadow a surface reads at most this far round the light table (the shadow-colour band).
const SHADOW_SIDE: f32 = 0.45;
// Derived shadow colour (no shadow-colour texture): the median relation of Let's Go's own shadow
// textures to their colour textures over 501 Pokemon materials, in linear light: 0.64 times the
// luminance and 1.33 times the saturation (a 1.55 mix away from grey gives that).
const DERIVED_DARK: f32 = 0.64;
const DERIVED_SAT: f32 = 1.55;
// A Pokemon or person under a tree or a house: Let's Go's own picture (Viridian Forest) has a white shirt at
// 0.44 of the same shirt in the sun, linear; the shadow colour alone gives 0.64 (DERIVED_DARK).
const CAST_DIM: f32 = 0.69;
// How far toward the sun a caster has to be to count as something over the model: nearer is the model itself.
const SELF_CLEAR: f32 = 1.5;
// Foliage's shaded side: this bright against its lit side (Let's Go's trees keep their shade light).
const FOLIAGE_SHADE: f32 = 0.8;
const FOLIAGE_GAIN: f32 = 1.0;

#ifndef PREPASS_PIPELINE
// The light table stores its band weights as plain bytes; Bevy loads it as an sRGB colour image.
fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

fn srgb_decode(d: vec3<f32>) -> vec3<f32> {
    let lo = d / 12.92;
    let hi = pow((max(d, vec3<f32>(0.0)) + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, d <= vec3<f32>(0.04045));
}

// How far round the light table a surface is (0 facing the sun, 1 facing away; the sun's shadow
// holds it in the shadow band), weighted over the directional lights by brightness, and their summed
// colour (with the ambient light) for the brightness of a fully lit surface.
struct CharLight {
    turn: f32,
    facing: f32,
    full: vec3<f32>,
    open: f32, // how much of the light no cast shadow takes (1 all of it)
}

const LIGHT2_TO: vec3<f32> = vec3<f32>(-0.536618, 0.768723, 0.348003);

fn char_light(pbr_input: PbrInput) -> CharLight {
    let view_z = dot(vec4<f32>(
        view_bindings::view.view_from_world[0].z,
        view_bindings::view.view_from_world[1].z,
        view_bindings::view.view_from_world[2].z,
        view_bindings::view.view_from_world[3].z
    ), pbr_input.world_position);
    var turn = 0.0;
    var facing = 0.0;
    var weight = 0.0;
    var open = 0.0;
    var full = view_bindings::lights.ambient_color.rgb;
    let n = view_bindings::lights.n_directional_lights;
    // A tree's and an outdoor object's turn is read against Let's Go's own light for it (`white.z`: LightSetNo 2), not the shadow light: by the
    // shadow light a pitched roof came out lit where Let's Go shades it.
    let own = fade_data.f.x < 1.0 && (lg.kind == KIND_TREE || (lg.kind == 0u && lg.white.z > 0.5));
    for (var i: u32 = 0u; i < n; i = i + 1u) {
        let light = &view_bindings::lights.directional_lights[i];
        let w = max(dot((*light).color.rgb, LUMA), 1e-4);
        var shadow = 1.0;
        if ((pbr_input.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u
                && ((*light).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
            shadow = shadows::fetch_directional_shadow(i, pbr_input.world_position, pbr_input.world_normal, view_z);
        }
        let half = 0.5 + 0.5 * dot(pbr_input.N, select((*light).direction_to_light.xyz, LIGHT2_TO, own));
        facing += w * half;
        turn += w * (1.0 - mix(min(half, SHADOW_SIDE), half, shadow));
        weight += w;
        open += w * shadow;
        full += (*light).color.rgb / PI;
    }
    var out: CharLight;
    out.turn = select(0.5, turn / weight, weight > 0.0);
    out.facing = select(0.5, facing / weight, weight > 0.0);
    out.full = full * view_bindings::view.exposure;
    out.open = select(1.0, open / weight, weight > 0.0);
    return out;
}

// How much of the sun gets past everything further than SELF_CLEAR toward it (1 all of it): the shadow map read
// at a point that far up the ray, so a tree or a house counts and the model's own shadow on itself does not.
fn far_open(pbr_input: PbrInput) -> f32 {
    let view_z = dot(vec4<f32>(
        view_bindings::view.view_from_world[0].z,
        view_bindings::view.view_from_world[1].z,
        view_bindings::view.view_from_world[2].z,
        view_bindings::view.view_from_world[3].z
    ), pbr_input.world_position);
    var open = 0.0;
    var weight = 0.0;
    let n = view_bindings::lights.n_directional_lights;
    for (var i: u32 = 0u; i < n; i = i + 1u) {
        let light = &view_bindings::lights.directional_lights[i];
        let w = max(dot((*light).color.rgb, LUMA), 1e-4);
        var shadow = 1.0;
        if ((pbr_input.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u
                && ((*light).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
            let up = vec4<f32>((*light).direction_to_light.xyz * SELF_CLEAR, 0.0);
            shadow = shadows::fetch_directional_shadow(i, pbr_input.world_position + up, pbr_input.world_normal, view_z);
        }
        open += w * shadow;
        weight += w;
    }
    return select(1.0, open / weight, weight > 0.0);
}

// Classic with coloured shade (BL-2954): the classic colour `c` keeps its brightness (luminance) at
// every pixel and takes its hue and saturation from the colour texture, richer where the surface turns
// from the sun.
fn classic_colour(c: vec3<f32>, in: VertexOutput, pbr_input: PbrInput) -> vec3<f32> {
    let col = pbr_input.material.base_color.rgb;
    let turn = char_light(pbr_input).turn;
    var tint: vec3<f32>;
    if ((lg.flags & F_POKEMON) != 0u) {
        tint = pokemon_colour(col, in, turn);
    } else {
        let shade = smoothstep(0.35, 0.6, turn);
        let grey = dot(col, LUMA);
        let rich = max(vec3<f32>(grey) + (col - vec3<f32>(grey)) * DERIVED_SAT, vec3<f32>(0.0));
        tint = mix(col, rich, shade);
    }
    let t = dot(tint, LUMA);
    if (t < 1e-4) {
        return c;
    }
    // The tint is the texture's own colour: the light's colour (the hour's) is laid on it again, or a Pokemon alone stands as under
    // white light beside people who are warm at dusk.
    let light = char_light(pbr_input).full;
    let out = tint * (dot(c, LUMA) / t) * (light / max(dot(light, LUMA), 1e-4));
    if ((lg.flags & F_POKEMON) != 0u) {
        // A bright, saturated colour must not clip channel by channel (an orange's red past 1.0 while its green keeps
        // rising turns it salmon, a yellow lemon): over 1.0 the whole colour scales down, its hue and saturation kept.
        return out / max(1.0, max(out.r, max(out.g, out.b)));
    }
    return out;
}

// A Pokemon's colour where it stands (colour pop): Let's Go's own mix of its two pictures. The colour picture alone is the
// pastel of the sun-lit band; Let's Go draws a surface from the colour picture where it faces the light and from the
// shadow-colour picture (a richer colour of the same hue, 1.33 times the saturation at the median of 501 materials) as it
// turns away, by the light table, read over the visible half of the turn (the surface's N.L from 1 to 0 is the table's
// whole width). The brightness stays the classic lighting's (classic_colour), so the shadows fall as they always did.
fn pokemon_colour(col: vec3<f32>, in: VertexOutput, turn: f32) -> vec3<f32> {
    var uv = vec2<f32>(0.0);
#ifdef VERTEX_UVS_A
    uv = in.uv;
#endif
    var sdw: vec3<f32>;
    if ((lg.flags & F_T1) != 0u) {
        // (the material's own colour is on it as on the lit side: a move's tint multiplies that colour, SUPERPOWER's gold)
        sdw = textureSampleBias(t1_tex, t1_smp, uv, lg.mip_bias).rgb * pbr_bindings::material.base_color.rgb;
    } else {
        let dark = col * DERIVED_DARK;
        let grey = dot(dark, LUMA);
        sdw = max(vec3<f32>(grey) + (dark - vec3<f32>(grey)) * DERIVED_SAT, vec3<f32>(0.0));
    }
    let across = clamp(2.0 * turn, 0.0, 1.0);
    var lit = 1.0 - smoothstep(0.2, 1.0, across);
    if ((lg.flags & F_T3) != 0u) {
        lit = srgb_encode(textureSampleLevel(t3_tex, t3_smp, vec2<f32>(clamp(across, 0.002, 0.998), 0.5), 0.0).rgb).r;
    }
    return mix(sdw, col, lit);
}

// Foliage (BL-3047 LS-14a): Let's Go's trees and tall grass shade as one soft mass. The importer gave
// canopies rounded normals; both sides of a leaf card use them as they are (no flip for the back face, which
// is what made leaf cards read as dark shards), the light falls off over a wide soft step, and the shaded
// side is the colour tinted by the material's own shadow colour at the same brightness as Let's Go's.
fn foliage_shading(in: VertexOutput, pbr_input: PbrInput) -> vec3<f32> {
    var p = pbr_input;
    p.N = normalize(in.world_normal);
    let l = char_light(p);
    var col = pbr_input.material.base_color.rgb;
    if (lg.kind == KIND_TREE && (lg.flags & F_T1) != 0u) {
        // Let's Go's tree shader: the crown is painted by height from its ramp (Texture02, light at the top,
        // deep at the foot), read at the model's second coordinates with v counted from the bottom. The importer
        // baked the ramp's middle plus the leaf's detail into the base colour: the detail is kept at half strength.
        var at = vec2<f32>(0.5, 0.5);
#ifdef VERTEX_UVS_B
        at = vec2<f32>(in.uv_b.x, 1.0 - clamp(in.uv_b.y, 0.0, 1.0));
#endif
        let ramp = textureSampleLevel(t1_tex, t1_smp, at, 0.0).rgb;
        let mid = textureSampleLevel(t1_tex, t1_smp, vec2<f32>(at.x, 0.5), 0.0).rgb;
        col = max(ramp + (col - mid) * 0.5, vec3<f32>(0.0));
    }
    // rim.w -1 (FieldTreeShader01, 04, 05): the program adds the rim colour in its band, plain (the hedge times the vertex colour), then shades.
    if (lg.rim.w < -0.5) {
        let ndv = saturate(abs(dot(p.N, pbr_input.V)));
        let band = saturate((1.0 - ndv - lg.rim.x) / max(max(lg.rim.x, lg.rim.y) - lg.rim.x, 1e-4)) * lg.rim.z;
        var added = lg.rim_color.rgb * band;
#ifdef VERTEX_COLORS
        if ((lg.flags & F_HEDGE) != 0u) {
            added = added * in.color.rgb;
        }
#endif
        col = col + added;
    }
    let lit = 1.0 - smoothstep(0.3, 0.7, l.turn);
    let s = lg.shadow.rgb;
    let tint = s / max(dot(s, LUMA), 1e-4);
    let sdw = col * tint * FOLIAGE_SHADE;
    // As bright as the scene's sun-lit white makes the texture (no extra gain: the material's tune is for
    // people and Pokemon).
    let level = l.full / lg.light_ref * FOLIAGE_GAIN;
    var seen = (col * lit + sdw * (1.0 - lit)) * level;
    if (lg.kind == KIND_TREE && (lg.flags & F_T3) != 0u) {
        // Let's Go's crown shade: the material's ShadowToonTable read by the half-lambert, which a cast shadow holds in the shade band;
        // where the table says shade the leaf is multiplied by the material's Shadow_Color. Its lightToonTable is a highlight, black but
        // at the lit end: never the shade (a fir drawn by it was near black all over).
        let at = vec2<f32>(clamp(1.0 - l.turn, 0.002, 0.998), 0.5);
        let high = srgb_encode(textureSampleLevel(t3_tex, t3_smp, at, 0.0).rgb).r;
        seen = col * mix(lg.shadow.rgb, vec3<f32>(1.0), high) * level;
    }
    return seen;
}

// Conifers and flower bushes by Let's Go's own program for FieldTreeShader02 (letsgo_material.rs `conifer` is this rule): the green of
// a fir is added to its dark body through Texture02, the mask of the tufts' tips. Read with the first picture's sampler (slot 1's own is
// clamped for ramps, and a fir's coordinates run past 1).
fn conifer_shading(in: VertexOutput, pbr_input: PbrInput) -> vec3<f32> {
    var p = pbr_input;
    p.N = normalize(in.world_normal);
    let l = char_light(p);
    var body = pbr_input.material.base_color.rgb;
    var mask = vec3<f32>(0.0);
#ifndef BINDLESS
#ifdef VERTEX_UVS_A
    let uv = (pbr_bindings::material.uv_transform * vec3<f32>(in.uv, 1.0)).xy;
    body = textureSampleBias(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, uv, view_bindings::view.mip_bias + lg.mip_bias).rgb * pbr_bindings::material.base_color.rgb;
    mask = textureSampleBias(t1_tex, pbr_bindings::base_color_sampler, uv, view_bindings::view.mip_bias + lg.mip_bias).rgb;
#endif
#endif
    var vertex = vec4<f32>(1.0);
#ifdef VERTEX_COLORS
    vertex = in.color;
#endif
    let at = vec2<f32>(clamp(1.0 - l.turn, 0.002, 0.998), 0.5);
    var lit = 1.0 - smoothstep(0.3, 0.7, l.turn);
    if ((lg.flags & F_T3) != 0u) {
        lit = srgb_encode(textureSampleLevel(t3_tex, t3_smp, at, 0.0).rgb).r;
    }
    var table_light = 0.0;
    if ((lg.flags & F_T4) != 0u) {
        table_light = srgb_encode(textureSampleLevel(t4_tex, t4_smp, at, 0.0).rgb).r;
    }
    let ndv = saturate(abs(dot(p.N, pbr_input.V)));
    let rim = saturate((1.0 - ndv - lg.rim.x) / max(max(lg.rim.x, lg.rim.y) - lg.rim.x, 1e-4)) * lg.rim.z;
    let rim_two = 1.0 - saturate((1.0 - ndv) / 0.6);
    let sum = body + mask * (lg.rim_color.rgb * rim + lg.conifer_rim.rgb * rim_two + lg.conifer_light.rgb * table_light);
    let seen = mix(lg.conifer_green.rgb, vertex.rgb * sum, vertex.a) * mix(lg.shadow.rgb, vec3<f32>(1.0), lit);
    return seen * (l.full / lg.light_ref * FOLIAGE_GAIN) * lg.tune.z;
}

// An eye (BL-3222) keeps its painted darks: the rim adds the same light to a near-black pupil as to a bright iris,
// so an eye material has none (and no specular, set where the material is made).
// cutaway::rock_amount: how much of made rock at `p` stands in front of RED (`head`) as the camera at `eye` sees him.
fn rock_near(eye: vec3<f32>, head: vec3<f32>, p: vec3<f32>) -> f32 {
    let line = head - eye;
    let rel = p - eye;
    let c = clamp(dot(rel, line) / max(dot(line, line), 1e-4), 0.0, 1.0);
    let aside = abs(rel.x * line.z - rel.z * line.x) / sqrt(max(dot(line.xz, line.xz), 1e-4));
    let y = eye.y + line.y * c;
    let gap = max(max(p.y - (y + 0.15 * c), (y - 0.9 * c) - p.y), 0.0);
    let r = max(0.5 * c, 0.01);
    return 1.0 - smoothstep(0.8 * r, r, length(vec2<f32>(aside, gap)));
}

fn eye_rim(flags: u32) -> f32 {
    return select(1.0, 0.0, (flags & F_EYE) != 0u);
}

// A texel painted dark keeps its dark (BL-3222): on a Pokemon the specular and the rim, which add the same light whatever
// the colour, fade out as the texel's own luminance (linear light) falls from 0.12 to 0.03. A pupil painted into a body
// picture (thirteen kinds have no eye material) is about 0.02; a body's mid-tones are 0.1 and up and are untouched.
fn dark_keep(flags: u32, col: vec3<f32>) -> f32 {
    if ((flags & F_PAINTED_DARKS) == 0u) {
        return 1.0;
    }
    return smoothstep(0.03, 0.12, dot(col, LUMA));
}

// 2.0.0: Let's Go's object shading (FieldObjectShader, make_zone `toon`): the picture as bright as the scene's sun-lit white, taken toward the
// material's shadow colour where its shadow ramp (slot 3, read by how much the face is turned to the light) or a cast shadow says, plus its light
// colour where its light ramp (slot 4) says. No falloff and no dark side.
// The share of an object's own light on a face: its shadow table at the face's turn (all of it where it names none), and no more than a
// cast shadow leaves.
fn object_lit(l: CharLight) -> f32 {
    var lit = 1.0;
    if ((lg.flags & F_T3) != 0u) {
        lit = srgb_encode(textureSampleLevel(t3_tex, t3_smp, vec2<f32>(clamp(1.0 - l.turn, 0.002, 0.998), 0.5), 0.0).rgb).r;
    }
    return min(lit, l.open);
}

// Glass by Let's Go's own program for FieldWindowShader (letsgo_material.rs `glass` is its twin): a gradient to the paler Color01, a
// white sheen from the side and toward the west, then the cast shadow's shade and the hour's level. No light added after them.
fn window_shading(in: VertexOutput, pbr_input: PbrInput) -> vec3<f32> {
    let l = char_light(pbr_input);
    var v = 1.0;
#ifdef VERTEX_UVS_A
    // v as Let's Go's file counts it: the game turns the picture of these files (F_V_TURNED), so the mesh holds the file's own.
    v = select(1.0 - in.uv.y, in.uv.y, (lg.flags & F_V_TURNED) != 0u);
#endif
    var vertex = vec3<f32>(1.0);
#ifdef VERTEX_COLORS
    vertex = in.color.rgb;
#endif
    let eye = normalize(pbr_input.V);
    let ndv = saturate(abs(dot(normalize(in.world_normal), eye)));
    let side = saturate((1.0 - ndv - lg.glass_edge.x) / max(max(lg.glass_edge.x, lg.glass_edge.y) - lg.glass_edge.x, 1e-4)) * lg.glass_edge.z;
    let added = (1.0 - saturate(v)) * lg.glass_top.rgb + vec3<f32>(side + max(sin(eye.x), 0.0));
    let pane = pbr_input.material.base_color.rgb + added * vertex;
    return pane * mix(lg.shadow.rgb, vec3<f32>(1.0), l.open) * (l.full / lg.light_ref) * lg.tune.z;
}

// Let's Go's AutoShadow (letsgo_material.rs `auto_shade` is this rule): the share of ShadowColor a face takes by where it looks.
fn auto_shade(normal: vec3<f32>) -> f32 {
    let away = saturate(1.0 - dot(normal, vec3<f32>(-1.0, 1.0, 1.0)));
    return saturate((away - lg.auto_range.x) / max(max(lg.auto_range.x, lg.auto_range.y) - lg.auto_range.x, 1e-4)) * lg.auto_colour.w;
}

fn object_shading(in: VertexOutput, pbr_input: PbrInput) -> vec3<f32> {
    var col = pbr_input.material.base_color.rgb;
    // Under an open sky the picture of a face turned from AutoShadow's way goes toward its ShadowColor, ahead of every light.
    if (fade_data.f.x < 1.0) {
        col = col * mix(vec3<f32>(1.0), lg.auto_colour.rgb, auto_shade(normalize(in.world_normal)));
    }
    // A leaf's rim, as Let's Go's program adds it: the material's rim colour, plain, where its HighlightMap (slot 1) marks it, at the
    // file's band and strength, and shaded below with the leaf.
    if ((lg.flags & F_LEAVES) != 0u && (lg.flags & F_CARD) == 0u && (lg.flags & F_ON) != 0u) {
        let ndv = saturate(abs(dot(normalize(pbr_input.N), normalize(pbr_input.V))));
        let band = saturate((1.0 - ndv - lg.rim.x) / max(max(lg.rim.x, lg.rim.y) - lg.rim.x, 1e-4)) * lg.rim.z;
        var mark = 1.0;
#ifdef VERTEX_UVS_B
        if ((lg.flags & F_T1) != 0u) {
            mark = textureSampleBias(t1_tex, t1_smp, vec2<f32>(in.uv_b.x, 1.0 - in.uv_b.y), lg.mip_bias).a;
        }
#endif
        col = col + lg.rim_color.rgb * band * mark;
    }
    let l = char_light(pbr_input);
    let h = clamp(1.0 - l.turn, 0.002, 0.998);
    var high = 0.0;
    if ((lg.flags & F_T4) != 0u) {
        high = srgb_encode(textureSampleLevel(t4_tex, t4_smp, vec2<f32>(h, 0.5), 0.0).rgb).r;
    }
    // In light, once, as the ground, the cliffs and the crowns take theirs: to the power 2.2 first it was about laid on twice, and a
    // sign's board in a tree's shadow came out almost black where Let's Go's stays brown.
    // One shade, not two (`one_shade`): a face AutoShadow has taken toward its ShadowColor is not taken again by the light's shade colour.
    let taken = select(0.0, auto_shade(normalize(in.world_normal)), fade_data.f.x < 1.0);
    let base = col * mix(lg.shadow.rgb, vec3<f32>(1.0), max(object_lit(l), taken));
    return (base + col * lg.deep.rgb * high * l.open) * (l.full / lg.light_ref);
}

// Let's Go's shade tint (Shadow_Color) on what the standard lighting draws: its hue on the side turned from the light or in a cast shadow,
// at the brightness the standard lighting gave. The soft step at the terminator is ours (the file's ramp is object shading, not used here).
fn shade_tinted(seen: vec3<f32>, pbr_input: PbrInput) -> vec3<f32> {
    let l = char_light(pbr_input);
    let lit = min(smoothstep(0.35, 0.65, 1.0 - l.turn), l.open);
    let hue = lg.shadow.rgb / max(dot(lg.shadow.rgb, LUMA), 1e-4);
    return seen * mix(hue, vec3<f32>(1.0), lit);
}

// The healing machine's ball and screen pane, by their own programs (letsgo_material.rs `ball_glow`, `streak_uv`): unlit, at the
// scene's white, and what is over 1 stays for the camera's bloom. The ball's rim mask and glow mask are one picture (slot 5); the
// pane's streak (slot 1) is shown where that mask is, and tinted by the corners. OUR READING, not the file's: the streak's picture
// is read from the top (1 - v), as the first set is, where the material says so (make_zone `STREAK_FROM_TOP`: own_law.x).
fn machine_own(in: VertexOutput, pbr_input: PbrInput) -> vec4<f32> {
    let base = pbr_input.material.base_color;
    let eye = normalize(pbr_input.V);
    let n = normalize(in.world_normal);
    var mask = 1.0;
#ifdef VERTEX_UVS_A
    mask = textureSampleBias(t5_tex, t5_smp, in.uv, lg.mip_bias).r;
#endif
    var colour = base.rgb;
    if (lg.own_law.w < 1.5) {
        let rim = saturate((1.0 - saturate(dot(n, eye)) - lg.rim.x) / max(lg.rim.y - lg.rim.x, 1e-4)) * lg.rim.z;
        let c = base.rgb + mask * lg.rim_color.rgb * rim;
        colour = mix(c, lg.own_law.x * c + pbr_input.material.emissive.rgb, mask);
    } else {
#ifdef VERTEX_UVS_B
        let at = vec2<f32>(lg.own_law.z * in.uv_b.x + n.x + lg.own_law.y * (1.0 - eye.x), n.z + lg.own_law.y * (1.0 - eye.z) - lg.own_law.z * in.uv_b.y);
        var tint = vec3<f32>(1.0);
#ifdef VERTEX_COLORS
        tint = in.color.rgb;
#endif
        colour = base.rgb + mask * textureSampleBias(t1_tex, t1_smp, vec2<f32>(at.x, select(at.y, 1.0 - at.y, lg.own_law.x > 0.5)), lg.mip_bias).rgb * tint;
#endif
    }
    return vec4<f32>(colour * lg.light_ref, base.a);
}

// Let's Go's highlight picture (HighlightMap, HightlightMap: slot 3 on a cliff or a rock, else 5): grey, laid as the surface's own picture;
// where it is bright the surface takes its light colour, on the lit side. The files give the picture, the colour and the strength; that
// they are multiplied and added is our reading of them.
fn gleam(in: VertexOutput, pbr_input: PbrInput) -> vec3<f32> {
    var mask = 0.0;
#ifdef VERTEX_UVS_A
    if (lg.kind == KIND_CLIFF && (lg.flags & F_T3) != 0u) {
        mask = srgb_encode(textureSampleBias(t3_tex, t3_smp, in.uv, lg.mip_bias).rgb).r;
    } else if (lg.kind == 0u && (lg.flags & F_T5) != 0u) {
        mask = srgb_encode(textureSampleBias(t5_tex, t5_smp, in.uv, lg.mip_bias).rgb).r;
    }
#endif
    let l = char_light(pbr_input);
    let lit = min(smoothstep(0.35, 0.65, 1.0 - l.turn), l.open);
    return pbr_input.material.base_color.rgb * lg.gleam.rgb * lg.gleam.w * mask * lit * (l.full / lg.light_ref);
}

// Let's Go's shading where the material's shadow ramp is flat white (ground, cliffs, rocks: make_zone `flat`): no face is shaded by its
// direction; the picture stands as bright as the scene's sun-lit white, and only a cast shadow takes it toward the shadow colour. As
// object_shading with a flat ramp. A rock or a cliff that names a light ramp has it in slot 2 and its light colour in `deep` (black where
// there is none), added where the ramp says: on faces turned almost straight at the light. A cliff's level lawn top takes none of that
// light, it is the ground (BUG-5e1a7bdf).
fn flat_shading(pbr_input: PbrInput) -> vec3<f32> {
    let col = pbr_input.material.base_color.rgb;
    let l = char_light(pbr_input);
    var high = 0.0;
    if (lg.kind == KIND_CLIFF && (lg.flags & F_T2) != 0u && !lawn_top(lg.kind, lg.white.w, pbr_input.world_normal)) {
        high = srgb_encode(textureSampleLevel(t2_tex, t2_smp, vec2<f32>(clamp(1.0 - l.turn, 0.002, 0.998), 0.5), 0.0).rgb).r;
    }
    let base = col * mix(lg.shadow.rgb, vec3<f32>(1.0), l.open);
    return (base + col * lg.deep.rgb * high * l.open) * (l.full / lg.light_ref);
}

// Let's Go character shading (BL-2946): see the top of this file.
fn char_shading(in: VertexOutput, pbr_input: PbrInput) -> vec3<f32> {
    let col = pbr_input.material.base_color.rgb;
    let l = char_light(pbr_input);
    var uv = vec2<f32>(0.0);
#ifdef VERTEX_UVS_A
    uv = in.uv;
#endif
    var sdw: vec3<f32>;
    if ((lg.flags & F_T1) != 0u) {
        // (the material's own colour is on it as on the lit side: a move's tint multiplies that colour, SUPERPOWER's gold)
        sdw = textureSampleBias(t1_tex, t1_smp, uv, lg.mip_bias).rgb * pbr_bindings::material.base_color.rgb;
    } else {
        let dark = col * DERIVED_DARK;
        let grey = dot(dark, LUMA);
        sdw = max(vec3<f32>(grey) + (dark - vec3<f32>(grey)) * DERIVED_SAT, vec3<f32>(0.0));
    }
    // Band weights: lit (r), shadow colour (g); what is left is the deep shadow. Without a table, a
    // soft step at the terminator.
    var lit = 1.0 - smoothstep(0.35, 0.55, l.turn);
    var shade = 1.0 - lit;
    if ((lg.flags & F_T3) != 0u) {
        let w = srgb_encode(textureSampleLevel(t3_tex, t3_smp, vec2<f32>(clamp(l.turn, 0.002, 0.998), 0.5), 0.0).rgb);
        lit = w.r;
        shade = w.g;
    }
    let deep = saturate(1.0 - lit - shade);
    let albedo = (col * lit + sdw * shade + sdw * lg.deep.rgb * deep) * mix(CAST_DIM, 1.0, far_open(pbr_input));
    // tune.x: the lit side's level against the scene's sun-lit white (lg.light_ref).
    let level = l.full * (lg.tune.x / lg.light_ref);
    // Rim: the surface's own colour times the material's rim colour, at the edge facing away from the
    // camera; tune.y keeps it only as strong as the outline against grass needs.
    let ndv = saturate(dot(pbr_input.N, pbr_input.V));
    let rim = col * lg.rim_color.rgb * pow(1.0 - ndv, 3.0) * clamp(lg.rim.x, 0.0, 1.0) * lg.tune.y * eye_rim(lg.flags) * dark_keep(lg.flags, col);
    return (albedo + rim) * level * lg.tune.z;
}
#endif

#ifndef PREPASS_PIPELINE
// The gas (BL-2931 E2, D-82 X-3): soft, see-through and slowly moving. The mask atlas gives the wisps' or
// puffs' shape with soft edges; two layers of the fill's smoke texture, at its two UV scales, slide at
// different speeds; the colour runs from the base to the layer colour of each pair by the smoke; it fades
// where the surface turns edge-on to the eye, so the face behind shows through.
// A made world's water (letsgo_material::water_colour is its twin): the two soft nets slide by their speeds; the body runs from
// deep to base by the first and each net's colour is added as light; the two reads of the light picture, multiplied, add white; the
// sky picture lies over that; all times the vertex colour (teal out at sea), at the vertex's alpha. Not lit as a glossy surface: the
// day's light multiplies it. What the numbers are is read from Let's Go's files; the body's mix by the first net is a reading.
// The repeats, the sky's place and its share are read from Let's Go's own water program (FieldWaterShader01): the first net at twice
// the sheet's uv, the light picture at three times with the first speed and twice with the third, the sky at a tenth of the uv moved
// by half the eye's x, shown by Fresnel between the material's Min and Max times its Strength. Which speed goes with which read is
// a reading of the constants' order.
const SKY_SCALE: f32 = 0.1;
// Where the sea's picture is read (letsgo_material::sea_place): a made sea under the sky by its place in the world, moved by the frame
// its zones share, so that two sheets that meet read one picture; every other water by its own coordinates.
fn sea_place(in: VertexOutput) -> vec2<f32> {
    if (lg.glass_edge.w > 0.5) {
        let at = in.world_position.xz + fade_data.sea.xy;
        return vec2<f32>(at.x / 6.0, -at.y / 6.0);
    }
#ifdef VERTEX_UVS_A
    return in.uv;
#else
    return vec2<f32>(0.0);
#endif
}

fn own_water_colour(in: VertexOutput, pbr_input: PbrInput) -> vec4<f32> {
    let uv = sea_place(in);
    let t = globals.time;
    let s1 = lg.scroll_a.xy;
    let s3 = lg.scroll_b.xy;
    var n1 = 0.0;
    var n2 = 0.0;
    if ((lg.flags & F_T0) != 0u) {
        n1 = textureSampleBias(t0_tex, t0_smp, (uv + s1 * t) * 2.0, lg.mip_bias).r;
    }
    if ((lg.flags & F_T1) != 0u) {
        n2 = textureSampleBias(t1_tex, t1_smp, uv + s3 * t, lg.mip_bias).r;
    }
    // The waves (letsgo_material.rs `water_wave`): the normal picture read twice, as Let's Go's program does; its values as the
    // picture holds them. No picture: a flat sheet.
    var wave = vec3<f32>(0.3015, 0.9045, -0.3015);
    if ((lg.flags & F_T4) != 0u) {
        let s2 = lg.scroll_a.zw;
        let a = srgb_encode(textureSampleBias(t4_tex, t4_smp, (uv + s1 * t) * 2.0, lg.mip_bias).rgb);
        let b = srgb_encode(textureSampleBias(t4_tex, t4_smp, uv * 0.5 + s2 * t, lg.mip_bias).rgb);
        let tilt = normalize((a + b) * 2.0 - vec3<f32>(1.0));
        wave = vec3<f32>(tilt.x, tilt.z, -tilt.y);
    }
    // The deeper blue in a wave's hollow, and a thin white streak on its crest (`water_deep`, `water_glint`).
    let hollow = saturate((1.0 - dot(wave, vec3<f32>(3.0, 1.0, 5.5)) - 0.938) / (1.0 - 0.938));
    let glint = 1.0 - saturate((1.0 - dot(wave, vec3<f32>(5.0, 1.0, 9.5)) - 0.757) * 4.118);
    var col = mix(lg.base.rgb, lg.deep.rgb, hollow) + vec3<f32>(n1 * lg.scroll_b.z + n2 * lg.scroll_b.w);
    if ((lg.flags & F_T2) != 0u) {
        let crest = textureSampleBias(t2_tex, t2_smp, (uv + s1 * t) * 3.0, lg.mip_bias).r * textureSampleBias(t2_tex, t2_smp, (uv + s3 * t) * 2.0, lg.mip_bias).r;
        col = col + lg.rim_color.rgb * crest;
    }
    if ((lg.flags & F_T3) != 0u) {
        // Our camera looks flatter than Let's Go's, and the sheet shows more of its sky the flatter one looks: the share is taken as
        // from Let's Go's own angle (letsgo_material.rs `water_eye`).
        let ndv = sin(min(asin(saturate(dot(normalize(pbr_input.N), normalize(pbr_input.V)))) + WATER_EYE_LIFT, 1.5707964));
        let share = saturate((1.0 - ndv - lg.rim.x) / max(max(lg.rim.x, lg.rim.y) - lg.rim.x, 0.0001)) * lg.rim.z;
        col = mix(col, textureSampleBias(t3_tex, t3_smp, uv * SKY_SCALE - vec2<f32>(0.5 * pbr_input.V.x, 0.0), lg.mip_bias).rgb, share);
    }
    var vc = vec4<f32>(1.0);
#ifdef VERTEX_COLORS
    vc = in.color;
#endif
    return vec4<f32>(clamp(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)) * vc.rgb + vec3<f32>(glint), vec3<f32>(0.0), vec3<f32>(1.0)), vc.a);
}

// S2 (the owner on Route 19's sea): Let's Go's water instead of a flat pale plane. Two of its wave pictures slide across each other at its two scroll
// speeds (calmed: WATER_SPEED), their mix picks the colour between its deep and base colours, the mesh's vertex colour (teal out at sea, white and
// clearer at the shore, its alpha the sheet's edge) tints it, its normal map gives small moving glints, and the surface is glossy.
const WATER_SPEED: f32 = 0.1;
const WATER_KNEE: f32 = 0.62;
const WATER_PEAK: f32 = 0.82;
fn water_surface(in: VertexOutput, pbr_input: ptr<function, PbrInput>) {
#ifdef VERTEX_UVS_A
    let uv = in.uv;
#else
    let uv = vec2<f32>(0.0);
#endif
    let t = globals.time;
    let s1 = lg.scroll_a.xy * WATER_SPEED;
    let s2 = lg.scroll_a.zw * WATER_SPEED;
    var a = 0.5;
    var b = 0.5;
    if ((lg.flags & F_T0) != 0u) {
        a = textureSampleBias(t0_tex, t0_smp, uv + s1 * t, lg.mip_bias).r;
    }
    if ((lg.flags & F_T1) != 0u) {
        b = textureSampleBias(t1_tex, t1_smp, uv * 1.7 + s2 * t, lg.mip_bias).r;
    }
    let w = clamp(0.5 * (a + b), 0.0, 1.0);
    var vc = vec4<f32>(1.0);
#ifdef VERTEX_COLORS
    vc = in.color;
#endif
    // S2b (coordinator on water-exe2, Route 19: a flat pale grey-lavender floor): a SEA BLUE clearly bluer and darker than the sky, looking down near the
    // camera the water is deepest and bluest, toward the horizon it lightens (view-angle term); light and dark bands move over it (two crossing sine
    // waves on world position, normal-driven so the sun glints ride them), seen at the camera's distance; the importer's tone still sets the hue family.
    let tone = (*pbr_input).material.base_color.rgb;
    let wp = in.world_position.xyz;
    let ndv = saturate(dot(normalize((*pbr_input).N), normalize((*pbr_input).V)));
    let fres = pow(1.0 - ndv, 2.5);
    let b1 = sin(dot(wp.xz, vec2<f32>(1.3, 0.7)) + t * 0.9 + 1.6 * sin(dot(wp.xz, vec2<f32>(-0.6, 1.1)) + t * 0.5));
    let b2 = sin(dot(wp.xz, vec2<f32>(-0.8, 1.5)) * 1.7 - t * 0.7);
    // Far water is smooth (the bands alias into thin stripes toward the horizon): their strength fades out with the distance from the eye.
    let calm = 1.0 - smoothstep(12.0, 40.0, length(view_bindings::view.world_position - wp));
    let bands = 0.5 + calm * (0.25 * b1 + 0.25 * b2);
    let deep = vec3<f32>(0.03, 0.18, 0.46);
    let shallow = mix(vec3<f32>(0.14, 0.42, 0.72), tone * vec3<f32>(0.7, 0.9, 1.0), 0.3);
    let lift = clamp(0.15 + 0.7 * fres + 0.35 * (smoothstep(0.25, 0.75, w) - 0.5), 0.0, 1.0);
    var col = mix(deep, shallow, lift);
    col = col * mix(0.78, 1.22, bands);
    col = col * mix(vec3<f32>(1.0), vc.rgb, 0.35);
    var alpha = vc.a;
    if ((lg.flags & F_POOL) != 0u) {
        // A room's pool: a lighter, clearer tone than the sea (turquoise), see-through to its floor and sides, the same moving bands and soft highlight.
        let pool_deep = vec3<f32>(0.10, 0.52, 0.66);
        let pool_shallow = vec3<f32>(0.34, 0.80, 0.88);
        col = mix(pool_deep, pool_shallow, 0.35 + 0.65 * lift) * mix(0.88, 1.12, bands);
        alpha = 0.72;
    }
    (*pbr_input).material.base_color = vec4<f32>(col, alpha);
    if ((lg.flags & F_T4) != 0u) {
        let n = textureSampleBias(t4_tex, t4_smp, uv * 2.0 + s1 * t, lg.mip_bias).xy * 2.0 - 1.0;
        let nb = vec2<f32>(b1 - b2, b1 + b2) * 0.12 * calm;
        (*pbr_input).N = normalize((*pbr_input).N + vec3<f32>(n.x * 0.16 * calm + nb.x, 0.0, n.y * 0.16 * calm + nb.y));
    } else {
        (*pbr_input).N = normalize((*pbr_input).N + vec3<f32>(b1 - b2, 0.0, b1 + b2) * 0.12 * calm);
    }
    (*pbr_input).material.perceptual_roughness = 0.3;
}

// S2c: the foam (Let's Go's wave kind), the white band where water meets the bank, as its own program draws it (wave_com.bnsh_fsh,
// BUG-5e1a7bd0): its picture twice, each layer read from the bottom less its own offsets and slid along the strip at Let's Go's one speed
// (BUG-da3d236c: never across), colours and covers summed with no cap, times the vertex's, and written with alpha 0 to be added. A
// material without the picture of its own keeps its colour pulled toward white. (letsgo_material::band_uv and band_light are the twins.)
fn foam_surface(in: VertexOutput, pbr_input: ptr<function, PbrInput>) {
    let c = (*pbr_input).material.base_color;
    var white = vec4<f32>(mix(c.rgb, vec3<f32>(1.0), 0.65) * c.a, 0.0);
#ifdef VERTEX_UVS_A
    if ((lg.flags & F_T0) != 0u) {
        let t = globals.time * BAND_RATE;
        let one = textureSampleBias(t0_tex, t0_smp, vec2<f32>(in.uv.x - lg.scroll_b.x - t, 1.0 - in.uv.y + lg.scroll_b.y), lg.mip_bias);
        let two = textureSampleBias(t0_tex, t0_smp, vec2<f32>(in.uv.x - lg.scroll_b.z - t, 1.0 - in.uv.y + lg.scroll_b.w), lg.mip_bias);
        var vc = vec4<f32>(1.0);
#ifdef VERTEX_COLORS
        vc = in.color;
#endif
        white = vec4<f32>((one.rgb + two.rgb) * vc.rgb * ((one.a + two.a) * vc.a), 0.0);
        if ((lg.flags & F_OWN_WATER) != 0u) {
            // An arena's fog sheet: mixed over, not added (letsgo_material::fog_light).
            white = vec4<f32>((one.rgb + two.rgb) * 0.5 * vc.rgb, (one.a + two.a) * 0.5 * vc.a);
        }
    }
#endif
    (*pbr_input).material.base_color = white;
}

fn gas(in: VertexOutput, pbr_input: PbrInput, is_front: bool) -> vec4<f32> {
#ifdef VERTEX_UVS_A
    let uv = in.uv;
#else
    let uv = vec2<f32>(0.0);
#endif
    let t = globals.time;
    var mask = 1.0;
    if ((lg.flags & F_T2) != 0u) {
        mask = smoothstep(0.1, 0.9, textureSampleBias(t2_tex, t2_smp, uv, lg.mip_bias).r);
    }
    var a = 0.6;
    var b = 0.6;
    if ((lg.flags & F_T4) != 0u) {
        a = textureSampleBias(t4_tex, t4_smp, uv * lg.scroll_a.xy + GAS_SPEED_A * t, lg.mip_bias).r;
    }
    if ((lg.flags & F_T5) != 0u) {
        b = textureSampleBias(t5_tex, t5_smp, uv * lg.scroll_a.zw + GAS_SPEED_B * t, lg.mip_bias).r;
    }
    let smoke = saturate(0.5 * (a + b));
    let first = mix(lg.base.rgb, lg.deep.rgb, a);
    let second = mix(lg.shadow.rgb, lg.rim_color.rgb, b);
    // The layer colour is the gas's light part: weighted towards it, the haze reads as coloured, not grey.
    let col = mix(first, second, 0.5) * 0.5 + mix(lg.deep.rgb, lg.rim_color.rgb, 0.5) * 0.5;
    let ndv = abs(dot(normalize(pbr_input.N), normalize(pbr_input.V)));
    // Edge-on parts fade but never vanish (Koffing's and Weezing's puffs are thin cards).
    let edge = mix(0.4, 1.0, smoothstep(0.0, 0.5, ndv));
    // The mask mesh is a shell round the body: its far side, behind the body, is the haze round the
    // silhouette; its near side, between the eye and the face, only a faint veil, so the face shows (X-3).
    let side = select(1.0, GAS_NEAR_SIDE, is_front);
    let alpha = GAS_ALPHA * mask * edge * side * (0.45 + 0.55 * smoke);
    return vec4<f32>(col * lg.light_ref * GAS_GAIN, alpha);
}
// A flame (KIND_FIRE, BUG-3e9810ab: Charmander's tail was one flat pale picture). Its two pictures (t0, t1) slide; their mean is the heat, which chooses
// from the base (outer, red) to the deep (core, yellow) colour; its shape picture (t2) is the see-through. letsgo_material::fire_mix is this rule.
fn fire(in: VertexOutput) -> vec4<f32> {
#ifdef VERTEX_UVS_A
    let uv = in.uv;
#else
    let uv = vec2<f32>(0.0);
#endif
    let t = globals.time;
    var cuv = uv;
    if ((lg.flags & F_T4) != 0u) {
        // A masked flame: the mesh is Let's Go's FireMask mesh. Its own UV reads the two mask pictures (sliding by scroll_b); the core's pictures are
        // read at the second UV set, the core shell's UV carried onto the mask by the importer, scaled by the core's own scales (scroll_a).
        let m0 = textureSampleBias(t4_tex, t4_smp, uv + lg.scroll_b.xy * t, lg.mip_bias).r;
        var m1 = 1.0;
        if ((lg.flags & F_T5) != 0u) {
            m1 = textureSampleBias(t5_tex, t5_smp, uv + lg.scroll_b.zw * t, lg.mip_bias).r;
        }
        if (max(m0, m1) < FLAME_CUT) {
            discard;
        }
#ifdef VERTEX_UVS_B
        cuv = in.uv_b;
#endif
        let ha = textureSampleBias(t0_tex, t0_smp, cuv * lg.scroll_a.xy + FIRE_SPEED_A * t, lg.mip_bias).r;
        let hb = textureSampleBias(t1_tex, t1_smp, cuv * lg.scroll_a.zw + FIRE_SPEED_B * t, lg.mip_bias).r;
        return vec4<f32>(mix(lg.base.rgb, lg.deep.rgb, saturate(0.5 * (ha + hb))) * lg.light_ref, 1.0);
    }
    var a = 0.5;
    var b = 0.5;
    var shape = 1.0;
    if ((lg.flags & F_T0) != 0u) {
        a = textureSampleBias(t0_tex, t0_smp, uv + FIRE_SPEED_A * t, lg.mip_bias).r;
    }
    if ((lg.flags & F_T1) != 0u) {
        b = textureSampleBias(t1_tex, t1_smp, uv + FIRE_SPEED_B * t, lg.mip_bias).r;
    }
    if ((lg.flags & F_T2) != 0u) {
        shape = textureSampleBias(t2_tex, t2_smp, uv, lg.mip_bias).r;
    }
    let col = mix(lg.base.rgb, lg.deep.rgb, saturate(0.5 * (a + b)));
    return vec4<f32>(col * lg.light_ref, saturate(shape));
}

#endif

// How much of its lit colour a place keeps under Let's Go's cloud shadows (letsgo_material::cloud_uv and cloud_shade): the picture takes
// the sun as a cast shadow does, the darker of the two. Nothing in it moves with time, as nothing in the game's own program does.
fn cloud_factor(in: VertexOutput, pbr_input: PbrInput) -> f32 {
    if (view_bindings::lights.n_directional_lights == 0u) {
        return 1.0;
    }
    let travel = -view_bindings::lights.directional_lights[0].direction_to_light.xyz;
    let right = vec3<f32>(travel.z, 0.0, -travel.x);
    let p = in.world_position.xyz;
    let s = vec3<f32>(0.05 * p.x, 0.1 * p.y + 0.001, 0.05 * p.z);
    let uv = vec2<f32>(1.0 + dot(s, right), 1.0 - dot(s, cross(travel, right)));
    let cloud = srgb_encode(textureSampleBias(cloud_tex, cloud_smp, uv, lg.mip_bias).rgb).r;
    let l = char_light(pbr_input);
    let sky = dot(view_bindings::lights.ambient_color.rgb, LUMA) * view_bindings::view.exposure / max(dot(l.full, LUMA), 1e-6);
    return (sky + (1.0 - sky) * min(l.open, cloud)) / max(sky + (1.0 - sky) * l.open, 1e-4);
}

// The blend picture's place from the first coordinates, counted from the picture's bottom as Let's Go counts (the file has turned them).
fn ground_blend_at(uv: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(GROUND_BLEND_REPEAT * uv.x, 1.0 - GROUND_BLEND_REPEAT + GROUND_BLEND_REPEAT * uv.y);
}

#ifndef PREPASS_PIPELINE
#ifndef BINDLESS
#ifdef VERTEX_UVS_A
#ifdef VERTEX_UVS_B
#ifdef VERTEX_COLORS
// Let's Go's own ground program (make_zone: `mix` 6; letsgo_material::lg_ground): the mask alone says where soil lies; the vertex colour
// is a painted tint of both, and where the vertex is see-through Alpha_light (lg.deep) shows.
fn ground_whole(in: VertexOutput) -> vec3<f32> {
    let at = (pbr_bindings::material.uv_transform * vec3<f32>(in.uv, 1.0)).xy;
    let n = srgb_encode(textureSampleBias(t4_tex, t4_smp, ground_blend_at(in.uv), lg.mip_bias).rgb).r;
    let grass = mix(textureSampleBias(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, at, view_bindings::view.mip_bias + lg.mip_bias), textureSampleBias(t1_tex, t1_smp, in.uv, lg.mip_bias), n);
    let soil = mix(textureSampleBias(t2_tex, t2_smp, in.uv, lg.mip_bias), textureSampleBias(t3_tex, t3_smp, in.uv, lg.mip_bias), n);
    let mask = textureSampleBias(t5_tex, t5_smp, in.uv_b, lg.mip_bias);
    return mask.rgb * in.color.rgb * mix(soil.rgb, grass.rgb, mask.a) * pbr_bindings::material.base_color.rgb + lg.deep.rgb * (1.0 - in.color.a);
}
#endif
#endif
#endif
#endif
#endif

// A level face of a cliff that lays the lawn again (white.w 1) is the ground: it lies beside floors of the same two pictures (Seafoam B3F's
// floor under its grass), so it places the blend picture as they do, by the first coordinates the file names for it (Tex00_UV 0); by the
// world's, the two soil pictures mixed otherwise on each side and a straight step in tone ran along the floor's edge (BUG-5e1a7bdf). It is
// lit as the ground too, no ramp light and no rim: a ground lies in it in one plane (1,577 cells in 24 zones).
fn lawn_top(kind: u32, mixed: f32, normal: vec3<f32>) -> bool {
    return kind == KIND_CLIFF && mixed > 0.5 && mixed < 1.5 && normalize(normal).y > 0.99;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    // Let's Go's materials name how much sharper their pictures are read (MipMapBias): the first picture again, at that level.
#ifndef PREPASS_PIPELINE
#ifndef BINDLESS
#ifdef VERTEX_UVS_A
    if (lg.mip_bias != 0.0 && (pbr_input.material.flags & pbr_types::STANDARD_MATERIAL_FLAGS_BASE_COLOR_TEXTURE_BIT) != 0u) {
        var tint = pbr_bindings::material.base_color;
#ifdef VERTEX_COLORS
        tint *= in.color;
#endif
        let at = (pbr_bindings::material.uv_transform * vec3<f32>(in.uv, 1.0)).xy;
        pbr_input.material.base_color = tint * textureSampleBias(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, at, view_bindings::view.mip_bias + lg.mip_bias);
    }
#endif
#endif
#endif
#ifdef VERTEX_UVS_B
    // An object's second picture (a wall's trim) multiplies its first, as strongly as its alpha says, on the second coordinates from the picture's bottom.
    if (lg.kind == 0u && (lg.flags & F_T2) != 0u) {
        let over = textureSampleBias(t2_tex, t2_smp, vec2<f32>(in.uv_b.x, 1.0 - in.uv_b.y), lg.mip_bias);
        var laid = pbr_input.material.base_color.rgb * mix(vec3<f32>(1.0), over.rgb, over.a);
        // A picture of light on black (white.w below zero) is added instead: a gate house's window light, the Mansion carpet's glow.
        if (lg.white.w < -0.5) {
            laid = pbr_input.material.base_color.rgb + over.rgb * over.a;
        }
        pbr_input.material.base_color = vec4<f32>(laid, pbr_input.material.base_color.a);
    }
#endif
    // A grass card's stored normal is straight up; Bevy turns it round on the back of a two-sided material, which lit the card from below (ambient only).
    // Lit by its own normal on both faces it takes the ground's light, as the ground under it does.
    if ((lg.flags & F_CARD) != 0u) {
        pbr_input.N = normalize(in.world_normal);
        pbr_input.world_normal = normalize(in.world_normal);
    }
#ifdef VERTEX_UVS_A
    // 2.0.0, BUG-352e0dbe: Let's Go's ground lays a second picture over the first by GrassBlendTex (slot 4, grey): GrassTex02 (slot 1) over the
    // grass (white.w 1), GroundTex02 (slot 3) over the soil (2). letsgo_material::ground_mix.
    // A cliff's or a rock's top is the lawn again (make_zone: `mix` on kind 2): the same rule.
    // And a grass card (make_zone: `mix` on FieldGrassShader's cards): without it the lawns showed flat dark leaves.
    if ((lg.kind == 1u || lg.kind == KIND_CLIFF || lg.kind == KIND_BLEND2) && lg.white.w > 0.5 && lg.white.w < 4.5) {
        // A battle arena's floor (white.w 4) has the blend picture's place in its second coordinates, a ground in its first; a cliff's top and
        // a card lay it by the world's (a card has no ground coordinates: the lawn's first ones run a third of a picture a cell).
        var at = in.world_position.xz * GROUND_MIX_SCALE;
        if (lg.kind == KIND_BLEND2) {
            at = in.world_position.xz * GROUND_BLEND_REPEAT / 3.0;
        }
        if (lg.kind == 1u || lawn_top(lg.kind, lg.white.w, in.world_normal)) {
            at = ground_blend_at(in.uv);
        }
#ifdef VERTEX_UVS_B
        if (lg.white.w > 3.5) {
            at = in.uv_b;
        }
#endif
        let n = srgb_encode(textureSampleBias(t4_tex, t4_smp, at, lg.mip_bias).rgb).r;
        var second: vec3<f32>;
        if (lg.white.w > 1.5 && lg.white.w < 2.5) {
            second = textureSampleBias(t3_tex, t3_smp, in.uv, lg.mip_bias).rgb;
        } else {
            second = textureSampleBias(t1_tex, t1_smp, in.uv, lg.mip_bias).rgb;
        }
        // The first ground is already times the vertex colours; a cliff's top and a battle floor darken by them, so the second is too.
#ifdef VERTEX_COLORS
        if (lg.kind == KIND_CLIFF || lg.kind == 1u || lg.white.w > 3.5) {
            second = second * in.color.rgb;
        }
#endif
        pbr_input.material.base_color = vec4<f32>(mix(pbr_input.material.base_color.rgb, second, n), pbr_input.material.base_color.a);
    }
#endif
#ifndef PREPASS_PIPELINE
#ifndef BINDLESS
#ifdef VERTEX_UVS_A
#ifdef VERTEX_UVS_B
#ifdef VERTEX_COLORS
    if (lg.kind == 1u && lg.white.w > 4.5) {
        pbr_input.material.base_color = vec4<f32>(ground_whole(in), pbr_input.material.base_color.a);
    }
#endif
#endif
#endif
#endif
#endif
#ifdef VERTEX_UVS_B
    // A cliff's edge band, a layer of its own (make_zone: `edge`; letsgo_material::edge_says): the ground times BorderTex (slot 5), seen as
    // far as that picture's alpha says. That it is a fringe laid over the edge is our reading.
    if (lg.deep.w > 1.5) {
        let band = textureSampleBias(t5_tex, t5_smp, in.uv_b, lg.mip_bias);
        pbr_input.material.base_color = vec4<f32>(pbr_input.material.base_color.rgb * band.rgb, band.a);
    }
    // 2.0.0: Let's Go's object materials lay a second picture over the first by its own alpha, at the second coordinates, counted from the picture's
    // bottom as the first is (white.w 3; make_zone `mix`: the Center counter's gold ball).
    if (lg.kind == 0u && lg.white.w > 2.5) {
        let over = textureSampleBias(t1_tex, t1_smp, vec2<f32>(in.uv_b.x, 1.0 - in.uv_b.y), lg.mip_bias);
        var tint = vec3<f32>(1.0);
#ifdef VERTEX_COLORS
        tint = in.color.rgb;
#endif
        pbr_input.material.base_color = vec4<f32>(mix(pbr_input.material.base_color.rgb, over.rgb * tint, over.a), pbr_input.material.base_color.a);
    }
#endif
#ifdef VERTEX_UVS_B
    // 2.0.0: Let's Go's grass lies over its soil by BlendTex's alpha (slot 5), at the second coordinates (make_zone `soil_mask`).
    if (lg.kind == 1u && lg.rim.w > 0.5) {
        pbr_input.material.base_color.a *= 1.0 - textureSampleBias(t5_tex, t5_smp, in.uv_b, lg.mip_bias).a;
    }
#endif
    if ((lg.flags & F_SOIL) != 0u) {
        var n = 0.5;
        if ((lg.flags & F_T4) != 0u) {
            n = textureSampleBias(t4_tex, t4_smp, in.world_position.xz * SOIL_CLOUD_SCALE, lg.mip_bias).r;
        }
        let a = pbr_input.material.base_color.a;
        pbr_input.material.base_color.a = smoothstep(SOIL_LO, SOIL_HI, a + (n - 0.5) * SOIL_AMP);
    }
#ifndef BINDLESS
#ifdef VERTEX_UVS_A
    // FieldTreeShader02 cuts by its picture's alpha alone: its vertices' alpha chooses GreenColor, it cuts nothing.
    if (lg.conifer_green.w > 0.5) {
        let uv = (pbr_bindings::material.uv_transform * vec3<f32>(in.uv, 1.0)).xy;
        pbr_input.material.base_color.a = textureSampleBias(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, uv, view_bindings::view.mip_bias + lg.mip_bias).a * pbr_bindings::material.base_color.a;
    }
#endif
#endif
    // The importer's threshold is tested on the original alpha: alpha_discard below makes masked
    // survivors opaque. swap() also sets the material's own Mask cutoff to it, so the shadow and
    // depth passes (which use the base material's shaders) cut the same pixels.
    if (lg.alpha_cut > 0.0 && pbr_input.material.base_color.a < lg.alpha_cut) {
        discard;
    }
    // BS-2: on a battle's strip (from the camera's place to the foe's person) the encounter grass is cleared above the ground.
    if (fade_data.d.w > 0.0 && lg.kind != KIND_CHAR && lg.kind != KIND_SKY) {
        let a = fade_data.c.xyz;
        let seg = fade_data.d.xyz - a;
        let flat = vec2<f32>(seg.x, seg.z);
        let t = dot(vec2<f32>(in.world_position.x - a.x, in.world_position.z - a.z), flat) / max(dot(flat, flat), 1e-4);
        let u = clamp(t, 0.0, 1.0);
        let on = a + seg * u;
        let side = length(vec2<f32>(in.world_position.x - on.x, in.world_position.z - on.z));
        let above = in.world_position.y - on.y;
        if ((lg.flags & F_GRASS) != 0u && side < fade_data.c.w && above > 0.12) {
            discard;
        }
        // (What stands between the camera and the battlers, or in front of the lens, is hidden whole by battle_stage::clear_strip, by the piece's
        // bounds: a piece cut here by a distance would show a hard face.)
    }
    // A room's rim behind the eye is not drawn; RED, people, Pokemon and item balls are never cut.
    if (lg.kind != KIND_CHAR && lg.kind != KIND_SKY && (lg.flags & F_SCENT_OBJECT) == 0u && near_cut(in.world_position.xyz, normalize(in.world_normal), fade_data.a.xyz, lg.fourth > 0.5)) {
        discard;
    }
    // S-12: scenery on the line from the camera to the player (above his waist) is thinned to about 15 percent by a dither.
    // BUG-3d7a0fff (cutaway::fades): never water or its waves: RED surfs on it, his carrier standing on the ground under it, so the water
    // lay in the band above his waist and the dither cut a square hole round him in it, about three tiles wide, down to the dark bed.
    if (fade_data.a.w > 0.0 && (lg.flags & F_LOWERED) == 0u && lg.kind != KIND_CHAR && lg.kind != KIND_SKY && lg.kind != KIND_WATER && lg.kind != KIND_WAVE && lg.kind != KIND_FIRE && ((lg.flags & F_FLAT) == 0u || in.world_position.y > fade_data.b.y - 0.6)) {
        let eye = fade_data.a.xyz;
        let head = fade_data.b.xyz;
        let line = head - eye;
        let t = dot(in.world_position.xyz - eye, line) / max(dot(line, line), 1e-4);
        let off = length(in.world_position.xyz - (eye + line * clamp(t, 0.0, 1.0)));
        let above = smoothstep(head.y - 1.2, head.y - 0.6, in.world_position.y);
        // C41 (cutaway.rs holds the same rule): a building thins only where it is in RED's way (a narrower strip round the line) and never
        // past 60 percent, so it is see-through, not opened: the inside of a house is never shown through a hole.
        let building = (lg.flags & F_BUILDING) != 0u;
        // A map closed over (fade_data.f.x is 1, a cave) has no house: its marked pieces are the cave's gate, thinned like the rock round it (cutaway::house_strip).
        let house = building && fade_data.f.x < 1.0;
        let radius = select(fade_data.b.w, fade_data.b.w * 0.45, house);
        let most = select(fade_data.f.x, 0.6, house);
        // Made rock only where it stands in front of him (cutaway::rock_amount).
        let rock = (lg.flags & F_PLAIN) != 0u;
        var near = 1.0 - smoothstep(0.6 * radius, radius, off);
        if (rock) {
            near = rock_near(eye, head, in.world_position.xyz);
        }
        let between = smoothstep(0.02, 0.1, t) * (1.0 - smoothstep(0.85, 0.95, t));
        var amount = fade_data.a.w * above * near * between * most;
        // lost-cave-ladder (cutaway::ladder_in_the_way): on a ladder's cell (f.z), the cell's part between him and the camera gives way, so the
        // ladder is never drawn over his legs.
        let from_him = in.world_position.xz - head.xz;
        if (fade_data.f.z > 0.5 && (lg.flags & F_FLAT) == 0u && all(abs(from_him) < vec2<f32>(0.6)) && in.world_position.y > head.y - 1.1 && dot(from_him, eye.xz - head.xz) > 0.0) {
            amount = max(amount, fade_data.a.w * fade_data.f.x);
        }
        // What stands between the camera and a person or an item near RED gives way as for him (cutaway::amount_all); never flat ground or paving.
        for (var i = 0u; i < 12u; i++) {
            let other = fade_data.others[i];
            if (other.w > 0.0 && (lg.flags & F_FLAT) == 0u) {
                let ray = other.xyz - eye;
                let along = dot(in.world_position.xyz - eye, ray) / max(dot(ray, ray), 1e-4);
                let aside = length(in.world_position.xyz - (eye + ray * clamp(along, 0.0, 1.0)));
                let high = smoothstep(other.y - 1.2, other.y - 0.6, in.world_position.y);
                let within = smoothstep(0.02, 0.1, along) * (1.0 - smoothstep(0.85, 0.95, along));
                var open = 1.0 - smoothstep(0.6 * radius, radius, aside);
                if (rock) {
                    open = rock_near(eye, other.xyz, in.world_position.xyz);
                }
                amount = max(amount, fade_data.a.w * high * open * within * most);
            }
        }
        // Scenery level with or above the camera that stands in it or right in front of it (a bush drawn over the lens, the camera inside a crown) is cleared whole,
        // wherever it is on the line: the picture never becomes a wall of leaves. Its edge fades over 1.6 to 3.2 metres from the eye.
        // D-862 (#828): leaves (F_LEAVES) are cleared so at any height: a hedge row or plant below the eye still fills the lens as the camera nears it.
        let leaves = (lg.flags & F_LEAVES) != 0u;
        // D-1146: with the eye inside the building the player has just come out of (letsgo_material::fade sets f.y), its pieces here clear as leaves do.
        if ((in.world_position.y > eye.y - 0.5 || leaves) && (!building || fade_data.f.y > 0.5)) {
            let from_eye = length(in.world_position.xyz - eye);
            amount = max(amount, fade_data.a.w * (1.0 - smoothstep(1.6, 3.2, from_eye)));
        }
        // BUG-d9bee3db (cutaway.rs EAVE_ASIDE): a roof's eave under a raised camera is cleared at the lens.
        let under = in.world_position.y;
        if (building && under > head.y + 1.2 && (under < eye.y - 1.0 || (eye.y - head.y > 3.0 && under < eye.y - 0.2))) {
            let rel = in.world_position.xyz - eye;
            let flat_len = max(dot(line.xz, line.xz), 1e-4);
            let along = dot(rel.xz, line.xz) / flat_len;
            let aside = abs(rel.x * line.z - rel.z * line.x) / sqrt(flat_len);
            if (along > 0.0 && along < 1.05 && aside <= 2.5) {
                amount = max(amount, fade_data.a.w * (1.0 - smoothstep(3.0, 3.8, length(rel))));
            }
        }
        // BUG-45096817: the building just left is taken whole between the eye and him (cutaway.rs LENS_HALF_WIDTH).
        if (building && fade_data.f.y > 0.5) {
            let rel = in.world_position.xyz - eye;
            let flat_len = max(dot(line.xz, line.xz), 1e-4);
            let along = dot(rel.xz, line.xz) / flat_len;
            let aside = abs(rel.x * line.z - rel.z * line.x) / sqrt(flat_len);
            if (along > 0.0 && along < 0.9 && aside <= 2.0) {
                amount = max(amount, fade_data.a.w);
            }
        }
        let noise = fract(52.9829189 * fract(dot(in.position.xy, vec2<f32>(0.06711056, 0.00583715))));
        if (noise < amount) {
            discard;
        }
    }
    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);
    let keep = dark_keep(lg.flags, pbr_input.material.base_color.rgb);
    pbr_input.material.reflectance = pbr_input.material.reflectance * keep;
#ifdef PREPASS_PIPELINE
    let out = deferred_output(in, pbr_input);
#else
    var out: FragmentOutput;
    if (lg.kind == KIND_GAS) {
        out.color = main_pass_post_lighting_processing(pbr_input, gas(in, pbr_input, is_front));
        return out;
    }
    if (lg.kind == KIND_FIRE) {
        out.color = main_pass_post_lighting_processing(pbr_input, fire(in));
        return out;
    }
    let on = (lg.flags & F_ON) != 0u;
    let own_water = lg.kind == KIND_WATER && (lg.flags & F_OWN_WATER) != 0u;
    if (lg.kind == KIND_WATER && !own_water) {
        water_surface(in, &pbr_input);
    }
    if (lg.kind == KIND_WAVE) {
        foam_surface(in, &pbr_input);
    }
    let toon = lg.kind == KIND_CHAR && on && (lg.flags & F_LETSGO_CHAR) != 0u;
    if (lg.kind == KIND_CHAR && (lg.flags & F_LOOK_ALBEDO) != 0u) {
        // Look report (tools/model_sheet.py): the colour texture alone, unlit.
        out.color = vec4<f32>(pbr_input.material.base_color.rgb, 1.0);
        return out;
    }
    if (lg.kind == KIND_CHAR && (lg.flags & F_LOOK_LIGHT) != 0u) {
        // Look report: how much each pixel faces the light (0.5 + 0.5 N.L), as grey.
        let f = char_light(pbr_input).facing;
        out.color = vec4<f32>(f, f, f, 1.0);
        return out;
    }
    if (lg.own_law.w > 0.5) {
        out.color = machine_own(in, pbr_input);
    } else if (lg.kind == KIND_SKY) {
        // Sky dome: unlit texture, scaled to the scene's sun-lit white level.
        out.color = vec4<f32>(pbr_input.material.base_color.rgb * lg.light_ref, 1.0);
        if (lg.white.y > 0.0) {
            // TD-7: the night's stars, drawn here and not as art. Where the cloud picture is bright they thin out.
            let seen = in.world_position.xyz - view_bindings::view.world_position;
            let cloud = clamp(dot(out.color.rgb, vec3<f32>(0.33)) / max(lg.light_ref, 0.05), 0.0, 1.0);
            out.color = vec4<f32>(out.color.rgb + vec3<f32>(0.9, 0.95, 1.0) * stars(normalize(seen)) * lg.white.y * (1.0 - 0.8 * cloud), 1.0);
        }
    } else if (own_water) {
        let water = own_water_colour(in, pbr_input);
        // (The same level as every other surface: divided by the scene's white and given the overall gain; without it the sea stood
        // 1.3 times brighter than its own colours, near its lighter blue.)
        // In a dim place the light here is the dim one: water takes the place's level as its floor and rock do (Let's Go's Cerulean Cave).
        let light = char_light(pbr_input).full / lg.light_ref;
        out.color = vec4<f32>(water.rgb * light * lg.tune.z, water.a);
    } else if (lg.kind == KIND_WAVE) {
        // The white band is not a solid thing: its own white, at the light and level water takes (BUG-5e1a7bd0).
        let light = char_light(pbr_input).full / lg.light_ref;
        // (a fog sheet keeps its cover, F_OWN_WATER's bit on a band; the band itself is written with none, to be added)
        out.color = vec4<f32>(pbr_input.material.base_color.rgb * light * lg.tune.z, 0.0);
        if ((lg.flags & F_OWN_WATER) != 0u) {
            out.color.a = pbr_input.material.base_color.a;
        }
    } else if (lg.conifer_green.w > 0.5) {
        out.color = vec4<f32>(conifer_shading(in, pbr_input), pbr_input.material.base_color.a);
    } else if (lg.glass_top.w > 0.5) {
        out.color = vec4<f32>(window_shading(in, pbr_input), pbr_input.material.base_color.a);
    } else if (toon) {
        out.color = vec4<f32>(char_shading(in, pbr_input), pbr_input.material.base_color.a);
    } else if (lg.kind == 0u && lg.rim.w > 1.5) {
        out.color = vec4<f32>(object_shading(in, pbr_input) + gleam(in, pbr_input), pbr_input.material.base_color.a);
    } else if ((lg.flags & F_FOLIAGE) != 0u) {
        out.color = vec4<f32>(foliage_shading(in, pbr_input), pbr_input.material.base_color.a);
    } else if (lg.base.w > 1.5) {
        out.color = vec4<f32>(flat_shading(pbr_input), pbr_input.material.base_color.a);
        if (lg.gleam.w > 0.0) {
            out.color = vec4<f32>(out.color.rgb + gleam(in, pbr_input), out.color.a);
        }
    } else {
        out.color = apply_pbr_lighting(pbr_input);
        if (lg.shadow.w > 1.5) {
            out.color = vec4<f32>(shade_tinted(out.color.rgb, pbr_input), out.color.a);
        }
        if (lg.gleam.w > 0.0) {
            out.color = vec4<f32>(out.color.rgb + gleam(in, pbr_input), out.color.a);
        }
        if (lg.kind == KIND_WATER) {
            // The sun's highlight on the sea is soft: the brightest channel is rolled off toward WATER_PEAK (never pure white over an area), the hue kept,
            // so a grazing streak reads as a pale blue glint instead of a white slab.
            let m = max(out.color.r, max(out.color.g, out.color.b));
            if (m > WATER_KNEE) {
                let capped = WATER_KNEE + (WATER_PEAK - WATER_KNEE) * (1.0 - exp(-(m - WATER_KNEE) * 2.5));
                out.color = vec4<f32>(out.color.rgb * (capped / m), out.color.a);
            }
        }
    }
    if (lg.kind != KIND_SKY && on && !toon && !own_water && lg.conifer_green.w < 0.5 && lg.own_law.w < 0.5 && lg.glass_top.w < 0.5) {
        // A leaf face turned from the eye is an edge, not a face with the whole rim.
        let facing_eye = dot(normalize(pbr_input.N), normalize(pbr_input.V));
        let ndv = saturate(select(facing_eye, abs(facing_eye), (lg.flags & F_FOLIAGE) != 0u));
        // lg.rim is (RimLight_Min, RimLight_Max, RimLight_Strength): the world's materials are drawn at the file's strength.
        let file_strength = select(lg.rim.z, lg.rim.x, lg.kind == KIND_CHAR);
        let strength = clamp(file_strength, 0.0, 1.0) * lg.tune.y * eye_rim(lg.flags) * keep * select(1.0, 0.0, lg.base.w > 1.5 && lawn_top(lg.kind, lg.white.w, in.world_normal));
        // A made object's rim lies between the file's two edges (RimLight_Min, RimLight_Max); outside them it adds nothing.
        var edge_of = pow(1.0 - ndv, 3.0);
        if (lg.kind == 0u && lg.rim.y > lg.rim.x && (lg.flags & (F_FOLIAGE | F_LEAVES | F_CARD)) == 0u) {
            edge_of = smoothstep(lg.rim.x, lg.rim.y, 1.0 - ndv);
        }
        let rim = lg.rim_color.rgb * edge_of * strength;
        var lit = out.color.rgb;
        var edge = rim;
        // trees-glare-mint: a crown's rim is the leaf's own colour times the material's rim colour, as every other rim here. A conifer's rim colour
        // is far over 1 (green 6.9): added alone it painted the firs a pale mint. Trees and hedges; the encounter grass keeps its rim.
        // The same for a made world's plants (their leaves under Let's Go's object shading) and for the grass cards, whose rim colour is a teal.
        let plant = ((lg.flags & F_LEAVES) != 0u && lg.kind == 0u && lg.rim.w > 1.5) || (lg.flags & F_CARD) != 0u;
        if (((lg.flags & F_FOLIAGE) != 0u && (lg.flags & F_GRASS) == 0u) || plant) {
            edge = rim * pbr_input.material.base_color.rgb;
        }
        // An object's rim is lit as its face is. A reading from three measured houses (a wood wall, a shop's roof, a brick wall): Let's Go's
        // shaded sides read its shade colour with nothing added, and ours read lighter by each material's own rim colour.
        if (lg.kind == 0u && lg.rim.w > 1.5 && !plant) {
            edge = rim * object_lit(char_light(pbr_input));
        }
        if (lg.kind == 0u && lg.rim.w > 1.5 && (lg.flags & F_LEAVES) != 0u && (lg.flags & F_CARD) == 0u) {
            edge = vec3<f32>(0.0);      // a leaf's rim is in its own colour
        }
        if (lg.rim.w < -0.5) {
            edge = vec3<f32>(0.0);      // this crown's rim is in its own colour (foliage_shading)
            if ((lg.flags & F_FOLIAGE) == 0u) {
                // FieldGrassShader02's cards are lit elsewhere: the rim is added here, in its band, at the lit share.
                let band = saturate((1.0 - ndv - lg.rim.x) / max(max(lg.rim.x, lg.rim.y) - lg.rim.x, 1e-4)) * lg.rim.z;
                edge = lg.rim_color.rgb * band * object_lit(char_light(pbr_input));
            }
        }
        if (lg.kind == KIND_CHAR && (lg.flags & F_CLASSIC_COLOUR) != 0u) {
            // A move's wash is laid as the material's own light (move_screen.rs `washed`): the hue rebuild would take its colour
            // for the pictures', so it runs without it and the wash is added after (BUG-ad706e76).
            let laid = pbr_input.material.emissive.rgb * mix(1.0, view_bindings::view.exposure, pbr_input.material.emissive.a);
            lit = classic_colour(lit - laid, in, pbr_input) + laid;
            // The rim keeps classic's brightness and takes the texture's own colour, without the shaded
            // side's saturation boost (boosted, a yellow rim turned a saturated green-yellow fringe).
            let col = pbr_input.material.base_color.rgb;
            let t = dot(col, LUMA);
            if (t > 1e-4) {
                edge = col * (dot(rim, LUMA) / t);
            }
        }
        // Every rim but a person's (inside `char_shading`, which times the level there) is lit at the place's own level: added whole
        // in a cave lit at 0.3 it drew a bright yellow outline round every rock, and at night it glows on rocks, walls, trees and a
        // Pokemon alike.
        edge *= min(char_light(pbr_input).full / lg.light_ref, vec3<f32>(1.0));
        out.color = vec4<f32>((lit + edge) * lg.tune.z, out.color.a);
    }
    // The evolution scene's white: the lit colour drawn all white (alpha kept).
    if (lg.white.x > 0.0) {
        out.color = vec4<f32>(mix(out.color.rgb, vec3<f32>(1.0), clamp(lg.white.x, 0.0, 1.0)), out.color.a);
    }
    // A stat change's stripes: FireRed blends the stripes over the Pokemon (the field and arrows in the stat's colours, running up or down).
    if (lg.kind == KIND_CHAR && lg.stripe.x > 0.0) {
        let right = normalize(view_bindings::view.world_from_view[0].xyz);
        let tile = lg.stripe.z;
        let uv = vec2<f32>(dot(in.world_position.xyz, right) / tile, (lg.stripe.y - in.world_position.y) / tile);
        out.color = vec4<f32>(mix(out.color.rgb, stat_stripes(uv, lg.stripe.w > 0.5), lg.stripe.x), out.color.a);
    }
    // SWEET SCENT (fldeff_sweetscent.c): every palette fades toward red but the player's own, which is the materials marked F_SCENT_KEEP.
    // The people and Pokemon (KIND_CHAR, or a plain material marked F_SCENT_OBJECT) are the object palettes, blended on the pass after the
    // background's (palette.c 411-437): their value is e.y, the world's e.x.
    let object = lg.kind == KIND_CHAR || (lg.flags & F_SCENT_OBJECT) != 0u;
    let scent = select(fade_data.e.x, fade_data.e.y, object);
    if (scent > 0.0 && (lg.flags & (F_SCENT_KEEP | F_PLAIN)) == 0u) {
        // BlendPalette (palette.c): each channel moves toward the colour by y/16, on the palette's own (sRGB) values, with the exact transfer.
        let encoded = srgb_encode(max(out.color.rgb, vec3<f32>(0.0)));
        let blended = mix(encoded, vec3<f32>(1.0, 0.0, 0.0), clamp(scent, 0.0, 1.0));
        out.color = vec4<f32>(srgb_decode(blended), out.color.a);
    }
    if ((lg.flags & F_CLOUD) != 0u && lg.kind != KIND_CHAR && lg.kind != KIND_SKY) {
        out.color = vec4<f32>(out.color.rgb * cloud_factor(in, pbr_input), out.color.a);
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    // The weather's shade is a gamma shift of the palette (field_weather.c 442-475), so it is done per material, last, on the colour as the display
    // shows it (no more than full: a palette colour is never past it): an object event's palette (a person or a Pokemon, KIND_CHAR) takes the alt
    // table, which leaves the first three steps alone; everything else the map's palettes make takes the normal one.
    let shade = 1.0 - select(fade_data.shade.x, fade_data.shade.y, lg.kind == KIND_CHAR) * select(1.0, 0.0, (lg.flags & F_PLAIN) != 0u);
    if (shade < 1.0) {
        out.color = vec4<f32>(srgb_decode(min(srgb_encode(out.color.rgb), vec3<f32>(1.0)) * shade), out.color.a);
    }
#endif
    return out;
}
