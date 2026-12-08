//! The pictures of the five balls Let's Go has a model of (D-592, 0.19.0): the owner, "Use Let's Go 3D models and FireRed images only as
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
//! A ball whose model is not in the game, or an install whose Let's Go items were made before 0.19.0 (no `ball_view`), shows
//! Let's Go's icon of it, the next picture of D-592's order; the log names which.
use super::models::{self, Catalog, Role};
use bevy::camera::{visibility::RenderLayers, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The portrait slots the five balls take (render layers `portraits::LAYER_BASE + SLOT_BASE` on): after the PC boxes' set, the
/// last slots in use (portraits::BOX_BASE + BOX_BATCH).
const SLOT_BASE: usize = super::portraits::BOX_BASE + super::portraits::BOX_BATCH;

/// Let's Go's view of a ball, as the importer wrote it (items.json `ball_view`).
#[derive(serde::Deserialize, Clone, Debug, PartialEq)]
pub(super) struct BallView {
    /// The camera's turn, x, y, z, w.
    pub rotation: [f32; 4],
    /// Its vertical field of view, radians.
    pub fov: f32,
    /// The share of the picture's side the ball spans.
    pub fill: f32,
    /// {the item's key: the model's key} of the balls with a model.
    pub balls: BTreeMap<String, String>,
}

/// letsgo_items/items.json, the part read here.
#[derive(serde::Deserialize)]
struct Listing {
    ball_view: Option<BallView>,
}

/// The balls' pictures, by the item's key (item_picture::key).
#[derive(Resource, Default)]
pub(super) struct BallPictures {
    set_up: bool,
    pub images: HashMap<String, Handle<Image>>,
    cameras: Vec<(Entity, AssetId<Image>)>,
    /// The render layers of the balls set up, and their light while one is drawn.
    layers: Vec<usize>,
    light: Option<Entity>,
}

impl BallPictures {
    /// The picture the game draws of the item with this key, when it draws one.
    pub fn of(&self, key: &str) -> Option<Handle<Image>> {
        self.images.get(key).cloned()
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

/// Sets the five balls' models, cameras and lights up once the model catalog is there.
pub(super) fn set_up(mut c: Commands, mut balls: ResMut<BallPictures>, catalog: Option<Res<Catalog>>, mut images: ResMut<Assets<Image>>) {
    if balls.set_up {
        return;
    }
    let Some(catalog) = catalog else { return };
    balls.set_up = true;
    let path = models::asset_root().join("letsgo_items/items.json");
    // No Let's Go items made: no Let's Go icons either; FireRed's or the drawn ones show.
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let listing: Listing = match serde_json::from_str(&text) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[item-balls] {} cannot be read ({e}): the balls show their icons", path.display());
            return;
        }
    };
    let Some(view) = listing.ball_view else {
        eprintln!("[item-balls] {} has no ball_view (made before 0.19.0's Setup): the balls show Let's Go's icons", path.display());
        return;
    };
    for (i, (item, key)) in view.balls.iter().enumerate() {
        if !catalog.has(key) {
            eprintln!("[item-balls] the game has no model {key}: {item} shows its icon");
            continue;
        }
        let slot = SLOT_BASE + i;
        let layer = RenderLayers::layer(super::portraits::LAYER_BASE + slot);
        let image = images.add(Image::new_target_texture(super::portraits::SIZE, super::portraits::SIZE, TextureFormat::Rgba8UnormSrgb));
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
        balls.layers.push(super::portraits::LAYER_BASE + slot);
        balls.cameras.push((camera, image.id()));
        balls.images.insert(item.clone(), image);
    }
}

/// A ball's camera draws while a screen shows its picture; the balls' light is there while any one draws.
pub(super) fn draw_while_shown(mut c: Commands, mut balls: ResMut<BallPictures>, nodes: Query<&ImageNode>, mut cameras: Query<&mut Camera>) {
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

    /// The view the importer reads off Let's Go (test_letsgo_items.py checks these numbers on the real files) puts the camera in front
    /// of the ball, 5 degrees above it (it looks down its own -Z, at the middle).
    #[test]
    fn the_camera_looks_at_the_ball_from_its_front_five_degrees_up() {
        let view = BallView { rotation: [-0.043625, 0., 0., 0.999048], fov: 0.475326, fill: 18. / 32., balls: BTreeMap::new() };
        let centre = Vec3::new(3600., super::super::battle_stage::BALL_RADIUS, 3000.);
        let t = camera_at(&view, centre);
        let back = t.translation - centre;
        assert_eq!(back.x, 0.);
        assert!(back.z > 0., "on the ball's front (+Z, its button)");
        assert!(back.y > 0., "above it (Let's Go's turn, 2 asin(0.043625) = 5.0007 degrees about x; test_letsgo_items.py reads it)");
    }
}
