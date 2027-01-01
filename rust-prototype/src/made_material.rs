//! A particle whose picture is a mask between two colours (made_move.rs, `second`): the first where the picture is light, the
//! second where it is dark, see-through by its own alpha, laid over the scene or added to it. Brilliant Diamond's materials
//! name this mix (first times the picture plus second times one less the picture); for Let's Go's it is what their two-channel
//! masks suggest, not read.
use bevy::asset::uuid_handle;
use bevy::mesh::{MeshVertexAttribute, MeshVertexBufferLayoutRef, VertexFormat};
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::{Shader, ShaderRef};
use firered_native_prototype::made_move::{Blend, LitBy, Program};

const SHADER: Handle<Shader> = uuid_handle!("2f8a6d51-7c34-4b0e-9d18-5a63c2e91b47");

pub(super) const WGSL: &str = r#"
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::view_transformations::{depth_ndc_to_view_z, frag_coord_to_ndc, position_ndc_to_world}
#import bevy_pbr::mesh_view_bindings::{view, lights}

struct Particle { first: vec4<f32>, second: vec4<f32>, cell: vec4<f32>, added: vec4<f32>, lie: vec4<f32>, over: vec4<f32>, wrap: vec4<f32>, join: vec4<f32>, soft: vec4<f32>, shift: vec4<f32>, places: vec4<f32>, third: vec4<f32>, turn: vec4<f32>, third_wrap: vec4<f32>, plus: vec4<f32>, kill: vec4<f32>, norml: vec4<f32>, dis: vec4<f32>, water_x: vec4<f32>, water_z: vec4<f32>, water_y: vec4<f32>, over_cell: vec4<f32>, lit_rim: vec4<f32>, bodies: array<vec4<f32>, 4>, floors: vec4<f32>, sea: vec4<f32> };
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> p: Particle;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var picture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var picture_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var worn: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var worn_sampler: sampler;
// A lit mesh's own highlight (join.z), by the mesh's own places.
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var shine: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var shine_sampler: sampler;
// The scene's depth in three layers: this frame's solid things, the last frame's, and the last frame's after the see-through
// pass (scene_depth.rs).
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var depth: texture_depth_2d_array;

// The third picture of a card laid apart.
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var last: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(9) var last_sampler: sampler;

// Where a sphere map is read (made_material.rs `sphere_at`): by the normal and the eye's ray in the view's space, the normal's depth
// held between 0.2 and 1.
fn sphere_at(n: vec3<f32>, e: vec3<f32>) -> vec2<f32> {
    let h = vec3<f32>(n.x, n.y, clamp(n.z, 0.2, 1.0));
    let r = e - 2.0 * dot(h, e) * h;
    let m = 2.0 * length(r + vec3<f32>(0.0, 0.0, 1.0));
    return vec2<f32>(0.5 + r.x / m, 0.5 - r.y / m);
}

// How much of a fall's card is left in its water's box (made_material.rs `water_share`).
fn water_share(at: vec3<f32>) -> f32 {
    // A box that cuts (the S.S. ANNE's foam beside rocks): all inside it, nothing outside.
    if (p.water_y.w > 0.5) {
        return select(0.0, 1.0, at.x >= p.water_x.x && at.x < p.water_x.y && at.z >= p.water_z.x && at.z < p.water_z.z);
    }
    let open = smoothstep(0.0, max(min(p.water_y.y / 2.0, (p.water_z.z - p.water_z.y) / 2.0), 0.0001), at.z - p.water_z.y);
    let west = mix(p.water_x.x, p.water_x.z, open);
    let east = mix(p.water_x.y, p.water_x.w, open);
    let across = smoothstep(0.0, max((east - west) / 4.0, 0.0001), min(at.x - west, east - at.x));
    let ends = smoothstep(0.0, max((p.water_z.z - p.water_z.y) / 4.0, 0.0001), p.water_z.z - at.z) * smoothstep(0.0, max(p.water_z.y - p.water_z.x, 0.0001), at.z - p.water_z.x);
    let up = 1.0 - smoothstep(0.0, max(p.water_y.y / 2.0, 0.0001), at.y - (p.water_y.x + p.water_y.y / 2.0));
    return across * ends * up * smoothstep(0.0, 0.2, at.y - p.water_y.x);
}

// The card's corner turned by minus `angle` about its middle, before a picture is laid on it.
fn turned(uv: vec2<f32>, angle: f32) -> vec2<f32> {
    // places.w: a sheet of cells whose game lays the pictures' turn, times and slide on the place in the whole sheet, the cell already
    // in it (Brilliant Diamond's particle program): the card's place goes into the cell first, and `read_laid` reads one cell.
    var at = uv;
    if (p.places.w > 0.5) {
        at = p.cell.xy + uv * p.cell.zw;
    }
    if (angle == 0.0) {
        return at;
    }
    let c = vec2<f32>(at.x - 0.5, 0.5 - at.y);
    let t = vec2<f32>(cos(angle) * c.x + sin(angle) * c.y, cos(angle) * c.y - sin(angle) * c.x);
    return vec2<f32>(0.5 + t.x, 0.5 - t.y);
}

// A place in a picture by its wrap: 0 as it is (the sampler's), 1 mirrored, 2 repeated, 3 the edge drawn out.
fn wrapped(x: f32, mode: f32) -> f32 {
    if (mode > 2.5) {
        return clamp(x, 0.0, 1.0);
    }
    if (mode > 1.5) {
        return fract(x);
    }
    if (mode > 0.5) {
        return 1.0 - abs(fract(x * 0.5) * 2.0 - 1.0);
    }
    return x;
}

// Where a picture is read: laid `lie.xy` times over what wears it, slid by `lie.zw`.
fn laid(uv: vec2<f32>, lie: vec4<f32>, wrap: vec2<f32>) -> vec2<f32> {
    let at = uv * lie.xy + lie.zw;
    return vec2<f32>(wrapped(at.x, wrap.x), wrapped(at.y, wrap.y));
}

// Where a picture of cells is read. A SHEET'S TIMES AND SLIDE ARE THE WHOLE PICTURE'S, as the game's program lays them: along an axis with
// several cells, laid other than once with nothing offset, the place runs on over the neighbouring cells and is wrapped over the whole.
fn sheet_place(uv: vec2<f32>, lie: vec4<f32>, wrap: vec2<f32>, cell: vec4<f32>) -> vec2<f32> {
    let one = laid(uv, lie, wrap) * cell.zw + cell.xy;
    let at = uv * lie.xy * cell.zw + lie.zw + cell.xy;
    let whole = vec2<f32>(wrapped(at.x, wrap.x), wrapped(at.y, wrap.y));
    let sheet = (cell.zw < vec2<f32>(1.0)) & ((lie.xy != vec2<f32>(1.0)) | (lie.zw != vec2<f32>(0.0)));
    return select(one, whole, sheet);
}

// A laid picture, read with the slopes of its place before the wrap: `fract` jumps from 1 to 0 on a line, and slopes taken across the
// jump ask for the picture's smallest level.
fn read_laid(t: texture_2d<f32>, s: sampler, uv: vec2<f32>, lie: vec4<f32>, wrap: vec2<f32>, cell: vec4<f32>) -> vec4<f32> {
    let at = uv * lie.xy + lie.zw;
    var of_cell = cell;
    if (p.places.w > 0.5) {
        of_cell = vec4<f32>(0.0, 0.0, 1.0, 1.0);
    }
    return textureSampleGrad(t, s, sheet_place(uv, lie, wrap, of_cell), dpdx(at) * of_cell.zw, dpdy(at) * of_cell.zw);
}

// A card's own place, held inside the card: at its edge a pixel whose centre lies outside the triangle reads a place past 0 to 1,
// which an atlas's cell or a repeated wrap answers with the neighbouring cell or the far side: a dashed line round the card.
fn held(uv: vec2<f32>, card: f32) -> vec2<f32> {
    if (card > 0.5) {
        return clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0));
    }
    return uv;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let own_place = held(in.uv, p.turn.w);
    // A shaped part's second places (places.x: the first picture is read at them; places.y: the second).
#ifdef VERTEX_UVS_B
    let second = in.uv_b;
#else
    let second = own_place;
#endif
    // With no second picture the texture is plain white and changes nothing.
    // Where the sphere map reads: z's bits say which pictures it places, 1 the first, 2 the one worn over it, 4 the third.
    let mapped = u32(p.places.z + 0.5);
    var ball = vec2<f32>(0.0);
    if (p.places.z > 0.5) {
        let n = normalize((view.view_from_world * vec4<f32>(normalize(in.world_normal), 0.0)).xyz);
        ball = sphere_at(n, normalize((view.view_from_world * vec4<f32>(in.world_position.xyz, 1.0)).xyz));
    }
    var own = select(own_place, second, p.places.y > 0.5);
    if ((mapped & 2u) != 0u) {
        own = ball;
    }
    var two = read_laid(worn, worn_sampler, turned(own, p.turn.y), p.over, p.wrap.zw, p.over_cell);
    // shift.z above a half: the worn picture is no layer but a map that shifts where the first is read, by shift.xy.
    var push = vec2<f32>(0.0);
    if (p.shift.z > 0.5) {
        push = (two.rg * 2.0 - 1.0) * p.shift.xy;
        two = vec4<f32>(1.0);
    }
    // y 3: a lit mesh. What it wears is its light tables, read by how its face stands to the sun (1 facing it, 0 turned away),
    // not a picture laid on it.
    var table = vec2<f32>(0.0);
    var mixed = vec3<f32>(0.0);
    if (p.added.y > 2.5 && p.added.y < 3.5) {
        var sun = vec3<f32>(0.0, 1.0, 0.0);
        if (lights.n_directional_lights > 0u) {
            sun = lights.directional_lights[0].direction_to_light;
        }
        var facet = normalize(in.world_normal);
        if (p.norml.z > 0.5) {
            // The map's channels (a reading: red, near whole everywhere, is the way out), in a frame made from the screen's
            // slopes of the place and the coordinates.
            let s = textureSampleLevel(picture, picture_sampler, own_place, 0.0).rgb * 2.0 - 1.0;
            let dp1 = dpdx(in.world_position.xyz);
            let dp2 = dpdy(in.world_position.xyz);
            let du1 = dpdx(in.uv);
            let du2 = dpdy(in.uv);
            let side = cross(dp2, facet);
            let up = cross(facet, dp1);
            let t_way = side * du1.x + up * du2.x;
            let b_way = side * du1.y + up * du2.y;
            let size = inverseSqrt(max(max(dot(t_way, t_way), dot(b_way, b_way)), 1e-12));
            facet = normalize(t_way * size * s.g + b_way * size * s.b + facet * s.r);
        }
        let across = 0.5 + 0.5 * dot(facet, sun);
        let read = textureSampleLevel(worn, worn_sampler, vec2<f32>(across, 0.5), 0.0);
        table = read.rg;
        mixed = vec3<f32>(table.x);
        // A coloured ramp (added.y 3.25): three mixes, and what is added in alpha.
        if (p.added.y > 3.1) {
            mixed = read.rgb;
            table = vec2<f32>(read.r, read.a);
        }
        two = vec4<f32>(1.0);
    }
    // z 1: the first picture is placed by the sphere map (`ball`), then laid by its own numbers as any other.
    var first = select(own_place, second, p.places.x > 0.5);
    if ((mapped & 1u) != 0u) {
        first = ball;
    }
    let one = read_laid(picture, picture_sampler, turned(first, p.turn.x), p.lie + vec4<f32>(0.0, 0.0, push), p.wrap.xy, p.cell);
    // (plain white where there is none)
    var three_place = own_place;
    if ((mapped & 4u) != 0u) {
        three_place = ball;
    }
    let three = read_laid(last, last_sampler, turned(three_place, p.turn.z), p.third, p.third_wrap.xy, vec4<f32>(0.0, 0.0, 1.0, 1.0));
    var t = one * two;
    // x: the second picture's alpha is added to the first's (1) or taken from it (2), not multiplied.
    if (p.join.x > 1.5) {
        t.a = clamp(one.a - two.a, 0.0, 1.0);
    } else if (p.join.x > 0.5) {
        // (under the cut the program adds them as they are, and the particle's alpha joins before it is held to one)
        t.a = min(one.a + two.a, select(1.0, 2.0, p.added.w > 0.5 && p.added.w < 1.5));
    }
    // y: the colour's own join, the same three ways.
    if (p.join.y > 2.5) {
        t = vec4<f32>(one.rgb + two.rgb, t.a);
    } else if (p.join.y > 1.5) {
        t = vec4<f32>(max(one.rgb - two.rgb, vec3<f32>(0.0)), t.a);
    } else if (p.join.y > 0.5) {
        t = vec4<f32>(min(one.rgb + two.rgb, vec3<f32>(1.0)), t.a);
    }
    // The third joins what the two made: z its alpha, w its colour, each multiplied (0), added (1) or taken away (2).
    let joined = t;
    if (p.third_wrap.z > 1.5) {
        t.a = clamp(joined.a - three.a, 0.0, 1.0);
    } else if (p.third_wrap.z > 0.5) {
        t.a = min(joined.a + three.a, 1.0);
    } else {
        t.a = joined.a * three.a;
    }
    if (p.third_wrap.w > 2.5) {
        t = vec4<f32>(joined.rgb + three.rgb, t.a);
    } else if (p.third_wrap.w > 1.5) {
        t = vec4<f32>(max(joined.rgb - three.rgb, vec3<f32>(0.0)), t.a);
    } else if (p.third_wrap.w > 0.5) {
        t = vec4<f32>(min(joined.rgb + three.rgb, vec3<f32>(1.0)), t.a);
    } else {
        t = vec4<f32>(joined.rgb * three.rgb, t.a);
    }
    // join.w: the picture holds half its colour about 128, so it may be below nothing (`signed`).
    if (p.join.w > 0.5) {
        t = vec4<f32>((t.rgb * 510.0 - 256.0) / 255.0, t.a);
    }
    // y: how the two colours meet the picture: 0 mixed by it, 1 the first times it, 2 that plus the second.
    // The picture's colour raised to the material's power (shift.w), before the two colours meet.
    if (p.shift.w > 0.0) {
        t = vec4<f32>(pow(t.rgb, vec3<f32>(p.shift.w)), t.a);
    }
    var colour = mix(p.second.rgb, p.first.rgb, t.rgb);
    // kill.w: a smoke's two tones, by its picture's red alone.
    if (p.kill.w > 0.0) {
        colour = mix(p.second.rgb, p.first.rgb, clamp(t.r * p.kill.w, 0.0, 1.0));
    }
    var dissolved_alpha = 0.0;
    if (p.added.y > 4.5) {
        // y 5: `dissolve_tex01_col_multi` by the game's own program (made_material.rs `dissolved`): dis j, k, m, own alpha.
        let n = three.r;
        // (both edges floored, as the game's program: steps, not slopes)
        let e1 = clamp(floor((2.0 * n + p.dis.x) * p.first.a), 0.0, 1.0);
        let e2 = clamp(floor((2.0 * n + 1.0) * p.first.a), 0.0, 1.0);
        colour = p.first.rgb * (p.dis.y + (1.0 - p.dis.y) * one.rgb * two.rgb) + p.second.rgb * p.second.a * e2 * (1.0 - e1);
        dissolved_alpha = one.a * e2 * p.dis.w * p.dis.z;
        // (a mesh: its point's own alpha multiplies the particle's, outside both clamps)
#ifdef VERTEX_COLORS
        dissolved_alpha *= in.color.a;
#endif
    } else if (p.added.y > 3.5) {
        // y 4: the ice combiner (`ice_colour`): third holds the rim's edges, its power and its share; the second picture is
        // added by the second colour's alpha, and only the first picture's alpha counts.
        let facing = abs(dot(normalize(in.world_normal), normalize(view.world_position - in.world_position.xyz)));
        let step = clamp((facing - p.third.x) / (p.third.y - p.third.x), 0.0, 1.0);
        let rim = pow(step * step * (3.0 - 2.0 * step), p.third.z) * p.third.w;
        colour = mix(p.second.rgb * 0.75, p.first.rgb, one.rgb) + two.rgb * p.second.a + p.second.rgb * rim;
        t.a = one.a;
    } else if (p.added.y > 2.5) {
        colour = mix(p.second.rgb, p.first.rgb, mixed) * t.rgb + vec3<f32>(table.y);
        if (p.norml.z > 0.5) {
            // (the first picture is the normal map, no colour of its own)
            colour = mix(p.second.rgb, p.first.rgb, mixed) + vec3<f32>(table.y);
            let squarely = abs(dot(normalize(in.world_normal), normalize(view.world_position - in.world_position.xyz)));
            colour += vec3<f32>(textureSampleLevel(shine, shine_sampler, own_place, 0.0).r * smoothstep(p.norml.x, p.norml.y, 1.0 - squarely));
        } else if (p.join.z > 0.5) {
            // Its own highlight, as on the models (their gloss power, 3): added all over, a coin was white.
            var sun = vec3<f32>(0.0, 1.0, 0.0);
            if (lights.n_directional_lights > 0u) {
                sun = lights.directional_lights[0].direction_to_light;
            }
            let n = normalize(in.world_normal);
            let eye = normalize(view.world_position - in.world_position.xyz);
            let mirrored = reflect(-sun, n);
            let gloss = pow(clamp(dot(mirrored, eye), 0.0, 1.0), 3.0) * clamp(dot(n, sun), 0.0, 1.0);
            colour += vec3<f32>(textureSampleLevel(shine, shine_sampler, own_place, 0.0).r * gloss);
        }
    } else if (p.added.y > 1.5) {
        colour = p.first.rgb * t.rgb + p.second.rgb;
    } else if (p.added.y > 0.5) {
        colour = p.first.rgb * t.rgb;
    }
    // A rim the program lights (`rim_at`): the body is the first colour alone, and the second is added where the surface turns
    // edge on (BUG-5e1a7c2f).
    if (p.lit_rim.w > 0.0) {
        let facing = abs(dot(normalize(in.world_normal), normalize(view.world_position - in.world_position.xyz)));
        colour = p.first.rgb + p.second.rgb * p.lit_rim.w * pow(1.0 - smoothstep(p.lit_rim.x, p.lit_rim.y, facing), p.lit_rim.z);
    }
    // A mesh whose points hold their own colour is multiplied by it (white where they hold none).
#ifdef VERTEX_COLORS
    // (kill.y: the emitter's program adds it, SUPERPOWER's hoop)
    if (p.added.y < 4.5) {
        colour = select(colour * in.color.rgb, colour + in.color.rgb, p.kill.y > 0.5);
    }
#endif
    // The primitive words Plus and Minus: added to the finished colour.
    colour += p.plus.rgb;
    // z 1: the numbers are screen values: made linear light once put together. z 2: screen values drawn onto a picture of screen
    // values (screen_layer.rs), given as they are.
    if (p.added.z > 0.5 && p.added.z < 1.5) {
        colour = pow(max(colour, vec3<f32>(0.0)), vec3<f32>(2.2));
    }
    // A soft card of the made world, laid over, holds no colour over white: Let's Go's picture cannot.
    if (p.soft.x > 0.0 && p.soft.y > 0.5 && (p.added.x < 0.5 || p.added.x > 2.5)) {
        colour = min(colour, vec3<f32>(1.0));
    }
    var alpha = clamp(t.a * p.first.a, 0.0, 1.0);
    // w: the alpha is cut texel by texel: twice what the particle's and the picture's pass one (Let's Go's own program).
    if (p.added.w > 0.5) {
        alpha = clamp((p.first.a + t.a - 1.0) * 2.0, 0.0, 1.0);
    }
    // w 2 and 3: the picture wears away: its alpha less the particle's (four times over at 3), times the alpha in second.w.
    if (p.added.w > 1.5) {
        alpha = clamp((t.a - p.first.a) * select(1.0, 4.0, p.added.w > 2.5), 0.0, 1.0) * p.second.a;
    }
    // A mesh whose points hold their own alpha thins with it. w 4 and 5: the wear is taken off the picture times that alpha.
#ifdef VERTEX_COLORS
    if (p.added.w > 3.5) {
        alpha = clamp((t.a * in.color.a - p.first.a) * select(1.0, 4.0, p.added.w > 4.5), 0.0, 1.0) * p.second.a;
    } else if (p.added.w > 0.5 && p.added.w < 1.5) {
        alpha = clamp((p.first.a + t.a * in.color.a - 1.0) * 2.0, 0.0, 1.0);
    } else {
        alpha *= in.color.a;
    }
#endif
    if (p.added.y > 4.5) {
        alpha = clamp(dissolved_alpha, 0.0, 1.0);
    }
    // The primitive words Plus and Minus on the alpha.
    alpha = clamp(alpha + p.plus.w, 0.0, 1.0);
    // The emitter's alpha test (kill.x): its picture program kills what is at or under it, ahead of the soft edge's fade.
    if (p.kill.x > 0.0 && alpha <= p.kill.x) {
        discard;
    }
    // w under zero: an alpha test at that much; what it keeps takes the place of what is behind, its colour times its alpha.
    if (p.added.w < 0.0) {
        if (alpha < -p.added.w) {
            discard;
        }
        return vec4<f32>(colour * select(alpha, 1.0, p.kill.z < -0.5), 1.0);
    }
    // kill.z: a cover, its colour times its alpha in the place of what is behind.
    if (p.kill.z > 0.5) {
        return vec4<f32>(colour * alpha, 1.0);
    }
    // A soft particle thins as the solid scene comes up behind it.
    var fade = 1.0;
    // A fall's foam and mist thin to nothing toward the rim of their water's box (BUG-5e1a7bcc).
    if (p.water_y.z > 0.5) {
        fade = water_share(in.world_position.xyz);
        alpha = alpha * fade;
    }
    if (p.soft.x > 0.0) {
        let at = vec2<i32>(in.position.xy);
        var solid = textureLoad(depth, at, 0, 0);
        let after = textureLoad(depth, at, 2, 0);
        // (the sea: the see-through pass of the frame before drew depth nearer than that frame's solid things)
        if (after > textureLoad(depth, at, 1, 0)) {
            // A move's part takes it for the sea only at the sea's face (p.sea: its height, and whether this battle has one):
            // a move's own see-through solid of the picture before leaves no hole (BUG-5e1a7c9c).
            let drawn = position_ndc_to_world(frag_coord_to_ndc(vec4<f32>(in.position.xy, after, 1.0))).y;
            if (p.soft.y > 0.5 || (p.sea.y > 0.5 && abs(drawn - p.sea.x) < 0.3)) {
                solid = max(solid, after);
            }
        }
        let behind = depth_ndc_to_view_z(in.position.z) - depth_ndc_to_view_z(solid);
        var share = clamp(behind / p.soft.x, 0.0, 1.0);
        // A Let's Go move's soft part thins by the scenery, not by a Pokemon (BUG-ad706e76): where the solid thing at this pixel
        // is one of the bodies (its place, over its floor), nothing thins. No body is given to any other part.
        if (share < 1.0) {
            let point = position_ndc_to_world(frag_coord_to_ndc(vec4<f32>(in.position.xy, solid, 1.0)));
            for (var i = 0u; i < 4u; i++) {
                let b = p.bodies[i];
                if (b.z > 0.0 && distance(point.xz, b.xy) < b.z && point.y > p.floors[i] && point.y < b.w) {
                    share = 1.0;
                }
            }
        }
        fade = fade * share;
        alpha = alpha * share;
    }
    // z, w: a mesh fades by how squarely its face is to the eye, a smooth step between the two (none where they are one).
    if (p.soft.z != p.soft.w) {
        let facing = abs(dot(normalize(in.world_normal), normalize(view.world_position - in.world_position.xyz)));
        let left = smoothstep(0.0, 1.0, (facing - p.soft.z) / (p.soft.w - p.soft.z));
        alpha = alpha * left;
        fade = fade * left;
    }
    // 6: nothing, drawn with `floors`: what is behind is left as it is, and nothing of it below zero (a part takes it away first).
    if (p.added.x > 5.5) {
        return vec4<f32>(0.0);
    }
    // 5: what is behind, less the colour as far as the alpha goes (the pipeline's own blend: `takes_away`).
    if (p.added.x > 4.5) {
        return vec4<f32>(colour, alpha);
    }
    // x: how it is laid on: 0 over, 1 added, 2 solid, 3 over with the colour already carrying its alpha, 4 multiplied
    // (what is behind, times the colour as far as the alpha goes).
    if (p.added.x > 3.5) {
        return vec4<f32>(colour * alpha, alpha);
    }
    if (p.added.x > 2.5) {
        return vec4<f32>(colour * p.first.a * fade, alpha);
    }
    if (p.added.x > 1.5) {
        return vec4<f32>(colour, 1.0);
    }
    // An added picture is given multiplied by its own alpha, with none to cover what is behind.
    if (p.added.x > 0.5) {
        return vec4<f32>(colour * alpha, 0.0);
    }
    return vec4<f32>(colour, alpha);
}
"#;

/// `dissolve_tex01_col_multi` by the game's own program (the WGSL's added.y 5 holds the same sum): the colour and the alpha
/// from the two colours and their alphas, the particle's own alpha, the two pictures, the noise at `n` and [j, k, m].
#[cfg(test)]
pub(super) fn dissolved(c0: [f32; 3], c1: [f32; 3], a0: f32, a1: f32, own: f32, t0: [f32; 4], t1: [f32; 3], n: f32, [j, k, m]: [f32; 3], point: f32) -> ([f32; 3], f32) {
    let e1 = ((2. * n + j) * a0).floor().clamp(0., 1.);
    let e2 = ((2. * n + 1.) * a0).floor().clamp(0., 1.);
    let colour = std::array::from_fn(|i| c0[i] * (k + (1. - k) * t0[i] * t1[i]) + c1[i] * a1 * e2 * (1. - e1));
    (colour, t0[3] * e2 * own * m * point)
}

#[cfg(test)]
mod alpha_test_tests {
    #[test]
    fn a_texel_at_or_under_the_emitters_alpha_figure_is_not_drawn() {
        assert!(super::WGSL.contains("if (p.kill.x > 0.0 && alpha <= p.kill.x) {\n        discard;"));
    }
}

#[derive(Clone, Debug, ShaderType)]
pub(super) struct Particle {
    pub first: Vec4,
    pub second: Vec4,
    /// The cell's corner and size in the picture.
    pub cell: Vec4,
    /// x: 0 over, 1 added, 2 solid, 3 premultiplied; y: the combine; z above a half: screen values; w above a half: cut alpha; 2 and 3: the picture wears away (once, four times); w under zero: an alpha test at -w.
    pub added: Vec4,
    /// How the first and the second picture lie: times across and down, slid across and down (one, one, none, none: as they are).
    pub lie: Vec4,
    pub over: Vec4,
    /// The wraps of both (`made_move::Picture::wraps`).
    pub wrap: Vec4,
    /// x: how the second picture's alpha joins the first's (`made_move::Picture::joined`); y: its colour (`joined_colour`).
    pub join: Vec4,
    /// x: the cells over which the particle thins as the solid scene comes up behind it (0: it does not). y: it lies in the made
    /// world. z, w: its fade by the view angle.
    pub soft: Vec4,
    /// xy: how far the worn picture shifts where the first is read; z above a half: it does.
    pub shift: Vec4,
    /// x, y: the first, the second picture is read at a mesh's second places.
    pub places: Vec4,
    /// How the third picture lies; how far each of the three is turned (x, y, z, radians); the third's wraps (x, y) and how its
    /// alpha (z) and colour (w) join.
    pub third: Vec4,
    pub turn: Vec4,
    pub third_wrap: Vec4,
    /// Added to the finished colour (xyz) and alpha (w).
    pub plus: Vec4,
    /// x: a texel whose alpha is at most this is not drawn (`made_move::Emitter::alpha_test`; 0: none).
    /// y: the points' colour is added. z: a cover. w: a smoke's tone.
    pub kill: Vec4,
    /// xy: a normal-mapped lit mesh's outline steps; z above a half: it is one.
    pub norml: Vec4,
    /// `dissolved` (added.y 5): j, k, m and the particle's own alpha.
    pub dis: Vec4,
    /// A fall's water box (`made_move::Water`): its four x; its north, foot and south; level, high, a mark above a half that it is there.
    pub water_x: Vec4,
    pub water_z: Vec4,
    pub water_y: Vec4,
    /// The worn picture's cell, as `cell` is the first's (0, 0, 1, 1: all of it).
    pub over_cell: Vec4,
    /// `made_move::Emitter::lit_rim` (from, to, power, strength; all nothing: none).
    pub lit_rim: Vec4,
    /// The bodies a soft part does not thin on: x, z, radius and top of each (a radius of nothing: none).
    pub bodies: [Vec4; 4],
    /// Each body's floor: what lies under it is ground and thins as ever.
    pub floors: Vec4,
    /// x: the height of the sea's face in this battle; y above a half: it has one (`after_is_the_sea`).
    pub sea: Vec4,
}

/// How far over its feet a body's own surface begins, and how far over its height it may reach, metres and times.
const BODY_FLOOR: f32 = 0.03;
const BODY_TOP: f32 = 1.1;

/// The bodies of a soft part's uniform from those that stand: (feet, height, radius) of each, four at most.
pub(super) fn bodies_of(stand: &[(Vec3, f32, f32)]) -> ([Vec4; 4], Vec4) {
    let (mut bodies, mut floors) = ([Vec4::ZERO; 4], [0.; 4]);
    for (i, (feet, height, radius)) in stand.iter().take(4).enumerate() {
        bodies[i] = Vec4::new(feet.x, feet.z, *radius, feet.y + height * BODY_TOP);
        floors[i] = feet.y + BODY_FLOOR;
    }
    (bodies, floors.into())
}

/// How far from the sea's face what the see-through pass drew is still the sea, metres (the shader's own figure).
#[cfg(test)]
const SEA_FACE: f32 = 0.3;

/// Whether the last picture's see-through depth, at the height `drawn`, is the sea's to a soft part of the made world (`world`)
/// or of a move in a battle whose sea stands at `sea`. (The shader's twin.)
#[cfg(test)]
fn after_is_the_sea(world: bool, sea: Option<f32>, drawn: f32) -> bool {
    world || sea.is_some_and(|y| (drawn - y).abs() < SEA_FACE)
}

/// Gives the moves' soft parts the bodies they do not thin on; the made world's mist (`soft.y` 1) is not touched. A material is
/// written only where what it holds differs.
pub(super) fn keep_bodies_out(twos: &mut Assets<TwoColour>, (bodies, floors): ([Vec4; 4], Vec4), sea: Option<f32>) {
    let sea = sea.map_or(Vec4::ZERO, |y| Vec4::new(y, 1., 0., 0.));
    let stale: Vec<_> = twos
        .iter()
        .filter(|(_, m)| m.particle.soft.x > 0. && m.particle.soft.y < 0.5 && (m.particle.bodies != bodies || m.particle.floors != floors || m.particle.sea != sea))
        .map(|(id, _)| id)
        .collect();
    for id in stale {
        if let Some(material) = twos.get_mut(id) {
            (material.particle.bodies, material.particle.floors, material.particle.sea) = (bodies, floors, sea);
        }
    }
}

/// How much of a soft part is left `soft` cells thick with the solid thing at its pixel `behind` it, that thing at `point`.
/// (The shader's twin.)
#[cfg(test)]
fn share_left(behind: f32, soft: f32, point: Vec3, (bodies, floors): ([Vec4; 4], Vec4)) -> f32 {
    let on_body = (0..4).any(|i| {
        let b = bodies[i];
        b.z > 0. && bevy::math::Vec2::new(point.x, point.z).distance(bevy::math::Vec2::new(b.x, b.y)) < b.z && point.y > floors[i] && point.y < b.w
    });
    if on_body { 1. } else { (behind / soft).clamp(0., 1.) }
}

/// BUG-5e1a7c36's sister, BUG-ad706e76: CONFUSION's white ball two centimetres before METAPOD was thinned by METAPOD itself.
#[test]
fn a_lets_go_soft_card_does_not_thin_on_a_pokemon() {
    let body = bodies_of(&[(Vec3::new(0., 0., -3.8), 0.8, 0.4)]);
    let none = ([Vec4::ZERO; 4], Vec4::ZERO);
    let skin = Vec3::new(0., 0.4, -3.5);
    assert_eq!(share_left(0.02, 0.15, skin, body), 1., "Let's Go's: the skin just behind the card does not thin it");
    assert!((share_left(0.02, 0.15, skin, none) - 0.13).abs() < 0.01, "Diamond's: it does");
    let ground = Vec3::new(0., 0., -3.6);
    assert!((share_left(0.05, 0.15, ground, body) - 0.33).abs() < 0.01, "the ground at its feet thins it as ever");
    assert_eq!(share_left(3., 0.15, ground, body), 1.);
}

/// BUG-5e1a7c9c: EGG BOMB's white star had a round hole for two pictures where the egg had been: the see-through depth of the
/// picture before was taken as solid wherever it stood, though it is kept for the sea alone.
#[test]
fn a_move_s_part_heeds_the_last_picture_s_see_through_depth_at_the_sea_s_face_alone() {
    assert!(!after_is_the_sea(false, None, 1.2), "no sea in this battle: never");
    assert!(!after_is_the_sea(false, Some(0.), 1.2), "the egg over the water a picture ago: the star keeps its alpha");
    assert!(after_is_the_sea(false, Some(0.), 0.05), "the sea itself");
    assert!(after_is_the_sea(true, None, 1.2), "the made world's mist as before");
    assert!(WGSL.contains("if (p.soft.y > 0.5 || (p.sea.y > 0.5 && abs(drawn - p.sea.x) < 0.3)) {"));
}

#[test]
fn the_shader_leaves_the_bodies_out_of_the_thinning() {
    assert!(WGSL.contains("let b = p.bodies[i];") && WGSL.contains("point.y > p.floors[i]"));
}

/// The colour of a laid-over card: a soft card of the made world (`world` 1) holds none over white, as Let's Go's picture
/// cannot: its mist's second colour has twice white's blue, and the patches it left were lilac. A move's cards are not touched.
#[cfg(test)]
pub(super) fn world_cut(colour: [f32; 3], soft: f32, world: f32, laid: f32) -> [f32; 3] {
    if soft > 0. && world > 0.5 && !(0.5..=2.5).contains(&laid) { colour.map(|c| c.min(1.)) } else { colour }
}

/// The shader's wear of a mesh whose points hold their own alpha, for the tests: that alpha before the wear (`points_first`) or
/// after it.
#[cfg(test)]
pub(super) fn worn_alpha(picture: f32, point: f32, worn: f32, times: f32, fade: f32, points_first: bool) -> f32 {
    let (before, after) = if points_first { (point, 1.) } else { (1., point) };
    ((picture * before - worn) * times).clamp(0., 1.) * fade * after
}

/// The shader's raising of a picture's colour, for the tests (0: none said).
#[cfg(test)]
pub(super) fn powered(value: f32, power: f32) -> f32 {
    if power > 0. { value.powf(power) } else { value }
}

/// The shader's `turned`, for the tests: where on the unturned card the place `uv` of a card turned by `angle` reads.
#[cfg(test)]
fn turned(uv: [f32; 2], angle: f32) -> [f32; 2] {
    let c = [uv[0] - 0.5, 0.5 - uv[1]];
    let t = [angle.cos() * c[0] + angle.sin() * c[1], angle.cos() * c[1] - angle.sin() * c[0]];
    [0.5 + t[0], 0.5 - t[1]]
}

#[cfg(test)]
mod turn_tests {
    #[test]
    fn a_half_turn_lays_a_picture_s_first_row_at_its_bottom() {
        let [u, v] = super::turned([0.5, 0.0], 3.1416);
        assert!((u - 0.5).abs() < 1e-3 && (v - 1.0).abs() < 1e-3, "{u} {v}");
    }

    #[test]
    fn a_quarter_turn_lays_the_pictures_across_along_the_cards_down() {
        for down in [0.1, 0.5, 0.9] {
            let [across, _] = super::turned([0.3, down], std::f32::consts::FRAC_PI_2);
            assert!((across - (1. - down)).abs() < 1e-5, "{down} {across}");
        }
        assert_eq!(super::turned([0.3, 0.7], 0.), [0.3, 0.7]);
    }
}

/// How much of a fall's card is left at `at` in its water's box (`made_move::Water`): thinning to nothing toward the box's sides (the fall's
/// north of its foot line, opening to the pool's south of it), its two ends, half its height over the water and down to the water; 1 with no box. The shader
/// says the same (BUG-5e1a7bcc: the foam stood solid on rock and floor; the figures of the box are ours, from Diamond's Victory Road).
#[cfg(test)]
pub(super) fn water_share(at: Vec3, water: Option<firered_native_prototype::made_move::Water>) -> f32 {
    let Some([x, z, y]) = water else { return 1. };
    if y[3] > 0.5 {
        return if at.x >= x[0] && at.x < x[1] && at.z >= z[0] && at.z < z[2] { 1. } else { 0. };
    }
    let step = |v: f32, over: f32| {
        let t = (v / over.max(1e-4)).clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    // South of the foot line the sides open from the fall's to the pool's: at once it was a ruler-straight edge beside the foot.
    let open = step(at.z - z[1], (y[1] / 2.).min((z[2] - z[1]) / 2.));
    let (west, east) = (x[0] + (x[2] - x[0]) * open, x[1] + (x[3] - x[1]) * open);
    let across = step((at.x - west).min(east - at.x), (east - west) / 4.);
    let ends = step(z[2] - at.z, (z[2] - z[1]) / 4.) * step(at.z - z[0], z[1] - z[0]);
    let up = 1. - step(at.y - (y[0] + y[1] / 2.), y[1] / 2.);
    across * ends * up * step(at.y - y[0], 0.2)
}

/// How much of a soft particle is left with the solid scene `behind` cells behind it along the eye's line, `distance` its own.
#[cfg(test)]
pub(super) fn soft_fade(behind: f32, distance: f32) -> f32 {
    if distance > 0. { (behind / distance).clamp(0., 1.) } else { 1. }
}

/// The side of a mesh particle that is not drawn: none, or for one that shows its inside alone (`_Cull` 1) the faces toward the eye.
fn culled(inside: bool) -> Option<bevy::render::render_resource::Face> {
    inside.then_some(bevy::render::render_resource::Face::Front)
}

/// `culled`, and for a mesh that draws its near faces alone (`_Cull` 2) the faces turned from the eye.
fn cull_of(inside: bool, near: bool) -> Option<bevy::render::render_resource::Face> {
    culled(inside).or(near.then_some(bevy::render::render_resource::Face::Back))
}

#[test]
fn a_mesh_that_cuts_its_far_faces_draws_the_near_ones() {
    use bevy::render::render_resource::Face;
    assert_eq!((cull_of(false, false), cull_of(true, false), cull_of(false, true)), (None, Some(Face::Front), Some(Face::Back)));
}

#[test]
fn a_mesh_shown_from_inside_loses_its_near_faces_alone() {
    assert_eq!((culled(false), culled(true)), (None, Some(bevy::render::render_resource::Face::Front)));
}

const TURNED_SHADER: Handle<Shader> = uuid_handle!("9a4c2e17-3b58-4d06-a1f9-5e8b7c0d2a63");

/// The points' stage of a Let's Go mesh particle (BUG-5e1a7bf7, D-2349, design/solar-beam-green-design-1231.md): the game's program
/// turns a mesh's normal by the particle's own axes, each one long, and the part's size goes into its place alone. Bevy's own
/// divides the normal by the size, and SOLAR BEAM's beam, twelve times as long as it is wide, was all rim.
pub(super) const TURNED_WGSL: &str = r#"#import bevy_pbr::{mesh_functions, view_transformations::position_world_to_clip}
#import bevy_pbr::forward_io::{Vertex, VertexOutput}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
#ifdef VERTEX_NORMALS
    var x = world_from_local[0].xyz;
    var y = world_from_local[1].xyz;
    var z = world_from_local[2].xyz;
    // (an axis of no length is the other two's cross)
    if (dot(x, x) < 1e-12) {
        x = cross(y, z);
    }
    if (dot(y, y) < 1e-12) {
        y = cross(z, x);
    }
    if (dot(z, z) < 1e-12) {
        z = cross(x, y);
    }
    out.world_normal = normalize(normalize(x) * vertex.normal.x + normalize(y) * vertex.normal.y + normalize(z) * vertex.normal.z);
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
    return out;
}
"#;

/// `TURNED_WGSL`'s normal, for the tests: `n` by the model's three axes, each made one long.
#[cfg(test)]
fn turned_normal(axes: Mat3, n: Vec3) -> Vec3 {
    let [mut x, mut y, mut z] = [axes.x_axis, axes.y_axis, axes.z_axis];
    if x.length_squared() < 1e-12 {
        x = y.cross(z);
    }
    if y.length_squared() < 1e-12 {
        y = z.cross(x);
    }
    if z.length_squared() < 1e-12 {
        z = x.cross(y);
    }
    (x.normalize() * n.x + y.normalize() * n.y + z.normalize() * n.z).normalize()
}

#[cfg(test)]
mod turned_normal_tests {
    use super::turned_normal;
    use bevy::math::{Mat3, Quat, Vec3};
    use firered_native_prototype::made_move::view_fade_at;

    /// SOLAR BEAM's beam: its size, one of its mesh's normals, flying at the eye and away from it.
    const SIZE: Vec3 = Vec3::new(1.323, 11.928, 0.882);
    const N: Vec3 = Vec3::new(0., -0.351, 0.936);

    #[test]
    fn a_lets_go_meshs_normal_is_turned_and_never_sized() {
        let normal = turned_normal(Mat3::from_diagonal(SIZE), N);
        let facing = normal.dot(Vec3::new(0., 0.936, 0.351)).abs();
        assert!(facing < 0.005, "{facing}");
        assert!((view_fade_at([1., 0.1], facing) - 1.).abs() < 0.005 && view_fade_at([0., 2.], facing) < 0.005);
        let away = normal.dot(Vec3::new(0., -0.936, 0.351)).abs();
        assert!((away - 0.66).abs() < 0.01, "{away}");
    }

    #[test]
    fn an_even_size_gives_the_same_normal_either_way() {
        let axes = Mat3::from_quat(Quat::from_euler(bevy::math::EulerRot::XYZ, 0.4, -1.1, 2.0)) * Mat3::from_diagonal(Vec3::splat(2.));
        let inverse_transpose = (axes.inverse().transpose() * N).normalize();
        assert!((turned_normal(axes, N) - inverse_transpose).length() < 1e-5);
    }

    #[test]
    fn a_size_with_a_nothing_in_it_still_gives_a_normal_one_long() {
        let normal = turned_normal(Mat3::from_diagonal(Vec3::new(0.02, 11.9, 0.)), N);
        assert!(normal.is_finite() && (normal.length() - 1.).abs() < 1e-5, "{normal:?}");
    }
}

/// What a two-colour particle's pipeline depends on: whether it is laid over everything.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct TwoKey {
    screen: bool,
    through: bool,
    inside: bool,
    near: bool,
    turned: bool,
    takes: bool,
    floors: bool,
    blend: Blend,
}

impl From<&TwoColour> for TwoKey {
    fn from(m: &TwoColour) -> Self {
        TwoKey { screen: m.particle.added.z > 1.5, through: m.through, inside: m.inside, near: m.near, turned: m.turned, takes: m.particle.added.x > 4.5 && m.particle.added.x < 5.5, floors: m.particle.added.x > 5.5, blend: m.blend }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(TwoKey)]
pub(super) struct TwoColour {
    #[uniform(0)]
    pub particle: Particle,
    #[texture(1)]
    #[sampler(2)]
    pub picture: Handle<Image>,
    /// The picture worn over the first, where there is one.
    #[texture(3)]
    #[sampler(4)]
    pub worn: Option<Handle<Image>>,
    /// A lit mesh's own highlight.
    #[texture(6)]
    #[sampler(7)]
    pub shine: Option<Handle<Image>>,
    #[texture(8)]
    #[sampler(9)]
    pub last: Option<Handle<Image>>,
    /// No depth test.
    pub through: bool,
    /// A mesh that shows its inside alone.
    pub inside: bool,
    /// A mesh that draws its near faces alone.
    pub near: bool,
    /// A Let's Go mesh: its normal is turned only (`TURNED_WGSL`).
    pub turned: bool,
    /// The part's blend: the pipeline's own where the file states one (`file_blend`).
    pub blend: Blend,
    /// The scene's depth (`scene_depth`), read by a soft particle alone.
    #[texture(5, sample_type = "depth", dimension = "2d_array")]
    pub depth: Handle<Image>,
    /// Added to the part's view depth where its draw order is taken (`made_play::order_bias`).
    pub order: f32,
}

/// Where a material's part stands in the draw order: its own `order`; the one that holds the picture at zero (`added.x` 6) just
/// after the part that took from it, which lies where it does.
fn drawn_at(order: f32, added: f32) -> f32 {
    order + if added > 5.5 { 0.01 } else { 0. }
}

impl Material for TwoColour {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        match self.particle.added.x as u8 {
            1 => AlphaMode::Add,
            2 => AlphaMode::Opaque,
            3 => AlphaMode::Premultiplied,
            4 => AlphaMode::Multiply,
            _ => AlphaMode::Blend,
        }
    }

    fn depth_bias(&self) -> f32 {
        drawn_at(self.order, self.particle.added.x)
    }

    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        // A mesh particle is seen from both sides, but for one whose file cuts its near faces.
        descriptor.primitive.cull_mode = cull_of(key.bind_group_data.inside, key.bind_group_data.near);
        if key.bind_group_data.turned {
            descriptor.vertex.shader = TURNED_SHADER;
        }
        if key.bind_group_data.through && let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_compare = bevy::render::render_resource::CompareFunction::Always;
        }
        if key.bind_group_data.takes && let Some(fragment) = descriptor.fragment.as_mut() {
            for target in fragment.targets.iter_mut().flatten() {
                target.blend = Some(takes_away());
            }
        }
        if let Some(state) = file_blend(key.bind_group_data.blend, key.bind_group_data.screen) && let Some(fragment) = descriptor.fragment.as_mut() {
            for target in fragment.targets.iter_mut().flatten() {
                target.blend = Some(state);
            }
        }
        if key.bind_group_data.floors && let Some(fragment) = descriptor.fragment.as_mut() {
            for target in fragment.targets.iter_mut().flatten() {
                target.blend = Some(floors());
            }
        }
        Ok(())
    }
}

/// The blends a material of the effect files states that no alpha mode gives: none for the others. What covers what is behind
/// (its alpha) is left as it is.
pub(super) fn file_blend(blend: Blend, screen: bool) -> Option<bevy::render::render_resource::BlendState> {
    use bevy::render::render_resource::{BlendComponent, BlendFactor, BlendOperation, BlendState};
    let (src_factor, dst_factor, operation) = match blend {
        Blend::Squared => (BlendFactor::Src, BlendFactor::OneMinusSrcAlpha, BlendOperation::Add),
        Blend::Reverse => (BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha, BlendOperation::ReverseSubtract),
        // On a picture of screen values a screen blend is the game's own pair: the source by what is left below white.
        Blend::Screen if screen => (BlendFactor::OneMinusDst, BlendFactor::One, BlendOperation::Add),
        Blend::Over | Blend::Add | Blend::Screen | Blend::Subtract | Blend::Multiply => return None,
    };
    Some(BlendState {
        color: BlendComponent { src_factor, dst_factor, operation },
        alpha: BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
    })
}

/// The blend of a part that takes light away: what is behind, less the colour times the alpha; what covers it is left as it is.
pub(super) fn takes_away() -> bevy::render::render_resource::BlendState {
    use bevy::render::render_resource::{BlendComponent, BlendFactor, BlendOperation, BlendState};
    BlendState {
        color: BlendComponent { src_factor: BlendFactor::SrcAlpha, dst_factor: BlendFactor::One, operation: BlendOperation::ReverseSubtract },
        alpha: BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
    }
}

/// The blend that holds the picture at zero: the larger of what is there and nothing. The picture is a float one (HDR), in which
/// `takes_away` leaves numbers below zero, and what is added over such a place afterwards would be dimmed by them.
pub(super) fn floors() -> bevy::render::render_resource::BlendState {
    use bevy::render::render_resource::{BlendComponent, BlendFactor, BlendOperation, BlendState};
    BlendState {
        color: BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Max },
        alpha: BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
    }
}

/// `takes_away` in numbers: what is left of `behind`, none below nothing.
#[cfg(test)]
pub(super) fn taken_away(behind: [f32; 3], colour: [f32; 3], alpha: f32) -> [f32; 3] {
    std::array::from_fn(|i| (behind[i] - colour[i] * alpha).max(0.))
}

const GLOW_SHADER: Handle<Shader> = uuid_handle!("b3d07c19-5a4e-4f86-a2c1-8e7f04d9a6b2");

pub(super) const GLOW_WGSL: &str = r#"
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

struct Glow { colour: vec4<f32>, rim: vec4<f32>, mode: vec4<f32>, shade: vec4<f32>, glint: vec4<f32>, last: vec4<f32>, light: vec4<f32>, gloss: vec4<f32> };
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> p: Glow;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var picture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var picture_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var shade_table: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var shade_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var glint_table: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var glint_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var gloss_picture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var gloss_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var colour = p.colour;
#ifdef VERTEX_UVS_A
    colour = colour * textureSample(picture, picture_sampler, in.uv);
#endif
    if (colour.a < p.mode.x) {
        discard;
    }
    // A part with its own tables (light.w): shade and highlight by how squarely it faces the light, the eye taking no part;
    // then the edge, held under one; then the last colour. The surface's direction is not turned over for a back face.
    if (p.light.w > 0.5) {
        let n = normalize(in.world_normal);
        let toward = dot(n, -p.light.xyz);
        let h = clamp(0.5 * toward + 0.5, 0.0, 1.0);
        var s = clamp(toward, 0.0, 1.0);
        if (p.mode.z > 0.5) {
            s = textureSampleLevel(shade_table, shade_sampler, vec2<f32>(h / p.shade.w, 0.5 / f32(textureDimensions(shade_table).y)), 0.0).r;
        }
        let shade = clamp(p.shade.rgb + s * (vec3<f32>(1.0) - p.shade.rgb), vec3<f32>(0.0), vec3<f32>(1.0));
        let g = textureSampleLevel(glint_table, glint_sampler, vec2<f32>(h * p.glint.w, 0.5 / f32(textureDimensions(glint_table).y)), 0.0).r;
        var lit = clamp(colour.rgb * shade + clamp(g * p.glint.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(0.0), vec3<f32>(1.0));
        let eye = normalize(view.world_position - in.world_position.xyz);
        // The gloss (gloss.x its power, gloss.w: it has one): the light mirrored at the surface, met by the eye.
        if (p.gloss.w > 0.5) {
            let mirrored = 2.0 * toward * n + p.light.xyz;
            var at = vec2<f32>(0.0);
#ifdef VERTEX_UVS_A
            at = in.uv;
#endif
            let t = textureSampleLevel(gloss_picture, gloss_sampler, at, 0.0);
            lit = clamp(lit + t.rgb * pow(clamp(dot(mirrored, eye), 0.0, 1.0), p.gloss.x) * clamp(toward, 0.0, 1.0) * t.a, vec3<f32>(0.0), vec3<f32>(1.0));
        }
        let seen = max(dot(n, eye), 0.0);
        lit += min(p.mode.w * pow(select(1.0 - seen, seen, p.mode.y > 0.5), p.rim.w), 1.0) * p.rim.rgb;
        return vec4<f32>(lit + p.last.rgb, colour.a);
    }
    let facing = abs(dot(normalize(in.world_normal), normalize(view.world_position - in.world_position.xyz)));
    let edge = pow(clamp(select(1.0 - facing, facing, p.mode.y > 0.5), 0.0, 1.0), p.rim.w);
    return vec4<f32>(colour.rgb + p.rim.rgb * edge, colour.a);
}
"#;

#[derive(Clone, Debug, Default, ShaderType)]
pub(super) struct Glowing {
    pub colour: Vec4,
    /// The colour added at the edge; w: how fast it falls off.
    pub rim: Vec4,
    /// x: the alpha under which nothing is drawn; y above a half: the rim lights where the surface faces the eye instead;
    /// z above a half: it has a shade table; w: the rim's strength, held under one (both for a lit part alone).
    pub mode: Vec4,
    /// The shade's colour, and the range its table is read by.
    pub shade: Vec4,
    /// The highlight's colour, and the range its table is read by.
    pub glint: Vec4,
    pub last: Vec4,
    /// The way the light travels; w above a half: the part is lit by its tables.
    pub light: Vec4,
    /// x: the gloss's power; w above a half: it has one.
    pub gloss: Vec4,
}

impl Glowing {
    /// The numbers of a part lit by its tables, under a light that travels `way`.
    pub(super) fn lit_by(mut self, by: &LitBy, gain: f32, way: Vec3) -> Glowing {
        self.mode.z = if by.shade_table.is_some() { 1. } else { 0. };
        self.mode.w = gain;
        self.shade = Vec3::from(by.shade).extend(by.shade_range);
        self.glint = Vec3::from(by.glint).extend(by.glint_range);
        self.last = Vec3::from(by.last).extend(0.);
        self.light = way.extend(1.);
        self.gloss = Vec4::new(by.gloss_power, 0., 0., if by.gloss.is_some() { 1. } else { 0. });
        self
    }
}

/// The ice combiner's colour: the two colours mixed by the first picture (the second at three quarters), the second picture
/// added by the second colour's alpha, and the second colour added as a rim by how squarely the face is to the eye (`facing`):
/// a smooth step from `ice[0]` to `ice[1]`, to the power `ice[2]`, times `ice[3]`.
pub(super) fn ice_colour(first: Vec3, second: Vec4, one: Vec3, two: Vec3, facing: f32, ice: [f32; 4]) -> Vec3 {
    let step = ((facing - ice[0]) / (ice[1] - ice[0])).clamp(0., 1.);
    let rim = (step * step * (3. - 2. * step)).powf(ice[2]) * ice[3];
    let under = second.truncate();
    (under * 0.75) * (Vec3::ONE - one) + first * one + two * second.w + under * rim
}

/// The lit way's colour, as the shader makes it: the two colours mixed by the light table's first number, on the picture,
/// and its second number added.
#[cfg(test)]
pub(super) fn lit_mesh_colour(first: Vec3, second: Vec3, picture: Vec3, table: Vec2) -> Vec3 {
    second.lerp(first, table.x) * picture + Vec3::splat(table.y)
}

/// The shaders' `sheet_place`: where a picture of cells is read.
#[cfg(test)]
pub(super) fn sheet_place(uv: Vec2, lie: Vec4, wrap: Vec2, cell: Vec4) -> Vec2 {
    let wrapped = |x: f32, mode: f32| if mode > 2.5 { x.clamp(0., 1.) } else if mode > 1.5 { x - x.floor() } else if mode > 0.5 { 1. - ((x * 0.5 - (x * 0.5).floor()) * 2. - 1.).abs() } else { x };
    let at = uv * Vec2::new(lie.x, lie.y) * Vec2::new(cell.z, cell.w) + Vec2::new(lie.z, lie.w) + Vec2::new(cell.x, cell.y);
    let one = uv * Vec2::new(lie.x, lie.y) + Vec2::new(lie.z, lie.w);
    let one = Vec2::new(wrapped(one.x, wrap.x), wrapped(one.y, wrap.y)) * Vec2::new(cell.z, cell.w) + Vec2::new(cell.x, cell.y);
    let x = if cell.z < 1. && (lie.x != 1. || lie.z != 0.) { wrapped(at.x, wrap.x) } else { one.x };
    let y = if cell.w < 1. && (lie.y != 1. || lie.w != 0.) { wrapped(at.y, wrap.y) } else { one.y };
    Vec2::new(x, y)
}

/// Where a sphere map is read, by the normal and the eye's ray in the view's space (the shader's `sphere_at`).
#[allow(dead_code)]
pub(super) fn sphere_at(n: Vec3, e: Vec3) -> Vec2 {
    let h = Vec3::new(n.x, n.y, n.z.clamp(0.2, 1.));
    let r = e - 2. * h.dot(e) * h;
    let m = 2. * (r + Vec3::Z).length();
    Vec2::new(0.5 + r.x / m, 0.5 - r.y / m)
}

/// Which picture a mesh's sphere map places, as the shader reads it (`Particle::places.z`): 0 none, 1 the first, 2 the one
/// worn over it.
pub(super) fn sphere_place(slots: &[u32]) -> f32 {
    // A bit for each picture it places: the first 1, the one worn over it 2, the third 4. One further picture is the worn one.
    let further = match slots.iter().filter(|&&s| s != 0).count() {
        0 => 0.,
        1 => 2.,
        _ => 6.,
    };
    further + if slots.contains(&0) { 1. } else { 0. }
}

/// A cover's last write (the shader's kill.z arm): its colour times its alpha, whole in the place of what is behind.
#[cfg(test)]
pub(super) fn cover_colour(rgb: Vec3, alpha: f32) -> Vec4 {
    (rgb * alpha).extend(1.)
}

/// A lit mesh's normal under its normal map (the shader's norml.z arm): the stored colour about a half, red the way out,
/// green along `across`, blue along `up`.
#[cfg(test)]
pub(super) fn bent(normal: Vec3, across: Vec3, up: Vec3, stored: Vec3) -> Vec3 {
    let s = stored * 2. - Vec3::ONE;
    (across * s.y + up * s.z + normal * s.x).normalize()
}

/// What the edge of such a mesh adds: the brightness picture, by how far its face is turned from the eye.
#[cfg(test)]
pub(super) fn edge(facing: f32, rim: [f32; 2], light: f32) -> f32 {
    let t = ((1. - facing.abs() - rim[0]) / (rim[1] - rim[0])).clamp(0., 1.);
    light * t * t * (3. - 2. * t)
}

/// A smoke's two tones (the shader's kill.w arm).
#[cfg(test)]
pub(super) fn toned(shade: f32, tone: f32, first: Vec3, second: Vec3) -> Vec3 {
    second.lerp(first, (shade * tone).clamp(0., 1.))
}

/// The gloss added at a point: the picture times the mirrored light met by the eye, to `power`, times how squarely it faces the light.
#[cfg(test)]
pub(super) fn gloss_at(normal: Vec3, light: Vec3, eye: Vec3, power: f32) -> f32 {
    let toward = normal.dot(-light);
    let mirrored = 2. * toward * normal + light;
    mirrored.dot(eye).clamp(0., 1.).powf(power) * toward.clamp(0., 1.)
}

/// The way the one light of a part with tables travels: the move's own on that model while one is on (its first), else the
/// battle's sun, which lights the Pokemon beside it (ours: Let's Go's battle light is not found in its files).
pub(super) fn lit_way(model: Option<[[f32; 3]; 2]>, sun: Vec3) -> Vec3 {
    model.map(|[first, _]| Vec3::from(first)).filter(|v| *v != Vec3::ZERO).unwrap_or(sun).normalize_or(Vec3::NEG_Y)
}

#[cfg(test)]
pub(super) fn half_light(facing: f32) -> f32 {
    (0.5 * facing + 0.5).clamp(0., 1.)
}

/// Where the highlight's table is read (held at its end, as its wrap says).
#[cfg(test)]
pub(super) fn glint_at(h: f32, range: f32) -> f32 {
    (h * range).min(1.)
}

#[cfg(test)]
pub(super) fn shade_at(h: f32, range: f32) -> f32 {
    (h / range).min(1.)
}

#[cfg(test)]
pub(super) fn lit_colour(base: [f32; 3], shade: [f32; 3], s: f32, glint: [f32; 3], g: f32) -> [f32; 3] {
    std::array::from_fn(|i| (base[i] * (shade[i] + s * (1. - shade[i])).clamp(0., 1.) + (g * glint[i]).clamp(0., 1.)).clamp(0., 1.))
}

#[cfg(test)]
pub(super) fn rim_share(gain: f32, power: f32, f: f32) -> f32 {
    (gain * f.powf(power)).min(1.)
}

/// What a `Glow`'s pipeline depends on: whether it is laid over everything.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct GlowKey {
    pub through: bool,
}

impl From<&Glow> for GlowKey {
    fn from(m: &Glow) -> Self {
        GlowKey { through: m.through }
    }
}

/// An effect model's unshaded material (made_move.rs, `Look`): its own colour and picture, and a light on its edge.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(GlowKey)]
pub(super) struct Glow {
    pub through: bool,
    #[uniform(0)]
    pub glowing: Glowing,
    #[texture(1)]
    #[sampler(2)]
    pub picture: Option<Handle<Image>>,
    /// The tables of a lit part.
    #[texture(3)]
    #[sampler(4)]
    pub shade_table: Option<Handle<Image>>,
    #[texture(5)]
    #[sampler(6)]
    pub glint_table: Option<Handle<Image>>,
    #[texture(7)]
    #[sampler(8)]
    pub gloss: Option<Handle<Image>>,
    pub alpha: AlphaMode,
}

impl Material for Glow {
    fn fragment_shader() -> ShaderRef {
        GLOW_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        self.alpha
    }

    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        // Both sides are drawn, as the models' flat parts want (made_light.rs).
        descriptor.primitive.cull_mode = None;
        if key.bind_group_data.through && let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_compare = bevy::render::render_resource::CompareFunction::Always;
        }
        Ok(())
    }
}

const BEND_SHADER: Handle<Shader> = uuid_handle!("6c1e9b52-04a7-4d3f-8e56-1b9a7f2c4d08");

/// The scene's own colour, taken from beside where the particle stands, by the map's red and green about their middle
/// (made_move.rs, `bend_shift`, is the same sum).
/// Let's Go's (`strength.w`, its reach, above 0): the file's own strength over its life, the mask's alpha scaling the shift where
/// the file says and laid as the particle's alpha, the particle's colour on what is read.
/// Brilliant Diamond's: fading to nothing at the particle's rim, so no edge of it shows, a quarter of the picture at full strength
/// (how far its strength reaches is not read).
pub(super) const BEND_WGSL: &str = r#"
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view
#import bevy_pbr::view_transformations::depth_ndc_to_view_z

struct Bend { strength: vec4<f32>, cell: vec4<f32>, colour: vec4<f32>, lie: vec4<f32>, over: vec4<f32>, wrap: vec4<f32>, mode: vec4<f32>, dark: vec4<f32> };
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> p: Bend;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var picture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var picture_sampler: sampler;
// With no mask the texture is plain white.
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var mask: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var mask_sampler: sampler;
// What scales the shift where it is masked: the mask itself, or the further pictures' own product.
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var shifting: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var shifting_sampler: sampler;
// The scene with everything of it drawn, copied this frame (bend_layer.rs).
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var scene: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var scene_sampler: sampler;

// A place in a picture by its wrap: 0 as it is (the sampler's), 1 mirrored, 2 repeated, 3 the edge drawn out.
fn wrapped(x: f32, mode: f32) -> f32 {
    if (mode > 2.5) {
        return clamp(x, 0.0, 1.0);
    }
    if (mode > 1.5) {
        return fract(x);
    }
    if (mode > 0.5) {
        return 1.0 - abs(fract(x * 0.5) * 2.0 - 1.0);
    }
    return x;
}

fn laid(uv: vec2<f32>, lie: vec4<f32>, wrap: vec2<f32>) -> vec2<f32> {
    let at = uv * lie.xy + lie.zw;
    return vec2<f32>(wrapped(at.x, wrap.x), wrapped(at.y, wrap.y));
}

// Where a picture of cells is read. A SHEET'S TIMES AND SLIDE ARE THE WHOLE PICTURE'S, as the game's program lays them: along an axis with
// several cells, laid other than once with nothing offset, the place runs on over the neighbouring cells and is wrapped over the whole.
fn sheet_place(uv: vec2<f32>, lie: vec4<f32>, wrap: vec2<f32>, cell: vec4<f32>) -> vec2<f32> {
    let one = laid(uv, lie, wrap) * cell.zw + cell.xy;
    let at = uv * lie.xy * cell.zw + lie.zw + cell.xy;
    let whole = vec2<f32>(wrapped(at.x, wrap.x), wrapped(at.y, wrap.y));
    let sheet = (cell.zw < vec2<f32>(1.0)) & ((lie.xy != vec2<f32>(1.0)) | (lie.zw != vec2<f32>(0.0)));
    return select(one, whole, sheet);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let screen = (in.position.xy - view.viewport.xy) / view.viewport.zw;
    if (p.strength.w > 0.0) {
        let t = textureSample(picture, picture_sampler, sheet_place(in.uv, p.lie, p.wrap.xy, p.cell));
        // (the mask is read at the mesh's second places where its program reads it there)
        var at = in.uv;
#ifdef VERTEX_UVS_B
        if (p.mode.w > 0.5) {
            at = in.uv_b;
        }
#endif
        let worn = textureSample(mask, mask_sampler, laid(at, p.over, p.wrap.zw));
        let scale = textureSample(shifting, shifting_sampler, laid(at, p.over, p.wrap.zw)).a;
        let m = worn.a;
        var push = (t.rg * 2.0 - 1.0) * p.strength.xy * (p.strength.w * p.strength.z * t.a);
        if (p.mode.x > 0.5) {
            push *= scale;
        }
        let metres = max(-depth_ndc_to_view_z(in.position.z), 0.01);
        var alpha = clamp(m * p.colour.a, 0.0, 1.0);
#ifdef VERTEX_COLORS
        alpha *= in.color.a;
#endif
        if (alpha <= 0.0) {
            discard;
        }
        var seen = textureSampleLevel(scene, scene_sampler, screen + push / (metres * 100.0), 0.0).rgb;
        // Two colours (mode.z): the scene and the picture's colour, from the second colour to the first (`made_move::bend_colour`).
        if (p.mode.z > 0.5) {
            seen = p.dark.rgb + (seen + worn.rgb) * (p.colour.rgb - p.dark.rgb);
        } else {
            seen *= p.colour.rgb;
        }
        // An added one is given multiplied by its own alpha, with none to cover what is behind.
        if (p.mode.y > 0.5) {
            return vec4<f32>(seen * alpha, 0.0);
        }
        return vec4<f32>(seen, alpha);
    }
    let t = textureSample(picture, picture_sampler, in.uv * p.cell.zw + p.cell.xy);
    var fade = clamp(1.0 - length(in.uv * 2.0 - 1.0), 0.0, 1.0);
    // (a mesh whose points hold their own alpha takes its edge from it, not a card's round falloff: dark.w)
#ifdef VERTEX_COLORS
    if (p.dark.w > 0.5) {
        fade = in.color.a;
    }
#endif
    let off = (t.rg - 0.5) * p.strength.xy * p.strength.z * fade * 0.25;
    return vec4<f32>(textureSampleLevel(scene, scene_sampler, screen + off, 0.0).rgb, 1.0);
}
"#;

#[derive(Clone, Debug, ShaderType)]
pub(super) struct Bending {
    /// x, y: how strongly across and down; z: the strength now (Brilliant Diamond's: the particle's alpha); w: how far it reaches
    /// in Let's Go's units (0: Brilliant Diamond's sum).
    pub strength: Vec4,
    /// The cell's corner and size in the picture.
    pub cell: Vec4,
    /// The particle's colour and alpha.
    pub colour: Vec4,
    /// How the map and the mask lie, and their wraps.
    pub lie: Vec4,
    pub over: Vec4,
    pub wrap: Vec4,
    /// x above a half: the mask scales the shift too; y: added, not laid over; z: two colours; w: the mask at the second places.
    pub mode: Vec4,
    /// The second colour; w above a half: a mesh whose points hold their own alpha.
    pub dark: Vec4,
}

/// What a bending material's pipeline depends on: whether it is laid over everything.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct BendKey {
    through: bool,
}

impl From<&Bend> for BendKey {
    fn from(m: &Bend) -> Self {
        BendKey { through: m.through }
    }
}

/// A particle that bends what is behind it (made_move.rs, `bend`): drawn after everything else, from a copy of it (bend_layer.rs).
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(BendKey)]
pub(super) struct Bend {
    #[uniform(0)]
    pub bending: Bending,
    #[texture(1)]
    #[sampler(2)]
    pub map: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    pub mask: Option<Handle<Image>>,
    /// What scales the shift where it is masked (with no picture of its own for it, the mask).
    #[texture(5)]
    #[sampler(6)]
    pub scale: Option<Handle<Image>>,
    /// The copy of the scene's colour (`bend_layer::SCENE_COLOUR`).
    #[texture(7)]
    #[sampler(8)]
    pub scene: Handle<Image>,
    /// No depth test.
    pub through: bool,
}

impl Material for Bend {
    fn fragment_shader() -> ShaderRef {
        BEND_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        match (self.bending.strength.w > 0., self.bending.mode.y > 0.5) {
            (false, _) => AlphaMode::Opaque,
            (true, true) => AlphaMode::Add,
            (true, false) => AlphaMode::Blend,
        }
    }

    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        // It hides nothing behind it, and is seen from both sides.
        descriptor.primitive.cull_mode = None;
        if let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_write_enabled = false;
            if key.bind_group_data.through {
                depth.depth_compare = bevy::render::render_resource::CompareFunction::Always;
            }
        }
        Ok(())
    }
}

pub(super) fn bend_plugin() -> MaterialPlugin<Bend> {
    MaterialPlugin::<Bend>::default()
}

pub(super) fn setup(mut shaders: ResMut<Assets<Shader>>) {
    let _ = shaders.insert(BEND_SHADER.id(), Shader::from_wgsl(BEND_WGSL, "made_bend.wgsl"));
    let _ = shaders.insert(SHADER.id(), Shader::from_wgsl(WGSL, "made_two_colour.wgsl"));
    let _ = shaders.insert(TURNED_SHADER.id(), Shader::from_wgsl(TURNED_WGSL, "made_turned.wgsl"));
    let _ = shaders.insert(GLOW_SHADER.id(), Shader::from_wgsl(GLOW_WGSL, "made_glow.wgsl"));
}

pub(super) fn program_plugin() -> MaterialPlugin<ProgramPart> {
    MaterialPlugin::<ProgramPart>::default()
}

/// The material of a part drawn by `program`, its pictures loaded by `load` (the file and how it lies past its edge).
pub(super) fn program_part(program: &Program, shaders: &mut Assets<Shader>, mut load: impl FnMut(&str, [u8; 2], bool) -> Handle<Image>) -> ProgramPart {
    let mut pictures = program.pictures.iter().enumerate().map(|(at, file)| load(file, program.wraps.get(at).copied().unwrap_or([0, 0]), program.screen.contains(&at)));
    ProgramPart {
        third: program.inputs.values().any(|kind| kind == "uv2").then(|| third_shader(shaders)),
        shader: program_shader(shaders, &program.shader, &program.inputs),
        blend: program.blend.clone(),
        through: program.through,
        depth: program.depth,
        held: Held::of(&program.numbers, &program.colours),
        picture0: pictures.next(),
        picture1: pictures.next(),
        picture2: pictures.next(),
        picture3: pictures.next(),
        picture4: pictures.next(),
        picture5: pictures.next(),
    }
}

pub(super) fn glow_plugin() -> MaterialPlugin<Glow> {
    MaterialPlugin::<Glow>::default()
}

pub(super) fn plugin() -> MaterialPlugin<TwoColour> {
    MaterialPlugin::<TwoColour>::default()
}

#[cfg(test)]
mod arm_sums_tests {
    use super::*;

    /// DRAGON ASCENT's sky: a cover leaves nothing of what is behind.
    #[test]
    fn a_cover_writes_its_colour_times_its_alpha_and_leaves_nothing_behind() {
        assert_eq!(cover_colour(Vec3::new(0.4, 0.2, 1.), 0.5), Vec4::new(0.2, 0.1, 0.5, 1.));
        assert!(WGSL.contains("if (p.kill.z > 0.5) {"));
        assert!(WGSL.contains("return vec4<f32>(colour * alpha, 1.0);"));
    }

    /// DRACO METEOR's rocks. Red is the way out (a reading, as the shader's own).
    #[test]
    fn a_normal_map_bends_the_lit_meshs_normal() {
        let (normal, across, up) = (Vec3::Z, Vec3::X, Vec3::Y);
        for (stored, want) in [(Vec3::new(1., 0.5, 0.5), normal), (Vec3::new(0.5, 1., 0.5), across), (Vec3::new(0.5, 0.5, 1.), up)] {
            assert!((bent(normal, across, up, stored) - want).length() < 1e-6, "{stored:?}");
        }
        assert!(WGSL.contains("facet = normalize(t_way * size * s.g + b_way * size * s.b + facet * s.r);"));
    }

    #[test]
    fn the_edge_of_a_lit_mesh_takes_its_brightness_picture() {
        for (facing, want) in [(1., 0.), (0.5, 0.35), (0., 0.7), (-1., 0.)] {
            assert!((edge(facing, [0., 1.], 0.7) - want).abs() < 1e-6, "{facing}: {}", edge(facing, [0., 1.], 0.7));
        }
        assert!(WGSL.contains("smoothstep(p.norml.x, p.norml.y, 1.0 - squarely)"));
    }

    /// DRAGON HAMMER's smoke: its two colours by the shade's red.
    #[test]
    fn a_toned_smoke_is_two_colours_by_its_shade() {
        let (first, second) = (Vec3::new(1., 0.8, 0.6), Vec3::new(0.4, 0.2, 0.));
        for (shade, tone, share) in [(0.05, 10., 0.5), (0.2, 10., 1.), (0., 10., 0.), (0.4, 1., 0.4)] {
            assert!((toned(shade, tone, first, second) - second.lerp(first, share)).length() < 1e-6, "{shade} of {tone}");
        }
        assert!(WGSL.contains("colour = mix(p.second.rgb, p.first.rgb, clamp(t.r * p.kill.w, 0.0, 1.0));"));
    }
}

#[cfg(test)]
mod cut_tests {
    use bevy::prelude::Vec3;

    /// ComboAMinusOneMinusA0MulTwo, as Let's Go's own program has it: twice what the particle's and the picture's alpha pass one.
    /// A sliding mesh whose file adds the second picture's alpha, or takes it away, is not multiplied by it.
    /// BUG-5e1a7c4e: under a test, a part of blend one and zero (`kill.z` below nothing) keeps its colour whole; one of source
    /// alpha and zero takes it times its alpha.
    #[test]
    fn a_tested_part_of_one_and_zero_keeps_its_colour_whole() {
        assert!(super::WGSL.contains("return vec4<f32>(colour * select(alpha, 1.0, p.kill.z < -0.5), 1.0);"));
    }

    #[test]
    fn a_second_pictures_alpha_is_added_where_the_file_says_so() {
        assert!(super::WGSL.contains("if (p.join.x > 1.5) {\n        t.a = clamp(one.a - two.a, 0.0, 1.0);\n    } else if (p.join.x > 0.5) {\n"));
        assert!(super::WGSL.contains("t.a = min(one.a + two.a, select(1.0, 2.0, p.added.w > 0.5 && p.added.w < 1.5));"));
        let said = |join: &str| serde_json::from_str::<firered_native_prototype::made_move::Picture>(&format!(r#"{{"file":"p","across":1,"down":1,"frames":1{join}}}"#)).unwrap().joined();
        assert_eq!([said(""), said(r#","join":"add""#), said(r#","join":"subtract""#)], [0., 1., 2.]);
        // Its colour the same way, said by itself.
        assert!(super::WGSL.contains("if (p.join.y > 1.5) {\n        t = vec4<f32>(max(one.rgb - two.rgb, vec3<f32>(0.0)), t.a);\n    } else if (p.join.y > 0.5) {\n        t = vec4<f32>(min(one.rgb + two.rgb, vec3<f32>(1.0)), t.a);"));
        let coloured = |join: &str| serde_json::from_str::<firered_native_prototype::made_move::Picture>(&format!(r#"{{"file":"p","across":1,"down":1,"frames":1{join}}}"#)).unwrap().joined_colour();
        assert_eq!([coloured(""), coloured(r#","colour_join":"add""#), coloured(r#","colour_join":"subtract""#)], [0., 1., 2.]);
    }

    #[test]
    fn a_multiplying_particle_is_given_with_its_colour_carrying_its_alpha() {
        assert!(super::WGSL.contains("if (p.added.x > 3.5) {\n        return vec4<f32>(colour * alpha, alpha);"));
    }

    /// The shader's sum for a cut alpha on a mesh whose points hold their own: the point's alpha stands inside it, beside the
    /// picture's.
    fn cut_alpha(picture: f32, point: f32, particle: f32) -> f32 {
        ((particle + picture * point - 1.0) * 2.0).clamp(0.0, 1.0)
    }

    #[test]
    fn the_cut_is_the_programs_sum() {
        for (picture, point, particle, shows) in [(0.5, 1.0, 1.0, 1.0), (0.3, 1.0, 1.0, 0.6), (1.0, 1.0, 0.3, 0.6), (1.0, 0.0, 1.0, 0.0)] {
            assert!((cut_alpha(picture, point, particle) - shows).abs() < 1e-5, "{picture} {point} {particle}");
        }
        assert!(super::WGSL.contains("} else if (p.added.w > 0.5 && p.added.w < 1.5) {\n        alpha = clamp((p.first.a + t.a * in.color.a - 1.0) * 2.0, 0.0, 1.0);"));
    }

    /// BUG-5e1a7bf6 (a guard for 92e145270): two grey pictures of one sheet each at its own cell do not meet: the alphas add and the
    /// colours multiply, so where one alone shows the second colour stands, whole, and where both do the first.
    #[test]
    fn two_pictures_that_do_not_meet_show_the_second_colour() {
        let shown = |one: (f32, f32), two: (f32, f32), first: Vec3, second: Vec3| {
            let (colour, alpha) = (one.0 * two.0, (one.1 + two.1).min(1.));
            (second.lerp(first, colour), alpha)
        };
        let (first, second) = (Vec3::new(1., 0.9, 0.2), Vec3::new(0.1, 0.1, 0.1));
        assert_eq!(shown((1., 1.), (0., 0.), first, second), (second, 1.));
        assert_eq!(shown((1., 1.), (1., 1.), first, second), (first, 1.));
        assert!(super::WGSL.contains("var t = one * two;"));
        // (they add held to one; under the cut alone they pass it)
        assert!(super::WGSL.contains("t.a = min(one.a + two.a, select(1.0, 2.0, p.added.w > 0.5 && p.added.w < 1.5));"));
        assert!(super::WGSL.contains("var colour = mix(p.second.rgb, p.first.rgb, t.rgb);"));
    }

    /// The program's sum for two pictures added under the cut: the two alphas are not held to one before the particle's joins.
    #[test]
    fn two_added_pictures_pass_one_together_and_a_particle_of_no_alpha_keeps_the_dot_s_own_shape() {
        let shows = |one: f32, two: f32| cut_alpha((one + two).min(2.0), 1.0, 0.0);
        assert_eq!(shows(0.0, 50.0 / 255.0), 0.0, "a corner of the card: the second picture alone");
        assert!(shows(1.0, 126.0 / 255.0) > 0.9, "the dot's middle");
        assert!(super::WGSL.contains("t.a = min(one.a + two.a, select(1.0, 2.0, p.added.w > 0.5 && p.added.w < 1.5));"));
    }

    #[test]
    fn a_cut_particle_loses_its_faint_texels_first() {
        assert!(super::WGSL.contains("if (p.added.w > 0.5) {\n        alpha = clamp((p.first.a + t.a - 1.0) * 2.0, 0.0, 1.0);"));
        assert!(super::WGSL.contains("alpha = clamp((t.a - p.first.a) * select(1.0, 4.0, p.added.w > 2.5), 0.0, 1.0) * p.second.a;"));
    }
}

#[cfg(test)]
#[path = "worn_points_tests.rs"]
mod worn_points_tests;

#[cfg(test)]
mod tests {
    /// BUG-c6de142b: the sum's four properties, FLAME WHEEL's own numbers.
    #[test]
    fn a_dissolve_keeps_the_card_whole_where_the_noise_is_high() {
        let (_, alpha) = super::dissolved([1.; 3], [0.; 3], 0.6, 10., 1., [1.; 4], [1.; 3], 0.5, [0.9, 1.84, 1.], 1.);
        assert!((alpha - 1.).abs() < 1e-3, "{alpha}");
    }

    /// BUG-5e1a7c4e (D-2348): both edges are floored in the game's program, so a texel is gone, edge or body, nothing between.
    #[test]
    fn a_dissolves_edges_are_steps() {
        let of = |n: f32| super::dissolved([0.; 3], [0.3; 3], 0.5, 1., 1., [1.; 4], [1.; 3], n, [0.5, 1., 1.], 1.);
        assert_eq!(of(0.4).1, 0., "gone");
        assert_eq!(of(0.6), ([0.3; 3], 1.), "edge");
        assert_eq!(of(0.8), ([0.; 3], 1.), "body");
    }

    #[test]
    fn a_dissolve_adds_its_second_colour_along_the_edge() {
        let c1 = [0.292, 0.196, 0.145];
        let (colour, _) = super::dissolved([0.; 3], c1, 0.6, 10., 1., [1.; 4], [1.; 3], 0.35, [0.9, 1.84, 1.], 1.);
        let want = [2.92, 1.96, 1.45];
        assert!(colour.iter().zip(want).all(|(a, b)| (a - b).abs() < 2e-3), "{colour:?}");
    }

    #[test]
    fn a_dissolve_brightens_the_first_colour_by_its_second_key() {
        let (colour, _) = super::dissolved([0.5; 3], [0.; 3], 1., 0., 1., [0.; 4], [0.; 3], 0., [1., 1.84, 1.], 1.);
        assert!((colour[0] - 0.92).abs() < 1e-3, "{colour:?}");
    }

    /// BUG-c6de142b (step 11): on a mesh the particle's alpha is multiplied by the point's own, outside both edge clamps.
    #[test]
    fn a_dissolving_mesh_thins_by_its_points_alpha_outside_the_edges() {
        let of = |a0: f32, n: f32, point: f32| super::dissolved([0.2; 3], [1.; 3], a0, 1., 1., [1.; 4], [1.; 3], n, [0.9, 1.84, 1.], point);
        assert!((of(0.6, 0.5, 0.5).1 - 0.5).abs() < 1e-6, "{}", of(0.6, 0.5, 0.5).1);
        let (whole, thinned) = (of(0.6, 0.5, 1.), of(0.6, 0.5, 0.25));
        assert_eq!(whole.0, thinned.0, "the edges do not move with the point's alpha");
        assert!((whole.1 - 1.).abs() < 1e-6 && (thinned.1 - 0.25).abs() < 1e-6, "{} {}", whole.1, thinned.1);
    }

    #[test]
    fn the_dissolve_shader_takes_a_points_alpha_once() {
        let w = super::WGSL.replace("\r\n", "\n");
        let arm = w.split("if (p.added.y > 4.5) {").nth(1).expect("arm 5").split("} else if (p.added.y > 3.5)").next().unwrap();
        assert_eq!(arm.matches("in.color.a").count(), 1, "{arm}");
        assert!(arm.split("in.color.a").next().unwrap().contains("#ifdef VERTEX_COLORS"), "{arm}");
        assert!(!arm.contains("in.color.rgb"));
        assert!(w.contains("if (p.added.y < 4.5) {\n        colour = select(colour * in.color.rgb"), "the dissolve program reads no particle colour");
    }

    #[test]
    fn the_dissolve_shader_holds_the_sum() {
        let w = super::WGSL;
        assert!(w.contains("let e1 = clamp(floor((2.0 * n + p.dis.x) * p.first.a), 0.0, 1.0);"));
        assert!(w.contains("let e2 = clamp(floor((2.0 * n + 1.0) * p.first.a), 0.0, 1.0);"));
        assert!(w.contains("colour = p.first.rgb * (p.dis.y + (1.0 - p.dis.y) * one.rgb * two.rgb) + p.second.rgb * p.second.a * e2 * (1.0 - e1);"));
        assert!(w.contains("dissolved_alpha = one.a * e2 * p.dis.w * p.dis.z;"));
    }

    /// `_TexRgbPowRef` 2: a picture's 0.5 meets the two colours as 0.25.
    #[test]
    fn a_pictures_colour_is_raised_to_its_power_before_the_two_colours_meet() {
        assert_eq!(super::powered(0.5, 2.), 0.25);
        assert_eq!(super::powered(0.5, 0.), 0.5, "none said: the picture as it is");
        assert!(super::WGSL.contains("pow(t.rgb"), "the shader raises it too");
    }

    /// Cerulean Cave's mist, HYPER BEAM and CONFUSION wore a dashed one-pixel line round their cards.
    #[test]
    fn a_card_s_pictures_are_read_inside_the_card() {
        let fragment = &super::WGSL[super::WGSL.find("fn fragment(").expect("the card's fragment")..];
        assert!(fragment.contains("let own_place = held(in.uv, p.turn.w);"), "the card's place is not held");
        for line in fragment.lines().filter(|l| l.contains("textureSample(")) {
            assert!(!line.contains("in.uv"), "a picture is read past the card: {line}");
        }
    }

    /// BUG-5e1a7bb3, Cerulean Cave's mist: a flow map bends where its picture is read and the repeat's jump from 1 to 0 ran through the
    /// card, so the slopes taken there asked for the whole sheet's smallest level: dashed lines. The slopes are the unwrapped place's.
    #[test]
    fn a_wrapped_picture_takes_its_slopes_before_the_wrap() {
        let fragment = &super::WGSL[super::WGSL.find("fn fragment(").expect("the card's fragment")..];
        for line in fragment.lines().filter(|l| l.contains("textureSample(")) {
            assert!(!line.contains("laid("), "slopes are taken across the wrap: {line}");
        }
        let read = &super::WGSL[super::WGSL.find("fn read_laid(").expect("the one read of a laid picture")..];
        assert!(read.contains("let at = uv * lie.xy + lie.zw;") && read.contains("textureSampleGrad(") && read.contains("dpdx(at)") && read.contains("dpdy(at)"));
    }

    /// DARK PULSE's comb band (1 by 8 cells, laid 4 by 2): the game's program lays a sheet's times and slide on the whole picture;
    /// ours tiled one cell inside itself, so the strips stood still and short.
    #[test]
    fn a_sheets_times_and_slide_are_the_whole_pictures() {
        let (lie, row) = (Vec4::new(4., 2., -1.5, -0.5), Vec4::new(0., 0., 1., 0.125));
        let down = |v: f32, lie: Vec4| super::sheet_place(Vec2::new(0., v), lie, Vec2::ZERO, row).y;
        assert_eq!([down(0., lie), down(1., lie)], [-0.5, -0.25]);
        assert!((down(0., lie + Vec4::new(0., 0., 0., 0.1)) + 0.4).abs() < 1e-6, "the slide is of the whole picture too");
        // A sheet laid once with nothing offset, and a picture of one cell along an axis, read as before.
        let once = super::sheet_place(Vec2::new(0.25, 0.5), Vec4::new(1., 1., 0., 0.), Vec2::splat(2.), Vec4::new(0.375, 0., 0.125, 1.));
        assert_eq!(once, Vec2::new(0.25 * 0.125 + 0.375, 0.5));
        let across = super::sheet_place(Vec2::new(0.5, 0.), lie, Vec2::splat(2.), row).x;
        assert_eq!(across, 0.5, "one cell across: wrapped, as before");
        for wgsl in [super::WGSL, super::BEND_WGSL] {
            assert!(wgsl.contains("fn sheet_place(") && wgsl.contains("let at = uv * lie.xy * cell.zw + lie.zw + cell.xy;") && wgsl.matches("sheet_place(").count() > 1);
        }
    }

    /// The floor of a part that takes away is drawn just after its part, in whatever order that part stands.
    #[test]
    fn a_sphere_maps_picture_is_read_where_the_surface_mirrors_the_eyes_ray() {
        let at = sphere_at(Vec3::new(0.6, 0., 0.8), Vec3::new(0., 0., -1.));
        assert!((at.x - 0.8).abs() < 1e-5 && (at.y - 0.5).abs() < 1e-5, "{at:?}");
        // A face turned away is taken as one seen nearly edge on: the normal's depth is held at 0.2.
        assert_eq!(sphere_at(Vec3::new(0.6, 0., -0.5), Vec3::new(0., 0., -1.)), sphere_at(Vec3::new(0.6, 0., 0.2), Vec3::new(0., 0., -1.)));
        assert!(WGSL.contains("fn sphere_at(") && WGSL.contains("p.places.z > 0.5"));
    }

    /// PAY DAY's shower was white flecks (BUG-5e1a7b75): a lit mesh's own highlight was added all over it, wherever its picture is
    /// bright. As on the models, it shows only where the light mirrored at the face meets the eye.
    #[test]
    fn a_lit_mesh_s_highlight_shows_only_where_the_light_mirrored_meets_the_eye() {
        assert!(WGSL.contains("reflect(-sun, n)") && WGSL.contains("pow(clamp(dot(mirrored, eye), 0.0, 1.0), 3.0)"));
        assert!(WGSL.contains("textureSampleLevel(shine, shine_sampler, own_place, 0.0).r * gloss"));
    }

    /// The ice combiner's colour, from Let's Go's own program: a face seen edge on takes the whole rim of the second colour,
    /// one seen squarely none; the first picture mixes the second colour (three quarters of it) into the first.
    #[test]
    fn a_lit_mesh_is_its_two_colours_by_its_tables_numbers() {
        use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
        // A made-up table of red alone, through the game's own loading pass.
        let numbers = |red: u8| {
            let mut images = Assets::<Image>::default();
            let table = images.add(Image::new(Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, vec![red, 0, 0, 255], TextureFormat::Rgba8Unorm, Default::default()));
            let held = std::collections::HashMap::from([("table:t".to_string(), table.clone())]);
            super::super::move_look::widen_held(&held, &mut images, &mut Default::default());
            let bytes = images.get(&table).unwrap().data.clone().unwrap();
            Vec2::new(f32::from(bytes[0]), f32::from(bytes[1])) / 255.
        };
        let (first, second, picture) = (Vec3::splat(1.5), Vec3::new(1.4, 0.7, 0.), Vec3::new(0.7, 0.5, 0.01));
        let near = |a: Vec3, b: Vec3| assert!((a - b).length() < 1e-3, "{a} for {b}");
        near(lit_mesh_colour(first, second, picture, numbers(255)), Vec3::new(1.05, 0.75, 0.015));
        near(lit_mesh_colour(first, second, picture, numbers(0)), Vec3::new(0.98, 0.35, 0.));
        assert!(WGSL.contains("mix(p.second.rgb, p.first.rgb, mixed) * t.rgb + vec3<f32>(table.y)"));
        // BUG-5e1a7c35: a coloured ramp (added.y 3.25) mixes channel by channel, and what is added is in its alpha.
        assert!(WGSL.contains("mixed = vec3<f32>(table.x);") && WGSL.contains("mixed = read.rgb;") && WGSL.contains("table = vec2<f32>(read.r, read.a);"));
    }

    #[test]
    fn the_ice_combiner_adds_a_rim_of_the_second_colour_at_the_faces_edge() {
        let (white, blue) = (Vec3::ONE, Vec3::new(0., 0., 1.));
        let ice = [1., 0., 2., 1.];
        assert_eq!(ice_colour(white, blue.extend(1.), Vec3::ZERO, Vec3::ZERO, 1., ice), blue * 0.75);
        assert_eq!(ice_colour(white, blue.extend(1.), Vec3::ZERO, Vec3::ZERO, 0., ice), blue * 1.75);
        assert_eq!(ice_colour(white, blue.extend(0.5), Vec3::ONE, Vec3::ONE, 1., ice), Vec3::splat(1.5));
        assert!(WGSL.contains("p.added.y > 3.5"));
    }

    /// Which picture the sphere map places, as the shader reads it: none, the first, or the one worn over it.
    #[test]
    fn a_sphere_maps_slot_says_which_picture_it_places() {
        assert_eq!([sphere_place(&[]), sphere_place(&[0]), sphere_place(&[1]), sphere_place(&[2])], [0., 1., 2., 2.]);
        // Each picture switched on has a bit of its own: the first 1, the one worn over it 2, the third 4.
        assert_eq!([sphere_place(&[0, 1]), sphere_place(&[1, 2]), sphere_place(&[0, 1, 2])], [3., 6., 7.]);
        assert!(WGSL.contains("turned(three_place, p.turn.z)"));
        for read in ["u32(p.places.z + 0.5)", "(mapped & 1u) != 0u", "(mapped & 2u) != 0u", "(mapped & 4u) != 0u"] {
            assert!(WGSL.contains(read), "{read}");
        }
    }

    #[test]
    fn the_floor_of_an_ordered_part_stands_just_after_it() {
        assert_eq!((super::drawn_at(2., 5.), super::drawn_at(2., 6.), super::drawn_at(0., 6.)), (2., 2.01, 0.01));
    }

    use super::*;

    #[test]
    fn a_sheet_with_no_depth_test_is_laid_over_everything() {
        let glow = |through| Glow { through, glowing: Glowing { colour: Vec4::ONE, ..default() }, picture: None, shade_table: None, glint_table: None, gloss: None, alpha: AlphaMode::Blend };
        assert!(GlowKey::from(&glow(true)).through && !GlowKey::from(&glow(false)).through);
    }

    #[test]
    fn a_lit_part_is_read_by_how_squarely_it_faces_the_light() {
        assert_eq!([half_light(1.), half_light(0.), half_light(-1.), half_light(0.63)], [1., 0.5, 0., 0.815]);
        assert_eq!((glint_at(0.816, 1.226), glint_at(0.5, 0.725)), (1., 0.3625));
        assert!((glint_at(0.5, 1.226) - 0.613).abs() < 1e-6);
        assert!((shade_at(1., 1.081) - 0.925).abs() < 1e-3);
        assert_eq!((shade_at(0.5, 0.442), shade_at(0.5, 1.)), (1., 0.5));
    }

    #[test]
    fn a_lit_colour_is_the_base_shaded_and_the_highlight_added() {
        let (base, shade, glint) = ([0.791, 0.191, 0.022], [0.336; 3], [1.0, 0.448, 0.127]);
        for (got, want) in lit_colour(base, shade, 0., glint, 1.).into_iter().zip([1.0, 0.5122, 0.1344]) {
            assert!((got - want).abs() < 1e-3, "{got} {want}");
        }
        for (got, want) in lit_colour(base, shade, 1., glint, 0.).into_iter().zip(base) {
            assert!((got - want).abs() < 1e-6);
        }
        assert_eq!(lit_colour([0.9; 3], [1.; 3], 1., [0.5; 3], 1.), [1.; 3]);
    }

    #[test]
    fn the_gloss_shines_where_the_mirrored_light_meets_the_eye() {
        // Light straight down, a level surface, the eye straight above: the whole gloss; the eye level with it: none.
        assert_eq!((gloss_at(Vec3::Y, Vec3::NEG_Y, Vec3::Y, 3.), gloss_at(Vec3::Y, Vec3::NEG_Y, Vec3::X, 3.)), (1., 0.));
        assert_eq!(gloss_at(Vec3::Y, Vec3::Y, Vec3::Y, 3.), 0., "lit from behind");
        assert!(GLOW_WGSL.contains("let mirrored = 2.0 * toward * n + p.light.xyz;") && GLOW_WGSL.contains("textureSampleLevel(gloss_picture"));
    }

    #[test]
    fn a_lit_parts_edge_is_held_under_one() {
        assert_eq!((rim_share(53.195, 25.977, 1.), rim_share(1.5, 2., 1.), rim_share(1.5, 2., 0.5)), (1., 1., 0.375));
    }

    #[test]
    fn a_lit_look_reads_the_models_light() {
        let sun = Vec3::new(1., -1., 0.).normalize();
        assert_eq!(lit_way(Some([[0., -1., 0.], [0.; 3]]), sun), Vec3::NEG_Y);
        // Within a step of the last digit: the sun comes back normalized once more than it went in.
        assert!(lit_way(None, sun).abs_diff_eq(sun, 1e-6));
        assert!(lit_way(Some([[0.; 3]; 2]), sun).abs_diff_eq(sun, 1e-6));
        let by = LitBy { shade_range: 1.081, glint_range: 1.226, shade_table: Some("t".into()), ..LitBy::default() };
        let glowing = Glowing::default().lit_by(&by, 53.195, lit_way(Some([[0., -1., 0.], [0.; 3]]), sun));
        assert_eq!((glowing.light, glowing.mode.z, glowing.mode.w, glowing.shade.w, glowing.glint.w), (Vec4::new(0., -1., 0., 1.), 1., 53.195, 1.081, 1.226));
    }

    #[test]
    fn the_shader_reads_both_tables_and_adds_the_highlight_before_the_edge() {
        let shade = GLOW_WGSL.find("textureSampleLevel(shade_table").expect("the shade's read");
        let glint = GLOW_WGSL.find("textureSampleLevel(glint_table").expect("the highlight's read");
        let added = GLOW_WGSL.find("clamp(g * p.glint.rgb").expect("the highlight added");
        let edge = GLOW_WGSL.find("lit += min(p.mode.w * pow(").expect("the edge");
        assert!(shade < glint && glint < added && added < edge && edge < GLOW_WGSL.find("lit + p.last.rgb").unwrap());
    }

    #[test]
    fn a_world_mist_card_holds_no_colour_over_white() {
        let mist = [0.746, 1.022, 2.0];
        assert_eq!(world_cut(mist, 1., 1., 0.), [0.746, 1.0, 1.0], "a soft card of the world, laid over");
        assert_eq!(world_cut(mist, 1., 1., 3.), [0.746, 1.0, 1.0], "laid over with its colour carrying its alpha");
        assert_eq!(world_cut(mist, 1., 0., 0.), mist, "a move's soft card");
        assert_eq!(world_cut(mist, 0., 1., 0.), mist, "a card that does not thin");
        assert_eq!(world_cut(mist, 1., 1., 1.), mist, "an added card: it is light");
        assert!(WGSL.contains("if (p.soft.x > 0.0 && p.soft.y > 0.5 && (p.added.x < 0.5 || p.added.x > 2.5))") && WGSL.contains("colour = min(colour, vec3<f32>(1.0));"));
    }

    #[test]
    fn a_world_mist_card_covers_what_its_file_gives_and_no_more() {
        // the cover is the pictures' and the keys' of the file; no gain of ours for the colour cut at white
        let soft = &WGSL[WGSL.find("if (p.soft.x > 0.0)").expect("the soft card's fade")..];
        assert!(!soft.contains("stood") && !soft.contains("fade * more"), "no gain on the cover of a card that thins");
        assert!(WGSL.contains("colour = min(colour, vec3<f32>(1.0));"), "the colour is still cut at white");
    }

    #[test]
    fn a_card_fades_as_the_scene_comes_up_behind_it() {
        assert_eq!((soft_fade(0., 2.), soft_fade(1., 2.), soft_fade(2., 2.), soft_fade(5., 2.)), (0., 0.5, 1., 1.));
        assert_eq!((soft_fade(-1., 2.), soft_fade(0., 0.)), (0., 1.), "behind the scene it is gone; with no distance it is whole");
        // the share that is left is the alpha's (the bodies a move's part does not thin on: `share_left`)
        assert!(WGSL.contains("if (p.soft.x > 0.0)") && WGSL.contains("var share = clamp(behind / p.soft.x, 0.0, 1.0);") && WGSL.contains("alpha = alpha * share;"));
        // the layers it reads are scene_depth's, joined by its rule
        use crate::scene_depth::{AFTER, BEFORE, NOW};
        assert!(WGSL.contains(&format!("var solid = textureLoad(depth, at, {NOW}, 0);")));
        assert!(WGSL.contains(&format!("let after = textureLoad(depth, at, {AFTER}, 0);")));
        assert!(WGSL.contains(&format!("if (after > textureLoad(depth, at, {BEFORE}, 0)) {{")) && WGSL.contains("solid = max(solid, after);"));
    }

    /// What one channel of a part shows over what is behind it, both given as screen values: `on_layer` on the Diamond parts'
    /// picture (screen_layer.rs), else in the scene's light as the material lays it.
    fn shown(behind: f32, part: f32, alpha: f32, blend: Blend, on_layer: bool) -> f32 {
        let light = |v: f32| if on_layer { v } else { v.powf(2.2) };
        let (back, part) = (light(behind), light(part));
        let out = match blend {
            Blend::Add => back + part * alpha,
            Blend::Subtract => (back - part * alpha).max(0.),
            _ => part * alpha + back * (1. - alpha),
        };
        if on_layer { out.min(1.) } else { out.min(1.).powf(1. / 2.2) }
    }

    fn near(a: f32, b: f32) {
        assert!((a - b).abs() < 0.006, "{a} {b}");
    }

    /// Why the order matters: the glow over the wing shows the sum, under it the wing alone.
    #[test]
    fn a_glow_over_a_wing_shows_the_sum() {
        near(shown(shown(0.25, 0.8, 1., Blend::Over, true), 0.4, 0.5, Blend::Add, true), 1.0);
        near(shown(shown(0.25, 0.4, 0.5, Blend::Add, true), 0.8, 1., Blend::Over, true), 0.8);
    }

    #[test]
    fn a_diamond_glow_adds_screen_values() {
        near(shown(0.8, 0.4, 1., Blend::Add, true), 1.0);
        near(shown(0.8, 0.4, 1., Blend::Add, false), 0.875);
    }

    #[test]
    fn a_lets_go_part_is_still_blended_in_light() {
        near(shown(0.8, 0.4, 1., Blend::Add, false), 0.875);
    }

    #[test]
    fn a_diamond_wing_is_laid_over_screen_values() {
        near(shown(0.25, 0.8, 0.39, Blend::Over, true), 0.465);
        near(shown(0.25, 0.8, 0.39, Blend::Over, false), 0.549);
    }

    #[test]
    fn a_diamond_part_takes_screen_values_away_and_stops_at_nothing() {
        near(shown(0.6, 0.2, 1., Blend::Subtract, true), 0.4);
        near(shown(0.3, 0.5, 1., Blend::Subtract, true), 0.0);
    }

    #[test]
    fn a_screen_blend_takes_its_own_pair_on_the_layer_only() {
        use bevy::render::render_resource::{BlendFactor as F, BlendOperation as O};
        let state = |screen| file_blend(Blend::Screen, screen).map(|s| (s.color.src_factor, s.color.dst_factor, s.color.operation));
        assert_eq!(state(true), Some((F::OneMinusDst, F::One, O::Add)));
        assert_eq!(state(false), None);
    }

    #[test]
    fn a_card_thins_to_nothing_toward_its_water_s_rim() {
        // the Ember Spa's west fall: fall 6..8, pool 5..8, north 4, foot 5, south 7, level 0, half its width high
        let west = Some([[6., 8., 5., 8.], [4., 5., 7., 0.], [0., 1., 1., 0.]]);
        let at = |x: f32, y: f32, z: f32| water_share(Vec3::new(x, y, z), west);
        assert_eq!(at(6.5, 0.2, 6.), 1.);
        assert_eq!((at(5., 0.2, 6.), at(8., 0.2, 6.)), (0., 0.));
        assert_eq!(at(5. + 3. / 8., 0.2, 6.), 0.5);
        assert_eq!((at(6.5, 1., 6.), at(6.5, 0.5, 6.), at(6.5, 0.2, 7.)), (0., 1., 0.));
        assert_eq!((at(5.5, 0.2, 4.5), at(6.5, -0.25, 6.)), (0., 0.), "outside the fall north of its foot; under the water");
        assert_eq!(water_share(Vec3::new(99., 9., 99.), None), 1.);
        assert!(WGSL.contains("if (p.water_y.z > 0.5)") && WGSL.contains("fn water_share(at: vec3<f32>) -> f32"));
        // (the lit rim: `made_move::rim_at`'s figures, the second colour over the first alone)
        assert!(WGSL.contains("colour = p.first.rgb + p.second.rgb * p.lit_rim.w * pow(1.0 - smoothstep(p.lit_rim.x, p.lit_rim.y, facing), p.lit_rim.z);"));
    }

    /// BUG-5e1a7bb5, D-2334: a box said to cut (the S.S. ANNE's foam beside rocks) keeps all inside it and nothing outside, with no
    /// thinning: a length of the sheet ends where the next cell begins.
    #[test]
    fn a_box_that_cuts_keeps_all_inside_and_nothing_outside() {
        let cut = Some([[6., 8., 0., 0.], [4., 0., 7., 0.], [0., 0., 1., 1.]]);
        let at = |x: f32, y: f32, z: f32| water_share(Vec3::new(x, y, z), cut);
        for (x, y, z) in [(6., 0.9, 4.), (6.01, -1., 5.), (7.99, 0., 6.99)] {
            assert_eq!(at(x, y, z), 1., "{x} {y} {z}");
        }
        for (x, y, z) in [(5.99, 0., 5.), (8., 0., 5.), (7., 0., 3.99), (7., 0., 7.)] {
            assert_eq!(at(x, y, z), 0., "{x} {y} {z}");
        }
        assert!(WGSL.contains("if (p.water_y.w > 0.5)"));
    }

    /// BUG-5e1a7bcc: a pale strip with ruler-straight edges lay across the pool beside the fall's foot: the box took the fall's sides north
    /// of the foot line and the pool's south of it at once, and the mist's card was cut flat by the water.
    #[test]
    fn a_card_has_no_straight_edge_beside_the_foot_or_at_the_water() {
        let west = Some([[6., 8., 5., 8.], [4., 5., 7., 0.], [0., 1., 1., 0.]]);
        let at = |x: f32, y: f32, z: f32| water_share(Vec3::new(x, y, z), west);
        let steps: Vec<f32> = (0..=200).map(|i| at(5.5, 0.4, 4.5 + i as f32 * 0.01)).collect();
        assert!(steps.windows(2).all(|w| (w[1] - w[0]).abs() < 0.08), "a jump beside the foot: {steps:?}");
        assert!(at(5.5, 0.4, 6.) > 0.5 && at(5.5, 0.4, 4.9) == 0.);
        assert!(at(6.5, 0.005, 6.) < 0.05, "thins to nothing at the water");
        assert_eq!(at(6.5, 0.2, 6.), 1.);
    }
}

/// The head of a shader made from a material's own program (`made_move::Program`): what it reads, under the names the maker's
/// text calls them by.
const PROGRAM_HEAD: &str = r#"#import bevy_pbr::forward_io::VertexOutput
struct Held { numbers: array<vec4<f32>, 16>, colours: array<vec4<f32>, 8>, feeds: array<vec4<f32>, 2> };
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> held: Held;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var picture0: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var sample0: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var picture1: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var sample1: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var picture2: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var sample2: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var picture3: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var sample3: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(9) var picture4: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(10) var sample4: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(11) var picture5: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(12) var sample5: sampler;
"#;

/// A model's third set of picture places, as the scene loader takes it from the file's `_UV2` (main.rs).
pub(crate) const ATTRIBUTE_UV2: MeshVertexAttribute = MeshVertexAttribute::new("Vertex_Uv2", 0x5556_3200_0001, VertexFormat::Float32x2);

/// What a part with a third set of places hands from its points to its program.
const THIRD_OUT: &str = r#"struct Third {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) uv_b: vec2<f32>,
    @location(4) color: vec4<f32>,
    @location(5) uv2: vec2<f32>,
};
"#;

/// The points' half of such a part: Bevy's own mesh vertex shader has no room for a third set.
const THIRD_VERTEX: &str = r#"#import bevy_pbr::{mesh_functions, skinning, view_transformations::position_world_to_clip}
struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
#ifdef VERTEX_NORMALS
    @location(1) normal: vec3<f32>,
#endif
#ifdef VERTEX_UVS_A
    @location(2) uv: vec2<f32>,
#endif
#ifdef VERTEX_UVS_B
    @location(3) uv_b: vec2<f32>,
#endif
#ifdef VERTEX_COLORS
    @location(5) color: vec4<f32>,
#endif
#ifdef SKINNED
    @location(6) joint_indices: vec4<u32>,
    @location(7) joint_weights: vec4<f32>,
#endif
#ifdef THIRD_SET
    @location(8) uv2: vec2<f32>,
#endif
};

@vertex
fn vertex(vertex: Vertex) -> Third {
    var out: Third;
#ifdef SKINNED
    let world_from_local = skinning::skin_model(vertex.joint_indices, vertex.joint_weights, vertex.instance_index);
#else
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
#endif
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
#ifdef VERTEX_NORMALS
#ifdef SKINNED
    out.world_normal = skinning::skin_normals(world_from_local, vertex.normal);
#else
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex.instance_index);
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
#ifdef THIRD_SET
    out.uv2 = vertex.uv2;
#endif
    return out;
}
"#;

pub(super) fn third_source() -> String {
    format!("{THIRD_OUT}{THIRD_VERTEX}")
}

pub(super) fn third_shader(shaders: &mut Assets<Shader>) -> Handle<Shader> {
    let handle = Handle::Uuid(bevy::asset::uuid::Uuid::from_u64_pair(0x6d61_6465_7468_6972, 0x6400_0000_0000_0001), std::marker::PhantomData);
    if shaders.get(&handle).is_none() {
        let _ = shaders.insert(handle.id(), Shader::from_wgsl(third_source(), "made_program_third.wgsl"));
    }
    handle
}

/// The whole shader of a program whose text is `text` and whose inputs, by their places, are `inputs`.
pub(super) fn program_source(text: &str, inputs: &std::collections::HashMap<String, String>) -> String {
    let mut places: Vec<(usize, &str)> = inputs.iter().filter_map(|(at, kind)| Some((at.parse().ok().filter(|at| *at < 8)?, kind.as_str()))).collect();
    places.sort_unstable();
    // (`program` names the numbers and the colours as the head holds them)
    let body = text.replace("numbers[", "held.numbers[").replace("colours[", "held.colours[").replace("feeds[", "held.feeds[");
    let mut fill = String::new();
    for (at, kind) in places {
        let (value, needs) = match kind {
            "uv0" => ("vec4<f32>(in.uv, in.uv)", "VERTEX_UVS_A"),
            "uv1" => ("vec4<f32>(in.uv_b, in.uv_b)", "VERTEX_UVS_B"),
            "uv2" => ("vec4<f32>(in.uv2, in.uv2)", ""),
            "colour" => ("in.color", "VERTEX_COLORS"),
            "normal" => ("vec4<f32>(normalize(in.world_normal), 0.0)", ""),
            "place" => ("in.world_position", ""),
            _ => continue,
        };
        let line = format!("    a[{at}] = {value};\n");
        if needs.is_empty() {
            fill += &line;
        } else {
            fill += &format!("#ifdef {needs}\n{line}#endif\n");
        }
    }
    let (out, given) = if inputs.values().any(|kind| kind == "uv2") { (THIRD_OUT, "Third") } else { ("", "VertexOutput") };
    // (a solid part is laid with no regard to what its program ends in: its alpha written whole, or the sky behind it comes through)
    let solid = "#ifdef SOLID\n    if (true) { return vec4<f32>(program(a).rgb, 1.0); }\n#endif\n";
    format!("{PROGRAM_HEAD}{out}{body}\n@fragment\nfn fragment(in: {given}) -> @location(0) vec4<f32> {{\n    var a: array<vec4<f32>, 8>;\n{fill}{solid}    return program(a);\n}}\n")
}

/// The shader defs a part's blend asks of its program's shader.
pub(super) fn program_defs(blend: &str) -> &'static [&'static str] {
    if blend == "solid" { &["SOLID"] } else { &[] }
}

/// The shader of one program text, one for each text: the same text gives the same handle.
pub(super) fn program_shader(shaders: &mut Assets<Shader>, text: &str, inputs: &std::collections::HashMap<String, String>) -> Handle<Shader> {
    use std::hash::{Hash, Hasher};
    let source = program_source(text, inputs);
    let mut halves = [0u64; 2];
    for (at, half) in halves.iter_mut().enumerate() {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (at, &source).hash(&mut hasher);
        *half = hasher.finish();
    }
    let id = bevy::asset::uuid::Uuid::from_u64_pair(halves[0], halves[1]);
    let handle = Handle::Uuid(id, std::marker::PhantomData);
    if shaders.get(&handle).is_none() {
        let _ = shaders.insert(handle.id(), Shader::from_wgsl(source, "made_program.wgsl"));
    }
    handle
}

/// How a program's part is laid on by its file's word: solid, over by its alpha, or with its colour already in that share.
pub(super) fn program_blend(blend: &str) -> Option<bevy::render::render_resource::BlendState> {
    use bevy::render::render_resource::BlendState;
    match blend {
        "solid" => None,
        "premultiplied" => Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        _ => Some(BlendState::ALPHA_BLENDING),
    }
}

#[derive(Clone, Debug, Default, ShaderType)]
pub(super) struct Held {
    pub numbers: [Vec4; 16],
    pub colours: [Vec4; 8],
    pub feeds: [Vec4; 2],
}

impl Held {
    /// The numbers four to a row in their order, and the colours; what there is no room for is left out.
    pub(super) fn of(numbers: &[f32], colours: &[[f32; 4]]) -> Held {
        let mut held = Held::default();
        for (at, n) in numbers.iter().take(64).enumerate() {
            held.numbers[at / 4][at % 4] = *n;
        }
        for (into, colour) in held.colours.iter_mut().zip(colours) {
            *into = Vec4::from(*colour);
        }
        held
    }

    /// With the two things of the scene a program may read: the way the light travels and the eye's place (`model_program.feeds`).
    pub(super) fn fed(mut self, light: Vec3, eye: Vec3) -> Held {
        self.feeds = [light.extend(0.), eye.extend(1.)];
        self
    }
}

/// Whether a blended program part writes depth, as its material says; None for a solid one, which the opaque pass writes.
pub(super) fn program_writes_depth(blend: &str, depth: bool) -> Option<bool> {
    (blend != "solid").then_some(depth)
}

/// What a `ProgramPart`'s pipeline depends on.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct ProgramKey {
    pub shader: Handle<Shader>,
    pub blend: String,
    pub through: bool,
    pub depth: bool,
    pub third: Option<Handle<Shader>>,
}

impl From<&ProgramPart> for ProgramKey {
    fn from(m: &ProgramPart) -> Self {
        ProgramKey { shader: m.shader.clone(), blend: m.blend.clone(), through: m.through, depth: m.depth, third: m.third.clone() }
    }
}

/// An effect model's material drawn by its own program.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(ProgramKey)]
pub(super) struct ProgramPart {
    pub shader: Handle<Shader>,
    pub blend: String,
    pub through: bool,
    pub depth: bool,
    /// The points' own shader, where the program reads a third set of places.
    pub third: Option<Handle<Shader>>,
    #[uniform(0)]
    pub held: Held,
    #[texture(1)]
    #[sampler(2)]
    pub picture0: Option<Handle<Image>>,
    #[texture(3)]
    #[sampler(4)]
    pub picture1: Option<Handle<Image>>,
    #[texture(5)]
    #[sampler(6)]
    pub picture2: Option<Handle<Image>>,
    #[texture(7)]
    #[sampler(8)]
    pub picture3: Option<Handle<Image>>,
    #[texture(9)]
    #[sampler(10)]
    pub picture4: Option<Handle<Image>>,
    #[texture(11)]
    #[sampler(12)]
    pub picture5: Option<Handle<Image>>,
}

impl Material for ProgramPart {
    fn alpha_mode(&self) -> AlphaMode {
        if self.blend == "solid" { AlphaMode::Opaque } else { AlphaMode::Blend }
    }

    // (of two blended parts at one place the one that writes no depth is laid just after: an added shell on the cube it lies on)
    fn depth_bias(&self) -> f32 {
        if program_writes_depth(&self.blend, self.depth) == Some(false) { 0.01 } else { 0. }
    }

    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, key: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        let key = key.bind_group_data;
        // Both sides are drawn, as the models' flat parts want (made_light.rs).
        descriptor.primitive.cull_mode = None;
        if let Some(shader) = key.third {
            // (each attribute at the place the shader reads it; the joints at Bevy's own two)
            let held = [(Mesh::ATTRIBUTE_POSITION, 0), (Mesh::ATTRIBUTE_NORMAL, 1), (Mesh::ATTRIBUTE_UV_0, 2), (Mesh::ATTRIBUTE_UV_1, 3),
                (Mesh::ATTRIBUTE_COLOR, 5), (Mesh::ATTRIBUTE_JOINT_INDEX, 6), (Mesh::ATTRIBUTE_JOINT_WEIGHT, 7), (ATTRIBUTE_UV2, 8)];
            let attributes: Vec<_> = held.into_iter().filter(|(a, _)| layout.0.contains(a.id)).map(|(a, at)| a.at_shader_location(at)).collect();
            descriptor.vertex.buffers = vec![layout.0.get_layout(&attributes)?];
            descriptor.vertex.shader = shader;
            if layout.0.contains(ATTRIBUTE_UV2.id) {
                descriptor.vertex.shader_defs.push("THIRD_SET".into());
            }
        }
        if let Some(write) = program_writes_depth(&key.blend, key.depth) && let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_write_enabled = write;
        }
        if let Some(fragment) = descriptor.fragment.as_mut() {
            fragment.shader = key.shader;
            fragment.shader_defs.extend(program_defs(&key.blend).iter().map(|d| (*d).into()));
            if let Some(Some(target)) = fragment.targets.first_mut() {
                target.blend = program_blend(&key.blend);
            }
        }
        if key.through && let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_compare = bevy::render::render_resource::CompareFunction::Always;
        }
        Ok(())
    }
}

#[cfg(test)]
mod sharpen_tests {
    /// SHARPEN's cube under the pair's light 21 turned to the camera's side: its three faces' green by the table's values.
    #[test]
    fn sharpens_cube_wears_three_tones_under_its_light() {
        let way = bevy::math::Vec3::new(0.3586, -0.5976, -0.7171);
        let (base, shade) = ([0.890, 0.990, 1.000], [0.2436, 0.2616, 0.2633]);
        let green = |normal: bevy::math::Vec3, table: f32| {
            let _h = super::shade_at(super::half_light(normal.dot(-way)), 1.);
            super::lit_colour(base, shade, table, [0.; 3], 0.)[1]
        };
        for (normal, table, want) in [(bevy::math::Vec3::Y, 0.154, 0.371), (bevy::math::Vec3::Z, 0.424, 0.567), (bevy::math::Vec3::NEG_X, 0.004, 0.262)] {
            assert!((green(normal, table) - want).abs() < 0.002, "{normal}: {}", green(normal, table));
        }
    }
}

#[cfg(test)]
mod program_tests {
    use super::{program_blend, program_shader, program_source, Held};
    use bevy::prelude::*;
    use bevy::render::render_resource::BlendState;
    use bevy::shader::Shader;

    const TEXT: &str = "fn program(a: array<vec4<f32>, 8>) -> vec4<f32> {\n    var r0 = textureSample(picture0, sample0, a[3].xy);\n    r0 = r0 * held_tint();\n    return r0;\n}\n";

    fn places() -> std::collections::HashMap<String, String> {
        [("3".to_string(), "uv0".to_string()), ("2".to_string(), "colour".to_string())].into_iter().collect()
    }

    #[test]
    fn one_shader_a_program_text() {
        let mut shaders = Assets::<Shader>::default();
        let text = TEXT.replace("held_tint()", "numbers[0]");
        let one = program_shader(&mut shaders, &text, &places());
        assert_eq!(one, program_shader(&mut shaders, &text, &places()));
        assert_ne!(one, program_shader(&mut shaders, &text.replace("numbers[0]", "colours[1]"), &places()));
        let source = program_source(&text, &places());
        assert!(source.contains("r0 = r0 * held.numbers[0];") && source.contains("a[2] = in.color;") && source.contains("a[3] = vec4<f32>(in.uv, in.uv);") && source.ends_with("return program(a);\n}\n"), "{source}");
    }

    #[test]
    fn a_third_set_of_places_is_handed_to_the_program_and_a_cut_is_kept() {
        let inputs = [("5".to_string(), "uv2".to_string())].into_iter().collect();
        let source = program_source("fn program(a: array<vec4<f32>, 8>) -> vec4<f32> {\n    if (a[5].x != 0.0) { discard; }\n    return a[5];\n}\n", &inputs);
        assert!(source.contains("a[5] = vec4<f32>(in.uv2, in.uv2);") && source.contains("fn fragment(in: Third)") && source.contains("discard;"), "{source}");
        assert!(program_source(TEXT, &places()).contains("fn fragment(in: VertexOutput)"));
    }

    #[test]
    fn a_solid_part_writes_alpha_one_whatever_its_program_ends_in() {
        // CRABHAMMER's claw: its program ends in its picture's red (0.1 on the dark inside), and the day's sky showed through.
        let source = program_source("fn program(a: array<vec4<f32>, 8>) -> vec4<f32> {\n    return vec4<f32>(0.5, 0.4, 0.3, 0.1);\n}\n", &places());
        assert!(source.contains("#ifdef SOLID\n    if (true) { return vec4<f32>(program(a).rgb, 1.0); }\n#endif\n    return program(a);\n}\n"), "{source}");
        assert_eq!(super::program_defs("solid"), ["SOLID"]);
        assert!(super::program_defs("over").is_empty() && super::program_defs("premultiplied").is_empty());
    }

    #[test]
    fn a_program_part_is_blended_as_its_file_says() {
        assert_eq!(program_blend("over"), Some(BlendState::ALPHA_BLENDING));
        assert_eq!(program_blend("premultiplied"), Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING));
        assert_eq!(program_blend("solid"), None);
        let held = Held::of(&[1., 2., 3., 4., 5.], &[[0.5; 4]]);
        assert_eq!((held.numbers[0], held.numbers[1], held.colours[0]), (Vec4::new(1., 2., 3., 4.), Vec4::new(5., 0., 0., 0.), Vec4::splat(0.5)));
    }

    #[test]
    fn a_models_part_with_a_program_wears_it() {
        let program = firered_native_prototype::made_move::Program {
            shader: TEXT.replace("held_tint()", "numbers[0]"),
            numbers: vec![0., 0., 0., 0., 7.],
            pictures: vec!["a.png".into(), "b.png".into()],
            wraps: vec![[1, 0]],
            inputs: places(),
            blend: "premultiplied".into(),
            through: true,
            ..Default::default()
        };
        let mut asked = Vec::new();
        let part = super::program_part(&program, &mut Assets::default(), |file, wrap, _| {
            asked.push((file.to_string(), wrap));
            Handle::default()
        });
        assert_eq!(asked, [("a.png".to_string(), [1, 0]), ("b.png".to_string(), [0, 0])]);
        assert_eq!((part.blend.as_str(), part.through, part.held.numbers[1].x), ("premultiplied", true, 7.));
        assert!(part.picture1.is_some() && part.picture2.is_none());
    }

    #[test]
    fn a_blended_part_that_writes_depth_writes_it_and_one_that_writes_none_is_laid_after() {
        use bevy::pbr::Material;
        let part = |blend: &str, depth: bool| {
            let program = firered_native_prototype::made_move::Program { shader: TEXT.replace("held_tint()", "numbers[0]"), inputs: places(), blend: blend.into(), depth, ..Default::default() };
            super::program_part(&program, &mut Assets::default(), |_, _, _| Handle::default())
        };
        let (solid, writes, adds) = (part("solid", false), part("over", true), part("premultiplied", false));
        assert_eq!((super::program_writes_depth(&writes.blend, writes.depth), writes.depth_bias()), (Some(true), 0.));
        assert_eq!((super::program_writes_depth(&adds.blend, adds.depth), adds.depth_bias()), (Some(false), 0.01));
        assert_eq!((super::program_writes_depth(&solid.blend, solid.depth), solid.depth_bias()), (None, 0.));
    }

    #[test]
    fn a_program_part_is_fed_the_light_and_the_eye() {
        let text = TEXT.replace("held_tint()", "feeds[0] * feeds[1]");
        assert!(super::program_source(&text, &places()).contains("held.feeds[0] * held.feeds[1]"));
        let held = super::Held::of(&[], &[]).fed(Vec3::new(0., -1., 0.), Vec3::new(1., 2., 3.));
        assert_eq!((held.feeds[0], held.feeds[1]), (Vec4::new(0., -1., 0., 0.), Vec4::new(1., 2., 3., 1.)));
    }

    /// The whole source parses and is valid WGSL, with the engine's vertex output stood in for and every input filled.
    #[cfg(feature = "shader-check")]
    #[test]
    fn a_programs_whole_source_is_valid_wgsl() {
        let stand_in = "struct VertexOutput { @builtin(position) position: vec4<f32>, @location(0) world_position: vec4<f32>, @location(1) world_normal: vec3<f32>, @location(2) uv: vec2<f32>, @location(5) color: vec4<f32> };";
        let text = TEXT.replace("held_tint()", "numbers[0] * colours[1]");
        let source = program_source(&text, &places()).replace("#import bevy_pbr::forward_io::VertexOutput", stand_in).replace("#{MATERIAL_BIND_GROUP}", "2");
        let plain: String = source.lines().filter(|l| !l.starts_with("#ifdef") && !l.starts_with("#endif")).map(|l| format!("{l}\n")).collect();
        let module = naga::front::wgsl::parse_str(&plain).expect("parses");
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).expect("valid");
    }
}
