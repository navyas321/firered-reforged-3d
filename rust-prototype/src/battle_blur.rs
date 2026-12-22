//! The way into a legendary battle (battle_setup.c StartLegendaryBattle: CreateBattleStartTask(B_TRANSITION_BLUR, MUS_VS_LEGEND), 0.19.0),
//! as battle_transition.c Task_Blur plays it: the background mosaic register goes 1, 2, 3 ... 15, one value every three frames (tDelay 2);
//! at the tenth value the whole screen fades to black (BeginNormalPaletteFade(PALETTES_ALL, -1, 0, 16, RGB_BLACK): two steps a frame, eight
//! frames), and the task ends when the fade has. The mosaic here is the field poison's own (mosaic.rs: the scene's picture in blocks);
//! the black is a node over it; both are above the battle's screen, so the player sees the field blur and go black, and the battle lift
//! out of the black over `LIFT_FRAMES`. FireRed's 60 frames a second, at the game's speed.
use super::display::SceneTarget;
use super::mosaic::{MosaicMaterial, blocks_for};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

/// The frame the fade to black begins (the counter reaches 10: 9 values of 3 frames), the frames it takes, and the frame the task ends.
pub const FADE_AT: u32 = 27;
pub const FADE_FRAMES: u32 = 8;
pub const END_AT: u32 = 43;
/// Frames the battle takes to lift out of the black (the battle's own fade in).
pub const LIFT_FRAMES: u32 = 20;

/// The mosaic register's value on frame `f` of the transition (0 once the task has ended).
pub fn mosaic_at(f: u32) -> u8 {
    if f >= END_AT { 0 } else { (f / 3 + 1).min(15) as u8 }
}

/// How dark the cover is on frame `f` (0 to 1).
pub fn alpha_at(f: u32) -> f32 {
    if f < FADE_AT {
        0.
    } else if f < FADE_AT + FADE_FRAMES {
        (f - FADE_AT + 1) as f32 / FADE_FRAMES as f32
    } else if f < END_AT {
        1.
    } else {
        (1. - (f - END_AT) as f32 / LIFT_FRAMES as f32).clamp(0., 1.)
    }
}

#[derive(Resource, Default)]
pub(super) struct Blur {
    /// The mosaic's node and material, the black's node.
    nodes: Option<(Entity, Handle<MosaicMaterial>, Entity)>,
    /// Seconds into the transition.
    t: f64,
    /// The legendary battle was seen on the frame before (the transition starts on the first frame it is).
    was: bool,
    /// Transitions begun so far (for the smokes).
    pub count: u32,
}

impl Blur {
    /// The darkness now, 0 to 1 (0 when none is running).
    pub fn alpha(&self) -> f32 {
        if self.nodes.is_some() { alpha_at(self.frame()) } else { 0. }
    }
    fn frame(&self) -> u32 {
        (self.t * 60.) as u32
    }
}

pub(super) fn update(
    mut c: Commands,
    mut blur: ResMut<Blur>,
    battle: Res<super::battle_screen::Screen>,
    time: Res<Time<Real>>,
    p: Res<super::Preferences>,
    scene: Res<SceneTarget>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut materials: ResMut<Assets<MosaicMaterial>>,
    mut fills: Query<&mut BackgroundColor>,
) {
    let now = battle.active && battle.battle.legendary;
    if now && !blur.was && blur.nodes.is_none() {
        blur.t = 0.;
        blur.count += 1;
        let aspect = window.as_ref().map_or(16. / 9., |w| w.width() / w.height().max(1.));
        let material = materials.add(MosaicMaterial::of(blocks_for(1, aspect), scene.0.clone()));
        let full = Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() };
        let mosaic = c.spawn((MaterialNode(material.clone()), full.clone(), GlobalZIndex(super::ui_tokens::MENU_Z - 2))).id();
        let black = c.spawn((full, BackgroundColor(Color::BLACK.with_alpha(0.)), GlobalZIndex(super::ui_tokens::MENU_Z - 1))).id();
        blur.nodes = Some((mosaic, material, black));
    }
    blur.was = now;
    let Some((mosaic, material, black)) = blur.nodes.clone() else { return };
    blur.t += f64::from(time.delta_secs()) * f64::from(p.game_speed.max(1));
    let f = blur.frame();
    if f >= END_AT + LIFT_FRAMES {
        c.entity(mosaic).despawn();
        c.entity(black).despawn();
        blur.nodes = None;
        return;
    }
    let aspect = window.as_ref().map_or(16. / 9., |w| w.width() / w.height().max(1.));
    match mosaic_at(f) {
        0 => {
            // The task has ended: the picture is whole again under the black that lifts.
            c.entity(mosaic).try_insert(Visibility::Hidden);
        }
        level => {
            if let Some(m) = materials.get_mut(&material) {
                m.set_blocks(blocks_for(level, aspect));
            }
        }
    }
    if let Ok(mut fill) = fills.get_mut(black) {
        fill.0 = Color::BLACK.with_alpha(alpha_at(f));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Task_Blur's timeline: the mosaic grows one value every three frames to 15, the fade to black begins at the tenth value, the task
    /// ends on frame 43 and the black then lifts.
    #[test]
    fn the_blur_is_fire_reds_own_timeline() {
        assert_eq!((mosaic_at(0), mosaic_at(2), mosaic_at(3), mosaic_at(27), mosaic_at(42), mosaic_at(43)), (1, 1, 2, 10, 15, 0));
        assert_eq!((alpha_at(26), alpha_at(FADE_AT)), (0., 1. / 8.));
        assert_eq!((alpha_at(FADE_AT + 7), alpha_at(END_AT - 1), alpha_at(END_AT)), (1., 1., 1.));
        assert_eq!((alpha_at(END_AT + LIFT_FRAMES / 2), alpha_at(END_AT + LIFT_FRAMES)), (0.5, 0.));
    }
}
