// Local stand-in (BL-2847) for the original assets/shaders/letsgo_field.wgsl, which was never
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
// - with Settings H (F_ON) adds the material's own rim colour and the overall gain (`tune`).
// It does not reproduce Let's Go's toon ramps, water scrolling or multi-layer blends.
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
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> lg: LgParams;

const F_ON: u32 = 256u;
const KIND_SKY: u32 = 7u;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    // The importer's threshold is tested on the original alpha: alpha_discard below makes masked
    // survivors opaque. swap() also sets the material's own Mask cutoff to it, so the shadow and
    // depth passes (which use the base material's shaders) cut the same pixels.
    if (lg.alpha_cut > 0.0 && pbr_input.material.base_color.a < lg.alpha_cut) {
        discard;
    }
    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);
#ifdef PREPASS_PIPELINE
    let out = deferred_output(in, pbr_input);
#else
    var out: FragmentOutput;
    if (lg.kind == KIND_SKY) {
        // Sky dome: unlit texture, scaled to the scene's sun-lit white level.
        out.color = vec4<f32>(pbr_input.material.base_color.rgb * lg.light_ref, 1.0);
    } else {
        out.color = apply_pbr_lighting(pbr_input);
    }
    if (lg.kind != KIND_SKY && (lg.flags & F_ON) != 0u) {
        let ndv = saturate(dot(normalize(pbr_input.N), normalize(pbr_input.V)));
        let strength = clamp(lg.rim.x, 0.0, 1.0) * lg.tune.y;
        let rim = lg.rim_color.rgb * pow(1.0 - ndv, 3.0) * strength;
        out.color = vec4<f32>((out.color.rgb + rim) * lg.tune.z, out.color.a);
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
#endif
    return out;
}
