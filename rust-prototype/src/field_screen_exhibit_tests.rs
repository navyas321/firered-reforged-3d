//! `mod exhibit_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;
use firered_native_prototype::{Cell, Input};

const AERODACTYL: &str = "PewterCity_Museum_1F_EventScript_AerodactylFossil";

/// A Story game in the Pewter Museum, the player standing where `label`'s sign is read from, facing it, with the field's own update
/// and the close view's tracker as systems (no window).
fn museum(world: &firered_native_prototype::World, label: &str) -> App {
    let sign = world.map("pewter_museum").signs.iter().find(|s| s.script == label).expect("the sign").at;
    let (standing, facing) = [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)]
        .into_iter()
        .map(|d| (Cell(sign.0 + d.0, sign.1 + d.1), Cell(-d.0, -d.1)))
        .find(|(c, face)| {
            // The side FireRed lets it be read from: A there starts its script.
            let mut probe = firered_native_prototype::Game::new(world, "pewter_museum");
            (probe.position, probe.facing, probe.field_scripts) = (*c, *face, true);
            probe.interact(world);
            world.map("pewter_museum").walkable(*c) && probe.pending_script.as_ref().is_some_and(|s| s.0 == label)
        })
        .expect("a cell to read it from");
    let mut game = firered_native_prototype::Game::new(world, "pewter_museum");
    game.position = standing;
    game.facing = facing;
    let session = Session::new_game_as(Default::default(), &mut game, world, firered_native_prototype::core::Play::Story);
    let mut prefs = Preferences::load(Default::default());
    prefs.field_scripts = true;
    prefs.actor_scenes = false;
    prefs.music = false;
    let mut app = App::new();
    app.insert_resource(Simulation {
        went_through: false,
        free: firered_native_prototype::free::Controller::new(&game),
        free_vector: [0.; 2],
        free_active: false,
        free_prev: None,
        world: world.clone(),
        game,
        displayed: Vec3::ZERO,
        blend: true,
        ticks: 0,
        accumulator: 0.,
        controls: Input::default(),
        moving: false,
        dirty: false,
    })
    .insert_resource(session)
    .insert_resource(prefs)
    .insert_resource(Field::new(0))
    .insert_resource(Replay::new(false, Default::default(), false))
    .insert_resource(super::super::battle_screen::Screen::new(false))
    .insert_resource(super::super::roaming::Roamers::new(1))
    .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
    .init_resource::<super::super::team_screen::Team>()
    .init_resource::<super::super::boxes_screen::BoxesScreen>()
    .init_resource::<super::super::evolution_screen::Evolution>()
    .init_resource::<super::super::script_music::ScriptMusic>()
    .init_resource::<super::super::exhibit::View>()
    .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
    .insert_resource(ButtonInput::<KeyCode>::default())
    .insert_resource(Time::<()>::default())
    .add_systems(Update, (update, super::super::exhibit::track).chain());
    app.update();
    app
}
/// A on the sign: the game's own interaction starts FireRed's script.
fn read(app: &mut App, world: &firered_native_prototype::World, label: &str) {
    let mut simulation = app.world_mut().resource_mut::<Simulation>();
    simulation.game.field_scripts = true;
    simulation.game.interact(world);
    assert_eq!(simulation.game.pending_script.as_ref().map(|s| s.0.as_str()), Some(label));
}
/// One frame, A pressed every `every` frames.
fn frame(app: &mut App, n: u32, every: u32) {
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    if n % every == 0 {
        keys.press(KeyCode::Space);
    }
    app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(16));
    app.update();
}

/// The Pewter Museum's AERODACTYL exhibit through the real path, no window (A on its sign, the field's own update, its own script,
/// the view's own tracker): the camera's close view (the real resource) opens at OpenMuseumFossilPic, stays while the text runs under
/// it, closes at CloseMuseumFossilPic, and the world's camera is back.
#[test]
fn a_fossil_exhibit_is_shown_exactly_while_firered_s_script_shows_its_picture() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let mut app = museum(&world, AERODACTYL);
    read(&mut app, &world, AERODACTYL);
    let (mut opened, mut said, mut closed) = (None, None, None);
    let mut camera_with_text = false;
    for n in 0..4000u32 {
        frame(&mut app, n, 8);
        let field = app.world().resource::<Field>();
        let simulation = app.world().resource::<Simulation>();
        let view = app.world().resource::<super::super::exhibit::View>();
        let open = field.exhibit().map(str::to_string);
        // The tracker and the field agree frame by frame: the camera's close view is there exactly while a thing is shown.
        assert_eq!(view.closeup.is_some(), open.is_some(), "frame {n}");
        if open.is_some() && opened.is_none() {
            opened = Some(n);
            assert_eq!(open.as_deref(), Some("thing_museum_aerodactyl"), "the exhibit's model, by the species the script named");
        }
        if let Some((_, pages, i)) = &simulation.game.dialogue {
            if pages.get(*i).is_some_and(|p| p.contains("AERODACTYL Fossil")) && said.is_none() {
                said = Some(n);
                camera_with_text = view.closeup.is_some();
            }
        }
        if opened.is_some() && open.is_none() && closed.is_none() {
            closed = Some(n);
            assert!(view.closeup.is_none(), "the world's camera is back");
        }
        if closed.is_some() && !field.active() {
            break;
        }
    }
    let (opened, said, closed) = (opened.expect("the view opens"), said.expect("FireRed's text runs"), closed.expect("the view closes"));
    assert!(opened <= said && said < closed, "opened {opened}, text {said}, closed {closed}");
    assert!(camera_with_text, "the camera is framing the exhibit while its text is said");
    assert!(app.world().resource::<Field>().exhibit().is_none() && app.world().resource::<super::super::exhibit::View>().closeup.is_none());
}

/// What a script opened ends with it, however it ends: cut short while the view is up (I'm stuck), the next script that starts finds
/// no view, and no camera of the old one.
#[test]
fn a_script_cut_short_leaves_no_view_for_the_next() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let other = world.map("pewter_museum").signs.iter().map(|s| s.script.clone()).find(|s| s != AERODACTYL && !s.contains("Fossil") && !s.contains("Amber")).expect("another sign");
    let mut app = museum(&world, AERODACTYL);
    read(&mut app, &world, AERODACTYL);
    let mut n = 0;
    while app.world().resource::<Field>().exhibit().is_none() {
        frame(&mut app, n, 8);
        n += 1;
        assert!(n < 2000, "the view opens");
    }
    assert!(app.world().resource::<super::super::exhibit::View>().closeup.is_some());
    // Cut short: the game's own "I'm stuck".
    app.world_mut().resource_scope(|world, mut field: Mut<Field>| {
        world.resource_scope(|world, mut simulation: Mut<Simulation>| {
            let mut session = world.resource_mut::<Session>();
            field.abandon(&mut simulation, &mut session.state);
        });
    });
    assert!(app.world().resource::<Field>().exhibit.is_none(), "the field no longer holds the exhibit");
    // The next script (another sign) runs with no view.
    {
        let mut simulation = app.world_mut().resource_mut::<Simulation>();
        simulation.game.field_scripts = true;
        simulation.game.pending_script = Some((other.clone(), String::new()));
        simulation.game.script_locked = true;
    }
    for k in 0..200 {
        frame(&mut app, k, 8);
        assert!(app.world().resource::<Field>().exhibit().is_none() && app.world().resource::<super::super::exhibit::View>().closeup.is_none(), "frame {k}");
    }
}
