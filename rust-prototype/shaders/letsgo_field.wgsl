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
// - with `--char-shading letsgo` (hidden, off by default: the owner kept the classic look, D-48),
//   people and Pokemon (KIND_CHAR) are shaded the Let's Go way instead of with PBR (BL-2946): the lit side is the colour texture, the shaded side the shadow-colour
//   texture (t1), the back the shadow colour times the material's deep-shadow colour, blended by the
//   material's light table (t3) at the sun's angle and shadow. A material without a shadow-colour
//   texture (people) gets one derived from its colour: darker and more saturated, by the median
//   relation of Let's Go's own shadow textures to their colour textures. The rim is the surface's own
//   colour times the material's rim colour, never plain white.
// - with `--char-shading classic-colour` (hidden, off by default, BL-2954 / D-49), people and Pokemon
//   keep the classic lighting's brightness at every pixel, so shadows fall exactly as in classic, but
//   take their colour from their own texture: on the lit side its hue and saturation, on the shaded side
//   the same hue with the saturation raised as Let's Go's own shadow textures raise it; the rim keeps
//   classic's brightness in the texture's own colour. Classic greys the shade because colourless light (the white rim, the reflections)
//   is added on top of a dimmed texture.
// It does not reproduce Let's Go's water scrolling or multi-layer blends.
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
    mesh_view_bindings as view_bindings,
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
    // The eye's two parts (EB-1): its numbers and the values the game sets (src/model_fx.rs).
    eye_cur: vec4<f32>,    // the frame's translate (u, v) and the iris's translate (u, v), as the pack's own values
    eye_scale: vec4<f32>,  // the frame's UV scale (u, v) and the iris's (u, v)
    eye_origin: vec4<f32>, // where the glb's UVs were written (u, v) and the frame's rest translate (u, v)
    eye_tint: vec4<f32>,   // the iris's colour tint (rgb) and its over-lerp
    eye_add: vec4<f32>,    // the iris's added colour (rgb) and 1 when the iris lies under the picture (SwitchPriority)
    // Gas and flame: the pack's own loop01 values at this moment (src/model_fx.rs).
    fx_a: vec4<f32>,
    fx_b: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> lg: LgParams;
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
@group(#{MATERIAL_BIND_GROUP}) @binding(111) var t5_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(112) var t5_smp: sampler;

// t0 is the importer's first picture: a flame's mask (KIND_FIRE).
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var t0_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var t0_smp: sampler;

// Texture-present bits (1 << slot) and switches; must match src/letsgo_material.rs.
const F_T1: u32 = 2u;
const F_T3: u32 = 8u;
const F_ON: u32 = 256u;
const F_LETSGO_CHAR: u32 = 4096u;
const F_LOOK_ALBEDO: u32 = 8192u;
const F_LOOK_LIGHT: u32 = 16384u;
const F_CLASSIC_COLOUR: u32 = 32768u;
const F_FOLIAGE: u32 = 65536u;
const KIND_TREE: u32 = 3u;
const KIND_SKY: u32 = 7u;
const KIND_CHAR: u32 = 8u;
const KIND_GAS: u32 = 10u;
const F_T0: u32 = 1u;
const F_T2: u32 = 4u;
const F_EYE: u32 = 131072u;
const F_FLAME_MOVES: u32 = 262144u;
const KIND_FIRE: u32 = 9u;
// A moving flame is lit as the baked one is: its colour shines (the importer's emissiveFactor).
const FIRE_SHINE: vec3<f32> = vec3<f32>(1.0, 0.85, 0.6);
const F_T4: u32 = 16u;
const F_T5: u32 = 32u;
// Gas: how see-through at most and its colours' gain against the sun-lit white level; how the smoke moves is the pack's
// own loop01 clip (fx_a, fx_b), never a speed written here.
const GAS_ALPHA: f32 = 0.95;
const GAS_GAIN: f32 = 1.6;
// The near side of the gas shell: this see-through against its far side.
const GAS_NEAR_SIDE: f32 = 0.2;
const PI: f32 = 3.141592653589793;
const LUMA: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);
// In a cast shadow a surface reads at most this far round the light table (the shadow-colour band).
const SHADOW_SIDE: f32 = 0.45;
// Derived shadow colour (no shadow-colour texture): the median relation of Let's Go's own shadow
// textures to their colour textures over 501 Pokemon materials, in linear light: 0.64 times the
// luminance and 1.33 times the saturation (a 1.55 mix away from grey gives that).
const DERIVED_DARK: f32 = 0.64;
const DERIVED_SAT: f32 = 1.55;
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

// How far round the light table a surface is (0 facing the sun, 1 facing away; the sun's shadow
// holds it in the shadow band), weighted over the directional lights by brightness, and their summed
// colour (with the ambient light) for the brightness of a fully lit surface.
struct CharLight {
    turn: f32,
    facing: f32,
    full: vec3<f32>,
}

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
    var full = view_bindings::lights.ambient_color.rgb;
    let n = view_bindings::lights.n_directional_lights;
    for (var i: u32 = 0u; i < n; i = i + 1u) {
        let light = &view_bindings::lights.directional_lights[i];
        let w = max(dot((*light).color.rgb, LUMA), 1e-4);
        var shadow = 1.0;
        if ((pbr_input.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u
                && ((*light).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
            shadow = shadows::fetch_directional_shadow(i, pbr_input.world_position, pbr_input.world_normal, view_z);
        }
        let half = 0.5 + 0.5 * dot(pbr_input.N, (*light).direction_to_light.xyz);
        facing += w * half;
        turn += w * (1.0 - mix(min(half, SHADOW_SIDE), half, shadow));
        weight += w;
        full += (*light).color.rgb / PI;
    }
    var out: CharLight;
    out.turn = select(0.5, turn / weight, weight > 0.0);
    out.facing = select(0.5, facing / weight, weight > 0.0);
    out.full = full * view_bindings::view.exposure;
    return out;
}

// Classic with coloured shade (BL-2954): the classic colour `c` keeps its brightness (luminance) at
// every pixel and takes its hue and saturation from the colour texture, richer where the surface turns
// from the sun.
fn classic_colour(c: vec3<f32>, pbr_input: PbrInput) -> vec3<f32> {
    let col = pbr_input.material.base_color.rgb;
    let shade = smoothstep(0.35, 0.6, char_light(pbr_input).turn);
    let grey = dot(col, LUMA);
    let rich = max(vec3<f32>(grey) + (col - vec3<f32>(grey)) * DERIVED_SAT, vec3<f32>(0.0));
    let tint = mix(col, rich, shade);
    let t = dot(tint, LUMA);
    if (t < 1e-4) {
        return c;
    }
    return tint * (dot(c, LUMA) / t);
}

// Foliage (BL-3047 LS-14a): Let's Go's trees and tall grass shade as one soft mass. The importer gave
// canopies rounded normals; both sides of a leaf card use them as they are (no flip for the back face, which
// is what made leaf cards read as dark shards), the light falls off over a wide soft step, and the shaded
// side is the colour tinted by the material's own shadow colour at the same brightness as Let's Go's.
fn foliage_shading(in: VertexOutput, pbr_input: PbrInput) -> vec3<f32> {
    let col = pbr_input.material.base_color.rgb;
    var p = pbr_input;
    p.N = normalize(in.world_normal);
    let l = char_light(p);
    if (lg.kind == KIND_TREE && (lg.flags & F_T1) != 0u) {
        // Let's Go's tree shader: the colour comes from its ramp (Texture02, bright at the top for full sun,
        // deeper green lower down), looked up by how far round from the sun the canopy's rounded normal is.
        // The importer baked the ramp's middle plus the leaf's detail into the base colour: the detail is
        // kept, softened, over the ramp's colour for this light.
        let v = mix(0.2, 0.6, smoothstep(0.1, 0.9, l.turn));
        let ramp = textureSampleLevel(t1_tex, t1_smp, vec2<f32>(0.5, v), 0.0).rgb;
        let mid = textureSampleLevel(t1_tex, t1_smp, vec2<f32>(0.5, 0.5), 0.0).rgb;
        let detail = (col - mid) * 0.5;
        return max(ramp + detail, vec3<f32>(0.0)) * (l.full / lg.light_ref);
    }
    let lit = 1.0 - smoothstep(0.3, 0.7, l.turn);
    let s = lg.shadow.rgb;
    let tint = s / max(dot(s, LUMA), 1e-4);
    let sdw = col * tint * FOLIAGE_SHADE;
    // As bright as the scene's sun-lit white makes the texture (no extra gain: the material's tune is for
    // people and Pokemon).
    let level = l.full / lg.light_ref * FOLIAGE_GAIN;
    return (col * lit + sdw * (1.0 - lit)) * level;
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
        sdw = textureSample(t1_tex, t1_smp, uv).rgb;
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
    let albedo = col * lit + sdw * shade + sdw * lg.deep.rgb * deep;
    // tune.x: the lit side's level against the scene's sun-lit white (lg.light_ref).
    let level = l.full * (lg.tune.x / lg.light_ref);
    // Rim: the surface's own colour times the material's rim colour, at the edge facing away from the
    // camera; tune.y keeps it only as strong as the outline against grass needs.
    let ndv = saturate(dot(pbr_input.N, pbr_input.V));
    let rim = col * lg.rim_color.rgb * pow(1.0 - ndv, 3.0) * clamp(lg.rim.x, 0.0, 1.0) * lg.tune.y;
    return (albedo + rim) * level * lg.tune.z;
}
#endif

fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((max(c, vec3<f32>(0.0)) + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

#ifndef PREPASS_PIPELINE
// An eye drawn in its two parts (EB-1, EB-2): the eye picture at its frame, the iris layer at its place, mixed as the
// importer's bake mixes them (char2glb.eye_layered: EY-1 and EY-2, the tints of EY-5), in the picture's own colour
// encoding, so at rest the result is the baked picture's texel. The mesh's UVs are written as
// raw * ColorUVScale + origin (V flipped); the frame's translate moves by (cur - rest), the iris reads raw * its
// scale + its translate.
fn eye_color(uv: vec2<f32>) -> vec4<f32> {
    let ruv = vec2<f32>((uv.x - lg.eye_origin.x) / lg.eye_scale.x, ((1.0 - uv.y) - lg.eye_origin.y) / lg.eye_scale.y);
    let fuv = vec2<f32>(uv.x + (lg.eye_cur.x - lg.eye_origin.z), uv.y - (lg.eye_cur.y - lg.eye_origin.w));
    let c = textureSample(t4_tex, t4_smp, fuv);
    if ((lg.flags & F_T5) == 0u) {
        return c;
    }
    let luv = vec2<f32>(ruv.x * lg.eye_scale.z + lg.eye_cur.z, 1.0 - (ruv.y * lg.eye_scale.w + lg.eye_cur.w));
    let l = textureSample(t5_tex, t5_smp, luv);
    let ce = srgb_encode(c.rgb);
    let le = clamp(srgb_encode(l.rgb) * lg.eye_tint.rgb + lg.eye_add.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    if (lg.eye_add.w > 0.5) {
        return vec4<f32>(srgb_decode(ce * c.a + le * (1.0 - c.a)), 1.0);
    }
    let k = l.a * lg.eye_tint.w;
    return vec4<f32>(srgb_decode(ce * (1.0 - k) + le * k), c.a);
}

// A flame that moves (BL-2931 E4): the baked flame is the mask picture (the first of the fill's pictures) as
// transparency between the material's outer and inner colour (char2glb.flame_texture); here the same mask is read
// through the loop01 clip's own scroll of that picture (fx_a: the translate's change since the clip's first frame).
fn flame_color(uv: vec2<f32>) -> vec4<f32> {
    var m = vec4<f32>(0.0);
    var shift = vec2<f32>(0.0);
    if ((lg.flags & F_T0) != 0u) {
        m = textureSample(t0_tex, t0_smp, uv + fx_a.xy);
    } else if ((lg.flags & F_T1) != 0u) {
        m = textureSample(t1_tex, t1_smp, uv + fx_a.zw);
    } else if ((lg.flags & F_T2) != 0u) {
        m = textureSample(t2_tex, t2_smp, uv);
    }
    let a = srgb_encode(m.rgb).r;
    let rgb = lg.base.rgb * (1.0 - a) + lg.deep.rgb * a;
    return vec4<f32>(srgb_decode(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0))), clamp(a * 1.15, 0.0, 1.0));
}
#endif

#ifndef PREPASS_PIPELINE
// The gas (BL-2931 E2, D-82 X-3): soft, see-through and slowly moving. The mask atlas gives the wisps' or
// puffs' shape with soft edges; two layers of the fill's smoke texture, at its two UV scales, slide at
// different speeds; the colour runs from the base to the layer colour of each pair by the smoke; it fades
// where the surface turns edge-on to the eye, so the face behind shows through.
fn gas(in: VertexOutput, pbr_input: PbrInput, is_front: bool) -> vec4<f32> {
#ifdef VERTEX_UVS_A
    let uv = in.uv;
#else
    let uv = vec2<f32>(0.0);
#endif
    // The mask atlas is read through the loop's own step (FireMask.transU: one cell of the eight at a time, wrapping).
    let muv = fract(uv + fx_a.xy);
    var mask = 1.0;
    if ((lg.flags & F_T2) != 0u) {
        mask = smoothstep(0.1, 0.9, textureSample(t2_tex, t2_smp, muv).r);
    }
    // The fill's two smoke layers: the pack's UV scales, and its own translate at this moment of the loop.
    var a = 0.6;
    var b = 0.6;
    if ((lg.flags & F_T4) != 0u) {
        a = textureSample(t4_tex, t4_smp, uv * lg.scroll_a.xy + fx_b.xy).r;
    }
    if ((lg.flags & F_T5) != 0u) {
        b = textureSample(t5_tex, t5_smp, uv * lg.scroll_a.zw + fx_b.zw).r;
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
#endif

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    // The importer's threshold is tested on the original alpha: alpha_discard below makes masked
    // survivors opaque. swap() also sets the material's own Mask cutoff to it, so the shadow and
    // depth passes (which use the base material's shaders) cut the same pixels.
#ifndef PREPASS_PIPELINE
    if ((lg.flags & F_EYE) != 0u) {
#ifdef VERTEX_UVS_A
        pbr_input.material.base_color = eye_color(in.uv);
#endif
    }
    if (lg.kind == KIND_FIRE && (lg.flags & F_FLAME_MOVES) != 0u) {
#ifdef VERTEX_UVS_A
        let f = flame_color(in.uv);
        pbr_input.material.base_color = f;
        pbr_input.material.emissive = vec4<f32>(f.rgb * FIRE_SHINE, 1.0);
#endif
    }
#endif
    if (lg.alpha_cut > 0.0 && pbr_input.material.base_color.a < lg.alpha_cut) {
        discard;
    }
    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);
#ifdef PREPASS_PIPELINE
    let out = deferred_output(in, pbr_input);
#else
    var out: FragmentOutput;
    if (lg.kind == KIND_GAS) {
        out.color = main_pass_post_lighting_processing(pbr_input, gas(in, pbr_input, is_front));
        return out;
    }
    let on = (lg.flags & F_ON) != 0u;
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
    if (lg.kind == KIND_SKY) {
        // Sky dome: unlit texture, scaled to the scene's sun-lit white level.
        out.color = vec4<f32>(pbr_input.material.base_color.rgb * lg.light_ref, 1.0);
    } else if (toon) {
        out.color = vec4<f32>(char_shading(in, pbr_input), pbr_input.material.base_color.a);
    } else if ((lg.flags & F_FOLIAGE) != 0u) {
        out.color = vec4<f32>(foliage_shading(in, pbr_input), pbr_input.material.base_color.a);
    } else {
        out.color = apply_pbr_lighting(pbr_input);
    }
    if (lg.kind != KIND_SKY && on && !toon) {
        let ndv = saturate(dot(normalize(pbr_input.N), normalize(pbr_input.V)));
        let strength = clamp(lg.rim.x, 0.0, 1.0) * lg.tune.y;
        let rim = lg.rim_color.rgb * pow(1.0 - ndv, 3.0) * strength;
        var lit = out.color.rgb;
        var edge = rim;
        if (lg.kind == KIND_CHAR && (lg.flags & F_CLASSIC_COLOUR) != 0u) {
            lit = classic_colour(lit, pbr_input);
            // The rim keeps classic's brightness and takes the texture's own colour, without the shaded
            // side's saturation boost (boosted, a yellow rim turned a saturated green-yellow fringe).
            let col = pbr_input.material.base_color.rgb;
            let t = dot(col, LUMA);
            if (t > 1e-4) {
                edge = col * (dot(rim, LUMA) / t);
            }
        }
        out.color = vec4<f32>((lit + edge) * lg.tune.z, out.color.a);
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
#endif
    return out;
}
