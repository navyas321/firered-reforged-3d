//! Every shader of the game is compiled the way the game compiles it, with no GPU and no window (row
//! shaders-compile-in-ci-as-the-game-does; the v0.19.1 and v0.19.2 releases shipped a field shader that did not compile).
//!
//! The game's own shader cache (`bevy::shader::ShaderCache`, the one Bevy's `PipelineCache` owns) is filled with the shaders Bevy ships
//! (read from the dependency crates' own `.wgsl` files, so their imports resolve as they do in the game) and with the game's: Naga-oil's
//! composer resolves the imports and the defines, and the result is validated by naga with the capabilities of a desktop device. The error
//! text of a failure is the game's own (`ComposerError::emit_to_string`, as `PipelineCache` prints it).
//!
//! A shader is compiled once for each set of defines the game's pipelines give it: the forward pass, with and without the
//! first set of texture coordinates (a mesh of the world and a mesh with none). A set the game never makes is not asked for: no camera of the game has a prepass and the field material overrides only `fragment_shader` (LgExt), so the shader never runs in one.

use bevy::asset::uuid::Uuid;
use bevy::asset::AssetId;
use bevy::render::render_resource::{DownlevelFlags, WgpuFeatures};
use bevy::shader::{PipelineCacheError, Shader, ShaderCache, ShaderCacheSource, ShaderDefVal, ValidateShader};
use std::path::{Path, PathBuf};

/// The shader the game's field material runs (`LgExt::fragment_shader`), read as the game reads it.
const FIELD: &str = include_str!("../shaders/letsgo_field.wgsl");
/// The vertex stage of lowered made rock (`LgExt::specialize`, F_LOWERED), in the forward pass, the shadows and the depth prepass.
const LOWERED: &str = include_str!("../shaders/letsgo_lowered.wgsl");

/// The dependency crates' own `.wgsl` files: (the path it is known by, its source). The `bevy_*` crates of Cargo.lock, found in cargo's
/// registry (CARGO_HOME, else the user's .cargo): the build has downloaded them, which is why this reads the lock and does not ask
/// `cargo metadata` (that wants every crate of every platform downloaded).
fn bevy_shader_files() -> Vec<(String, String)> {
    let lock = std::fs::read_to_string(Path::new(firered_native_prototype::PROJECT_ROOT).join("Cargo.lock")).expect("Cargo.lock is read");
    let home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(|h| PathBuf::from(h).join(".cargo")))
        .expect("cargo's home is known");
    let sources: Vec<PathBuf> = std::fs::read_dir(home.join("registry").join("src")).expect("cargo's registry sources are there").flatten().map(|e| e.path()).collect();
    let mut roots: Vec<PathBuf> = Vec::new();
    let (mut name, mut version) = (String::new(), String::new());
    for line in lock.lines() {
        if let Some(n) = line.strip_prefix("name = \"") {
            name = n.trim_end_matches('"').to_string();
        } else if let Some(v) = line.strip_prefix("version = \"") {
            version = v.trim_end_matches('"').to_string();
            if name.starts_with("bevy_") {
                for src in &sources {
                    let dir = src.join(format!("{name}-{version}")).join("src");
                    if dir.is_dir() {
                        roots.push(dir);
                    }
                }
            }
        }
    }
    let mut files = Vec::new();
    fn walk(dir: &Path, out: &mut Vec<(String, String)>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "wgsl") {
                if let Ok(src) = std::fs::read_to_string(&p) {
                    out.push((p.to_string_lossy().replace('\\', "/"), src));
                }
            }
        }
    }
    for r in roots {
        walk(&r, &mut files);
    }
    files
}

thread_local! {
    /// The entry points of the module last built: a pipeline asks for one by name and stage, which compiling alone does not.
    static ENTRIES: std::cell::RefCell<Vec<(String, naga::ShaderStage)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The names of the shaders the game ships: the files of shaders/, and the name each `Shader::from_wgsl` of the sources gives.
fn shipped_shaders() -> Vec<String> {
    let root = Path::new(firered_native_prototype::PROJECT_ROOT);
    let files = |dir: &str| std::fs::read_dir(root.join(dir)).expect("the folder is there").flatten().map(|e| e.path()).collect::<Vec<_>>();
    let mut names: Vec<String> = files("shaders").iter().filter_map(|p| p.file_name()?.to_str().map(str::to_string)).filter(|n| n.ends_with(".wgsl")).collect();
    for path in files("src").iter().filter(|p| p.extension().is_some_and(|x| x == "rs") && !p.ends_with("shader_compile.rs")) {
        let src = std::fs::read_to_string(path).expect("a source is read");
        for call in src.split("Shader::from_wgsl(").skip(1) {
            let line = call.lines().next().unwrap_or_default();
            if let Some(name) = line.split('"').rev().find(|s| s.ends_with(".wgsl")) {
                names.push(name.to_string());
            }
        }
    }
    names
}

/// What the validator is given in place of the game's device: a desktop one (no optional feature, every downlevel capability).
fn load_module(_: &(), source: ShaderCacheSource, _: &ValidateShader) -> Result<(), PipelineCacheError> {
    if let ShaderCacheSource::Naga(module) = source {
        ENTRIES.with(|e| *e.borrow_mut() = module.entry_points.iter().map(|p| (p.name.clone(), p.stage)).collect());
        // wgpu-core's `create_validator` (device/mod.rs): with no optional feature, a device's capabilities are the ones its downlevel flags
        // give; a desktop device has both (the cube-array textures of the shadow maps are one).
        let caps = naga::valid::Capabilities::CUBE_ARRAY_TEXTURES | naga::valid::Capabilities::MULTISAMPLED_SHADING;
        let mut validator = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), caps);
        validator.validate(&module).map(|_| ()).map_err(|e| PipelineCacheError::CreateShaderModule(format!("{:?}", e.into_inner())))?;
    }
    Ok(())
}

fn defs(names: &[&str]) -> Vec<ShaderDefVal> {
    let mut v: Vec<ShaderDefVal> = names.iter().map(|n| ShaderDefVal::from(*n)).collect();
    // What every pipeline gets from the device and the view (PipelineCache's global defines, MeshPipeline's view defines).
    v.push(ShaderDefVal::UInt("AVAILABLE_STORAGE_BUFFER_BINDINGS".into(), 16));
    v.push(ShaderDefVal::UInt("MAX_DIRECTIONAL_LIGHTS".into(), 10));
    v.push(ShaderDefVal::UInt("MAX_CASCADES_PER_LIGHT".into(), 4));
    // A material pipeline sets the group its bindings go in; the check needs only a valid group number.
    v.push(ShaderDefVal::UInt("MATERIAL_BIND_GROUP".into(), 3));
    v
}

#[test]
fn every_shader_of_the_game_compiles_as_the_game_compiles_it() {
    let mut cache: ShaderCache<(), ()> = ShaderCache::new(WgpuFeatures::empty(), DownlevelFlags::all(), load_module);
    let mut n = 0u128;
    let mut next_id = || {
        n += 1;
        AssetId::<Shader>::Uuid { uuid: Uuid::from_u128(0x5a_0000_0000 + n) }
    };
    let library = bevy_shader_files();
    assert!(library.len() > 40, "the dependency crates' shaders were found: {}", library.len());
    for (path, src) in &library {
        let id = next_id();
        // (the game's own change to Bevy's fog, `zone_scene::fog_by_depth`, compiles with every material that wears fog)
        let src = if path.ends_with("/render/pbr_functions.wgsl") { crate::zone_scene::by_depth(src).expect("Bevy's fog asks a distance") } else { src.clone() };
        cache.set_shader(id, Shader::from_wgsl(src, path.clone()));
    }

    // The game's shaders: (name, source, path, the defines the game's pipelines give it).
    // The mesh pipeline gives every mesh MESH_PIPELINE and VERTEX_OUTPUT_INSTANCE_INDEX (bevy_pbr mesh.rs specialize):
    // pbr_fragment.wgsl reads in.instance_index under it.
    let forward = ["MESH_PIPELINE", "VERTEX_OUTPUT_INSTANCE_INDEX", "VERTEX_POSITIONS", "VERTEX_NORMALS", "VERTEX_UVS", "VERTEX_UVS_A", "TONEMAP_METHOD_TONY_MC_MAPFACE", "SHADOW_FILTER_METHOD_GAUSSIAN"];
    let forward_no_uv = ["MESH_PIPELINE", "VERTEX_OUTPUT_INSTANCE_INDEX", "VERTEX_POSITIONS", "VERTEX_NORMALS", "TONEMAP_METHOD_TONY_MC_MAPFACE", "SHADOW_FILTER_METHOD_GAUSSIAN"];
    let none: [&str; 0] = [];
    let mut cases: Vec<(String, &str, String, Vec<ShaderDefVal>)> = Vec::new();
    for (what, d) in [("forward", &forward[..]), ("forward, no uv", &forward_no_uv[..])] {
        cases.push((format!("letsgo_field.wgsl ({what})"), FIELD, "shaders/letsgo_field.wgsl".to_string(), defs(d)));
    }
    for (what, src, path, d) in [
        ("battle_start", crate::battle_start::WGSL, "battle_start.wgsl", &none[..]),
        ("battle_wipes", crate::battle_wipes::WGSL, "battle_wipes.wgsl", &none[..]),
        ("darkness", crate::darkness::WGSL, "darkness.wgsl", &none[..]),
        ("recap_gray", crate::recap::GRAY_WGSL, "recap_gray.wgsl", &none[..]),
        ("mosaic", crate::mosaic::WGSL, "mosaic.wgsl", &none[..]),
        ("feedback", crate::feedback::WGSL, "feedback.wgsl", &none[..]),
        ("weather_screen", crate::weather_screen::WGSL, "weather.wgsl", &none[..]),
        ("made_light", crate::made_light::WGSL, "made_light.wgsl", &forward[..]),
        ("made_to_screen", crate::screen_layer::TO_SCREEN_WGSL, "made_to_screen.wgsl", &none[..]),
        ("made_to_light", crate::screen_layer::TO_LIGHT_WGSL, "made_to_light.wgsl", &none[..]),
        ("made_standing_quarter", crate::screen_layer::GLOW_QUARTER_WGSL, "made_standing_quarter.wgsl", &none[..]),
        ("made_standing_over", crate::screen_layer::GLOW_OVER_WGSL, "made_standing_over.wgsl", &none[..]),
        ("made_standing_half", crate::screen_layer::GLOW_HALF_WGSL, "made_standing_half.wgsl", &none[..]),
        ("made_standing_across", crate::screen_layer::GLOW_ACROSS_WGSL, "made_standing_across.wgsl", &none[..]),
        ("made_standing_down", crate::screen_layer::GLOW_DOWN_WGSL, "made_standing_down.wgsl", &none[..]),
        ("made_standing_add", crate::screen_layer::GLOW_ADD_WGSL, "made_standing_add.wgsl", &none[..]),
        ("made_light no uv", crate::made_light::WGSL, "made_light.wgsl", &forward_no_uv[..]),
        ("versus_backdrop", crate::versus_backdrop::WGSL, "versus_backdrop.wgsl", &forward[..]),
        ("made_two_colour", crate::made_material::WGSL, "made_two_colour.wgsl", &forward[..]),
        ("made_turned", crate::made_material::TURNED_WGSL, "made_turned.wgsl", &forward[..]),
        ("made_turned no uv", crate::made_material::TURNED_WGSL, "made_turned.wgsl", &forward_no_uv[..]),
        ("made_glow", crate::made_material::GLOW_WGSL, "made_glow.wgsl", &forward[..]),
        ("made_glow no uv", crate::made_material::GLOW_WGSL, "made_glow.wgsl", &forward_no_uv[..]),
        ("made_bend", crate::made_material::BEND_WGSL, "made_bend.wgsl", &forward[..]),
    ] {
        cases.push((format!("{what}.wgsl"), src, path.to_string(), defs(d)));
    }

    // An effect model's program is made text behind our head (`made_material::program_source`): one that reads every kind of input,
    // the numbers, the colours, the scene's two and the first and the last picture, on a mesh that has all and on one that has none.
    let inputs = [("0", "uv0"), ("1", "uv1"), ("2", "colour"), ("3", "normal"), ("4", "place")].iter().map(|(at, kind)| (at.to_string(), kind.to_string())).collect();
    let text = "fn program(a: array<vec4<f32>, 8>) -> vec4<f32> {\n    var r = textureSample(picture0, sample0, a[0].xy) + textureSample(picture5, sample5, a[1].xy);\n    r = r * a[2] * numbers[0] + colours[0] + feeds[0] + a[3] + a[4];\n    return r;\n}\n";
    let program = crate::made_material::program_source(text, &inputs);
    let all = [&forward[..], &["VERTEX_UVS_A", "VERTEX_UVS_B", "VERTEX_COLORS"]].concat();
    cases.push(("made_program.wgsl".to_string(), &program, "made_program.wgsl".to_string(), defs(&all)));
    cases.push(("made_program.wgsl (bare mesh)".to_string(), &program, "made_program.wgsl".to_string(), defs(&forward_no_uv)));
    let solid = [&all[..], crate::made_material::program_defs("solid")].concat();
    cases.push(("made_program.wgsl (solid)".to_string(), &program, "made_program.wgsl".to_string(), defs(&solid)));
    // A program that reads a third set of places has its own vertex stage, and a fragment stage that takes what that gives.
    let third = crate::made_material::third_source();
    let third_defs = [&all[..], &["THIRD_SET"]].concat();
    cases.push(("made_program_third.wgsl".to_string(), &third, "made_program_third.wgsl".to_string(), defs(&third_defs)));
    let reads_it = [("0".to_string(), "uv2".to_string())].into_iter().collect();
    let by_third = crate::made_material::program_source("fn program(a: array<vec4<f32>, 8>) -> vec4<f32> {\n    return a[0];\n}\n", &reads_it);
    cases.push(("made_program.wgsl (third set)".to_string(), &by_third, "made_program.wgsl".to_string(), defs(&third_defs)));

    // Made rock carries a second UV set (the ground under it): its field fragment stage and its own vertex stage, as each pass builds them.
    let rock = [&forward[..], &["VERTEX_UVS_B"]].concat();
    let shadow = ["PREPASS_PIPELINE", "DEPTH_PREPASS", "VERTEX_OUTPUT_INSTANCE_INDEX", "VERTEX_POSITIONS", "VERTEX_UVS", "VERTEX_UVS_A", "VERTEX_UVS_B", "UNCLIPPED_DEPTH_ORTHO_EMULATION"];
    let normals = [&shadow[..], &["VERTEX_NORMALS", "NORMAL_PREPASS", "NORMAL_PREPASS_OR_DEFERRED_PREPASS"]].concat();
    cases.push(("letsgo_field.wgsl (made rock)".to_string(), FIELD, "shaders/letsgo_field.wgsl".to_string(), defs(&rock)));
    // A mesh may carry the sets of texture coordinates and a vertex colour in any mix (made ground has all three): the field's
    // fragment stage is built for each, so a part under one define never calls what another left out. The second set without the
    // first is not asked for: Bevy's own pbr_fragment.wgsl does not build it, so no mesh of the game can give it.
    for mix in (0..8u32).filter(|mix| mix & 3 != 2) {
        let mut d = forward_no_uv.to_vec();
        d.extend([("VERTEX_UVS", 3), ("VERTEX_UVS_A", 1), ("VERTEX_UVS_B", 2), ("VERTEX_COLORS", 4)].iter().filter(|(_, bit)| mix & bit != 0).map(|(name, _)| *name));
        cases.push((format!("letsgo_field.wgsl (mix {})", d[forward_no_uv.len()..].join("+")), FIELD, "shaders/letsgo_field.wgsl".to_string(), defs(&d)));
    }
    for (what, d) in [("forward", &rock[..]), ("shadow", &shadow[..]), ("normal prepass", &normals[..])] {
        cases.push((format!("letsgo_lowered.wgsl ({what})"), LOWERED, "shaders/letsgo_lowered.wgsl".to_string(), defs(d)));
    }

    let mut failures: Vec<String> = Vec::new();
    // A shader added to the game is added to this list: every file of shaders/ and every source the game registers by name.
    let listed: Vec<&str> = cases.iter().map(|c| c.2.as_str()).collect();
    for name in shipped_shaders() {
        if !listed.iter().any(|l| l.rsplit('/').next() == Some(name.as_str())) {
            failures.push(format!("{name}: the game ships it and this test does not compile it"));
        }
    }
    for (name, src, path, d) in cases {
        let id = next_id();
        cache.set_shader(id, Shader::from_wgsl(src.to_string(), path));
        ENTRIES.with(|e| e.borrow_mut().clear());
        match cache.get(&(), 0, id, &d) {
            // The field material overrides the fragment stage: the entry point the game's pipeline asks for is `fragment`.
            Ok(_) if name.starts_with("letsgo_field") => {
                let found = ENTRIES.with(|e| e.borrow().clone());
                if found != [("fragment".to_string(), naga::ShaderStage::Fragment)] {
                    failures.push(format!("{name}: the fragment stage is `fragment` alone, but the module's entry points are {found:?}"));
                }
            }
            Ok(_) => {}
            Err(PipelineCacheError::ProcessShaderError(e)) => failures.push(format!("{name}: {}", e.emit_to_string(&cache.composer))),
            Err(e) => failures.push(format!("{name}: {e}")),
        }
    }
    assert!(failures.is_empty(), "{} shader(s) of the game do not compile:\n{}", failures.len(), failures.join("\n\n"));
}
