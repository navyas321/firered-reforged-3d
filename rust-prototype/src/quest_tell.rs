//! The game's side of telling the quest log an event (slice 6c, part 2): the gates the story puts on an event (`quest_log_events::is_told`) and the hook that records it
//! where the player stands. The places that tell: a shop's door (`shop_closed`); the battle's end and an item's use follow the same `tell`.
use super::persistence::Session;
use firered_native_prototype::quest_log::ev;
use firered_native_prototype::quest_log_events::{champion, defeated_trainer, is_told, Progress};
use firered_native_prototype::quest_log_hook::Observed;
use firered_native_prototype::quest_log_mapsec;
use firered_native_prototype::shops::Shop;
use fr3d_app_base::Simulation;

/// FLAG_SYS_GAME_CLEAR and FLAG_SYS_CAN_LINK_WITH_RS (SYS_FLAGS 0x800 + 0x2C and + 0x44).
const FLAG_GAME_CLEAR: u16 = 0x82C;
const FLAG_CAN_LINK_WITH_RS: u16 = 0x844;

/// How far the story has gone, as the gates read it.
pub(super) fn progress(session: &Session) -> Progress {
    Progress { game_clear: session.state.events.flag_get(FLAG_GAME_CLEAR), can_link_with_rs: session.state.events.flag_get(FLAG_CAN_LINK_WITH_RS) }
}

/// The byte of the map section the player stands in (the table's own; 0xFF when the map has none).
pub(super) fn map_sec(s: &Simulation) -> u8 {
    quest_log_mapsec::id_of(&s.world.map(&s.game.map).region_section).unwrap_or(0xFF)
}

/// SetQuestLogEvent: the event is told if the story's gates let it through, and recorded in the scene it begins or joins. Returns whether it was recorded. Any event but a
/// wild battle's closes the open wild record, so the next wild battle starts a new one.
pub(super) fn tell_observed(session: &mut Session, o: &Observed, id: u16, payload: &[u16], story_trainer: bool, wild_species: Option<u16>) -> bool {
    if id != ev::DEPARTED {
        session.departure.swallow = false;
    }
    if firered_native_prototype::quest_log_uses::disabled_location(&o.map) {
        return false;
    }
    let told_now = match session.quest.recording() {
        true => firered_native_prototype::quest_log_events::is_told_in_scene(id, wild_species),
        false => is_told(id, progress(session), story_trainer, wild_species),
    };
    if session.recap.active() || !told_now {
        return false;
    }
    let Session { quest, state, .. } = session;
    let told = quest.tell(&mut state.quest_log, id, payload, o);
    if told && firered_native_prototype::quest_log_uses::hides_next_departure(id, payload) {
        session.departure.swallow = true;
    }
    if told && id != ev::DEPARTED {
        session.departure.other_event();
    }
    if told && id != ev::DEFEATED_WILD_MON {
        session.wild_run = Default::default();
    }
    told
}

/// The same, where the player stands now.
pub(super) fn tell(session: &mut Session, s: &Simulation, id: u16, payload: &[u16], story_trainer: bool, wild_species: Option<u16>) -> bool {
    let observed = super::quest_observed(s);
    tell_observed(session, &observed, id, payload, story_trainer, wild_species)
}

/// A wild battle ended in the player's favour (RecordEvent_DefeatedWildMon): the Pokemon `foe` was defeated or, when `caught`, caught. The run so far is one record
/// rewritten in place.
pub(super) fn wild_over(session: &mut Session, o: &Observed, map_sec: u8, foe: u16, caught: bool) -> bool {
    let mut run = session.wild_run;
    if caught {
        run.add(0, foe, map_sec);
    } else {
        run.add(foe, 0, map_sec);
    }
    let told = tell_observed(session, o, ev::DEFEATED_WILD_MON, &run.words(), false, Some(foe));
    if told {
        session.wild_run = run;
    }
    told
}

/// A party member's hit points as the eighths the quest log keeps (0 only for a fainted one).
pub(super) fn hp_fraction(hp: u16, max: u16) -> u8 {
    if max == 0 || hp == 0 {
        return 0;
    }
    u8::try_from((u32::from(hp) * 8 / u32::from(max)).clamp(1, 8)).unwrap_or(8)
}

/// A trainer was defeated: by the trainer's class a gym leader (30), an Elite Four member (32), the Champion (33) or any other trainer (34), each with its own words.
/// A rival, the Champion and a boss are told whatever the story.
pub(super) fn trainer_won(session: &mut Session, o: &Observed, map_sec: u8, class: &str, foe: u16, mine: u16, trainer: u16, hp: u8) -> bool {
    let story = class.starts_with("RIVAL") || class == "CHAMPION" || class == "BOSS";
    let id = match class {
        "LEADER" => ev::DEFEATED_GYM_LEADER,
        "ELITE FOUR" => ev::DEFEATED_E4_MEMBER,
        "CHAMPION" => ev::DEFEATED_CHAMPION,
        _ => ev::DEFEATED_TRAINER,
    };
    if id == ev::DEFEATED_CHAMPION {
        tell_observed(session, o, id, &champion(foe, mine, hp), story, None)
    } else {
        tell_observed(session, o, id, &defeated_trainer(foe, mine, trainer, map_sec, hp), story, None)
    }
}

/// The item uses the screens queued (`State::quest_events`, RecordEvent_UsedItem) are told, in order, where the player stands; the queue is emptied whatever the gates
/// say. Returns how many were recorded.
pub(super) fn told_items(session: &mut Session, o: &Observed, section: u8) -> usize {
    let queued = std::mem::take(&mut session.state.quest_events);
    queued
        .iter()
        .filter(|(id, payload)| firered_native_prototype::quest_log_uses::with_section(*id, payload, &o.map, section).is_some_and(|words| tell_observed(session, o, *id, &words, false, None)))
        .count()
}

/// The map the frame ended in is not the one before (the field's frame): the building left is marked, and when the player now stands on its street the departure is
/// the one word to tell (QuestLog_CheckDepartingIndoorsMap, QuestLog_TryRecordDepartedLocation). `section_of` gives a map's section byte.
pub(super) fn map_moved_word(session: &mut Session, section_of: impl Fn(&str) -> u8, o: &Observed) -> Option<u16> {
    if std::mem::take(&mut session.state.quest_warped) {
        session.departure.location = 0;
        session.departure.departed = false;
        session.last_map = o.map.clone();
        return None;
    }
    if session.last_map.is_empty() || session.last_map == o.map {
        session.last_map = o.map.clone();
        return None;
    }
    let from = std::mem::replace(&mut session.last_map, o.map.clone());
    session.departure.leave(&from);
    session.departure.arrive(&o.map, i32::from(o.x), i32::from(o.y), section_of)
}

/// The same, told: where the player stands now.
pub(super) fn map_moved(session: &mut Session, section_of: impl Fn(&str) -> u8, o: &Observed) -> bool {
    match map_moved_word(session, section_of, o) {
        Some(word) => tell_observed(session, o, ev::DEPARTED, &[word], false, None),
        None => false,
    }
}

/// A mart's door closes: what the visit bought and sold is told, in that order.
pub(super) fn shop_closed(session: &mut Session, s: &Simulation, shop: &Shop) {
    for (id, payload) in shop.quest_events(map_sec(s)) {
        tell(session, s, id, &payload, false, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        Session::new_game(Default::default(), &mut game, &world)
    }

    fn cleared(session: &mut Session) {
        session.state.events.flag_set(FLAG_GAME_CLEAR);
        session.state.events.flag_set(FLAG_CAN_LINK_WITH_RS);
    }

    /// Wild battles are told once the game is cleared, as one record whose counts grow; any other event closes it; a legend met on the way is never told.
    #[test]
    fn wild_battles_are_one_growing_record_and_another_event_closes_it() {
        let mut s = session();
        let o = Observed::default();
        assert!(!wild_over(&mut s, &o, 0x58, 16, false), "before the game is cleared a wild battle is not told");
        assert_eq!(s.wild_run.words()[2], 0, "and it leaves the run alone");
        cleared(&mut s);
        assert!(wild_over(&mut s, &o, 0x58, 16, false));
        assert!(wild_over(&mut s, &o, 0x59, 19, false));
        assert!(wild_over(&mut s, &o, 0x59, 25, true));
        assert_eq!(s.wild_run.words(), [19, 25, 2 | (1 << 8), 0x59]);
        assert!(!wild_over(&mut s, &o, 0x59, 143, false), "Snorlax is a special encounter");
        assert_eq!(s.wild_run.words()[2] & 0xFF, 2);
        assert!(trainer_won(&mut s, &o, 0x59, "BUG CATCHER", 13, 4, 102, 8));
        assert_eq!(s.wild_run.words(), [0, 0, 0, 0], "a trainer's record closes the wild one");
        assert!(wild_over(&mut s, &o, 0x59, 16, false));
        assert_eq!(s.wild_run.words()[2], 1, "the next wild battle starts a new record");
    }

    /// A trainer is told by its class; before the game is cleared only the story's own (a rival, the Champion, a boss) are.
    #[test]
    fn a_trainer_is_told_by_its_class_and_only_the_story_ones_before_the_game_is_cleared() {
        let mut s = session();
        let o = Observed::default();
        assert!(!trainer_won(&mut s, &o, 0x59, "BUG CATCHER", 13, 4, 102, 8));
                assert!(trainer_won(&mut s, &o, 0x59, "RIVAL EARLY", 7, 4, 326, 5), "a rival is told whatever the story");
        cleared(&mut s);
        assert!(trainer_won(&mut s, &o, 0x59, "BUG CATCHER", 13, 4, 102, 8));
        assert!(trainer_won(&mut s, &o, 0x59, "CHAMPION", 9, 4, 0, 3));
    }

    #[test]
    fn leaving_a_building_for_its_street_is_one_departure_word() {
        let mut s = session();
        let sec = |m: &str| u8::try_from(m.len()).unwrap();
        let at = |map: &str| Observed { map: map.to_string(), ..Default::default() };
        assert_eq!(map_moved_word(&mut s, sec, &at("pewter_gym")), None, "the first frame only learns where the player is");
        assert_eq!(map_moved_word(&mut s, sec, &at("pewter_gym")), None);
        assert_eq!(map_moved_word(&mut s, sec, &at("pewter")), Some(u16::from(sec("pewter_gym")) | (8 << 8)));
        assert_eq!(map_moved_word(&mut s, sec, &at("route3")), None, "told once");
    }

    #[test]
    fn nothing_is_told_from_an_elevator() {
        let mut s = session();
        let at = |map: &str| Observed { map: map.to_string(), ..Default::default() };
        assert!(!tell_observed(&mut s, &at("silph_co_elevator"), ev::ARRIVED, &[0x58], false, None));
        assert!(tell_observed(&mut s, &at("pewter"), ev::ARRIVED, &[0x58], false, None), "the same event outside is told");
    }

    #[test]
    fn an_event_in_a_silent_place_still_ends_the_wait_for_the_departure() {
        let mut s = session();
        s.departure.swallow = true;
        let o = Observed { map: "silph_co_elevator".to_string(), ..Default::default() };
        assert!(!tell_observed(&mut s, &o, ev::ARRIVED, &[0x58], false, None));
        assert!(!s.departure.swallow);
    }

    /// A map's section byte, as the game's frame reads it (main.rs).
    fn sec(map: &str) -> u8 {
        static WORLD: std::sync::OnceLock<firered_native_prototype::World> = std::sync::OnceLock::new();
        let world = WORLD.get_or_init(|| firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap());
        quest_log_mapsec::id_of(&world.map(map).region_section).unwrap_or(0xFF)
    }

    fn walk(s: &mut Session, maps: &[&str]) -> Vec<Option<u16>> {
        maps.iter().map(|m| map_moved_word(s, sec, &Observed { map: m.to_string(), x: 15, y: 26, ..Default::default() })).collect()
    }

    #[test]
    fn a_save_continued_in_a_center_says_nothing_on_leaving_it() {
        let mut s = session();
        assert_eq!(walk(&mut s, &["viridian_center", "viridian"]), vec![None, None]);
    }

    #[test]
    fn a_save_continued_in_a_cave_says_it_was_left() {
        let mut s = session();
        let got = walk(&mut s, &["rock_tunnel_1f", "route10"]);
        assert!(got[0].is_none() && got[1].is_some(), "{got:?}");
    }

    #[test]
    fn after_the_credits_leaving_home_says_home() {
        let mut s = session();
        let got = walk(&mut s, &["home", "pallet"]);
        assert!(got[0].is_none() && got[1].is_some(), "{got:?}");
    }

    #[test]
    fn a_lost_battle_in_a_cave_forgets_the_cave() {
        let mut s = session();
        walk(&mut s, &["route10", "rock_tunnel_1f"]);
        s.state.quest_warped = true;
        assert_eq!(walk(&mut s, &["viridian_center", "viridian", "route10"]), vec![None, None, None]);
    }

    #[test]
    fn hit_points_are_kept_in_eighths_and_only_a_fainted_one_is_zero() {
        assert_eq!(hp_fraction(0, 40), 0);
        assert_eq!(hp_fraction(1, 40), 1);
        assert_eq!(hp_fraction(20, 40), 4);
        assert_eq!(hp_fraction(40, 40), 8);
        assert_eq!(hp_fraction(5, 0), 0);
    }
    /// An item used on a Pokemon is queued by the screens and told at the next frame of the field: not before the story lets item uses in, and never twice.
    #[test]
    fn queued_item_uses_are_told_in_order_and_the_queue_is_emptied() {
        let mut s = session();
        let o = Observed::default();
        s.state.quest_events.push((ev::USED_ITEM, vec![13, 4, 0xFFFF]));
        assert_eq!(told_items(&mut s, &o, 1), 0, "before the game links up with Ruby and Sapphire no item use is told");
        assert!(s.state.quest_events.is_empty(), "and the queue is emptied all the same");
        cleared(&mut s);
        s.state.quest_events.push((ev::USED_ITEM, vec![13, 4, 0xFFFF]));
        s.state.quest_events.push((ev::USED_ITEM, vec![14, 7, 0xFFFF]));
        assert_eq!(told_items(&mut s, &o, 1), 2);
        assert!(s.state.quest_events.is_empty());
    }
}
