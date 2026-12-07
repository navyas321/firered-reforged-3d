//! A part of `models.rs` moved out of it whole (tools/split_hot_files.py): nothing here changed but visibility.
use super::*;

pub(crate) fn load_scenery() -> Scenery {
    let base = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets")));
    let path = base.filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into()).join("letsgo/scenery.json");
    scenery_from(&path)
}
/// The scenery manifest at `path` and the height files beside it, as the game reads them.
pub(crate) fn scenery_from(path: &std::path::Path) -> Scenery {
    let Ok(text) = std::fs::read_to_string(path) else { return Scenery::default() };
    let manifest: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => { eprintln!("Let's Go scenery manifest error: {e}"); return Scenery::default() }
    };
    let root = path.parent().and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_default();
    let mut out = Scenery::default();
    for (map, entry) in manifest.as_object().into_iter().flatten() {
        let scenes = entry["scenes"].as_array().into_iter().flatten()
            .filter_map(|e| e["path"].as_str().map(|p| (e, p)))
            .enumerate()
            .map(|(i, (e, p))| {
                if let (Some(m), Some(g)) = (e["gone_with"]["map"].as_str(), e["gone_with"]["graphics"].as_str()) {
                    out.gone_with.insert((map.clone(), i), (m.to_string(), g.to_string()));
                }
                p.to_owned()
            })
            .collect();
        out.scenes.insert(map.clone(), scenes);
        for e in entry["scenes"].as_array().into_iter().flatten() {
            if let Some(p) = e["leaving"]["path"].as_str() {
                out.leaving_ships.insert(p.to_owned());
            }
        }
        let sea: Vec<String> = entry["sea_edges"].as_array().into_iter().flatten().filter_map(|d| d.as_str().map(String::from)).collect();
        if !sea.is_empty() {
            out.sea_edges.insert(map.clone(), sea);
        }
        if entry["overlay"].as_bool() == Some(true) {
            out.overlay.insert(map.clone());
        }
        if entry["ground"].as_str() == Some("firered") {
            out.own_ground.insert(map.clone());
        }
        if entry["cave"].as_bool() == Some(true) {
            out.caves.insert(map.clone());
        }
        let doors: Vec<firered_native_prototype::Cell> = entry["fit"]["buildings"].as_array().into_iter().flatten()
            .filter_map(|b| Some(firered_native_prototype::Cell(b["tile"][0].as_f64()?.floor() as i32, b["tile"][1].as_f64()? as i32)))
            .collect();
        if !doors.is_empty() {
            out.doors.insert(map.clone(), doors);
        }
        let signs = entry["fit"]["signs"].as_array().into_iter().flatten()
            .filter_map(|s| Some(firered_native_prototype::Cell(s["cell"][0].as_i64()? as i32, s["cell"][1].as_i64()? as i32)))
            .collect();
        out.signs.insert(map.clone(), signs);
        let heights = entry["heights"].as_str().and_then(|p| std::fs::read_to_string(root.join(p)).ok())
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
        if let Some(h) = heights {
            let num = |k: &str| h[k].as_u64().unwrap_or(0) as usize;
            let grid: Vec<f32> = h["grid"].as_array().into_iter().flatten()
                .flat_map(|row| row.as_array().cloned().unwrap_or_default())
                .map(|v| v.as_f64().unwrap_or(0.) as f32).collect();
            let trees = h["trees"].as_array().into_iter().flatten()
                .filter_map(|t| Some(Vec2::new(t[0].as_f64()? as f32, t[1].as_f64()? as f32))).collect();
            let res = num("res").max(1);
            let holes: Vec<bool> = h["holes"].as_array().into_iter().flatten()
                .flat_map(|row| row.as_str().unwrap_or("").bytes().map(|b| b == b'1').collect::<Vec<_>>()).collect();
            let mut cover: Vec<f32> = h["cover"].as_array().into_iter().flatten()
                .flat_map(|row| row.as_array().cloned().unwrap_or_default())
                .map(|v| v.as_f64().unwrap_or(0.) as f32).collect();
            // D-260: the blocked cells with a side one meets them from that nothing drawn covers (the import's <map>_walls.json, a file of
            // its own): their cover is none, so the game's own filler stands on them (world_fill::fillers) as on any cell the models leave bare.
            let walls = entry["heights"].as_str().map(|p| root.join(p.replace("_height.json", "_walls.json")))
                .and_then(|p| std::fs::read_to_string(p).ok())
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
            let width = num("width");
            for c in walls.iter().flat_map(|w| w["cells"].as_array().into_iter().flatten()) {
                if let (Some(x), Some(z)) = (c[0].as_u64(), c[1].as_u64()) {
                    if let Some(v) = cover.get_mut(z as usize * width + x as usize).filter(|_| (x as usize) < width) {
                        *v = 0.;
                    }
                }
            }
            let edge_tints = h["edge_tints"].as_object().into_iter().flatten()
                .filter_map(|(k, v)| Some((k.clone(), [v[0].as_f64()? as f32, v[1].as_f64()? as f32, v[2].as_f64()? as f32])))
                .collect();
            let floor_tint = h["floor_tint"].as_array().and_then(|v| Some([v.first()?.as_f64()? as f32, v.get(1)?.as_f64()? as f32, v.get(2)?.as_f64()? as f32]));
            let water = h["water"].as_f64().map(|v| v as f32);
            let neighbour = h["neighbour"].as_array().into_iter().flatten().filter_map(|c| Some((c[0].as_i64()? as i32, c[1].as_i64()? as i32))).collect();
            let ground_tint = h["ground_tint"].as_array().and_then(|v| Some([v.first()?.as_f64()? as f32, v.get(1)?.as_f64()? as f32, v.get(2)?.as_f64()? as f32]));
            let fills = h["fill"].as_array().map(|list| list.iter()
                .filter(|f| f["drawn"].as_bool() == Some(true))
                .filter_map(|f| Some((f["cell"][0].as_i64()? as i32, f["cell"][1].as_i64()? as i32)))
                .collect());
            let grass_missing = h["grass_missing"].as_array().map(|list| list.iter()
                .filter_map(|c| Some((c[0].as_i64()? as i32, c[1].as_i64()? as i32))).collect());
            let ponds = h["ponds"].as_array().into_iter().flatten()
                .filter_map(|p| Some((p["level"].as_f64()? as f32, p["cells"].as_array()?.iter()
                    .filter_map(|c| Some((c[0].as_i64()? as i32, c[1].as_i64()? as i32))).collect::<Vec<_>>())))
                .collect();
            let buildings = h["buildings"].as_array().into_iter().flatten()
                .filter_map(|b| Some([b[0].as_f64()? as f32, b[1].as_f64()? as f32, b[2].as_f64()? as f32, b[3].as_f64()? as f32]))
                .collect();
            if grid.len() == num("width") * num("height") * res * res && !grid.is_empty() {
                let n = grid.len();
                let cells = num("width") * num("height");
                out.heights.insert(map.clone(), Heights {
                    res: res as f32, width: num("width"), height: num("height"), grid, trees,
                    holes: if holes.len() == n { holes } else { vec![] },
                    cover: if cover.len() == cells { cover } else { vec![] },
                    edge_tints,
                    floor_tint,
                    ground_tint,
                    water,
                    neighbour,
                    buildings,
                    fills,
                    grass_missing,
                    ponds,
                    walked_ground: h["walked_ground"].as_bool() == Some(true),
                });
            }
        }
    }
    out
}
#[derive(Resource)]
pub(crate) struct Previews {
    pub images: [Handle<Image>; 2],
}
#[derive(Component)]
pub(crate) struct Playback {
    pub(crate) owner: Entity,
    /// Idle, Walk, Run, then Attack (the physical clip), Hurt, Faint and Special (the special clip), and a person's
    /// Throw, LoseStart and Lose. A pack that lacks one uses the other attack clip, then its Idle (W-1, WS-3). A
    /// trainer's Idle is its BattleIdle where the model has it.
    pub(crate) clips: [AnimationNodeIndex; 13],
    pub(crate) current: usize,
    /// The model's riding motions by name (every clip called `Ride...`), and the one playing now (Character::ride).
    pub(crate) named: Vec<(String, AnimationNodeIndex)>,
    pub(crate) riding: Option<String>,
    /// Where a warped Walk or Run is in its cycle (gait::Warp).
    pub(crate) phase: f32,
}
pub(crate) const MOTIONS: [&str; 13] = ["Idle", "Walk", "Run", "Attack", "Hurt", "Faint", "Special", "Throw", "LoseStart", "Lose", "BattlePose", "Talk", "Bow"];
/// A person's bow (Let's Go's ev9999_bow01, 25 frames), played once for each bow a script's movement makes them take
/// (MOVEMENT_ACTION_NURSE_JOY_BOW_DOWN); a pack without one stands.
pub(crate) const BOW: usize = 12;
/// The bow's clip (Let's Go's ev9999_bow01) is 70 frames: down to its deepest pose (the waist bends 18.5 degrees, the thighs 21) by
/// frame 30, about there until frame 39, up again by frame 70. FireRed's bow is 8 frames down, 32 held, 8 up (sAnim_NurseBow:
/// frames 0, 9, 0 of 8, 32, 8): the clip is played down in 8 frames, its deepest pose held 32, and up in 8, not stretched evenly.
pub(crate) const BOW_CLIP_FRAMES: f32 = 70.;
pub(crate) const BOW_DEEPEST: f32 = 30.;
pub(crate) const BOW_UP_FROM: f32 = 39.;
pub(crate) const BOW_DOWN_FRAMES: f32 = 8.;
pub(crate) const BOW_HOLD_FRAMES: f32 = 32.;
/// Which frame of the bow's clip is shown `f` frames into FireRed's 48-frame bow.
pub(crate) fn bow_clip_frame(f: f32) -> f32 {
    let f = f.max(0.);
    if f < BOW_DOWN_FRAMES {
        f / BOW_DOWN_FRAMES * BOW_DEEPEST
    } else if f < BOW_DOWN_FRAMES + BOW_HOLD_FRAMES {
        BOW_DEEPEST
    } else {
        BOW_UP_FROM + ((f - BOW_DOWN_FRAMES - BOW_HOLD_FRAMES) / BOW_DOWN_FRAMES).min(1.) * (BOW_CLIP_FRAMES - BOW_UP_FROM)
    }
}
/// A person's talking move (Let's Go's speak01 loop), played while the line they say is printing; a pack without one
/// has its Idle in this place and the person just stands (talk.rs).
pub(crate) const TALK: usize = 11;
pub(crate) const FAINT: usize = 5;
/// The motions of a trainer's own clips (MOTIONS' places).
pub(crate) const THROW: usize = 7;
pub(crate) const LOSE_START: usize = 8;
pub(crate) const LOSE: usize = 9;
/// The foe's trainer's pose as a battle's picture first shows it (Let's Go's ba0002_wait02; its Idle where the model has none).
pub(crate) const POSE: usize = 10;
#[derive(Resource)]
pub(crate) struct AnimationPreview(pub(crate) Option<usize>);
#[derive(Component)]
pub(crate) struct PreviewCamera;

/// The model that draws a person or thing FireRed places, from the people table (people-models.json, BL-3109): the
/// field draws the stand-in for a kind it has no row for, or whose model was not imported (`Catalog::has`).
pub(crate) fn npc_key(graphics: &str) -> Option<&'static str> {
    let held = HELD_KEYS.get();
    firered_native_prototype::people_models::model_key_in(graphics, |k| held.is_some_and(|h| h.contains(k)))
}
/// The keys the catalog holds, set once when it is made: an install whose models are an older import's draws its
/// people by their older keys until Setup adds the files again (BL-3109 review N1).
pub(crate) static HELD_KEYS: std::sync::OnceLock<std::collections::HashSet<String>> = std::sync::OnceLock::new();
/// The model of the foe's trainer the player has: of the person the battle is with (an object's picture, `OBJ_EVENT_GFX_...`),
/// else of the trainer's own picture (`TRAINER_PIC_...`), through the people table; a model that is not made counts as absent
/// at each step, and None when neither has one (nobody stands there). `specs` are those pictures in that order.
pub(crate) fn foe_trainer_key(catalog: &Catalog, specs: &[&str]) -> Option<&'static str> {
    foe_trainer_key_in(specs, |k| catalog.has(k))
}
pub(crate) fn foe_trainer_key_in(specs: &[&str], made: impl Fn(&str) -> bool) -> Option<&'static str> {
    specs.iter().find_map(|spec| {
        let key = if spec.starts_with("TRAINER_PIC_") { firered_native_prototype::people_models::pic_key(spec) } else { npc_key(spec) };
        key.filter(|k| made(k))
    })
}
/// A thing or a Pokemon placed as an object, not a person (the people table's kind, BL-3184): it never plays a talking move, rests
/// this far above the ground (a ball on a table), and is drawn whether or not the people's models are on; a Pokemon's model
/// follows the POKEMON models setting instead.
#[derive(Component)]
pub(crate) struct Thing {
    pub rest: f32,
    pub pokemon: bool,
}
pub(crate) fn spawn(c: &mut Commands, catalog: &Catalog, key: &str, role: Role, at: Vec3) -> Entity {
    c.spawn((
        Character::new(key, role),
        SceneRoot(catalog.scene(key)),
        Transform::from_translation(at).with_scale(Vec3::splat(catalog.0.get(key).map_or(1., |m| m.scale))),
        Visibility::Hidden,
    ))
    .observe(scene_ready)
    .id()
}
pub(crate) fn setup(
    mut c: Commands,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // assets/models/slice-models.json beside the exe (written by tools/letsgo importers from the
    // player's own Let's Go RomFS) overrides the built-in default, so release builds can use imported models.
    let args: Vec<String> = std::env::args().collect();
    let arg = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    // Test runs: as if the player had added no Let's Go files (--no-models: only the built-in list), as
    // if some kinds had failed to import (--hide-model a,b), or as if a model file were missing
    // (--break-model a).
    let no_models = args.iter().any(|a| a == "--no-models");
    let runtime: Option<Vec<serde_json::Value>> = (!no_models).then(|| std::fs::read_to_string(asset_root().join("models/slice-models.json")).ok()).flatten()
        .and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(&t).ok())
        .filter(|m| m.iter().any(|e| e["key"] == "red"));
    let manifest: Vec<serde_json::Value> = runtime.unwrap_or_else(|| serde_json::from_str(include_str!("../models-default.json")).expect("Default model manifest"));
    let mut catalog = Catalog(HashMap::new(), server.clone());
    for entry in manifest {
        catalog.0.extend(shiny_model(&entry));
        catalog.0.insert(entry["key"].as_str().unwrap().into(), model_from_entry(&entry));
    }
    for k in arg("--hide-model").iter().flat_map(|l| l.split(',')) {
        catalog.0.remove(k);
    }
    for k in arg("--break-model").iter().flat_map(|l| l.split(',')) {
        if let Some(m) = catalog.0.get_mut(k) {
            m.path = MISSING.into();
        }
    }
    let _ = HELD_KEYS.set(catalog.0.keys().cloned().collect());
    let key = args.iter().position(|a| a == "--model-key").and_then(|i| args.get(i + 1)).map_or("red", String::as_str);
    assert!(catalog.0.contains_key(key), "Unknown preview model {key}");
    spawn(&mut c, &catalog, key, Role::Player, Vec3::ZERO);
    c.insert_resource(AnimationPreview(if args.iter().any(|a| a == "--model-walk") { Some(1) }
        else if args.iter().any(|a| a == "--model-run") { Some(2) } else { None }));
    let previews = Previews { images: std::array::from_fn(|_| images.add(Image::new_target_texture(512, 512, TextureFormat::Rgba8UnormSrgb))) };
    for index in 0..2 {
        let origin = preview_origin(index);
        let layers = RenderLayers::layer(index + 1);
        c.spawn((
            PreviewCamera, Camera3d::default(),
            Camera { target: RenderTarget::Image(previews.images[index].clone().into()),
                order: -2, is_active: false, clear_color: ClearColorConfig::Custom(Color::srgb_u8(31, 48, 61)), ..default() },
            Transform::from_translation(origin + Vec3::new(1.5, 1.1, 2.6)).looking_at(origin + Vec3::Y * 0.45, Vec3::Y),
            Projection::Perspective(PerspectiveProjection { fov: 35_f32.to_radians(), near: 0.05, ..default() }),
            Tonemapping::None, Msaa::Off, layers.clone(),
        ));
        c.spawn((
            DirectionalLight { illuminance: 2800., shadows_enabled: false, ..default() },
            Transform::from_xyz(-3., 6., 4.).looking_at(Vec3::ZERO, Vec3::Y), layers.clone(),
        ));
        c.spawn((Mesh3d(meshes.add(Cylinder::new(0.75, 0.035))),
            MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::srgb_u8(78, 102, 81), perceptual_roughness: 1., ..default() })),
            Transform::from_translation(origin - Vec3::Y * 0.02), layers,
        ));
    }
    c.insert_resource(previews);
    c.insert_resource(catalog);
    c.insert_resource(load_scenery());
    c.insert_resource(SceneResidency::default());
    c.insert_resource(load_rooms(&server, &mut materials));
    let base = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets")));
    let kit = base.filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into()).join("letsgo/kit/kit.json");
    c.insert_resource(Kit { ready: kit.exists() });
}
/// A kind the made files let carry RED on land (RD-1): its model's key, the ride-walk speed (metres a second at the size it is
/// made), the factor the mount is drawn at, how high the rider's origin goes, and how high the mount's ride pose reaches at that size.
pub(crate) struct LandMount {
    pub key: String,
    pub speed: f32,
    pub scale: f32,
    pub lift: f32,
    pub top: f32,
}
/// The land mount of a Pokedex number over the catalog's models (the made files' land riders).
pub(crate) fn land_mount_in(models: &HashMap<String, Model>, dex: u16) -> Option<LandMount> {
    mount_in(models, dex, false)
}
/// `mount_in`, only where the mount's model file is there (`file_there`, asked of the manifest's path): a mount whose model is in the manifest
/// but not on the disk is drawn as nothing, so he would ride an invisible bicycle (owner, 0.17.2): there is no such mount.
pub(crate) fn mount_with_file(models: &HashMap<String, Model>, dex: u16, water: bool, file_there: &dyn Fn(&str) -> bool) -> Option<LandMount> {
    let mount = mount_in(models, dex, water)?;
    models.get(&mount.key).is_some_and(|m| file_there(&m.path)).then_some(mount)
}
/// The mount of a Pokedex number for one medium (`water`: the files make it a water rider; else a land one) over the catalog's models.
pub(crate) fn mount_in(models: &HashMap<String, Model>, dex: u16, water: bool) -> Option<LandMount> {
    // Number 0 is the bicycle (RD-7): the model the importer made of Let's Go's own, when RED's riding motions on it exist too.
    let (key, m) = if dex == firered_native_prototype::riding::Mount::BICYCLE {
        models.iter().find(|(_, m)| m.bicycle)?
    } else {
        models.iter().filter(|(_, m)| m.dex == dex && !m.form).min_by_key(|(k, _)| k.as_str())?
    };
    if !m.rideable || m.ride_water != water {
        return None;
    }
    let red = models.get("red")?;
    let mount = 1. / m.ride_scale;
    Some(LandMount { key: key.clone(), speed: m.ride_speed / m.ride_scale, scale: mount, lift: mount * m.lift_m - red.lift_m, top: m.ride_top * mount })
}
/// The key of the model that draws a Pokemon in the form `wanted` (a Mega Evolution's key, `_shiny` after it for a shiny one) of the kind
/// `kind`: the form's own when the catalog holds it, else the form without the shiny suffix, else the kind's (an install made before the
/// forms, or one whose forms were not imported, draws the kind as it always has). Before the catalog is made every key is held.
pub(crate) fn drawn_key(wanted: &str, kind: &str) -> String {
    let Some(held) = HELD_KEYS.get() else { return wanted.to_owned() };
    if held.contains(wanted) {
        return wanted.to_owned();
    }
    let plain = wanted.strip_suffix(SHINY).unwrap_or(wanted);
    if held.contains(plain) { plain.to_owned() } else { kind.to_owned() }
}
/// The key of the kind whose number is `dex` among `models`: a Mega Evolution or a regional form carries its base kind's number
/// and is never the answer (the first of the kind's own entries by key when more than one holds it).
pub(crate) fn kind_of_dex_in(models: &HashMap<String, Model>, dex: u16) -> Option<String> {
    models.iter().filter(|(_, m)| m.dex == dex && dex > 0 && !m.form).map(|(k, _)| k.clone()).min()
}
/// The suffix of the key a form's shiny model is held under (`charizard_mega_x_shiny`): the manifest's `shiny_file` made a
/// model of its own, so a shiny Pokemon is drawn with its own textures by one more key and no other rule.
pub(crate) const SHINY: &str = firered_native_prototype::mega::SHINY;
/// A manifest entry's shiny model, if the import made one (`shiny_file`): the same model on the shiny file, never a kind's
/// number (it is not a kind) and never a form of anything.
pub(crate) fn shiny_model(entry: &serde_json::Value) -> Option<(String, Model)> {
    let file = entry["shiny_file"].as_str()?;
    let mut model = model_from_entry(entry);
    model.path = file.to_owned();
    model.dex = 0;
    model.form = false;
    Some((format!("{}{SHINY}", entry["key"].as_str()?), model))
}
/// A manifest entry of assets/models/slice-models.json as the catalog holds it: everything the importers wrote, with the
/// defaults of an import from before it.
pub(crate) fn model_from_entry(entry: &serde_json::Value) -> Model {
    let mut speeds = [0.; 3];
    for (i, v) in entry["clip_speed"].as_array().into_iter().flatten().take(3).enumerate() {
        speeds[i] = v.as_f64().unwrap_or(0.) as f32;
    }
    let seconds = |name: &str| entry["ride_s"][name].as_f64().filter(|s| s.is_finite() && *s > 0.).unwrap_or(0.) as f32;
    Model {
        path: entry["file"].as_str().unwrap().to_owned(),
        height: entry["height"].as_f64().unwrap_or(1.) as f32,
        moves: entry["moves"].as_str().unwrap_or("walk").to_owned(),
        roam_speed: entry["roam_speed"].as_f64().unwrap_or(1.5) as f32,
        dex: entry["dex"].as_u64().unwrap_or(0) as u16,
        form: entry["mega_of"].is_string() || entry["form_of"].is_string(),
        stride: stride_speeds(entry, speeds),
        plant: triple(&entry["plant_start_s"]),
        warp: clip_warps(&entry["clip_warp"]),
        idle_s: entry["idle_s"].as_f64().filter(|s| *s > 0.1).unwrap_or(1.4) as f32,
        float_m: entry["float_m"].as_f64().unwrap_or(0.) as f32,
        field_idle: entry["field_idle"].as_bool().unwrap_or(false),
        field_low_m: entry["field_low_m"].as_f64().unwrap_or(0.).max(0.) as f32,
        scale: entry["scale"].as_f64().filter(|s| *s > 0.).unwrap_or(1.) as f32,
        portrait_s: portrait_moment(entry),
        turn: turn_envelope(entry),
        throw_release: entry["throw_release"].as_f64().filter(|r| r.is_finite() && *r > 0.).map(|r| r as f32),
        attack_release: attack_release_of(entry),
        extent: entry["extent"].as_f64().filter(|e| e.is_finite() && *e > 0.).unwrap_or(0.) as f32,
        size: match triple(&entry["size_m"]) { [x, y, z] if x > 0. && y > 0. && z > 0. => Vec3::new(x, y, z), _ => Vec3::ZERO },
        rideable: entry["rideable"].as_bool().unwrap_or(false),
        bicycle: entry["bicycle"].as_bool().unwrap_or(false),
        ride_scale: entry["ride_scale"].as_f64().filter(|s| s.is_finite() && *s > 0.).unwrap_or(1.) as f32,
        ride_s: [seconds("RideIdle"), seconds("RideWalk")],
        ride_water: entry["ride_medium"].as_str() == Some("water"),
        ride_speed: entry["ride_speed"].as_f64().filter(|s| s.is_finite() && *s > 0.).unwrap_or(0.) as f32,
        ride_top: entry["ride_top_m"].as_f64().filter(|s| s.is_finite() && *s > 0.).unwrap_or(0.) as f32,
        lift_m: entry["lift_m"].as_f64().filter(|l| l.is_finite()).unwrap_or(0.) as f32,
    }
}
/// The manifest's `attacks`: where the first physical and the first special attack clip let the move go (seconds into the clip).
pub(crate) fn attack_release_of(entry: &serde_json::Value) -> [f32; 2] {
    let mut out = [0.; 2];
    let mut seen = [false; 2];
    for a in entry["attacks"].as_array().into_iter().flatten() {
        let i = usize::from(a["kind"].as_str() == Some("special"));
        if !seen[i] {
            seen[i] = true;
            out[i] = a["hit_s"].as_f64().filter(|s| s.is_finite() && *s > 0.).unwrap_or(0.) as f32;
        }
    }
    // A model with only one kind of attack clip plays it for both (the class clips fall back the same way).
    if out[0] == 0. {
        out[0] = out[1];
    }
    if out[1] == 0. {
        out[1] = out[0];
    }
    out
}
/// The manifest's `clip_warp`: [null, {dur, knots}, {dur, knots}] for Idle, Walk and Run; a clip without a usable curve plays as it is.
pub(crate) fn clip_warps(v: &serde_json::Value) -> [Option<firered_native_prototype::gait::Warp>; 3] {
    std::array::from_fn(|i| {
        let w = v.as_array()?.get(i)?;
        let knots: Vec<(f32, f32)> = w["knots"].as_array()?.iter().map(|k| Some((k.get(0)?.as_f64()? as f32, k.get(1)?.as_f64()? as f32))).collect::<Option<_>>()?;
        firered_native_prototype::gait::Warp::new(w["dur"].as_f64()? as f32, knots)
    })
}
/// Three numbers of a manifest entry's list (0 where missing or not a number).
pub(crate) fn triple(v: &serde_json::Value) -> [f32; 3] {
    let mut out = [0.; 3];
    for (i, x) in v.as_array().into_iter().flatten().take(3).enumerate() {
        out[i] = x.as_f64().map(|x| x as f32).filter(|x| x.is_finite() && *x > 0.).unwrap_or(0.);
    }
    out
}
/// The stride speeds of a manifest entry: the importer's measured ones (`stride_speed`), the recorded clip speeds where a
/// clip has none (a flier or a crawler has no planted foot; an older import has no measure).
pub(crate) fn stride_speeds(entry: &serde_json::Value, recorded: [f32; 3]) -> [f32; 3] {
    let measured = triple(&entry["stride_speed"]);
    std::array::from_fn(|i| if measured[i] > 0. { measured[i] } else { recorded[i] })
}
/// FT-9: the manifest's `turn_radius_m`, `turn_low_m`, `turn_high_m`, when all three are there and make a cylinder.
pub(crate) fn turn_envelope(entry: &serde_json::Value) -> Option<(f32, f32, f32)> {
    let get = |k: &str| entry[k].as_f64().map(|v| v as f32).filter(|v| v.is_finite());
    let (r, lo, hi) = (get("turn_radius_m")?, get("turn_low_m")?, get("turn_high_m")?);
    (r > 0. && hi > lo).then_some((r, lo, hi))
}
/// FT-8: the manifest's `portrait_s`, kept inside the Idle clip (0 when it is missing or not a usable number).
pub(crate) fn portrait_moment(entry: &serde_json::Value) -> f32 {
    let t = entry["portrait_s"].as_f64().unwrap_or(0.) as f32;
    let idle = entry["idle_s"].as_f64().unwrap_or(f64::MAX) as f32;
    if t.is_finite() && t > 0. { t.min(idle) } else { 0. }
}
pub(crate) fn preview_origin(index: usize) -> Vec3 {
    Vec3::new(2000. + index as f32 * 10., 0., 2000.)
}
pub(crate) fn scene_ready(
    event: On<SceneInstanceReady>,
    mut c: Commands,
    mut roots: Query<&mut Character>,
    children: Query<&Children>,
    catalog: Res<Catalog>,
    gltfs: Res<Assets<bevy::gltf::Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut players: Query<&mut AnimationPlayer>,
    mut kinds: ResMut<KindGraphs>,
    extras: Query<&bevy::gltf::GltfExtras>,
) {
    let Ok(mut root) = roots.get_mut(event.entity) else { return };
    root.ready = true;
    eprintln!("[slice-model] ready {}", root.key);
    // Battle models are on the main layer too, for the 3D battle stage.
    let layers = match root.role {
        Role::Battle(i) => RenderLayers::from_layers(&[0, i + 1]),
        Role::Sheet | Role::SheetField => RenderLayers::layer(super::super::model_sheet::LAYER),
        Role::Portrait(i) => RenderLayers::layer(super::super::portraits::LAYER_BASE + i),
        _ => RenderLayers::layer(0),
    };
    for child in children.iter_descendants(event.entity) {
        c.entity(child).insert(layers.clone());
        // Parts Let's Go shows only in special moves (the importer marks them, D-36) start hidden.
        if extras.get(child).is_ok_and(|x| x.value.contains("lg_hidden")) {
            c.entity(child).insert(Visibility::Hidden);
        }
    }
    let mode = idle_mode(root.role, &root.key, &catalog);
    root.animated = attach_clips(&mut c, event.entity, &root.key, mode, &children, &catalog, &gltfs, &mut graphs, &mut players, &mut kinds);
}

/// Which idle a model stands with: its battle one (0), a roaming Pokemon's field one (1, D-36), or a trainer's BattleIdle (2).
pub(crate) fn idle_mode(role: Role, key: &str, catalog: &Catalog) -> u8 {
    if matches!(role, Role::Trainer(_)) {
        2
    } else {
        u8::from(matches!(role, Role::Wild(_) | Role::SheetField | Role::Follower) && catalog.0.get(key).is_some_and(|m| m.field_idle))
    }
}

/// One animation graph per kind and idle (battle, field or trainer's), shared by every model of it.
#[derive(Resource, Default)]
pub(crate) struct KindGraphs(pub(crate) HashMap<(String, u8), (Handle<AnimationGraph>, [AnimationNodeIndex; 13], Vec<(String, AnimationNodeIndex)>)>);

/// Gives the model's animation player its clips (Idle, Walk, Run, Attack, Hurt, Faint) and starts Idle.
/// `field`: a roaming Pokemon idles with Let's Go's field idle when the importer chose it (D-36): fliers
/// and floaters (Pidgey, Dragonair, Kadabra...) hover in it at the height they walk at, where the battle
/// idle stands them on the ground, so they no longer land each time they stop.
/// False while the model file's clip list is not loaded yet: its scene can be ready first (small
/// models: Metapod, Magnemite, Voltorb...), and those then stood still in their bind pose for good,
/// sitting on the ground instead of floating (look report). `late_clips` retries those.
#[allow(clippy::too_many_arguments)]
pub(crate) fn attach_clips(
    c: &mut Commands,
    owner: Entity,
    key: &str,
    mode: u8,
    children: &Query<&Children>,
    catalog: &Catalog,
    gltfs: &Assets<bevy::gltf::Gltf>,
    graphs: &mut Assets<AnimationGraph>,
    players: &mut Query<&mut AnimationPlayer>,
    kinds: &mut KindGraphs,
) -> bool {
    let Some(gltf) = gltfs.get(&catalog.gltf(key)) else { return false };
    let wanted = (key.to_owned(), mode);
    let shared = match kinds.0.get(&wanted).filter(|(h, _, _)| graphs.contains(h.id())) {
        Some(found) => Some(found.clone()),
        None => gltf.named_animations.get("Idle").cloned().map(|battle_idle| {
            let idle = match mode {
                1 => gltf.named_animations.get("FieldIdle").cloned().unwrap_or(battle_idle),
                2 => gltf.named_animations.get("BattleIdle").cloned().unwrap_or(battle_idle),
                _ => battle_idle,
            };
            // A model without a walking clip (moves "hop") uses its idle clip for walking and running.
            let walk = gltf.named_animations.get("Walk").cloned().unwrap_or_else(|| idle.clone());
            let run = gltf.named_animations.get("Run").cloned().unwrap_or_else(|| walk.clone());
            let base = vec![idle, walk, run];
            // WS-3: a pack without its physical clip plays its special one, and the other way round, then its idle.
            let named = |name: &str| gltf.named_animations.get(name).cloned();
            let physical = named("Attack").or_else(|| named("Special")).unwrap_or_else(|| base[0].clone());
            let special = named("Special").or_else(|| named("Attack")).unwrap_or_else(|| base[0].clone());
            let extra: Vec<_> = vec![
                physical,
                named("Hurt").unwrap_or_else(|| base[0].clone()),
                named("Faint").unwrap_or_else(|| base[0].clone()),
                special,
                // A person's throw and defeat (a pack without them stands in its idle).
                named("Throw").unwrap_or_else(|| base[0].clone()),
                named("LoseStart").unwrap_or_else(|| base[0].clone()),
                named("Lose").or_else(|| named("LoseStart")).unwrap_or_else(|| base[0].clone()),
                named("BattlePose").unwrap_or_else(|| base[0].clone()),
                named("Talk").unwrap_or_else(|| base[0].clone()),
                named("Bow").unwrap_or_else(|| base[0].clone()),
            ];
            // The riding motions (RD-6) follow the twelve, each under its own name.
            let mut ride: Vec<String> = gltf.named_animations.keys().filter(|n| n.starts_with("Ride")).map(|n| n.to_string()).collect();
            ride.sort();
            let riding: Vec<_> = ride.iter().filter_map(|n| gltf.named_animations.get(n.as_str()).cloned()).collect();
            let (graph, indices) = AnimationGraph::from_clips(base.into_iter().chain(extra).chain(riding));
            let named: Vec<(String, AnimationNodeIndex)> = ride.into_iter().enumerate().map(|(i, n)| (n, indices[MOTIONS.len() + i])).collect();
            let made = (graphs.add(graph), std::array::from_fn(|i| indices[i]), named);
            kinds.0.insert(wanted.clone(), made.clone());
            made
        }),
    };
    let Some((graph, clips, named)) = shared else { return true };
    for child in children.iter_descendants(owner) {
        if let Ok(mut player) = players.get_mut(child) {
            let mut transitions = AnimationTransitions::new();
            transitions.play(&mut player, clips[0], Duration::ZERO).repeat();
            c.entity(child).insert((AnimationGraphHandle(graph.clone()), transitions, Playback { owner, clips, current: 0, named: named.clone(), riding: None, phase: 0. }));
        }
    }
    true
}

/// Models whose scene was ready before their clip list: attach the clips once it is loaded.
pub(crate) fn late_clips(
    mut c: Commands,
    mut roots: Query<(Entity, &mut Character)>,
    children: Query<&Children>,
    catalog: Res<Catalog>,
    gltfs: Res<Assets<bevy::gltf::Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut players: Query<&mut AnimationPlayer>,
    mut kinds: ResMut<KindGraphs>,
) {
    for (e, mut root) in &mut roots {
        if root.ready && !root.animated {
            let mode = idle_mode(root.role, &root.key, &catalog);
            root.animated = attach_clips(&mut c, e, &root.key, mode, &children, &catalog, &gltfs, &mut graphs, &mut players, &mut kinds);
        }
    }
}
pub(crate) fn update(
    mut c: Commands,
    s: Res<Simulation>, p: Res<Preferences>, time: Res<Time>,
    field: Res<field_screen::Field>, battle: Res<battle_screen::Screen>, catalog: Res<Catalog>,
    mut roots: Query<(Entity, &mut Character, &mut Transform, &mut Visibility, Option<&Thing>)>,
    mut playback: Query<(&mut AnimationPlayer, &mut AnimationTransitions, &mut Playback)>,
    preview: Res<AnimationPreview>,
    mut cameras: Query<&mut Camera, With<PreviewCamera>>,
    shift: Res<presentation::WorldShift>,
    scenery: Res<Scenery>,
    stages: Res<battle_stage::Stages>,
    (roamers, mut director, team, close, replay, lift, follow, held): (Res<roaming::Roamers>, ResMut<super::super::battle_director::Director>, Res<super::super::team_screen::Team>, Res<presentation::CameraClose>, Res<smoke::Replay>, Res<super::super::escape_scene::PlayerLift>, Res<super::super::follow_field::Follow>, Query<(), With<presentation::AheadPerson>>),
    mut cue: Local<BattleCue>,
) {
    let stage = battle_stage::enabled(&p, &stages);
    // What the director has asked the stage for since the last frame (W-1): its events are the only thing the stage
    // reacts to; no HP number and no line's text is read here.
    let directed = battle.active && director.directing();
    let mut ask: Option<battle_director::Act> = None;
    if !battle.active {
        cue.serial = 0;
    } else if directed && director.player.act_serial != cue.serial {
        cue.serial = director.player.act_serial;
        director.player.taken = cue.serial;
        ask = director.player.act.clone();
    }
    let now = time.elapsed_secs();
    let mut acting = false;
    // The settings panel or the Team screen is open: the world stands still (D-40).
    let still = p.menu || team.open;
    // The game's own seconds for each of the clock's: the game speed setting, and a scripted replay's one tick per frame.
    let game_speed = if replay.enabled { 1. / (firered_native_prototype::TICK_HZ as f32 * time.delta_secs().max(0.001)) } else { f32::from(p.game_speed) };
    // The person a script is speaking for, while the page they say is printing (talk.rs).
    let speaking = s.game.dialogue.as_ref().and_then(|(_, pages, i)| pages.get(*i)).map(|page| (field.spoken_to(), page.as_str()));
    let talking = cue.talk.advance(time.delta_secs() * game_speed, speaking, firered_native_prototype::talk::MID);
    for mut camera in &mut cameras {
        camera.is_active = battle.active && p.pokemon_models && !p.menu && !stage;
    }
    let mut trainers = [false; 3];
    let mut previews = [false; 4];
    // Where this battle's Pokemon and people stand (a double battle's four and three).
    let layout = battle_stage::Layout::of(&battle);
    // The model of the person a trainer's battle is with (the one the field draws, else its class's), if the player has it.
    let foe_trainer: Option<&str> = foe_trainer_key(&catalog, &battle.foe_specs());
    // A double battle's second foe person (the other person on the map of the same trainer), if the player has its model.
    let foe_trainer2: Option<&str> = foe_trainer_key(&catalog, &battle.foe2_specs());
    // The player's own trainer on the stage: RED, or in the old man's lesson the old man (never RED).
    let own_trainer: Option<&str> = match &battle.demo {
        Some(lesson) => lesson.man,
        None => Some("red").filter(|_| p.red_model),
    };
    for (entity, mut root, mut transform, mut visibility, thing) in &mut roots {
        if shift.is_changed() && matches!(root.role, Role::Player) {
            root.previous = root.previous.map(|v| v + shift.0);
            transform.translation += shift.0;
        }
        let enabled = match root.role {
            Role::Player => {
                let yaw = if s.free_active && !s.game.script_locked { s.free.yaw }
                    else { (s.game.facing.0 as f32).atan2(s.game.facing.1 as f32) };
                // Lifted off the ground while the ESCAPE ROPE's effect has him up (escape_scene.rs); the camera stays where he was.
                transform.translation = s.displayed + Vec3::Y * (0.025 + lift.0);
                // Turn towards the heading over a few frames instead of snapping.
                let goal = Quat::from_rotation_y(yaw);
                transform.rotation = if root.previous.is_none() { goal }
                    else { transform.rotation.slerp(goal, 1. - (-16. * time.delta_secs()).exp()) };
                // Not drawn while the camera is pushed right up to him (presentation (MIN_BOOM: it never is)).
                p.red_model && !close.0 && !(battle.active && battle_stage::world_battle())
            }
            Role::FieldMove => {
                let Some(fx) = field.fx.as_ref() else {
                    c.entity(entity).despawn();
                    continue;
                };
                let pose = firered_native_prototype::field_move::pose(fx.frames);
                // Beside RED, to the left of the way he faces, a step ahead; turned to the cell it works on.
                let face = Vec3::new(s.game.facing.0 as f32, 0., s.game.facing.1 as f32);
                let side = Vec3::new(face.z, 0., -face.x);
                let at = s.displayed + side * 0.9 + face * 0.4;
                let target = Vec3::new(fx.target.0 as f32, at.y, fx.target.1 as f32);
                transform.translation = at + Vec3::Y * 0.025;
                transform.rotation = Quat::from_rotation_y((target.x - at.x).atan2(target.z - at.z));
                // FLY: under RED as the bird that carries him, up and away and back down at the landing; the Pokemon's own walking
                // clip plays while it rises (the imported motions hold no flying clip), so its model is what rises.
                if let Some(h) = fx.bird {
                    transform.translation = s.displayed + Vec3::Y * (0.025 + h);
                    transform.rotation = Quat::from_rotation_y(face.x.atan2(face.z));
                    root.action = Some((1, now + 1.));
                }
                transform.scale = Vec3::splat(pose.scale.max(0.001) * catalog.0.get(&root.key).map_or(1., |m| m.scale));
                if pose.attack && !root.attacked && root.ready {
                    root.attacked = true;
                    root.action = Some((3, now + ATTACK_LIMIT_SECS));
                    root.acting = true;
                }
                p.pokemon_models && !battle.active
            }
            Role::Npc(id) => {
                // Every person is drawn where its own movement or a script has it (PA-5: MAP SCENES no
                // longer decides whether people move).
                if id != 0 && !field.actors.map.is_empty() {
                    if let Some((at, facing)) = field.actors.displayed(id) {
                        // A Pokemon FireRed places in the world never reaches into a solid cell (SLOWBRO's tail into Cerulean's house):
                        // it is turned and nudged within its cell by `settle`, standing still on a cell of the map the player is on.
                        let (at, facing) = match thing.filter(|t| t.pokemon).and_then(|_| firered_native_prototype::people_models::table().foot_of_key(&root.key)) {
                            Some(foot) if (at[0] - at[0].round()).abs() < 0.01 && (at[1] - at[1].round()).abs() < 0.01 => {
                                let r = firered_native_prototype::people_models::settle_in(s.world.map(&s.game.map), foot, firered_native_prototype::Cell(at[0].round() as i32, at[1].round() as i32), facing);
                                ([at[0] + r.shift.0, at[1] + r.shift.1], firered_native_prototype::Cell(r.facing.0, r.facing.1))
                            }
                            _ => (at, facing),
                        };
                        transform.translation = Vec3::new(at[0], thing.map_or(0.025, |t| firered_native_prototype::rooms::thing_lift(t.rest)) + scenery.ground(p.letsgo_scenery, &s.game.map, at[0], at[1]) + thing.map_or(0., |t| t.rest), at[1]);
                        // A turn where FireRed snaps (PA-5), over about the player's own turning time.
                        let goal = Quat::from_rotation_y((facing.0 as f32).atan2(facing.1 as f32));
                        // Last frame's lean of a wave is taken off before the turn is blended, so it does not pile up.
                        let leaned = Quat::from_rotation_z(-field.actors.wave_pose(id, now - time.delta_secs()).roll);
                        transform.rotation = if root.previous.is_none() { goal }
                            else { (transform.rotation * leaned).slerp(goal, 1. - (-16. * time.delta_secs()).exp()) };
                        // A person who wants a rematch waves (the VS SEEKER's, vs_seeker.rs pose): lifted and leaning as his kind of wave goes.
                        let wave = field.actors.wave_pose(id, now);
                        transform.translation.y += wave.lift;
                        transform.rotation *= Quat::from_rotation_z(wave.roll);
                    } else {
                        *visibility = Visibility::Hidden;
                        root.previous = None;
                        root.motion = 0;
                        root.mover = Default::default();
                        continue;
                    }
                }
                let mut shown = match thing {
                    Some(t) if t.pokemon => p.pokemon_models,
                    Some(_) => true,
                    None => p.trainer_models,
                };
                // A battle on the world draws the foe's person as its own (the stage's person stands where the strip puts it): the one
                // the field draws is not drawn twice.
                shown &= !(battle.active && battle_stage::world_battle() && battle.trainer_graphics.is_some() && field.selected_person() == id);
                // A tree being cut (MOVEMENT_ACTION_CUT_TREE): it splits and falls over the animation's frames, then blinks away.
                if let Some(f) = field.actors.cut_frames(id) {
                    let split = (f as f32 / firered_native_prototype::actors::CUT_TREE_ANIMATION as f32).min(1.);
                    let base = catalog.0.get(&root.key).map_or(1., |m| m.scale);
                    transform.scale = Vec3::new(base * (1. - 0.4 * split), base * (1. - 0.6 * split), base * (1. - 0.4 * split));
                    shown &= f < firered_native_prototype::actors::CUT_TREE_ANIMATION || f % 2 == 0;
                }
                // A boulder sinking into a hole (HandleBoulderFallThroughHole, which FireRed does as a plain removal): it shrinks into the
                // hole over the fall's frames, narrowing a little faster than it sinks.
                if let Some(p) = field.actors.fall_progress(id) {
                    let base = catalog.0.get(&root.key).map_or(1., |m| m.scale);
                    transform.scale = Vec3::new(base * (1. - 0.9 * p), base * (1. - 0.7 * p), base * (1. - 0.9 * p));
                }
                shown
            }
            Role::Wild(id) => {
                let Some((at, r)) = roamers.drawn(id) else {
                    c.entity(entity).despawn();
                    continue;
                };
                // A kind with no walking clip hops from tile to tile on its idle animation.
                let hop = if r.moving() && matches!(r.movement, firered_native_prototype::roam::Movement::Hop(_)) {
                    (r.progress.clamp(0., 1.) * std::f32::consts::PI).sin() * 0.18
                } else {
                    0.
                };
                transform.translation = Vec3::new(at[0], 0.025 + hop + scenery.ground(p.letsgo_scenery, &s.game.map, at[0], at[1]), at[1]);
                let goal = Quat::from_rotation_y((r.facing.0 as f32).atan2(r.facing.1 as f32));
                transform.rotation = transform.rotation.slerp(goal, 1. - (-12. * time.delta_secs()).exp());
                // SZ-3: larger or smaller by its height scalar (average: exactly X57's size).
                transform.scale = Vec3::splat(r.scale().max(0.001) * firered_native_prototype::size::factor(roamers.size_of(id)));
                p.pokemon_models && !battle.active
            }
            Role::Follower => {
                // Where the trail of the player's way has it, turned the way it walks; a kind that hops (no walking clip) lifts at the
                // middle of each tile, as the wandering ones do. Not drawn while put away (the table in follower.rs), in a battle or
                // when the Pokemon models are off.
                let drawn = follow.drawn.filter(|_| follow.key.as_deref() == Some(root.key.as_str()));
                let Some(d) = drawn else {
                    *visibility = Visibility::Hidden;
                    root.previous = None;
                    root.motion = 0;
                    root.mover = Default::default();
                    continue;
                };
                let hop = match catalog.movement(&root.key) {
                    Some(firered_native_prototype::roam::Movement::Walk(_)) => 0.,
                    _ if d.moving => (d.gone.fract() * std::f32::consts::PI).sin() * firered_native_prototype::follower::HOP,
                    _ => 0.,
                };
                transform.translation = Vec3::new(d.at[0], 0.025 + hop + d.lift + scenery.ground(p.letsgo_scenery, &s.game.map, d.at[0], d.at[1]), d.at[1]);
                let goal = Quat::from_rotation_y(d.face[0].atan2(d.face[1]));
                transform.rotation = if root.previous.is_none() { goal } else { transform.rotation.slerp(goal, 1. - (-12. * time.delta_secs()).exp()) };
                transform.scale = Vec3::splat(catalog.0.get(&root.key).map_or(1., |m| m.scale) * d.pop);
                // D-589: the follower is the one doing the move: the same model steps up beside him, works on the cell and goes back to
                // following, no second model (the scene's own is not spawned for it).
                match field.fx.as_ref().filter(|fx| follow.slot == Some(fx.slot) && !battle.active) {
                    Some(fx) => {
                        let pose = firered_native_prototype::field_move::pose(fx.frames);
                        let face = Vec3::new(s.game.facing.0 as f32, 0., s.game.facing.1 as f32);
                        let side = Vec3::new(face.z, 0., -face.x);
                        let at = s.displayed + side * 0.9 + face * 0.4;
                        let target = Vec3::new(fx.target.0 as f32, at.y, fx.target.1 as f32);
                        transform.translation = at + Vec3::Y * 0.025;
                        transform.rotation = Quat::from_rotation_y((target.x - at.x).atan2(target.z - at.z));
                        if let Some(h) = fx.bird {
                            transform.translation = s.displayed + Vec3::Y * (0.025 + h);
                            transform.rotation = Quat::from_rotation_y(face.x.atan2(face.z));
                            root.action = Some((1, now + 1.));
                        }
                        transform.scale = Vec3::splat(pose.scale.max(0.001) * catalog.0.get(&root.key).map_or(1., |m| m.scale));
                        if pose.attack && !root.attacked && root.ready {
                            root.attacked = true;
                            root.action = Some((3, now + ATTACK_LIMIT_SECS));
                            root.acting = true;
                        }
                    }
                    None => root.attacked = false,
                }
                true
            }
            Role::Battle(i) => {
                // The Pokemon the director shows on this side (a switch changes it where the ball opens, not before), by
                // its kind, never the name shown: a nicknamed Pokémon (SKY) has its kind's model.
                // (A double battle's second pair is gone with it: a single battle after it has two battlers.)
                if i >= battle.battle.mons.len() {
                    c.entity(entity).despawn();
                    continue;
                }
                let key = director.player.kind_on(i, directed, &battle.battle);
                if root.key != key {
                    c.entity(entity).despawn();
                    continue;
                }
                previews[i] = true;
                match &ask {
                    Some(battle_director::Act::Attack { side, class, at_self, move_id }) if *side == i => {
                        // The clip by the move's class (WS-3): physical, special, a status move on itself or at the other
                        // side special; a pack without one falls back (attach_clips).
                        let class_clip = match class {
                            AttackClass::Physical => 3,
                            AttackClass::Special | AttackClass::Status => 6,
                        };
                        let clip = attack_clip(move_id, class_clip);
                        let _ = at_self;
                        // Its whole clip: it ends by itself (`finished` below), or at this limit.
                        root.action = Some((clip, now + ATTACK_LIMIT_SECS));
                        root.acting = true;
                    }
                    Some(battle_director::Act::Hit { side }) if *side == i => {
                        root.action = Some((4, now + HURT_SECS));
                        root.acting = true;
                        root.hit_at = Some(now);
                    }
                    Some(battle_director::Act::Faint { side }) if *side == i => {
                        root.action = Some((5, f32::MAX));
                        root.acting = true;
                    }
                    _ => {}
                }
                if directed && director.player.gone[i] && !root.acting {
                    root.action = None;
                }
                // A new Pokemon on this side stands up again.
                if !director.player.gone[i] && root.action.is_some_and(|(m, _)| m == 5) && !root.acting {
                    root.action = None;
                }
                acting |= root.acting;
                if stage {
                    // On the stage: real clips only, facing the other side.
                    let pose = if directed { director.player.mon_pose[i] } else { firered_native_prototype::move_tasks::Pose::REST };
                    transform.translation = layout.battler(i) + if directed { director.player.body[i] + layout.frame.dir(Vec3::Z * director.player.lunge[i]) } else { Vec3::ZERO } + Vec3::from(pose.offset);
                    // The target's answer to a hit (MO-8): its turn and lean on top of the screen tasks' own.
                    let answer = if directed { director.player.answer[i] } else { firered_native_prototype::move_tasks::Pose::REST };
                    transform.rotation = battle_stage::facing(i) * Quat::from_rotation_y(pose.yaw + answer.yaw) * Quat::from_rotation_z(pose.roll + answer.roll);
                    // Inside the ball during a catch (W3), it shrinks away.
                    let inside = if directed { director.player.inside[i] } else { 0. };
                    let gone: f32 = if directed && director.player.gone[i] { 0. } else { 1. };
                    // Pinched narrow while the SILPH SCOPE's transform runs (battle_director Beat::Unveil).
                    let width = if directed { (1. - director.player.squeezed[i]).max(0.02) } else { 1. };
                    // SZ-3: its height scalar's factor (average: 1), the wild foe's as the spawner made it.
                    let size = firered_native_prototype::size::factor(battle.battle.mons[i].size);
                    transform.scale = Vec3::splat(grow(&mut root, time.elapsed_secs()) * (1. - inside).max(0.001) * gone.max(0.001) * size) * Vec3::new(width, 1., 1.) * Vec3::from(pose.scale) * Vec3::from(answer.scale);
                } else {
                    // Flat panel previews: a small planted idle sway.
                    let phase = if p.character_animation && !p.menu { time.elapsed_secs() } else { 0. };
                    transform.translation = preview_origin(i);
                    transform.rotation = Quat::from_rotation_y(-0.25 + (phase * 1.8).sin() * 0.025);
                    transform.scale = Vec3::new(1., 1. + (phase * 2.).sin() * 0.006, 1.);
                }
                battle.active && p.pokemon_models && !(directed && director.player.gone[i] && !root.acting) && !(directed && director.player.mon_pose[i].visible < 0.5)
            }
            // The look report places and turns it itself; warming and probe draws stay where they were put.
            Role::Sheet | Role::SheetField | Role::Warm | Role::Shown | Role::Portrait(_) | Role::Mount => true,
            Role::Trainer(side) => {
                // RED stands behind the player's Pokemon; the person the battle is with behind the foe's, from the battle's
                // opening to its end (a wild battle has none: no key); a double's second foe person behind the foe's right one.
                let wanted = match side {
                    0 => own_trainer,
                    1 => foe_trainer.filter(|_| p.trainer_models),
                    _ => foe_trainer2.filter(|_| p.trainer_models && battle.battle.double),
                };
                if !(battle.active && stage) || wanted != Some(root.key.as_str()) {
                    c.entity(entity).despawn();
                    continue;
                }
                trainers[side] = true;
                transform.translation = layout.person(side);
                transform.rotation = battle_stage::person_facing(side);
                if directed {
                    // Each send-out is a throw: the Throw clip plays once (a model without one stands as it is). The
                    // foe's trainer slumps when its defeat line is reached.
                    let serial = director.player.throw_serial[side];
                    if serial != root.throw_seen {
                        if director.player.throw_t[side].is_none() {
                            // That send-out is over: there is nothing left to throw.
                            root.throw_seen = serial;
                        } else if root.ready {
                            // Seen once it has really started on a model that is there (one still loading throws when it
                            // is, posed at the send-out's own moment).
                            root.throw_seen = serial;
                            if catalog.throw_release(&root.key).is_some() {
                                root.action = Some((THROW, f32::MAX));
                            }
                        }
                    }
                    // The foe's trainer stands in its pose from the wipe until its throw begins (the throw sets its own clip).
                    if side >= 1 {
                        let posing = director.player.pose;
                        if posing && root.action.is_none() {
                            root.action = Some((POSE, f32::MAX));
                        } else if !posing && matches!(root.action, Some((POSE, _))) {
                            root.action = None;
                        }
                    }
                    if side >= 1 && director.player.beaten && !root.beaten_shown {
                        root.beaten_shown = true;
                        root.action = Some((LOSE_START, f32::MAX));
                    }
                }
                true
            }
        };
        // (a person made ahead of a border stays hidden until the crossing: `presentation::AheadPerson`)
        // FireRed's hit blink (DoHitAnimBlinkSpriteEffect): hidden and shown every 4 frames for 32, from the frame of the hit sound.
        let blinking = root.hit_at.is_some_and(|at| {
            let frames = ((now - at).max(0.) * 60. * game_speed) as u32;
            frames < battle_director::HIT_BLINK_FRAMES && battle_director::hit_blink_hidden(frames)
        });
        if root.hit_at.is_some_and(|at| ((now - at).max(0.) * 60. * game_speed) as u32 >= battle_director::HIT_BLINK_FRAMES) {
            root.hit_at = None;
        }
        *visibility = if enabled && root.ready && !held.contains(entity) && !blinking { Visibility::Inherited } else { Visibility::Hidden };
        let distance = root.previous.map_or(0., |at| {
            let delta = transform.translation - at;
            Vec2::new(delta.x, delta.z).length()
        });
        root.previous = Some(transform.translation);
        // One clip for one movement (BL-3183, gait.rs): whether the model is going by the game's own movement, and the
        // pace of that movement (FireRed's step, the player's own state, a roaming Pokemon's speed), never a speed
        // measured from the drawn position.
        let walking = distance > 0.00001 && distance <= 0.5;
        let (going, pace) = match root.role {
            Role::Player => {
                let grid = s.game.motion.as_ref().filter(|m| m.from != m.to).map(|m| firered_native_prototype::gait::step_pace(
                    ((m.to.0 - m.from.0) as f32).hypot((m.to.1 - m.from.1) as f32), u16::from(m.duration)));
                if s.free_active && !s.game.script_locked {
                    (s.free.moving, grid.or(Some(s.free.pace)))
                } else if grid.is_some() {
                    (true, grid)
                } else {
                    (s.game.script_locked && walking, field.actors.player_pace())
                }
            }
            Role::Npc(id) => (walking, field.actors.pace(id)),
            Role::FieldMove => (false, None),
            Role::Wild(id) => match roamers.state.get(id) {
                Some(r) if r.moving() => match r.movement {
                    firered_native_prototype::roam::Movement::Walk(v) => (true, Some(v)),
                    _ => (false, None),
                },
                _ => (false, None),
            },
            // Its walking clip plays while the trail moves, at the player's own pace; a kind with no walking clip hops on its idle.
            Role::Follower => match catalog.movement(&root.key) {
                Some(firered_native_prototype::roam::Movement::Walk(_)) | None => (follow.drawn.is_some_and(|d| d.moving), follow.pace),
                Some(_) => (false, None),
            },
            Role::Battle(_) | Role::Trainer(_) | Role::Sheet | Role::SheetField | Role::Warm | Role::Shown | Role::Portrait(_) | Role::Mount => (false, None),
        };
        let moving = going && enabled && p.character_animation && !still && !battle.active;
        let stride = catalog.0.get(&root.key).map_or([0.; 3], |m| m.stride);
        let mut mover = std::mem::take(&mut root.mover);
        mover.advance(time.delta_secs() * game_speed, moving, pace.map(|v| v * game_speed), stride);
        root.motion = mover.clip;
        root.rate = mover.rate;
        root.mover = mover;
        // Riding (R6): RED plays his rider motion for the mount, raised to sit on it (the mount follows him, ride_mount).
        if matches!(root.role, Role::Player) {
            match firered_native_prototype::riding::rider_shown(true, battle.active).then(|| catalog.carrier(&s.game)).flatten() {
                Some((species, r)) => {
                    let (lift, native) = (r.lift, r.speed);
                    let walking = root.motion != 0;
                    root.ride = Some((format!("Ride{:04}{}", species, if walking { "Walk" } else { "Idle" }), None));
                    root.ride_rate = if walking { (pace.map_or(1., |v| v * game_speed) / native.max(0.1)).clamp(0.3, 4.) } else { 1. };
                    root.rider_lift = lift;
                    // FL-1, FL-7: a flyer ridden flies a metre up, and higher in the sky (flight.rs).
                    transform.translation.y += lift + firered_native_prototype::flight::lift_m(&s.game);
                }
                None => {
                    root.ride = None;
                    root.rider_lift = 0.;
                }
            }
        }
        // A person standing while their line prints plays their talking move (a pack with none stands, attach_clips).
        // (Only a person: a thing or a Pokemon placed as an object never gestures, whatever clips its model has.)
        if matches!(root.role, Role::Npc(id) if talking == Some(id)) && thing.is_none() && root.motion == 0 && enabled && p.character_animation && !still && !battle.active {
            root.motion = TALK;
        }
        // A person bows (the Bow clip, once) for each bow a script's movement made them take: the action 0x5b of FireRed's movement
        // scripts, for anyone, not the nurse alone. The nurse's own Movement_Bow is also counted when no actors are loaded.
        if let Role::Npc(id) = root.role {
            let total = field.actors.bows_of(id);
            if total > root.bows_seen {
                root.bows_seen = total;
                if thing.is_none() && enabled && p.character_animation && !still && !battle.active {
                    root.action = Some((BOW, time.elapsed_secs() + f32::from(firered_native_prototype::actors::BOW_FRAMES) / (60. * game_speed.max(0.01))));
                }
            }
        }
        if let Some((clip, until)) = root.action {
            if time.elapsed_secs() < until && p.character_animation { root.motion = clip; } else { root.action = None; root.acting = false; }
        }
        if matches!(root.role, Role::Player) && p.character_animation && !p.menu {
            if let Some(motion) = preview.0 { root.motion = motion; }
        }
    }
    // A field move's scene (field_move.rs): its Pokemon's model comes in when the scene starts and goes when it is over.
    if let Some(fx) = field.fx.as_ref().filter(|fx| p.pokemon_models && !battle.active && (follow.slot != Some(fx.slot) || follow.drawn.is_none())) {
        if !roots.iter().any(|(_, r, _, _, _)| matches!(r.role, Role::FieldMove)) {
            if let Some(key) = catalog.kind_of_dex(fx.species) {
                spawn(&mut c, &catalog, &key, Role::FieldMove, s.displayed);
            }
        }
    }
    if let Some(key) = own_trainer.filter(|k| battle.active && stage && !trainers[0] && catalog.0.contains_key(*k)) {
        spawn(&mut c, &catalog, key, Role::Trainer(0), layout.person(0));
    }
    if let Some(key) = foe_trainer.filter(|_| battle.active && stage && p.trainer_models && !trainers[1]) {
        spawn(&mut c, &catalog, key, Role::Trainer(1), layout.person(1));
    }
    if let Some(key) = foe_trainer2.filter(|_| battle.active && stage && p.trainer_models && battle.battle.double && !trainers[2]) {
        spawn(&mut c, &catalog, key, Role::Trainer(2), layout.person(2));
    }
    if battle.active && p.pokemon_models {
        for (i, present) in previews.into_iter().enumerate().take(battle.battle.mons.len()) {
            let key = director.player.kind_on(i, directed, &battle.battle);
            if !present && catalog.0.contains_key(&key) {
                spawn(&mut c, &catalog, &key, Role::Battle(i), preview_origin(i));
            }
        }
    }
    // The director's beat waits while a clip it asked for is still playing.
    if directed {
        director.player.acting = acting;
    }
    let mut finished = Vec::new();
    for (mut player, mut transitions, mut playback) in &mut playback {
        let Ok((_, root, _, _, _)) = roots.get(playback.owner) else { continue };
        // The ride sheet's motion (R5): a named riding clip, held at a moment or playing, instead of the usual clips.
        if let Some((name, at)) = root.ride.clone() {
            if let Some(&(_, node)) = playback.named.iter().find(|(n, _)| *n == name) {
                if playback.riding.as_deref() != Some(name.as_str()) {
                    transitions.play(&mut player, node, Duration::ZERO).repeat();
                    playback.riding = Some(name);
                }
                if let Some(t) = at {
                    if let Some(active) = player.animation_mut(node) { active.seek_to(t); }
                    player.pause_all();
                } else {
                    // Riding in the field: at the pace of the move, and still where the world stands still.
                    if let Some(active) = player.animation_mut(node) { active.set_speed(root.ride_rate); }
                    if !p.character_animation || still || (battle.active && !matches!(root.role, Role::Battle(_) | Role::Trainer(_))) {
                        player.pause_all();
                    } else {
                        player.resume_all();
                    }
                }
            }
            continue;
        }
        // An attack clip that has played to its end hands back to the idle.
        let over = || player.animation(playback.clips[playback.current]).is_some_and(|a| a.is_finished());
        if root.acting && matches!(playback.current, 3..=6) && root.motion == playback.current && over() {
            finished.push(playback.owner);
        }
        // A trainer's throw and the start of its defeat play once; the throw is posed at the director's own moment of the
        // send-out while it plays, so the hand and the ball agree at any speed, and plays on by itself after it.
        if matches!(playback.current, THROW | LOSE_START | BOW) && root.motion == playback.current && over() {
            finished.push(playback.owner);
        }
        // A pack with no talking move has its Idle in that place: it keeps standing.
        let want = if root.motion == TALK && playback.clips[TALK] == playback.clips[0] { 0 } else { root.motion };
        if want != playback.current {
            // From standing into a walk over about 0.12 s, back to standing over about 0.15 s (BL-3183); the walk starts at
            // a moment a foot has just been planted.
            let field_clips = playback.current < 3 && want < 3;
            let duration = if !p.character_animation { Duration::ZERO }
                else if field_clips && want == 0 { Duration::from_millis(150) }
                else if field_clips { Duration::from_millis(120) }
                else { Duration::from_millis(140) };
            let active = transitions.play(&mut player, playback.clips[want], duration);
            if want < 3 || want == LOSE || want == POSE || want == TALK { active.repeat(); }
            if (1..=2).contains(&want) && root.action.is_none() {
                active.seek_to(catalog.0.get(&root.key).map_or(0., |m| m.plant[want]));
                playback.phase = catalog.0.get(&root.key).and_then(|m| m.warp[want].as_ref().map(|w| w.phase_of(m.plant[want] / w.dur))).unwrap_or(0.);
            }
            playback.current = want;
            eprintln!("[slice-model] {} {}", root.key, MOTIONS[want]);
        }
        // The rate of a walk or run is the movement's pace over the clip's stride speed (gait.rs), so a planted foot stands.
        let rate = if (1..=2).contains(&playback.current) && root.motion == playback.current && root.action.is_none() { root.rate } else { 1. };
        if let Some(active) = player.animation_mut(playback.clips[playback.current]) { active.set_speed(rate); }
        // A clip that slides as it is plays through its curve: the cycle goes round at the rate, the clip is shown where the curve says.
        let warp = catalog.0.get(&root.key).and_then(|m| m.warp.get(playback.current)).and_then(|w| w.as_ref());
        if let (Some(w), true) = (warp, (1..=2).contains(&playback.current) && root.motion == playback.current && root.action.is_none()) {
            let moving = p.character_animation && !still && !(battle.active && !matches!(root.role, Role::Battle(_) | Role::Trainer(_)));
            if moving {
                playback.phase = w.advance(playback.phase, rate, time.delta_secs() * game_speed);
            }
            if let Some(active) = player.animation_mut(playback.clips[playback.current]) {
                active.set_speed(0.);
                active.seek_to(w.clip_fraction(playback.phase) * w.dur);
            }
        }
        // The bow is posed at the frame of FireRed's own bow (8 down, 32 held, 8 up), by the time the movement has left.
        if let (BOW, Some((BOW, until))) = (playback.current, root.action) {
            let left = ((until - time.elapsed_secs()) * 60. * game_speed).max(0.);
            let f = f32::from(firered_native_prototype::actors::BOW_FRAMES) - left;
            if let Some(active) = player.animation_mut(playback.clips[BOW]) {
                active.seek_to(bow_clip_frame(f) / 60.);
                active.pause();
            }
        }
        if let (THROW, Role::Trainer(side)) = (playback.current, root.role) {
            if let (Some(t), Some(active)) = (director.player.throw_t[side], player.animation_mut(playback.clips[THROW])) {
                active.seek_to(t);
            }
        }
        if let Some(t) = root.hold {
            if let Some(active) = player.animation_mut(playback.clips[0]) { active.seek_to(t); }
            player.pause_all();
            continue;
        }
        let pause = !p.character_animation || still || (battle.active && !matches!(root.role, Role::Battle(_) | Role::Trainer(_)));
        if pause { player.pause_all(); } else { player.resume_all(); }
        if !p.character_animation {
            if let Some(active) = player.animation_mut(playback.clips[0]) { active.seek_to(0.); }
        }
    }
    for owner in finished {
        if let Ok((_, mut root, _, _, _)) = roots.get_mut(owner) {
            // The clip it was asked for has played out: the director may go on. An attack or a hurt clip hands
            // back to the idle; a faint stays down.
            root.acting = false;
            if root.action.is_some_and(|(clip, _)| matches!(clip, 3 | 4 | 6 | THROW | BOW)) {
                root.action = None;
            }
            // A trainer's defeat goes on from its start into its loop.
            if root.action.is_some_and(|(clip, _)| clip == LOSE_START) {
                root.action = Some((LOSE, f32::MAX));
            }
        }
    }
}
