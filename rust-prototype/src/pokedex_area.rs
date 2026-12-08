//! The POKéDEX's AREA page (FireRed's pokedex area screen, wild_pokemon_area.c): for a kind, the Town Map with every map section marked
//! where the kind is wild (land, water, ROCK SMASH, the rods), Kanto and the Sevii Islands as FireRed's two pages, a roamer's current place when
//! it has been seen, and "AREA UNKNOWN" where nothing is known. Pure rules over the world and the wild tables; pokedex_screen.rs draws them.
use crate::encounter::{self, WildGroup};
use crate::{town_map, World};
use std::collections::BTreeSet;

/// What the AREA page shows for one kind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AreaPage {
    /// The Kanto page: every cell of the Town Map whose section the kind is wild in (a section may span several cells).
    pub kanto: Vec<(i32, i32)>,
    /// The Sevii page: the names of the sections it is wild in that the Kanto map does not hold, in order.
    pub sevii: Vec<String>,
    /// A seen roamer's current section (its cell on the Kanto page; a name on the Sevii page when the section is not on the map).
    pub roamer: Option<String>,
}

impl AreaPage {
    /// FireRed's "AREA UNKNOWN": nowhere is known to hold the kind.
    pub fn unknown(&self) -> bool {
        self.kanto.is_empty() && self.sevii.is_empty() && self.roamer.is_none()
    }
}

fn holds(group: &WildGroup, species: &str, both: bool) -> bool {
    group.slots.iter().any(|s| s.kinds(both).any(|k| k.eq_ignore_ascii_case(species)))
}

/// The map sections the kind (`species`, the name as the wild tables write it, e.g. PIDGEY) is wild in: any map whose land, water, ROCK SMASH
/// or fishing table holds it (`both`: LeafGreen's kinds of a slot count too, `Rules::beyond_kanto`).
pub fn sections_of(world: &World, wild: &encounter::Data, species: &str, both: bool) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (map, tables) in &wild.encounters {
        let here = [tables.land.as_ref(), tables.water.as_ref(), tables.rock_smash.as_ref()].into_iter().flatten().any(|g| holds(g, species, both))
            || tables.fishing.as_ref().is_some_and(|f| f.slots.iter().any(|s| s.kinds(both).any(|k| k.eq_ignore_ascii_case(species))));
        if here {
            if let Some(section) = town_map::section_of(world, map) {
                out.insert(section.to_string());
            }
        }
    }
    out
}

/// The page for a kind: the sections it is wild in on the Kanto map's cells (or, off it, by name on the Sevii page) and `roamer`, the map a seen
/// roamer of this kind is on now (the caller gives it only for the player's roamer, once seen).
pub fn page(world: &World, wild: &encounter::Data, species: &str, both: bool, roamer: Option<&str>) -> AreaPage {
    let Some(map) = world.town_map.as_ref() else { return AreaPage::default() };
    let mut sections = sections_of(world, wild, species, both);
    let roamer = roamer.and_then(|m| town_map::section_of(world, m)).map(str::to_string);
    if let Some(r) = &roamer {
        sections.insert(r.clone());
    }
    let mut page = AreaPage { roamer, ..AreaPage::default() };
    for (y, row) in map.grid.iter().enumerate() {
        for (x, section) in row.iter().enumerate() {
            if sections.contains(section) {
                page.kanto.push((x as i32, y as i32));
            }
        }
    }
    page.sevii = sections.iter().filter(|s| map.cell_of(s).is_none()).map(|s| map.name(s)).filter(|n| !n.is_empty()).map(str::to_string).collect();
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        World::load(&crate::game_data("world.json")).unwrap()
    }

    /// PIDGEY is wild on Route 1's section and on the routes beside it; every cell of such a section is marked, and the page is not unknown.
    #[test]
    fn pidgey_is_marked_where_it_is_wild_and_a_kind_found_nowhere_is_unknown() {
        let (world, wild) = (world(), encounter::Data::source());
        let map = world.town_map.as_ref().unwrap();
        let sections = sections_of(&world, &wild, "PIDGEY", false);
        assert!(sections.contains("MAPSEC_ROUTE_1") && sections.contains("MAPSEC_ROUTE_2"), "{sections:?}");
        let page = page(&world, &wild, "PIDGEY", false, None);
        assert!(!page.unknown() && page.roamer.is_none());
        let route1 = map.cell_of("MAPSEC_ROUTE_1").unwrap();
        assert!(page.kanto.contains(&route1));
        assert!(page.kanto.iter().all(|&(x, y)| sections.contains(map.section(x, y))), "only the sections it is wild in are marked");
        // A kind no table holds has no area (a starter, a legendary found in one place only once seen is a different page): unknown.
        let none = self::page(&world, &wild, "BULBASAUR", false, None);
        assert!(none.unknown(), "{none:?}");
    }

    /// A roamer is on no table: with no sighting its page is unknown; seen, it shows the section it is in now.
    #[test]
    fn a_seen_roamer_is_marked_where_it_is_now_and_an_unseen_one_is_unknown() {
        let (world, wild) = (world(), encounter::Data::source());
        let map = world.town_map.as_ref().unwrap();
        assert!(page(&world, &wild, "RAIKOU", false, None).unknown());
        let seen = page(&world, &wild, "RAIKOU", false, Some("route5"));
        assert!(!seen.unknown());
        assert_eq!(seen.roamer.as_deref(), Some("MAPSEC_ROUTE_5"));
        assert!(seen.kanto.contains(&map.cell_of("MAPSEC_ROUTE_5").unwrap()));
    }
}
