//! The item pictures the BAG and the shops show (D-592, 0.19.0): what Setup made, as its listings say (item_picture::Listings), and the
//! pictures of the five balls Let's Go has a model of, drawn by the game. The owner, "Use Let's Go 3D models and FireRed images only as
//! backup"; the reviewer on #705: in Let's Go's own view. Each ball's model is drawn by the game into a picture of its own, by a camera
//! of its own on a render layer of its own, off in a corner of the world (the portraits' way, portraits.rs), and the BAG and the shops
//! show that picture (item_picture::pick, bag_draw::item_image).
//!
//! The view is Let's Go's, as the importer read it (tools/letsgo/import_letsgo_items.py ball_view, in letsgo_items/items.json):
//! - the camera turns as Let's Go's camera does on a ball lying on the ground in a catch's first shake (5 degrees down, the ball's
//!   front with its button towards it) and has that camera's field of view;
//! - it stands so far from the ball that the ball spans the share of the picture Let's Go's own icons of the balls span (18 of 32
//!   pixels, item_picture::ball_distance);
//! - the picture is as big as every model picture the game draws (portraits::SIZE: the big disc shows it at up to 300 pixels).
//!
//! The ball is the model at rest, as it is made (its bind pose: the lid shut, its lowest point on its origin, battle_stage.rs), at
//! its real size (battle_stage::BALL_RADIUS). It is lit by the portraits' light (portraits::LIGHT_FROM: above, to the left and in
//! front), the side Let's Go's icons have their highlight on: Let's Go has no light of its own for an item picture (its icons are
//! painted), so this is a design call, named in the pull request.
//!
//! A camera draws while one of the screens shows its picture, and stops while none does (the picture keeps what it last drew). The one
//! light of the five (they all light from the same side) is there only while a camera draws: a PC box's ten portraits have a light
//! each, and Bevy lights a view with ten directional lights at most.
//!
//! Nothing stands in for a picture the install does not have. A listed ball whose model is gone (`missing_models`), a listed icon that
//! is gone, or a listing that is gone or cannot be read leaves the picture blank: the log names each file once (`ItemPictures::new`),
//! the start-up line names them (imports::stale_items), and Setup makes the group again (installer notes.rs: the people's group, whose
//! models the balls are, or the item group, is "damaged" when a file its list names is gone, and an update or Setup makes it again).
use super::models::{self, Catalog, Role};
use bevy::camera::{visibility::RenderLayers, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use firered_native_prototype::item_picture::{BallView, Listings};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// The portrait slots the five balls take (render layers `portraits::LAYER_BASE + SLOT_BASE` on): after the PC boxes' set, the
/// last slots in use (portraits::BOX_BASE + BOX_BATCH).
const SLOT_BASE: usize = super::portraits::BOX_BASE + super::portraits::BOX_BATCH;

/// The model catalog the game reads (models.rs), the Let's Go people's (installer notes.rs: a people group whose catalog is gone, cannot
/// be read or has no row for a ball the item listing draws is damaged, and Setup makes it again).
pub(super) const CATALOG: &str = "models/slice-models.json";

/// The balls `balls` lists ({item key: model key}) whose model this install does not have, in item-key order, each as (the model's key,
/// what is missing, named as it is): the catalog itself when it is gone or cannot be read, "the catalog has no row for <key>", or the file
/// its row names when that is not on the disk. Nothing is made up: a ball with no row has no file to name.
pub(super) fn missing_models(assets: &Path, balls: &BTreeMap<String, String>) -> Vec<(String, String)> {
    let rows: Option<Vec<serde_json::Value>> = match std::fs::read_to_string(assets.join(CATALOG)) {
        Ok(t) => serde_json::from_str(&t).ok(),
        Err(_) => None,
    };
    let Some(rows) = rows else {
        return balls.values().map(|key| (key.clone(), CATALOG.to_string())).collect();
    };
    balls
        .values()
        .filter_map(|key| match rows.iter().find(|r| r["key"] == key.as_str()).and_then(|r| r["file"].as_str()) {
            Some(file) if assets.join(file).is_file() => None,
            Some(file) => Some((key.clone(), file.to_string())),
            None => Some((key.clone(), format!("{CATALOG} (no row for {key})"))),
        })
        .collect()
}

/// Every file the item pictures need that this install does not have (or cannot read): the listings' gaps, then the balls' models.
pub(super) fn missing_files(assets: &Path, listings: &Listings) -> Vec<String> {
    let mut files = listings.gaps(assets);
    if let Some(view) = &listings.view {
        for (_, f) in missing_models(assets, &view.balls) {
            // The catalog gone is one file, named once, however many balls it leaves without a model.
            if !files.contains(&f) {
                files.push(f);
            }
        }
    }
    files
}

/// The item pictures: the listings, and the balls' pictures by the item's key (item_picture::key).
#[derive(Resource)]
pub(super) struct ItemPictures {
    /// The assets folder the listings were read from.
    root: PathBuf,
    pub listings: Listings,
    set_up: bool,
    images: BTreeMap<String, Handle<Image>>,
    cameras: Vec<(Entity, AssetId<Image>)>,
    /// The render layers of the balls set up, and their light while one is drawn.
    layers: Vec<usize>,
    light: Option<Entity>,
}

impl ItemPictures {
    /// Reads the listings under `root`, names in the log every file they need that is not there, and makes each listed ball's picture
    /// (blank until its camera draws; blank for good when its model is gone).
    pub fn new(root: &Path, images: &mut Assets<Image>) -> Self {
        let listings = Listings::read(root);
        for file in missing_files(root, &listings) {
            eprintln!("[item-pictures] this install has no readable {file}: the item pictures it is for stay blank until Setup makes it again");
        }
        let balls = listings.view.as_ref().map(|v| v.balls.keys().cloned().collect::<Vec<_>>()).unwrap_or_default();
        let images = balls.into_iter().map(|k| (k, images.add(Image::new_target_texture(super::portraits::SIZE, super::portraits::SIZE, TextureFormat::Rgba8UnormSrgb)))).collect();
        ItemPictures { root: root.to_path_buf(), listings, set_up: false, images, cameras: Vec::new(), layers: Vec::new(), light: None }
    }

    /// The picture the game draws of the ball with this key (None for an item that is not one of the balls).
    pub fn of(&self, key: &str) -> Option<Handle<Image>> {
        self.images.get(key).cloned()
    }
}

impl FromWorld for ItemPictures {
    fn from_world(world: &mut World) -> Self {
        let root = models::asset_root();
        ItemPictures::new(&root, &mut world.resource_mut::<Assets<Image>>())
    }
}

/// Where the camera stands and how it turns for a ball whose middle is `centre`.
pub(super) fn camera_at(view: &BallView, centre: Vec3) -> Transform {
    // The importer keeps six places of Let's Go's turn: made whole again.
    let turn = Quat::from_array(view.rotation).normalize();
    let distance = firered_native_prototype::item_picture::ball_distance(super::battle_stage::BALL_RADIUS, view.fov, view.fill);
    // A camera looks down its own -Z: it stands back along its +Z from what it looks at.
    Transform::from_translation(centre + turn * Vec3::Z * distance).with_rotation(turn)
}

/// Sets the balls' models and cameras up once the model catalog is there; a ball whose model is gone gets none (its picture stays blank).
pub(super) fn set_up(mut c: Commands, mut pictures: ResMut<ItemPictures>, catalog: Option<Res<Catalog>>) {
    if pictures.set_up {
        return;
    }
    let Some(catalog) = catalog else { return };
    pictures.set_up = true;
    // No readable Let's Go listing: no ball is drawn from a model (the listings say what each item shows, item_picture::pick).
    let Some(view) = pictures.listings.view.clone() else { return };
    let missing = missing_models(&pictures.root, &view.balls);
    for (i, (item, key)) in view.balls.iter().enumerate() {
        if missing.iter().any(|(k, _)| k == key) {
            continue;
        }
        let Some(image) = pictures.of(item) else { continue };
        let slot = SLOT_BASE + i;
        let layer = RenderLayers::layer(super::portraits::LAYER_BASE + slot);
        let at = super::portraits::origin(slot);
        models::spawn(&mut c, &catalog, key, Role::Portrait(slot), at);
        let centre = at + Vec3::Y * super::battle_stage::BALL_RADIUS;
        let camera = c
            .spawn((
                Camera3d::default(),
                Camera { target: RenderTarget::Image(image.clone().into()), order: -3, clear_color: ClearColorConfig::Custom(Color::NONE), is_active: false, ..default() },
                Projection::Perspective(PerspectiveProjection { fov: view.fov, ..default() }),
                camera_at(&view, centre),
                Tonemapping::None,
                Msaa::Sample4,
                layer,
            ))
            .id();
        pictures.layers.push(super::portraits::LAYER_BASE + slot);
        pictures.cameras.push((camera, image.id()));
    }
}

/// A ball's camera draws while a screen shows its picture; the balls' light is there while any one draws.
pub(super) fn draw_while_shown(mut c: Commands, mut balls: ResMut<ItemPictures>, nodes: Query<&ImageNode>, mut cameras: Query<&mut Camera>) {
    if balls.cameras.is_empty() {
        return;
    }
    let shown: HashSet<AssetId<Image>> = nodes.iter().map(|n| n.image.id()).collect();
    let mut any = false;
    for (entity, image) in &balls.cameras {
        if let Ok(mut camera) = cameras.get_mut(*entity) {
            let on = shown.contains(image);
            any |= on;
            if camera.is_active != on {
                camera.is_active = on;
            }
        }
    }
    match (any, balls.light) {
        (true, None) => {
            // A directional light: only its turn counts, the portraits' (from LIGHT_FROM towards the model).
            let light = c
                .spawn((
                    DirectionalLight { illuminance: super::portraits::LIGHT_LUX, shadows_enabled: false, ..default() },
                    Transform::from_translation(super::portraits::LIGHT_FROM).looking_at(Vec3::ZERO, Vec3::Y),
                    RenderLayers::from_layers(&balls.layers),
                ))
                .id();
            balls.light = Some(light);
        }
        (false, Some(light)) => {
            c.entity(light).despawn();
            balls.light = None;
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A listed ball is missing when the model list has no row for it or its row's file is gone; nothing listed, nothing missing.
    #[test]
    fn a_listed_ball_without_its_model_file_is_named() {
        let root = firered_native_prototype::TestPath::new(format!("fr3d-item-balls-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("models/ball_poke")).unwrap();
        assert!(missing_models(&root, &BTreeMap::new()).is_empty());
        let balls = BTreeMap::from([("poke_ball".to_string(), "ball_poke".to_string()), ("master_ball".into(), "ball_master".into())]);
        std::fs::write(root.join("models/slice-models.json"), r#"[{"key": "ball_poke", "file": "models/ball_poke/ball_poke.glb"}]"#).unwrap();
        // Item-key order (the listing is a BTreeMap): master_ball before poke_ball.
        assert_eq!(
            missing_models(&root, &balls),
            [("ball_master".to_string(), "models/slice-models.json (no row for ball_master)".to_string()), ("ball_poke".into(), "models/ball_poke/ball_poke.glb".into())]
        );
        std::fs::write(root.join("models/ball_poke/ball_poke.glb"), b"glb").unwrap();
        assert_eq!(missing_models(&root, &balls), [("ball_master".to_string(), "models/slice-models.json (no row for ball_master)".to_string())]);
        // The catalog itself not Setup's JSON, then gone: it is what is named, for each ball.
        std::fs::write(root.join("models/slice-models.json"), b"[{").unwrap();
        assert_eq!(missing_models(&root, &balls), [("ball_master".to_string(), CATALOG.to_string()), ("ball_poke".into(), CATALOG.into())]);
        std::fs::remove_file(root.join("models/slice-models.json")).unwrap();
        assert_eq!(missing_models(&root, &balls), [("ball_master".to_string(), CATALOG.to_string()), ("ball_poke".into(), CATALOG.into())]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The owner's rule through the real path (D-592, #705): an install with Let's Go's and FireRed's icon of the POKé BALL on the disk
    /// but not its model. The BAG's own lookup (bag_draw::item_image) gives the ball's own picture, which no camera draws and which stays
    /// blank (every pixel clear), never either icon; the missing model is named.
    #[test]
    fn a_ball_without_its_model_is_blank_never_an_icon() {
        let root = firered_native_prototype::TestPath::new(format!("fr3d-item-balls-blank-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["letsgo_items", "items/icons", "models"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(root.join("letsgo_items/items.json"), r#"{"size": 128, "items": {"poke_ball": {"file": "letsgo_items/poke_ball.png"}}, "ball_view": {"rotation": [-0.043625, 0.0, 0.0, 0.999048], "fov": 0.475326, "fill": 0.5625, "balls": {"poke_ball": "ball_poke"}}}"#).unwrap();
        std::fs::write(root.join("letsgo_items/poke_ball.png"), b"png").unwrap();
        std::fs::write(root.join("items/icons/icons.json"), r#"{"size": 96, "items": {"poke_ball": {"item": "ITEM_POKE_BALL"}}}"#).unwrap();
        std::fs::write(root.join("items/icons/poke_ball.png"), b"png").unwrap();
        std::fs::write(root.join("models/slice-models.json"), "[]").unwrap();

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.init_asset::<Image>();
        let pictures = ItemPictures::new(&root, &mut app.world_mut().resource_mut::<Assets<Image>>());
        app.insert_resource(pictures);
        let server = app.world().resource::<AssetServer>().clone();
        app.insert_resource(Catalog::empty(server.clone()));
        app.add_systems(Update, set_up);
        app.update();

        let world = app.world_mut();
        assert_eq!(world.query::<&Camera>().iter(world).count(), 0, "no camera draws a ball that has no model");
        let pictures = world.resource::<ItemPictures>();
        assert_eq!(missing_files(&root, &pictures.listings), ["models/slice-models.json (no row for ball_poke)"]);
        let data = firered_native_prototype::core::Data::source();
        let id = data.ids["ITEM_POKE_BALL"];
        let shown = super::super::bag_draw::item_image(&server, Some(pictures), &data, id).expect("a picture, not the drawn family one");
        assert_eq!(Some(shown.clone()), pictures.of("poke_ball"));
        let image = world.resource::<Assets<Image>>().get(&shown).unwrap();
        let pixels = image.data.as_deref().unwrap();
        assert_eq!(pixels.len(), (super::super::portraits::SIZE * super::super::portraits::SIZE * 4) as usize);
        assert!(pixels.iter().all(|b| *b == 0), "clear");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The view the importer reads off Let's Go (test_letsgo_items.py checks these numbers on the real files) puts the camera in front
    /// of the ball, 5 degrees above it (it looks down its own -Z, at the middle).
    #[test]
    fn the_camera_looks_at_the_ball_from_its_front_five_degrees_up() {
        let view = BallView { rotation: [-0.043625, 0., 0., 0.999048], fov: 0.475326, fill: 18. / 32., balls: BTreeMap::new() };
        let centre = Vec3::new(3600., super::super::battle_stage::BALL_RADIUS, 3000.);
        let t = camera_at(&view, centre);
        let back = t.translation - centre;
        // Exactly: the camera turned as Let's Go's camera is (its turn made whole again), standing back along its own +Z by the ball's
        // distance, whose f32 is pinned by item_picture's the_ball_stands_where_its_outline_spans_the_fill (1050700099 at radius 0.0423).
        let turn = Quat::from_array(view.rotation).normalize();
        assert_eq!(super::super::battle_stage::BALL_RADIUS, 0.0423);
        let distance = firered_native_prototype::item_picture::ball_distance(super::super::battle_stage::BALL_RADIUS, view.fov, view.fill);
        assert_eq!(distance.to_bits(), 1_050_700_099);
        assert_eq!(t.rotation, turn);
        assert_eq!(t.translation, centre + turn * Vec3::Z * distance);
        assert_eq!(back.x, 0.);
        assert!(back.z > 0., "on the ball's front (+Z, its button)");
        assert!(back.y > 0., "above it (Let's Go's turn, 2 asin(0.043625) = 5.0007 degrees about x; test_letsgo_items.py reads it)");
    }
}
