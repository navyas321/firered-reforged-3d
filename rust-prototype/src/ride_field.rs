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
    /// The ride button (D-565, RIDE only): the first Pokemon of the party that may carry him, or off again whatever he rides.
    Ride,
}

/// The line when the ride button is tapped where riding is allowed and no Pokemon of the party may carry him (RD-2).
pub(super) const NO_MOUNT: &str = "None of your POK\u{e9}MON can carry you here.";

/// What a press of the ride button asks (D-565): RIDE, and nothing else.
pub(super) fn ask_of(press: riding::Press) -> Ask {
    match press {
        riding::Press::Tap => Ask::Ride,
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

/// The ride-walk speed of a Pokemon that could carry him on land (not fainted, its kind rideable by the made files), wherever he stands: the
/// one rule `may_ride` (here) and the hint's `any_rideable` (the party) both go through. `land_speed(dex)` is the kind's speed (metres a second at
/// its made size) when the made files let it carry him, None otherwise. (The game cannot represent an egg yet: there is none to refuse.)
fn carries(data: &Data, land_speed: &dyn Fn(u16) -> Option<f32>, member: &Pokemon) -> Option<f32> {
    if member.hp == 0 {
        return None;
    }
    let dex = data.species.get(&member.species).map_or(0, |s| s.dex);
    // (Number 0 is the bicycle's, not a kind's.)
    land_speed(dex).filter(|_| dex != Mount::BICYCLE)
}

/// MAY THIS ONE BE RIDDEN HERE: the one rule, `carries` and riding allowed where he stands (the map's `allow_cycling`, the tile).
pub(super) fn may_ride(game: &Game, world: &World, data: &Data, land_speed: &dyn Fn(u16) -> Option<f32>, member: &Pokemon, slot: usize) -> Option<Mount> {
    if !game.can_ride_here(world) {
        return None;
    }
    carries(data, land_speed, member).map(|speed| Mount::new(member.species, speed, slot, member.personality))
}

/// Whether any Pokemon of the party could carry him somewhere (D-565: the hint says RIDE only then).
pub(super) fn any_rideable(data: &Data, land_speed: &dyn Fn(u16) -> Option<f32>, party: &[Pokemon]) -> bool {
    party.iter().any(|m| carries(data, land_speed, m).is_some())
}

/// The party as the hint reads it (species, form, fainted): it changes when the party does, and the hint is worked out again only then.
pub(super) fn party_key(party: &[Pokemon]) -> Vec<(u16, u8, bool)> {
    party.iter().map(|m| (m.species, m.form, m.hp == 0)).collect()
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
/// cannot get off. As in Let's Go he may ride his Pokemon there (owner 12-22): the ride button, a card's RIDE and the BICYCLE change one mount
/// for the other with no moment on foot; an ask that would only get him off says gText_CantDismountBike.
pub(super) fn answer_on_road(game: &mut Game, world: &World, party: &[Pokemon], data: &Data, land_speed: &dyn Fn(u16) -> Option<f32>, asked: Ask, refusal: String, on_road: bool) {
    let busy = game.script_locked || game.dialogue.is_some() || game.pending_script.is_some();
    if riding::cant_dismount(on_road, game.mount.is_some(), busy) {
        let Some(from) = game.mount else { return };
        let on = |slot: usize| party.get(slot).and_then(|m| may_ride(game, world, data, land_speed, m, slot));
        let on_bicycle = from.species == Mount::BICYCLE;
        let to = match asked {
            Ask::Ride if on_bicycle => (0..party.len()).find_map(on),
            Ask::Ride => bicycle(game, world, land_speed),
            Ask::Bicycle if !on_bicycle => bicycle(game, world, land_speed),
            Ask::Slot(slot) if usize::from(from.slot) != slot => on(slot),
            _ => None,
        };
        match to {
            Some(mount) => mount_by_ask(game, mount),
            None => game.dialogue = Some((String::new(), vec![riding::CANT_DISMOUNT.to_string()], 0)),
        }
        return;
    }
    answer(game, world, party, data, land_speed, asked, refusal);
}

/// He gets on what an ask names. Getting on the BICYCLE rings its bell (ItemUseOnFieldCB_Bicycle); being put on it by a script or by the Cycling Road does not.
fn mount_by_ask(game: &mut Game, mount: Mount) {
    if mount.species == Mount::BICYCLE && !game.mount.is_some_and(|m| m.species == Mount::BICYCLE) {
        super::sound_device::ask("bike.bell");
    }
    game.mount = Some(mount);
}

/// The answer to an ask, the one rule for the BAG and the card: nothing while a script runs or a line is up; the same use that got
/// him on gets him off (GetOnOffBike: the card's own Pokemon, or the BICYCLE); else he gets on the Pokemon the ask names (for the BICYCLE always the bicycle itself), and where none may FireRed's refusal line is said.
pub(super) fn answer(game: &mut Game, world: &World, party: &[Pokemon], data: &Data, land_speed: &dyn Fn(u16) -> Option<f32>, asked: Ask, refusal: String) {
    if game.script_locked || game.dialogue.is_some() || game.pending_script.is_some() {
        return;
    }
    let on = |game: &Game, slot: usize| party.get(slot).and_then(|m| may_ride(game, world, data, land_speed, m, slot));
    match (asked, game.mount) {
        // The BICYCLE gets him off the bicycle; on a Pokemon it puts him on the bicycle instead (D-565: the bicycle is only ever the item's).
        (Ask::Bicycle, Some(m)) if m.species == Mount::BICYCLE => {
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
        _ => {}
    }
    let mount = match asked {
        Ask::Slot(slot) => on(game, slot),
        Ask::Bicycle => bicycle(game, world, land_speed),
        Ask::Ride => (0..party.len()).find_map(|slot| on(game, slot)),
    };
    match mount {
        Some(m) => mount_by_ask(game, m),
        // Riding is allowed here, but nobody of the team may carry him: the ride button's tap says so (RD-2).
        None if asked == Ask::Ride && game.can_ride_here(world) => game.dialogue = Some((String::new(), vec![NO_MOUNT.to_string()], 0)),
        None => game.dialogue = Some((String::new(), vec![refusal], 0)),
    }
}

/// The BICYCLE he is put back on when he would stand on the Cycling Road: the flag is set, nothing carries him, nothing else has him.
pub(super) fn never_on_foot(game: &Game, world: &World, land_speed: &dyn Fn(u16) -> Option<f32>, on_road: bool) -> Option<Mount> {
    let free = !game.busy() && game.dialogue.is_none() && game.pending_script.is_none();
    if on_road && game.mount.is_none() && free { bicycle(game, world, land_speed) } else { None }
}

/// Every frame: he is on foot unless the Pokemon he rides is still the one in its slot and has not fainted (a reorder, a faint in the
/// field by poison, a release, a deposit).
pub(super) fn keep(mut sim: ResMut<Simulation>, session: Res<persistence::Session>, catalog: Option<Res<models::Catalog>>, mounts: Query<(Entity, &models::Character, &Visibility, &GlobalTransform)>, children: Query<&Children>, meshes: Query<(&InheritedVisibility, &ViewVisibility, &GlobalTransform), With<Mesh3d>>) {
    // The boxes' Summary lends the party its copies (persistence::party_lent): nothing reads them as the player's team meanwhile.
    if session.party_lent {
        return;
    }
    let on_road = session.state.events.flag_get(riding::FLAG_SYS_ON_CYCLING_ROAD);
    let back = catalog.as_ref().and_then(|c| never_on_foot(&sim.game, &sim.world, &|dex| c.land_mount(dex).map(|r| r.speed), on_road));
    if let Some(bike) = back {
        sim.game.mount = Some(bike);
    }
    let Some(mount) = sim.game.mount else { return };
    // No bicycle model to draw, no bicycle: never an invisible ride (a script that puts him on it, ForcePlayerOntoBike, included).
    if mount.species == Mount::BICYCLE && catalog.as_ref().is_some_and(|c| c.land_mount(Mount::BICYCLE).is_none()) {
        sim.game.mount = None;
        return;
    }
    // Its model failed to load (the file is there but will not open): no ride on nothing, the same rule as a missing file.
    if mount.species == Mount::BICYCLE && models::mount_draw(&mounts, &children, &meshes).is_some_and(|d| d.failed) {
        sim.game.mount = None;
        return;
    }
    let party: Vec<(u16, u32, u16)> = session.state.party.iter().map(|m| (m.species, m.personality, m.hp)).collect();
    if !mount.still_ridden(&party) {
        sim.game.mount = None;
    }
}

/// FireRed's line for SELECT with nothing on it (data/event_scripts.s Text_BagItemCanBeRegistered, said by EventScript_BagItemCanBeRegistered).
pub(super) fn nothing_registered(select: &str) -> String {
    format!("An item in the BAG can be registered to {select} for easy use.")
}

/// The SELECT button as the device in use names it (D-565, #575): View (Create) on a controller, N on the keyboard. A text that says SELECT
/// says this instead, so a controller's player reads the button that is under the thumb.
pub(super) fn select_name(pad: &super::gamepad::Pad) -> &'static str {
    if pad.shows_pad() { pad.name(bevy::input::gamepad::GamepadButton::Select) } else { "N" }
}

/// What the SELECT key does in the field (item_menu.c UseRegisteredKeyItemOnField): the key item on SELECT is used as the BAG's USE
/// uses it; one no longer in the bag is taken off SELECT; with nothing on SELECT FireRed's line says what SELECT is for. The
/// BICYCLE is the rider's ask (FieldUseFunc_Bike), a rod casts or is refused (FieldUseFunc_Rod), the rest answer as USE does.
/// Returns the ask the BICYCLE makes.
fn use_registered(session: &mut persistence::Session, sim: &mut Simulation, fishing: &mut fishing_scene::FishingScene, roamers: &roaming::Roamers, itemfinder: &mut itemfinder_scene::ItemfinderScene, seeker: &mut vs_seeker_scene::VsSeekerScene, fame: &mut super::fame_screen::FameScreen, tv: &mut bool, picker: &mut SelectPicker, select: &str) -> Option<Ask> {
    // An item no longer in the bag comes off SELECT.
    for id in session.state.registered() {
        if !session.state.bag.has(&session.data, id, 1) {
            session.state.drop_registered(id);
        }
    }
    let list = session.state.registered();
    match list.as_slice() {
        [] => {
            sim.game.dialogue = Some((String::new(), vec![nothing_registered(select)], 0));
            None
        }
        // One item: FireRed's own SELECT, at once.
        [item] => use_item(session, sim, fishing, roamers, itemfinder, seeker, fame, tv, *item),
        // Two to four: the small 4-way picker; the D-pad chooses (`picker_press`).
        _ => {
            picker.items = list;
            picker.open = true;
            None
        }
    }
}

/// D-565: the small 4-way picker SELECT opens with two to four items on it. The D-pad's up, right, down and left each name one of the items in the order
/// they were registered; SELECT again or B puts it away. It takes the keys of the field while it is up and the frame it goes (`blocks_field`).
#[derive(Resource, Default)]
pub(super) struct SelectPicker {
    pub items: Vec<u16>,
    pub open: bool,
    pub just_closed: bool,
}
impl SelectPicker {
    pub(super) fn blocks_field(&self) -> bool {
        self.open || self.just_closed
    }
}
/// The D-pad's directions in the order the items are registered: up, right, down, left.
const PICKER_KEYS: [KeyCode; 4] = [KeyCode::ArrowUp, KeyCode::ArrowRight, KeyCode::ArrowDown, KeyCode::ArrowLeft];

/// What a frame of keys does to the picker: the item chosen (the picker closes), the picker put away (None, closed), or nothing.
/// `pressed` is each key's `just_pressed`.
pub(super) fn picker_press(picker: &mut SelectPicker, pressed: impl Fn(KeyCode) -> bool) -> Option<u16> {
    if !picker.open {
        return None;
    }
    let chosen = PICKER_KEYS.iter().position(|k| pressed(*k)).and_then(|i| picker.items.get(i).copied());
    if chosen.is_some() || pressed(KeyCode::KeyN) || pressed(KeyCode::Escape) || pressed(KeyCode::ShiftLeft) {
        picker.open = false;
        picker.just_closed = true;
    }
    chosen
}

/// The registered item `item` used as the BAG's USE uses it (the code below the choice of which item).
fn use_item(session: &mut persistence::Session, sim: &mut Simulation, fishing: &mut fishing_scene::FishingScene, roamers: &roaming::Roamers, itemfinder: &mut itemfinder_scene::ItemfinderScene, seeker: &mut vs_seeker_scene::VsSeekerScene, fame: &mut super::fame_screen::FameScreen, tv: &mut bool, item: u16) -> Option<Ask> {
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
    // The TEACHY TV on SELECT opens its list on the field (FieldUseFunc_TeachyTv from the field; the caller raises `Field::tv_open`).
    if session.data.ids.get("ITEM_TEACHY_TV") == Some(&item) {
        *tv = true;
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
    // The flutes, the POWDER JAR, the ENIGMA BERRY and the TEACHY TV, as the BAG says them (item_use::use_rest).
    if let Some((line, flute)) = firered_native_prototype::item_use::use_rest(&session.data, &mut session.state, item) {
        if flute {
            super::sound_device::ask("item.flute");
        }
        sim.game.dialogue = Some((String::new(), vec![line], 0));
        return None;
    }
    let line = match fishing_scene::rod_use(&session.data, &sim.world, &sim.game, item, fishing.busy() || roamers.touched()) {
        Some(fishing_scene::RodUse::Cast(rod)) => {
            fishing.start = Some(rod);
            return None;
        }
        Some(fishing_scene::RodUse::Refuse) => bag_screen::cant_use_line(&player),
        None => match bag_screen::use_line(&session.data, item, &player) {
            line if line.is_empty() => bag_screen::cant_use_line(&player),
            line => line,
        },
    };
    sim.game.dialogue = Some((String::new(), vec![line], 0));
    None
}

/// Whether the field's own keys (SELECT, the ride button) may act on the field as it stands.
fn field_keys_open(field: &field_screen::Field, game: &firered_native_prototype::Game) -> bool {
    !game.screen_held && field_screen::field_takes_keys(field, game)
}

pub(super) fn handle(
    mut ask: ResMut<RideAsk>,
    mut sim: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    catalog: Res<models::Catalog>,
    mut menu: ResMut<start_menu::StartMenu>,
    (keys, prefs, battle, mut field, director): (Res<ButtonInput<KeyCode>>, Res<Preferences>, Res<battle_screen::Screen>, ResMut<field_screen::Field>, Res<battle_director::Director>),
    (team, bag, boxes, mut fishing, roamers, mut itemfinder, mut seeker, mut fame): (Res<team_screen::Team>, Res<bag_screen::BagScreen>, Res<boxes_screen::BoxesScreen>, ResMut<fishing_scene::FishingScene>, Res<roaming::Roamers>, ResMut<itemfinder_scene::ItemfinderScene>, ResMut<vs_seeker_scene::VsSeekerScene>, ResMut<super::fame_screen::FameScreen>),
    (mut picker, mut state): (ResMut<SelectPicker>, Local<(riding::Button, Option<riding::Press>)>),
    pad: Res<super::gamepad::Pad>,
) {
    picker.just_closed = false;
    let mut tv = false;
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
        && field_keys_open(&field, &sim.game)
        && !fishing.busy()
        && !itemfinder.busy()
        && !seeker.busy();
    let free = quiet && !sim.game.busy();
    // The picker's own keys come first (it is up only where the field took SELECT).
    if picker.open {
        if let Some(item) = picker_press(&mut picker, |k| keys.just_pressed(k)) {
            ask.0 = use_item(&mut session, &mut sim, &mut fishing, &roamers, &mut itemfinder, &mut seeker, &mut fame, &mut tv, item);
            field.tv_open |= tv;
        }
        if ask.0.is_none() {
            return;
        }
    } else if keys.just_pressed(KeyCode::KeyN) && free {
        // SELECT (the registered items): the key is N, View (a tap) on a controller.
        let mut tv = false;
        ask.0 = use_registered(&mut session, &mut sim, &mut fishing, &roamers, &mut itemfinder, &mut seeker, &mut fame, &mut tv, &mut picker, select_name(&pad));
        field.tv_open |= tv;
    }
    // The ride button (D-565, RIDE only): X, Y on a controller. A press rides your Pokemon (the card's RIDE, from the field) or gets off.
    // A press is let go or held out between two steps as well as standing still: its answer waits for the step to end.
    let (button, pending) = &mut *state;
    if let Some(press) = button.update(keys.pressed(KeyCode::KeyX), quiet) {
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
    // (On the Cycling Road nobody takes off: a flyer under him changes for the BICYCLE like any mount.)
    if (!on_road || sim.game.sky.is_some()) && super::flight_field::press(sim, &session, &field, asked) {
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
    /// the ride); on Route 1 three steps take exactly 3 x 6 ticks (FireRed's bicycle speed, MOVE_SPEED_FAST_2) where on foot 3 x 16, and the next three the same; a
    /// turn in place takes no wait on the bike; a ledge is a jump of 32. (The same path through real key events and the update is the
    /// hidden ride smoke, `--ride-smoke`.)
    #[test]
    fn riding_follows_firered_s_bicycle_on_route_1() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let data = Data::source();
        let line = bag_screen::cant_use_line("RED");
        let mut models: HashMap<String, models::Model> = HashMap::new();
        let entry_of = |extra: &str| models::model_from_entry(&serde_json::from_str(&format!(r#"{{"key": "k", "file": "models/k/k.glb", "dex": 59, "rideable": true, "ride_speed": 8.0, "ride_scale": 1.0{extra}}}"#)).unwrap());
        models.insert("arcanine".into(), entry_of(""));
        models.insert("red".into(), models::model_from_entry(&serde_json::json!({"key": "red", "file": "models/red/red.glb"})));
        models.insert("gyarados".into(), models::model_from_entry(&serde_json::json!({"key": "gyarados", "file": "x", "dex": 130, "rideable": true, "ride_medium": "water", "ride_speed": 6.0})));
        models.insert("thing_bicycle".into(), models::model_from_entry(&serde_json::json!({"key": "thing_bicycle", "file": "models/thing_bicycle/thing_bicycle.glb", "bicycle": true, "rideable": true, "ride_speed": 8.9, "ride_scale": 1.0})));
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
        // `steps` steps held down: the ticks until the last of them ends (Game::step_ended_at), and only when each was one tile (a ledge's jump
        // is one step over two tiles, and twice as long).
        let walk = |game: &mut Game, steps: i32| -> Option<u64> {
            let (start, facing) = (game.position, game.facing);
            let before = game.ticks;
            let (mut ended, mut done) = (game.step_ended_at, 0);
            for _ in 0..200 {
                game.tick(&world, Input { direction: Some(facing), ..Default::default() });
                if game.step_ended_at != ended {
                    (ended, done) = (game.step_ended_at, done + 1);
                    if done == steps {
                        let moved = (game.position.1 - start.1).abs() + (game.position.0 - start.0).abs();
                        return (moved == steps).then_some(game.ticks - before);
                    }
                }
            }
            None
        };
        let start = (0..height - 7).flat_map(|y| (0..width).map(move |x| Cell(x, y))).find(|c| {
            let mut g = Game::new(&world, "route1");
            g.position = *c;
            g.facing = firered_native_prototype::SOUTH;
            walk(&mut g, 6).is_some() && g.position == Cell(c.0, c.1 + 6)
        }).expect("Route 1 has a straight walk south of six tiles");
        let fresh = |ask: Option<Ask>| {
            let mut g = Game::new(&world, "route1");
            g.position = start;
            g.facing = firered_native_prototype::SOUTH;
            if let Some(ask) = ask {
                answer(&mut g, &world, &party, &data, &land, ask, line.clone());
            }
            g
        };
        // The card: RIDE for the ARCANINE only (the PIDGEY has no riding motions here, the GYARADOS swims); the BICYCLE is never a Pokemon (D-565); the ARCANINE is taken from the card.
        let g = fresh(None);
        assert_eq!([entry(&g, &world, &data, &land, &party, 0), entry(&g, &world, &data, &land, &party, 1), entry(&g, &world, &data, &land, &party, 2)], [Entry::None, Entry::Ride, Entry::None]);
        let mut riding = fresh(Some(Ask::Slot(1)));
        assert_eq!(riding.mount.map(|m| (m.slot, m.pid)), Some((1, 0xBEEF)), "the card's ARCANINE, as that Pokemon");
        assert_eq!(entry(&riding, &world, &data, &land, &party, 1), Entry::GetOff, "while he rides it the entry reads GET OFF");
        let mut on_foot = fresh(None);
        // A step takes duration ticks counting the tick of the key (16 on foot, PLAYER_SPEED_NORMAL; 6 on the bicycle, MOVE_SPEED_FAST_2): the
        // step's first frame of movement is in the frame it starts (event_object_movement.c 5649-5653), and the next begins on the tick after
        // the one before ends, so three steps from a stand cost exactly 3 x 16 and 3 x 6, and so do three more.
        assert_eq!((walk(&mut on_foot, 3).unwrap(), walk(&mut riding, 3).unwrap()), (3 * 16, 3 * 6));
        assert_eq!((walk(&mut on_foot, 3).unwrap(), walk(&mut riding, 3).unwrap()), (3 * 16, 3 * 6), "a tile is 16 ticks on foot and 6 on the bicycle");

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

        // A turn in place takes no wait on the bike and seven ticks on foot: counted until the step east begins, or is refused (a wall east
        // of the start ends the turn the same way: Game::last_collision).
        let turn_wait = |g: &mut Game| {
            g.facing = firered_native_prototype::SOUTH;
            let mut n = 0;
            g.tick(&world, Input { direction: Some(firered_native_prototype::EAST), ..Default::default() });
            while g.motion.is_none() && g.last_collision == firered_native_prototype::Collision::None && n < 20 {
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
        answer(&mut g, &world, &party, &data, &land, Ask::Bicycle, line);
        assert!(g.mount.is_none() && g.dialogue.is_none(), "the same use gets him off");
    }

    /// D-565, through the button's own states: a press goes through `Button` and `ask_of` to the answer the BAG's and the card's asks go through. It
    /// rides the first Pokemon that may carry him (and gets off again, whatever he rides: the BICYCLE too); where nobody may it says so; indoors it
    /// gives FireRed's line. The BICYCLE is the BAG's and SELECT's (`Ask::Bicycle`), the bicycle alone where no Pokemon may carry him.
    #[test]
    fn a_press_rides_a_pokemon_and_the_bicycle_is_the_bags() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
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
        // What a player's key does: the frames down, then up. However long, it is one RIDE.
        let press_of = |frames_down: usize| -> riding::Press {
            let mut b = riding::Button::default();
            (0..frames_down + 2).find_map(|f| b.update(f < frames_down, true)).expect("the button answers")
        };
        assert_eq!((press_of(8), press_of(45)), (riding::Press::Tap, riding::Press::Tap));
        let tap = press_of(8);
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
        // A press: the ARCANINE (the first that may), as the card's RIDE does; the same press gets off.
        let mut g = on_route();
        answer(&mut g, &world, &party, &data, &land, ask_of(tap), line.clone());
        assert_eq!(who(&g), Some((party[1].species, 1)));
        answer(&mut g, &world, &party, &data, &land, ask_of(tap), line.clone());
        assert!(g.mount.is_none() && g.dialogue.is_none(), "a press gets off again");
        // The BICYCLE (the BAG's and SELECT's ask) is always the bicycle itself, though the ARCANINE could carry him; used on a Pokemon it
        // switches him to the bicycle, used again it gets him off.
        answer(&mut g, &world, &party, &data, &land, Ask::Bicycle, line.clone());
        assert_eq!(who(&g), Some((Mount::BICYCLE, u8::MAX)), "the BICYCLE's use is the bicycle, never a Pokemon");
        answer(&mut g, &world, &party, &data, &land, ask_of(tap), line.clone());
        assert!(g.mount.is_none(), "the ride button gets him off the bicycle");
        answer(&mut g, &world, &party, &data, &land, ask_of(tap), line.clone());
        assert_eq!(who(&g), Some((party[1].species, 1)));
        answer(&mut g, &world, &party, &data, &land, Ask::Bicycle, line.clone());
        assert_eq!(who(&g), Some((Mount::BICYCLE, u8::MAX)), "used on a Pokemon it switches him to the bicycle");
        answer(&mut g, &world, &party, &data, &land, Ask::Bicycle, line.clone());
        assert!(g.mount.is_none(), "the same use gets him off");
        // Nobody may carry him: the press says so; the BICYCLE gives the bicycle.
        let pidgey = vec![party[0].clone()];
        let mut g = on_route();
        answer(&mut g, &world, &pidgey, &data, &land, ask_of(tap), line.clone());
        assert!(g.mount.is_none() && g.dialogue.as_ref().map(|d| d.1[0].as_str()) == Some(NO_MOUNT), "{:?}", g.dialogue);
        let mut g = on_route();
        answer(&mut g, &world, &pidgey, &data, &land, Ask::Bicycle, line.clone());
        assert_eq!(who(&g), Some((Mount::BICYCLE, u8::MAX)));
        // Indoors both are FireRed's line.
        for ask in [ask_of(tap), Ask::Bicycle] {
            let mut g = Game::new(&world, "viridian_center");
            answer(&mut g, &world, &party, &data, &land, ask, line.clone());
            assert!(g.mount.is_none() && g.dialogue.as_ref().map(|d| d.1[0].as_str()) == Some("OAK: RED! This isn't the time to use that!"));
        }
        // The hint's rule: a Pokemon of the party that could carry him somewhere, not fainted, not the bicycle.
        assert!(any_rideable(&data, &land, &party) && !any_rideable(&data, &land, &pidgey) && !any_rideable(&data, &land, &[]));
    }

    /// D-565: SELECT holds up to four items in the order they were registered; a fifth is refused and an item registered again comes off; the
    /// first coming off moves the rest up (FireRed's one field stays the first). With two to four the picker opens and the D-pad's up, right,
    /// down and left name them in that order; SELECT again or B puts it away; a direction with nothing on it chooses nothing.
    #[test]
    fn select_holds_four_items_and_the_dpad_picks_one_of_them() {
        let data = Data::source();
        let mut state = firered_native_prototype::core::State::new(&data, 1, 1);
        let (a, b, c, d, e) = (13, 14, 15, 16, 17);
        for id in [a, b, c, d] {
            assert!(state.toggle_registered(id));
        }
        assert_eq!(state.registered(), vec![a, b, c, d]);
        assert!(!state.toggle_registered(e), "a fifth is refused");
        assert_eq!(state.registered(), vec![a, b, c, d]);
        assert!(state.toggle_registered(a) && state.registered() == vec![b, c, d] && state.registered_item == b, "REGISTER on a registered item takes it off");
        state.drop_registered(c);
        assert_eq!(state.registered(), vec![b, d]);
        // The picker: right is the second item, left a place with nothing on it (two items).
        let mut picker = SelectPicker { items: state.registered(), open: true, just_closed: false };
        let press = |k: KeyCode| move |x: KeyCode| x == k;
        assert_eq!(picker_press(&mut picker, press(KeyCode::ArrowLeft)), None);
        assert!(picker.open, "a direction with nothing on it chooses nothing and the picker stays");
        assert_eq!(picker_press(&mut picker, press(KeyCode::ArrowRight)), Some(d));
        assert!(!picker.open && picker.blocks_field(), "choosing puts it away and the field waits a frame");
        for away in [KeyCode::KeyN, KeyCode::Escape, KeyCode::ShiftLeft] {
            let mut picker = SelectPicker { items: state.registered(), open: true, just_closed: false };
            assert_eq!(picker_press(&mut picker, press(away)), None);
            assert!(!picker.open);
        }
        assert_eq!(picker_press(&mut SelectPicker::default(), press(KeyCode::ArrowUp)), None, "closed, it reads nothing");
    }

    /// The Cycling Road (FieldUseFunc_Bike, item_use.c 254-266): with FLAG_SYS_ON_CYCLING_ROAD set, the BICYCLE (the BAG's use, a card's GET
    /// OFF, the ride button) does not get him off: gText_CantDismountBike, and he is still on it; off the road the same asks get him
    /// off as they always do.
    /// BUG-11adf03a: the bell rings when an ask puts him on the bicycle, and not for a Pokemon or for staying on.
    #[test]
    fn getting_on_the_bicycle_rings_its_bell() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut g = Game::new(&world, "route17");
        super::super::sound_device::take_asked_here();
        mount_by_ask(&mut g, Mount::bicycle());
        mount_by_ask(&mut g, Mount::bicycle());
        assert_eq!(super::super::sound_device::take_asked_here(), ["bike.bell"]);
    }

    #[test]
    fn on_the_cycling_road_the_rider_cannot_get_off() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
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
        for ask in [Ask::Bicycle, Ask::Ride] {
            let mut g = on_the_bike.clone();
            answer_on_road(&mut g, &world, &party, &data, &land, ask, line.clone(), true);
            assert!(g.mount.is_some(), "{ask:?}: still on the bicycle");
            assert_eq!(g.dialogue.as_ref().map(|d| d.1[0].as_str()), Some("You can't dismount your BIKE here."));
            let mut off = on_the_bike.clone();
            answer_on_road(&mut off, &world, &party, &data, &land, ask, line.clone(), false);
            assert!(off.mount.is_none() && off.dialogue.is_none(), "{ask:?}: off the road he gets off");
        }
    }

    /// Under a warp's black SELECT and the ride button do nothing, as FireRed's controls are locked until the fade in has ended
    /// (field_fadetransition.c); from the light's start they act (BUG-5e1a7c68).
    #[test]
    fn select_and_the_ride_button_wait_for_the_light_after_a_warp() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = Game::new(&world, "pallet");
        let field = field_screen::Field::new(0);
        game.screen_held = true;
        assert!(!field_keys_open(&field, &game), "in the black");
        game.screen_held = false;
        assert!(field_keys_open(&field, &game), "as the light begins");
    }

    /// The Cycling Road, as Let's Go has it (owner 12-22: ride your Pokemon there, never walk): the ride button, a card's RIDE and the
    /// BICYCLE change one mount for the other with no moment on foot; asks that would only get him off are still refused.
    #[test]
    fn on_the_cycling_road_one_mount_changes_for_the_other() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let data = Data::source();
        let line = bag_screen::cant_use_line("RED");
        let mut made: HashMap<String, models::Model> = HashMap::new();
        made.insert("red".into(), models::model_from_entry(&serde_json::json!({"key": "red", "file": "models/red/red.glb"})));
        made.insert("arcanine".into(), models::model_from_entry(&serde_json::json!({"key": "k", "file": "models/k/k.glb", "dex": 59, "rideable": true, "ride_speed": 8.0, "ride_scale": 1.0})));
        made.insert("thing_bicycle".into(), models::model_from_entry(&serde_json::json!(
            {"key": "thing_bicycle", "file": "models/thing_bicycle/thing_bicycle.glb", "bicycle": true, "rideable": true, "ride_speed": 8.9, "ride_scale": 1.0})));
        let land = |dex: u16| models::land_mount_in(&made, dex).map(|r| r.speed);
        let party = vec![member(&data, "SPECIES_PIDGEY", 7, 20), member(&data, "SPECIES_ARCANINE", 0xBEEF, 30)];
        let arcanine = may_ride(&Game::new(&world, "route17"), &world, &data, &land, &party[1], 1).unwrap();
        let ask_on_road = |from: Mount, ask: Ask| {
            let mut g = Game::new(&world, "route17");
            g.mount = Some(from);
            answer_on_road(&mut g, &world, &party, &data, &land, ask, line.clone(), true);
            (g.mount, g.dialogue.map(|d| d.1[0].clone()))
        };
        // From the BICYCLE to the Pokemon (the ride button, the card's RIDE).
        for ask in [Ask::Ride, Ask::Slot(1)] {
            assert_eq!(ask_on_road(Mount::bicycle(), ask), (Some(arcanine), None), "{ask:?} from the bicycle");
        }
        // From the Pokemon to the BICYCLE (the ride button, the BICYCLE).
        for ask in [Ask::Ride, Ask::Bicycle] {
            assert_eq!(ask_on_road(arcanine, ask), (Some(Mount::bicycle()), None), "{ask:?} from the Pokemon");
        }
        // Getting off altogether is refused on both, with FireRed's line; so is a card that cannot carry him.
        let refused = Some(firered_native_prototype::riding::CANT_DISMOUNT.to_string());
        assert_eq!(ask_on_road(Mount::bicycle(), Ask::Bicycle), (Some(Mount::bicycle()), refused.clone()));
        assert_eq!(ask_on_road(arcanine, Ask::Slot(1)), (Some(arcanine), refused.clone()));
        assert_eq!(ask_on_road(arcanine, Ask::Slot(0)), (Some(arcanine), refused));
    }

    /// A ride that ends by itself on the Cycling Road (the Pokemon fainted or was moved in the party, a save whose Pokemon is gone, a
    /// landing from the water) leaves him on the BICYCLE, never walking; off the road, and without a made bicycle, on foot as before.
    #[test]
    fn nobody_walks_on_the_cycling_road() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut made: HashMap<String, models::Model> = HashMap::new();
        made.insert("red".into(), models::model_from_entry(&serde_json::json!({"key": "red", "file": "models/red/red.glb"})));
        let mut none: HashMap<String, models::Model> = HashMap::new();
        none.insert("red".into(), models::model_from_entry(&serde_json::json!({"key": "red", "file": "models/red/red.glb"})));
        made.insert("thing_bicycle".into(), models::model_from_entry(&serde_json::json!(
            {"key": "thing_bicycle", "file": "models/thing_bicycle/thing_bicycle.glb", "bicycle": true, "rideable": true, "ride_speed": 8.9, "ride_scale": 1.0})));
        let land = |dex: u16| models::land_mount_in(&made, dex).map(|r| r.speed);
        let lacking = |dex: u16| models::land_mount_in(&none, dex).map(|r| r.speed);
        let walker = Game::new(&world, "route17");
        assert_eq!(never_on_foot(&walker, &world, &land, true), Some(Mount::bicycle()));
        assert_eq!(never_on_foot(&walker, &world, &land, false), None, "off the road");
        assert_eq!(never_on_foot(&walker, &world, &lacking, true), None, "no bicycle model, no invisible ride");
        let mut held = walker.clone();
        held.script_locked = true;
        assert_eq!(never_on_foot(&held, &world, &land, true), None, "a script has him");
        let indoors = Game::new(&world, "viridian_center");
        assert_eq!(never_on_foot(&indoors, &world, &land, true), None, "no riding indoors");
    }

    /// RD-7: with no Pokemon he may ride, the BICYCLE puts him on the bicycle itself where the player's import made Let's Go's
    /// (the manifest's `bicycle` model with its riding motions), at FireRed's bicycle speed, the same use gets him off, he stays on
    /// it whatever the party does, and it asks the same of the map; a player whose import lacks it gets FireRed's refusal line.
    #[test]
    fn the_bicycle_alone_carries_red_where_the_import_made_it() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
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

    /// The owner's find (0.17.3, LT): the SELECT line names the button the player holds, never the word SELECT: View on a controller (Create on a
    /// PlayStation one), N on the keyboard.
    #[test]
    fn the_select_line_names_the_button_of_the_device_in_use() {
        let keyboard = super::super::gamepad::Pad::default();
        assert_eq!(select_name(&keyboard), "N");
        let mut pad = super::super::gamepad::Pad::default();
        pad.active = true;
        pad.connected = true;
        assert_eq!(select_name(&pad), "View");
        pad.style = super::super::gamepad::Style::PlayStation;
        assert_eq!(select_name(&pad), "Create");
        for button in ["N", "View", "Create"] {
            let line = nothing_registered(button);
            assert_eq!(line, format!("An item in the BAG can be registered to {button} for easy use."));
            assert!(!line.contains("SELECT"), "{line}");
        }
    }
}
