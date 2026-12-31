//! Day and night in the scene (0.20.0, design TIME-day-and-night.md): the game's clock runs where the player can walk and stands
//! still elsewhere (TD-2); the hour's light (daynight.rs) is written onto the one sun, the one ambient light, the clear colour, the
//! distance haze and the cloud dome. This file is the only writer of the sun's direction, colour and illuminance and of the ambient
//! light, so nothing fights the clock: the exhibit view dims the room through `LightDim` and does not touch the lights itself.
//!
//! The order each frame, chained: `gate` (may the clock run), `where_am_i` (a room or a cave ignores the hour, TD-10), `clock` (moves
//! the game's time, works out the hour's `DayLook`), `shine` (sun and ambient), `haze` (the fog's colour).
use super::{battle_director, battle_screen, evolution_screen, field_screen, persistence, presentation, screens_up, Preferences, Simulation};
use bevy::prelude::*;
use firered_native_prototype::daynight::{self, Look};

/// The hour's light as the scene is lit now.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub(super) struct DayLook(pub Look);

impl Default for DayLook {
    /// Before the first frame: the game's light before the cycle.
    fn default() -> Self {
        Self(daynight::fixed_day())
    }
}

impl DayLook {
    /// What is drawn where the map has nothing, outdoors.
    pub(super) fn sky(&self) -> Color {
        let c = self.0.sky;
        Color::srgb(c[0], c[1], c[2])
    }
    /// The distance haze's colour.
    pub(super) fn haze(&self) -> Color {
        let c = self.0.haze;
        Color::srgb(c[0], c[1], c[2])
    }
}

/// The hidden testing switch (TD-16): `--hour 6.5` holds the game's hour at 06:30 for the whole run, so a picture run can show morning,
/// day, evening and night on the same map. It changes nothing for ALWAYS DAY (FireRed original stays the original) and is never saved
/// by itself: only a hidden run is started with it.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq)]
pub(super) struct HourPin(pub Option<f32>);

impl HourPin {
    pub(super) fn from_args(args: &[String]) -> Self {
        Self(args.iter().position(|a| a == "--hour").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<f32>().ok()).filter(|h| (0.0..24.0).contains(h)))
    }
}

/// Whether the player can walk this frame: the clock runs only then.
#[derive(Resource, Default)]
pub(super) struct Walking(pub bool);

/// The map is a room, under the ground or a cave: it ignores the hour (TD-10).
#[derive(Resource, Default)]
pub(super) struct Indoors(pub bool);

/// What is left of the room's light while a thing is shown (the exhibit view's own dimming); 1 otherwise.
#[derive(Resource)]
pub(super) struct LightDim(pub f32);

impl Default for LightDim {
    fn default() -> Self {
        Self(1.)
    }
}

/// What holds the clock still (TD-2): a menu, a battle, a conversation, the start screen.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Hold {
    /// A menu or screen is up (`screens_up`: the one answer).
    pub screens: bool,
    pub battle: bool,
    pub returning: bool,
    pub evolving: bool,
    /// A script, a conversation, a trainer's sighting or a map being entered (`field_screen::field_takes_keys` is false).
    pub field_taken: bool,
}

impl Hold {
    /// The clock runs when nothing holds it.
    pub(super) fn walking(self) -> bool {
        !(self.screens || self.battle || self.returning || self.evolving || self.field_taken)
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn gate(
    s: Res<Simulation>,
    field: Res<field_screen::Field>,
    battle: Res<battle_screen::Screen>,
    director: Res<battle_director::Director>,
    up: Res<screens_up::ScreensUp>,
    evolution: Res<evolution_screen::Evolution>,
    mut walking: ResMut<Walking>,
) {
    let hold = Hold {
        screens: up.0,
        battle: battle.active,
        returning: director.returning(),
        evolving: evolution.run.is_some(),
        field_taken: !field_screen::field_takes_keys(&field, &s.game),
    };
    if walking.0 != hold.walking() {
        walking.0 = hold.walking();
    }
}

/// TD-10: a room, a place under the ground and a cave (the same test as the sky's, letsgo_material::sky) keep the day's light.
pub(super) fn where_am_i(s: Res<Simulation>, p: Res<Preferences>, scenery: Option<Res<super::models::Scenery>>, mut indoors: ResMut<Indoors>,
    zones: Option<Res<super::zone_scene::ZoneScenes>>, mut seen: Local<(String, bool)>) {
    let map = s.world.map(&s.game.map);
    let cave = p.letsgo_scenery && scenery.is_some_and(|sc| sc.caves.contains(s.game.map.as_str()));
    let open = p.letsgo_scenery && super::zone_scene::open_sky(&mut seen, zones.as_deref(), &s.world, &s.game.map, s.game.position);
    let now = (map.closed_over() && !open) || cave;      // SV-7: under the ground on an outdoor tileset (Mt. Ember's summit) has the day's light
    if indoors.0 != now {
        indoors.0 = now;
    }
}

/// The map is in the shade now (weather.rs).
pub(super) fn weather_shade(s: &Simulation, session: &persistence::Session) -> bool {
    firered_native_prototype::weather::shaded(&s.world.map(&s.game.map).weather, session.state.weather)
}

/// A fog drifts over the map now (weather.rs).
pub(super) fn weather_fog(s: &Simulation, session: &persistence::Session) -> bool {
    firered_native_prototype::weather::foggy(&s.world.map(&s.game.map).weather, session.state.weather)
}

/// Moves the game's clock while the player can walk (GAME TIME only: PC CLOCK follows the PC and ALWAYS DAY stands at noon) and works
/// out the hour's light.
pub(super) fn clock(
    time: Res<Time<Real>>,
    walking: Res<Walking>,
    indoors: Res<Indoors>,
    mut session: ResMut<persistence::Session>,
    mut look: ResMut<DayLook>,
    pin: Res<HourPin>,
    mut spare: Local<f32>,
) {
    let mode = session.state.rules().day_night();
    if let Some(hour) = pin.0.filter(|_| mode != daynight::DayNight::AlwaysDay) {
        // A hidden picture run holds the hour (TD-16).
        let secs = (hour * 3600.) as u32;
        if session.state.day_time != secs {
            session.state.day_time = secs;
        }
        let want = DayLook(if indoors.0 { daynight::indoors() } else { daynight::look_at(hour) });
        if *look != want {
            *look = want;
        }
        return;
    }
    if mode.runs_game_clock() && walking.0 {
        let mut t = session.state.day_time;
        daynight::advance(&mut t, &mut spare, time.delta_secs());
        if t != session.state.day_time {
            session.state.day_time = t;
        }
    }
    let pc = if mode == daynight::DayNight::PcClock { persistence::pc_clock_secs() } else { 0 };
    let hour = daynight::hour(mode, session.state.day_time, pc);
    let want = DayLook(if indoors.0 { daynight::indoors() } else { daynight::look_at(hour) });
    if *look != want {
        *look = want;
    }
}

/// How far the sun's light is placed from the ground (a directional light has only a direction; the old fixed sun stood at this length).
const SUN_AT: f32 = 27.8;

/// Writes the hour's light onto the one sun and the one ambient light, less what the exhibit view takes (`LightDim`).
pub(super) fn shine(
    look: Res<DayLook>,
    dim: Res<LightDim>,
    mut ambient: ResMut<AmbientLight>,
    mut suns: Query<(&mut DirectionalLight, &mut Transform), With<presentation::SceneSun>>,
    zone: Option<Res<super::zone_scene::ZoneSun>>,
    indoors: Res<Indoors>,
    battle: Option<Res<battle_screen::Screen>>,
    fog: Option<Res<super::zone_scene::ZoneFog>>,
) {
    // A made room is lit evenly (daynight::room_light).
    let l = &if zone.as_ref().is_some_and(|z| z.1) { daynight::room_light(look.0) } else { look.0 };
    let colour = |c: [f32; 3]| Color::srgb(c[0], c[1], c[2]);
    // A made zone's place may be dimmer than daylight (a cave): its sun and ambient light times the game's level for it.
    let fought = battle.is_some_and(|b| b.active);
    let arena = fought && !super::battle_strip::world_battle();
    // (the black haze is off in a battle, as `zone_scene::zone_fog` has it: the level with it)
    let hazed = !fought && fog.is_some_and(|f| f.0.is_some_and(|f| f.colour == [0.; 3]));
    let level = daynight::place_level(zone.as_ref().and_then(|z| z.2), indoors.0, arena, hazed) * dim.0;
    let (a_colour, a_brightness) = (colour(l.ambient_colour), l.ambient_brightness * level);
    if ambient.color != a_colour || ambient.brightness != a_brightness {
        ambient.color = a_colour;
        ambient.brightness = a_brightness;
    }
    let (s_colour, s_lux) = (colour(l.light_colour), l.light_illuminance * level);
    // A made zone says which way its light travels; the colour and strength stay the hour's.
    let from = zone.as_ref().and_then(|z| z.0).map_or(Vec3::from(l.light_dir), |toward| -toward.normalize_or(Vec3::NEG_Y));
    let place = Transform::from_translation(from * SUN_AT).looking_at(Vec3::ZERO, Vec3::Y);
    for (mut sun, mut at) in &mut suns {
        if sun.color != s_colour || sun.illuminance != s_lux {
            sun.color = s_colour;
            sun.illuminance = s_lux;
        }
        if *at != place {
            *at = place;
        }
    }
}

/// D-562: the light in a room's way out takes the colour of the hour outside (warm by day, dim blue at night), whatever the room's own light.
/// Its material adds the colour over what lies behind it (presentation.rs `exit_material`), so the opening glows and stays see-through.
pub(super) fn exit_light(
    session: Res<persistence::Session>,
    pin: Res<HourPin>,
    lights: Query<&MeshMaterial3d<StandardMaterial>, With<presentation::ExitLight>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(first) = lights.iter().next() else { return };
    let mode = session.state.rules().day_night();
    let pc = if mode == daynight::DayNight::PcClock { persistence::pc_clock_secs() } else { 0 };
    let hour = pin.0.filter(|_| mode != daynight::DayNight::AlwaysDay).unwrap_or_else(|| daynight::hour(mode, session.state.day_time, pc));
    let c = daynight::exit_light(hour);
    let want = Color::srgb(c[0], c[1], c[2]);
    // All the pieces share one material.
    if let Some(m) = materials.get_mut(&first.0) {
        if m.base_color != want {
            m.base_color = want;
        }
    }
}

/// The distance haze takes the sky's colour at every hour (TD-7). `presentation::effects` adds and removes the fog; this only colours it.
pub(super) fn haze(look: Res<DayLook>, mut fogs: Query<&mut DistanceFog, With<super::SceneCamera>>) {
    let want = look.haze();
    for mut fog in &mut fogs {
        if fog.color != want {
            fog.color = want;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use firered_native_prototype::{core::Rules, daynight::DayNight, Game};

    fn app(rules: Rules) -> App {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = Game::new(&world, "pallet");
        let mut session = persistence::Session::open(Default::default(), false, &mut game, &world);
        session.state.rules = Some(rules);
        let mut app = App::new();
        app.insert_resource(session)
            .insert_resource(Time::<Real>::default())
            .init_resource::<Walking>()
            .init_resource::<Indoors>()
            .init_resource::<DayLook>()
            .init_resource::<LightDim>()
            .init_resource::<HourPin>()
            .insert_resource(AmbientLight::default())
            .add_systems(Update, (clock, shine).chain());
        app.world_mut().spawn((presentation::SceneSun, DirectionalLight::default(), Transform::default()));
        app
    }
    fn run(app: &mut App, seconds: f32) {
        app.world_mut().resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_secs_f32(seconds));
        app.update();
    }
    fn time(app: &App) -> u32 {
        app.world().resource::<persistence::Session>().state.day_time
    }
    fn sun(app: &mut App) -> (f32, Color, Transform) {
        let mut q = app.world_mut().query_filtered::<(&DirectionalLight, &Transform), With<presentation::SceneSun>>();
        let (s, t) = q.single(app.world()).unwrap();
        (s.illuminance, s.color, *t)
    }

    /// TD-2 and TD-4, through the world's own clock system: a new game is at ten; where the player can walk an hour of play is a day;
    /// the clock stands still where he cannot (a menu, a battle, a conversation: `Walking` false); PC CLOCK and ALWAYS DAY never move it.
    #[test]
    fn the_clock_runs_where_you_can_walk_and_stands_still_elsewhere() {
        let mut app = app(Rules::modern());
        assert_eq!(time(&app), 10 * 3600, "a new game starts at ten in the morning");
        app.world_mut().resource_mut::<Walking>().0 = true;
        run(&mut app, 1.);
        assert_eq!(time(&app), 10 * 3600 + 24, "a second of play is 24 game seconds");
        for _ in 0..59 {
            for _ in 0..60 {
                run(&mut app, 1.);
            }
        }
        assert!((i64::from(time(&app)) - i64::from((10 * 3600 + 24 + 59 * 60 * 24) % 86_400)).abs() <= 1, "an hour of play is a day: back at ten (less a minute of game time)");
        // A menu, a battle or a conversation holds it.
        app.world_mut().resource_mut::<Walking>().0 = false;
        let held = time(&app);
        run(&mut app, 30.);
        run(&mut app, 30.);
        assert_eq!(time(&app), held, "the clock stands still");
        // PC CLOCK and ALWAYS DAY leave the game's clock alone.
        for mode in [DayNight::PcClock, DayNight::AlwaysDay] {
            app.world_mut().resource_mut::<persistence::Session>().state.rules = Some(Rules { day_night: Some(mode), ..Rules::modern() });
            app.world_mut().resource_mut::<Walking>().0 = true;
            run(&mut app, 1.);
            assert_eq!(time(&app), held, "{mode:?}");
        }
    }

    /// TD-2: the clock runs indoors too; the hour is the game's, and the light a room has does not follow it (TD-10).
    #[test]
    fn a_room_keeps_the_days_light_at_every_hour() {
        let mut app = app(Rules::modern());
        app.world_mut().resource_mut::<Walking>().0 = true;
        app.world_mut().resource_mut::<Indoors>().0 = true;
        app.world_mut().resource_mut::<persistence::Session>().state.day_time = 2 * 3600;
        run(&mut app, 1.);
        assert_eq!(time(&app), 2 * 3600 + 24, "the clock runs in a room");
        let (lux, colour, _) = sun(&mut app);
        assert_eq!(lux, 3400., "at two in the morning a room is lit as at noon");
        assert_eq!(colour, Color::srgb(1., 1., 1.));
        app.world_mut().resource_mut::<Indoors>().0 = false;
        run(&mut app, 0.);
        assert!(sun(&mut app).0 < 1000., "outside it is the moon's light");
    }

    /// FireRed original: the sun never moves and the clock never runs, whatever the saved hour; the light is the one the game had.
    #[test]
    fn under_firered_original_the_sun_never_moves() {
        let mut app = app(Rules::firered());
        app.world_mut().resource_mut::<Walking>().0 = true;
        let mut seen = vec![];
        for hour in [0, 6, 12, 19, 23] {
            app.world_mut().resource_mut::<persistence::Session>().state.day_time = hour * 3600;
            for _ in 0..10 {
                run(&mut app, 5.);
            }
            assert_eq!(time(&app), hour * 3600, "the clock never runs");
            let (lux, colour, at) = sun(&mut app);
            assert_eq!(lux, 3400.);
            seen.push((colour, at));
        }
        assert!(seen.windows(2).all(|w| w[0] == w[1]), "the same sun at every hour");
        assert_eq!(app.world().resource::<AmbientLight>().brightness.round(), 350.);
        assert_eq!(app.world().resource::<DayLook>().sky(), super::super::FIELD_SKY);
    }

    /// TD-6, TD-8: the sun moves with the hour: low in the east in the morning, high at noon, the moon's cool weaker light at night; the
    /// ambient light never lets the lit scene fall under the floor; the exhibit's dimming multiplies the light and gives it back.
    #[test]
    fn the_sun_and_the_ambient_light_follow_the_hour_and_the_exhibit_dim() {
        let mut app = app(Rules::modern());
        let at = |app: &mut App, hour: f32| {
            app.world_mut().resource_mut::<persistence::Session>().state.day_time = (hour * 3600.) as u32;
            run(app, 0.);
            sun(app)
        };
        let (morning, noon) = (at(&mut app, 6.5), at(&mut app, 12.5));
        assert!(noon.2.translation.y > morning.2.translation.y * 3., "high at noon, low in the morning: {:?} {:?}", noon.2.translation, morning.2.translation);
        assert!(morning.2.translation.x > 5. && at(&mut app, 18.7).2.translation.x < -5., "east in the morning, west in the evening");
        let night = at(&mut app, 1.);
        assert!(night.0 < noon.0 / 3. && night.0 > 0., "a weaker moon");
        assert!(app.world().resource::<AmbientLight>().brightness >= 350., "the ambient light carries the night");
        // The view of an exhibit dims the room and, when it closes, gives it back.
        app.world_mut().resource_mut::<LightDim>().0 = 0.12;
        let dim = at(&mut app, 12.5);
        assert!((dim.0 - 3400. * 0.12).abs() < 0.5 && (app.world().resource::<AmbientLight>().brightness - 350. * 0.12).abs() < 0.5);
        app.world_mut().resource_mut::<LightDim>().0 = 1.;
        assert_eq!(at(&mut app, 12.5).0, 3400.);
    }

    /// A made cave is dim (the game's cave level); a battle on an arena of its own is not fought by that light.
    #[test]
    fn a_battle_s_own_arena_is_not_dimmed_by_the_cave_s_light_level() {
        let mut app = app(Rules::modern());
        app.insert_resource(super::super::zone_scene::ZoneSun(None, false, Some(0.3)));
        app.insert_resource(battle_screen::Screen::new(true));
        app.world_mut().resource_mut::<Indoors>().0 = true;
        app.world_mut().resource_mut::<persistence::Session>().state.day_time = 12 * 3600 + 1800;
        app.world_mut().resource_mut::<battle_screen::Screen>().active = false;
        run(&mut app, 0.);
        assert!((sun(&mut app).0 - 3400. * daynight::CAVE_LEVEL).abs() < 0.5, "the cave itself: {}", sun(&mut app).0);
        app.world_mut().resource_mut::<battle_screen::Screen>().active = true;
        run(&mut app, 0.);
        assert!((sun(&mut app).0 - 3400.).abs() < 0.5, "the arena: {}", sun(&mut app).0);
        assert!((app.world().resource::<AmbientLight>().brightness - 350.).abs() < 0.5);
    }

    /// TD-16: the hidden `--hour` switch holds the clock at the hour asked for (any way of keeping time but ALWAYS DAY), and the light is
    /// that hour's; a value that is no hour is no switch.
    #[test]
    fn the_hidden_hour_switch_holds_the_light_at_an_hour() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(HourPin::from_args(&args(&["game", "--hour", "6.5"])), HourPin(Some(6.5)));
        assert_eq!(HourPin::from_args(&args(&["game", "--hour", "25"])), HourPin(None));
        assert_eq!(HourPin::from_args(&args(&["game"])), HourPin(None));
        // README slot 3: the battle looks smoke's own flags before and after it do not hide it (the pin is read from the whole argument list for every mode).
        let looks = ["game", "--battle-looks-smoke", "--battle-looks-pictures", "MOVE_THUNDERBOLT", "--battle-looks-at", "route24:11:22", "--battle-looks-scenes", "full", "--hour", "12"];
        assert_eq!(HourPin::from_args(&args(&looks)), HourPin(Some(12.)));
        let mut app = app(Rules::modern());
        app.world_mut().resource_mut::<Walking>().0 = true;
        app.insert_resource(HourPin(Some(23.)));
        for _ in 0..3 {
            run(&mut app, 1.);
        }
        assert_eq!(time(&app), 23 * 3600, "held, however long the player walks");
        assert!(app.world().resource::<DayLook>().0.moon && sun(&mut app).0 < 1000., "night");
        // FireRed original is not touched by it.
        let mut original = self::app(Rules::firered());
        original.insert_resource(HourPin(Some(23.)));
        run(&mut original, 1.);
        assert_eq!(sun(&mut original).0, 3400.);
    }

    /// TD-2: what holds the clock still.
    #[test]
    fn only_a_free_field_lets_the_clock_run() {
        assert!(Hold::default().walking());
        for held in [
            Hold { screens: true, ..default() },
            Hold { battle: true, ..default() },
            Hold { returning: true, ..default() },
            Hold { evolving: true, ..default() },
            Hold { field_taken: true, ..default() },
        ] {
            assert!(!held.walking(), "{held:?}");
        }
    }
}
