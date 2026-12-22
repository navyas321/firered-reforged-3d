//! The TEACHY TV's screen while it is on (field_screen.rs `tv_*`): FireRed's frame (teachy_tv_art.rs, BG1 of teachy_tv.c) over a black backdrop that the
//! field's picture does not show through, behind the list and the POKe DUDE's text box. The Route 1 piece FireRed shows inside the frame and the POKe DUDE with
//! his grass are not drawn yet (design/TEACHY-TV.md, steps 2c); the black stands where they will.
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;
use firered_native_prototype::teachy_tv_art::{self, Art};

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
    mut picture: Local<Option<Handle<Image>>>,
    shown: Query<Entity, Or<(With<TvFrame>, With<TvBackdrop>)>>,
    mut frame: Query<&mut Node, With<TvFrame>>,
) {
    if !field.tv_on() {
        for e in &shown {
            c.entity(e).despawn();
        }
        return;
    }
    let (w, h) = window.map_or((1920., 1080.), |w| (w.width(), w.height()));
    let (x, y, fw, fh) = teachy_tv_art::fit(w, h);
    if shown.is_empty() {
        let handle = picture
            .get_or_insert_with(|| {
                let (pw, ph, rgba) = Art::source().frame();
                let mut image = Image::new(Extent3d { width: pw, height: ph, depth_or_array_layers: 1 }, TextureDimension::D2, rgba, TextureFormat::Rgba8UnormSrgb, default());
                image.sampler = ImageSampler::nearest();
                images.add(image)
            })
            .clone();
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
    for mut node in &mut frame {
        node.left = px(x);
        node.top = px(y);
        node.width = px(fw);
        node.height = px(fh);
    }
}
