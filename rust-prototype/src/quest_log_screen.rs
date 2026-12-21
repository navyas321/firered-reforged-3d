//! The quest log's field-screen part (design QUEST-LOG.md): on CONTINUE a save that holds a quest log plays it before the hands are given
//! back. The scene's map is drawn as the field draws it, under a grey veil and two black bars; RED walks the recorded places (the model,
//! `quest_log_play`); the recorded sentences come up in the message box at their moments; B or START goes on to the next scene. No game
//! tick runs and no script, scene or autosave starts while it plays: the field's own systems stand still (`blocks_field`), and the game's
//! map, cell, facing and box are put back as they were when the last scene ends. The save's State is never written.
use bevy::prelude::*;
use firered_native_prototype::quest_log::{QuestLog, UNIT};
use firered_native_prototype::quest_log_play::{Frame, Playback};
use firered_native_prototype::{Cell, Game};

use super::{ui_tokens as t, Simulation};

/// The share of the screen height each bar takes (percent).
pub const BAR_PERCENT: f32 = 12.;
/// The layers, by the field's own rule (ui_tokens: the HUD's chip and bar `FIELD_HUD_Z`, the text box `TEXT_BOX_Z`, the lists and menus above):
/// the veil and the bars lie over the world and under every part of the field's own UI, the banner over them and still under the box.
pub const VEIL_Z: i32 = t::FIELD_HUD_Z - 3;
pub const BAR_Z: i32 = t::FIELD_HUD_Z - 2;
pub const BANNER_Z: i32 = t::FIELD_HUD_Z - 1;
/// The veil over the picture when it is all grey (alpha of a mid grey).
pub const VEIL_ALPHA: f32 = 0.55;

/// Where the live game stood when the log began: put back when it ends.
#[derive(Clone, Debug, PartialEq)]
struct Away {
    map: String,
    cell: Cell,
    facing: Cell,
    elevation: u8,
    dialogue: Option<(String, Vec<String>, usize)>,
}

#[derive(Resource, Default)]
pub struct QuestLogScreen {
    play: Option<Playback>,
    away: Option<Away>,
    /// The frame the log ended in: the field still holds, as the other screens do, so the first free frame is a clean one.
    just_closed: bool,
}

/// B or START (the keyboard's keys; a controller's buttons reach these through the gamepad's own mapping).
pub fn skip_pressed(keys: &ButtonInput<KeyCode>) -> bool {
    [KeyCode::Escape, KeyCode::Backspace, KeyCode::Tab, KeyCode::Enter].into_iter().any(|k| keys.just_pressed(k))
}

/// The way a recorded facing number looks on the game (0 down, 1 up, 2 left, 3 right).
pub fn facing_cell(code: u8) -> Cell {
    match code {
        1 => Cell(0, -1),
        2 => Cell(-1, 0),
        3 => Cell(1, 0),
        _ => Cell(0, 1),
    }
}

impl QuestLogScreen {
    /// Whether it is up, or ended on this frame.
    pub fn blocks_field(&self) -> bool {
        self.play.is_some() || self.just_closed
    }

    /// Whether a scene is playing now.
    pub fn playing(&self) -> bool {
        self.play.is_some()
    }

    /// The frame to draw, while it plays.
    pub fn frame(&self) -> Option<Frame> {
        self.play.as_ref().map(Playback::frame)
    }

    /// CONTINUE loaded a save: a log in it plays, the live place and box kept to be put back. Nothing plays for a save with no log
    /// (a new game, an older save). Returns whether it began.
    pub fn begin(&mut self, log: &QuestLog, game: &Game) -> bool {
        *self = QuestLogScreen::default();
        let Some(play) = Playback::new(log) else { return false };
        self.play = Some(play);
        self.away = Some(Away { map: game.map.clone(), cell: game.position, facing: game.facing, elevation: game.elevation, dialogue: game.dialogue.clone() });
        true
    }

    /// One frame: `ticks` game ticks of time pass (60 a second), `skip` is B or START. Puts the game where the scene says; at the end
    /// puts it back where it stood and gives the hands back.
    pub fn step(&mut self, s: &mut Simulation, ticks: u32, skip: bool) {
        self.just_closed = false;
        let Some(play) = self.play.as_mut() else { return };
        if skip {
            play.skip();
        } else {
            play.advance(ticks);
        }
        if play.finished() {
            self.play = None;
            if let Some(a) = self.away.take() {
                s.place(&a.map, a.cell, Some(a.facing));
                s.game.elevation = a.elevation;
                s.game.dialogue = a.dialogue;
                s.displayed = Vec3::new(a.cell.0 as f32, s.displayed.y, a.cell.1 as f32);
            }
            self.just_closed = true;
            return;
        }
        let f = play.frame();
        let cell = f.place.cell();
        if s.game.map != f.map {
            s.place(&f.map, cell, Some(facing_cell(f.place.facing)));
        }
        s.game.position = cell;
        s.game.facing = facing_cell(f.place.facing);
        s.game.dialogue = f.line.map(|l| (String::new(), vec![l], 0));
        s.displayed = Vec3::new(f.place.x as f32 / UNIT as f32, s.displayed.y, f.place.y as f32 / UNIT as f32);
    }
}

/// The frame's system: time and keys in, the game placed.
pub(super) fn drive(mut q: ResMut<QuestLogScreen>, mut s: ResMut<Simulation>, keys: Res<ButtonInput<KeyCode>>, time: Res<Time>) {
    if !q.blocks_field() {
        return;
    }
    // 60 ticks a second of the real clock: the log is shown at the pace it was lived, whatever the game's speed.
    let ticks = (time.delta_secs_f64() * 60.).round().clamp(1., 15.) as u32;
    let skip = skip_pressed(&keys);
    q.step(&mut s, ticks, skip);
}

#[derive(Component)]
pub(super) struct Veil;
#[derive(Component)]
pub(super) struct Bar;
#[derive(Component)]
pub(super) struct Banner;

/// The grey veil, the two bars and the banner, over the field's picture and under its message box.
pub(super) fn draw(
    mut c: Commands,
    q: Res<QuestLogScreen>,
    fonts: Option<Res<t::Fonts>>,
    parts: Query<Entity, Or<(With<Veil>, With<Bar>, With<Banner>)>>,
    mut veils: Query<&mut BackgroundColor, With<Veil>>,
    mut banners: Query<&mut Text, With<Banner>>,
) {
    let Some(f) = q.frame() else {
        for e in &parts {
            c.entity(e).despawn();
        }
        return;
    };
    for mut v in &mut veils {
        v.0 = Color::srgba(0.5, 0.5, 0.5, VEIL_ALPHA * f.grey);
    }
    for mut b in &mut banners {
        b.0 = f.banner.unwrap_or("").to_string();
    }
    let Some(fonts) = fonts else { return };
    if !parts.is_empty() {
        return;
    }
    let full = Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() };
    c.spawn((Veil, full, BackgroundColor(Color::srgba(0.5, 0.5, 0.5, VEIL_ALPHA * f.grey)), GlobalZIndex(VEIL_Z)));
    for top in [true, false] {
        let mut n = Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(BAR_PERCENT), ..default() };
        if top {
            n.top = px(0.);
        } else {
            n.bottom = px(0.);
        }
        c.spawn((Bar, n, BackgroundColor(Color::BLACK), GlobalZIndex(BAR_Z)));
    }
    c.spawn((
        Banner,
        Text::new(f.banner.unwrap_or("")),
        fonts.font(t::CLOSING_SUB),
        TextColor(t::PAPER),
        Node { position_type: PositionType::Absolute, top: percent(2.), width: percent(100.), justify_content: JustifyContent::Center, ..default() },
        TextLayout::new_with_justify(Justify::Center),
        GlobalZIndex(BANNER_Z),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Over the world's backdrop, veil under bars under banner, all under the field's chip and bar (90), the text box (100) and the lists and menus.
    #[test]
    fn the_veil_and_bars_lie_under_the_text_box_and_the_field_hud() {
        assert!(VEIL_Z > -100 && VEIL_Z < BAR_Z && BAR_Z < BANNER_Z);
        assert!(BANNER_Z < t::FIELD_HUD_Z && t::FIELD_HUD_Z < t::TEXT_BOX_Z && t::TEXT_BOX_Z < t::CHOICE_Z && t::CHOICE_Z < t::MENU_Z);
    }
}
