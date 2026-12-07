//! `mod seeker_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;
use super::super::vs_seeker_scene::{self, VsSeekerScene};
use firered_native_prototype::Cell;

const FLAG_GOT_VS_SEEKER: u16 = 0x292;
/// BEN (trainer 89, Route3_EventScript_Ben), who has a stronger team 101 from the VS SEEKER's first slot.
const BEN: u16 = 89;
const BEN_LOCAL: u16 = 9;
const BEN_2: u16 = 101;

fn route3() -> App {
    let mut app = super::chooser_tests::app_in("Route3", &[("CHARMANDER", 50)], &[FLAG_GOT_VS_SEEKER, 0x500 + BEN], &[]);
    app.init_resource::<VsSeekerScene>().add_systems(Update, vs_seeker_scene::drive);
    // RED stands beside BEN, with every other trainer of Route 3 who is in reach unfought.
    app.world_mut().resource_mut::<Preferences>().actor_scenes = true;
    let mut sim = app.world_mut().resource_mut::<Simulation>();
    sim.game.position = Cell(17, 5);
    sim.game.facing = Cell(0, -1);
    app
}
fn frame(app: &mut App, press: bool) {
    app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    if press {
        keys.press(KeyCode::Space);
    }
    drop(keys);
    app.update();
}
fn use_device(app: &mut App) -> bool {
    app.world_mut().resource_scope(|world, mut scene: Mut<VsSeekerScene>| {
        let sim = world.resource::<Simulation>();
        vs_seeker_scene::use_it(world.resource::<Session>(), sim, &mut scene)
    })
}
fn run_use(app: &mut App) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..1000 {
        frame(app, false);
        if let Some((_, pages, _)) = &app.world().resource::<Simulation>().game.dialogue {
            let all = pages.join(" | ");
            if said.last() != Some(&all) {
                said.push(all);
            }
        }
        if !app.world().resource::<VsSeekerScene>().busy() {
            break;
        }
    }
    said
}

/// T-6: a battery of 99 says how many steps are missing and changes nothing; indoors the device is refused.
#[test]
fn a_battery_not_full_says_the_steps_still_needed() {
    let mut app = route3();
    app.world_mut().resource_mut::<Session>().state.vs_seeker.battery = 99;
    assert!(use_device(&mut app), "on a route the use begins");
    let said = run_use(&mut app);
    assert!(said.iter().any(|l| l.contains("battery: 1")), "{said:?}");
    let session = app.world().resource::<Session>();
    assert_eq!(session.state.vs_seeker.battery, 99);
    assert!(!app.world().resource::<Simulation>().game.script_locked);
}

/// T-3, T-6 and T-9: a full battery beside BEN (fought, the device in hand): the use empties the battery and BEN answers "X" or
/// "!!" (the draw), the rest in reach "!"; a trainer made ready then fights his stronger team when talked to, and a win sets that
/// team's flag and takes his readiness away.
#[test]
fn the_device_shows_the_marks_and_a_ready_trainer_is_rematched() {
    let mut app = route3();
    app.world_mut().resource_mut::<Session>().state.vs_seeker.battery = 100;
    assert!(use_device(&mut app));
    run_use(&mut app);
    {
        let state = &app.world().resource::<Session>().state;
        assert_eq!(state.vs_seeker.battery, 0, "the use empties the battery whatever the answers");
        assert!(!app.world().resource::<Simulation>().game.script_locked, "RED is free");
        let kind = app.world().resource::<Field>().actors.actors.iter().find(|a| a.object.local_id == BEN_LOCAL).map(|a| a.emote_kind).unwrap();
        assert_eq!(state.vs_seeker.is_ready(BEN_LOCAL), kind == firered_native_prototype::actors::EMOTE_DOUBLE_EXCLAMATION, "the mark and the state agree");
        assert!(kind != 0, "BEN, fought, answers X or !!, never !");
    }
    // BEN is made ready (the 30 percent the draw gave him is not left to chance), and A on him begins the rematch.
    app.world_mut().resource_mut::<Session>().state.vs_seeker.mark(BEN_LOCAL, 1);
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        sim.game.position = Cell(17, 5);
        sim.game.facing = Cell(0, -1);
        let world = sim.world.clone();
        sim.game.interact(&world);
        assert_eq!(sim.game.pending_script.as_ref().map(|s| s.0.as_str()), Some("Route3_EventScript_Ben"));
    }
    for n in 0..3000 {
        frame(&mut app, n % 4 == 0);
        if app.world().resource::<super::super::battle_screen::Screen>().active {
            break;
        }
    }
    assert!(app.world().resource::<super::super::battle_screen::Screen>().active, "the rematch began: {}", app.world().resource::<Field>().waiting_on());
    assert!(app.world().resource::<Field>().waiting_on().contains(&format!("trainer: {BEN_2}")), "{}", app.world().resource::<Field>().waiting_on());
    // The win: the end of the battle as the field reads it.
    {
        let mut screen = app.world_mut().resource_mut::<super::super::battle_screen::Screen>();
        screen.battle.winner = Some(0);
        screen.active = false;
    }
    for n in 0..1200 {
        frame(&mut app, n % 4 == 0);
        if app.world().resource::<Session>().state.events.flag_get(0x500 + BEN_2) {
            break;
        }
    }
    let state = &app.world().resource::<Session>().state;
    assert!(state.events.flag_get(0x500 + BEN_2), "the stronger team is beaten: its flag is set");
    assert!(!state.vs_seeker.is_ready(BEN_LOCAL), "a won rematch takes his readiness away");
}
