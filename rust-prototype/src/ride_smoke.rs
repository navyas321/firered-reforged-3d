//! `--ride-smoke` (R6, design 0.13.0 RD-2 to RD-8), hidden and silent: riding in the field, played with REAL KEY EVENTS through the game's own
//! screens and input, a counted number of frames at a time, and checked against what the game then holds and draws.
//! A Story game on Route 1 with a PIDGEY, an ARCANINE, an ONIX, an AERODACTYL and a RHYHORN in the party:
//! - ENTER, POKéMON, A on the ARCANINE's card: its list reads RIDE (and the PIDGEY's has none); A on RIDE puts RED on that party Pokemon;
//! - the Down arrow held: three steps take the bicycle's ticks (3 x (6+1)), not the walk's;
//! - tall grass ridden until the game starts a real wild battle: the mount is still his through it and after it;
//! - a ledge is jumped (32 ticks); the card of the ridden Pokemon reads GET OFF and A on it gets him off;
//! - the ONIX, the AERODACTYL and the RHYHORN ridden in turn, each in the game's own camera: pictures;
//! - indoors the BAG's USE on the BICYCLE says FireRed's line and nothing changes;
//! - last, Route 3: ridden into a trainer's sight, the "!".
//! Pictures ride-*.png next to the exe; the result to ride-smoke-result.json; exit 1 on failure.
use firered_native_prototype::field_move;
use super::{Preferences, Simulation, bag_screen, battle_screen, field_screen, persistence, ride_field, team_screen};
use bevy::prelude::*;
use firered_native_prototype::Cell;
use firered_native_prototype::core::{OtId, Play, Pokemon};
use std::path::PathBuf;

/// The bicycle's pace, in hundredths of a tick a cell, measured from the tick the first cell was reached to the tick the last was: FireRed's
/// bicycle is MOVE_SPEED_FAST_2, 6 frames a tile with no gap between two steps (event_object_movement.c 8896-8903), so exactly 600 (walking is 1600).
/// The turn of the first press lies before the first cell and is no part of it.
/// The Day Care check's egg hatches this many steps after the walk starts: the cycle counter's round ends at 255 (breeding.rs), the egg has no cycles left, and the
/// walk here turns with the camera and meets the room's walls (171 steps in 40000 frames on 1.3.0), so a whole round (up to 510 steps) did not fit.
pub(crate) const EGG_STEPS_LEFT: u8 = 40;
pub(crate) const EGG_COUNTER_AT_START: u8 = 255 - EGG_STEPS_LEFT;

/// The key of C04's walk to the hatching on frame `t`. While a script holds the player (`held`: EventScript_EggHatch's "Huh?" waits for A) A every 30 frames,
/// as Step::HatchScene presses it (BUG-49dc8ade); else the arrows, turning every 40 frames.
pub(crate) fn hatch_walk_key(t: u32, held: bool) -> Option<KeyCode> {
    if held {
        return (t % 30 == 0).then_some(KeyCode::Space);
    }
    Some(if (t / 40) % 2 == 0 { KeyCode::ArrowRight } else { KeyCode::ArrowLeft })
}
const BICYCLE_PACE: u64 = 600;

/// The cells a held ride goes, counted from the first one it reaches (the pace is read over these).
const RIDE_CELLS: u32 = 8;

/// Hundredths of a tick a cell over `cells` cells reached, the first at tick `first` and the last at tick `last`.
fn ride_pace(first: u64, last: u64, cells: u32) -> u64 {
    (last - first) * 100 / u64::from(cells - 1)
}

/// Notes the ticks of the step under way, if one is: the game's own motion carries its `duration`.
fn note_step(sm: &mut RideSmoke, game: &firered_native_prototype::Game) {
    sm.steps.extend(game.motion.as_ref().map(|m| u64::from(m.duration)));
}

/// The ticks a step on the water takes: the water goes at the run's speed ("Same speed as running", field_player_avatar.c 509-514,
/// PlayerWalkFast = MOVE_SPEED_FAST_1, event_object_movement.c 160): 8 ticks a tile.
const WATER_STEP: u64 = 8;

/// The ticks a step takes on the bicycle: MOVE_SPEED_FAST_2, 6 ticks a tile (the same measure as `BICYCLE_PACE`).
const BICYCLE_STEP: u64 = BICYCLE_PACE / 100;

/// The game's own refusal of the step last asked for (`Game::last_collision`, set by the step it refused: a wall, an impassable tile, the
/// elevation, a person, the world's edge in the sky). A held key that meets one fails by that name, never after a count of frames. A ledge
/// is a jump, not a refusal.
fn refusal(game: &firered_native_prototype::Game) -> Option<firered_native_prototype::Collision> {
    use firered_native_prototype::Collision;
    match game.last_collision {
        Collision::None | Collision::Ledge => None,
        c => Some(c),
    }
}

#[cfg(test)]
mod min_checks_tests {
    use super::{gym_script, signal_checks, weather_script};

    /// The gym smoke has one Scenery step, the weather smoke three Scenery and three Weather steps: neither can pass having checked nothing.
    #[test]
    fn the_picture_only_smokes_must_make_the_checks_their_signal_steps_record() {
        assert_eq!(signal_checks(&gym_script()), 1);
        assert_eq!(signal_checks(&weather_script()), 6);
    }
}

#[cfg(test)]
mod flight_checks_tests {
    use super::{flight_script, old_screens_script, Step};

    /// The flight smoke asks for seven checks (`min_checks`): its script must record all seven, the last the closed sky turning him round.
    /// (D-565 took the held-X landing out of the game: its eighth check stayed in the smoke and a run could never reach eight.)
    #[test]
    fn the_old_screens_script_takes_each_screens_still_and_makes_its_checks() {
        let script = old_screens_script();
        let shots: Vec<&str> = script.iter().filter_map(|s| if let Step::Shot(n) = s { Some(*n) } else { None }).collect();
        for want in ["ride-help-01-welcome", "ride-help-02-topics", "ride-ttv-01-lessons", "ride-recap-01", "ride-recap-02", "ride-recap-03-field"] {
            assert!(shots.contains(&want), "{want}: {shots:?}");
        }
        assert!(script.iter().all(|s| !matches!(s, Step::Check(n) if !n.starts_with("old: "))), "every check has its arm");
    }

    #[test]
    fn the_flight_script_records_the_seven_checks_it_asks_for() {
        let names: Vec<&str> = flight_script().iter().filter_map(|s| if let Step::Check(n) = s { Some(*n) } else { None }).collect();
        assert_eq!(names.len(), 7, "{names:?}");
        assert_eq!(names.last().copied(), Some("a closed sky turns him round"));
    }
}

#[cfg(test)]
mod road_tests {
    use super::{cyclingroad_script, road_checks, road_way, Step};
    use firered_native_prototype::{Cell, World};

    /// C19: the smoke asks for every check its script makes, and the walks it is told to make exist over the maps (Route 16's west end down
    /// Route 17 to Route 18's gate), people left out.
    #[test]
    fn the_cycling_road_script_has_its_checks_and_its_ways() {
        let script = cyclingroad_script();
        assert_eq!(road_checks(&script), 15);
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let nobody = Default::default();
        // Where he stands, when the script says so: a held key (`Walk`) names only the columns it ends in, and the walks after it are the next test's.
        let mut at = Some(("route16".to_string(), Cell(19, 13)));
        for step in &script {
            match step {
                Step::Place(map, x, y, _) => at = Some((map.to_string(), Cell(*x, *y))),
                Step::Walk(..) => at = None,
                Step::WalkTo(map, x, y) => {
                    if let Some(from) = &at {
                        assert!(road_way(&world, (&from.0, from.1), world.map(&from.0).elevation(from.1), (map, Cell(*x, *y)), &nobody).is_some(), "no way from {from:?} to {map} {x},{y}");
                    }
                    at = Some((map.to_string(), Cell(*x, *y)));
                }
                _ => {}
            }
        }
    }

    /// C19: every walk the script tells him to make is walked by the game's own steps, gates and their doors included: the held keys and the
    /// chosen ways arrive (the attendants' scripts are not run here: they are the field's tests').
    #[test]
    fn the_cycling_road_scripts_walks_arrive_through_the_gates() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route16");
        let nobody = Default::default();
        let mut walks = 0;
        for step in cyclingroad_script() {
            match step {
                Step::Place(map, x, y, facing) => {
                    game = firered_native_prototype::Game::new(&world, map);
                    game.position = Cell(x, y);
                    game.facing = facing;
                }
                // The turnings back are the field's; every `Walk` and `WalkTo` must arrive.
                Step::Walk(..) | Step::WalkTo(..) => {
                    walks += 1;
                    let arrived = |g: &firered_native_prototype::Game| match step {
                        Step::Walk(_, m, lo, hi) => g.map == m && (lo..=hi).contains(&g.position.0) && g.motion.is_none(),
                        Step::WalkTo(m, x, y) => g.map == m && g.position == Cell(x, y) && g.motion.is_none(),
                        _ => unreachable!(),
                    };
                    for n in 0.. {
                        if arrived(&game) {
                            break;
                        }
                        assert!(n < 20_000, "{step:?}: stands on {} at {:?}", game.map, game.position);
                        let direction = match step {
                            Step::Walk(k, ..) => Some(match k {
                                bevy::prelude::KeyCode::ArrowLeft => firered_native_prototype::WEST,
                                bevy::prelude::KeyCode::ArrowRight => firered_native_prototype::EAST,
                                bevy::prelude::KeyCode::ArrowUp => firered_native_prototype::NORTH,
                                _ => firered_native_prototype::SOUTH,
                            }),
                            Step::WalkTo(m, x, y) => road_way(&world, (game.map.as_str(), game.position), game.collision_elevation(&world), (m, Cell(x, y)), &nobody),
                            _ => None,
                        };
                        game.tick(&world, firered_native_prototype::Input { direction, ..Default::default() });
                    }
                }
                _ => {}
            }
        }
        assert!(walks >= 8, "the script walks through both gates: {walks}");
    }
}

#[cfg(test)]
mod pace_tests {
    use super::{ride_pace, BICYCLE_PACE, BICYCLE_STEP, RIDE_CELLS, WATER_STEP};

    /// A cell every 6 ticks reads exactly 600 over the ride's cells; a gap tick a tile (7) or a walk (16) does not.
    #[test]
    fn the_bicycles_pace_is_exactly_six_ticks_a_tile() {
        let over = |per_tile: u64| ride_pace(50, 50 + per_tile * u64::from(RIDE_CELLS - 1), RIDE_CELLS);
        assert_eq!(over(6), BICYCLE_PACE);
        assert_ne!(over(7), BICYCLE_PACE);
        assert_ne!(over(16), BICYCLE_PACE);
    }

    /// The exact step values come from FireRed's movement table: the bicycle's 6 ticks a tile is its pace (600 hundredths), the water's 8 is the
    /// run's (MOVE_SPEED_FAST_1, a tick more than the bicycle's two, a tick fewer than walking's 16 over two), and no count in between passes.
    #[test]
    fn the_step_values_are_the_movement_tables_exactly() {
        assert_eq!(BICYCLE_STEP, 6);
        assert_eq!(WATER_STEP, 8);
        assert_eq!(BICYCLE_STEP * 100, BICYCLE_PACE);
    }
}
/// The pictures a run took that are flat, named: a blank still must never let a capture or a tour report PASS.
use super::flat_check::flat_pictures;

/// What the Easy Chat screen shows at a picture of the `easychat` ride smoke (easy_chat_flow.rs).
#[derive(Clone, Copy, Debug)]
enum EasyChatIs {
    /// The four places, the cursor on the first, the words it opened with.
    Places,
    /// The group grid.
    Groups,
    /// The ABC grid (SELECT), its cursor on A.
    Abc,
    /// The words of letter A, from the first.
    LetterA,
    /// The second page of them (SELECT: four rows on).
    SecondPage,
    /// The OK question (START) with its YES/NO, YES chosen, and no other panel over the screen.
    OkQuestion,
}

/// One thing the script does; the frames between two steps are counted by the steps themselves.
#[derive(Clone, Debug)]
enum Step {
    Wait(u32),
    /// The map's weather is up on the screen (weather_screen::Weather::shown_on): its shade, and a fog's layer with its picture loaded.
    Weather,
    /// A party and a bag, Story, Route 1.
    Setup,
    Press(KeyCode),
    Shot(&'static str),
    Place(&'static str, i32, i32, Cell),
    /// 0.18.0 (`FR3D_RIDE_SMOKE=look45`): he stands on this map at this cell (the place was built and entered).
    Stands(&'static str, i32, i32),
    /// FLASH used (FLAG_SYS_FLASH_ACTIVE): Rock Tunnel is lit, so its walls can be seen.
    FlashOn,
    Check(&'static str),
    /// The card's menu to the Pokemon in this slot: ENTER, POKéMON, down, A (the cards), A (its list).
    OpenCard(usize),
    /// B this many times (back out of the lists and the menu).
    Back(u32),
    /// Right this many times in the list, then A (RIDE or GET OFF).
    Pick(usize),
    /// Hold a direction until three cells are gone, counting the game's ticks.
    WalkThree(KeyCode),
    /// Walk the arrow into tall grass back and forth until a wild battle starts (a frame budget).
    GrassUntilBattle,
    /// The battle ends (the game's own result is not the point here); a frame later the field is back.
    EndBattle,
    /// Hold a direction until a ledge jump is under way, then take the picture.
    HoldUntilJump(KeyCode, &'static str),
    /// Hold a direction until a trainer has seen him, then take the picture.
    HoldUntilSeen(KeyCode, &'static str),
    /// The map's scripts on (a trainer's sight is a script of the field; the run's other steps are without).
    ScriptsOn,
    /// Until the map's Let's Go scenery is drawn (its scenes built and fitted): a picture before that shows the kit's stand-in trees.
    Scenery,
    /// Stand on Route 3 on a cell in line with a trainer who stands still, two cells beyond his sight, and walk toward him.
    ToTrainer,
    /// The BAG, to the BICYCLE and USE.
    UseBicycle,
    /// RD-7 (`FR3D_RIDE_SMOKE=bicycle`): a party of `PIDGEY` alone, or with the ARCANINE too, the BICYCLE in the bag, Story, Route 1.
    SetupBicycle(bool),
    /// Flight: until the game's own flight state says the rise has ended (the sky is there and not moving).
    SkyAtRest,
    /// Flight: until the landing has ended (no sky any more).
    SkyLanded,
    /// RD-7: ride `RIDE_CELLS` cells in a direction, the picture taken on the way, the game's ticks of the first and last cell read for the pace.
    RideHold(KeyCode, &'static str),
    /// RD-7: the BICYCLE used as the BAG's USE does it (FieldUseFunc_Bike), asked of the field directly.
    BikeAsk,
    /// The card's RIDE for the Pokemon in this party slot (D-565: the bicycle is only ever the item's, so a Pokemon is asked for by its slot).
    RideSlot(usize),
    /// Until the field has answered the ride: he is on the mount and its scene is ready (or failed, said by name), or a line is up
    /// (the refusal, said by name: C02's runs 224847 and 163417 never took off and only their pictures showed why).
    Mounted,
    /// C19 (`FR3D_RIDE_SMOKE=cyclingroad`): a Story game with an ARCANINE, every trainer of the road already beaten; `true` puts the BICYCLE in the bag.
    SetupRoad(bool),
    /// C19: hold the key until he stands on this map with x in this range (a door, a gate's row). Lines on the way are read on.
    Walk(KeyCode, &'static str, i32, i32),
    /// C19: walk to this cell of this map, the keys chosen over the maps' own cells (`road_way`).
    WalkTo(&'static str, i32, i32),
    /// C19: hold the key until the attendant stops him; his lines are read to the end: they must name CYCLING ROAD (pictured there), and he is still
    /// in the gate, as he came (on foot or on the ARCANINE), the road not entered.
    TurnedBack(KeyCode, &'static str, &'static str),
    /// C19: no key at all for a second and a half: where the slope takes him.
    LetGo,
    /// 0.17.0 (`FR3D_RIDE_SMOKE=surf`): a Story game with a LAPRAS in the team, the badges of SURF and STRENGTH and their two HMs in the bag.
    SetupSurf,
    /// Hold a direction until one cell is gone on the water, counting the game's ticks.
    SurfStep(KeyCode),
    /// Hold a direction until he is on foot again (the jump onto the land), with a frame budget.
    HoldUntilLand(KeyCode),
    /// Hold a direction at the boulder: until the boulder has taken its step (a frame budget); the picture is taken half way through the push.
    PushBoulder(KeyCode, &'static str),
    /// 0.17.0 (`FR3D_RIDE_SMOKE=seeker`): a Story game on Route 3 beside BEN (fought), the VS SEEKER in the bag, its battery full.
    SetupSeeker,
    /// `FR3D_RIDE_SMOKE=oldscreens` (BUG-60070986): a Story game in Pallet Town with the TEACHY TV in the KEY ITEMS pocket.
    SetupOld,
    /// The BAG, to the TEACHY TV and USE (as `UseSeeker`).
    UseTv,
    /// Hold a direction until the field is on this map (a door walked through).
    HoldToMap(KeyCode, &'static str),
    /// The quest log's recap begins, as Continue begins it.
    Recap,
    /// Until the recap has ended.
    UntilRecapOver,
    /// The BAG, to the VS SEEKER and USE (the start menu's own rows, then the pocket, A, A on USE).
    UseSeeker,
    /// Wait until the device's scene has ended and the field is free (A on any line it says).
    Dismiss,
    /// The battery is full again (a save's value: a hundred steps walked).
    Charge,
    /// Until BEN has his mark over his head (the effect ended and the trainers answered), so the picture shows it.
    UntilMarked,
    /// The picture of BEN's mark, taken on the frame it is up: waits for his emote counter and his mark parts shown, checks they stand
    /// above the ground and inside the camera's picture (the mark lasts 60 game ticks, a second of the clock: a count of frames can miss it).
    ShotMark(&'static str),
    /// Stand a little way from BEN, facing north, where the camera sees him and the marks over his head.
    StandByBen,
    /// Until the use has emptied the battery (the effect has run its frames).
    UntilEmpty,
    /// Skip this many steps ahead when BEN is ready for a rematch.
    SkipIfBenReady(usize),
    /// BEN's cell and the key at him: stand beside him facing him.
    FaceBen,
    /// A press, then wait for the rematch's battle to begin.
    UntilBattle,
    /// The rematch is won as the field reads it.
    WinBattle,
    /// 0.17.0 (`FR3D_RIDE_SMOKE=daycare`): a Story game with a CHARMANDER and a PIDGEY of level 5 in Route 5's Day Care.
    SetupDayCare,
    /// Stand beside the person whose script this is, facing him, and press A.
    TalkTo(&'static str),
    /// Run a script by its label, as the field starts one.
    RunScript(&'static str),
    /// A pressed every few frames until the script has ended and the field is free (the questions are answered by their first row, the
    /// chooser by its first Pokemon).
    Mash,
    /// Walk left and right in the room until the Day Care has counted this many steps.
    WalkUntilSteps(u32),
    /// C04 (`FR3D_RIDE_SMOKE=daycare`), Four Island's Day Care: a Story game with a male and a female PIDGEY (another trainer's and his own: the 70 score) and a
    /// CHARMANDER, in Four Island's Day Care room.
    SetupBreeding,
    /// Walk left and right until FLAG_PENDING_DAYCARE_EGG is set (the man has an Egg: ShouldEggHatch counts every step the field takes).
    WalkUntilEggWaiting,
    /// The Egg in the team has this many egg cycles left (each is 256 steps; PIDGEY's own count of 15 is breeding.rs's unit tests', the walk is the hatch).
    SetEggCycles(u8),
    /// Walk left and right until the Egg's hatching scene begins.
    WalkUntilHatch,
    /// The hatching scene: pictured while the egg wobbles and when "hatched from the EGG!" stands, A on that line, NO to the nickname, until it is over.
    HatchScene,
    /// 0.17.0 (`FR3D_RIDE_SMOKE=daycare`): the Move Deleter's room: the CHARMANDER knows CUT, SCRATCH, GROWL and EMBER.
    SetupDeleter,
    /// 0.17.0 (`FR3D_RIDE_SMOKE=fame`): a Story game with the FAME CHECKER in the bag, at the foot of the sign of OAK's lab in Pallet Town.
    SetupFame,
    /// 0.22.0 (`FR3D_RIDE_SMOKE=easychat`): the profile's Easy Chat screen opens with no script behind it, and keys are pressed on it.
    EasyChatOpen,
    /// A key on the Easy Chat screen, pressed once the screen reads keys again (Task_RunEasyChat state 1, the last key's command over:
    /// a key pressed while a command runs is not read, as in FireRed).
    EasyChatKey(KeyCode),
    /// Once the Easy Chat screen reads keys again: what it shows is checked, then the picture is taken.
    EasyChatShot(&'static str, EasyChatIs),
    /// Until the screen is left and the script shows the profile (ShowEasyChatMessage): the words made are saved and are what it says.
    EasyChatSaid,
    /// A key at the sign: the player faces it and presses A.
    SignA,
    /// The BAG, to the FAME CHECKER and USE (the start menu's own rows, then the pocket, A, A on USE).
    UseFame,
    /// 0.18.0 (`FR3D_RIDE_SMOKE=flight`): a Story game with a CHARIZARD in the team, the THUNDERBADGE and the HM of FLY in the bag.
    SetupFlight,
    /// `FR3D_RIDE_SMOKE=scent`: SWEET SCENT's red at its full (8 of 16), on or off (the field's own `sweet_use`).
    Scent(bool),
    /// `FR3D_RIDE_SMOKE=fieldmoves`: a Story game with a CHANSEY (SOFTBOILED) at full HP, a PIDGEY at a third of its HP and an ABRA
    /// (TELEPORT); the last healing spot is VIRIDIAN CITY's.
    SetupFieldMoves,
    /// On an open card: HM, then the field move `k` in its list, A (by what the screen shows).
    UseFieldMove(usize),
    /// In SOFTBOILED's chooser: the cursor to slot n, A (a chooser that never opens is read at the line's job check, which names this step from the run's log).
    ChooseCard(usize),
    /// TELEPORT has ended: the field's teleport is over and the player is free again (a run that never gets there is read at the line's job
    /// check, which names this step from the run's log).
    TeleportDone,
    /// The player's model is drawn (a person model of the player, shown).
    PlayerDrawn,
    /// The scene camera is exactly where it was a frame ago: the third-person rig eases toward its goal and, once there, stops (a fixed point,
    /// no distance to choose); a camera that never stops fails after 1500 frames.
    CamSteady,
    /// Remember the camera's place (the still taken now).
    CamMark,
    /// 0.18.0 (`FR3D_RIDE_SMOKE=tourall`): the map tour. Every map reachable from the player's bedroom by warps and connections (read from the map
    /// data, none listed by hand), each entered at its spawn cell and pictured from four sides and above (tour-<map>-n|e|s|w|top.png); the
    /// runner makes one contact sheet per map from them. `FR3D_TOUR_FROM` and `FR3D_TOUR_COUNT` cut the list into batches.
    TourAll,
    /// 0.18.0 (`FR3D_RIDE_SMOKE=status`): a Story game with a poisoned CHARMANDER and an ANTIDOTE in the bag, on Route 1's grass.
    SetupPoison,
    /// The BAG's own rows to the ANTIDOTE, then A on it and A on USE (the team chooser opens; the Pokemon is chosen by the next step).
    UseAntidote,
    /// 0.18.0 (`FR3D_RIDE_SMOKE=trainerlook`): a Story game on Route 3 with BEN not yet fought (his sight runs: he walks up to the player).
    SetupTrainer,
    /// Stand where the trainer's sight ends, facing him (trainer_see.c CheckTrainer / GetTrainerApproachDistance: he sees the player up to
    /// trainerSight tiles ahead of the way he faces, and walks up the tiles between): the place is made at once, so his sighting starts from it.
    IntoSight,
    /// A picture of the trainer's sighting, taken on the first frame the scene is at that point (Sight) with the camera standing where it stood a
    /// frame ago and no pipeline waiting to be made. A scene that moves past that point first is a failed check, never a picture of another point.
    SightShot(Sight, &'static str),
    /// A on the trainer's talk until his battle has begun (the battle's own flag, no count of frames).
    TalkUntilBattle,
    /// 0.18.0 (`FR3D_RIDE_SMOKE=capture`): one picture at each place a list names (the census's world-look records): the file `FR3D_CAPTURE_LIST`,
    /// a line per picture `name|map|x|y`, each placed and pictured as `<name>.png`.
    Capture,
    /// 0.18.0 (`FR3D_RIDE_SMOKE=follower`): a Story game with a PIDGEY that follows him, on Route 1.
    SetupFollower,
    /// 0.18.0 (`FR3D_RIDE_SMOKE=clock`): hold the game's hour (the hidden `--hour` switch, set by the script) and let the light settle.
    SetHour(f32),
    /// The party's slot becomes the follower (follower::choose): the README's follower still.
    MakeFollower(usize),
    /// battle-152-plus-pictures-census (`FR3D_RIDE_SMOKE=cards`): a Story game with an UNOWN of the letter B first (UNOWN's own personality
    /// draw, fr_forms::unown::personality_for) and a CHIKORITA that follows him, on Route 1: two looks with no model, drawn as FireRed's pictures.
    SetupCards,
    /// Hold a key for this many frames (a direction to fly).
    Hold(KeyCode, u32),
    /// Hold a key until he has moved this many cells from where the hold began and stands still (C01: a hold by frames is not by the game's clock,
    /// and on the grid a new direction first turns him in place); a hold that never moves him fails by name after 600 frames.
    HoldMoves(KeyCode, u32),
    /// Hold a key until the game answers: a line comes up or the map changes (not a fixed count, so the walk's length does not matter). A step
    /// the game refuses with no line (`refusal`) fails by name; the world's edge is such a refusal, so the hold always ends.
    HoldUntilAnswer(KeyCode),
    /// Hold a key until the game refuses the next step (`refusal`: the shore stops a low flyer as it stops a walker) with him standing still.
    HoldUntilRefused(KeyCode),
    /// Hold a key until he stands still over a water cell; a step the game refuses on the way fails by name.
    HoldUntilOverWater(KeyCode),
    /// Until a line is up (the game's answer to the press before it).
    UntilLine,
    /// Hold a key until he stands over the tile he rose from (a landing there is always allowed, FL-13); if the sky is gone before that the step
    /// fails by name.
    HoldUntilHome(KeyCode),
}

/// The points of a trainer's sighting (field_screen's Sighting, trainer_see.c's approach): his "!" shows, he walks up, his talk is in the box.
#[derive(Clone, Copy, Debug)]
enum Sight {
    Exclaim,
    Walking,
    Talk,
}

/// Whether the picture of a sighting's point is taken now, `frames` after its step began. His talk waits for a camera that stands still (the same place two
/// frames running). While his "!" shows and while he walks up the camera turns to him and follows him, so it never stands still: those two are
/// taken a few frames in, when it has turned to him.
fn sight_picture_due(point: Sight, frames: u32, still: bool) -> bool {
    match point {
        Sight::Exclaim => still || frames >= 20,
        Sight::Walking => still || frames >= 4,
        Sight::Talk => still,
    }
}

/// The trainer of Route 3 the trainer steps look at: `FR3D_TRAINER_LOCAL` (8 = bug catcher COLTON with the net, 5 = GREG), BEN (9) when unset.
fn trainer_local() -> u16 {
    match std::env::var("FR3D_TRAINER_LOCAL") {
        Ok(v) => v.parse().unwrap_or_else(|_| panic!("FR3D_TRAINER_LOCAL={v:?} is not a trainer's local id (a number)")),
        Err(_) => 9,
    }
}

#[derive(Resource, Default)]
pub(super) struct RideSmoke {
    /// C19: the attendant's lines of the turning back under way.
    said: String,
    /// The map `HoldUntilAnswer` started on.
    hold_map: String,
    result: Option<PathBuf>,
    script: Vec<Step>,
    cam_last: Option<Vec3>,
    cam_still: u32,
    cam_mark: Option<Vec3>,
    at: usize,
    t: u32,
    /// The frames in which nothing was loading: `frames` counts these only (smoke_clock.rs, D-946).
    clock: super::smoke_clock::Frames,
    frames: u32,
    /// The game's tick count and place when a walk started.
    ticks_from: u64,
    cell_from: Option<Cell>,
    /// The last cell a held walk stood still on, and the tick it got there (RideHold: a wall stops a held key, and the time stuck there is no part of the speed).
    cell_last: Option<Cell>,
    ticks_arrived: u64,
    /// RideHold: the cells reached, the tick the first seen was reached, and the count at that one.
    cells_ridden: u32,
    ticks_first: u64,
    cells_first: u32,
    /// The key pressed this step (released next frame), and the sub-step inside a multi-key step.
    sub: u32,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
    /// The pictures asked for and not yet written (flat_check::captured): no step runs, and the run never finishes, while one is.
    unsaved: Vec<PathBuf>,
    /// TourAll: the view's camera has been turned (a cut asked for), and its picture asked for.
    view_turned: bool,
    view_shot: bool,
    walked: Option<u64>,
    /// The ticks a step takes, as the game's own motion carries them (`duration`), of every step the frames of the last SurfStep / WalkThree
    /// saw under way (`note_step`): the distinct values, so a frame that ran two ticks over the gap between two held steps costs no step.
    steps: std::collections::BTreeSet<u64>,
    battle_seen: bool,
    /// A trainer's sight began (seen in whatever step it came: the placement itself may be in a trainer's line).
    sighted: bool,
    /// The key that walks toward the trainer ToTrainer chose.
    chase: Option<KeyCode>,
    done: bool,
    /// The boulder's cell when the push began, and where it stands once it has moved.
    boulder_from: Option<Cell>,
    boulder_to: Option<Cell>,
    /// The push began (the player walked in place for the game's frames).
    push_seen: bool,
    /// Frames the field has been free in a row (Dismiss).
    free_for: u32,
    /// TalkTo: the talk key went in (on a quiet field) since the step began; only then is a dialogue or script the talk's.
    talk_pressed: bool,
    /// What the run noted for its checks (the money and the experience before).
    money: u32,
    /// Checks the script must have made to pass.
    min_checks: usize,
    /// The hour the script holds (SetHour), for the clock checks.
    hour: f32,
    /// The map tour: the maps to visit, the place in the list, the maps pictured and the maps that could not be.
    tour: Vec<String>,
    tour_i: usize,
    tour_reachable: usize,
    tour_all: Vec<String>,
    tour_reached: Vec<String>,
    tour_failed: Vec<(String, String)>,
    /// The warps of the tour's maps with no door or marker drawn (D-563: `rooms::warps_without_marker`), as (map, x, z, to).
    tour_warp_gaps: Vec<(String, i32, i32, String)>,
    /// The `easychat` run: the profile its keys make (the word under the cursor on the second page in the first place).
    easy_chat_words: Vec<u16>,
}

impl RideSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("bicycle") {
            return Self { result: enabled.then_some(result), script: bicycle_script(), min_checks: 5, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("surf") {
            return Self { result: enabled.then_some(result), script: surf_script(), min_checks: 5, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("oldscreens") {
            let script = old_screens_script();
            let min_checks = signal_checks(&script) + script.iter().filter(|s| matches!(s, Step::Check(_))).count();
            return Self { result: enabled.then_some(result), script, min_checks, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("seeker") {
            return Self { result: enabled.then_some(result), script: seeker_script(), min_checks: 5, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("tower0172") {
            return Self { result: enabled.then_some(result), script: tower0172_script(), min_checks: 8, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("look45") {
            return Self { result: enabled.then_some(result), script: look45_script(), min_checks: 8, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("look19") {
            return Self { result: enabled.then_some(result), script: look19_script(), min_checks: 12, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("tour") {
            return Self { result: enabled.then_some(result), script: tour_script(), min_checks: 19 + 19 + 7, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("trainerlook") {
            return Self { result: enabled.then_some(result), script: trainer_script(), min_checks: 4, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("cyclingroad") {
            let script = cyclingroad_script();
            let min_checks = road_checks(&script);
            return Self { result: enabled.then_some(result), script, min_checks, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("status") {
            return Self { result: enabled.then_some(result), script: status_script(), min_checks: 3, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("capture") {
            return Self { result: enabled.then_some(result), script: vec![Step::Wait(40), Step::SetupFame, Step::Wait(60), Step::Capture], min_checks: 1, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("tourall") {
            return Self { result: enabled.then_some(result), script: vec![Step::Wait(40), Step::SetupFame, Step::Wait(60), Step::TourAll], min_checks: 1, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("readme") {
            return Self { result: enabled.then_some(result), script: readme_script(), min_checks: 1, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("cards") {
            return Self { result: enabled.then_some(result), script: cards_script(), min_checks: 3, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("follower") {
            return Self { result: enabled.then_some(result), script: follower_script(), min_checks: 6, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("clock") {
            return Self { result: enabled.then_some(result), script: clock_script(), min_checks: 8, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("weather") {
            return Self { result: enabled.then_some(result), script: weather_script(), min_checks: signal_checks(&weather_script()), ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("look8") {
            return Self { result: enabled.then_some(result), script: look8_script(), min_checks: 19, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("gym") {
            return Self { result: enabled.then_some(result), script: gym_script(), min_checks: signal_checks(&gym_script()), ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("daycare") {
            return Self { result: enabled.then_some(result), script: daycare_script(), min_checks: 8, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("fame") {
            return Self { result: enabled.then_some(result), script: fame_script(), min_checks: 4, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("easychat") {
            return Self { result: enabled.then_some(result), script: easychat_script(), min_checks: 7, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("scent") {
            return Self { result: enabled.then_some(result), script: scent_script(), min_checks: 1, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("fieldmoves") {
            return Self { result: enabled.then_some(result), script: fieldmoves_script(), min_checks: 2, ..default() };
        }
        if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("flight") {
            return Self { result: enabled.then_some(result), script: flight_script(), min_checks: 7, ..default() };
        }
        let mut script = vec![Step::Wait(40), Step::Setup, Step::Wait(60),
            // The map the run starts on is built before the scenery is known to the field; a placement builds it again with it.
            Step::Place("route1", 12, 30, Cell(0, -1)), Step::Scenery];
        // The ARCANINE (slot 1): RIDE; three steps; grass and a real wild battle; a ledge.
        script.extend([Step::OpenCard(0), Step::Check("the PIDGEY's list has no RIDE"), Step::Back(3), Step::Wait(20)]);
        script.extend([Step::OpenCard(1), Step::Check("the ARCANINE's list reads RIDE"), Step::Shot("ride-01-card-ride")]);
        script.extend([Step::Pick(3), Step::Wait(150), Step::Check("on the ARCANINE"), Step::Shot("ride-02-on")]);
        script.extend([Step::WalkThree(KeyCode::ArrowUp), Step::Check("three steps at the bicycle's ticks"), Step::Shot("ride-03-riding")]);
        script.extend([Step::Place("route1", 11, 8, Cell(0, -1)), Step::Scenery, Step::GrassUntilBattle, Step::Check("a wild battle: the mount is still his"), Step::EndBattle,
            Step::Wait(40), Step::Check("after the battle he is on again"), Step::Shot("ride-04-after-battle")]);
        script.extend([Step::Place("route1", 2, 4, Cell(0, 1)), Step::Scenery, Step::HoldUntilJump(KeyCode::ArrowDown, "ride-05-ledge"), Step::Check("a ledge is a jump of 32 ticks"), Step::Wait(60)]);
        // The big and the small mounts, in the game's own camera.
        // One at a time: the card of a Pokemon offers RIDE only while nobody is ridden, so the one before is got off first.
        script.extend([Step::OpenCard(1), Step::Pick(3), Step::Wait(40), Step::Check("off the ARCANINE")]);
        for (slot, name, check, listed) in [(2, "ride-06-onix", "on the ONIX", "the ONIX's list reads RIDE"), (3, "ride-07-aerodactyl", "on the AERODACTYL", "the AERODACTYL's list reads RIDE"), (4, "ride-08-rhyhorn", "on the RHYHORN", "the RHYHORN's list reads RIDE")] {
            // Where he stands when the card is opened is where RIDE is asked: open ground of Route 1.
            script.extend([Step::Place("route1", 12, 30, Cell(0, -1)), Step::Scenery]);
            script.extend([Step::OpenCard(slot), Step::Check(listed), Step::Pick(3)]);
            script.extend([Step::Wait(90), Step::Check(check), Step::Shot(name)]);
            if slot < 4 {
                script.extend([Step::OpenCard(slot), Step::Pick(3), Step::Wait(40)]);
            }
        }
        // GET OFF on the ridden one's card.
        script.extend([Step::OpenCard(4), Step::Check("the ridden one's list reads GET OFF"), Step::Shot("ride-09-card-get-off"), Step::Pick(3), Step::Wait(40),
            Step::Check("on foot again"), Step::Shot("ride-10-off")]);
        // Indoors the BICYCLE is refused with FireRed's line.
        script.extend([Step::Place("viridian_center", 7, 8, Cell(0, -1)), Step::Scenery, Step::UseBicycle, Step::Wait(30), Step::Check("indoors FireRed's line"), Step::Shot("ride-11-refusal")]);
        // Last: ridden into a trainer's sight on Route 3.
        script.extend([Step::Press(KeyCode::Space), Step::Wait(30), Step::ScriptsOn, Step::Place("route3", 38, 6, Cell(-1, 0)), Step::Scenery, Step::OpenCard(1), Step::Pick(3), Step::Wait(30), Step::ToTrainer, Step::Wait(20)]);
        script.extend([Step::HoldUntilSeen(KeyCode::ArrowLeft, "ride-12-trainer"), Step::Wait(10)]);
        Self { result: enabled.then_some(result), script, min_checks: 14, ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[ride-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
    /// The frames of the step under way for which he has stood on `at` with no line up.
    fn stood_for(&mut self, at: Cell, line_up: bool) -> u32 {
        if self.t <= 1 || line_up || self.cell_last != Some(at) {
            self.cell_last = Some(at);
            self.ticks_arrived = u64::from(self.t);
        }
        self.t - self.ticks_arrived as u32
    }
    /// A step that ran out of frames before its signal: a named failure, so the run does not pass on in silence.
    fn ran_out(&mut self, why: String) {
        let name = format!("{:?} ends", self.script.get(self.at));
        self.check(&name, false, why);
    }
    fn next(&mut self) {
        self.at += 1;
        self.t = 0;
        self.sub = 0;
        // A run is never failed for being slow: one that hangs is read at the line's job check, and this line says which step it is on.
        println!("ride smoke: step {} {:?}", self.at, self.script.get(self.at));
    }
}

/// A walk that moves him nowhere for this many frames has no way (C19: it pushed against a gate's wall to the end of the run).
const STUCK_FRAMES: u32 = 300;

/// RD-7: RED on Let's Go's own bicycle, with no Pokemon to ride and then with one (R6's rule: the Pokemon first). Pictures bike-*.png.
fn bicycle_script() -> Vec<Step> {
    // The made model and RED's clips load a little after the ride starts: each picture waits for them.
    let still = |name: &'static str, face: Cell| [Step::Place("route1", 12, 30, face), Step::Scenery, Step::Shot(name), Step::Wait(10)];
    // COLD: the first frames after the ride starts and after it ends, with no wait for the model.
    let mut v = vec![Step::Wait(40), Step::SetupBicycle(false), Step::Place("route1", 12, 30, Cell(0, -1)), Step::Scenery, Step::Shot("bike-a0-on-foot"), Step::BikeAsk, Step::Wait(2), Step::Shot("bike-a1-mount-f2"), Step::Wait(6), Step::Shot("bike-a2-mount-f8"),
        Step::Wait(15), Step::Shot("bike-a3-mount-f23"), Step::Wait(40), Step::Shot("bike-a4-mount-f63"), Step::Wait(100), Step::Check("on the bicycle"), Step::Check("the bicycle is drawn"), Step::Shot("bike-00-on")];
    v.extend(still("bike-01-idle-side", Cell(1, 0)));
    v.extend(still("bike-02-idle-front", Cell(0, 1)));
    v.extend(still("bike-03-idle-behind", Cell(0, -1)));
    v.extend([Step::Place("route1", 12, 30, Cell(0, -1)), Step::Scenery, Step::RideHold(KeyCode::ArrowUp, "bike-04-route1-riding"), Step::Check("the bicycle's speed")]);
    v.extend([Step::Place("cerulean", 30, 30, Cell(-1, 0)), Step::Scenery, Step::RideHold(KeyCode::ArrowLeft, "bike-05-cerulean-riding"), Step::Check("the bicycle's speed"), Step::Check("the bicycle is drawn")]);
    // The owner's photo (0.17.3): the rider on no bicycle in Vermilion City.
    v.extend([Step::Place("vermilion", 26, 19, Cell(1, 0)), Step::Scenery, Step::Shot("bike-05b-vermilion-still"), Step::RideHold(KeyCode::ArrowRight, "bike-05c-vermilion-riding")]);
    // The owner's find (0.17.3): Vermilion City, with Let's Go's scenery on, RED rode with no bicycle drawn.
    v.extend([Step::Place("vermilion", 14, 14, Cell(1, 0)), Step::Scenery, Step::Check("on the bicycle"), Step::Check("the bicycle is drawn"), Step::Shot("bike-08-vermilion")]);
    v.extend([Step::BikeAsk, Step::Wait(2), Step::Shot("bike-b1-off-f2"), Step::Wait(6), Step::Shot("bike-b2-off-f8"), Step::Wait(50), Step::Check("off the bicycle"), Step::Shot("bike-06-off"), Step::Wait(10)]);
    v.extend([Step::SetupBicycle(true), Step::Wait(30), Step::BikeAsk, Step::Wait(2), Step::Shot("bike-c1-pokemon-f2"), Step::Wait(6), Step::Shot("bike-c2-pokemon-f8"), Step::Wait(142), Step::Check("the Pokemon first"), Step::Shot("bike-07-with-pokemon"), Step::Wait(60)]);
    v
}

/// 0.17.0, FH-5 and FH-6 (SURF and STRENGTH without HMs), played with real key events from where the player starts: at Pallet's pond he
/// faces the water and presses A (no menu, no question); he walks on the water and walks at the land; in the Warden's house he walks
/// at a boulder. Pictures ride-surf-*.png and ride-strength-*.png.
fn surf_script() -> Vec<Step> {
    let mut v = vec![Step::Wait(40), Step::SetupSurf, Step::Wait(60), Step::Place("pallet", 8, 16, Cell(0, 1)), Step::Scenery];
    v.extend([Step::Check("on foot on the shore"), Step::Shot("ride-surf-01-shore"), Step::Press(KeyCode::Space), Step::Wait(40), Step::Shot("ride-surf-02-pokemon-out")]);
    v.extend([Step::Wait(220), Step::Check("A at the water: on it, on the LAPRAS"), Step::Shot("ride-surf-03-on-the-water")]);
    v.extend([Step::SurfStep(KeyCode::ArrowDown), Step::Check("the water's speed"), Step::Shot("ride-surf-04-out-on-the-pond")]);
    v.extend([Step::HoldUntilLand(KeyCode::ArrowUp), Step::Wait(30), Step::Check("walking at the land takes him off"), Step::Shot("ride-surf-05-back-on-land")]);
    // STRENGTH: the Warden's house, a boulder one cell west of him.
    v.extend([Step::Place("safari_wardens_house", 12, 6, Cell(-1, 0)), Step::Scenery, Step::Shot("ride-strength-01-before")]);
    v.extend([Step::PushBoulder(KeyCode::ArrowLeft, "ride-strength-02-pushing"), Step::Wait(20), Step::Check("the boulder moved one cell"), Step::Wait(40), Step::Shot("ride-strength-03-after"), Step::Wait(20)]);
    v
}

/// 0.17.0, the VS SEEKER from the player's own keys: the BAG's USE on the device on Route 3 beside BEN; the marks over the trainers and the
/// battery emptied; used again (the battery refilled as a save's value) until BEN wants a rematch; A on him begins his stronger team's battle;
/// its win sets that team's flag and takes his readiness away. Pictures ride-seeker-*.png.
/// BUG-60070986: the three screens of FireRed no other script opens, one still each: the HELP SYSTEM by its key, the TEACHY TV from the KEY ITEMS
/// pocket, and the quest log's recap of two doors walked. Pictures ride-help-*, ride-ttv-*, ride-recap-*.png.
fn old_screens_script() -> Vec<Step> {
    vec![
        Step::Wait(40), Step::SetupOld, Step::Wait(60), Step::Scenery,
        Step::Press(KeyCode::KeyF), Step::Wait(60), Step::Shot("ride-help-01-welcome"), Step::Press(KeyCode::Space), Step::Wait(60), Step::Shot("ride-help-02-topics"),
        Step::Press(KeyCode::Escape), Step::Wait(20), Step::Press(KeyCode::Escape), Step::Wait(60),
        Step::UseTv, Step::Wait(120), Step::Shot("ride-ttv-01-lessons"), Step::Press(KeyCode::Escape), Step::Wait(40), Step::Press(KeyCode::Escape), Step::Wait(40),
        Step::Press(KeyCode::Escape), Step::Wait(60),
        Step::Place("pallet", 6, 8, Cell(0, -1)), Step::Scenery, Step::HoldToMap(KeyCode::ArrowUp, "home"), Step::Wait(90), Step::Check("old: through the door of his house"),
        Step::HoldToMap(KeyCode::ArrowDown, "pallet"), Step::Wait(90), Step::Check("old: out in Pallet Town again"),
        Step::Recap, Step::Wait(90), Step::Check("old: the quest log's recap plays"), Step::Shot("ride-recap-01"), Step::Wait(150), Step::Shot("ride-recap-02"),
        Step::UntilRecapOver, Step::Wait(90), Step::Shot("ride-recap-03-field"), Step::Wait(10),
    ]
}

fn seeker_script() -> Vec<Step> {
    let mut v = vec![Step::Wait(40), Step::SetupSeeker, Step::Wait(60), Step::ScriptsOn, Step::Place("route3", 17, 5, Cell(0, -1)), Step::Scenery, Step::StandByBen, Step::Scenery,
        Step::Shot("ride-seeker-01-before"), Step::UseSeeker, Step::Wait(30), Step::Shot("ride-seeker-02-using"), Step::UntilEmpty, Step::UntilMarked, Step::ShotMark("ride-seeker-03-marks"), Step::Check("the use empties the battery and marks BEN"), Step::Dismiss];
    // Until BEN answers "!!": the device used again each time.
    for _ in 0..12 {
        let block = [Step::Charge, Step::UseSeeker, Step::Wait(30), Step::UntilEmpty, Step::Dismiss];
        v.push(Step::SkipIfBenReady(block.len()));
        v.extend(block);
    }
    v.extend([Step::Check("BEN is ready for a rematch"), Step::Place("route3", 17, 5, Cell(0, -1)), Step::Scenery, Step::Shot("ride-seeker-04-ben-ready"), Step::FaceBen, Step::UntilBattle, Step::Check("A on him begins his stronger team's battle"), Step::WinBattle, Step::Wait(120),
        Step::Dismiss, Step::Check("the win sets the team's flag and takes his readiness away"), Step::Shot("ride-seeker-05-after"), Step::Wait(10)]);
    v
}

/// 0.17.0, Route 5's Day Care and the Move Deleter from the player's own A press on the person: FireRed's scripts, the party chooser,
/// the steps walked, the fee. Pictures ride-daycare-*.png.
/// PR #580 (the owner's 0.17.3 bug: the first switch in LT. SURGE's gym removed the Let's Go room): the gym just after entry, beams full,
/// then after the script that the first trash-can switch runs (half the beams). Pictures ride-gym-*.png.
/// The checks a script of pictures alone must still make: each Scenery and each Weather step records one (passed when its signal came, failed by name
/// when it did not), so a smoke that checked nothing cannot pass.
fn signal_checks(script: &[Step]) -> usize {
    script.iter().filter(|s| matches!(s, Step::Scenery | Step::Weather)).count()
}

fn gym_script() -> Vec<Step> {
    vec![
        Step::Wait(40), Step::SetupDayCare, Step::Wait(60), Step::ScriptsOn,
        Step::Place("vermilion_gym", 5, 17, Cell(0, -1)), Step::Scenery, Step::RunScript("VermilionCity_Gym_EventScript_SetBeamsOn"), Step::Wait(240), Step::Shot("ride-gym-01-entry"),
        Step::RunScript("VermilionCity_Gym_EventScript_SetOneBeamOff"), Step::Wait(240), Step::Shot("ride-gym-02-first-switch"),
        Step::Wait(10),
    ]
}

/// What a TalkTo step does on a frame (BUG-62b49e98): the key is pressed only on frames the field has been quiet (nothing rebuilding, no scene), every 20
/// frames from the tenth quiet one, until a dialogue or a script has started; a talk that never starts fails after 600 frames.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Talk {
    Wait,
    Press,
    Started,
    GiveUp,
    Replace,
}

/// Whether RED is at the cell a talk put him on: the cell, and in free movement (`body`) the body within a quarter of a cell of its middle.
fn at_talk_place(cell: Cell, want: Cell, body: Option<[f32; 2]>) -> bool {
    cell == want && body.is_none_or(|b| (b[0] - want.0 as f32).abs() <= 0.25 && (b[1] - want.1 as f32).abs() <= 0.25)
}

/// BUG-dd512430: whether a dialogue or script that is up (`up`) is the talk's own: only after the key went in on a quiet field. A script that was
/// already running (Four Island's rival scene still ending when the talk step began) is not a talk the man has begun.
fn talk_started(up: bool, pressed: bool) -> bool {
    up && pressed
}

fn talk_move(quiet_for: u32, t: u32, started: bool, in_place: bool) -> Talk {
    if started {
        Talk::Started
    } else if t > 600 {
        Talk::GiveUp
    } else if quiet_for >= 10 && (quiet_for - 10) % 20 == 0 {
        if in_place { Talk::Press } else { Talk::Replace }
    } else {
        Talk::Wait
    }
}

/// What a HoldMoves step does on a frame (C01): the key is held until `gone` cells are behind him and he stands still; after 600 frames of it he
/// never moved.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Held {
    Press,
    Moved,
    NeverMoved,
}

fn hold_move(gone: u32, want: u32, still: bool, t: u32) -> Held {
    if gone >= want && still {
        Held::Moved
    } else if t > 600 {
        Held::NeverMoved
    } else {
        Held::Press
    }
}

fn daycare_script() -> Vec<Step> {
    const MAN: &str = "Route5_PokemonDayCare_EventScript_DaycareMan";
    const DELETER: &str = "FuchsiaCity_House3_EventScript_MoveDeleter";
    let mut v = vec![Step::Wait(40), Step::SetupDayCare, Step::Wait(60), Step::ScriptsOn, Step::Place("route5_daycare", 3, 5, Cell(0, -1)), Step::Scenery, Step::Shot("ride-daycare-01-room")];
    v.extend([Step::TalkTo(MAN), Step::Wait(60), Step::Shot("ride-daycare-02-man-asks"), Step::Mash, Step::Check("one POKeMON left with the man, CHARMANDER out of the team")]);
    v.extend([Step::WalkUntilSteps(110), Step::Check("one point of experience for every step")]);
    v.extend([Step::TalkTo(MAN), Step::Wait(60), Step::Shot("ride-daycare-03-man-returns"), Step::Mash, Step::Check("taken back at level 7 for 300, in full HP"), Step::Shot("ride-daycare-04-back")]);
    // The Move Deleter of Fuchsia.
    v.extend([Step::SetupDeleter, Step::Wait(60), Step::Place("fuchsia_house3", 3, 5, Cell(0, -1)), Step::Scenery, Step::TalkTo(DELETER), Step::Wait(60), Step::Shot("ride-daycare-05-deleter-asks"), Step::Mash, Step::Check("CUT forgotten completely, the others moved up"), Step::Shot("ride-daycare-06-deleter-done"), Step::Wait(10)]);
    // C04's second half: Four Island's Day Care, where eggs are made (breeding.rs): two compatible PIDGEY left with the woman, steps until the man has an egg
    // (the field counts every step it takes), the egg taken from him on the street, its cycles run out by walking, and the hatching pictured.
    const WOMAN: &str = "FourIsland_PokemonDayCare_EventScript_DaycareWoman";
    const MAN4: &str = "FourIsland_EventScript_DaycareMan";
    v.extend([Step::SetupBreeding, Step::Wait(60), Step::Place("four_island_day_care", 6, 6, Cell(0, -1)), Step::Scenery, Step::Shot("ride-daycare-07-four-island-room")]);
    v.extend([Step::TalkTo(WOMAN), Step::Wait(60), Step::Shot("ride-daycare-08-woman-asks"), Step::Mash]);
    v.extend([Step::Check("four island: two POKeMON left with the woman, the team down to one, a score of 70")]);
    v.extend([Step::WalkUntilEggWaiting, Step::Check("four island: the Day Care has counted steps and the man has an egg")]);
    v.extend([Step::Place("four_island", 12, 13, Cell(0, -1)), Step::Scenery, Step::Wait(120), Step::Mash, Step::TalkTo(MAN4), Step::Wait(60), Step::Shot("ride-daycare-09-man-has-an-egg"), Step::Mash]);
    v.extend([Step::Check("four island: the man gives the egg, a PIDGEY egg in the team")]);
    v.extend([Step::SetEggCycles(0), Step::Place("four_island_day_care", 6, 6, Cell(0, -1)), Step::Scenery, Step::WalkUntilHatch, Step::HatchScene, Step::Wait(30)]);
    v.extend([Step::Check("four island: the egg hatched, a PIDGEY of level 5 and no egg left"), Step::Wait(10)]);
    v
}

/// 0.22.0 (`FR3D_RIDE_SMOKE=easychat`): the Easy Chat screen through FireRed's own script (EventScript_GiveProfile) and the player's keys:
/// the places and the footer, the group grid, the ABC grid, a letter's words and their second page (SELECT), the word put in its place,
/// the OK question in the instruction window with its YES/NO menu, and what the script says after the screen. Pictures ride-easychat-*.png.
fn easychat_script() -> Vec<Step> {
    use EasyChatIs::*;
    let key = Step::EasyChatKey;
    // No clock: Setup waits for the field to have taken in the map it starts on, and the screen opens once Pallet Town (where Setup puts the
    // player) is taken in and its scenery loaded (Step::Scenery, the game's own scenery_loaded signal).
    vec![
        Step::Scenery,
        Step::SetupFame,
        Step::Scenery,
        Step::EasyChatOpen,
        Step::EasyChatShot("ride-easychat-1-places", Places),
        key(KeyCode::Space),
        Step::EasyChatShot("ride-easychat-2-groups", Groups),
        key(KeyCode::KeyO),
        Step::EasyChatShot("ride-easychat-3-abc", Abc),
        key(KeyCode::Space),
        Step::EasyChatShot("ride-easychat-4-letter-a", LetterA),
        key(KeyCode::KeyO),
        Step::EasyChatShot("ride-easychat-5-letter-a-page-2", SecondPage),
        key(KeyCode::Space),
        key(KeyCode::Tab),
        Step::EasyChatShot("ride-easychat-6-ok-question", OkQuestion),
        key(KeyCode::Space),
        Step::EasyChatSaid,
        Step::Shot("ride-easychat-7-after"),
    ]
}

/// 0.17.0, the FAME CHECKER from the player's own keys: A on the sign of OAK's lab (FAMECHECKER_OAK), the start menu's BAG, the FAME
/// CHECKER and USE, A on OAK for his facts, B back out to the BAG. Pictures ride-fame-*.png.
fn fame_script() -> Vec<Step> {
    let mut v = vec![Step::Wait(40), Step::SetupFame, Step::Wait(60), Step::SignA, Step::Wait(30), Step::Shot("ride-fame-01-sign"), Step::Dismiss, Step::Wait(30)];
    v.extend([Step::UseFame, Step::Wait(60), Step::Check("USE on the FAME CHECKER opens the list"), Step::Shot("ride-fame-02-list")]);
    v.extend([Step::Press(KeyCode::Space), Step::Wait(40), Step::Check("A on OAK shows his first fact"), Step::Shot("ride-fame-03-facts")]);
    v.extend([Step::Press(KeyCode::ShiftLeft), Step::Wait(30), Step::Check("B goes back to the list"), Step::Press(KeyCode::ShiftLeft), Step::Wait(40), Step::Check("B closes it and the BAG is back"), Step::Shot("ride-fame-04-bag-back"), Step::Wait(10)]);
    v
}

/// 0.17.2 (`FR3D_RIDE_SMOKE=tower0172`): the Pokemon Tower's seven floors, the Rocket Hideout's four and Route 17 as the room builder and
/// the field importer made them, one picture each (ride-tower0172-*.png).
fn tower0172_script() -> Vec<Step> {
    const PLACES: [(&str, i32, i32, &str); 14] = [
        ("pokemon_tower_1f", 12, 10, "ride-tower0172-01-tower-1f"),
        ("pokemon_tower_2f", 12, 10, "ride-tower0172-02-tower-2f"),
        ("pokemon_tower_3f", 11, 11, "ride-tower0172-03-tower-3f"),
        ("pokemon_tower_4f", 11, 10, "ride-tower0172-04-tower-4f"),
        ("pokemon_tower_5f", 12, 10, "ride-tower0172-05-tower-5f"),
        ("pokemon_tower_6f", 12, 9, "ride-tower0172-06-tower-6f"),
        ("pokemon_tower_7f", 11, 9, "ride-tower0172-07-tower-7f"),
        ("rocket_hideout_b1f", 14, 17, "ride-tower0172-08-hideout-b1f"),
        ("rocket_hideout_b2f", 13, 10, "ride-tower0172-09-hideout-b2f"),
        ("rocket_hideout_b3f", 8, 11, "ride-tower0172-10-hideout-b3f"),
        ("rocket_hideout_b4f", 11, 14, "ride-tower0172-11-hideout-b4f"),
        ("route17", 12, 30, "ride-tower0172-12-route-17-north"),
        ("route17", 12, 80, "ride-tower0172-13-route-17-middle"),
        ("route17", 12, 130, "ride-tower0172-14-route-17-south"),
    ];
    // (0.17.2's first try pictured the first room before it was drawn: the Scenery step now waits for it to be drawn, every pipeline made and the camera still)
    let mut v = Vec::new();
    for (map, x, y, name) in PLACES {
        v.push(Step::Place(map, x, y, Cell(0, -1)));
        v.extend([Step::Scenery, Step::Stands(map, x, y), Step::Shot(name)]);
    }
    v
}

/// 0.18.0, the look of stretches 4 and 5: the player placed in the middle of each changed place, once its scenery is fitted, and a picture
/// (ride-look45-*.png): Celadon, Lavender, Rock Tunnel, the Pokemon Tower, the Hideout, Fuchsia, the Cycling Road and the Safari Zone.
fn look45_script() -> Vec<Step> {
    const PLACES: [(&str, i32, i32, &str); 19] = [
        ("celadon", 29, 20, "ride-look45-01-celadon"),
        ("lavender", 13, 10, "ride-look45-02-lavender"),
        ("rock_tunnel_1f", 24, 20, "ride-look45-03-rock-tunnel-1f"),
        ("rock_tunnel_b1f", 24, 20, "ride-look45-04-rock-tunnel-b1f"),
        ("pokemon_tower_1f", 12, 10, "ride-look45-05-pokemon-tower"),
        ("rocket_hideout_b1f", 14, 17, "ride-look45-06-hideout"),
        ("fuchsia", 24, 20, "ride-look45-07-fuchsia"),
        ("route16", 12, 13, "ride-look45-08-cycling-road-16"),
        ("route17", 12, 80, "ride-look45-09-cycling-road-17"),
        ("route18", 30, 10, "ride-look45-10-cycling-road-18"),
        ("route8", 36, 10, "ride-look45-11-route-8"),
        ("safari_zone_center", 24, 10, "ride-look45-12-safari-zone"),
        ("pokemon_tower_2f", 12, 10, "ride-look45-13-pokemon-tower-2f"),
        ("pokemon_tower_3f", 11, 11, "ride-look45-14-pokemon-tower-3f"),
        ("pokemon_tower_4f", 11, 10, "ride-look45-15-pokemon-tower-4f"),
        ("pokemon_tower_7f", 11, 9, "ride-look45-16-pokemon-tower-7f"),
        ("rocket_hideout_b2f", 13, 10, "ride-look45-17-hideout-b2f"),
        ("rocket_hideout_b3f", 8, 11, "ride-look45-18-hideout-b3f"),
        ("rocket_hideout_b4f", 11, 14, "ride-look45-19-hideout-b4f"),
    ];
    let mut v = vec![Step::Wait(40)];
    for (map, x, y, name) in PLACES {
        v.extend([Step::Place(map, x, y, Cell(0, -1)), Step::Scenery]);
        // A warp to a dark cave clears FLASH (a place is a warp, and its clearing came after the flag was set here, so the first cave was dark): FLASH is used
        // once the place is built and settled, as the game's own FLASH is, and the scenery signal is waited for again with the light on. No frame count decides a picture.
        if map.starts_with("rock_tunnel") {
            v.extend([Step::FlashOn, Step::Scenery]);
        }
        v.extend([Step::Stands(map, x, y), Step::Shot(name)]);
    }
    v
}

/// 0.19.0, the look row of Route 24's ledges (design/LOOK-route24-ledges.md) and of Route 17's lane (design/LOOK-route17-sparse.md): the player placed at each
/// named cell once the map's scenery is fitted, and a picture (ride-look19-*.png). It fails when a named map's scenery is not loaded.
fn look19_script() -> Vec<Step> {
    const PLACES: [(&str, i32, i32, &str); 12] = [
        ("route24", 8, 9, "ride-look19-r24-1-shelf"),
        ("route24", 15, 8, "ride-look19-r24-2-lane"),
        ("route24", 20, 9, "ride-look19-r24-3-east"),
        ("route24", 11, 17, "ride-look19-r24-4-bridge"),
        // design/LOOK-route17-sparse.md section 9: the Cycling Road fitted to FireRed's lane, and the two maps at its ends.
        ("route17", 8, 6, "ride-look19-r17-1-top"),
        ("route17", 11, 16, "ride-look19-r17-2-widen"),
        ("route17", 12, 80, "ride-look19-r17-3-mid"),
        ("route17", 3, 60, "ride-look19-r17-4-west"),
        ("route17", 12, 142, "ride-look19-r17-5-narrow"),
        ("route17", 12, 157, "ride-look19-r17-6-end"),
        ("route18", 12, 4, "ride-look19-r18-1"),
        ("route16", 8, 17, "ride-look19-r16-1"),
    ];
    // Every picture waits for the game's scenery signal (`Step::Scenery`), and nothing else: no frame count decides it.
    let mut v = Vec::new();
    for (map, x, y, name) in PLACES {
        v.extend([Step::Place(map, x, y, Cell(0, -1)), Step::Scenery, Step::Stands(map, x, y), Step::Shot(name)]);
    }
    v
}

/// 0.18.0 (owner find C9, `FR3D_RIDE_SMOKE=trainerlook`): BEN's sight on Route 3: he walks up to the player and the battle begins; stills of the
/// walk-up and of the battle's opening (ride-trainer-*.png) are read by the look read for "the shoes of another character model" (the shoes
/// are a look; the checks are that he is unseen before, and that each walk-up picture is taken at its own point of the sighting, the camera still).
/// Where C17 starts RED on Route 3 (before and after the scripts are on): out of every trainer's sight, because the run has the scripts on from its first frame.
const TRAINER_START: Cell = Cell(22, 5);

fn trainer_script() -> Vec<Step> {
    // Out of every Route 3 trainer's sight (BEN at 17,4 looks down two tiles; GREG at 25,4 likewise; COLTON's line is row 6 west of 16) and more
    // than three tiles from where BEN's sight ends, so the place after it is made at once (the camera cuts, it does not ease) and BEN is in the picture.
    let mut v = vec![Step::Wait(40), Step::SetupTrainer, Step::Wait(60), Step::ScriptsOn, Step::Place("route3", TRAINER_START.0, TRAINER_START.1, Cell(-1, 0)), Step::Scenery, Step::Check("no trainer has seen him yet"), Step::Shot("ride-trainer-01-before")];
    // BEN's sighting pictured at its own points, each on the frame the scene is there with the camera still: his "!", his walk up, his talk.
    v.extend([Step::IntoSight, Step::SightShot(Sight::Exclaim, "ride-trainer-02-walkup-exclaim"), Step::SightShot(Sight::Walking, "ride-trainer-03-walkup-walking"), Step::SightShot(Sight::Talk, "ride-trainer-04-walkup-talk")]);
    v.extend([Step::TalkUntilBattle, Step::Wait(20), Step::Shot("ride-trainer-08-battle"), Step::Wait(60), Step::Shot("ride-trainer-09-battle-later")]);
    // 0.18.0 (shoes in view, owner photos battle-shoes-in-view): the talk box is answered and the battle is pictured, its intro and its menu, so a mesh of a hidden person shows in the frame.
    for n in 10..=19 {
        v.extend([Step::Press(KeyCode::Space), Step::Wait(150), Step::Shot(Box::leak(format!("ride-trainer-{n}-battle-frame").into_boxed_str()))]);
    }
    v
}

/// C19 (the owner's ask, D-1329): the Cycling Road by the player's own steps. At Route 16's and Route 18's gates with no BICYCLE he is turned
/// back; with it he passes and is on it on the road, cannot get off, the slope takes it down, he changes to the ARCANINE and back with X, rides to
/// Route 18's gate and past it walks again with the road's flag clear. A still at each step (ride-road-*.png).
fn cyclingroad_script() -> Vec<Step> {
    use KeyCode::{ArrowLeft, ArrowRight, KeyX, Space};
    let x = |v: &mut Vec<Step>, check: &'static str, shot: &'static str| v.extend([Step::Press(KeyX), Step::Wait(90), Step::Check(check), Step::Shot(shot), Step::Press(Space), Step::Wait(30)]);
    let mut v = vec![Step::Wait(40), Step::SetupRoad(false), Step::Wait(60), Step::ScriptsOn];
    v.extend([Step::Place("route16", 28, 13, Cell(-1, 0)), Step::Scenery, Step::TurnedBack(ArrowLeft, "road: Route 16's gate turns him back", "ride-road-01-route16-turned-back")]);
    v.extend([Step::Place("route18", 49, 9, Cell(-1, 0)), Step::Scenery, Step::TurnedBack(ArrowLeft, "road: Route 18's gate turns him back", "ride-road-02-route18-turned-back")]);
    // The same on the ridden ARCANINE (X): FireRed asks for the BICYCLE itself, not for being mounted.
    v.extend([Step::Place("route16", 28, 13, Cell(-1, 0)), Step::Scenery, Step::Press(KeyX), Step::Wait(90), Step::TurnedBack(ArrowLeft, "road: Route 16's gate turns the rider back", "ride-road-01b-route16-rider")]);
    v.extend([Step::Place("route18", 49, 9, Cell(-1, 0)), Step::Scenery, Step::TurnedBack(ArrowLeft, "road: Route 18's gate turns the rider back", "ride-road-02b-route18-rider")]);
    // Off the ARCANINE again (X), to walk up to the road with the BICYCLE only in the bag.
    v.extend([Step::Place("route16", 28, 13, Cell(-1, 0)), Step::Scenery, Step::Press(KeyX), Step::Wait(60)]);
    v.extend([Step::SetupRoad(true), Step::Place("route16", 28, 13, Cell(-1, 0)), Step::Scenery, Step::Walk(ArrowLeft, "route16_gate_1f", 0, 11),
        // Through the gate by its far door's cell, then out.
        Step::WalkTo("route16_gate_1f", 2, 12), Step::Walk(ArrowLeft, "route16", 0, 19), Step::Wait(60)]);
    v.extend([Step::Check("road: on the BICYCLE on the road"), Step::Shot("ride-road-03-on-the-road")]);
    v.extend([Step::UseBicycle, Step::Wait(60), Step::Check("road: the BICYCLE is not got off"), Step::Shot("ride-road-04-cannot-get-off"), Step::Press(Space), Step::Wait(30)]);
    v.extend([Step::WalkTo("route17", 3, 20), Step::Check("road: on Route 17's slope"), Step::LetGo, Step::Check("road: the slope took him down"), Step::Shot("ride-road-05-slope")]);
    v.extend([Step::WalkTo("route17", 12, 140), Step::Wait(30)]);
    x(&mut v, "road: changed to the ARCANINE", "ride-road-06-arcanine");
    v.extend([Step::OpenCard(0), Step::Pick(3), Step::Wait(60), Step::Check("road: the ARCANINE is not got off"), Step::Shot("ride-road-07-cannot-get-off-pokemon"), Step::Press(Space), Step::Wait(30)]);
    x(&mut v, "road: back on the BICYCLE", "ride-road-08-bicycle-again");
    x(&mut v, "road: changed to the ARCANINE", "ride-road-09-arcanine-again");
    v.extend([Step::WalkTo("route18", 40, 9), Step::Check("road: at Route 18's gate, still riding"), Step::Shot("ride-road-10-far-end")]);
    v.extend([Step::Walk(ArrowRight, "route18_gate_1f", 0, 11), Step::WalkTo("route18_gate_1f", 10, 6), Step::Walk(ArrowRight, "route18", 49, 59), Step::Wait(60), Step::Check("road: through the far gate, the flag clear"), Step::Shot("ride-road-11-past-the-gate")]);
    x(&mut v, "road: past it he walks again", "ride-road-12-walking");
    v
}

/// The checks `cyclingroad_script` records.
fn road_checks(script: &[Step]) -> usize {
    script.iter().filter(|s| matches!(s, Step::Check(_) | Step::TurnedBack(..))).count()
}

/// The first key of a shortest way from `from` to `to` over the maps' own cells (connections cross maps; `blocked` cells are people), none when
/// there is no way or he is there.
fn road_way(world: &firered_native_prototype::World, from: (&str, Cell), elevation: u8, to: (&str, Cell), blocked: &std::collections::HashSet<(String, Cell)>) -> Option<Cell> {
    use firered_native_prototype::{Collision, EAST, NORTH, SOUTH, WEST};
    let start = (from.0.to_string(), from.1);
    let mut seen = std::collections::HashSet::from([start.clone()]);
    let mut queue = std::collections::VecDeque::from([(start, elevation, None::<Cell>)]);
    while let Some(((map, at), high, first)) = queue.pop_front() {
        if map == to.0 && at == to.1 {
            return first;
        }
        for d in [SOUTH, EAST, WEST, NORTH] {
            let Some((next_map, next)) = world.destination(&map, at.offset(d)) else { continue };
            let goal = next_map == to.0 && next == to.1;
            if !goal && (firered_native_prototype::collision(world, &map, at, high, d) != Collision::None || blocked.contains(&(next_map.clone(), next))) {
                continue;
            }
            let level = match world.map(&next_map).elevation(next) {
                0 | 15 => high,
                e => e,
            };
            if seen.insert((next_map.clone(), next)) {
                queue.push_back(((next_map, next), level, first.or(Some(d))));
            }
        }
    }
    None
}

/// The arrow key of a step.
fn arrow(d: Cell) -> KeyCode {
    match (d.0, d.1) {
        (1, _) => KeyCode::ArrowRight,
        (-1, _) => KeyCode::ArrowLeft,
        (_, -1) => KeyCode::ArrowUp,
        _ => KeyCode::ArrowDown,
    }
}

/// 0.18.0 (owner asks of 2026-12-07, `FR3D_RIDE_SMOKE=status`): a poisoned CHARMANDER goes through a wild battle, the team screen is opened (its
/// card must say PSN: the badge) and pictured, then ANTIDOTE is used on it from the BAG in the field (it must be cured and not asleep). Pictures
/// ride-status-*.png. Written to confirm or clear the two reports first: nothing is fixed until a run shows the fault.
fn status_script() -> Vec<Step> {
    let mut v = vec![Step::Wait(40), Step::SetupPoison, Step::Wait(60), Step::Place("route1", 11, 8, Cell(0, -1)), Step::Scenery, Step::GrassUntilBattle, Step::Wait(10), Step::Shot("ride-status-01-battle"), Step::EndBattle, Step::Wait(60)];
    v.extend([Step::Check("status: still poisoned after the battle"), Step::OpenCard(0), Step::Wait(30), Step::Check("status: the team screen's card says PSN"), Step::Shot("ride-status-02-team"), Step::Back(3), Step::Wait(20)]);
    v.extend([Step::UseAntidote, Step::Wait(60), Step::Shot("ride-status-03-chooser"), Step::Press(KeyCode::Space), Step::Wait(90), Step::Shot("ride-status-04-used"), Step::Dismiss, Step::Wait(30),
        Step::Check("status: ANTIDOTE cures the poison and nothing else")]);
    v
}

/// battle-152-plus-pictures-census (`FR3D_RIDE_SMOKE=cards`): the looks with no model stand as FireRed's pictures. The CHIKORITA follows him
/// up Route 1 as its front picture, then walks to the camera's right (the picture mirrored); in a wild battle the UNOWN of the letter B stands
/// as its own letter's back picture. Pictures ride-cards-*.png.
fn cards_script() -> Vec<Step> {
    let mut v = vec![Step::Wait(40), Step::SetupCards, Step::Wait(60), Step::Place("route1", 12, 30, Cell(0, -1)), Step::Scenery, Step::Wait(60)];
    v.extend([Step::Hold(KeyCode::ArrowUp, 50), Step::Wait(40), Step::Check("cards: the CHIKORITA follows as its picture"), Step::Shot("ride-cards-01-follower")]);
    v.extend([Step::Hold(KeyCode::ArrowRight, 40), Step::Wait(40), Step::Check("cards: the CHIKORITA walks to the right as its picture"), Step::Shot("ride-cards-02-follower-right")]);
    v.extend([Step::Place("route1", 11, 8, Cell(0, -1)), Step::Scenery, Step::GrassUntilBattle, Step::Wait(240), Step::Check("cards: the UNOWN stands as the letter B"),
        Step::Shot("ride-cards-03-battle"), Step::EndBattle, Step::Wait(60)]);
    v
}

/// 0.18.0 (play test C01, `FR3D_RIDE_SMOKE=follower`): a PIDGEY follows him; walked on Route 1 (it is drawn just behind him), across the
/// border from Pallet Town, through a door, down a ledge, and into and out of a wild battle (put away, then back). Pictures ride-follower-*.png.
fn follower_script() -> Vec<Step> {
    let mut v = vec![Step::Wait(40), Step::SetupFollower, Step::Wait(60), Step::Place("route1", 12, 30, Cell(0, -1)), Step::Scenery];
    v.extend([Step::Hold(KeyCode::ArrowUp, 50), Step::Wait(40), Step::Check("follower: drawn just behind him"), Step::Shot("ride-follower-01-behind")]);
    v.extend([Step::Place("pallet", 12, 2, Cell(0, -1)), Step::Scenery, Step::Hold(KeyCode::ArrowUp, 120), Step::Wait(60),
        Step::Check("follower: kept up across the map border"), Step::Shot("ride-follower-02-border")]);
    v.extend([Step::Place("home", 3, 4, Cell(0, 1)), Step::Scenery, Step::HoldMoves(KeyCode::ArrowRight, 2), Step::Wait(40),
        Step::Check("follower: through a door"), Step::Shot("ride-follower-03-indoors")]);
    v.extend([Step::Place("route1", 2, 4, Cell(0, 1)), Step::Scenery, Step::HoldUntilJump(KeyCode::ArrowDown, "ride-follower-04-ledge"), Step::Wait(60), Step::Check("follower: over a ledge")]);
    v.extend([Step::Place("route1", 11, 8, Cell(0, -1)), Step::Scenery, Step::GrassUntilBattle, Step::Wait(10), Step::Check("follower: put away in a battle"), Step::Shot("ride-follower-05-battle"),
        Step::EndBattle, Step::Wait(80), Step::Check("follower: back after the battle"), Step::Shot("ride-follower-06-after")]);
    v
}

/// 0.18.0 (play test C03, `FR3D_RIDE_SMOKE=clock`): the clock stepped through its four parts (03:00 night, 06:00 dawn, 12:30 day, 19:00 dusk) on
/// Route 1, each pictured (ride-clock-*.png) and checked (the light is the hour's, the game's clock stands at it), then the same four hours in the
/// player's house, where the hour is ignored (the room's own light). The hour is held as the hidden `--hour` switch holds it (TD-16).
/// The README's two stills in one run (`FR3D_RIDE_SMOKE=readme`): RED riding the ARCANINE on Route 1 by day (readme-ride-pokemon.png), then on foot
/// with the ARCANINE walking behind him (readme-follower-pokemon.png). The mon is whole and in frame in the game's own camera.
fn readme_script() -> Vec<Step> {
    let mut v = vec![Step::Wait(40), Step::Setup, Step::Wait(60), Step::Place("route1", 12, 30, Cell(0, -1)), Step::Scenery, Step::SetHour(12.5), Step::Wait(60)];
    v.extend([Step::OpenCard(1), Step::Pick(3), Step::Wait(150), Step::Check("on the ARCANINE"), Step::WalkThree(KeyCode::ArrowUp), Step::Wait(20), Step::Shot("readme-ride-pokemon")]);
    v.extend([Step::OpenCard(1), Step::Pick(3), Step::Wait(40), Step::MakeFollower(1), Step::Place("route1", 12, 30, Cell(0, -1)), Step::Scenery]);
    v.extend([Step::Hold(KeyCode::ArrowUp, 50), Step::Wait(40), Step::Shot("readme-follower-pokemon")]);
    v
}

fn clock_script() -> Vec<Step> {
    let hours: [(f32, &str); 4] = [(3., "night"), (6., "dawn"), (12.5, "day"), (19., "dusk")];
    let mut v = vec![Step::Wait(40), Step::SetupFame, Step::Wait(60), Step::Place("route1", 12, 30, Cell(0, -1)), Step::Scenery];
    for (h, name) in hours {
        v.extend([Step::SetHour(h), Step::Wait(60), Step::Check("clock: outdoors"), Step::Shot(Box::leak(format!("ride-clock-route1-{name}").into_boxed_str())), Step::Wait(10)]);
    }
    v.extend([Step::Place("home", 3, 4, Cell(0, 1)), Step::Scenery]);
    for (h, name) in hours {
        v.extend([Step::SetHour(h), Step::Wait(60), Step::Check("clock: indoors"), Step::Shot(Box::leak(format!("ride-clock-home-{name}").into_boxed_str())), Step::Wait(10)]);
    }
    v
}

/// 0.18.0 (play test C12, `FR3D_RIDE_SMOKE=tour`): one tour run that pictures every place the imports changed: the 0.17.1 tour (Pokemon Tower,
/// Route 17, the cycling road, the hideout), stretch 8's tour, and the Vermilion harbour, its pier, Route 24 and Route 25 (the S.S. ANNE's outside;
/// the owner's 2026-12-07 finds). Each place is entered as the game enters it and pictured (ride-tour-*.png), so the look sheet of the check
/// shows them all. The cells are open ('.') cells of each map's collision grid.
/// Frames the tour waits for one map's scenery to settle (three times as many for the first map of a run, whose models all load first). The only count left in the tour: a map whose files never finish loading ends the run's wait for it, named (a picture is never taken early).
const TOUR_MAP_FRAMES: u32 = 5400;
fn tour_script() -> Vec<Step> {
    let mut v = look45_script();
    v.extend(look8_script());
    const PLACES: [(&str, i32, i32, &str); 7] = [
        ("vermilion", 24, 18, "ride-tour-01-vermilion-city"),
        ("vermilion", 23, 30, "ride-tour-02-vermilion-harbour"),
        ("vermilion", 23, 33, "ride-tour-03-the-pier"),
        ("vermilion", 37, 26, "ride-tour-04-vermilion-east"),
        ("route24", 8, 8, "ride-tour-05-route-24"),
        ("route24", 15, 20, "ride-tour-06-route-24-bridge-end"),
        ("route25", 12, 8, "ride-tour-07-route-25"),
    ];
    for (map, x, y, name) in PLACES {
        v.push(Step::Place(map, x, y, Cell(0, -1)));
        v.extend([Step::Scenery, Step::Stands(map, x, y), Step::Shot(name)]);
    }
    v
}

/// 0.17.1, the look of stretch 8: the player placed in the middle of each changed place, once its scenery is fitted, and a picture
/// (ride-look8-*.png): Route 22's west part with the League gate, Route 23 at four places along it, Victory Road's three floors, the Indigo
/// Plateau and its Pokemon Center (both floors), the Elite Four's four rooms, the Champion's room and the Hall of Fame. The cells are open cells
/// of the middle of each map; a place is a warp, so it is built as the game builds it.
/// The field's weather (weather_screen.rs), pictures only: Viridian Forest in its shade (the kit's ground and the Let's Go world alike), the
/// Pokemon Tower's third floor and the Lost Cave's first room in the fog, each met at its map's spawn as a player arrives there.
fn weather_script() -> Vec<Step> {
    let mut v = vec![Step::Wait(40), Step::Setup, Step::Wait(60)];
    for (map, x, y, shot) in [("viridian_forest", 29, 61, "weather-1-forest-shade"), ("pokemon_tower_3f", 5, 10, "weather-2-tower-fog"), ("lost_cave_room1", 8, 3, "weather-3-lost-cave-fog")] {
        v.extend([Step::Place(map, x, y, Cell(0, 1)), Step::Scenery, Step::Weather, Step::Shot(shot)]);
    }
    v.push(Step::Wait(20));
    v
}

fn look8_script() -> Vec<Step> {
    const PLACES: [(&str, i32, i32, &str); 19] = [
        ("route22", 9, 8, "ride-look8-01-route-22-gate"),
        ("route22", 20, 12, "ride-look8-02-route-22-west"),
        ("route23", 12, 152, "ride-look8-03-route-23-south"),
        ("route23", 12, 100, "ride-look8-04-route-23-middle"),
        ("route23", 12, 60, "ride-look8-05-route-23-north"),
        ("route23", 6, 32, "ride-look8-06-route-23-cave-doors"),
        ("victory_road_1f", 21, 11, "ride-look8-07-victory-road-1f"),
        ("victory_road_2f", 25, 11, "ride-look8-08-victory-road-2f"),
        ("victory_road_3f", 22, 11, "ride-look8-09-victory-road-3f"),
        ("indigo_plateau", 12, 12, "ride-look8-10-indigo-plateau"),
        ("indigo_center", 11, 13, "ride-look8-11-indigo-center"),
        ("indigo_center_2f", 7, 5, "ride-look8-12-indigo-center-2f"),
        ("league_lorelei", 6, 7, "ride-look8-13-lorelei"),
        ("league_bruno", 6, 7, "ride-look8-14-bruno"),
        ("league_agatha", 6, 7, "ride-look8-15-agatha"),
        ("league_lance", 15, 12, "ride-look8-16-lance"),
        ("league_champion", 6, 12, "ride-look8-17-champion"),
        ("hall_of_fame", 5, 6, "ride-look8-18-hall-of-fame"),
        ("route23", 12, 10, "ride-look8-19-route-23-plateau-foot"),
    ];
    // The first read of a place is slow (its pictures and shaders are made on first sight, and a shot before that shows the sky): the Scenery step
    // waits for that itself (the place drawn, no pipeline waiting to be made, the camera still), one rule for all of them.
    let mut v = Vec::new();
    for (map, x, y, name) in PLACES {
        v.push(Step::Place(map, x, y, Cell(0, -1)));
        v.extend([Step::Scenery, Step::Stands(map, x, y), Step::Shot(name)]);
    }
    v
}

/// 0.18.0, FL-1 to FL-13 played with real key events from Pallet's shore: the CHARIZARD carries him (the ride button), flies low and is
/// stopped by the pond as a walker is; X rises into the sky over the pond; X over the water is refused ("You can't land here yet.", no
/// SURF); X over the shore lands; the sky over Route 1 (not yet stood on) turns him round with its line. Pictures ride-flight-*.png.
/// SWEET SCENT's red (0.19.0): the world drawn plain, then at the full tint (the field shader fades every material but a person's or a
/// Pokemon's, FireRed's background palettes), then plain again. The player stands in the middle and is not faded.
fn scent_script() -> Vec<Step> {
    vec![Step::Wait(40), Step::Setup, Step::Wait(60), Step::Place("pallet", 13, 19, Cell(0, -1)), Step::Scenery, Step::PlayerDrawn, Step::CamSteady, Step::Shot("ride-scent-0-plain"), Step::CamMark,
        Step::Scent(true), Step::Wait(10), Step::Shot("ride-scent-1-red"), Step::Wait(10), Step::Check("scent: the red is on"), Step::Check("scent: the same camera as the plain still"),
        Step::Scent(false), Step::Wait(10), Step::Shot("ride-scent-2-plain-again"), Step::Wait(40)]
}

/// SOFTBOILED from the CHANSEY's card onto the PIDGEY (its two bars, then the line), and TELEPORT from the ABRA's card to the healing spot.
fn fieldmoves_script() -> Vec<Step> {
    vec![Step::Wait(40), Step::SetupFieldMoves, Step::Wait(60), Step::Place("route1", 12, 30, Cell(0, -1)), Step::Scenery, Step::PlayerDrawn, Step::CamSteady,
        Step::OpenCard(0), Step::UseFieldMove(field_move::SOFT_BOILED), Step::ChooseCard(1), Step::Wait(12), Step::Shot("fm-softboiled-1-bars"), Step::Wait(80),
        Step::Shot("fm-softboiled-2-line"), Step::Check("softboiled: the HP moved"), Step::Back(4), Step::Wait(30),
        Step::OpenCard(2), Step::UseFieldMove(field_move::TELEPORT), Step::Wait(30), Step::Shot("fm-teleport-1-scene"), Step::TeleportDone, Step::Wait(30),
        Step::Check("teleport: at the healing spot"), Step::Shot("fm-teleport-2-arrived"), Step::Wait(20)]
}

fn flight_script() -> Vec<Step> {
    let mut v = vec![Step::Wait(40), Step::SetupFlight, Step::Wait(60), Step::Place("pallet", 8, 16, Cell(0, 1)), Step::Scenery];
    v.extend([Step::RideSlot(0), Step::Mounted, Step::Check("on the CHARIZARD, a metre up"), Step::Shot("ride-flight-01-low")]);
    v.extend([Step::HoldUntilRefused(KeyCode::ArrowDown), Step::Check("the pond stops a low flyer"), Step::Shot("ride-flight-02-shore")]);
    v.extend([Step::Press(KeyCode::KeyX), Step::Wait(40), Step::Shot("ride-flight-03-rising"), Step::SkyAtRest, Step::Check("high in the sky"), Step::Shot("ride-flight-04-high")]);
    v.extend([Step::HoldUntilOverWater(KeyCode::ArrowDown), Step::Check("over the pond, nothing in the way"), Step::Shot("ride-flight-05-over-the-pond")]);
    v.extend([Step::Press(KeyCode::KeyX), Step::UntilLine, Step::Check("no landing on the water"), Step::Dismiss, Step::Wait(20)]);
    v.extend([Step::HoldUntilHome(KeyCode::ArrowUp), Step::Press(KeyCode::KeyX), Step::SkyLanded, Step::Check("landed on the shore, low again"), Step::Shot("ride-flight-06-landed")]);
    v.extend([Step::Press(KeyCode::KeyX), Step::SkyAtRest, Step::HoldUntilAnswer(KeyCode::ArrowUp), Step::UntilLine, Step::Check("a closed sky turns him round"), Step::Shot("ride-flight-07-closed-sky"), Step::Dismiss, Step::Wait(20)]);
    v
}

fn member(session: &mut persistence::Session, species: &str) {
    let id = session.data.ids[species];
    let m = Pokemon::create(&session.data, &mut session.state.rng, id, 20, 31, None, OtId::Player, session.state.trainer_id).expect("a Pokemon");
    session.state.party.push(m);
}

/// One `[growth]` line a second while a ride smoke runs: what could be growing without end (the PC's memory spikes of 2026-12-07: a ride smoke game
/// reached 9 GB): the step, every entity, and each asset kind's count (images with their bytes held). A job reads these beside the process's own
/// working set to say which one climbs.
pub(super) fn growth_log(
    sm: Res<RideSmoke>,
    time: Res<Time<Real>>,
    mut last: Local<f32>,
    entities: Query<Entity>,
    (meshes, images, standard, field): (Res<Assets<Mesh>>, Res<Assets<Image>>, Res<Assets<StandardMaterial>>, Res<Assets<super::letsgo_material::FieldMaterial>>),
    gltfs: Res<Assets<bevy::gltf::Gltf>>,
    scenes: Res<Assets<Scene>>,
    kept: Res<super::cpu_copies::MeshBounds>,
) {
    if sm.result.is_none() || time.elapsed_secs() - *last < 1. {
        return;
    }
    *last = time.elapsed_secs();
    let bytes: usize = images.iter().map(|(_, i)| i.data.as_ref().map_or(0, Vec::len)).sum();
    // Pixels still held in the main world by an image the render world also has (BL-3287 drops them once a texture is on the GPU), and the biggest one.
    let (held, held_n, biggest) = images.iter().fold((0usize, 0usize, 0usize), |(b, n, big), (_, i)| {
        let len = i.data.as_ref().map_or(0, Vec::len);
        let main = i.asset_usage.contains(bevy::asset::RenderAssetUsages::MAIN_WORLD);
        (b + if main { len } else { 0 }, n + usize::from(main && len > 0), big.max(len))
    });
    // What the meshes weigh (vertex and index bytes, `mesh_mb`; `mesh_main_mb` of it kept in the main world by the asset's usage) and what the
    // images weigh on the GPU with their mip chains (`gpu_image_mb`: size x block bytes x levels), so a process peak can be split.
    let (mesh_all, mesh_main) = meshes.iter().fold((0usize, 0usize), |(a, m), (_, mesh)| {
        let b = mesh.get_vertex_buffer_size() + mesh.get_index_buffer_bytes().map_or(0, <[u8]>::len);
        (a + b, m + if mesh.asset_usage.contains(bevy::asset::RenderAssetUsages::MAIN_WORLD) { b } else { 0 })
    });
    // Each mip level in whole texel blocks (wgpu's own sizes: `block_dimensions` and `block_copy_size`, so a block-compressed level is
    // ceil(w / 4) x ceil(h / 4) blocks of 8 or 16 bytes, not w x h of them); a 3D texture's depth halves per level, an array's layers do not.
    // A format with no copy size (a combined depth-stencil or Depth24Plus) is counted apart by number, never given a size it does not have.
    let (gpu_images, gpu_uncounted) = images.iter().fold((0usize, 0usize), |(sum, uncounted), (_, i)| {
        let d = &i.texture_descriptor;
        let Some(block) = d.format.block_copy_size(None) else { return (sum, uncounted + 1) };
        let (bw, bh) = d.format.block_dimensions();
        let mut total = 0usize;
        for level in 0..d.mip_level_count.max(1) {
            let (w, h) = ((d.size.width >> level).max(1), (d.size.height >> level).max(1));
            let layers = if d.dimension == bevy::render::render_resource::TextureDimension::D3 { (d.size.depth_or_array_layers >> level).max(1) } else { d.size.depth_or_array_layers };
            total += w.div_ceil(bw) as usize * h.div_ceil(bh) as usize * layers as usize * block as usize;
        }
        (sum + total, uncounted)
    });
    println!(
        "[growth] mesh_mb {} mesh_main_mb {} gpu_image_mb {} gpu_image_uncounted {} released {} released_mb {}",
        mesh_all / 1_048_576,
        mesh_main / 1_048_576,
        gpu_images / 1_048_576,
        gpu_uncounted,
        kept.released,
        kept.released_bytes / 1_048_576
    );
    println!(
        "[growth] t {:.0} step {} entities {} meshes {} images {} image_mb {} main_held_mb {} main_held_n {} biggest_mb {} standard {} field {} gltf {} scenes {}",
        time.elapsed_secs(),
        sm.at,
        entities.iter().count(),
        meshes.len(),
        images.len(),
        bytes / 1_048_576,
        held / 1_048_576,
        held_n,
        biggest / 1_048_576,
        standard.len(),
        field.len(),
        gltfs.len(),
        scenes.len()
    );
}

/// What the picture is made of at each still (0.18.3, why a built place can draw pure sky): where the camera is and what it looks through, the clear
/// colour, the scenery roots of the place (how many, how many hidden, how many in the camera's view), and how many meshes are in view at all.
/// One `[shot-log]` line per still, written the frame it is asked for.
pub(super) fn shot_log(
    sm: Res<RideSmoke>,
    s: Res<Simulation>,
    clear: Res<ClearColor>,
    mut seen: Local<usize>,
    cameras: Query<(&Camera, &Transform, &GlobalTransform, &Projection), With<super::SceneCamera>>,
    roots: Query<(Option<&Visibility>, &ViewVisibility), Or<(With<super::presentation::LetsGoScene>, With<super::presentation::MapPiece>)>>,
    meshes: Query<(&Mesh3d, &ViewVisibility)>,
    (mesh_assets, server, kept): (Res<Assets<Mesh>>, Res<AssetServer>, Res<super::cpu_copies::MeshBounds>),
) {
    if sm.result.is_none() || sm.shots.len() <= *seen {
        return;
    }
    *seen = sm.shots.len();
    let name = sm.shots.last().cloned().unwrap_or_default();
    let cam = cameras.single().map(|(c, t, g, p)| format!("active {} target {:?} at {:?} global {:?} projection {:?}", c.is_active, c.target, t.translation, g.translation(), p)).unwrap_or_else(|e| format!("no camera: {e}"));
    let hidden = roots.iter().filter(|(v, _)| v.is_some_and(|v| *v == Visibility::Hidden)).count();
    let in_view = roots.iter().filter(|(_, v)| v.get()).count();
    let meshes_in_view = meshes.iter().filter(|(_, v)| v.get()).count();
    // In view by visibility is not drawn: a mesh whose asset has not landed (or whose dependencies, the textures, have not) draws nothing.
    let no_mesh = meshes.iter().filter(|(m, _)| mesh_assets.get(&m.0).is_none() && !kept.released(m.0.id())).count();
    let not_loaded = meshes.iter().filter(|(m, _)| !server.is_loaded_with_dependencies(&m.0)).count();
    eprintln!("[shot-log] {name}: map {} cell {:?} displayed {:?}; {cam}; clear {:?}; scenery pieces {} (hidden {hidden}, in view {in_view}); meshes in view {meshes_in_view} of {} (asset missing {no_mesh}, not loaded with dependencies {not_loaded})", s.game.map, s.game.position, s.displayed, clear.0, roots.iter().count(), meshes.iter().count());
}

/// Whether the script holds this frame: a picture asked for is not yet taken (`asked`), or one taken is not yet written to its file (#750 third
/// read: the run moved on, and ended, with its last still in flight). The pictures written since are let go.
fn holds(sm: &mut RideSmoke, asked: bool) -> bool {
    sm.unsaved.retain(|f| !super::flat_check::captured(f));
    asked || !sm.unsaved.is_empty()
}

pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<RideSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut p: ResMut<Preferences>,
    mut session: ResMut<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    mut battle: ResMut<battle_screen::Screen>,
    (team, bag, menu, loaded, asked, pipes, evo): (Res<team_screen::Team>, Res<bag_screen::BagScreen>, Res<super::start_menu::StartMenu>, Res<super::scenery_loaded::SceneryLoaded>, Query<(), With<super::flat_check::PendingShot>>, Res<super::title_gate::PipelinesIdle>, Res<super::evolution_screen::Evolution>),
    mut exit: MessageWriter<AppExit>,
    mut ride: ResMut<ride_field::RideAsk>,
    vs: Res<super::vs_seeker_scene::VsSeekerScene>,
    (marks, camera, scenery, catalog): (Query<(&super::presentation::NpcPart, &Transform, &Visibility)>, Query<&Transform, With<super::SceneCamera>>, Res<super::models::Scenery>, Res<super::models::Catalog>),
    (fame, weather, server, mut view, loading): (Res<super::fame_screen::FameScreen>, Res<super::weather_screen::Weather>, Res<AssetServer>, ResMut<super::world_shots::ViewOverride>, super::smoke_clock::Loading),
    (mut pin, day_look, indoors, follow): (ResMut<super::daynight_scene::HourPin>, Res<super::daynight_scene::DayLook>, Res<super::daynight_scene::Indoors>, Res<super::follow_field::Follow>),
    drawn: (Query<(Entity, &super::models::Character, &Visibility, &GlobalTransform)>, Query<&Children>, Query<(&InheritedVisibility, &ViewVisibility, &GlobalTransform), With<Mesh3d>>, Res<Time<Real>>, Query<(&AnimationPlayer, &super::models::Playback)>),
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.done {
        return;
    }
    // A picture asked for waits for the render side's uploads (flat_check::release_shots), then for its file to be written: the script holds
    // still till it is saved, so it shows the place it was asked for in, and no step after it (nor the run's end) comes before it is on disk.
    // (The held frames are not counted: the hold comes before the count, as it came before the old counter.)
    if holds(sm, !asked.is_empty()) {
        return;
    }
    // The frame bounds count the game's own frames: a frame with files or people still loading is not one (smoke_clock.rs, D-946).
    if !sm.clock.counts(loading.pending(), "scene files and people") {
        return;
    }
    sm.frames = sm.clock.counted;
    sm.t += 1;
    for k in [KeyCode::Space, KeyCode::Enter, KeyCode::ArrowDown, KeyCode::ArrowUp, KeyCode::ArrowRight, KeyCode::ArrowLeft, KeyCode::ShiftLeft, KeyCode::KeyE, KeyCode::KeyX, KeyCode::KeyO, KeyCode::Tab] {
        keys.release(k);
    }
    // The people, the follower and the ridden Pokemon in view whose models are still loading (world_shots::people_loading): a picture of a place waits for them.
    let people = super::world_shots::people_loading(drawn.0.iter().map(|(_, ch, _, t)| (ch, t.translation())), &s);
    let shot = |sm: &mut RideSmoke, c: &mut Commands, name: &str| {
        // An older picture of the same name would pass for this one (the end waits for the file): it goes first, or the run fails naming it.
        let file = path.with_file_name(format!("{name}.png"));
        if file.exists()
            && let Err(e) = std::fs::remove_file(&file)
        {
            sm.check(&format!("{name}: the old picture is removed"), false, format!("{}: {e}", file.display()));
        }
        super::flat_check::shoot(c, file.clone());
        sm.unsaved.push(file);
        sm.shots.push(format!("{name}.png"));
    };
    if field.sighting() && !sm.sighted && p.field_scripts {
        sm.sighted = true;
        shot(sm, &mut c, "ride-12-trainer");
    }
    let finish = |sm: &mut RideSmoke, exit: &mut MessageWriter<AppExit>, session: &persistence::Session| {
        let passed = sm.checks.iter().all(|c| c["passed"] == true) && sm.checks.len() >= sm.min_checks;
        let json = serde_json::json!({ "passed": passed, "checks": sm.checks, "pictures": sm.shots, "frames": sm.frames,
            "error": (!session.error.is_empty()).then(|| session.error.clone()) });
        let _ = crate::smoke_report::write(path.clone(), serde_json::to_string_pretty(&json).unwrap_or_default());
        println!("ride smoke: {}", if passed { "PASS" } else { "FAIL" });
        sm.done = true;
        exit.write(if passed { AppExit::Success } else { AppExit::error() });
    };
    let Some(step) = sm.script.get(sm.at).cloned() else {
        // The run ends as the story bot's `capture` does (#777): no picture pending (the drive returns above while one is) and every
        // picture it asked for on disk (the easychat run at d8788e17 listed ride-easychat-7-after.png and exited before the capture came
        // back). A capture the engine handed back with no file saved is a named error; a capture still on its way is waited for.
        let missing: Vec<String> = sm.shots.iter().filter(|f| !path.with_file_name(f.as_str()).exists()).cloned().collect();
        if !missing.is_empty() {
            let lost: Vec<String> = missing.into_iter().filter(|f| super::flat_check::capture_recorded(&path.with_file_name(f.as_str()))).collect();
            if lost.is_empty() {
                return;
            }
            sm.check("every picture asked for is saved", false, format!("captured and not on disk: {lost:?}"));
        }
        finish(sm, &mut exit, &session);
        return;
    };
    // One key every few frames inside a step, so the game sees each press.
    let beat = sm.t % 6 == 1;
    match step {
        Step::Wait(n) => {
            if sm.t >= n {
                sm.next();
            }
        }
        Step::Setup => {
            session.state.play = Some(Play::Story);
            p.wild_encounters = true;
            p.roaming = false;
            for species in ["SPECIES_PIDGEY", "SPECIES_ARCANINE", "SPECIES_ONIX", "SPECIES_AERODACTYL", "SPECIES_RHYHORN"] {
                member(&mut session, species);
            }
            let bicycle = session.data.ids["ITEM_BICYCLE"];
            let persistence::Session { data, state, .. } = &mut *session;
            let _ = state.bag.add(data, &mut state.events, bicycle, 1);
            s.place("route1", Cell(12, 36), Some(Cell(0, -1)));
            sm.next();
        }
        Step::SetupBicycle(with_pokemon) => {
            if with_pokemon {
                member(&mut session, "SPECIES_ARCANINE");
            } else {
                session.state.play = Some(Play::Story);
                p.wild_encounters = false;
                p.roaming = false;
                member(&mut session, "SPECIES_PIDGEY");
                let bicycle = session.data.ids["ITEM_BICYCLE"];
                let persistence::Session { data, state, .. } = &mut *session;
                let _ = state.bag.add(data, &mut state.events, bicycle, 1);
                s.place("route1", Cell(12, 36), Some(if std::env::var("FR3D_RIDE_SMOKE").as_deref() == Ok("bicycle") { Cell(1, 0) } else { Cell(0, -1) }));
            }
            sm.next();
        }
        Step::RideHold(k, name) => {
            if sm.t == 1 {
                sm.ticks_from = s.game.ticks;
                sm.cell_from = Some(s.game.position);
                sm.cell_last = Some(s.game.position);
                sm.ticks_arrived = s.game.ticks;
                (sm.cells_ridden, sm.ticks_first, sm.cells_first, sm.walked) = (0, 0, 0, None);
                s.game.last_collision = firered_native_prototype::Collision::None;
            }
            // A cell reached: the game's own tick of the step's end (`Game::step_ended_at`). The field runs several game ticks in a frame, so
            // the next step may already be under way when the frame looks: more than one cell in one frame counts them all, and the pace is
            // read between the first cell seen and the last.
            if let Some(last) = sm.cell_last.filter(|l| *l != s.game.position) {
                let gone = ((s.game.position.0 - last.0).abs() + (s.game.position.1 - last.1).abs()) as u32;
                sm.cell_last = Some(s.game.position);
                sm.ticks_arrived = s.game.step_ended_at;
                let before = sm.cells_ridden;
                sm.cells_ridden += gone;
                if before == 0 {
                    (sm.ticks_first, sm.cells_first) = (s.game.step_ended_at, sm.cells_ridden);
                }
                if before < RIDE_CELLS / 2 && sm.cells_ridden >= RIDE_CELLS / 2 {
                    shot(sm, &mut c, name);
                }
            }
            if sm.cells_ridden >= RIDE_CELLS {
                // Exact: the ticks from the first cell seen to the last over the cells between them.
                sm.walked = Some(ride_pace(sm.ticks_first, sm.ticks_arrived, sm.cells_ridden - sm.cells_first + 1));
                sm.next();
            } else if let Some(why) = refusal(&s.game) {
                sm.check("the held ride goes on", false, format!("the game refused the step at {:?} after {} of {RIDE_CELLS} cells: {why:?}", s.game.position, sm.cells_ridden));
                sm.walked = None;
                sm.next();
            } else {
                keys.press(k);
            }
        }
        Step::BikeAsk => {
            ride.0 = Some(ride_field::Ask::Bicycle);
            sm.next();
        }
        Step::RideSlot(slot) => {
            ride.0 = Some(ride_field::Ask::Slot(slot));
            sm.next();
        }
        Step::Mounted => {
            let state = super::models::mount_draw(&drawn.0, &drawn.1, &drawn.2);
            if let Some(line) = s.game.dialogue.as_ref().and_then(|d| d.1.first().cloned()) {
                // NO_MOUNT: no party Pokemon may carry him here by the made files (an import without the kind's ride rows: the builders'
                // smoke assets have no rideable CHARIZARD); any other line is the field's own refusal.
                sm.check("the ride is answered with a mount", false, format!("the game said {line:?} at {:?} on {} (mount {:?})", s.game.position, s.game.map, s.game.mount));
                sm.next();
            } else if s.game.mount.is_some() {
                match state {
                    Some(d) if d.failed => {
                        sm.check("the ride is answered with a mount", false, format!("the mount's scene failed to load: {d:?}"));
                        sm.next();
                    }
                    Some(d) if d.ready => sm.next(),
                    _ => {}
                }
            }
        }
        Step::SetupSurf => {
            session.state.play = Some(Play::Story);
            p.wild_encounters = false;
            p.roaming = false;
            member(&mut session, "SPECIES_LAPRAS");
            let persistence::Session { data, state, .. } = &mut *session;
            // The badges of SURF (4) and STRENGTH (3) and their HMs: the save of a player who has been given them (FH-15).
            for k in [field_move::SURF, field_move::STRENGTH] {
                state.events.flag_set(0x820 + k as u16);
            }
            for hm in ["ITEM_HM03", "ITEM_HM04"] {
                let id = data.ids[hm];
                let _ = state.bag.add(data, &mut state.events, id, 1);
            }
            s.place("pallet", Cell(8, 16), Some(Cell(0, 1)));
            sm.next();
        }
        Step::SurfStep(k) => {
            if sm.t == 1 {
                sm.ticks_from = s.game.ticks;
                sm.cell_from = Some(s.game.position);
                sm.steps.clear();
            }
            note_step(sm, &s.game);
            let from = sm.cell_from.unwrap_or(s.game.position);
            let gone = (s.game.position.0 - from.0).abs() + (s.game.position.1 - from.1).abs();
            if gone >= 1 && s.game.motion.is_none() {
                sm.walked = Some(s.game.ticks - sm.ticks_from);
                sm.next();
            } else if sm.t > 300 {
                sm.walked = None;
                sm.ran_out(format!("no step was taken: at {:?} on {}", s.game.position, s.game.map));
                sm.next();
            } else {
                keys.press(k);
            }
        }
        Step::HoldUntilLand(k) => {
            if s.game.surf.is_none() && s.game.motion.is_none() && sm.t > 5 {
                sm.next();
            } else if sm.t > 600 {
                sm.ran_out(format!("still on the water or moving: at {:?} on {} (surf {:?})", s.game.position, s.game.map, s.game.surf.is_some()));
                sm.next();
            } else {
                keys.press(k);
            }
        }
        Step::PushBoulder(k, name) => {
            let boulder = field.actors.actors.iter().find(|a| a.present && a.object.script == "EventScript_StrengthBoulder" && (a.at.1 == s.game.position.1)).map(|a| a.at);
            if sm.t == 1 {
                sm.boulder_from = boulder;
                sm.push_seen = false;
            }
            if s.game.pushing > 0 {
                sm.push_seen = true;
                if s.game.pushing <= 22 && sm.sub == 0 {
                    sm.sub = 1;
                    shot(sm, &mut c, name);
                }
            }
            if sm.push_seen && s.game.pushing == 0 {
                sm.boulder_to = boulder;
                sm.next();
            } else if sm.t > 400 {
                sm.boulder_to = boulder;
                sm.ran_out(format!("the boulder's push never ended: pushing {} at {:?} on {}", s.game.pushing, s.game.position, s.game.map));
                sm.next();
            } else {
                keys.press(k);
            }
        }
        Step::SetupDayCare => {
            session.state.play = Some(Play::Story);
            p.wild_encounters = false;
            p.roaming = false;
            for species in ["SPECIES_CHARMANDER", "SPECIES_PIDGEY"] {
                let persistence::Session { data, state, .. } = &mut *session;
                let id = data.ids[species];
                let m = Pokemon::create(data, &mut state.rng, id, 5, 31, None, OtId::Player, state.trainer_id).expect("a Pokemon");
                state.party.push(m);
            }
            sm.money = session.state.money;
            s.place("route5_daycare", Cell(3, 5), Some(Cell(0, -1)));
            sm.next();
        }
        Step::SetupDeleter => {
            let persistence::Session { data, state, .. } = &mut *session;
            let (cut, scratch, growl, ember) = (data.ids["MOVE_CUT"], data.ids["MOVE_SCRATCH"], data.ids["MOVE_GROWL"], data.ids["MOVE_EMBER"]);
            if let Some(m) = state.party.first_mut() {
                m.moves = [cut, scratch, growl, ember];
                m.pp = [30, 35, 40, 25];
            }
            sm.next();
        }
        Step::RunScript(label) => {
            if sm.t == 1 {
                s.game.pending_script = Some((label.to_string(), String::new()));
            } else if sm.t > 20 && s.game.pending_script.is_none() && !field.active() {
                sm.next();
            }
        }
        Step::TalkTo(script) => {
            let person = field.actors.actors.iter().find(|a| a.present && a.object.script == script).map(|a| a.at);
            let map = s.world.map(&s.game.map);
            let found = person.and_then(|at| {
                [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)].into_iter().find_map(|d| {
                    let c = Cell(at.0 + d.0, at.1 + d.1);
                    (map.terrain_walkable(c) && !map.npcs.iter().any(|n| n.at == c)).then_some((c, Cell(-d.0, -d.1)))
                })
            });
            if sm.t == 1 {
                sm.free_for = 0;
                sm.talk_pressed = false;
                match found {
                    Some((c, face)) => {
                        let id = s.game.map.clone();
                        s.place(&id, c, Some(face));
                        for k in [KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight] {
                            keys.release(k);
                        }
                    }
                    None => {
                        sm.check("someone to talk to", false, format!("{script}: person {person:?}"));
                        sm.next();
                    }
                }
            } else {
                // BUG-62b49e98: the key goes in only while the field is quiet, again every 20 frames, until the talk has started.
                let up = s.game.dialogue.is_some() || s.game.script_locked || s.game.pending_script.is_some();
                let started = talk_started(up, sm.talk_pressed);
                if field.active() || up { sm.free_for = 0 } else { sm.free_for += 1 }
                // C04 (BUG-e7cb81e4): RED may stand off the talk cell (a walk's arrow key stayed down over the uncounted map-load frames).
                let in_place = found.is_none_or(|(c, _)| at_talk_place(s.game.position, c, s.free_active.then_some(s.free.position)));
                match talk_move(sm.free_for, sm.t, started, in_place) {
                    Talk::Press => {
                        sm.talk_pressed = true;
                        keys.press(KeyCode::Space)
                    }
                    Talk::Started => {
                        sm.free_for = 0;
                        sm.next();
                    }
                    Talk::GiveUp => {
                        sm.check("the talk started", false, format!("{script}: no dialogue or script after 600 frames"));
                        sm.free_for = 0;
                        sm.next();
                    }
                    Talk::Replace => {
                        if let Some((c, face)) = found {
                            let id = s.game.map.clone();
                            s.place(&id, c, Some(face));
                            for k in [KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight] {
                                keys.release(k);
                            }
                        }
                    }
                    Talk::Wait => {}
                }
            }
        }
        Step::Mash => {
            let busy = s.game.dialogue.is_some() || s.game.script_locked || s.game.pending_script.is_some() || field.active() || team.open;
            if busy {
                sm.free_for = 0;
                if sm.t % 20 == 10 {
                    keys.press(KeyCode::Space);
                }
            } else {
                sm.free_for += 1;
            }
            if sm.free_for > 60 && sm.t > 40 {
                sm.next();
            } else if sm.t > 2400 {
                // BUG-62b49e98: what the field is waiting on, so a script that never lets go is named by the run itself.
                sm.check("the script ends", false, format!("still busy: dialogue {} locked {} team {} field active {} waiting on {} entering {} pending {:?} at {:?} on {}; grid step {} sighting {} free step {} flying {}; {}", s.game.dialogue.is_some(), s.game.script_locked, team.open,
                    field.active(), field.waiting_on(), field.entering(), s.game.pending_script.as_ref().map(|p| p.0.as_str()), s.game.position, s.game.map, s.game.motion.is_some(), field.sighting(), s.free.moving, s.game.sky.is_some(), field.stall_report()));
                sm.next();
            }
        }
        Step::WalkUntilSteps(n) => {
            let steps = session.state.route5_day_care.as_ref().map_or(0, |d| d.steps);
            if steps >= n {
                sm.next();
            } else if sm.t > 9000 {
                sm.ran_out(format!("{steps} of {n} day-care steps counted"));
                sm.next();
            } else {
                keys.press(if (sm.t / 40) % 2 == 0 { KeyCode::ArrowRight } else { KeyCode::ArrowLeft });
            }
        }
        Step::SetupBreeding => {
            session.state.play = Some(Play::Story);
            p.wild_encounters = false;
            p.roaming = false;
            // The team: the male PIDGEY (another trainer's: the pair scores 70), the female (his own), then CHARMANDER. The chooser's first Pokemon goes in first, so
            // the two PIDGEY are left and CHARMANDER stays. FireRed's gender is the personality's low byte against the ratio (127: 0 female, 255 male).
            session.state.party.clear();
            for (species, personality, ot) in [("SPECIES_PIDGEY", 0xFF_u32, OtId::Preset(31337)), ("SPECIES_PIDGEY", 0x00, OtId::Player), ("SPECIES_CHARMANDER", 0x00, OtId::Player)] {
                let persistence::Session { data, state, .. } = &mut *session;
                let id = data.ids[species];
                let m = Pokemon::create(data, &mut state.rng, id, 5, 31, Some(personality), ot, state.trainer_id).expect("a Pokemon");
                state.party.push(m);
            }
            s.place("four_island_day_care", Cell(6, 6), Some(Cell(0, -1)));
            sm.next();
        }
        Step::WalkUntilEggWaiting => {
            if session.state.events.flag_get(firered_native_prototype::breeding::FLAG_PENDING_DAYCARE_EGG) {
                sm.next();
            } else if sm.t > 40000 {
                sm.ran_out(format!("no egg after {} steps: the Day Care counted {:?}", sm.t, session.state.day_care.mons.iter().flatten().map(|m| m.steps).collect::<Vec<_>>()));
                sm.next();
            } else {
                keys.press(if (sm.t / 40) % 2 == 0 { KeyCode::ArrowRight } else { KeyCode::ArrowLeft });
            }
        }
        Step::SetEggCycles(n) => {
            if let Some(egg) = session.state.party.iter_mut().find(|m| m.is_egg) {
                egg.set_friendship(n);
            }
            // The cycle counter ends its round at 255 (breeding.rs): 40 steps are left of this one. The walk here turns with the camera and meets the room's walls
            // (171 steps in 40000 frames on 1.3.0), so a whole round, or two, does not fit in its limit.
            session.state.day_care.step_counter = EGG_COUNTER_AT_START;
            sm.next();
        }
        Step::WalkUntilHatch => {
            if evo.hatch.is_some() {
                sm.next();
            } else if sm.t > 40000 {
                sm.ran_out(format!("no hatching after {} frames: the egg's cycles {:?}, the cycle counter {}", sm.t, session.state.party.iter().filter(|m| m.is_egg).map(|m| m.friendship).collect::<Vec<_>>(), session.state.day_care.step_counter));
                sm.next();
            } else if let Some(key) = hatch_walk_key(sm.t, s.game.dialogue.is_some() || s.game.script_locked || s.game.pending_script.is_some()) {
                keys.press(key);
            }
        }
        Step::HatchScene => {
            use super::hatch_screen::Step as Hs;
            match evo.hatch.as_ref().map(|h| (&h.step, h.frame())) {
                Some((Hs::Scene, frame)) if frame >= firered_native_prototype::hatch::starts().wobbles[0] + 40 && !sm.shots.iter().any(|f| f == "ride-daycare-10-hatch-wobbles.png") => shot(sm, &mut c, "ride-daycare-10-hatch-wobbles"),
                Some((Hs::Hatched, _)) if !sm.shots.iter().any(|f| f == "ride-daycare-11-hatched.png") => shot(sm, &mut c, "ride-daycare-11-hatched"),
                Some((Hs::Hatched, _)) if sm.t % 30 == 0 => keys.press(KeyCode::Space),
                // The nickname question: the cursor is on YES; down, then A answers NO (never on YES: that opens the naming screen, C04 12-22).
                Some((Hs::Ask(0), _)) if sm.t % 30 == 0 => keys.press(KeyCode::ArrowDown),
                Some((Hs::Ask(1), _)) if sm.t % 30 == 15 => keys.press(KeyCode::Space),
                Some(_) if sm.t > 6000 => {
                    sm.ran_out("the hatching scene never ended".to_string());
                    sm.next();
                }
                Some(_) => {}
                None if sm.t > 5 && sm.unsaved.is_empty() => sm.next(),
                None => {}
            }
        }
        Step::EasyChatOpen => {
            if let Err(e) = field.easy_chat_script_for_still() {
                sm.check("EventScript_GiveProfile starts", false, e);
            }
            s.game.script_locked = true;
            sm.next();
        }
        Step::EasyChatKey(k) => {
            if field.easy_chat_settled().is_some() {
                keys.press(k);
                sm.next();
            }
        }
        Step::EasyChatShot(name, is) => {
            if let Some(f) = field.easy_chat_settled() {
                use firered_native_prototype::easy_chat_flow::Phase;
                let table = &f.table;
                let (ok, detail) = match is {
                    EasyChatIs::Places => (f.phase == Phase::Field && (f.row, f.col) == (0, 0) && f.words == f.opened_with, format!("{:?} at {},{} words {:?} opened with {:?}", f.phase, f.row, f.col, f.words, f.opened_with)),
                    EasyChatIs::Groups => (f.phase == Phase::Group && !f.alpha, format!("{:?} alpha {}", f.phase, f.alpha)),
                    EasyChatIs::Abc => (f.phase == Phase::Group && f.alpha && (f.gx, f.gy) == (0, 0), format!("{:?} alpha {} at {},{}", f.phase, f.alpha, f.gx, f.gy)),
                    EasyChatIs::LetterA => {
                        let texts: Vec<String> = f.list.iter().map(|w| table.text_of(*w)).collect();
                        (f.phase == Phase::Word && f.alpha && f.w_above == 0 && !texts.is_empty() && texts.iter().all(|t| t.starts_with('A')), format!("{:?} rows above {} words {texts:?}", f.phase, f.w_above))
                    }
                    EasyChatIs::SecondPage => {
                        // PlaceSelectedWord's word: the one under the cursor, which the next A puts in the first place.
                        let at = 2 * (f.wy + f.w_above) + f.wx;
                        let word = usize::try_from(at).ok().and_then(|i| f.list.get(i)).copied();
                        if let Some(word) = word {
                            sm.easy_chat_words = f.words.clone();
                            sm.easy_chat_words[0] = word;
                        }
                        (f.phase == Phase::Word && f.w_above == 4 && (f.wx, f.wy) == (0, 0) && word.is_some(), format!("{:?} rows above {} cursor {},{} word {word:?} (at {at})", f.phase, f.w_above, f.wx, f.wy))
                    }
                    EasyChatIs::OkQuestion => (f.phase == Phase::Confirm && f.yes_no == 0 && !p.menu, format!("{:?} cursor {} panel over it {}", f.phase, f.yes_no, p.menu)),
                };
                sm.check(&format!("{name}: {is:?}"), ok, detail);
                shot(sm, &mut c, name);
                sm.next();
            }
        }
        Step::EasyChatSaid => {
            let said = s.game.dialogue.as_ref().and_then(|d| d.1.first().cloned());
            if !field.easy_chat_open() && let Some(said) = said {
                let table = firered_native_prototype::easy_chat::EasyChat::source();
                let wanted = table.phrase(&sm.easy_chat_words, 2, 2);
                let profile = session.state.easy_chat_profile.clone();
                let ok = sm.easy_chat_words.len() == 4 && profile == sm.easy_chat_words && said == wanted && !p.menu;
                sm.check("ShowEasyChatMessage: the profile made", ok, format!("saved {profile:?} made {:?} said {said:?} wanted {wanted:?} panel over it {}", sm.easy_chat_words, p.menu));
                sm.next();
            }
        }
        Step::SetupFame => {
            session.state.play = Some(Play::Story);
            p.wild_encounters = false;
            p.roaming = false;
            p.field_scripts = true;
            member(&mut session, "SPECIES_PIDGEY");
            let persistence::Session { data, state, .. } = &mut *session;
            let id = data.ids["ITEM_FAME_CHECKER"];
            let _ = state.bag.add(data, &mut state.events, id, 1);
            let at = s.world.map("pallet").signs.iter().find(|x| x.script == "PalletTown_EventScript_OaksLabSign").map(|x| x.at).unwrap_or(Cell(13, 12));
            s.place("pallet", Cell(at.0, at.1 + 1), Some(Cell(0, -1)));
            sm.next();
        }
        Step::SignA => {
            if sm.t == 1 {
                keys.press(KeyCode::Space);
            } else {
                sm.next();
            }
        }
        Step::SetupOld => {
            session.state.play = Some(Play::Story);
            p.wild_encounters = false;
            p.roaming = false;
            member(&mut session, "SPECIES_CHARMANDER");
            let persistence::Session { data, state, .. } = &mut *session;
            let id = data.ids["ITEM_TEACHY_TV"];
            let _ = state.bag.add(data, &mut state.events, id, 1);
            s.place("pallet", Cell(6, 8), Some(Cell(0, -1)));
            sm.next();
        }
        Step::HoldToMap(k, map) => {
            if s.game.map == map && s.game.motion.is_none() {
                sm.next();
            } else if sm.t > 600 {
                sm.ran_out(format!("not on {map}: at {:?} on {}", s.game.position, s.game.map));
                sm.next();
            } else if s.game.map != map {
                keys.press(k);
            }
        }
        Step::Recap => {
            let mut recap = std::mem::take(&mut session.recap);
            recap.begin(&mut s, &mut session);
            session.recap = recap;
            sm.next();
        }
        Step::UntilRecapOver => {
            if !session.recap.active() {
                sm.next();
            } else if sm.t > 3600 {
                sm.ran_out(format!("the recap has not ended: at {:?} on {}", s.game.position, s.game.map));
                sm.next();
            } else if sm.t % 60 == 0 {
                keys.press(KeyCode::Space);
            }
        }
        Step::SetupSeeker => {
            session.state.play = Some(Play::Story);
            p.wild_encounters = false;
            p.roaming = false;
            member(&mut session, "SPECIES_CHARMANDER");
            let persistence::Session { data, state, .. } = &mut *session;
            let id = data.ids["ITEM_VS_SEEKER"];
            let _ = state.bag.add(data, &mut state.events, id, 1);
            state.events.flag_set(0x292);
            state.events.flag_set(0x500 + 89);
            state.vs_seeker.battery = 100;
            s.place("route3", Cell(17, 5), Some(Cell(0, -1)));
            sm.next();
        }
        Step::UntilEmpty => {
            if session.state.vs_seeker.battery == 0 {
                sm.next();
            } else if sm.t > 900 {
                sm.ran_out(format!("the VS SEEKER's battery is {}, not 0", session.state.vs_seeker.battery));
                sm.next();
            }
        }
        Step::StandByBen => {
            let who = trainer_local();
            let ben = field.actors.actors.iter().find(|a| a.object.local_id == who).map(|a| a.at);
            let map = s.world.map(&s.game.map);
            if let Some(at) = ben {
                let spot = [Cell(2, 2), Cell(-2, 2), Cell(1, 3), Cell(-1, 3), Cell(2, 1), Cell(-2, 1), Cell(0, 2)]
                    .into_iter()
                    .map(|d| Cell(at.0 + d.0, at.1 + d.1))
                    .find(|c| map.terrain_walkable(*c) && !map.npcs.iter().any(|n| n.at == *c));
                if let Some(c) = spot {
                    let id = s.game.map.clone();
                    s.place(&id, c, Some(Cell(0, -1)));
                    // The camera goes there at once (presentation.rs takes the cut); Step::Scenery waits until it has.
                    view.cut = true;
                    // A placement like Place's: the camera's steadiness is read afresh from here (the Scenery step after it waits for it).
                    sm.cam_last = None;
                }
            }
            sm.next();
        }
        Step::IntoSight => {
            let who = trainer_local();
            let map = s.world.map(&s.game.map);
            let line = field.actors.actors.iter().find(|a| a.object.local_id == who).map(|a| (a.at, a.facing, i32::from(a.object.trainer_sight)));
            match line {
                Some((at, f, n)) if n > 1 && (1..=n).all(|d| map.walkable(Cell(at.0 + f.0 * d, at.1 + f.1 * d))) => {
                    let end = Cell(at.0 + f.0 * n, at.1 + f.1 * n);
                    let id = s.game.map.clone();
                    s.place(&id, end, Some(Cell(-f.0, -f.1)));
                    sm.cam_last = None;
                }
                other => sm.check("the trainer's sight ends on a free cell he walks up from", false, format!("trainer {who}: (at, facing, sight) {other:?}")),
            }
            sm.next();
        }
        Step::SightShot(point, name) => {
            let now = match camera.single() {
                Ok(t) => Some(t.translation),
                Err(e) => {
                    sm.check(&format!("{name}: the third-person camera is there"), false, format!("{e}"));
                    sm.next();
                    return;
                }
            };
            let still = now.is_some() && now == sm.cam_last;
            sm.cam_last = now;
            let focus = field.sighting_focus();
            let over = sm.sighted && focus.is_none();
            // (at this point, already past it): the sighting's own state (field_screen Sighting: walking once the "!" is gone, none once he has
            // walked up and his script runs), then his talk in the box, then his battle.
            let (here, past) = match point {
                Sight::Exclaim => (focus.is_some_and(|(_, walking)| !walking), focus.is_some_and(|(_, walking)| walking) || over),
                Sight::Walking => (focus.is_some_and(|(_, walking)| walking), over),
                Sight::Talk => (over && s.game.dialogue.is_some(), battle.active),
            };
            let said = format!("{name}: pictured while the sighting was at {point:?}");
            if here && sight_picture_due(point, sm.t, still) && pipes.0 {
                shot(sm, &mut c, name);
                sm.check(&said, true, format!("camera at {now:?}, sighting {focus:?}"));
                sm.next();
            } else if past {
                sm.check(&said, false, format!("camera at {now:?}, still {still}, pipelines idle {}", pipes.0));
                sm.next();
            } else if sm.t % 600 == 0 {
                eprintln!("[ride-smoke] {name}: still waiting for the sighting at {point:?}: sighting {focus:?}, seen before {}, dialogue {}, camera at {now:?}, still {still}, pipelines idle {}", sm.sighted, s.game.dialogue.is_some(), pipes.0);
            }
        }
        Step::TalkUntilBattle => {
            if battle.active {
                sm.battle_seen = true;
                sm.next();
            } else {
                if beat && s.game.dialogue.is_some() {
                    keys.press(KeyCode::Space);
                }
                if sm.t % 600 == 0 {
                    eprintln!("[ride-smoke] still waiting for the trainer's battle: dialogue {:?}, sighting {:?}", s.game.dialogue.as_ref().map(|d| d.1.first().cloned()), field.sighting_focus());
                }
            }
        }
        Step::ShotMark(name) => {
            let up = field.actors.emote_of(9);
            let shown: Vec<Vec3> = marks.iter().filter(|(n, _, v)| n.emote && n.id == 9 && **v != Visibility::Hidden).map(|(_, t, _)| t.translation).collect();
            // A mark that has just started is waited for until it has been shown a frame (the parts follow the counter by one frame).
            let started = up > 0 && !shown.is_empty() && up < 55;
            if started || sm.t > 600 {
                if !started {
                    sm.ran_out(format!("the mark never showed: counter {up}, parts shown {}", shown.len()));
                }
                let ben = field.actors.actors.iter().find(|a| a.object.local_id == 9).map(|a| a.at);
                let ground = ben.map_or(0., |at| scenery.ground(p.letsgo_scenery, &s.game.map, at.0 as f32, at.1 as f32));
                let cam = camera.single().ok();
                let above = !shown.is_empty() && shown.iter().all(|t| t.y > ground);
                let inside = !shown.is_empty() && cam.is_some_and(|cam| shown.iter().all(|t| super::presentation::in_picture(cam, *t)));
                shot(sm, &mut c, name);
                sm.check("BEN's mark is drawn above the ground and inside the picture", up > 0 && above && inside,
                    format!("emote {up} parts shown {} ground {ground:.2} heights {:?} above {above} inside {inside}", shown.len(), shown.iter().map(|t| t.y).collect::<Vec<_>>()));
                sm.next();
            }
        }
        Step::UntilMarked => {
            let marked = field.actors.actors.iter().any(|a| a.object.local_id == 9 && a.emote > 0);
            if marked {
                sm.next();
            } else if sm.t > 600 {
                sm.ran_out("no mark above the person with local id 9".into());
                sm.next();
            }
        }
        Step::Charge => {
            session.state.vs_seeker.battery = 100;
            sm.next();
        }
        Step::SkipIfBenReady(n) => {
            if session.state.vs_seeker.is_ready(9) {
                sm.at += n;
            }
            sm.next();
        }
        Step::FaceBen => {
            let ben = field.actors.actors.iter().find(|a| a.object.local_id == 9).map(|a| a.at);
            if let Some(at) = ben {
                s.place("route3", Cell(at.0, at.1 + 1), Some(Cell(0, -1)));
            }
            if sm.t >= 10 {
                keys.press(KeyCode::Space);
                sm.next();
            }
        }
        Step::UntilBattle => {
            if battle.active {
                sm.next();
            } else if sm.t % 24 == 12 {
                keys.press(KeyCode::Space);
            }
        }
        Step::WinBattle => {
            if sm.t < 30 {
                return;
            }
            battle.battle.winner = Some(0);
            battle.active = false;
            sm.next();
        }
        Step::Dismiss => {
            let busy = vs.busy() || s.game.dialogue.is_some() || s.game.script_locked || s.game.pending_script.is_some() || field.active() || battle.active;
            if busy {
                sm.free_for = 0;
                if sm.t % 24 == 12 && !battle.active && (s.game.dialogue.is_some() || s.game.pending_script.is_some()) {
                    keys.press(KeyCode::Space);
                }
            } else {
                sm.free_for += 1;
            }
            if sm.free_for > 40 {
                sm.next();
            }
        }
        step @ (Step::UseSeeker | Step::UseTv) => {
            let item = session.data.ids[if matches!(step, Step::UseTv) { "ITEM_TEACHY_TV" } else { "ITEM_VS_SEEKER" }];
            let on_item = bag_screen::items(&session, bag.pocket).iter().any(|(id, _)| *id == item);
            if !beat {
                return;
            }
            let has_team = !session.state.party.is_empty();
            let has_dex = session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG);
            match sm.sub {
                0 => {
                    keys.press(KeyCode::Enter);
                    sm.sub = 1;
                }
                1 if !menu.open => keys.press(KeyCode::Enter),
                1 if menu.current(has_team, has_dex) == Some(super::start_menu::Entry::Bag) => {
                    keys.press(KeyCode::Space);
                    sm.sub = 4;
                }
                1 => keys.press(KeyCode::ArrowDown),
                4..=60 if !on_item => {
                    keys.press(KeyCode::KeyE);
                    sm.sub += 1;
                }
                4..=60 => sm.sub = 100,
                100 | 101 => {
                    keys.press(KeyCode::Space);
                    sm.sub += 1;
                }
                _ => sm.next(),
            }
        }
        Step::UseFame => {
            let item = session.data.ids["ITEM_FAME_CHECKER"];
            let on_item = bag_screen::items(&session, bag.pocket).iter().any(|(id, _)| *id == item);
            if !beat {
                return;
            }
            let has_team = !session.state.party.is_empty();
            let has_dex = session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG);
            match sm.sub {
                0 => {
                    keys.press(KeyCode::Enter);
                    sm.sub = 1;
                }
                1 if !menu.open => keys.press(KeyCode::Enter),
                1 if menu.current(has_team, has_dex) == Some(super::start_menu::Entry::Bag) => {
                    keys.press(KeyCode::Space);
                    sm.sub = 4;
                }
                1 => keys.press(KeyCode::ArrowDown),
                4..=60 if !on_item => {
                    keys.press(KeyCode::KeyE);
                    sm.sub += 1;
                }
                4..=60 => sm.sub = 100,
                100 | 101 => {
                    keys.press(KeyCode::Space);
                    sm.sub += 1;
                }
                _ => sm.next(),
            }
        }
        Step::SkyAtRest | Step::SkyLanded => {
            // The game's own flight state ends the wait; a line instead (the rise or the landing refused) fails it by name.
            let rising = matches!(sm.script[sm.at], Step::SkyAtRest);
            let done = if rising { s.game.sky.as_ref().is_some_and(|k| k.rising && !k.moving()) } else { s.game.sky.is_none() };
            if done {
                sm.next();
            } else if let Some(said) = s.game.sky_said.clone().or_else(|| s.game.dialogue.as_ref().and_then(|d| d.1.first().cloned())) {
                let what = if rising { "the rise ends high in the sky" } else { "the landing ends on the ground" };
                sm.check(what, false, format!("the game said {said:?} at {:?} on {} (sky {:?})", s.game.position, s.game.map, s.game.sky));
                sm.next();
            }
        }
        Step::Scent(on) => {
            field.sweet_use = on.then(field_move::Scent::tinted);
            sm.next();
        }
        Step::PlayerDrawn => {
            if drawn.0.iter().any(|(_, c, v, _)| c.is_player() && *v != Visibility::Hidden) {
                sm.next();
            } else if sm.t > 1500 {
                sm.check("the player's model is drawn", false, "never".into());
                sm.next();
            }
        }
        Step::CamSteady => {
            let now = camera.single().ok().map(|t| t.translation);
            sm.cam_still = if now.is_some() && now == sm.cam_last { sm.cam_still + 1 } else { 0 };
            sm.cam_last = now;
            if sm.cam_still >= 1 {
                sm.next();
            } else if sm.t > 1500 {
                sm.check("the camera is steady", false, format!("still moving after 1500 frames at {now:?}"));
                sm.next();
            }
        }
        Step::CamMark => {
            sm.cam_mark = camera.single().ok().map(|t| t.translation);
            sm.next();
        }
        Step::SetupFieldMoves => {
            session.state.play = Some(Play::Story);
            p.wild_encounters = false;
            p.roaming = false;
            member(&mut session, "SPECIES_CHANSEY");
            member(&mut session, "SPECIES_PIDGEY");
            member(&mut session, "SPECIES_ABRA");
            let pidgey = &mut session.state.party[1];
            pidgey.hp = pidgey.stats[0] / 3;
            if let Some(i) = s.world.respawns.iter().position(|r| r.fly_map.as_deref() == Some("viridian")) {
                session.state.respawn = u16::try_from(i + 1).unwrap_or(0);
            }
            s.place("route1", Cell(12, 30), Some(Cell(0, -1)));
            sm.next();
        }
        Step::UseFieldMove(k) => {
            if sm.sub == 0 {
                if beat {
                    let hm = team.list().iter().position(|a| *a == team_screen::Action::Hm);
                    match (team.mode.clone(), hm) {
                        (team_screen::Mode::Actions(i), Some(n)) if i == n => keys.press(KeyCode::Space),
                        (team_screen::Mode::Actions(i), Some(n)) if i < n => keys.press(KeyCode::ArrowRight),
                        (team_screen::Mode::HmMenu(i), _) => match team.hm_moves.iter().position(|m| *m == k) {
                            Some(n) if n == i => {
                                keys.press(KeyCode::Space);
                                sm.sub = 1;
                            }
                            Some(n) if n > i => keys.press(KeyCode::ArrowDown),
                            Some(_) => keys.press(KeyCode::ArrowUp),
                            None => {
                                sm.check("the field move is in the FIELD list", false, format!("{k} not in {:?}", team.hm_moves));
                                sm.sub = 1;
                            }
                        },
                        _ => {}
                    }
                }
            } else if sm.t % 6 == 3 {
                sm.next();
            }
        }
        Step::ChooseCard(n) => {
            if sm.sub == 0 {
                if beat && team.softboiled.is_some() {
                    if team.cursor == n {
                        keys.press(KeyCode::Space);
                        sm.sub = 1;
                    } else if team.cursor < n {
                        keys.press(KeyCode::ArrowDown);
                    } else {
                        keys.press(KeyCode::ArrowUp);
                    }
                }
            } else if sm.t % 6 == 3 {
                sm.next();
            }
        }
        Step::TeleportDone => {
            if field.teleport_use.is_none() && !s.game.script_locked && sm.t > 1 {
                sm.next();
            }
        }
        Step::Check(name) if name.starts_with("softboiled: ") || name.starts_with("teleport: ") => {
            let (ok, detail) = if name.starts_with("softboiled: ") {
                // fldeff_softboiled.c 47-60: a fifth of the user's maximum HP goes from it to the one chosen, no more than that one lacks.
                let party = &session.state.party;
                let (giver, taker) = (&party[0], &party[1]);
                let fifth = giver.stats[0] / 5;
                let want = (giver.stats[0] - fifth, (taker.stats[0] / 3 + fifth).min(taker.stats[0]));
                ((giver.hp, taker.hp) == want, format!("{:?} want {want:?}", (giver.hp, taker.hp)))
            } else {
                let spot = usize::from(session.state.respawn).checked_sub(1).and_then(|i| s.world.respawns.get(i));
                let want = spot.and_then(|r| r.fly_map.clone().map(|m| (m, Cell(r.fly_x, r.fly_y))));
                (want.as_ref().is_some_and(|(m, c)| *m == s.game.map && *c == s.game.position), format!("at {} {:?} want {want:?}", s.game.map, s.game.position))
            };
            sm.check(name, ok, detail);
            sm.next();
        }
        Step::Check(name) if name.starts_with("scent: ") => {
            let (ok, detail) = if name.ends_with("the same camera as the plain still") {
                let now = camera.single().ok().map(|t| t.translation);
                (now.is_some() && now == sm.cam_mark, format!("{now:?} against {:?}", sm.cam_mark))
            } else {
                (field.sweet_use.is_some_and(|k| k.y() == 8), format!("{:?}", field.sweet_use))
            };
            sm.check(name, ok, detail);
            sm.next();
        }
        Step::SetupFlight => {
            session.state.play = Some(Play::Story);
            p.wild_encounters = false;
            p.roaming = false;
            member(&mut session, "SPECIES_CHARIZARD");
            let persistence::Session { data, state, .. } = &mut *session;
            // The THUNDERBADGE (FLY's badge, field move 2) and FLY's HM: the save of a player who has been given them (FH-15). Not SURF.
            state.events.flag_set(0x820 + field_move::FLY as u16);
            let hm = data.ids["ITEM_HM02"];
            let _ = state.bag.add(data, &mut state.events, hm, 1);
            s.place("pallet", Cell(8, 16), Some(Cell(0, 1)));
            sm.next();
        }
        Step::SetupPoison => {
            session.state.play = Some(Play::Story);
            p.wild_encounters = true;
            p.roaming = false;
            member(&mut session, "SPECIES_CHARMANDER");
            let persistence::Session { data, state, .. } = &mut *session;
            let id = data.ids["ITEM_ANTIDOTE"];
            let _ = state.bag.add(data, &mut state.events, id, 1);
            // Poisoned (STATUS1_POISON), as a battle leaves a Pokemon.
            state.party[0].status |= 1 << 3;
            s.place("route1", Cell(11, 8), Some(Cell(0, -1)));
            sm.next();
        }
        Step::UseAntidote => {
            let item = session.data.ids["ITEM_ANTIDOTE"];
            let on_item = bag_screen::items(&session, bag.pocket).iter().any(|(id, _)| *id == item);
            if !beat {
                return;
            }
            let has_team = !session.state.party.is_empty();
            let has_dex = session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG);
            match sm.sub {
                0 => {
                    keys.press(KeyCode::Enter);
                    sm.sub = 1;
                }
                1 if !menu.open => keys.press(KeyCode::Enter),
                1 if menu.current(has_team, has_dex) == Some(super::start_menu::Entry::Bag) => {
                    keys.press(KeyCode::Space);
                    sm.sub = 4;
                }
                1 => keys.press(KeyCode::ArrowDown),
                4..=60 if !on_item => {
                    keys.press(KeyCode::KeyE);
                    sm.sub += 1;
                }
                4..=60 => sm.sub = 100,
                100 | 101 => {
                    keys.press(KeyCode::Space);
                    sm.sub += 1;
                }
                _ => sm.next(),
            }
        }
        Step::Check(name) if name.starts_with("road: ") => {
            use firered_native_prototype::riding::{CANT_DISMOUNT, FLAG_SYS_ON_CYCLING_ROAD};
            let flag = session.state.events.flag_get(FLAG_SYS_ON_CYCLING_ROAD);
            let mount = s.game.mount.map(|m| m.species);
            let bicycle = mount == Some(0);
            let arcanine = mount == Some(session.data.ids["SPECIES_ARCANINE"]);
            let refused = s.game.dialogue.as_ref().and_then(|d| d.1.first()).is_some_and(|l| l == CANT_DISMOUNT);
            let ok = match name {
                "road: on the BICYCLE on the road" => flag && bicycle && s.game.map == "route16",
                "road: the BICYCLE is not got off" => flag && bicycle && refused,
                "road: on Route 17's slope" => flag && bicycle && s.game.map == "route17",
                "road: the slope took him down" => bicycle && sm.cell_from.is_some_and(|c| s.game.position.0 == c.0 && s.game.position.1 >= c.1 + 3),
                "road: changed to the ARCANINE" => flag && arcanine && s.game.dialogue.is_none(),
                "road: the ARCANINE is not got off" => flag && arcanine && refused,
                "road: back on the BICYCLE" => flag && bicycle && s.game.dialogue.is_none(),
                "road: at Route 18's gate, still riding" => flag && mount.is_some() && s.game.map == "route18",
                "road: through the far gate, the flag clear" => !flag && s.game.map == "route18" && s.game.position.0 >= 49,
                "road: past it he walks again" => !flag && mount.is_none() && s.game.dialogue.is_none(),
                _ => false,
            };
            sm.check(name, ok, format!("on {} at {:?}, mount {:?}, flag {flag}, dialogue {:?}", s.game.map, s.game.position, s.game.mount, s.game.dialogue));
            sm.next();
        }
        Step::Check(name) if name.starts_with("status: ") => {
            let m = &session.state.party[0];
            let (ok, detail) = match name {
                "status: still poisoned after the battle" => (m.status & (1 << 3) != 0, format!("status {:#x}", m.status)),
                "status: the team screen's card says PSN" => (super::pokemon_screen::card_status(m) == Some("PSN"), format!("status {:#x} word {:?}", m.status, super::pokemon_screen::card_status(m))),
                "status: ANTIDOTE cures the poison and nothing else" => (m.status & 0xff == 0, format!("status {:#x} (sleep is bits 0-2, poison bit 3)", m.status)),
                other => (false, format!("no such check {other}")),
            };
            sm.check(name, ok, detail);
            sm.next();
        }
        Step::SetupRoad(bicycle) => {
            if bicycle {
                let item = session.data.ids["ITEM_BICYCLE"];
                let persistence::Session { data, state, .. } = &mut *session;
                let _ = state.bag.add(data, &mut state.events, item, 1);
                // FireRed's gates ask for the flag, not the item (the OnTransition lifts their trigger by FLAG_GOT_BICYCLE).
                state.events.flag_set(0x271);
            } else {
                session.state.play = Some(Play::Story);
                p.wild_encounters = false;
                p.roaming = false;
                member(&mut session, "SPECIES_ARCANINE");
                let beaten: Vec<u16> = ["route16", "route17", "route18"].iter().filter_map(|m| field.actor_data.maps.get(*m))
                    .flat_map(|m| m.objects.iter().filter(|o| o.trainer_type != 0)).filter_map(|o| field.trainer_of(&o.script)).collect();
                for id in beaten {
                    session.state.events.flag_set(0x500 + id);
                }
            }
            sm.next();
        }
        Step::Walk(k, map, low, high) => {
            let still = sm.stood_for(s.game.position, s.game.dialogue.is_some());
            if s.game.map == map && (low..=high).contains(&s.game.position.0) && s.game.motion.is_none() {
                sm.next();
            } else if still > STUCK_FRAMES || sm.t > 1800 {
                sm.check(&format!("walked to {map} x {low}..{high}"), false, format!("on {} at {:?}, dialogue {:?}", s.game.map, s.game.position, s.game.dialogue));
                sm.next();
            } else if s.game.dialogue.is_some() {
                if sm.t % 24 == 12 {
                    keys.press(KeyCode::Space);
                }
            } else {
                keys.press(k);
            }
        }
        Step::WalkTo(map, x, y) => {
            // No way at all, or a way that moves him nowhere, fails at once by its place; it never stands to the frame budget.
            let still = sm.stood_for(s.game.position, s.game.dialogue.is_some());
            if s.game.map == map && s.game.position == Cell(x, y) && s.game.motion.is_none() {
                sm.next();
            } else if still > STUCK_FRAMES || sm.t > 20000 {
                sm.check(&format!("walked to {map} {x},{y}"), false, format!("on {} at {:?}, dialogue {:?}", s.game.map, s.game.position, s.game.dialogue));
                sm.next();
            } else if s.game.dialogue.is_some() {
                if sm.t % 24 == 12 {
                    keys.press(KeyCode::Space);
                }
            } else {
                let blocked: std::collections::HashSet<(String, Cell)> = ["route16", "route17", "route18"].iter()
                    .flat_map(|m| field.actor_data.maps.get(*m).into_iter().flat_map(|d| d.objects.iter()).filter(|o| o.here(&session.state)).map(move |o| (m.to_string(), o.at))).collect();
                if let Some(d) = road_way(&s.world, (s.game.map.as_str(), s.game.position), s.game.collision_elevation(&s.world), (map, Cell(x, y)), &blocked) {
                    keys.press(arrow(d));
                }
            }
        }
        Step::TurnedBack(k, check, name) => {
            let line = s.game.dialogue.as_ref().map(|d| d.1.join(" ").replace('\n', " "));
            if sm.sub == 0 {
                if line.is_some() {
                    sm.said.clear();
                    sm.sub = if s.game.mount.is_some() { 2 } else { 1 };
                    sm.free_for = 0;
                } else if sm.t > 900 {
                    sm.check(check, false, format!("nobody stopped him: on {} at {:?}", s.game.map, s.game.position));
                    sm.next();
                } else {
                    keys.press(k);
                }
            } else {
                if let Some(line) = line.filter(|l| !sm.said.contains(l.as_str())) {
                    if line.contains("CYCLING ROAD") {
                        shot(sm, &mut c, name);
                    }
                    sm.said.push_str(&line);
                    sm.said.push(' ');
                }
                let busy = s.game.dialogue.is_some() || s.game.script_locked || s.game.pending_script.is_some() || field.active();
                sm.free_for = if busy { 0 } else { sm.free_for + 1 };
                if busy && s.game.dialogue.is_some() && sm.t % 48 == 24 {
                    keys.press(KeyCode::Space);
                }
                if sm.free_for > 40 {
                    let flag = session.state.events.flag_get(firered_native_prototype::riding::FLAG_SYS_ON_CYCLING_ROAD);
                    let as_he_came = s.game.mount.is_some() == (sm.sub == 2);
                    let ok = sm.said.contains("CYCLING ROAD") && s.game.map.ends_with("_gate_1f") && !flag && as_he_came;
                    sm.check(check, ok, format!("{:?} on {} at {:?}, mount {:?}, flag {flag}", sm.said, s.game.map, s.game.position, s.game.mount));
                    sm.next();
                } else if sm.t > 3000 {
                    sm.check(check, false, format!("never let go: {:?} on {} at {:?}", sm.said, s.game.map, s.game.position));
                    sm.next();
                }
            }
        }
        Step::LetGo => {
            if sm.t == 1 {
                sm.cell_from = Some(s.game.position);
            }
            if sm.t > 90 {
                sm.next();
            }
        }
        Step::SetupTrainer => {
            session.state.play = Some(Play::Story);
            p.wild_encounters = false;
            p.roaming = false;
            member(&mut session, "SPECIES_CHARMANDER");
            s.place("route3", TRAINER_START, Some(Cell(-1, 0)));
            sm.next();
        }
        Step::SetupFollower => {
            session.state.play = Some(Play::Story);
            p.wild_encounters = true;
            p.roaming = false;
            member(&mut session, "SPECIES_PIDGEY");
            let persistence::Session { state, .. } = &mut *session;
            let slot = state.party.len() - 1;
            assert_eq!(firered_native_prototype::follower::choose(&mut state.party, slot), Some(firered_native_prototype::follower::Chosen::Follows), "the CHIKORITA is put to follow");
            s.place("route1", Cell(12, 36), Some(Cell(0, -1)));
            sm.next();
        }
        Step::SetupCards => {
            session.state.play = Some(Play::Story);
            p.wild_encounters = true;
            p.roaming = false;
            let persistence::Session { state, data, .. } = &mut *session;
            let unown = data.ids["SPECIES_UNOWN"];
            let personality = firered_native_prototype::fr_forms::unown::personality_for(1, || state.rng.next16());
            let m = Pokemon::create(data, &mut state.rng, unown, 20, 31, Some(personality), OtId::Player, state.trainer_id).expect("an UNOWN");
            state.party.insert(0, m);
            member(&mut session, "SPECIES_CHIKORITA");
            let persistence::Session { state, .. } = &mut *session;
            let slot = state.party.len() - 1;
            let _ = firered_native_prototype::follower::choose(&mut state.party, slot);
            s.place("route1", Cell(12, 36), Some(Cell(0, -1)));
            sm.next();
        }
        Step::Check(name) if name.starts_with("cards: ") => {
            let (ok, detail) = match name {
                "cards: the CHIKORITA follows as its picture" | "cards: the CHIKORITA walks to the right as its picture" => {
                    let card = follow.card.as_ref().map(|(file, _)| file.clone());
                    let shiny = session.state.party.last().is_some_and(|m| m.is_shiny());
                    let want = if shiny { "battle/chikorita_front_shiny.png" } else { "battle/chikorita_front.png" };
                    (card.as_deref() == Some(want) && follow.drawn.is_some_and(|d| d.pop >= 1.), format!("card {card:?} want {want} drawn {:?} hidden {:?}", follow.drawn.is_some(), follow.hidden))
                }
                "cards: the UNOWN stands as the letter B" => {
                    let lead = battle.battle.mons.first();
                    let key = lead.map(|m| m.picture_key());
                    let shiny = lead.is_some_and(|m| m.is_shiny());
                    let file = key.as_deref().and_then(|k| super::billboard::battle_file(super::billboard::exists, k, 0, shiny));
                    let want = if shiny { "battle/unown_b_shiny.png" } else { "battle/unown_b.png" };
                    (battle.active && key.as_deref() == Some("unown_b") && file.as_deref() == Some(want), format!("active {} key {key:?} file {file:?} want {want}", battle.active))
                }
                other => (false, format!("no such check {other}")),
            };
            sm.check(name, ok, detail);
            sm.next();
        }
        Step::Check(name) if name.starts_with("follower: ") => {
            // Where it is drawn against where he is drawn (cells), and why not when it is not.
            let him = [s.displayed.x, s.displayed.z];
            let gap = follow.drawn.map(|d| ((d.at[0] - him[0]).powi(2) + (d.at[1] - him[1]).powi(2)).sqrt());
            let near = gap.is_some_and(|g| (0.3..3.5).contains(&g));
            let same_map = follow.trail.map() == s.game.map;
            let (ok, detail) = match name {
                "follower: drawn just behind him" => (near, format!("gap {gap:?} hidden {:?}", follow.hidden)),
                "follower: kept up across the map border" => (near && same_map, format!("gap {gap:?} trail map {} his map {} hidden {:?}", follow.trail.map(), s.game.map, follow.hidden)),
                "follower: through a door" => (near && same_map, format!("gap {gap:?} trail map {} his map {} hidden {:?}", follow.trail.map(), s.game.map, follow.hidden)),
                "follower: over a ledge" => (near, format!("gap {gap:?} hidden {:?}", follow.hidden)),
                "follower: put away in a battle" => (battle.active && follow.drawn.is_none(), format!("battle {} drawn {:?} hidden {:?}", battle.active, follow.drawn.is_some(), follow.hidden)),
                "follower: back after the battle" => (!battle.active && near, format!("gap {gap:?} hidden {:?}", follow.hidden)),
                other => (false, format!("no such check {other}")),
            };
            sm.check(name, ok, detail);
            sm.next();
        }
        Step::Capture => {
            if sm.tour.is_empty() && sm.tour_i == 0 && sm.tour_reachable == 0 {
                let list = std::env::var("FR3D_CAPTURE_LIST").ok().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
                sm.tour = list.lines().map(str::trim).filter(|l| l.split('|').count() == 4).map(str::to_string).collect();
                sm.tour_reachable = sm.tour.len().max(1);
                p.third_person = true;
                p.wild_encounters = false;
                p.roaming = false;
                sm.t = 0;
                return;
            }
            let Some(line) = sm.tour.get(sm.tour_i).cloned() else {
                let ok = sm.tour_failed.is_empty();
                sm.check("capture: every place was pictured", ok, format!("{} pictured, failed {:?}", sm.tour_reached.len(), sm.tour_failed));
                let flat = flat_pictures();
                sm.check("capture: no picture is flat (the world was drawn)", flat.is_empty(), format!("flat: {flat:?}"));
                sm.next();
                return;
            };
            let parts: Vec<&str> = line.split('|').collect();
            let (name, map) = (parts[0].to_string(), parts[1].to_string());
            let cell = Cell(parts[2].parse().unwrap_or(0), parts[3].parse().unwrap_or(0));
            if !s.world.maps.iter().any(|m| m.id == map) {
                sm.tour_failed.push((name, format!("no map {map}")));
                sm.tour_i += 1;
                sm.t = 0;
                return;
            }
            if sm.t == 1 {
                s.place(&map, cell, Some(Cell(0, 1)));
                // Named in the log the moment it is placed: a place whose scenery never loads ends the run at the runner's time limit, and the runner files the last place named here.
                println!("ride-smoke placed: {map}");
                // The third-person camera follows the FREE position, not the cell: --capture --shots sets it too (world_shots.rs). Without it the camera stayed where the last place left it: sky.
                s.free.position = [cell.0 as f32, cell.1 as f32];
                s.free.yaw = std::f32::consts::PI;
                p.angle = 0.;
                p.pitch = 0.42;
                sm.sub = 0;
            } else if sm.t > 1 && sm.sub == 0 {
                // The game's own signal (scenery_loaded): the scenery of this place is drawn and all of it is on the GPU. No time decides it.
                if !loaded.failed.is_empty() {
                    sm.tour_failed.push((name, format!("scenery failed to load: {:?}", loaded.failed)));
                    sm.tour_i += 1;
                    sm.t = 0;
                } else if loaded.settled(&s.game.map) && people == 0 {
                    sm.sub = 1;
                    sm.walked = Some(u64::from(sm.t));
                    view.cut = true;
                } else if sm.t % 600 == 0 {
                    // What the place still waits for, in the log now and then, as the Scenery step says it: a place that never settles is
                    // named with its reason, not only by the last "placed" line (#685's route16 sat 20 min with nothing after "placed").
                    eprintln!(
                        "[ride-smoke] capture {name}: still waiting for the scenery of {} (loaded {}, on the GPU {}): {:?}",
                        s.game.map, loaded.is(&s.game.map), loaded.uploaded, loaded.waiting
                    );
                }
                // No cap and no "photograph anyway" (D-630 is gone): a place is pictured when its scenery reports loaded, however long that takes;
                // a place that never does ends the batch at the runner's own time limit, the batch has no result, and a restart makes it again.
            } else if sm.sub == 1 {
                // The camera has taken its cut (it stands where it was sent, at rest): the picture.
                if !view.cut {
                    shot(sm, &mut c, &name);
                    sm.sub = 2;
                }
            } else {
                // Its picture is saved (`holds` kept every frame till then): the next place.
                sm.tour_reached.push(name);
                sm.tour_i += 1;
                sm.t = 0;
            }
        }
        Step::TourAll => {
            let env_n = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<usize>().ok());
            if sm.tour.is_empty() && sm.tour_i == 0 && sm.tour_reachable == 0 {
                // The reachable set, read from the map data: from the bedroom over every warp and connection into a map the data has.
                // Roots: the bedroom, every place FLY and a whiteout reach (the islands open to FLY), and the ferry's ports (the post-League islands).
                let mut seen: Vec<String> = vec!["bedroom".to_string()];
                let roots: Vec<String> = s.world.respawns.iter().flat_map(|r| [r.map.clone(), r.fly_map.clone()]).flatten()
                    .chain(s.world.maps.iter().filter(|m| m.id.ends_with("_harbor")).map(|m| m.id.clone())).collect();
                for r in roots {
                    if !seen.contains(&r) && s.world.maps.iter().any(|m| m.id == r) {
                        seen.push(r);
                    }
                }
                let mut at = 0;
                while at < seen.len() {
                    let m = s.world.map(&seen[at]);
                    let next: Vec<String> = m.warps.iter().map(|w| w.map.clone()).chain(m.connections.iter().map(|c| c.map.clone())).collect();
                    for n in next {
                        if !seen.contains(&n) && s.world.maps.iter().any(|m| m.id == n) {
                            seen.push(n);
                        }
                    }
                    at += 1;
                }
                seen.sort();
                sm.tour_reachable = seen.len();
                sm.tour_all = seen.clone();
                let from = env_n("FR3D_TOUR_FROM").unwrap_or(0);
                let count = env_n("FR3D_TOUR_COUNT").unwrap_or(usize::MAX);
                sm.tour = seen.into_iter().skip(from).take(count).collect();
                p.third_person = true;
                p.wild_encounters = false;
                p.roaming = false;
                sm.t = 0;
                return;
            }
            let Some(map) = sm.tour.get(sm.tour_i).cloned() else {
                // The list is done: the coverage, beside the result, and one check that says whether every map got its pictures.
                let all: Vec<&str> = s.world.maps.iter().map(|m| m.id.as_str()).collect();
                let doc = serde_json::json!({ "reachable_total": sm.tour_reachable, "reachable": sm.tour_all, "visited": sm.tour, "reached": sm.tour_reached,
                    "failed": sm.tour_failed.iter().map(|(m, why)| serde_json::json!({"map": m, "why": why})).collect::<Vec<_>>(), "maps_in_data": all.len(),
                    "warp_gaps": sm.tour_warp_gaps.iter().map(|(m, x, z, to)| serde_json::json!({"map": m, "x": x, "z": z, "to": to})).collect::<Vec<_>>() });
                let _ = std::fs::write(path.with_file_name("tour-result.json"), serde_json::to_string_pretty(&doc).unwrap_or_default());
                let ok = sm.tour_failed.is_empty() && sm.tour_reached.len() == sm.tour.len();
                sm.check("tour: every map of the batch was pictured", ok, format!("{} of {} maps pictured ({} reachable in all), failed {:?}", sm.tour_reached.len(), sm.tour.len(), sm.tour_reachable, sm.tour_failed));
                let flat = flat_pictures();
                sm.check("tour: no picture is flat (the world was drawn)", flat.is_empty(), format!("flat: {flat:?}"));
                sm.next();
                return;
            };
            // sm.t counts the frames on this map: 1 places him, then the scenery is waited for, then each view: the camera cut to it, the picture
            // once the cut is taken, the next view once the picture is saved (no count of frames).
            // The game's own signal (scenery_loaded): drawn and all of it on the GPU. No time decides it.
            let ready = |s: &Simulation| loaded.settled(&s.game.map) && people == 0;
            const VIEWS: [(&str, f32, f32); 5] = [("n", 0., 0.42), ("e", std::f32::consts::FRAC_PI_2, 0.42), ("s", std::f32::consts::PI, 0.42), ("w", 4.712_389, 0.42), ("top", 0., 1.5)];
            if sm.t == 1 {
                let spawn = s.world.map(&map).spawn;
                s.place(&map, spawn, Some(Cell(0, 1)));
                println!("ride-smoke placed: {map}");
                // The third-person camera follows the FREE position, not the cell: --capture --shots sets it too (world_shots.rs). Without it the camera stayed where the last place left it: sky.
                s.free.position = [spawn.0 as f32, spawn.1 as f32];
                s.free.yaw = std::f32::consts::PI;
                p.angle = 0.;
                p.pitch = 0.42;
                sm.sub = 0;
            } else if sm.t > 1 && sm.sub == 0 {
                if !loaded.failed.is_empty() {
                    sm.tour_failed.push((map.clone(), format!("scenery failed to load: {:?}", loaded.failed)));
                    sm.tour_i += 1;
                    sm.t = 0;
                } else if ready(&s) {
                    sm.sub = 1;
                    sm.cell_from = None;
                    sm.walked = Some(u64::from(sm.t));
                    // stills-13 (Routes 19 to 21: RED upright on the sea, far people as stand-in boxes): what the pictures of this map are
                    // taken with, named, so the release candidate's tour says the cause if it shows again.
                    let failed: Vec<String> = drawn.0.iter().filter(|(_, ch, _, _)| ch.failed).map(|(_, ch, _, _)| ch.key.clone()).collect();
                    let stand_ins: Vec<String> = field
                        .actors
                        .actors
                        .iter()
                        .filter(|a| a.present && a.visible)
                        .filter_map(|a| {
                            firered_native_prototype::people_models::stand_in_reason(&a.object.graphics, |k| catalog.has(k), |k| failed.iter().any(|f| f == k))
                                .map(|r| format!("{} at {:?}: {r}", a.object.graphics, a.at))
                        })
                        .collect();
                    // The boxes the field shows now, its own count (presentation.rs block_shown), this map's people and the drawn neighbours' (id 0).
                    let mut shown: Vec<u16> = marks.iter().filter(|(part, _, vis)| part.stand_in() && **vis == Visibility::Inherited).map(|(part, _, _)| part.id).collect();
                    shown.sort_unstable();
                    shown.dedup();
                    println!(
                        "[tour-map] {map}: preset {:?}, surf {:?}, carrier model {:?}, people models {} pokemon models {}, stand-ins of this map {}: {stand_ins:?}, block parts shown for ids {shown:?}",
                        session.state.rules().preset(),
                        s.game.surf.map(|x| (x.species, x.slot)),
                        catalog.carrier(&s.game).map(|(_, m)| m.key),
                        if p.trainer_models { "on" } else { "off" },
                        if p.pokemon_models { "on" } else { "off" },
                        stand_ins.len()
                    );
                } else if sm.t > TOUR_MAP_FRAMES * if sm.tour_i == 0 { 3 } else { 1 } {
                    // A map whose scenery never settles is named with what it still waits for and the tour goes on: one stuck map must not take the
                    // rest of its batch with it (without it the whole batch would hang on that map, and every map after it get no sheet).
                    sm.tour_failed.push((map.clone(), format!("its scenery did not settle in {TOUR_MAP_FRAMES} frames, still waiting for {:?}", loaded.waiting)));
                    sm.tour_i += 1;
                    sm.t = 0;
                }
            } else if sm.sub >= 1 {
                // sub 1..=5: the view being taken.
                let (name, angle, pitch) = VIEWS[(sm.sub - 1) as usize];
                if !sm.view_turned {
                    p.angle = angle;
                    p.pitch = pitch;
                    view.cut = true;
                    sm.view_turned = true;
                } else if !sm.view_shot {
                    // The camera has taken its cut: at rest on this view.
                    if !view.cut {
                        shot(sm, &mut c, &format!("tour-{map}-{name}"));
                        sm.view_shot = true;
                    }
                } else {
                    // The view's picture is saved (`holds`): the next view, or the next map.
                    sm.view_turned = false;
                    sm.view_shot = false;
                    if sm.sub as usize == VIEWS.len() {
                        // D-563: every warp of the map shows a door or a marker; the gaps go to tour-result.json for the playtest to file.
                    if let Some(gaps) = firered_native_prototype::rooms::warps_without_marker(s.world.map(&map)) {
                        for c in gaps {
                            let to = s.world.map(&map).warps.iter().find(|x| x.at == c).map(|x| x.map.clone()).unwrap_or_default();
                            sm.tour_warp_gaps.push((map.clone(), c.0, c.1, to));
                        }
                    }
                    sm.tour_reached.push(map.clone());
                        sm.tour_i += 1;
                        sm.t = 0;
                        p.angle = 0.;
                        p.pitch = 0.42;
                    } else {
                        sm.sub += 1;
                    }
                }
            }
        }
        Step::MakeFollower(slot) => {
            let persistence::Session { state, .. } = &mut *session;
            let _ = firered_native_prototype::follower::choose(&mut state.party, slot);
            sm.next();
        }
        Step::SetHour(h) => {
            pin.0 = Some(h);
            sm.hour = h;
            sm.next();
        }
        Step::Check(name) if name.starts_with("clock: ") => {
            // The light is the hour's own outdoors and the room's light indoors; the game's clock stands at the held hour.
            let want = if indoors.0 { firered_native_prototype::daynight::indoors() } else { firered_native_prototype::daynight::look_at(sm.hour) };
            let secs = (sm.hour * 3600.) as u32;
            let ok = day_look.0 == want && session.state.day_time == secs && indoors.0 == name.ends_with("indoors");
            sm.check(name, ok, format!("hour {} clock {}s indoors {} light matches {}", sm.hour, session.state.day_time, indoors.0, day_look.0 == want));
            sm.next();
        }
        Step::Hold(k, frames) => {
            if sm.t == 1 {
                sm.cell_from = Some(s.game.position);
            }
            if sm.t > frames {
                sm.next();
            } else {
                keys.press(k);
            }
        }
        Step::HoldMoves(k, cells) => {
            if sm.t == 1 {
                sm.cell_from = Some(s.game.position);
            }
            let from = sm.cell_from.unwrap_or(s.game.position);
            let gone = ((s.game.position.0 - from.0).abs() + (s.game.position.1 - from.1).abs()) as u32;
            match hold_move(gone, cells, s.game.motion.is_none(), sm.t) {
                Held::Press => keys.press(k),
                Held::Moved => sm.next(),
                Held::NeverMoved => {
                    sm.check("he moved under the hold", false, format!("{k:?} held for 600 frames and he moved {gone} of {cells} cells from {from:?}, now at {:?} on {}", s.game.position, s.game.map));
                    sm.next();
                }
            }
        }
        Step::HoldUntilAnswer(k) => {
            if sm.t == 1 {
                sm.cell_from = Some(s.game.position);
                sm.hold_map = s.game.map.clone();
                s.game.last_collision = firered_native_prototype::Collision::None;
            }
            // The map ends at its edge: there the game either crosses to the next map, answers with a line, or refuses the step
            // (Collision::Boundary at the world's edge), so the hold always ends on one of the game's own answers.
            let from = sm.cell_from.unwrap_or(s.game.position);
            let gone = (s.game.position.0 - from.0).abs() + (s.game.position.1 - from.1).abs();
            if s.game.dialogue.is_some() || s.game.sky_said.is_some() || s.game.map != sm.hold_map {
                sm.next();
            } else if let Some(why) = refusal(&s.game) {
                sm.check("the closed sky answers", false, format!("the game refused the step at {:?} on {} ({why:?}) and said no line, {gone} cells from {from:?}", s.game.position, s.game.map));
                sm.next();
            } else {
                keys.press(k);
            }
        }
        Step::HoldUntilRefused(k) => {
            if sm.t == 1 {
                s.game.last_collision = firered_native_prototype::Collision::None;
            }
            if let Some(said) = s.game.sky_said.clone().or_else(|| s.game.dialogue.as_ref().and_then(|d| d.1.first().cloned())) {
                sm.check("the step ahead is refused", false, format!("the game said {said:?} at {:?} on {}", s.game.position, s.game.map));
                sm.next();
            } else if s.game.motion.is_none() && refusal(&s.game).is_some() {
                sm.next();
            } else if s.game.motion.is_none() {
                keys.press(k);
            }
        }
        Step::HoldUntilOverWater(k) => {
            if sm.t == 1 {
                s.game.last_collision = firered_native_prototype::Collision::None;
            }
            if let Some(said) = s.game.sky_said.clone().or_else(|| s.game.dialogue.as_ref().and_then(|d| d.1.first().cloned())) {
                sm.check("he flies out over the water", false, format!("the game said {said:?} at {:?} on {}", s.game.position, s.game.map));
                sm.next();
            } else if s.game.motion.is_none() && s.world.map(&s.game.map).water(s.game.position) {
                sm.next();
            } else if let Some(why) = refusal(&s.game) {
                sm.check("he flies out over the water", false, format!("the game refused the step at {:?} on {} ({why:?})", s.game.position, s.game.map));
                sm.next();
            } else if s.game.motion.is_none() {
                keys.press(k);
            }
        }
        Step::UntilLine => {
            if s.game.dialogue.is_some() {
                sm.next();
            } else if sm.t % 600 == 0 {
                eprintln!("[ride-smoke] still waiting for a line at {:?} on {} (sky {:?})", s.game.position, s.game.map, s.game.sky);
            }
        }
        Step::HoldUntilHome(k) => {
            if sm.t == 1 {
                s.game.last_collision = firered_native_prototype::Collision::None;
            }
            // Over the tile, standing still: a step under way may carry him past it on the frame's next tick.
            let home = s.game.motion.is_none() && s.game.sky.as_ref().is_some_and(|k| k.home_map == s.game.map && k.home == s.game.position);
            if home {
                sm.next();
            } else if s.game.sky.is_none() {
                sm.check("he lands over the tile he rose from", false, format!("the sky is gone with him at {:?} on {}", s.game.position, s.game.map));
                sm.next();
            } else if let Some(said) = s.game.sky_said.clone().or_else(|| s.game.dialogue.as_ref().and_then(|d| d.1.first().cloned())) {
                sm.check("he lands over the tile he rose from", false, format!("the game said {said:?} at {:?} on {} on the way home", s.game.position, s.game.map));
                sm.next();
            } else if let Some(why) = refusal(&s.game) {
                sm.check("he lands over the tile he rose from", false, format!("the game refused the step at {:?} on {} ({why:?}), the home is {:?}", s.game.position, s.game.map, s.game.sky.as_ref().map(|k| (k.home_map.clone(), k.home))));
                sm.next();
            } else if s.game.motion.is_none() {
                keys.press(k);
            }
        }
        Step::Place(map, x, y, facing) => {
            s.place(map, Cell(x, y), Some(facing));
            // The camera goes to the new place at once, with no easing (presentation.rs takes the cut on the next camera update): a place three
            // tiles or less from the last one would otherwise ease in under the next picture. Step::Scenery waits until the cut is taken.
            view.cut = true;
            // The camera of the place before is not this place's: its steadiness is read afresh from here.
            sm.cam_last = None;
            sm.next();
        }
        Step::FlashOn => {
            session.state.events.flag_set(firered_native_prototype::flash::FLAG_SYS_FLASH_ACTIVE);
            sm.next();
        }
        Step::Stands(map, x, y) => {
            sm.check(&format!("in {map}"), s.game.map == map && s.game.position == Cell(x, y), format!("{} at {:?}", s.game.map, s.game.position));
            sm.next();
        }
        Step::Press(k) => {
            keys.press(k);
            sm.next();
        }
        Step::Shot(name) => {
            shot(sm, &mut c, name);
            sm.next();
        }
        Step::OpenCard(slot) => {
            // ENTER opens the start menu; Down until the highlighted row IS POKéMON (read by its name: the menu's rows depend on
            // the POKéDEX and the menu keeps the row it was left on), A; Down to the slot, A on the card opens its list.
            // sub: 0 the menu is to be opened, 1 walking its rows, 2.. the team's slots, 1000 done.
            if beat && sm.sub < 1000 {
                let has_team = !session.state.party.is_empty();
                let has_dex = session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG);
                match sm.sub as usize {
                    0 => {
                        keys.press(KeyCode::Enter);
                        sm.sub = 1;
                    }
                    1 if !menu.open => keys.press(KeyCode::Enter),
                    1 if menu.current(has_team, has_dex) == Some(super::start_menu::Entry::Pokemon) => {
                        keys.press(KeyCode::Space);
                        sm.sub = 2;
                    }
                    1 => keys.press(KeyCode::ArrowDown),
                    n if n < 2 + slot => {
                        keys.press(KeyCode::ArrowDown);
                        sm.sub += 1;
                    }
                    _ => {
                        keys.press(KeyCode::Space);
                        sm.sub = 1000;
                    }
                }
            } else if sm.sub >= 1000 && sm.t % 6 == 3 {
                sm.next();
            }
        }
        Step::Back(n) => {
            if beat && sm.sub < n {
                keys.press(KeyCode::ShiftLeft);
                sm.sub += 1;
            } else if sm.sub >= n && sm.t % 6 == 3 {
                sm.next();
            }
        }
        Step::Pick(n) => {
            // The card's row is walked by what the screen shows (a press the opening ate must not land the cursor elsewhere): Right
            // until the highlighted action is the n-th, then A.
            // The row differs by Pokemon (a field move of its own comes before SWITCH): RIDE or GET OFF is found by its name.
            let n = team.list().iter().position(|a| matches!(a, team_screen::Action::Ride | team_screen::Action::GetOff)).unwrap_or(n);
            if sm.sub == 0 {
                if beat {
                    match team.mode {
                        team_screen::Mode::Actions(i) if i == n => {
                            keys.press(KeyCode::Space);
                            sm.sub = 1;
                        }
                        team_screen::Mode::Actions(i) if i < n => keys.press(KeyCode::ArrowRight),
                        _ => {}
                    }
                }
            } else if sm.t % 6 == 3 {
                sm.next();
            }
        }
        Step::WalkThree(k) => {
            if sm.t == 1 {
                sm.ticks_from = s.game.ticks;
                sm.cell_from = Some(s.game.position);
                sm.steps.clear();
            }
            note_step(sm, &s.game);
            let gone = (s.game.position.0 - sm.cell_from.unwrap_or(s.game.position).0).abs() + (s.game.position.1 - sm.cell_from.unwrap_or(s.game.position).1).abs();
            if gone >= 3 && s.game.motion.is_none() {
                sm.walked = Some(s.game.ticks - sm.ticks_from);
                sm.next();
            } else if sm.t > 600 {
                sm.walked = None;
                sm.ran_out(format!("fewer than three steps: at {:?} on {}", s.game.position, s.game.map));
                sm.next();
            } else {
                keys.press(k);
            }
        }
        Step::GrassUntilBattle => {
            if battle.active {
                sm.battle_seen = true;
                sm.next();
            } else if sm.t > 3000 {
                sm.ran_out(format!("no battle began: at {:?} on {}", s.game.position, s.game.map));
                sm.next();
            } else {
                // Up and down through the grass of Route 1's north patch.
                let up = (sm.t / 90) % 2 == 0;
                keys.press(if up { KeyCode::ArrowUp } else { KeyCode::ArrowDown });
            }
        }
        Step::EndBattle => {
            if sm.t < 30 {
                return;
            }
            battle.active = false;
            sm.next();
        }
        Step::HoldUntilJump(k, name) => {
            if s.game.motion.as_ref().is_some_and(|m| m.jump) {
                sm.walked = s.game.motion.as_ref().map(|m| u64::from(m.duration));
                sm.t = 0;
                shot(sm, &mut c, name);
                sm.next();
            } else if sm.t > 400 {
                sm.walked = None;
                sm.ran_out(format!("the walk never ended: at {:?} on {}", s.game.position, s.game.map));
                sm.next();
            } else {
                keys.press(k);
            }
        }
        Step::ToTrainer => {
            let map = s.world.map(&s.game.map);
            let mut found = None;
            for a in field.actors.actors.iter().filter(|a| a.present && a.object.trainer_type != 0 && a.facing != Cell(0, 0)) {
                let (f, n) = (a.facing, a.object.trainer_sight as i32);
                let start = Cell(a.at.0 + f.0 * (n + 2), a.at.1 + f.1 * (n + 2));
                let clear = (1..=n + 2).all(|d| map.walkable(Cell(a.at.0 + f.0 * d, a.at.1 + f.1 * d)));
                if clear && map.in_bounds(start) {
                    found = Some((start, f));
                    break;
                }
            }
            match found {
                Some((start, f)) => {
                    sm.chase = Some(match (-f.0, -f.1) {
                        (-1, 0) => KeyCode::ArrowLeft,
                        (1, 0) => KeyCode::ArrowRight,
                        (0, -1) => KeyCode::ArrowUp,
                        _ => KeyCode::ArrowDown,
                    });
                    let map_id = s.game.map.clone();
                    s.place(&map_id, start, Some(Cell(-f.0, -f.1)));
                }
                None => eprintln!("[ride-smoke] no trainer with a clear line to walk along"),
            }
            sm.next();
        }
        // No time decides it: the weather's own state, a fog picture that failed is a failed check with its name.
        Step::Weather => match weather.shown_on(&s.game.map, &server) {
            Ok(true) => {
                sm.check(&format!("the weather of {} is on the screen", s.game.map), true, "shown".into());
                sm.next();
            }
            Ok(false) => {}
            Err(e) => {
                sm.check(&format!("the weather of {} is on the screen", s.game.map), false, e);
                sm.next();
            }
        },
        Step::Scenery => {
            // The game's own signal (scenery_loaded): this place's scenery is drawn and on the GPU (and the game has built the place the script just made: not dirty, not mid-way-through, taken in by the field, so a verdict of the place before is never read). No time decides it: a file that failed
            // is a failed check with its name; anything else is waited for, and what it waits for is in the log now and then.
            if !loaded.failed.is_empty() {
                sm.check(&format!("the scenery of {} is loaded", s.game.map), false, format!("failed to load: {:?}", loaded.failed));
                sm.next();
            } else {
                // The third-person camera eases toward the player the script put in this place and then stops (CamSteady): a picture taken while it is
                // still on its way shows sky, so the place is ready only once the camera stood where it was a frame ago. Every script's Place + Scenery gets it.
                // A place's shaders are made on first sight (a picture before that shows sky): no pipeline may still wait to be made
                // (title_gate's PipelinesIdle, Bevy's own loading-screen signal). The place's camera cut (Place) is taken, and every person, the
                // follower and the ridden Pokemon in view is loaded (the scenery signal leaves them out; a place the script makes has no arrival fade).
                let now = match camera.single() {
                    Ok(t) => Some(t.translation),
                    Err(e) => {
                        sm.check(&format!("the third-person camera is there on {}", s.game.map), false, format!("{e}"));
                        sm.next();
                        return;
                    }
                };
                let camera_arrived = now.is_some() && now == sm.cam_last;
                sm.cam_last = now;
                // BUG-59a65fbc (C17): a trainer's sighting or a talk that plays while the place is waited for keeps the field "in transition" for as long as its
                // text box is open, and no key is pressed in this step: the wait never ended (1800 s). An open dialogue with that as the only thing the signal waits for
                // is a place as settled as it will get; the script's own next step presses the keys.
                let script_talk = s.game.dialogue.is_some() && !loaded.waiting.is_empty() && loaded.waiting.iter().all(|w| w == "the field is still taking the map in");
                if (loaded.settled(&s.game.map) || script_talk) && !s.dirty && !s.went_through && field.taken_in == s.game.map && camera_arrived && pipes.0 && !view.cut && people == 0 {
                    sm.cam_last = None;
                    sm.check(&format!("the scenery of {} is loaded", s.game.map), true, "settled".into());
                    sm.next();
                } else if sm.t % 600 == 0 {
                    eprintln!("[ride-smoke] step {} ({:?}) still waiting for the scenery of {}: {:?}; dialogue open {}; camera at {now:?}, arrived {camera_arrived}, pipelines idle {}, camera cut pending {}, people loading {people}", sm.at, sm.script.get(sm.at), s.game.map, loaded.waiting, s.game.dialogue.is_some(), pipes.0, view.cut);
                }
            }
        }
        Step::ScriptsOn => {
            p.field_scripts = true;
            p.actor_scenes = true;
            sm.next();
        }
        Step::HoldUntilSeen(k, name) => {
            let _ = name;
            if sm.sighted {
                sm.check("a trainer sees him while he rides", true, "sighting".into());
                sm.next();
            } else if sm.t > 900 {
                let seers = field.actors.actors.iter().filter(|a| a.present && a.object.trainer_type != 0).map(|a| format!("{}@{:?}f{:?}s{}", a.object.script, a.at, a.facing, a.object.trainer_sight)).collect::<Vec<_>>().join(" ");
                shot(sm, &mut c, "ride-12-no-sighting");
                sm.check("a trainer sees him while he rides", false, format!("no sighting: on {} at {:?}, scripts {}, locked {}, trainers {seers}", s.game.map, s.game.position, p.field_scripts, s.game.script_locked));
                sm.next();
            } else {
                keys.press(sm.chase.unwrap_or(k));
            }
        }
        Step::UseBicycle => {
            // ENTER, down to the row that reads BAG (by its name: the rows depend on the POKéDEX and the menu keeps its last row), A;
            // E until the pocket with the BICYCLE; A on it, A on USE.
            let on_bicycle = bag_screen::items(&session, bag.pocket).iter().any(|(id, _)| *id == session.data.ids["ITEM_BICYCLE"]);
            if !beat {
                return;
            }
            let has_team = !session.state.party.is_empty();
            let has_dex = session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG);
            match sm.sub {
                0 => {
                    keys.press(KeyCode::Enter);
                    sm.sub = 1;
                }
                1 if !menu.open => keys.press(KeyCode::Enter),
                1 if menu.current(has_team, has_dex) == Some(super::start_menu::Entry::Bag) => {
                    keys.press(KeyCode::Space);
                    sm.sub = 4;
                }
                1 => keys.press(KeyCode::ArrowDown),
                4..=60 if !on_bicycle => {
                    keys.press(KeyCode::KeyE);
                    sm.sub += 1;
                }
                4..=60 => sm.sub = 100,
                100 | 101 => {
                    keys.press(KeyCode::Space);
                    sm.sub += 1;
                }
                _ => sm.next(),
            }
        }
        Step::Check(name) if name.starts_with("the use empties") || name.starts_with("BEN is ready") || name.starts_with("A on him") || name.starts_with("the win sets") => {
            let ben = field.actors.actors.iter().find(|a| a.object.local_id == 9).map(|a| a.emote_kind);
            let flags = &session.state.events;
            let (ok, detail) = match name {
                "the use empties the battery and marks BEN" => (session.state.vs_seeker.battery == 0 && ben.is_some_and(|k| k != 0), format!("battery {} BEN's mark {:?}", session.state.vs_seeker.battery, ben)),
                "BEN is ready for a rematch" => (session.state.vs_seeker.is_ready(9), format!("ready {:?}", session.state.vs_seeker.ready)),
                "A on him begins his stronger team's battle" => (battle.active, format!("battle {} waiting on {}", battle.active, field.waiting_on())),
                "the win sets the team's flag and takes his readiness away" => (flags.flag_get(0x500 + 101) && !session.state.vs_seeker.is_ready(9), format!("flag {} ready {:?}", flags.flag_get(0x500 + 101), session.state.vs_seeker.ready)),
                other => (false, format!("no such check {other}")),
            };
            sm.check(name, ok, detail);
            sm.next();
        }
        Step::Check(name) if name.starts_with("four island: ") => {
            use firered_native_prototype::breeding;
            let st = &session.state;
            let pidgey = session.data.ids["SPECIES_PIDGEY"];
            let (ok, detail) = match name {
                "four island: two POKeMON left with the woman, the team down to one, a score of 70" => (
                    st.day_care.mons.iter().flatten().count() == 2 && st.party.len() == 1 && breeding::day_care_score(&session.data, st) == breeding::PARENTS_MAX_COMPATIBILITY,
                    format!("kept {:?} team {} score {}", st.day_care.mons.iter().flatten().map(|m| m.mon.species).collect::<Vec<_>>(), st.party.len(), breeding::day_care_score(&session.data, st)),
                ),
                "four island: the Day Care has counted steps and the man has an egg" => (
                    st.events.flag_get(breeding::FLAG_PENDING_DAYCARE_EGG) && st.day_care.mons.iter().flatten().all(|m| m.steps >= 255),
                    format!("egg waiting {} steps {:?}", st.events.flag_get(breeding::FLAG_PENDING_DAYCARE_EGG), st.day_care.mons.iter().flatten().map(|m| m.steps).collect::<Vec<_>>()),
                ),
                "four island: the man gives the egg, a PIDGEY egg in the team" => (
                    st.party.len() == 2 && st.party[1].is_egg && st.party[1].species == pidgey && !st.events.flag_get(breeding::FLAG_PENDING_DAYCARE_EGG),
                    format!("team {:?} egg waiting {}", st.party.iter().map(|m| (m.species, m.is_egg)).collect::<Vec<_>>(), st.events.flag_get(breeding::FLAG_PENDING_DAYCARE_EGG)),
                ),
                "four island: the egg hatched, a PIDGEY of level 5 and no egg left" => (
                    st.party.len() == 2 && st.party.iter().all(|m| !m.is_egg) && st.party[1].species == pidgey && st.party[1].level == breeding::EGG_HATCH_LEVEL,
                    format!("team {:?}", st.party.iter().map(|m| (m.species, m.is_egg, m.level)).collect::<Vec<_>>()),
                ),
                other => (false, format!("no such check {other}")),
            };
            sm.check(name, ok, detail);
            sm.next();
        }
        Step::Check(name) if name.starts_with("one POKeMON left") || name.starts_with("one point") || name.starts_with("taken back") || name.starts_with("CUT forgotten") => {
            let st = &session.state;
            let (ok, detail) = match name {
                "one POKeMON left with the man, CHARMANDER out of the team" => (st.party.len() == 1 && st.route5_day_care.as_ref().is_some_and(|d| d.mon.species == session.data.ids["SPECIES_CHARMANDER"]), format!("team {} kept {:?}", st.party.len(), st.route5_day_care.as_ref().map(|d| (d.mon.species, d.steps)))),
                "one point of experience for every step" => (st.route5_day_care.as_ref().is_some_and(|d| d.steps >= 110), format!("{:?}", st.route5_day_care.as_ref().map(|d| d.steps))),
                "taken back at level 7 for 300, in full HP" => {
                    let back = st.party.iter().find(|m| m.species == session.data.ids["SPECIES_CHARMANDER"]);
                    (st.route5_day_care.is_none() && st.party.len() == 2 && back.is_some_and(|b| b.level >= 7 && b.hp == b.stats[0]) && st.money == sm.money - 100 - 100 * (back.map_or(0, |b| u32::from(b.level) - 5)), format!("kept {} team {} money {} -> {}, back {:?}", st.route5_day_care.is_some(), st.party.len(), sm.money, st.money, back.map(|b| (b.level, b.hp, b.stats[0]))))
                }
                "CUT forgotten completely, the others moved up" => {
                    let ids = &session.data.ids;
                    let m = st.party.first().map(|m| (m.moves, m.pp));
                    (m == Some(([ids["MOVE_SCRATCH"], ids["MOVE_GROWL"], ids["MOVE_EMBER"], 0], [35, 40, 25, 0])), format!("{m:?}"))
                }
                other => (false, format!("no such check {other}")),
            };
            sm.check(name, ok, detail);
            sm.next();
        }
        Step::Check(name) if name.starts_with("USE on the FAME") || name.starts_with("A on OAK") || name.starts_with("B ") => {
            let shown = super::fame_screen::shown(&session, &fame);
            let (ok, detail) = match name {
                "USE on the FAME CHECKER opens the list" => (fame.open && fame.page == super::fame_screen::Page::List && shown.names.first() == Some(&("OAK".to_string(), 1)) && bag.hidden, format!("open {} names {:?} bag hidden {}", fame.open, shown.names, bag.hidden)),
                "A on OAK shows his first fact" => (fame.open && fame.page == super::fame_screen::Page::Facts && shown.found.first() == Some(&true) && shown.words.get(2).is_some_and(|w| w == "What does this person do?") && shown.words.get(3).is_some_and(|w| w.contains("RESEARCH LAB")), format!("{shown:?}")),
                "B goes back to the list" => (fame.open && fame.page == super::fame_screen::Page::List, format!("open {} page {:?}", fame.open, fame.page)),
                "B closes it and the BAG is back" => (!fame.open && bag.open && !bag.hidden, format!("fame open {} bag open {} hidden {}", fame.open, bag.open, bag.hidden)),
                other => (false, format!("no such check {other}")),
            };
            sm.check(name, ok, detail);
            sm.next();
        }
        Step::Check(name) if name.starts_with("on the CHARIZARD") || name.starts_with("the pond stops") || name.starts_with("high in the sky") || name.starts_with("over the pond")
            || name.starts_with("no landing") || name.starts_with("landed on") || name.starts_with("a closed sky") => {
            use firered_native_prototype::flight;
            let at = |x: i32, y: i32| s.game.position == Cell(x, y);
            let said = s.game.dialogue.as_ref().and_then(|d| d.1.first().cloned()).unwrap_or_default();
            let (ok, detail) = match name {
                "on the CHARIZARD, a metre up" => (s.game.mount.is_some_and(|m| flight::is_flyer(m.species)) && s.game.sky.is_none() && flight::lift_m(&s.game) == flight::LOW_M, format!("{:?} lift {}", s.game.mount, flight::lift_m(&s.game))),
                "the pond stops a low flyer" => (at(8, 16) && s.game.sky.is_none() && !s.game.sky_pass.surf, format!("at {:?}", s.game.position)),
                "high in the sky" => (s.game.sky.as_ref().is_some_and(|k| !k.moving() && k.rising) && flight::lift_m(&s.game) == flight::HIGH_M, format!("{:?} lift {}", s.game.sky, flight::lift_m(&s.game))),
                "over the pond, nothing in the way" => (s.game.sky.is_some() && s.game.position.1 >= 17 && s.game.map == "pallet" && !battle.active, format!("at {:?} on {}", s.game.position, s.game.map)),
                "no landing on the water" => (s.game.sky.as_ref().is_some_and(|k| k.rising) && said == flight::CANT_LAND, format!("said {said:?}")),
                "landed on the shore, low again" => (s.game.sky.is_none() && s.game.mount.is_some() && s.game.map == "pallet" && at(8, 16) && flight::lift_m(&s.game) == flight::LOW_M, format!("on {} at {:?} sky {:?}", s.game.map, s.game.position, s.game.sky)),
                "a closed sky turns him round" => (s.game.map == "pallet" && s.game.sky.is_some() && said == "You have not been there on foot yet.", format!("on {} at {:?}, said {said:?}", s.game.map, s.game.position)),
                other => (false, format!("no such check {other}")),
            };
            sm.check(name, ok, detail);
            sm.next();
        }
        Step::Check(name) if name.starts_with("old: ") => {
            let ok = match name {
                "old: through the door of his house" => s.game.map == "home",
                "old: out in Pallet Town again" => s.game.map == "pallet",
                _ => session.recap.active(),
            };
            let detail = format!("on {} at {:?}, {} scene(s) logged", s.game.map, s.game.position, session.state.quest_log.scenes.len());
            sm.check(name, ok, detail);
            sm.next();
        }
        Step::Check(name) => {
            let party = &session.state.party;
            let ridden = s.game.mount.and_then(|m| party.get(usize::from(m.slot)).map(|p| (m, p.species, p.personality)));
            let species = |n: &str| session.data.ids[n];
            let (ok, detail) = match name {
                "the PIDGEY's list has no RIDE" => (team.open && team.ride_entry == ride_field::Entry::None && team.cursor == 0, format!("{:?}", team.ride_entry)),
                "the ARCANINE's list reads RIDE" => (team.open && team.ride_entry == ride_field::Entry::Ride && team.cursor == 1, format!("{:?}", team.ride_entry)),
                "the ridden one's list reads GET OFF" => (team.open && team.ride_entry == ride_field::Entry::GetOff && team.cursor == 4, format!("{:?} slot {}", team.ride_entry, team.cursor)),
                "on the ARCANINE" => (ridden.is_some_and(|(m, sp, pid)| sp == species("SPECIES_ARCANINE") && m.pid == pid && m.slot == 1), format!("{:?}", s.game.mount)),
                "on the bicycle" => (s.game.mount.is_some_and(|m| m.species == 0 && m.slot == u8::MAX), format!("{:?}", s.game.mount)),
                "no trainer has seen him yet" => (!field.sighting() && !sm.sighted, format!("sighting {:?}, seen before {}", field.sighting_focus(), sm.sighted)),
                "the bicycle's speed" => (sm.walked == Some(BICYCLE_PACE), format!("{:?} hundredths of a tick a cell, FireRed's bicycle is exactly {BICYCLE_PACE} (6 ticks a tile)", sm.walked)),
                // The mount's own scene is ready, did not fail, holds meshes, and some view saw every one of them last frame (ViewVisibility,
                // after culling; set by ANY view, a light's shadow view included, so not proof of a draw: find find-bike-drawn-check-passes-undrawn).
                // Owner 0.17.3, Vermilion, and the 12-08 v0.18.6 install copy: RED rode with no bicycle drawn while every mesh was "visible".
                "the bicycle is drawn" => {
                    let state = super::models::mount_draw(&drawn.0, &drawn.1, &drawn.2);
                    // Read from the world, not from a picture: its meshes are all seen, and they stand at RED (the bicycle under him, within two metres).
                    let at_red = state.is_some_and(|d| d.player.is_some_and(|p| d.root.distance(p) < 2.) && d.far < 3.);
                    (state.is_some_and(|d| d.ready && !d.failed && d.meshes > 0 && d.seen == d.meshes && d.viewed == d.meshes) && at_red, format!("{state:?}"))
                }
                // Off it, and RED's model plays no riding motion any more (the bicycle row, 12-08: on foot he stayed crouched in it).
                "off the bicycle" => {
                    let riding = super::models::player_ride_clips(&drawn.0, &drawn.4);
                    (s.game.mount.is_none() && riding.as_ref().is_ok_and(|r| r.is_empty()), format!("{:?}, riding motions playing {riding:?}", s.game.mount))
                }
                // D-565: the BICYCLE is only ever the item's: used with a Pokemon able to carry him it is still the bicycle.
                "the Pokemon first" => (s.game.mount.is_some_and(|m| m.species == 0 && m.slot == u8::MAX), format!("{:?}", s.game.mount)),
                "on the one asked for" => (s.game.mount.is_some() && s.game.dialogue.is_none(), format!("{:?}", s.game.mount)),
                "the ONIX's list reads RIDE" => (team.open && team.ride_entry == ride_field::Entry::Ride && team.cursor == 2, format!("{:?} slot {} open {}", team.ride_entry, team.cursor, team.open)),
                "the AERODACTYL's list reads RIDE" => (team.open && team.ride_entry == ride_field::Entry::Ride && team.cursor == 3, format!("{:?} slot {} open {}", team.ride_entry, team.cursor, team.open)),
                "the RHYHORN's list reads RIDE" => (team.open && team.ride_entry == ride_field::Entry::Ride && team.cursor == 4, format!("{:?} slot {} open {}", team.ride_entry, team.cursor, team.open)),
                "on foot on the shore" => (s.game.surf.is_none() && s.game.mount.is_none() && s.game.position == Cell(8, 16), format!("{:?} at {:?}", s.game.surf, s.game.position)),
                "A at the water: on it, on the LAPRAS" => (s.game.surf.is_some_and(|f| f.species == species("SPECIES_LAPRAS")) && s.game.position == Cell(8, 17) && s.game.dialogue.is_none() && s.game.motion.is_none(), format!("{:?} at {:?} dialogue {:?}", s.game.surf, s.game.position, s.game.dialogue.is_some())),
                "the water's speed" => (sm.steps.iter().eq([WATER_STEP].iter()) && s.game.position == Cell(8, 18) && s.game.surf.is_some(), format!("the steps seen took {:?} ticks (the water goes at the run's speed, exactly {WATER_STEP}), at {:?}", sm.steps, s.game.position)),
                "walking at the land takes him off" => (s.game.surf.is_none() && s.game.mount.is_none() && s.game.position.1 <= 16, format!("{:?} at {:?}", s.game.surf, s.game.position)),
                "the boulder moved one cell" => {
                    let want = sm.boulder_from.map(|c| Cell(c.0 - 1, c.1));
                    (sm.push_seen && want.is_some() && sm.boulder_to == want && s.game.position == Cell(12, 6), format!("pushed {} boulder {:?} -> {:?}, he stands at {:?}", sm.push_seen, sm.boulder_from, sm.boulder_to, s.game.position))
                }
                "off the ARCANINE" => (s.game.mount.is_none(), format!("{:?}", s.game.mount)),
                "on the ONIX" => (s.game.mount.is_some_and(|m| m.slot == 2) && s.game.dialogue.is_none(), format!("{:?}", s.game.mount)),
                "on the AERODACTYL" => (s.game.mount.is_some_and(|m| m.slot == 3) && s.game.dialogue.is_none(), format!("{:?}", s.game.mount)),
                "on the RHYHORN" => (s.game.mount.is_some_and(|m| m.slot == 4) && s.game.dialogue.is_none(), format!("{:?}", s.game.mount)),
                "three steps at the bicycle's ticks" => (sm.steps.iter().eq([BICYCLE_STEP].iter()), format!("the steps seen took {:?} ticks, FireRed's bicycle takes exactly {BICYCLE_STEP} a tile (on foot it is 16)", sm.steps)),
                "a wild battle: the mount is still his" => (sm.battle_seen && s.game.mount.is_some() && battle.active, format!("battle {} mount {:?}", battle.active, s.game.mount)),
                "after the battle he is on again" => (sm.battle_seen && s.game.mount.is_some() && !battle.active, format!("mount {:?}", s.game.mount)),
                "a ledge is a jump of 32 ticks" => (sm.walked == Some(32), format!("{:?}", sm.walked)),
                "on foot again" => (s.game.mount.is_none() && !team.open, format!("{:?}", s.game.mount)),
                "indoors FireRed's line" => {
                    let said = s.game.dialogue.as_ref().and_then(|d| d.1.first().cloned()).unwrap_or_default().replace('\n', " ");
                    (said == bag_screen::cant_use_line(session.state.player_name()).replace('\n', " ") && s.game.mount.is_none(), said)
                }
                other => (false, format!("no such check {other}")),
            };
            sm.check(name, ok, detail);
            sm.next();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C17 on 1.2.0 and 1.3.0: the camera follows the trainer while he walks up, so a picture that waits for it to stand still is never taken.
    #[test]
    fn a_walk_up_is_pictured_with_the_camera_on_the_move_and_the_talk_with_it_still() {
        assert!(!sight_picture_due(Sight::Exclaim, 0, false), "not on the first frame: the camera still turns away from RED");
        assert!((0..60).any(|t| sight_picture_due(Sight::Exclaim, t, false)), "the \"!\" shows for 60 frames");
        assert!((0..16).any(|t| sight_picture_due(Sight::Walking, t, false)), "one cell of his walk is 16 frames");
        assert!(!(0..600).any(|t| sight_picture_due(Sight::Talk, t, false)), "his talk waits for the camera");
        assert!(sight_picture_due(Sight::Talk, 0, true));
    }

    /// #750 third read: a picture asked for holds the script (and its end) until its file is written, not only until it is taken. Through the
    /// real path: the still is asked for with `flat_check::shoot` (as the script's `shot` does), `flat_check::release_shots` takes it as a
    /// `Screenshot` carrying the capture observer, and the render side's `ScreenshotCaptured` is triggered on that entity; once the observer has
    /// written and noted the file, the script goes on.
    #[test]
    fn the_script_holds_till_its_picture_is_saved() {
        use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-ride-smoke-hold-test-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("ride-hold-still.png");
        // A still left by an earlier run is removed first (only "not there" is not an error), so the file below is this run's.
        if let Err(e) = std::fs::remove_file(&file) {
            assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{}: {e}", file.display());
        }
        assert!(!file.exists());
        let mut app = App::new();
        app.add_systems(Last, super::super::flat_check::release_shots);
        let mut sm = RideSmoke::default();
        super::super::flat_check::shoot(&mut app.world_mut().commands(), file.clone());
        app.world_mut().flush();
        sm.unsaved.push(file.clone());
        let asked = |app: &mut App| app.world_mut().query::<&super::super::flat_check::PendingShot>().iter(app.world()).next().is_some();
        assert!(asked(&mut app));
        assert!(holds(&mut sm, asked(&mut app)), "asked and not taken");
        app.update();
        assert!(!asked(&mut app), "taken: release_shots made the screenshot");
        let still = app.world_mut().query_filtered::<Entity, With<Screenshot>>().single(app.world()).expect("one screenshot taken");
        assert!(holds(&mut sm, asked(&mut app)), "taken and not yet written: the next step (or the run's end) waits");
        assert!(!file.exists());
        // A drawn picture (never flat), as the render side hands it over.
        let image = super::super::flat_check::tests::a_picture();
        app.world_mut().trigger(ScreenshotCaptured { entity: still, image });
        assert!(file.exists(), "the capture observer wrote the picture");
        assert!(!holds(&mut sm, asked(&mut app)), "written and noted: the script goes on");
        assert!(sm.unsaved.is_empty());
    }

    /// C01: the door check of the follower script holds until he has moved (his first step after a Place that turns him comes 7 ticks late and the
    /// room's frames are fast); the hold ends only when he has moved the cells asked and stands still, and a hold that moves him nowhere is reported.
    #[test]
    fn a_hold_ends_on_the_game_s_answer_not_on_a_frame_count() {
        assert_eq!(hold_move(0, 2, true, 31), Held::Press, "30 frames gone and he has only turned: still holding");
        assert_eq!(hold_move(1, 2, false, 40), Held::Press);
        assert_eq!(hold_move(2, 2, false, 50), Held::Press, "two cells but still walking: not yet");
        assert_eq!(hold_move(2, 2, true, 60), Held::Moved);
        assert_eq!(hold_move(0, 2, true, 600), Held::Press);
        assert_eq!(hold_move(0, 2, true, 601), Held::NeverMoved);
        assert_eq!(hold_move(2, 2, true, 700), Held::Moved, "arriving wins over the budget");
        let door = follower_script();
        let at = door.iter().position(|s| matches!(s, Step::Place("home", 3, 4, _))).expect("the Place into the house");
        assert!(matches!(door[at + 2], Step::HoldMoves(KeyCode::ArrowRight, 2)), "the door check's walk is a HoldMoves");
        assert!(!door[at..at + 4].iter().any(|s| matches!(s, Step::Hold(KeyCode::ArrowRight, 30))), "no hold by frames after the turn");
    }

    /// BUG-62b49e98: a talk starts only once the field is quiet and is pressed for again until it starts: the key pressed while a map was being rebuilt
    /// (Route 5's second talk) or while the arrival scene played (Four Island) was lost, and the smoke went on as though the man had spoken.
    #[test]
    fn a_script_already_running_when_the_talk_begins_is_not_the_talk() {
        // BUG-dd512430 (C04, Four Island: the man gives the egg): the rival scene was still ending when the step began; its lock counted as the man's talk,
        // the step went on, and the picture 60 frames later showed an empty field.
        assert!(!talk_started(true, false), "a lock with no key pressed yet is someone else's");
        assert!(talk_started(true, true), "a dialogue after the key went in is the talk's");
        assert!(!talk_started(false, true), "nothing up: not started");
    }

    #[test]
    fn a_talk_presses_on_quiet_frames_every_twenty_until_it_starts() {
        assert_eq!(talk_move(0, 5, true, true), Talk::Started, "a dialogue or script is up: the talk has started");
        assert_eq!(talk_move(30, 200, true, true), Talk::Started);
        assert!((1..600).all(|t| talk_move(0, t, false, true) == Talk::Wait), "no key while the field is busy, however long");
        let pressed: Vec<u32> = (0..100).filter(|q| talk_move(*q, 300, false, true) == Talk::Press).collect();
        assert_eq!(pressed, vec![10, 30, 50, 70, 90], "from the tenth quiet frame, every twenty");
        assert_eq!(talk_move(10, 601, false, true), Talk::GiveUp, "a talk that never starts is reported after 600 frames");
        assert_eq!(talk_move(10, 600, false, true), Talk::Press);
    }

    /// C04 on 1.2.0 (BUG-e7cb81e4): Route 5's second talk never started because RED stood one cell west of where he was put (the walk's arrow key
    /// was still down while the map's people were rebuilt), two cells from the man, out of A's reach in free movement. A talk whose key is due while
    /// RED is not at the talk cell puts him there again first, and presses only once he is.
    #[test]
    fn a_talk_puts_red_back_at_the_talk_cell_before_it_presses() {
        assert_eq!(talk_move(10, 300, false, false), Talk::Replace, "not at the cell: put there again, no key");
        assert_eq!(talk_move(30, 300, false, false), Talk::Replace);
        assert_eq!(talk_move(10, 300, false, true), Talk::Press, "at the cell: the key goes in");
        assert_eq!(talk_move(11, 300, false, false), Talk::Wait, "between the due frames nothing is done");
        assert_eq!(talk_move(0, 300, false, false), Talk::Wait, "never while the field is busy");
        assert_eq!(talk_move(10, 300, true, false), Talk::Started, "a started talk is a started talk wherever he stands");
        assert_eq!(talk_move(10, 601, false, false), Talk::GiveUp);
        // Where he stands counts only when the cell, and in free movement the body, are the talk's (A reaches 1.3 cells).
        let c = Cell(4, 5);
        assert!(at_talk_place(Cell(4, 5), c, None), "the grid: the cell");
        assert!(!at_talk_place(Cell(3, 5), c, None), "one cell west of it");
        assert!(at_talk_place(Cell(4, 5), c, Some([4.0, 5.0])));
        assert!(at_talk_place(Cell(4, 5), c, Some([4.2, 5.1])), "a little off the middle still reaches");
        assert!(!at_talk_place(Cell(4, 5), c, Some([4.45, 5.0])), "the body half a cell off is too far from the man");
    }

    /// C17 on 1.2.0 (BUG-1f0365ce): the run has the scripts on from its first frame, so where Setup puts RED must be out of every Route 3 trainer's
    /// sight: it was (17, 5), the first cell of the Youngster's (17, 4, looking down two cells), who saw him at once and was done before the check
    /// "no trainer has seen him yet". A trainer sees along a row or a column for as many cells as his sight (any way, wanderers included).
    #[test]
    fn the_trainer_check_starts_red_out_of_every_trainers_sight() {
        let actors = firered_native_prototype::actors::Data::source();
        for o in actors.maps["route3"].objects.iter().filter(|o| o.trainer_type != 0) {
            let (dx, dy) = ((TRAINER_START.0 - o.at.0).abs(), (TRAINER_START.1 - o.at.1).abs());
            let seen = (dx == 0 && dy <= i32::from(o.trainer_sight)) || (dy == 0 && dx <= i32::from(o.trainer_sight));
            assert!(!seen, "trainer {} at {:?} (sight {}) sees the start {:?}", o.local_id, o.at, o.trainer_sight, TRAINER_START);
        }
        let script = trainer_script();
        let setup = script.iter().position(|s| matches!(s, Step::SetupTrainer)).unwrap();
        let first_place = script[setup..].iter().find_map(|s| if let Step::Place(m, x, y, _) = s { Some((*m, *x, *y)) } else { None }).unwrap();
        assert_eq!(first_place, ("route3", TRAINER_START.0, TRAINER_START.1), "the script's own placement after the scripts are on is the same cell");
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        assert!(world.map("route3").terrain_walkable(TRAINER_START), "a cell he can stand on");
    }

    /// BUG-62b49e98: FireRed's arrival scene on Four Island (the rival's, FourIsland_EventScript_RivalScene) runs out before the man is talked to.
    #[test]
    fn the_arrival_scene_on_four_island_is_played_out_before_the_man_is_talked_to() {
        let script = daycare_script();
        let place = script.iter().position(|s| matches!(s, Step::Place("four_island", _, _, _))).expect("the Place onto Four Island");
        let talk = script.iter().position(|s| matches!(s, Step::TalkTo(t) if t.contains("FourIsland_EventScript_DaycareMan"))).expect("the talk with the man");
        assert!(place < talk);
        assert!(script[place..talk].iter().any(|s| matches!(s, Step::Mash)), "a Mash plays the scene out");
        assert!(script[place..talk].iter().any(|s| matches!(s, Step::Wait(n) if *n >= 120)), "after a wait long enough for the scene to start");
    }

    /// C04's hatching: the walk sets the egg with no cycles left and the counter EGG_STEPS_LEFT steps from the end of its round, so the egg hatches on that
    /// step and not before. With the old start (the counter at 0 and one cycle) the walk needed 510 steps, which the room's walls kept it from taking.
    #[test]
    fn the_day_care_check_s_egg_hatches_on_the_walks_fortieth_step() {
        use firered_native_prototype::{breeding, core::{Data, State}};
        let data = Data::source();
        let mut state = State::new(&data, 1, 2);
        let pidgey = data.ids["SPECIES_PIDGEY"];
        let mut egg = Pokemon::create(&data, &mut state.rng, pidgey, 5, 31, Some(0x00), OtId::Player, state.trainer_id).unwrap();
        egg.is_egg = true;
        egg.set_friendship(0);
        state.party.push(egg);
        state.day_care.step_counter = EGG_COUNTER_AT_START;
        for step in 1..EGG_STEPS_LEFT {
            assert_eq!(breeding::walk_step(&data, &mut state), None, "step {step} of {EGG_STEPS_LEFT} is too early");
        }
        assert_eq!(breeding::walk_step(&data, &mut state), Some(state.party.len() - 1), "the egg hatches on step {EGG_STEPS_LEFT}");
    }

    /// C04's Four Island half: the pair the setup leaves has a score of 70 (a male and a female of one kind, of two trainers) with FireRed's own rules
    /// (breeding::compatibility), whatever the stored order; the woman is on the Day Care's map and the man in the town, each with a free cell beside
    /// them to stand on; the room's row 6 is open from 3 to 9 and holds no door (the walk to and fro never leaves it); the script runs in the order the
    /// game needs (leave, steps, the egg, its cycles, the hatching); its checks are all names the check arm knows.
    #[test]
    fn four_island_s_day_care_is_walked_through_in_the_order_the_game_needs() {
        use firered_native_prototype::{breeding, core::{Data, State}};
        let data = Data::source();
        let mut state = State::new(&data, 1, 2);
        let pidgey = data.ids["SPECIES_PIDGEY"];
        let male = Pokemon::create(&data, &mut state.rng, pidgey, 5, 31, Some(0xFF), OtId::Preset(31337), state.trainer_id).unwrap();
        let female = Pokemon::create(&data, &mut state.rng, pidgey, 5, 31, Some(0x00), OtId::Player, state.trainer_id).unwrap();
        assert_eq!(breeding::gender_of(&data, pidgey, 0, male.personality), breeding::Gender::Male);
        assert_eq!(breeding::gender_of(&data, pidgey, 0, female.personality), breeding::Gender::Female);
        assert_eq!(breeding::compatibility(&data, &firered_native_prototype::core::BoxPokemon::from(male.clone()), &firered_native_prototype::core::BoxPokemon::from(female.clone())), breeding::PARENTS_MAX_COMPATIBILITY, "the pair scores 70");
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let actors = firered_native_prototype::actors::Data::source();
        for (map, script) in [("four_island_day_care", "FourIsland_PokemonDayCare_EventScript_DaycareWoman"), ("four_island", "FourIsland_EventScript_DaycareMan")] {
            let at = actors.maps[map].objects.iter().find(|o| o.script == script).unwrap_or_else(|| panic!("{script} stands on {map}")).at;
            let m = world.map(map);
            let beside = [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)].into_iter().any(|d| {
                let c = Cell(at.0 + d.0, at.1 + d.1);
                m.terrain_walkable(c) && !m.npcs.iter().any(|n| n.at == c)
            });
            assert!(beside, "a free cell beside {script}");
        }
        let room = world.map("four_island_day_care");
        assert!((3..=9).all(|x| room.terrain_walkable(Cell(x, 6))), "row 6 is open from 3 to 9");
        assert!(room.warps.iter().all(|w| w.at.1 != 6), "no door on row 6");
        let script = daycare_script();
        let at = |want: &dyn Fn(&Step) -> bool| script.iter().position(want).expect("the step is in the script");
        let order = [
            at(&|s| matches!(s, Step::SetupBreeding)),
            at(&|s| matches!(s, Step::TalkTo(t) if t.contains("DaycareWoman"))),
            at(&|s| matches!(s, Step::WalkUntilEggWaiting)),
            at(&|s| matches!(s, Step::TalkTo(t) if t.contains("FourIsland_EventScript_DaycareMan"))),
            at(&|s| matches!(s, Step::SetEggCycles(_))),
            at(&|s| matches!(s, Step::WalkUntilHatch)),
            at(&|s| matches!(s, Step::HatchScene)),
        ];
        assert!(order.windows(2).all(|w| w[0] < w[1]), "the order: {order:?}");
        assert!(order[0] > at(&|s| matches!(s, Step::Check(c) if c.starts_with("CUT forgotten"))), "after Route 5 and the Move Deleter");
        let four: Vec<&str> = script.iter().filter_map(|s| if let Step::Check(c) = s { Some(*c).filter(|c| c.starts_with("four island: ")) } else { None }).collect();
        assert_eq!(four.len(), 4, "leave, egg waiting, egg taken, hatched");
    }
}
