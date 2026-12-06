//! Getting on and off a ridden Pokemon (R6, design 0.13.0 RD-2, RD-3, RD-8): the BICYCLE's USE from the BAG and RIDE / GET OFF on a
//! Pokemon's card in the POKéMON screen ask here, and the answer is FireRed's (riding.rs lists the lines it stands on).
//! - ONE function says whether a party Pokemon may carry him here (`may_ride`): its kind rideable and a land rider by the made
//!   files, not fainted, and riding allowed where he stands (the map's `allow_cycling`, the tile). The card's entry, the BAG's
//!   choice and `answer` all read it.
//! - The BICYCLE (FieldUseFunc_Bike): where riding is allowed it puts RED on the first Pokemon of the party that may carry him,
//!   and the same use gets him off. With no such Pokemon he rides the bicycle itself (RD-7: Let's Go's own bicycle, RED posed on it by
//!   the importer, bike_rule.py) where the player's import made it; a player whose import lacks it gets FireRed's "can't" line.
//! - RIDE on a card gets RED on that Pokemon; while he rides THAT Pokemon the same entry reads GET OFF.
//! - He rides a party Pokemon, not a kind: if it is gone, fainted, or no longer the one in that slot after a reorder, he is on foot
//!   (`keep`, every frame).
//! - Nothing happens while a script runs or a line is up (FireRed's field controls are locked): the ask is dropped.
use super::*;
use firered_native_prototype::core::{Data, Pokemon};
use firered_native_prototype::riding::{self, Mount};

/// What the screens asked for since the last frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ask {
    /// RIDE or GET OFF on the card of this party slot.
    Slot(usize),
    /// The BICYCLE, used from the BAG.
    Bicycle,
    /// The ride button's tap (D-261): the first Pokemon of the party that may carry him, or off again whatever he rides.
    Ride,
    /// The ride button's hold: the BICYCLE itself (RD-7), or off again when he is on it.
    BicycleOnly,
}

/// The line when the ride button is tapped where riding is allowed and no Pokemon of the party may carry him (RD-2).
pub(super) const NO_MOUNT: &str = "None of your POK\u{e9}MON can carry you here.";

/// What a press of the ride button asks (D-261).
pub(super) fn ask_of(press: riding::Press) -> Ask {
    match press {
        riding::Press::Tap => Ask::Ride,
        riding::Press::Hold => Ask::BicycleOnly,
    }
}

#[derive(Resource, Default)]
pub(super) struct RideAsk(pub Option<Ask>);

/// What the card's entry for a Pokemon is: none, RIDE, or GET OFF (he rides this one).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Entry {
    #[default]
    None,
    Ride,
    GetOff,
}

/// MAY THIS ONE BE RIDDEN HERE: the one rule. `land_speed(dex)` is the kind's ride-walk speed (metres a second at its made size)
/// when the made files let it carry him on land, None otherwise. (The game cannot represent an egg yet: there is none to refuse.)
pub(super) fn may_ride(game: &Game, world: &World, data: &Data, land_speed: &dyn Fn(u16) -> Option<f32>, member: &Pokemon, slot: usize) -> Option<Mount> {
    if member.hp == 0 || !game.can_ride_here(world) {
        return None;
    }
    let dex = data.species.get(&member.species).map_or(0, |s| s.dex);
    // (Number 0 is the bicycle's, not a kind's.)
    land_speed(dex).filter(|_| dex != Mount::BICYCLE).map(|speed| Mount::new(member.species, speed, slot, member.personality))
}

/// The bicycle itself (RD-7), where the made files have it and riding is allowed here: `land_speed(0)` is its speed.
fn bicycle(game: &Game, world: &World, land_speed: &dyn Fn(u16) -> Option<f32>) -> Option<Mount> {
    (game.can_ride_here(world) && land_speed(Mount::BICYCLE).is_some()).then(Mount::bicycle)
}

/// The card's entry for the Pokemon in `slot`.
pub(super) fn entry(game: &Game, world: &World, data: &Data, land_speed: &dyn Fn(u16) -> Option<f32>, party: &[Pokemon], slot: usize) -> Entry {
    let Some(member) = party.get(slot) else { return Entry::None };
    if game.mount.is_some_and(|m| usize::from(m.slot) == slot && m.pid == member.personality) {
        return Entry::GetOff;
    }
    if may_ride(game, world, data, land_speed, member, slot).is_some() { Entry::Ride } else { Entry::None }
}

/// `answer` with the Cycling Road's rule first (FieldUseFunc_Bike, item_use.c 254-266): while FLAG_SYS_ON_CYCLING_ROAD is set (`on_road`) a rider
/// cannot get off, whatever asked (the BICYCLE, a card's GET OFF, the ride button): gText_CantDismountBike.
pub(super) fn answer_on_road(game: &mut Game, world: &World, party: &[Pokemon], data: &Data, land_speed: &dyn Fn(u16) -> Option<f32>, asked: Ask, refusal: String, on_road: bool) {
    let busy = game.script_locked || game.dialogue.is_some() || game.pending_script.is_some();
    if riding::cant_dismount(on_road, game.mount.is_some(), busy) {
        game.dialogue = Some((String::new(), vec![riding::CANT_DISMOUNT.to_string()], 0));
        return;
    }
    answer(game, world, party, data, land_speed, asked, refusal);
}

/// The answer to an ask, the one rule for the BAG and the card: nothing while a script runs or a line is up; the same use that got
/// him on gets him off (GetOnOffBike: the card's own Pokemon, or the BICYCLE); else he gets on the Pokemon the ask names (the first of
/// the party that may carry him for the BICYCLE), and where none may FireRed's refusal line is said.
pub(super) fn answer(game: &mut Game, world: &World, party: &[Pokemon], data: &Data, land_speed: &dyn Fn(u16) -> Option<f32>, asked: Ask, refusal: String) {
    if game.script_locked || game.dialogue.is_some() || game.pending_script.is_some() {
        return;
    }
    let on = |game: &Game, slot: usize| party.get(slot).and_then(|m| may_ride(game, world, data, land_speed, m, slot));
    match (asked, game.mount) {
        (Ask::Bicycle, Some(_)) => {
            game.mount = None;
            return;
        }
        (Ask::Slot(slot), Some(m)) if usize::from(m.slot) == slot => {
            game.mount = None;
            return;
        }
        (Ask::Ride, Some(_)) => {
            game.mount = None;
            return;
        }
        (Ask::BicycleOnly, Some(m)) if m.species == Mount::BICYCLE => {
            game.mount = None;
            return;
        }
        _ => {}
    }
    let mount = match asked {
        Ask::Slot(slot) => on(game, slot),
        Ask::Bicycle => (0..party.len()).find_map(|slot| on(game, slot)).or_else(|| bicycle(game, world, land_speed)),
        Ask::Ride => (0..party.len()).find_map(|slot| on(game, slot)),
        Ask::BicycleOnly => bicycle(game, world, land_speed),
    };
    match mount {
        Some(m) => {
            game.mount = Some(m);
        }
        // Riding is allowed here, but nobody of the team may carry him: the ride button's tap says so (RD-2).
        None if asked == Ask::Ride && game.can_ride_here(world) => game.dialogue = Some((String::new(), vec![NO_MOUNT.to_string()], 0)),
        None => game.dialogue = Some((String::new(), vec![refusal], 0)),
    }
}

/// Every frame: he is on foot unless the Pokemon he rides is still the one in its slot and has not fainted (a reorder, a faint in the
/// field by poison, a release, a deposit).
pub(super) fn keep(mut sim: ResMut<Simulation>, session: Res<persistence::Session>, catalog: Option<Res<models::Catalog>>) {
    // The boxes' Summary lends the party its copies (persistence::party_lent): nothing reads them as the player's team meanwhile.
    if session.party_lent {
        return;
    }
    let Some(mount) = sim.game.mount else { return };
    // No bicycle model to draw, no bicycle: never an invisible ride (a script that puts him on it, ForcePlayerOntoBike, included).
    if mount.species == Mount::BICYCLE && catalog.as_ref().is_some_and(|c| c.land_mount(Mount::BICYCLE).is_none()) {
        sim.game.mount = None;
        return;
    }
    let party: Vec<(u16, u32, u16)> = session.state.party.iter().map(|m| (m.species, m.personality, m.hp)).collect();
    if !mount.still_ridden(&party) {
        sim.game.mount = None;
    }
}

/// FireRed's line for SELECT with nothing on it (data/event_scripts.s Text_BagItemCanBeRegistered, said by EventScript_BagItemCanBeRegistered).
pub(super) const NOTHING_REGISTERED: &str = "An item in the BAG can be registered to SELECT for easy use.";

/// What the SELECT key does in the field (item_menu.c UseRegisteredKeyItemOnField): the key item on SELECT is used as the BAG's USE
/// uses it; one no longer in the bag is taken off SELECT; with nothing on SELECT FireRed's line says what SELECT is for. The
/// BICYCLE is the rider's ask (FieldUseFunc_Bike), a rod casts or is refused (FieldUseFunc_Rod), the rest answer as USE does.
/// Returns the ask the BICYCLE makes.
fn use_registered(session: &mut persistence::Session, sim: &mut Simulation, fishing: &mut fishing_scene::FishingScene, roamers: &roaming::Roamers, itemfinder: &mut itemfinder_scene::ItemfinderScene, seeker: &mut vs_seeker_scene::VsSeekerScene, fame: &mut super::fame_screen::FameScreen) -> Option<Ask> {
    let item = session.state.registered_item;
    if item != 0 && !session.state.bag.has(&session.data, item, 1) {
        session.state.registered_item = 0;
    }
    let item = session.state.registered_item;
    if item == 0 {
        sim.game.dialogue = Some((String::new(), vec![NOTHING_REGISTERED.to_string()], 0));
        return None;
    }
    let player = session.state.player_name().to_string();
    if session.data.ids.get("ITEM_BICYCLE") == Some(&item) {
        return Some(Ask::Bicycle);
    }
    // The ITEMFINDER searches where he stands (ItemUseOutOfBattle_Itemfinder; itemfinder_scene.rs).
    let itemfinder_use = session.data.items.get(&item).and_then(|i| i.fields.get("fieldUseFunc")).and_then(|v| v.as_str()) == Some("ItemUseOutOfBattle_Itemfinder");
    if itemfinder_use {
        itemfinder.begin();
        return None;
    }
    // The VS SEEKER's use (FieldUseFunc_VsSeeker; vs_seeker_scene.rs): refused where it does not work, as USE refuses it.
    if session.data.items.get(&item).and_then(|i| i.fields.get("fieldUseFunc")).and_then(|v| v.as_str()) == Some("FieldUseFunc_VsSeeker") {
        if !vs_seeker_scene::use_it(session, sim, seeker) {
            sim.game.dialogue = Some((String::new(), vec![bag_screen::cant_use_line(&player)], 0));
        }
        return None;
    }
    // The FAME CHECKER on SELECT opens its screens and gives back to the field (item_use.c Task_UseFameCheckerFromField).
    if session.data.items.get(&item).and_then(|i| i.fields.get("fieldUseFunc")).and_then(|v| v.as_str()) == Some("FieldUseFunc_FameChecker") {
        fame.begin(false);
        return None;
    }
    if session.data.ids.get("ITEM_COIN_CASE") == Some(&item) {
        sim.game.dialogue = Some((String::new(), vec![bag_screen::coin_case_line(session.state.coins)], 0));
        return None;
    }
    let line = match fishing_scene::rod_use(&session.data, &sim.world, &sim.game, item, fishing.busy() || roamers.touched()) {
        Some(fishing_scene::RodUse::Cast(rod)) => {
            fishing.start = Some(rod);
            return None;
        }
        Some(fishing_scene::RodUse::Refuse) => bag_screen::cant_use_line(&player),
        None => match bag_screen::use_line(&session.data, item, &player) {
            line if line.is_empty() => bag_screen::NOT_YET.to_string(),
            line => line,
        },
    };
    sim.game.dialogue = Some((String::new(), vec![line], 0));
    None
}

pub(super) fn handle(
    mut ask: ResMut<RideAsk>,
    mut sim: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    catalog: Res<models::Catalog>,
    mut menu: ResMut<start_menu::StartMenu>,
    (keys, prefs, battle, field, director): (Res<ButtonInput<KeyCode>>, Res<Preferences>, Res<battle_screen::Screen>, Res<field_screen::Field>, Res<battle_director::Director>),
    (team, bag, boxes, mut fishing, roamers, mut itemfinder, mut seeker, mut fame): (Res<team_screen::Team>, Res<bag_screen::BagScreen>, Res<boxes_screen::BoxesScreen>, ResMut<fishing_scene::FishingScene>, Res<roaming::Roamers>, ResMut<itemfinder_scene::ItemfinderScene>, ResMut<vs_seeker_scene::VsSeekerScene>, ResMut<super::fame_screen::FameScreen>),
    (time, mut state): (Res<Time<Real>>, Local<(riding::Button, Option<riding::Press>)>),
) {
    // The keys of the field (SELECT, the ride button) act only where the field takes keys, with no screen up, as FireRed's field controls.
    let quiet = !prefs.menu
        && !prefs.title
        && !menu.open
        && !battle.active
        && !director.returning()
        && !team.open
        && !team.just_closed
        && !bag.blocks_field()
        && !fame.blocks_field()
        && !boxes.blocks_field()
        && field_screen::field_takes_keys(&field, &sim.game)
        && !fishing.busy()
        && !itemfinder.busy()
        && !seeker.busy();
    let free = quiet && !sim.game.busy();
    // SELECT (the registered item): the key is N, LT on a controller.
    if keys.just_pressed(KeyCode::KeyN) && free {
        ask.0 = use_registered(&mut session, &mut sim, &mut fishing, &roamers, &mut itemfinder, &mut seeker, &mut fame);
    }
    // The ride button (D-261): X, Y on a controller. A tap rides your Pokemon (the card's RIDE, from the field) or gets off; a hold is the BICYCLE.
    // A press is let go or held out between two steps as well as standing still: its answer waits for the step to end.
    let (button, pending) = &mut *state;
    if let Some(press) = button.update(keys.pressed(KeyCode::KeyX), quiet, time.delta_secs()) {
        *pending = Some(press);
    }
    if !quiet {
        *pending = None;
    }
    if free && ask.0.is_none() {
        ask.0 = pending.take().map(ask_of);
    }
    let Some(asked) = ask.0.take() else { return };
    menu.forget_back();
    let sim = &mut *sim;
    let on_road = session.state.events.flag_get(riding::FLAG_SYS_ON_CYCLING_ROAD);
    // A flyer under him: X rises and lands, holding it flies back (flight_field.rs, FL-6, FL-13).
    if super::flight_field::press(sim, &session, &field, asked) {
        return;
    }
    answer_on_road(&mut sim.game, &sim.world, &session.state.party, &session.data, &|dex| catalog.land_mount(dex).map(|r| r.speed), asked, bag_screen::cant_use_line(session.state.player_name()), on_road);
}

#[cfg(test)]
mod tests {
    use super::*;
    use firered_native_prototype::{Cell, Input};
    use std::collections::HashMap;

    fn member(data: &Data, species: &str, personality: u32, hp: u16) -> Pokemon {
        let mut rng = firered_native_prototype::core::Rng { state: 1, calls: 0 };
        let mut m = Pokemon::create(data, &mut rng, data.ids[species], 20, 31, Some(personality), firered_native_prototype::core::OtId::Player, 1).unwrap();
        m.hp = hp;
        m
    }

    /// The rules of getting on and off, against FireRed's and the design's: the BICYCLE and the card's entry go through one rule; indoors
    /// FireRed's line; a water rider, a fainted Pokemon and a script's lock refuse; the mount is a party Pokemon (a reorder, a faint or a release ends
    /// the ride); on Route 1 three steps take 3 x (6+1) ticks (FireRed's bicycle speed, MOVE_SPEED_FAST_2) where on foot 3 x (16+1); a
    /// turn in place takes no wait on the bike; a ledge is a jump of 32. (The same path through real key events and the update is the
    /// hidden ride smoke, `--ride-smoke`.)
    #[test]
    fn riding_follows_firered_s_bicycle_on_route_1() {
        let world = World::load(std::path::Path::new("data/world.json")).unwrap();
        let data = Data::source();
        let line = bag_screen::cant_use_line("RED");
        let mut models: HashMap<String, models::Model> = HashMap::new();
        let entry_of = |extra: &str| models::model_from_entry(&serde_json::from_str(&format!(r#"{{"key": "k", "file": "models/k/k.glb", "dex": 59, "rideable": true, "ride_speed": 8.0, "ride_scale": 1.0{extra}}}"#)).unwrap());
        models.insert("arcanine".into(), entry_of(""));
        models.insert("red".into(), models::model_from_entry(&serde_json::json!({"key": "red", "file": "models/red/red.glb"})));
        models.insert("gyarados".into(), models::model_from_entry(&serde_json::json!({"key": "gyarados", "file": "x", "dex": 130, "rideable": true, "ride_medium": "water", "ride_speed": 6.0})));
        let land = |dex: u16| models::land_mount_in(&models, dex).map(|r| r.speed);
        assert!(land(130).is_none() && land(59).is_some(), "the files make GYARADOS a water rider");
        let party = vec![member(&data, "SPECIES_PIDGEY", 7, 20), member(&data, "SPECIES_ARCANINE", 0xBEEF, 30), member(&data, "SPECIES_GYARADOS", 9, 40)];

        // Indoors: FireRed's refusal, no change, and no RIDE on the card.
        let mut game = Game::new(&world, "viridian_center");
        assert_eq!(entry(&game, &world, &data, &land, &party, 1), Entry::None);
        answer(&mut game, &world, &party, &data, &land, Ask::Bicycle, line.clone());
        assert!(game.mount.is_none());
        assert_eq!(game.dialogue.as_ref().map(|d| d.1[0].as_str()), Some("OAK: RED! This isn't the time to use that!"));

        // Route 1.
        let route = world.map("route1");
        let width = route.width() as i32;
        let height = (route.encounter_types.len() as i32) / width;
        let walk = |game: &mut Game, steps: i32| -> Option<u64> {
            let (start, facing) = (game.position, game.facing);
            let before = game.ticks;
            for _ in 0..200 {
                game.tick(&world, Input { direction: Some(facing), ..Default::default() });
                if (game.position.1 - start.1).abs() + (game.position.0 - start.0).abs() >= steps && game.motion.is_none() {
                    return Some(game.ticks - before);
                }
            }
            None
        };
        let start = (0..height - 4).flat_map(|y| (0..width).map(move |x| Cell(x, y))).find(|c| {
            let mut g = Game::new(&world, "route1");
            g.position = *c;
            g.facing = firered_native_prototype::SOUTH;
            walk(&mut g, 3).is_some() && g.position == Cell(c.0, c.1 + 3)
        }).expect("Route 1 has a straight walk south");
        let fresh = |ask: Option<Ask>| {
            let mut g = Game::new(&world, "route1");
            g.position = start;
            g.facing = firered_native_prototype::SOUTH;
            if let Some(ask) = ask {
                answer(&mut g, &world, &party, &data, &land, ask, line.clone());
            }
            g
        };
        // The card: RIDE for the ARCANINE only (the PIDGEY has no riding motions here, the GYARADOS swims); the BICYCLE takes the first that may.
        let g = fresh(None);
        assert_eq!([entry(&g, &world, &data, &land, &party, 0), entry(&g, &world, &data, &land, &party, 1), entry(&g, &world, &data, &land, &party, 2)], [Entry::None, Entry::Ride, Entry::None]);
        let mut riding = fresh(Some(Ask::Bicycle));
        assert_eq!(riding.mount.map(|m| (m.slot, m.pid)), Some((1, 0xBEEF)), "the first that may: the ARCANINE, as that Pokemon");
        assert_eq!(entry(&riding, &world, &data, &land, &party, 1), Entry::GetOff, "while he rides it the entry reads GET OFF");
        let mut on_foot = fresh(None);
        assert_eq!((walk(&mut on_foot, 3).unwrap(), walk(&mut riding, 3).unwrap()), (3 * (16 + 1), 3 * (6 + 1)));

        // The mount is a party Pokemon: he is on foot when it is gone, fainted or no longer the one in the slot.
        let still = |g: &Game, party: &[Pokemon]| {
            let p: Vec<(u16, u32, u16)> = party.iter().map(|m| (m.species, m.personality, m.hp)).collect();
            g.mount.is_some_and(|m| m.still_ridden(&p))
        };
        assert!(still(&riding, &party));
        let mut fainted = party.clone();
        fainted[1].hp = 0;
        let mut reordered = party.clone();
        reordered.swap(0, 1);
        let mut released = party.clone();
        released.remove(1);
        assert!(!still(&riding, &fainted) && !still(&riding, &reordered) && !still(&riding, &released));
        // A refusal for a fainted one, and none while a script runs.
        let mut g = fresh(None);
        answer(&mut g, &world, &fainted, &data, &land, Ask::Slot(1), line.clone());
        assert!(g.mount.is_none() && g.dialogue.is_some(), "a fainted Pokemon cannot be ridden");
        let mut g = fresh(None);
        g.script_locked = true;
        answer(&mut g, &world, &party, &data, &land, Ask::Bicycle, line.clone());
        assert!(g.mount.is_none() && g.dialogue.is_none(), "nothing while a script runs");

        // A turn in place takes no wait on the bike and seven ticks on foot.
        let turn_wait = |g: &mut Game| {
            g.facing = firered_native_prototype::SOUTH;
            let mut n = 0;
            g.tick(&world, Input { direction: Some(firered_native_prototype::EAST), ..Default::default() });
            while g.motion.is_none() && n < 20 {
                g.tick(&world, Input { direction: Some(firered_native_prototype::EAST), ..Default::default() });
                n += 1;
            }
            n
        };
        let (mut a, mut b) = (fresh(Some(Ask::Bicycle)), fresh(None));
        let (bike_turn, foot_turn) = (turn_wait(&mut a), turn_wait(&mut b));
        // The first tick after a placement may be spent by the field (0.13.0's door rules): the turn itself is what is compared.
        assert!(bike_turn <= 1 && foot_turn - bike_turn == 7, "a bike's turn takes no wait; on foot seven ticks ({bike_turn}, {foot_turn})");

        // A ledge is jumped in 32 ticks as on foot.
        let ledge = (1..height - 1).flat_map(|y| (0..width).map(move |x| Cell(x, y))).find(|c| route.behavior(*c) == 0x3b).expect("Route 1 has a south ledge");
        let mut g = fresh(Some(Ask::Bicycle));
        g.position = Cell(ledge.0, ledge.1 - 1);
        g.facing = firered_native_prototype::SOUTH;
        g.tick(&world, Input { direction: Some(firered_native_prototype::SOUTH), ..Default::default() });
        assert_eq!(g.motion.as_ref().map(|m| (m.duration, m.jump)), Some((32, true)), "a ledge is a jump of 32 ticks");

        // A map that does not allow cycling puts him on foot; the same use gets him off.
        let mut g = fresh(Some(Ask::Bicycle));
        g.map = "viridian_center".into();
        g.tick(&world, Input::default());
        assert!(g.mount.is_none());
        let mut g = fresh(Some(Ask::Bicycle));
        answer(&mut g, &world, &party, &data, &land, Ask::Slot(1), line);
        assert!(g.mount.is_none() && g.dialogue.is_none(), "the same entry gets him off");
    }

    /// D-261, through the button's own states: the frames of a tap and of a hold go through `Button` and `ask_of` to the answer the BAG's
    /// and the card's asks go through. A tap rides the first Pokemon that may carry him (and gets off again), a hold is the BICYCLE itself
    /// even where a Pokemon could carry him (and gets off it again); a tap where nobody may says so; indoors both give FireRed's line.
    #[test]
    fn a_tap_rides_a_pokemon_and_a_hold_takes_the_bicycle() {
        let world = World::load(std::path::Path::new("data/world.json")).unwrap();
        let data = Data::source();
        let line = bag_screen::cant_use_line("RED");
        let entry_of = |extra: &str| models::model_from_entry(&serde_json::from_str(&format!(r#"{{"key": "k", "file": "models/k/k.glb", "dex": 59, "rideable": true, "ride_speed": 8.0, "ride_scale": 1.0{extra}}}"#)).unwrap());
        let mut models: HashMap<String, models::Model> = HashMap::new();
        models.insert("arcanine".into(), entry_of(""));
        models.insert("red".into(), models::model_from_entry(&serde_json::json!({"key": "red", "file": "models/red/red.glb"})));
        models.insert("thing_bicycle".into(), models::model_from_entry(&serde_json::json!(
            {"key": "thing_bicycle", "file": "models/thing_bicycle/thing_bicycle.glb", "bicycle": true, "rideable": true, "ride_speed": 8.9, "ride_scale": 1.0})));
        let land = |dex: u16| models::land_mount_in(&models, dex).map(|r| r.speed);
        let party = vec![member(&data, "SPECIES_PIDGEY", 7, 20), member(&data, "SPECIES_ARCANINE", 0xBEEF, 30)];
        // What a player's key does: the frames down (a tap: 8; a hold: 45, at 60 a second), then up.
        let press_of = |frames_down: usize| -> riding::Press {
            let mut b = riding::Button::default();
            (0..frames_down + 2).find_map(|f| b.update(f < frames_down, true, 1. / 60.)).expect("the button answers")
        };
        let (tap, hold) = (press_of(8), press_of(45));
        assert_eq!((tap, hold), (riding::Press::Tap, riding::Press::Hold));
        // A cell of Route 1 where riding is allowed (the map's header and the tile).
        let route = world.map("route1");
        let width = route.width() as i32;
        let height = (route.encounter_types.len() as i32) / width;
        let spot = (0..height).flat_map(|y| (0..width).map(move |x| Cell(x, y))).find(|c| {
            let mut g = Game::new(&world, "route1");
            g.position = *c;
            g.can_ride_here(&world)
        }).expect("Route 1 has a cell where riding is allowed");
        let on_route = || {
            let mut g = Game::new(&world, "route1");
            g.position = spot;
            g
        };
        let who = |g: &Game| g.mount.map(|m| (m.species, m.slot));
        // A tap: the ARCANINE (the first that may), as the card's RIDE does; the same tap gets off.
        let mut g = on_route();
        answer(&mut g, &world, &party, &data, &land, ask_of(tap), line.clone());
        assert_eq!(who(&g), Some((party[1].species, 1)));
        answer(&mut g, &world, &party, &data, &land, ask_of(tap), line.clone());
        assert!(g.mount.is_none() && g.dialogue.is_none(), "a tap gets off again");
        // A hold: the bicycle itself, though the ARCANINE could carry him; the same hold puts it away. From the ARCANINE a hold changes to the bicycle.
        answer(&mut g, &world, &party, &data, &land, ask_of(hold), line.clone());
        assert_eq!(who(&g), Some((Mount::BICYCLE, u8::MAX)));
        answer(&mut g, &world, &party, &data, &land, ask_of(hold), line.clone());
        assert!(g.mount.is_none(), "a hold puts the bicycle away");
        answer(&mut g, &world, &party, &data, &land, ask_of(tap), line.clone());
        answer(&mut g, &world, &party, &data, &land, ask_of(hold), line.clone());
        assert_eq!(who(&g), Some((Mount::BICYCLE, u8::MAX)), "a hold on a Pokemon takes the bicycle");
        answer(&mut g, &world, &party, &data, &land, ask_of(tap), line.clone());
        assert!(g.mount.is_none(), "a tap gets off the bicycle too");
        // Nobody may carry him: the tap says so, the hold still gives the bicycle.
        let pidgey = vec![party[0].clone()];
        let mut g = on_route();
        answer(&mut g, &world, &pidgey, &data, &land, ask_of(tap), line.clone());
        assert!(g.mount.is_none() && g.dialogue.as_ref().map(|d| d.1[0].as_str()) == Some(NO_MOUNT), "{:?}", g.dialogue);
        let mut g = on_route();
        answer(&mut g, &world, &pidgey, &data, &land, ask_of(hold), line.clone());
        assert_eq!(who(&g), Some((Mount::BICYCLE, u8::MAX)));
        // Indoors both are FireRed's line.
        for press in [tap, hold] {
            let mut g = Game::new(&world, "viridian_center");
            answer(&mut g, &world, &party, &data, &land, ask_of(press), line.clone());
            assert!(g.mount.is_none() && g.dialogue.as_ref().map(|d| d.1[0].as_str()) == Some("OAK: RED! This isn't the time to use that!"));
        }
    }

    /// The Cycling Road (FieldUseFunc_Bike, item_use.c 254-266): with FLAG_SYS_ON_CYCLING_ROAD set, the BICYCLE (the BAG's use, a card's GET
    /// OFF, the ride button's tap or hold) does not get him off: gText_CantDismountBike, and he is still on it; off the road the same asks get him
    /// off as they always do.
    #[test]
    fn on_the_cycling_road_the_rider_cannot_get_off() {
        let world = World::load(std::path::Path::new("data/world.json")).unwrap();
        let data = Data::source();
        let line = bag_screen::cant_use_line("RED");
        let mut made: HashMap<String, models::Model> = HashMap::new();
        made.insert("red".into(), models::model_from_entry(&serde_json::json!({"key": "red", "file": "models/red/red.glb"})));
        made.insert("thing_bicycle".into(), models::model_from_entry(&serde_json::json!(
            {"key": "thing_bicycle", "file": "models/thing_bicycle/thing_bicycle.glb", "bicycle": true, "rideable": true, "ride_speed": 8.9, "ride_scale": 1.0})));
        let land = |dex: u16| models::land_mount_in(&made, dex).map(|r| r.speed);
        let party = vec![member(&data, "SPECIES_PIDGEY", 7, 20)];
        let mut on_the_bike = Game::new(&world, "route17");
        on_the_bike.mount = Some(Mount::bicycle());
        for ask in [Ask::Bicycle, Ask::Ride, Ask::BicycleOnly] {
            let mut g = on_the_bike.clone();
            answer_on_road(&mut g, &world, &party, &data, &land, ask, line.clone(), true);
            assert!(g.mount.is_some(), "{ask:?}: still on the bicycle");
            assert_eq!(g.dialogue.as_ref().map(|d| d.1[0].as_str()), Some("You can't dismount your BIKE here."));
            let mut off = on_the_bike.clone();
            answer_on_road(&mut off, &world, &party, &data, &land, ask, line.clone(), false);
            assert!(off.mount.is_none() && off.dialogue.is_none(), "{ask:?}: off the road he gets off");
        }
    }

    /// RD-7: with no Pokemon he may ride, the BICYCLE puts him on the bicycle itself where the player's import made Let's Go's
    /// (the manifest's `bicycle` model with its riding motions), at FireRed's bicycle speed, the same use gets him off, he stays on
    /// it whatever the party does, and it asks the same of the map; a player whose import lacks it gets FireRed's refusal line.
    #[test]
    fn the_bicycle_alone_carries_red_where_the_import_made_it() {
        let world = World::load(std::path::Path::new("data/world.json")).unwrap();
        let data = Data::source();
        let line = bag_screen::cant_use_line("RED");
        let red = || models::model_from_entry(&serde_json::json!({"key": "red", "file": "models/red/red.glb"}));
        let mut lacking: HashMap<String, models::Model> = HashMap::new();
        lacking.insert("red".into(), red());
        let mut made: HashMap<String, models::Model> = HashMap::new();
        made.insert("red".into(), red());
        made.insert("thing_bicycle".into(), models::model_from_entry(&serde_json::json!(
            {"key": "thing_bicycle", "file": "models/thing_bicycle/thing_bicycle.glb", "bicycle": true, "rideable": true, "ride_speed": 8.9, "ride_scale": 1.0})));
        let (none, some) = (|dex: u16| models::land_mount_in(&lacking, dex).map(|r| r.speed), |dex: u16| models::land_mount_in(&made, dex).map(|r| r.speed));
        // 0.17.2 (owner: RED rode with no bicycle drawn): the manifest holds the bicycle but its model file is not on the disk: no bicycle to ride,
        // FireRed's refusal line, and the same through the real USE; with the file there, the bicycle as before.
        let broken = |dex: u16| models::mount_with_file(&made, dex, false, &|_| false).map(|r| r.speed);
        let there = |dex: u16| models::mount_with_file(&made, dex, false, &|p| p == "models/thing_bicycle/thing_bicycle.glb").map(|r| r.speed);
        let mut g = Game::new(&world, "route1");
        answer(&mut g, &world, &[], &data, &broken, Ask::Bicycle, line.clone());
        assert!(g.mount.is_none() && g.dialogue.is_some(), "no model file: no invisible ride, the refusal line");
        let mut g = Game::new(&world, "route1");
        answer(&mut g, &world, &[], &data, &there, Ask::Bicycle, line.clone());
        assert_eq!(g.mount, Some(Mount::bicycle()), "the file is there: he rides it");
        assert!(none(0).is_none() && some(0) == Some(8.9) && some(16).is_none(), "number 0 is the bicycle's, and only where it was made");
        let party = vec![member(&data, "SPECIES_PIDGEY", 7, 20)];
        let route = |ask: Ask, land: &dyn Fn(u16) -> Option<f32>, map: &str, game: Option<Game>| {
            let mut g = game.unwrap_or_else(|| Game::new(&world, map));
            answer(&mut g, &world, &party, &data, land, ask, line.clone());
            g
        };
        let g = route(Ask::Bicycle, &none, "route1", None);
        assert!(g.mount.is_none() && g.dialogue.is_some(), "no bicycle made: FireRed's line, as before");
        let g = route(Ask::Bicycle, &some, "route1", None);
        let on = g.mount.expect("on the bicycle");
        assert!(on.species == Mount::BICYCLE && g.dialogue.is_none() && on.ticks_per_tile() == 6, "the bicycle's speed: six ticks a tile");
        let p: Vec<(u16, u32, u16)> = party.iter().map(|m| (m.species, m.personality, m.hp)).collect();
        assert!(on.still_ridden(&p) && on.still_ridden(&[]), "no party Pokemon carries him: nothing ends it");
        assert_eq!(entry(&g, &world, &data, &some, &party, 0), Entry::None, "the PIDGEY still has no RIDE");
        let g = route(Ask::Bicycle, &some, "route1", Some(g));
        assert!(g.mount.is_none(), "the same use gets him off");
        let g = route(Ask::Bicycle, &some, "viridian_center", None);
        assert!(g.mount.is_none() && g.dialogue.is_some(), "indoors FireRed's line, bicycle or not");
    }
}
