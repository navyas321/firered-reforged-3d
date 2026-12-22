//! The TEACHY TV's screen while it is on (field_screen.rs `tv_*`): one 240 x 160 picture (teachy_tv_art.rs `Art::scene`: the Route 1 piece of BG3 where its scroll puts
//! it, the POKe DUDE and his grass, FireRed's frame over them, the title's cells over all of it while it shows) on a black backdrop that the field's picture does not show
//! through, behind the list and the POKe DUDE's text box. It is made again when what it draws changes (teachy_tv_host.rs `Choreo::draws`).
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;
use firered_native_prototype::teachy_tv_art::{self, Art};
use firered_native_prototype::teachy_tv_host::Draw;

/// The frame's node and the backdrop's.
#[derive(Component)]
pub struct TvFrame;
#[derive(Component)]
pub struct TvBackdrop;

/// Behind the list and the text (the HUD is above), over the field's scene (-100) and its mosaic (-99).
pub const BACKDROP_Z: i32 = -98;
pub const FRAME_Z: i32 = -97;

pub(super) fn update(
    mut c: Commands,
    field: Res<super::field_screen::Field>,
    mut images: ResMut<Assets<Image>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut picture: Local<Option<(Handle<Image>, Art)>>,
    mut drawn: Local<Option<(Vec<Draw>, bool)>>,
    shown: Query<Entity, Or<(With<TvFrame>, With<TvBackdrop>)>>,
    mut frame: Query<&mut Node, With<TvFrame>>,
) {
    let Some(scene) = field.tv_scene() else {
        for e in &shown {
            c.entity(e).despawn();
        }
        *drawn = None;
        return;
    };
    let (w, h) = window.map_or((1920., 1080.), |w| (w.width(), w.height()));
    let (x, y, fw, fh) = teachy_tv_art::fit(w, h);
    if shown.is_empty() {
        let (handle, art) = picture.get_or_insert_with(|| {
            let art = Art::source();
            let mut image = Image::new(Extent3d { width: teachy_tv_art::WIDTH, height: teachy_tv_art::HEIGHT, depth_or_array_layers: 1 }, TextureDimension::D2, art.scene(&scene.0, scene.1), TextureFormat::Rgba8UnormSrgb, default());
            image.sampler = ImageSampler::nearest();
            (images.add(image), art)
        });
        let handle = handle.clone();
        *drawn = None;
        let full = Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() };
        c.spawn((TvBackdrop, full, BackgroundColor(Color::BLACK), GlobalZIndex(BACKDROP_Z)));
        c.spawn((
            TvFrame,
            ImageNode::new(handle),
            Node { position_type: PositionType::Absolute, left: px(x), top: px(y), width: px(fw), height: px(fh), ..default() },
            GlobalZIndex(FRAME_Z),
        ));
        return;
    }
    if drawn.as_ref() != Some(&scene) {
        if let Some((handle, art)) = picture.as_ref() {
            if let Some(mut image) = images.get_mut(handle) {
                image.data = Some(art.scene(&scene.0, scene.1));
            }
        }
        *drawn = Some(scene);
    }
    for mut node in &mut frame {
        node.left = px(x);
        node.top = px(y);
        node.width = px(fw);
        node.height = px(fh);
    }
}
