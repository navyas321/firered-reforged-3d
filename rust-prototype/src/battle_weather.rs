//! The battle's standing weather (Brilliant Diamond's looping effect of rain, sun, hail or sandstorm on the field's middle).

use super::made_material::{Bend, TwoColour};
use super::made_play::{self, InWorld, MadeBend, MadeSprite, MadeTwo};
use super::{battle_director, battle_screen, battle_stage, SceneCamera};
use bevy::prelude::*;
use firered_native_prototype::{made_move, world_effects};

/// The weather's particles, which the field's own effects leave alone.
#[derive(Component, Clone, Copy)]
pub(super) struct Weathered;

/// The standing effect asked for under `weather` (`Player::weather`) while a battle is `shown`.
fn asked(weather: u8, shown: bool) -> Option<&'static str> {
    let name = match weather {
        1 => "sun",
        2 => "rain",
        3 => "hail",
        4 => "sand",
        _ => return None,
    };
    (shown && battle_stage::BATTLE_WEATHER).then_some(name)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn draw(
    mut c: Commands,
    director: Res<battle_director::Director>,
    screen: Res<battle_screen::Screen>,
    time: Res<Time>,
    mut kit: ResMut<super::move_kit::Kit>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    (mut twos, mut bends): (ResMut<Assets<TwoColour>>, ResMut<Assets<Bend>>),
    (mut made, scene_depth): (Local<made_play::Made>, Option<Res<super::scene_depth::SceneDepth>>),
    mut state: Local<(Option<&'static str>, f32)>,
    camera: Single<&Transform, (With<SceneCamera>, Without<InWorld>)>,
    mut live: Query<(Entity, &mut Transform, &mut MeshMaterial3d<StandardMaterial>, &mut Visibility, &mut Mesh3d), (With<MadeSprite>, Without<MadeTwo>, Without<MadeBend>, With<Weathered>)>,
    mut live_two: Query<(Entity, &mut Transform, &mut MeshMaterial3d<TwoColour>, &mut Visibility, &mut Mesh3d), (With<MadeTwo>, Without<MadeBend>, With<Weathered>)>,
    mut live_bend: Query<(Entity, &mut Transform, &mut MeshMaterial3d<Bend>, &mut Visibility, &mut Mesh3d), (With<MadeBend>, With<Weathered>)>,
) {
    let name = asked(director.player.weather, screen.active && director.player.battle_scenes != firered_native_prototype::big_moments::Scenes::Off);
    if state.0 != name {
        *state = (name, 0.);
    }
    state.1 += time.delta_secs();
    let effect = name.and_then(made_move::weather);
    let sprites = effect.into_iter().flat_map(|effect| {
        // The field's middle, between the two sides.
        let layout = battle_stage::Layout::of(&screen);
        let at = (layout.battler(0) + layout.battler(1)) * 0.5;
        let place = world_effects::Placed { name: String::new(), at: at.to_array(), turn: 0., scale: [1.; 3] };
        world_effects::sprites(effect, state.1, &place).into_iter().map(move |sprite| (sprite, &effect.files))
    });
    made_play::lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "letsgo_effects", sprites, &camera, live.iter_mut(), live_two.iter_mut(), live_bend.iter_mut(), (InWorld, Weathered), (&scene_depth.map(|d| d.0.clone()).unwrap_or_default(), true, false));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle_director::{self, Beat, Player};
    use firered_native_prototype::show::ShowEvent;

    /// The rules' weather reaches the stage through the real path (their event, the beats, the player stepping them): rain set
    /// asks for the rain's effect until the rules end it, ahead of the line that says so.
    #[test]
    fn a_weather_the_rules_set_is_asked_for_until_they_end_it() {
        let mut p = Player::default();
        p.begin(vec![Beat::Choose]);
        p.step(0.01, false, false);
        let turn = |p: &mut Player, kind: u8, line: &str| {
            let beats = battle_director::turn_beats(&[ShowEvent::WeatherChanged { kind }, ShowEvent::Line { text: line.into(), id: None }], false, "", true);
            let weather = beats.iter().position(|b| matches!(b, Beat::Weather(k) if *k == kind)).expect("a weather beat");
            assert!(weather < beats.iter().position(|b| matches!(b, Beat::Line(_) | Beat::Message(..))).expect("its line"));
            p.chosen(beats);
            for _ in 0..4000 {
                p.step(1. / 60., true, false);
                if p.choosing() {
                    break;
                }
            }
        };
        assert_eq!(asked(p.weather, true), None);
        turn(&mut p, 2, "It started to rain!");
        assert_eq!(asked(p.weather, true), Some("rain"));
        assert_eq!(asked(p.weather, false), None, "nothing while no battle is shown");
        turn(&mut p, 0, "The rain stopped.");
        assert_eq!(asked(p.weather, true), None);
        assert_eq!([1, 3, 4].map(|k| asked(k, true)), [Some("sun"), Some("hail"), Some("sand")]);
    }
}
