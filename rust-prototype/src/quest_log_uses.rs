//! What the player's own doings tell the quest log (slice 6c, part 3): a bag item used where no Pokemon is chosen (item_use.c), a held item given, taken or swapped
//! (party_menu.c), an item stored in or withdrawn from the PC, and leaving a building for the street (field_specials.c, QuestLog_CheckDepartingIndoorsMap and
//! QuestLog_TryRecordDepartedLocation). Pure: the screens call these and hand the result to the recorder.
use crate::quest_log::ev;
use crate::quest_log_events::used_item;

pub const ITEM_ESCAPE_ROPE: u16 = 85;
const ITEM_TOWN_MAP: u16 = 361;
/// item.c AddBagItem's list: the Parcel, POKe FLUTE, SECRET KEY, BIKE VOUCHER, GOLD TEETH, OLD AMBER, CARD KEY, LIFT KEY, both FOSSILS, SILPH SCOPE, BICYCLE, TOWN MAP,
/// VS SEEKER, TEACHY TV, RAINBOW PASS, TEA, POWDER JAR, RUBY, SAPPHIRE.
const STORY_ITEMS: [u16; 20] = [349, 350, 351, 352, 353, 354, 355, 356, 357, 358, 359, 360, ITEM_TOWN_MAP, 362, 366, 368, 369, 372, 373, 374];
const BAG_USES: [u16; 11] = [
    260, // coin case
    372, // powder jar
    350, // poke flute (when it woke someone: the caller says)
    366, // teachy tv
    86,  // repel
    83,  // super repel
    84,  // max repel
    42,  // black flute
    43,  // white flute
    363, // fame checker
    ITEM_ESCAPE_ROPE,
];

/// The words of the used-item event a bag item tells when it is used without choosing a Pokemon (RecordEvent_UsedItem): the escape rope carries the map section the
/// player left from. None for an item that tells nothing (a rod, the itemfinder, the bicycle, the town map, the VS Seeker).
pub fn bag_use(item: u16, section: u8) -> Option<(u16, [u16; 3])> {
    if !BAG_USES.contains(&item) {
        return None;
    }
    let param = (item == ITEM_ESCAPE_ROPE).then_some(u16::from(section));
    Some((ev::USED_ITEM, used_item(item, None, param)))
}

/// A bag use that tells, queued for the field's next frame (`State::quest_events`): nothing is queued for an item that tells nothing.
pub fn queue_bag_use(events: &mut Vec<(u16, Vec<u16>)>, item: u16, section: u8) {
    if let Some((id, words)) = bag_use(item, section) {
        events.push((id, words.to_vec()));
    }
}

/// The party's order was switched from its card (party_menu.c SetSwitchedPartyOrderQuestLogEvent).
pub fn party_order(first: u16, second: u16) -> (u16, Vec<u16>) {
    (ev::SWITCHED_PARTY_ORDER, vec![first, second])
}

/// A Pokemon put somewhere in the PC (pokemon_storage_system_tasks.c, SetPCUsedQuestLogEvent's table). A place is a box's number, or None for the party; `moved` is the
/// species in hand, `there` the one it changes places with. None where FireRed tells nothing: a change of places inside the party.
pub fn box_event(from: Option<u8>, to: Option<u8>, moved: u16, there: Option<u16>) -> Option<(u16, Vec<u16>)> {
    if moved == 0 {
        return None;
    }
    let two = |a: u8, b: u8| u16::from(a) | (u16::from(b) << 8);
    Some(match (from, to, there) {
        (None, None, _) => return None,
        (None, Some(b), None) => (ev::DEPOSITED_MON_PC, vec![moved, u16::from(b)]),
        (Some(b), None, None) => (ev::WITHDREW_MON_PC, vec![moved, u16::from(b)]),
        (Some(a), Some(b), None) if a == b => (ev::MOVED_MON_WITHIN_BOX, vec![moved, u16::from(a)]),
        (Some(a), Some(b), None) => (ev::MOVED_MON_BETWEEN_BOXES, vec![moved, two(a, b)]),
        (Some(a), Some(b), Some(other)) if a == b => (ev::SWITCHED_MONS_WITHIN_BOX, vec![other, moved, u16::from(a)]),
        (Some(a), Some(b), Some(other)) => (ev::SWITCHED_MONS_BETWEEN_BOXES, vec![moved, other, two(a, b)]),
        (Some(b), None, Some(other)) => (ev::SWITCHED_PARTY_MON_FOR_PC_MON, vec![moved, other, u16::from(b)]),
        (None, Some(b), Some(other)) => (ev::SWITCHED_PARTY_MON_FOR_PC_MON, vec![other, moved, u16::from(b)]),
    })
}

/// The key item FireRed tells when it first comes to hand (item.c AddBagItem); the map section is filled where it is told (`with_section`).
pub fn story_item(item: u16) -> Option<(u16, Vec<u16>)> {
    STORY_ITEMS.contains(&item).then(|| (ev::OBTAINED_STORY_ITEM, vec![item, 0]))
}

/// A field move used from the card (party_menu.c SetUsedFieldMoveQuestLogEvent): `k` is its number in `field_move::FIELD_MOVES`, `section` the map section it goes to
/// (FLY's and TELEPORT's; DIG's is filled where it is told).
pub fn field_move(species: u16, k: usize, section: Option<u8>) -> (u16, Vec<u16>) {
    (ev::USED_FIELD_MOVE, vec![species, k as u16 | (u16::from(section.unwrap_or(0xFF)) << 8)])
}

/// The words of a queued event, with the map section of where the player stands for those that carry it. None: not told here (the TOWN MAP outside the rival's house).
pub fn with_section(id: u16, words: &[u16], map: &str, section: u8) -> Option<Vec<u16>> {
    let mut words = words.to_vec();
    if id == ev::OBTAINED_STORY_ITEM {
        if words.first() == Some(&ITEM_TOWN_MAP) && map != "rival_home" {
            return None;
        }
        words.resize(2, 0);
        words[1] = u16::from(section);
    } else if id == ev::USED_FIELD_MOVE && words.get(1).is_some_and(|w| usize::from(w & 0xFF) == crate::field_move::DIG) {
        words[1] = (words[1] & 0xFF) | (u16::from(section) << 8);
    } else if id == ev::ARRIVED {
        words.resize(1, 0);
        words[0] = u16::from(section);
    }
    Some(words)
}

/// A held item moved between the bag, the party and the PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// Given to a Pokemon from the party menu, the bag, or the PC's item list.
    GaveFromParty,
    GaveFromBag,
    GaveFromPc,
    Took,
}

/// A held item given or taken: the item and the Pokemon's species.
pub fn held_item(kind: Held, item: u16, species: u16) -> (u16, [u16; 2]) {
    let id = match kind {
        Held::GaveFromParty => ev::GAVE_HELD_ITEM,
        Held::GaveFromBag => ev::GAVE_HELD_ITEM_BAG,
        Held::GaveFromPc => ev::GAVE_HELD_ITEM_PC,
        Held::Took => ev::TOOK_HELD_ITEM,
    };
    (id, [item, species])
}

/// A held item swapped for another (the PC's list when `from_pc`): the one taken, the one given, the species.
pub fn swapped_item(from_pc: bool, taken: u16, given: u16, species: u16) -> (u16, [u16; 3]) {
    (if from_pc { ev::SWAPPED_HELD_ITEM_PC } else { ev::SWAPPED_HELD_ITEM }, [taken, given, species])
}

/// An item stored in the PC, or withdrawn from it.
pub fn pc_item(stored: bool, item: u16) -> (u16, [u16; 1]) {
    (if stored { ev::DEPOSITED_ITEM_PC } else { ev::WITHDREW_ITEM_PC }, [item])
}

/// QL_LOCATION_*: the building a player leaves (our map) and the street map the departure is told on, in the game's own order.
pub const LOCATIONS: [(&str, &str); 51] = [
    ("home", "pallet"),
    ("lab", "pallet"),
    ("viridian_gym", "viridian"),
    ("route22_gate_north", "route22"),
    ("route22_gate_north", "route23"),
    ("viridian_forest", "route2_gate_south"),
    ("viridian_forest", "route2_gate_north"),
    ("pewter_museum", "pewter"),
    ("pewter_gym", "pewter"),
    ("mt_moon_1f", "route4"),
    ("mt_moon_b1f", "route4"),
    ("cerulean_gym", "cerulean"),
    ("cerulean_bike_shop", "cerulean"),
    ("route25_sea_cottage", "route25"),
    ("route5_daycare", "route5"),
    ("underground_path_north_entrance", "route5"),
    ("underground_path_south_entrance", "route6"),
    ("vermilion_fan_club", "vermilion"),
    ("vermilion_gym", "vermilion"),
    ("ssanne_1f_corridor", "vermilion"),
    ("digletts_cave_north_entrance", "route2"),
    ("digletts_cave_south_entrance", "route11"),
    ("rock_tunnel_1f", "route10"),
    ("rock_tunnel_1f", "route10"),
    ("power_plant", "route10"),
    ("pokemon_tower_1f", "lavender"),
    ("lavender_volunteer_house", "lavender"),
    ("lavender_house2", "lavender"),
    ("underground_path_east_entrance", "route8"),
    ("underground_path_west_entrance", "route7"),
    ("celadon_dept_store_1f", "celadon"),
    ("celadon_condo_1f", "celadon"),
    ("celadon_game_corner", "celadon"),
    ("celadon_gym", "celadon"),
    ("celadon_restaurant", "celadon"),
    ("rocket_hideout_b1f", "celadon_game_corner"),
    ("safari_zone_center", "safari_zone_entrance"),
    ("fuchsia_gym", "fuchsia"),
    ("safari_wardens_house", "fuchsia"),
    ("saffron_dojo", "saffron"),
    ("saffron_gym", "saffron"),
    ("silph_co_1f", "saffron"),
    ("seafoam_islands_1f", "route20"),
    ("seafoam_islands_1f", "route20"),
    ("pokemon_mansion_1f", "cinnabar_island"),
    ("cinnabar_gym", "cinnabar_island"),
    ("cinnabar_lab_entrance", "cinnabar_island"),
    ("victory_road_1f", "route23"),
    ("victory_road_2f", "route23"),
    ("indigo_center", "indigo_plateau"),
    ("cerulean_cave_1f", "cerulean"),
];

const VIRIDIAN_FOREST_1: u8 = 5;
const LEAGUE_GATE_1: u8 = 3;
const ROCK_TUNNEL_1: u8 = 22;
const SEAFOAM_1: u8 = 42;
const GAME_CORNER: u8 = 32;
const ROCKET_HIDEOUT: u8 = 35;
pub const SAFARI_ZONE: u8 = 36;

/// What the game keeps between leaving a building and standing outside: VAR_QL_ENTRANCE and FLAG_SYS_QL_DEPARTED.
/// InQuestLogDisabledLocation: Trainer Tower (not the island outside it), the Trainer Fan Club, the e-Reader house and the elevators.
pub fn disabled_location(map: &str) -> bool {
    map.starts_with("trainer_tower_")
        || matches!(map, "saffron_fan_club" | "seven_island_house_room1" | "seven_island_house_room2" | "rocket_hideout_elevator" | "silph_co_elevator" | "celadon_dept_store_elevator")
}

/// The events that switch recording off until the next departure: an Escape Rope (RecordEvent_UsedItem), and Teleport (7) or Dig (8) (RecordEvent_UsedFieldMove).
pub fn hides_next_departure(id: u16, payload: &[u16]) -> bool {
    (id == ev::USED_ITEM && payload.first() == Some(&ITEM_ESCAPE_ROPE)) || (id == ev::USED_FIELD_MOVE && payload.get(1).is_some_and(|w| matches!(w & 0xFF, 7 | 8)))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Departure {
    pub location: u8,
    pub departed: bool,
    /// sLastDepartedLocation: the place told last, while no other event came after it.
    pub last: Option<u8>,
    /// sPlayedTheSlots.
    pub played_slots: bool,
    /// The next departure is swallowed (an Escape Rope, Teleport or Dig was the last event told).
    pub swallow: bool,
}

impl Departure {
    /// The player stands in map `inside` (QuestLog_CheckDepartingIndoorsMap): when it is one of the listed buildings it becomes the place left, except that the Game Corner
    /// does not replace the Rocket Hideout under it.
    pub fn leave(&mut self, inside: &str) {
        let Some(i) = LOCATIONS.iter().position(|(a, _)| *a == inside) else { return };
        let i = i as u8;
        if self.location != ROCKET_HIDEOUT || i != GAME_CORNER {
            self.location = i;
            self.departed = true;
        }
    }

    /// The player stands in map `now` at (`x`, `y`) (QuestLog_TryRecordDepartedLocation): when the street is the one the place left opens on, the departure is told as
    /// the map section of the building (`section_of` gives a map's section byte) and the place's number (the second door where the game keeps two). The one word is the
    /// section in its low byte and the place in its high byte.
    /// Any other event told: the next departure from the same place counts again.
    pub fn other_event(&mut self) {
        self.last = None;
    }

    /// ShouldRegisterEvent_DepartedGameCorner, then ShouldRegisterEvent_HandleDeparted.
    fn registers(&mut self, place: u8) -> bool {
        if std::mem::take(&mut self.swallow) {
            return false;
        }
        if place == GAME_CORNER && !self.played_slots {
            return false;
        }
        self.played_slots = false;
        self.last.replace(place) != Some(place)
    }

    /// The departure to tell where the player now stands, if the gates let it through.
    pub fn arrive(&mut self, now: &str, x: i32, y: i32, section_of: impl Fn(&str) -> u8) -> Option<u16> {
        self.word(now, x, y, section_of).filter(|w| self.registers((w >> 8) as u8))
    }

    fn word(&mut self, now: &str, x: i32, y: i32, section_of: impl Fn(&str) -> u8) -> Option<u16> {
        if !self.departed {
            return None;
        }
        let at = self.location;
        let (inside, outside) = LOCATIONS[usize::from(at)];
        let told = |sec: u8, place: u8| Some(u16::from(sec) | (u16::from(place) << 8));
        if at == VIRIDIAN_FOREST_1 && (now == "route2_gate_south" || now == "route2_gate_north") {
            self.departed = false;
            return told(section_of("route2"), if now == "route2_gate_south" { at } else { at + 1 });
        }
        if at == LEAGUE_GATE_1 && (now == "route22" || now == "route23") {
            self.departed = false;
            return told(section_of(inside), if now == "route22" { at } else { at + 1 });
        }
        if now != outside {
            return None;
        }
        let mut place = at;
        if (at == ROCK_TUNNEL_1 && (x, y) != (15, 26)) || (at == SEAFOAM_1 && (x, y) != (67, 15)) {
            place += 1;
        }
        let word = told(section_of(inside), place);
        self.departed = false;
        if at == ROCKET_HIDEOUT {
            self.location = GAME_CORNER;
            self.departed = true;
        }
        word
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sec(map: &str) -> u8 {
        u8::try_from(map.len()).unwrap() // a stand-in section that differs per map
    }

    #[test]
    fn a_switch_of_the_partys_order_and_what_the_pc_does_with_a_pokemon_are_told_as_fire_red_words_them() {
        assert_eq!(party_order(1, 4), (ev::SWITCHED_PARTY_ORDER, vec![1, 4]));
        // deposited, withdrawn, moved within a box and to another
        assert_eq!(box_event(None, Some(2), 1, None), Some((ev::DEPOSITED_MON_PC, vec![1, 2])));
        assert_eq!(box_event(Some(3), None, 1, None), Some((ev::WITHDREW_MON_PC, vec![1, 3])));
        assert_eq!(box_event(Some(1), Some(1), 16, None), Some((ev::MOVED_MON_WITHIN_BOX, vec![16, 1])));
        assert_eq!(box_event(Some(1), Some(2), 16, None), Some((ev::MOVED_MON_BETWEEN_BOXES, vec![16, 1 | (2 << 8)])));
        // changes of places: the one in the box is named first
        assert_eq!(box_event(Some(1), Some(1), 1, Some(4)), Some((ev::SWITCHED_MONS_WITHIN_BOX, vec![4, 1, 1])));
        assert_eq!(box_event(Some(1), Some(2), 1, Some(4)), Some((ev::SWITCHED_MONS_BETWEEN_BOXES, vec![1, 4, 1 | (2 << 8)])));
        assert_eq!(box_event(Some(6), None, 1, Some(4)), Some((ev::SWITCHED_PARTY_MON_FOR_PC_MON, vec![1, 4, 6])));
        assert_eq!(box_event(None, Some(6), 1, Some(4)), Some((ev::SWITCHED_PARTY_MON_FOR_PC_MON, vec![4, 1, 6])));
        assert_eq!(box_event(None, None, 1, Some(4)), None);
        assert_eq!(box_event(Some(1), Some(1), 0, None), None, "nothing in hand");
    }

    #[test]
    fn a_field_move_is_told_with_the_pokemon_the_move_and_where_it_leads() {
        assert_eq!(field_move(25, 1, None), (ev::USED_FIELD_MOVE, vec![25, 0xFF01]));
        assert_eq!(field_move(16, 7, Some(3)), (ev::USED_FIELD_MOVE, vec![16, 0x0307]));
        // DIG leads out of where he stands
        assert_eq!(with_section(ev::USED_FIELD_MOVE, &[50, 0xFF08], "diglett_cave", 9), Some(vec![50, 0x0908]));
        assert_eq!(with_section(ev::USED_FIELD_MOVE, &[50, 0xFF01], "viridian", 1), Some(vec![50, 0xFF01]));
    }

    #[test]
    fn a_story_item_and_a_first_arrival_carry_the_map_section_of_where_they_happen() {
        assert_eq!(story_item(360), Some((ev::OBTAINED_STORY_ITEM, vec![360, 0])));
        assert_eq!(story_item(13), None, "a POTION is no story");
        assert_eq!(with_section(ev::OBTAINED_STORY_ITEM, &[360, 0], "cerulean_bike_shop", 3), Some(vec![360, 3]));
        assert_eq!(with_section(ev::OBTAINED_STORY_ITEM, &[361, 0], "rival_home", 0), Some(vec![361, 0]));
        assert_eq!(with_section(ev::OBTAINED_STORY_ITEM, &[361, 0], "viridian", 1), None, "the TOWN MAP is told only where DAISY gives it");
        assert_eq!(with_section(ev::ARRIVED, &[0], "viridian", 1), Some(vec![1]));
        assert_eq!(with_section(ev::USED_ITEM, &[13, 4, 0xFFFF], "viridian", 1), Some(vec![13, 4, 0xFFFF]));
    }

    #[test]
    fn a_place_left_twice_in_a_row_is_told_once() {
        let mut d = Departure::default();
        let out = |d: &mut Departure| { d.leave("pewter_gym"); d.arrive("pewter", 0, 0, sec).is_some() };
        assert!(out(&mut d));
        assert!(!out(&mut d), "nothing else happened between");
        d.other_event();
        assert!(out(&mut d));
    }

    #[test]
    fn the_game_corner_is_told_only_after_the_slots() {
        let mut d = Departure::default();
        let out = |d: &mut Departure| { d.leave("celadon_game_corner"); d.arrive("celadon", 0, 0, sec).is_some() };
        assert!(!out(&mut d), "walked in and out");
        d.played_slots = true;
        assert!(out(&mut d));
        d.other_event();
        assert!(!out(&mut d), "the slots were not played again");
    }

    #[test]
    fn the_places_the_quest_log_is_silent_in() {
        for map in ["trainer_tower_lobby", "trainer_tower_1f", "trainer_tower_8f", "trainer_tower_roof", "trainer_tower_elevator", "saffron_fan_club", "seven_island_house_room1",
            "seven_island_house_room2", "rocket_hideout_elevator", "silph_co_elevator", "celadon_dept_store_elevator"] {
            assert!(disabled_location(map), "{map}");
        }
        for map in ["seven_island_trainer_tower", "vermilion_fan_club", "pewter", "silph_co_1f"] {
            assert!(!disabled_location(map), "{map}");
        }
    }

    #[test]
    fn the_departure_after_a_rope_teleport_or_dig_is_not_told() {
        assert!(hides_next_departure(ev::USED_ITEM, &[ITEM_ESCAPE_ROPE, 0xFFFF, 0x59]));
        assert!(!hides_next_departure(ev::USED_ITEM, &[86, 0xFFFF, 0xFFFF]));
        for field_move in [7, 8] {
            assert!(hides_next_departure(ev::USED_FIELD_MOVE, &[25, field_move | (0x59 << 8)]), "{field_move}");
        }
        assert!(!hides_next_departure(ev::USED_FIELD_MOVE, &[25, 1 | (0x59 << 8)]), "Cut");
        let mut d = Departure { swallow: true, ..Departure::default() };
        let out = |d: &mut Departure| { d.leave("pewter_gym"); d.arrive("pewter", 0, 0, sec).is_some() };
        assert!(!out(&mut d), "swallowed");
        assert!(out(&mut d), "once only");
    }

    #[test]
    fn the_bag_uses_that_tell_and_the_ones_that_do_not() {
        assert_eq!(bag_use(260, 7), Some((ev::USED_ITEM, [260, 0xFFFF, 0xFFFF])), "the coin case");
        assert_eq!(bag_use(86, 7), Some((ev::USED_ITEM, [86, 0xFFFF, 0xFFFF])), "a repel");
        assert_eq!(bag_use(ITEM_ESCAPE_ROPE, 0x59), Some((ev::USED_ITEM, [85, 0xFFFF, 0x59])), "the rope carries the section it left from");
        for item in [262, 263, 264, 261, 360, 361, 362] {
            assert_eq!(bag_use(item, 7), None, "item {item} tells nothing");
        }
    }

    #[test]
    fn a_bag_use_that_tells_is_queued_and_one_that_does_not_is_not() {
        let mut q = Vec::new();
        queue_bag_use(&mut q, 262, 7);
        assert!(q.is_empty());
        queue_bag_use(&mut q, 260, 7);
        queue_bag_use(&mut q, ITEM_ESCAPE_ROPE, 0x59);
        assert_eq!(q, vec![(ev::USED_ITEM, vec![260, 0xFFFF, 0xFFFF]), (ev::USED_ITEM, vec![85, 0xFFFF, 0x59])]);
    }

    #[test]
    fn held_items_are_told_with_the_species_and_a_swap_with_both_items() {
        assert_eq!(held_item(Held::GaveFromBag, 20, 25), (ev::GAVE_HELD_ITEM_BAG, [20, 25]));
        assert_eq!(held_item(Held::Took, 20, 25), (ev::TOOK_HELD_ITEM, [20, 25]));
        assert_eq!(held_item(Held::GaveFromParty, 20, 25).0, ev::GAVE_HELD_ITEM);
        assert_eq!(held_item(Held::GaveFromPc, 20, 25).0, ev::GAVE_HELD_ITEM_PC);
        assert_eq!(swapped_item(false, 1, 2, 25), (ev::SWAPPED_HELD_ITEM, [1, 2, 25]));
        assert_eq!(swapped_item(true, 1, 2, 25).0, ev::SWAPPED_HELD_ITEM_PC);
        assert_eq!(pc_item(true, 13), (ev::DEPOSITED_ITEM_PC, [13]));
        assert_eq!(pc_item(false, 13).0, ev::WITHDREW_ITEM_PC);
    }

    #[test]
    fn the_table_has_the_games_fifty_one_places() {
        assert_eq!(LOCATIONS.len(), 51);
        assert_eq!(LOCATIONS[0], ("home", "pallet"));
        assert_eq!(LOCATIONS[50], ("cerulean_cave_1f", "cerulean"));
    }

    #[test]
    fn leaving_a_building_for_its_street_tells_the_building_once() {
        let mut d = Departure::default();
        d.leave("pewter_gym");
        assert_eq!(d.arrive("pewter_mart", 0, 0, sec), None, "not the street the gym opens on");
        let word = d.arrive("pewter", 5, 5, sec).expect("told");
        assert_eq!((word & 0xFF, word >> 8), (u16::from(sec("pewter_gym")), 8));
        assert_eq!(d.arrive("pewter", 5, 5, sec), None, "once");
        let mut d = Departure::default();
        d.leave("route5");
        assert_eq!(d.arrive("route5", 1, 1, sec), None, "a street is not a building");
    }

    #[test]
    fn the_viridian_forest_and_the_league_gate_have_two_doors_each() {
        let mut d = Departure::default();
        d.leave("viridian_forest");
        assert_eq!(d.arrive("route2_gate_north", 0, 0, sec).map(|w| (w & 0xFF, w >> 8)), Some((u16::from(sec("route2")), 6)));
        let mut d = Departure::default();
        d.leave("viridian_forest");
        assert_eq!(d.arrive("route2_gate_south", 0, 0, sec).map(|w| w >> 8), Some(5));
        let mut d = Departure::default();
        d.leave("route22_gate_north");
        assert_eq!(d.arrive("route23", 0, 0, sec).map(|w| w >> 8), Some(4));
        let mut d = Departure::default();
        d.leave("route22_gate_north");
        assert_eq!(d.arrive("route22", 0, 0, sec).map(|w| w >> 8), Some(3));
    }

    #[test]
    fn the_rock_tunnel_and_the_seafoam_islands_tell_the_second_door_unless_it_is_the_first_ones_square() {
        let mut d = Departure::default();
        d.leave("rock_tunnel_1f");
        assert_eq!(d.arrive("route10", 15, 26, sec).map(|w| w >> 8), Some(22));
        let mut d = Departure::default();
        d.leave("rock_tunnel_1f");
        assert_eq!(d.arrive("route10", 3, 4, sec).map(|w| w >> 8), Some(23));
        let mut d = Departure::default();
        d.leave("seafoam_islands_1f");
        assert_eq!(d.arrive("route20", 67, 15, sec).map(|w| w >> 8), Some(42));
        let mut d = Departure::default();
        d.leave("seafoam_islands_1f");
        assert_eq!(d.arrive("route20", 1, 1, sec).map(|w| w >> 8), Some(43));
    }

    #[test]
    fn the_rocket_hideout_hands_over_to_the_game_corner_and_the_corner_does_not_replace_it() {
        let mut d = Departure::default();
        d.leave("rocket_hideout_b1f");
        d.leave("celadon_game_corner");
        assert_eq!(d.location, 35, "the Game Corner does not replace the hideout under it");
        let word = d.arrive("celadon_game_corner", 0, 0, sec).expect("told");
        assert_eq!(word >> 8, 35);
        assert_eq!(d, Departure { location: 32, departed: true, last: Some(35), ..Default::default() }, "and the corner is what is left next");
        // ShouldRegisterEvent_DepartedGameCorner: the corner under the hideout is told only when the slots were played in it
        let mut walked = d;
        assert_eq!(walked.arrive("celadon", 0, 0, sec), None, "walked out, no slots");
        d.played_slots = true;
        assert_eq!(d.arrive("celadon", 0, 0, sec).map(|w| w >> 8), Some(32));
    }
}
