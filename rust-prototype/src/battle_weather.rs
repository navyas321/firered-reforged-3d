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
    (shown && battle_stage::weather_on(weather, battle_stage::BATTLE_WEATHER)).then_some(name)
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
    mut ended: Local<Option<(made_move::Made, f32, f32)>>,
    camera: Single<&Transform, (With<SceneCamera>, Without<InWorld>)>,
    mut live: Query<(Entity, &mut Transform, &mut MeshMaterial3d<StandardMaterial>, &mut Visibility, &mut Mesh3d), (With<MadeSprite>, Without<MadeTwo>, Without<MadeBend>, With<Weathered>, Without<SceneCamera>)>,
    mut live_two: Query<(Entity, &mut Transform, &mut MeshMaterial3d<TwoColour>, &mut Visibility, &mut Mesh3d), (With<MadeTwo>, Without<MadeBend>, With<Weathered>, Without<SceneCamera>)>,
    mut live_bend: Query<(Entity, &mut Transform, &mut MeshMaterial3d<Bend>, &mut Visibility, &mut Mesh3d), (With<MadeBend>, With<Weathered>, Without<SceneCamera>)>,
) {
    let shown = screen.active && director.player.battle_scenes != firered_native_prototype::big_moments::Scenes::Off;
    let mut name = asked(director.player.weather, shown);
    // A starting sequence holds the effect back to its own frame (`SpecialChangeWeather`).
    let held = director.player.look.as_ref().filter(|l| battle_director::is_weather_look(&l.move_id) && state.0.is_none()).and_then(|l| {
        let m = made_move::plays(&l.move_id, false)?;
        Some(m.frame(l.turn, l.t) < m.weather_at()?)
    });
    if held == Some(true) {
        name = None;
    }
    if state.0 != name {
        // What stood bears no more; its particles live out. A battle no longer shown takes everything with it.
        *ended = state.0.and_then(made_move::weather).filter(|_| shown && name.is_none()).map(|m| (m.stopped_at(state.1 * m.rate), state.1, state.1));
        *state = (name, 0.);
    }
    state.1 += time.delta_secs();
    if let Some((_, secs, _)) = ended.as_mut() {
        *secs += time.delta_secs();
    }
    // The longest a particle of these lives is well under this.
    if ended.as_ref().is_some_and(|(_, secs, from)| !shown || secs - from > 15.) {
        *ended = None;
    }
    let effect = name.and_then(made_move::weather).map(|m| (m, state.1));
    let sprites = effect.into_iter().chain(ended.as_ref().map(|(m, secs, _)| (m, *secs))).flat_map(|(effect, secs)| {
        // The field's middle, between the two sides.
        let layout = battle_stage::Layout::of(&screen);
        let at = (layout.battler(0) + layout.battler(1)) * 0.5;
        let place = world_effects::Placed { name: String::new(), at: at.to_array(), turn: 0., scale: [1.; 3], part: Default::default(), later: 0., water: None, going: [0.; 3] };
        world_effects::sprites(effect, secs, &place).into_iter().map(move |sprite| (sprite, &effect.files))
    });
    made_play::lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "letsgo_effects", sprites, &camera, live.iter_mut(), live_two.iter_mut(), live_bend.iter_mut(), (InWorld, Weathered), (&scene_depth.map(|d| d.0.clone()).unwrap_or_default(), true, false));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle_director::{self, Beat, Player};
    use firered_native_prototype::show::ShowEvent;

    /// Rain's own numbers (six a frame, sixty frames each, the system's limit a thousand) stand 360 in the air, at the start of
    /// the weather and a whole turn later.
    #[test]
    fn a_standing_effect_keeps_its_files_count_alive_60_frames_in_and_at_a_turns_end() {
        let made = firered_native_prototype::world_effects::parse(r#"{"rate":30,"effects":{"rain":{"emitters":[{"count":6,"every":1,"duration":2,"life":60,"loop":true,"most":1000,"size":[2,3,3]}]}}}"#);
        let place = firered_native_prototype::world_effects::Placed { name: String::new(), at: [0.; 3], turn: 0., scale: [1.; 3], part: Default::default(), later: 0., water: None, going: [0.; 3] };
        for secs in [2., 600.] {
            assert_eq!(firered_native_prototype::world_effects::sprites(&made["rain"], secs, &place).len(), 360, "{secs} s in");
        }
    }

    /// The drawing itself, a battle's frames: with rain set the standing effect's drops are born at the field's middle, on
    /// entities of the weather's own; with no weather, or battle scenes off, none. (The made file is a made-up one; the game
    /// takes a folder's made files once, and no other test takes any.)
    #[test]
    fn rain_set_in_a_battle_is_drawn_at_the_fields_middle() {
        use crate::made_material::{Bend, TwoColour};
        use firered_native_prototype::big_moments::Scenes;
        let dir = std::env::temp_dir().join(format!("weather-drawn-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("letsgo_effects")).expect("folder");
        std::fs::write(dir.join("letsgo_effects/weather.json"), r#"{"effects":{"rain":{"emitters":[{"name":"drop","count":1.0,"every":1,"duration":1000,"life":30,"loop":true,"blend":"over","picture":{"file":"a.png","across":1,"down":1,"frames":1}}]}}}"#).expect("file");
        made_move::install(&dir);
        std::fs::remove_dir_all(&dir).expect("gone");
        let drops = |kind: u8, scenes: Scenes| {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default()));
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(500)));
            app.init_asset::<Image>().init_asset::<Mesh>().init_asset::<StandardMaterial>().init_asset::<TwoColour>().init_asset::<Bend>();
            let world = app.world_mut();
            let kit = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| world.resource_scope(|_, mut images: Mut<Assets<Image>>| crate::move_kit::Kit::new(&mut meshes, &mut images)));
            world.insert_resource(kit);
            let mut director = battle_director::Director::default();
            (director.player.weather, director.player.battle_scenes) = (kind, scenes);
            let mut screen = battle_screen::Screen::new(true);
            screen.active = true;
            let layout = battle_stage::Layout::of(&screen);
            let middle = (layout.battler(0) + layout.battler(1)) * 0.5;
            app.insert_resource(director).insert_resource(screen).add_systems(Update, draw);
            app.world_mut().spawn((crate::SceneCamera, Transform::from_xyz(0., 5., 10.)));
            for _ in 0..3 {
                app.update();
            }
            let mut born = app.world_mut().query_filtered::<&Transform, With<Weathered>>();
            born.iter(app.world()).map(|t| t.translation.distance(middle)).collect::<Vec<_>>()
        };
        let rain = drops(2, Scenes::Full);
        assert!(!rain.is_empty() && rain.iter().all(|far| *far < 1.), "drops at the field's middle: {rain:?}");
        assert!(drops(0, Scenes::Full).is_empty(), "no weather");
        assert!(drops(2, Scenes::Off).is_empty(), "battle scenes off");
    }

    #[test]
    fn one_weathers_switch_turns_off_that_weather_alone() {
        use battle_director::weather_held;
        let rain_off = [true, false, true, true];
        assert_eq!([0, 1, 2, 3, 4].map(|k| battle_stage::weather_on(k, rain_off)), [false, true, false, true, true]);
        assert!(weather_held("B_ANIM_RAIN_CONTINUES", 0, rain_off) && weather_held("B_ANIM_WEATHER_END", 2, rain_off));
        assert!(!weather_held("B_ANIM_WEATHER_END", 1, rain_off) && !weather_held("B_ANIM_SUN_CONTINUES", 0, rain_off) && !weather_held("TACKLE", 0, rain_off));
    }

    /// Let's Go has no weather; Brilliant Diamond's sequence of the weather's start plays at the line that starts it, again at
    /// each turn end that says it goes on, and its ending sequence at the line that ends it.
    #[test]
    fn a_weathers_own_sequence_plays_at_its_start_each_turn_end_and_its_end() {
        let looks = |events: &[ShowEvent]| -> Vec<String> {
            battle_director::turn_beats(events, false, "", true).iter().filter_map(|b| match b { Beat::MoveLook { move_id, .. } => Some(move_id.clone()), _ => None }).collect()
        };
        let line = |text: &str| ShowEvent::Line { text: text.into(), id: None };
        assert_eq!(looks(&[ShowEvent::WeatherChanged { kind: 2 }, line("It started to rain!")]), ["B_ANIM_RAIN_CONTINUES"]);
        assert_eq!(looks(&[line("The sandstorm rages."), ShowEvent::PlayAnimation { side: 0, anim: "B_ANIM_SANDSTORM_CONTINUES".into(), arg: 0 }]), ["B_ANIM_SANDSTORM_TURN_END"]);
        assert_eq!(looks(&[ShowEvent::WeatherChanged { kind: 0 }, line("The rain stopped.")]), ["B_ANIM_WEATHER_END"]);
        // An ability's weather plays its sequence by its own command after the line (BattleScript_DrizzleActivates): once.
        let rain = || ShowEvent::PlayAnimation { side: 0, anim: "B_ANIM_RAIN_CONTINUES".into(), arg: 0 };
        assert_eq!(looks(&[ShowEvent::WeatherChanged { kind: 2 }, line("EKANS's DRIZZLE made it rain!"), rain()]), ["B_ANIM_RAIN_CONTINUES"]);
        // A turn's end later in the same events is its own: the start still plays, and the turn's end asks by its own name (BUG-5e1a7cab).
        assert_eq!(looks(&[ShowEvent::WeatherChanged { kind: 2 }, line("It started to rain!"), line("Rain continues to fall."), rain()]), ["B_ANIM_RAIN_CONTINUES", "B_ANIM_RAIN_TURN_END"]);
    }

    /// At its end a standing effect bears no more, and what is in the air lives out its life.
    #[test]
    fn an_ended_weather_bears_no_more_and_its_particles_live_out() {
        let file = r#"{"effects":{"rain":{"emitters":[{"name":"drop","count":1.0,"every":1,"duration":1000,"life":30,"loop":true,"picture":{"file":"a.png","across":1,"down":1,"frames":1}}]}}}"#;
        let effect = &world_effects::parse(file)["rain"];
        let place = world_effects::Placed { name: String::new(), at: [0.; 3], turn: 0., scale: [1.; 3], part: Default::default(), later: 0., water: None, going: [0.; 3] };
        let count = |m: &made_move::Made, frame: f32| world_effects::sprites(m, frame / m.rate, &place).len();
        let ended = effect.stopped_at(60.);
        assert!(count(effect, 80.) > 0 && count(&ended, 80.) > 0, "what was born lives on");
        assert!(count(&ended, 80.) < count(effect, 80.), "nothing new is born");
        assert_eq!(count(&ended, 120.), 0);
    }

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
