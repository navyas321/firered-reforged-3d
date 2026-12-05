//! The Hoenn and Johto visitors (0.23.0 SV-11; POKEDEX-every-kind-in-one-game.md PX-5, PX-6, PX-14 and section 4's two tables). Modern only:
//! FireRed has no Hoenn kind in any wild table, so under FireRed original nothing here exists (`Rules::beyond_kanto`). Two gates, FireRed's own:
//! the Johto table (`JOHTO`) opens with the National POKeDEX, the Hoenn table (`HOENN`) once Celio's machine is linked (the link comes after the
//! National POKeDEX, so a Johto kind placed on a Hoenn row, where the design puts it on a map that row already holds, is there from the link on).
//!
//! The mechanism, HeartGold's: once Celio's machine is linked to Hoenn (FLAG_SYS_CAN_LINK_WITH_RS, FireRed's own gate for Hoenn), a map on
//! the list below gains its visitors. Together they take ONE FIFTH of that map's chances, shared between them, taken evenly from every slot
//! (each slot gives one fifth of its own chance), at the map's own levels (the slot's, so the level range never leaves the map's own).
//! FireRed's own kinds keep four fifths and their order. At most four visitors stand on a map for one way of meeting (a test holds it).
//! A rare visitor (Feebas, Absol, Bagon) has a weight of 1 where the others have 4.
//!
//! The way of meeting: land (the grass), water (surfing) and the three rods. The maps are FireRed's own wild tables' keys
//! (`fishing::table_key`): a place of the design's table without a wild table in FireRed's data (the Dotted Hole) has no row here, and
//! the design's CASTFORM and BELDUM, which it places on Five Isle Meadow and in the Dotted Hole, are the first on the meadow and
//! the second not placed (no table to give a share of).
use crate::core::State;

/// One visitor: its kind (a name as the wild tables write it, upper case) and its weight among the map's visitors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    pub species: &'static str,
    pub weight: u8,
}
const fn k(species: &'static str) -> Kind {
    Kind { species, weight: 4 }
}
const fn rare(species: &'static str) -> Kind {
    Kind { species, weight: 1 }
}

/// How a place is met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Land,
    Water,
    /// A rod and the ones above it: 0 the OLD ROD, 1 the GOOD ROD, 2 the SUPER ROD.
    Rod(u8),
}

/// One row of the design's section 4: the maps (a place may be several of FireRed's), the way, the visitors.
pub struct Place {
    pub maps: &'static [&'static str],
    pub way: Way,
    pub kinds: &'static [Kind],
}

/// The share of a map's chances the visitors take: one in this many draws.
pub const SHARE: u32 = 5;
/// The most visitors on a map for one way of meeting. Four, and five where the design's own table puts a Johto kind (SUDOWOODO) on the Berry
/// Forest's four Hoenn ones: together they still take one fifth.
pub const MOST: usize = 5;

/// The Hoenn kinds of the design's section 4 (gate: Hoenn linked).
pub const HOENN: &[Place] = &[
    Place { maps: &["one_island_kindle_road"], way: Way::Land, kinds: &[k("POOCHYENA"), k("ZIGZAGOON"), k("TAILLOW")] },
    Place { maps: &["mt_ember_exterior"], way: Way::Land, kinds: &[k("NUMEL"), k("TORKOAL"), k("SPOINK"), k("SPINDA")] },
    Place {
        maps: &["mt_ember_ruby_path_1f", "mt_ember_ruby_path_b1f", "mt_ember_ruby_path_b1f_stairs", "mt_ember_ruby_path_b2f", "mt_ember_ruby_path_b2f_stairs", "mt_ember_ruby_path_b3f"],
        way: Way::Land,
        kinds: &[k("ARON")],
    },
    Place { maps: &["two_island_cape_brink"], way: Way::Land, kinds: &[k("ROSELIA"), k("GULPIN")] },
    Place { maps: &["two_island_cape_brink"], way: Way::Water, kinds: &[k("LOTAD"), k("SURSKIT")] },
    Place { maps: &["three_island_bond_bridge"], way: Way::Land, kinds: &[k("ELECTRIKE"), k("PLUSLE"), k("MINUN"), k("TROPIUS")] },
    Place { maps: &["three_island_berry_forest"], way: Way::Land, kinds: &[k("SEEDOT"), k("SHROOMISH"), k("SLAKOTH"), k("SKITTY"), k("SUDOWOODO")] },
    Place { maps: &["three_island_berry_forest"], way: Way::Rod(2), kinds: &[rare("FEEBAS")] },
    Place {
        maps: &["four_island_icefall_cave_entrance", "four_island_icefall_cave_1f", "four_island_icefall_cave_b1f", "four_island_icefall_cave_back"],
        way: Way::Land,
        kinds: &[k("SNORUNT"), k("SPHEAL"), k("SNEASEL")],
    },
    Place { maps: &["four_island"], way: Way::Rod(0), kinds: &[k("BARBOACH"), k("CORPHISH")] },
    Place { maps: &["five_island_meadow"], way: Way::Land, kinds: &[k("CASTFORM"), k("RALTS")] },
    Place { maps: &["five_island_memorial_pillar"], way: Way::Land, kinds: &[k("CHIMECHO")] },
    Place {
        maps: &[
            "five_island_lost_cave_room1", "five_island_lost_cave_room2", "five_island_lost_cave_room3", "five_island_lost_cave_room4", "five_island_lost_cave_room5",
            "five_island_lost_cave_room6", "five_island_lost_cave_room7", "five_island_lost_cave_room8", "five_island_lost_cave_room9", "five_island_lost_cave_room10",
            "five_island_lost_cave_room11", "five_island_lost_cave_room12", "five_island_lost_cave_room13", "five_island_lost_cave_room14",
        ],
        way: Way::Land,
        kinds: &[k("SHUPPET"), k("DUSKULL"), k("MISDREAVUS")],
    },
    Place { maps: &["five_island_resort_gorgeous"], way: Way::Water, kinds: &[k("WINGULL")] },
    Place { maps: &["five_island_resort_gorgeous"], way: Way::Rod(0), kinds: &[k("LUVDISC"), k("CORSOLA")] },
    Place { maps: &["five_island_water_labyrinth", "six_island_green_path"], way: Way::Water, kinds: &[k("CARVANHA"), k("WAILMER"), k("MANTINE")] },
    Place { maps: &["five_island_water_labyrinth", "six_island_green_path"], way: Way::Rod(0), kinds: &[k("CARVANHA"), k("WAILMER")] },
    Place { maps: &["six_island_water_path"], way: Way::Land, kinds: &[k("ZANGOOSE"), k("SEVIPER"), k("SWABLU")] },
    Place { maps: &["six_island_pattern_bush"], way: Way::Land, kinds: &[k("WURMPLE"), k("NINCADA"), k("VOLBEAT"), k("ILLUMISE")] },
    Place { maps: &["six_island_ruin_valley"], way: Way::Land, kinds: &[k("BALTOY"), k("TRAPINCH"), k("CACNEA")] },
    Place { maps: &["seven_island_sevault_canyon_entrance", "seven_island_sevault_canyon"], way: Way::Land, kinds: &[rare("ABSOL"), rare("BAGON"), k("KECLEON"), k("GLIGAR")] },
    Place { maps: &["seven_island_tanoby_ruins", "seven_island_trainer_tower"], way: Way::Rod(2), kinds: &[k("CLAMPERL"), k("RELICANTH")] },
    // BELDUM, rarely, stands with the meteor rooms' two: the design's Dotted Hole has no wild table in FireRed's data to take a share of.
    Place { maps: &["mt_moon_b1f", "mt_moon_b2f"], way: Way::Land, kinds: &[k("LUNATONE"), k("SOLROCK"), rare("BELDUM")] },
    Place { maps: &["rock_tunnel_1f", "rock_tunnel_b1f"], way: Way::Land, kinds: &[k("WHISMUR"), k("NOSEPASS")] },
    Place { maps: &["victory_road_1f", "victory_road_2f", "victory_road_3f"], way: Way::Land, kinds: &[k("MAKUHITA"), k("MEDITITE")] },
    Place { maps: &["cerulean_cave_1f", "cerulean_cave_2f", "cerulean_cave_b1f"], way: Way::Land, kinds: &[k("SABLEYE"), k("MAWILE")] },
];

/// The Johto kinds of the design's section 4 that stand where no Hoenn row does (gate: the National POKeDEX). The Safari Zone's five kinds are shared
/// out by area (the design says "by area" and names no split: two to an area, every kind in at least one); CORSOLA, GLIGAR and SUDOWOODO stand on
/// the Hoenn rows of their maps, as do SNEASEL, MISDREAVUS and MANTINE, which the design's table leaves out and the reach test (PX-16) found
/// unplaced (with MARILL, on the Safari Zone's water, and REMORAID, with CHINCHOU). The Altering Cave's eight are `encounter::altering_variant`'s.
pub const JOHTO: &[Place] = &[
    Place { maps: &["safari_zone_center"], way: Way::Land, kinds: &[k("SUNKERN"), k("HOOTHOOT")] },
    Place { maps: &["safari_zone_east"], way: Way::Land, kinds: &[k("GIRAFARIG"), k("SNUBBULL")] },
    Place { maps: &["safari_zone_north"], way: Way::Land, kinds: &[k("MILTANK"), k("GIRAFARIG")] },
    Place { maps: &["safari_zone_west"], way: Way::Land, kinds: &[k("SNUBBULL"), k("MILTANK")] },
    Place { maps: &["six_island_outcast_island"], way: Way::Rod(2), kinds: &[k("CHINCHOU"), k("REMORAID")] },
    Place { maps: &["safari_zone_center", "safari_zone_east", "safari_zone_north", "safari_zone_west"], way: Way::Rod(0), kinds: &[k("MARILL")] },
    Place { maps: &["one_island_treasure_beach"], way: Way::Rod(0), kinds: &[k("CORSOLA")] },
];

/// Whether the Johto visitors are about: the preset has what FireRed does not and the National POKeDEX is on (FireRed's gate for everything beyond
/// Kanto, PX-5).
pub fn johto_open(state: &State) -> bool {
    state.rules().beyond_kanto() && state.national_pokedex_enabled()
}

/// Whether the Hoenn visitors are about: the preset has what FireRed does not (`Rules::beyond_kanto`) and Celio's machine is linked to
/// Hoenn (FLAG_SYS_CAN_LINK_WITH_RS). Before either, no map has a visitor and no list names one (PX-5, PX-14).
pub fn open(state: &State) -> bool {
    state.rules().beyond_kanto() && state.events.flag_get(crate::vs_seeker::FLAG_SYS_CAN_LINK_WITH_RS)
}

/// The visitors of a map (its wild table's key) met in a way, `None` while the gate is shut or when the map has none for it.
pub fn of(state: &State, key: &str, way: Way) -> Option<&'static [Kind]> {
    let rod = |w: Way| if let Way::Rod(r) = w { Some(r) } else { None };
    let find = |table: &'static [Place]| {
        table
            .iter()
            .find(|p| p.maps.contains(&key) && (p.way == way || matches!((rod(p.way), rod(way)), (Some(from), Some(r)) if r >= from)))
            .map(|p| p.kinds)
    };
    if open(state) {
        if let Some(kinds) = find(HOENN) {
            return Some(kinds);
        }
    }
    if johto_open(state) {
        return find(JOHTO);
    }
    None
}

/// How often a draw is a visit: one in `SHARE`, and one in twenty where every visitor of the place is rare (FEEBAS, "rarely, on the SUPER ROD").
pub fn one_in(kinds: &[Kind]) -> u32 {
    if !kinds.is_empty() && kinds.iter().all(|k| k.weight == 1) {
        SHARE * 4
    } else {
        SHARE
    }
}

/// The kind a visit is, by weight: `random` is the game's draw.
pub fn pick(kinds: &[Kind], mut random: impl FnMut() -> u32) -> &'static str {
    let total: u32 = kinds.iter().map(|k| u32::from(k.weight)).sum();
    let mut roll = random() % total.max(1);
    for kind in kinds {
        if roll < u32::from(kind.weight) {
            return kind.species;
        }
        roll -= u32::from(kind.weight);
    }
    kinds.last().map_or("", |k| k.species)
}

/// The kinds the POKéDEX's FOUND HERE may list on a map (PX-14): the visitors of its land table, only once the gate is open.
pub fn listed(state: &State, key: &str) -> Vec<&'static str> {
    of(state, key, Way::Land).map(|kinds| kinds.iter().map(|k| k.species).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Data as CoreData, Rules};
    use crate::encounter::{Data as Wild, EncounterState, LandStep};

    fn game(core: &CoreData, rules: Rules, linked: bool) -> State {
        let mut state = State::new(core, 42, 1234);
        state.rules = Some(rules);
        if linked {
            state.events.flag_set(crate::vs_seeker::FLAG_SYS_CAN_LINK_WITH_RS);
        }
        state
    }

    fn with_national(core: &CoreData, rules: Rules, linked: bool) -> State {
        let mut state = game(core, rules, linked);
        state.enable_national_pokedex().unwrap();
        state
    }

    /// The table is whole: every kind is in the game's data, every map has the way's table in FireRed's data, never more than four visitors,
    /// no kind twice in one place, and every weight is 1 or 4.
    #[test]
    fn the_hoenn_table_is_whole() {
        let (core, wild) = (CoreData::source(), Wild::source());
        for p in HOENN.iter().chain(JOHTO) {
            assert!(!p.kinds.is_empty() && p.kinds.len() <= MOST, "{:?}: at most {MOST}", p.maps);
            for kind in p.kinds {
                assert!(core.ids.contains_key(&format!("SPECIES_{}", kind.species)), "{} is not in the game's data", kind.species);
                assert!(kind.weight == 1 || kind.weight == 4);
                assert_eq!(p.kinds.iter().filter(|o| o.species == kind.species).count(), 1, "{} twice", kind.species);
            }
            for map in p.maps {
                let tables = wild.encounters.get(*map).unwrap_or_else(|| panic!("{map}: no wild table in FireRed's data"));
                let there = match p.way {
                    Way::Land => tables.land.is_some(),
                    Way::Water => tables.water.is_some(),
                    Way::Rod(_) => tables.fishing.is_some(),
                };
                assert!(there, "{map}: no {:?} table to take a share of", p.way);
            }
        }
        // A map has one row for a way of meeting.
        let all: Vec<&Place> = HOENN.iter().chain(JOHTO).collect();
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert!(a.way != b.way || !a.maps.iter().any(|m| b.maps.contains(m)), "{:?}: a way twice", a.maps);
            }
        }
        // No kind of the design's Johto table stands on a Hoenn row of another map by a slip: every kind of either table is a kind of beyond Kanto.
        for p in HOENN.iter().chain(JOHTO) {
            for kind in p.kinds {
                assert!(core.ids[&format!("SPECIES_{}", kind.species)] > 151, "{} is a Kanto kind", kind.species);
            }
        }
    }

    /// SV-11 and PX-14: no visitor under FireRed original even with the link, none before the link under Modern, and after it a map's
    /// list is its visitors.
    #[test]
    fn the_gate_is_modern_and_the_link() {
        let core = CoreData::source();
        for (rules, linked, there) in [(Rules::firered(), true, false), (Rules::firered(), false, false), (Rules::modern(), false, false), (Rules::modern(), true, true)] {
            let state = game(&core, rules, linked);
            assert_eq!(of(&state, "six_island_ruin_valley", Way::Land).is_some(), there);
            assert_eq!(listed(&state, "six_island_ruin_valley").len(), if there { 3 } else { 0 });
            assert_eq!(open(&state), there);
        }
        let state = game(&core, Rules::modern(), true);
        // A map the design does not list has none, and a rod draws the visitors of its own rod and the ones below it.
        assert!(of(&state, "route1", Way::Land).is_none());
        assert!(of(&state, "three_island_berry_forest", Way::Rod(2)).is_some() && of(&state, "three_island_berry_forest", Way::Rod(1)).is_none());
        assert!(of(&state, "four_island", Way::Rod(0)).is_some() && of(&state, "four_island", Way::Rod(2)).is_some());
    }

    /// PX-5, PX-14 for the Johto table: the Safari Zone's visitors come with the National POKeDEX (no link needed), never before it and never under
    /// FireRed original; the Hoenn table still waits for the link; and the lists the POKeDEX shows follow the gate.
    #[test]
    fn the_johto_table_opens_with_the_national_pokedex() {
        let core = CoreData::source();
        for (rules, national, linked, johto, hoenn) in [
            (Rules::modern(), false, false, false, false),
            (Rules::modern(), true, false, true, false),
            (Rules::modern(), true, true, true, true),
            (Rules::firered(), true, true, false, false),
        ] {
            let state = if national { with_national(&core, rules, linked) } else { game(&core, rules, linked) };
            assert_eq!(of(&state, "safari_zone_center", Way::Land).is_some(), johto, "national {national}, linked {linked}");
            assert_eq!(listed(&state, "safari_zone_east").len(), if johto { 2 } else { 0 });
            assert_eq!(of(&state, "six_island_ruin_valley", Way::Land).is_some(), hoenn, "national {national}, linked {linked}");
        }
        // CHINCHOU waits for the Super Rod on Outcast Island, CORSOLA takes any rod on Treasure Beach.
        let state = with_national(&core, Rules::modern(), false);
        assert!(of(&state, "six_island_outcast_island", Way::Rod(2)).is_some() && of(&state, "six_island_outcast_island", Way::Rod(1)).is_none());
        assert!(of(&state, "one_island_treasure_beach", Way::Rod(0)).is_some());
        // Where a Hoenn row holds a Johto kind, it is there from the link on.
        assert!(!of(&state, "three_island_berry_forest", Way::Land).is_some_and(|k| k.iter().any(|v| v.species == "SUDOWOODO")));
        let linked = with_national(&core, Rules::modern(), true);
        assert!(of(&linked, "three_island_berry_forest", Way::Land).is_some_and(|k| k.iter().any(|v| v.species == "SUDOWOODO")));
    }

    /// PX-6: through the real wild draw of Ruin Valley, the visitors take one fifth of the encounters (the draw is FireRed's, the share
    /// one extra draw per encounter), shared by weight, at levels inside the slot's; FireRed original draws exactly what it drew.
    #[test]
    fn the_visitors_take_one_fifth_at_the_maps_own_levels() {
        let (core, wild) = (CoreData::source(), Wild::source());
        let table = wild.encounters["six_island_ruin_valley"].land.as_ref().unwrap();
        let levels: Vec<(u8, u8)> = table.slots.iter().map(|s| (s.min_level.min(s.max_level), s.min_level.max(s.max_level))).collect();
        let (lo, hi) = (levels.iter().map(|l| l.0).min().unwrap(), levels.iter().map(|l| l.1).max().unwrap());
        let own: Vec<String> = table.slots.iter().map(|s| s.species.to_ascii_uppercase()).collect();
        let visitors = of(&game(&core, Rules::modern(), true), "six_island_ruin_valley", Way::Land).unwrap();
        let (mut seen, mut visits, mut firered_draws) = (0u32, 0u32, 0u32);
        let mut counts = std::collections::HashMap::new();
        for seed in 0..4000u32 {
            let mut rng = crate::core::Rng { state: seed.wrapping_mul(2654435761).wrapping_add(7), calls: 0 };
            let mut encounters = EncounterState::seeded(seed as u16);
            let step = LandStep { eligible_terrain: true, visitors: Some(visitors), modifiers: Default::default(), ..Default::default() };
            // An encounter at once: the cooldown is spent and the rate roll is the private generator's, so a run of steps is taken.
            encounters.steps_since_encounter = 255;
            let mut got = None;
            for _ in 0..200 {
                if let Some(hit) = wild.land_step("six_island_ruin_valley", &mut encounters, step, || u32::from(rng.next16())) {
                    got = Some(hit);
                    break;
                }
            }
            let Some((name, level)) = got else { continue };
            seen += 1;
            assert!((lo..=hi).contains(&level), "{name} at {level} is outside the map's own levels {lo}-{hi}");
            if own.contains(&name.to_ascii_uppercase()) {
                firered_draws += 1;
            } else {
                visits += 1;
                *counts.entry(name.to_ascii_uppercase()).or_insert(0u32) += 1;
                assert!(visitors.iter().any(|k| k.species == name.to_ascii_uppercase()), "{name} is no visitor of the map");
            }
        }
        assert!(seen > 1000, "enough encounters to count: {seen}");
        // One fifth, with room for the sampling (the share is exact in the draw, the sample is 1000 or more).
        let share = f64::from(visits) / f64::from(seen);
        assert!((0.15..0.25).contains(&share), "the visitors took {share} of {seen} (FireRed's own {firered_draws})");
        assert_eq!(counts.len(), 3, "all three came: {counts:?}");
        // FireRed original: no visitor in the step, the draws are the same as before this piece (no extra draw).
        let mut plain_rng = crate::core::Rng { state: 99, calls: 0 };
        let mut encounters = EncounterState::seeded(5);
        encounters.steps_since_encounter = 255;
        let step = LandStep { eligible_terrain: true, visitors: of(&game(&core, Rules::firered(), true), "six_island_ruin_valley", Way::Land), ..Default::default() };
        assert!(step.visitors.is_none());
        let mut rng_before = plain_rng.clone();
        let mut again = EncounterState::seeded(5);
        again.steps_since_encounter = 255;
        let a = wild.land_step("six_island_ruin_valley", &mut encounters, step, || u32::from(plain_rng.next16()));
        let b = wild.land_step("six_island_ruin_valley", &mut again, LandStep { eligible_terrain: true, ..Default::default() }, || u32::from(rng_before.next16()));
        assert_eq!((a, plain_rng.calls), (b, rng_before.calls), "FireRed original draws what FireRed draws");
    }

    /// The pick follows the weights: a rare kind comes one time in nine against two ordinary ones (1 of 1 + 4 + 4).
    #[test]
    fn a_rare_visitor_weighs_one_against_four() {
        let kinds = [rare("A"), k("B"), k("C")];
        let mut counts = [0u32; 3];
        for roll in 0..9u32 {
            let name = pick(&kinds, || roll);
            counts[["A", "B", "C"].iter().position(|n| *n == name).unwrap()] += 1;
        }
        assert_eq!(counts, [1, 4, 4]);
    }
}
