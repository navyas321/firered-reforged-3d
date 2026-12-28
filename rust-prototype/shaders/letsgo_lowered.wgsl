// Rule C (BUG-74a32a17): made rock in the camera's way is LOWERED, never thinned. A vertex between the eye and RED is moved down toward the ground under it
// (the importer's second UV set, stand_in.foot_of) to a stump with its lid on, so the shell stays closed: nothing is seen through and nothing under a wall is in
// view. The one vertex stage of made rock in the forward, shadow and depth passes (letsgo_material::LgExt::specialize).
#import bevy_pbr::{mesh_functions, view_transformations::position_world_to_clip}
#ifdef PREPASS_PIPELINE
#import bevy_pbr::prepass_io::{Vertex, VertexOutput}
#else
#import bevy_pbr::forward_io::{Vertex, VertexOutput}
#endif

// (the same struct and binding as letsgo_field.wgsl's)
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

// (letsgo_material::lowered_y and lowered_amount hold the same rule, and its tests)
const STUMP: f32 = 0.3;

fn on_the_line(p: vec2<f32>, to: vec3<f32>, radius: f32) -> f32 {
    let eye = fade_data.a.xyz.xz;
    let line = to.xz - eye;
    let t = dot(p - eye, line) / max(dot(line, line), 1e-4);
    let off = length(p - (eye + line * clamp(t, 0.0, 1.0)));
    return (1.0 - smoothstep(0.6 * radius, radius, off)) * smoothstep(0.02, 0.1, t) * (1.0 - smoothstep(0.85, 0.95, t));
}

fn amount_at(p: vec2<f32>) -> f32 {
    let radius = fade_data.b.w;
    var a = on_the_line(p, fade_data.b.xyz, radius);
    for (var i = 0u; i < 12u; i++) {
        let other = fade_data.others[i];
        if (other.w > 0.0) {
            a = max(a, on_the_line(p, other.xyz, radius));
        }
    }
    a = max(a, 1.0 - smoothstep(1.6, 3.2, length(p - fade_data.a.xz)));      // rock at the lens
    return a * fade_data.a.w * fade_data.f.x;
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    var local = vertex.position;
#ifdef VERTEX_UVS_B
    let over = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(local, 1.0));
    let foot = vertex.uv_b.x;
    local.y = min(local.y, foot + STUMP + (1.0 - amount_at(over.xz)) * (local.y - foot));
#endif
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(local, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
#endif
#ifdef PREPASS_PIPELINE
#ifdef NORMAL_PREPASS_OR_DEFERRED_PREPASS
#ifdef VERTEX_NORMALS
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex.instance_index);
#endif
#ifdef VERTEX_TANGENTS
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(world_from_local, vertex.tangent, vertex.instance_index);
#endif
#endif
#ifdef MOTION_VECTOR_PREPASS
    out.previous_world_position = mesh_functions::mesh_position_local_to_world(mesh_functions::get_previous_world_from_local(vertex.instance_index), vec4<f32>(local, 1.0));
#endif
#else
#ifdef VERTEX_NORMALS
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex.instance_index);
#endif
#ifdef VERTEX_TANGENTS
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(world_from_local, vertex.tangent, vertex.instance_index);
#endif
#endif
#ifdef VERTEX_UVS_A
    out.uv = vertex.uv;
#endif
#ifdef VERTEX_UVS_B
    out.uv_b = vertex.uv_b;
#endif
#ifdef VERTEX_COLORS
    out.color = vertex.color;
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = vertex.instance_index;
#endif
#ifdef VISIBILITY_RANGE_DITHER
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(vertex.instance_index, world_from_local[3]);
#endif
    return out;
}
