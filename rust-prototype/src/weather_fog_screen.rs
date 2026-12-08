//! FireRed's horizontal fog, drawn (field_weather_effects.c FogHorizontal_*, weather.rs holds the numbers): 20 copies of one 64 by 64 picture in
//! 5 columns by 4 rows over the map, each placed as FogHorizontalSpriteCallback places it, the layer scrolling a pixel to the left every 4
//! frames and moving with the camera, blended over what is behind it. The picture is made from the player's file by Setup (import_battle_art.py
//! weather_fog_art: FireRed's tiles and weather palette, with its 12/16 over 8/16 blend in the colours); a missing one is an import fault.
use super::{battle_screen, persistence, Simulation};
use bevy::prelude::*;
use firered_native_prototype::weather as w;

const FILE: &str = "battle/weather_fog_horizontal.png";
/// Under every menu and screen (they sit at MENU_Z and above) and over the world.
const Z: i32 = -5;
/// The GBA screen the numbers are in.
const WIDTH: f32 = 240.;
const HEIGHT: f32 = 160.;
/// A cell of the map is 16 pixels on FireRed's screen.
const CELL_PX: i32 = 16;

#[derive(Component)]
pub(super) struct FogLayer;

#[derive(Component)]
pub(super) struct FogSprite(usize, usize);

/// Keeps the layer while the map is foggy and the field is shown; places it each frame.
pub(super) fn drive(
    mut c: Commands,
    s: Res<Simulation>,
    session: Res<persistence::Session>,
    battle: Res<battle_screen::Screen>,
    time: Res<Time>,
    server: Res<AssetServer>,
    layer: Query<Entity, With<FogLayer>>,
    mut sprites: Query<(&FogSprite, &mut Node)>,
) {
    let want = super::daynight_scene::weather_fog(&s, &session) && !battle.active;
    match (want, layer.single().ok()) {
        (false, Some(e)) => c.entity(e).despawn(),
        (true, None) => {
            assert!(
                super::models::asset_root().join(FILE).is_file(),
                "the fog's {FILE} is not in the player's file: Setup makes it from the ROM, so this is an import fault"
            );
            let picture = server.load(FILE);
            c.spawn((FogLayer, Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() }, GlobalZIndex(Z)))
                .with_children(|p| {
                    for row in 0..w::FOG_ROWS {
                        for column in 0..w::FOG_COLUMNS {
                            p.spawn((
                                FogSprite(column, row),
                                ImageNode::new(picture.clone()),
                                Node { position_type: PositionType::Absolute, width: percent(64. / WIDTH * 100.), height: percent(64. / HEIGHT * 100.), ..default() },
                            ));
                        }
                    }
                });
        }
        _ => {}
    }
    if !want {
        return;
    }
    // The camera's sprite offset is the map's pixels the camera has left behind; the scroll is one pixel every FOG_SCROLL_FRAMES frames.
    let at = s.game.position;
    let (offset_x, offset_y) = (-at.0 * CELL_PX, -at.1 * CELL_PX);
    let frames = (time.elapsed_secs_f64() * firered_native_prototype::TICK_HZ) as i64;
    let pos_x = w::fog_pos_x(offset_x, (frames / i64::from(w::FOG_SCROLL_FRAMES)) as i32);
    for (FogSprite(column, row), mut node) in &mut sprites {
        let (left, top) = (w::fog_left(pos_x, *column), w::fog_top(offset_y, *row));
        node.left = percent(left as f32 / WIDTH * 100.);
        node.top = percent(top as f32 / HEIGHT * 100.);
    }
}
