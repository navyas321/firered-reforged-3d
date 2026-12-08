//! The POKéDEX's AREA page (FireRed's pokedex area screen, wild_pokemon_area.c): for a kind, the Town Map with every map section marked
//! where the kind is wild (land, water, ROCK SMASH, the rods), Kanto and the Sevii Islands as FireRed's four pages, a roamer's current place when
//! it has been seen, and "AREA UNKNOWN" where nothing is known. Pure rules over the world and the wild tables; pokedex_screen.rs draws them.
use crate::encounter::{self, WildGroup};
use crate::{town_map, World};
use std::collections::BTreeSet;

/// What the AREA page shows for one kind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AreaPage {
    /// FireRed's pages in order (Kanto, then the Sevii Islands' 1-3, 4-5 and 6-7): every cell of its Town Map whose section the kind is wild in
    /// (a section may span several cells).
    pub pages: Vec<Vec<(i32, i32)>>,
    /// A seen roamer's current section.
    pub roamer: Option<String>,
}

impl AreaPage {
    /// FireRed's "AREA UNKNOWN": nowhere is known to hold the kind.
    pub fn unknown(&self) -> bool {
        self.pages.iter().all(Vec::is_empty) && self.roamer.is_none()
    }
    /// The page the screen opens on: the first that has a mark (Kanto first), Kanto for none.
    pub fn first_page(&self) -> usize {
        self.pages.iter().position(|p| !p.is_empty()).unwrap_or(0)
    }
}

fn holds(group: &WildGroup, species: &str, both: bool) -> bool {
    group.slots.iter().any(|s| s.kinds(both).any(|k| k.eq_ignore_ascii_case(species)))
}

/// The map sections the kind (`species`, the name as the wild tables write it, e.g. PIDGEY) is wild in: any map whose land, water, ROCK SMASH
/// or fishing table holds it (`both`: LeafGreen's kinds of a slot count too, `Rules::beyond_kanto`).
pub fn sections_of(world: &World, wild: &encounter::Data, species: &str, both: bool) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    // The wild tables are named by the map's constant (crate::fishing::table_key), not by the world's id (the Sevii maps differ).
    for m in &world.maps {
        let Some(tables) = wild.encounters.get(&crate::fishing::table_key(world, &m.id)) else { continue };
        let here = std::iter::once(tables).chain(tables.variants.iter().flat_map(|v| v.tables.iter())).any(|t| {
            [t.land.as_ref(), t.water.as_ref(), t.rock_smash.as_ref()].into_iter().flatten().any(|g| holds(g, species, both))
                || t.fishing.as_ref().is_some_and(|f| f.slots.iter().any(|s| s.kinds(both).any(|k| k.eq_ignore_ascii_case(species))))
        });
        if here && !m.region_section.is_empty() {
            out.insert(m.region_section.clone());
        }
    }
    out
}

/// The page for a kind: the sections it is wild in as cells of each of FireRed's pages, and `roamer`, the map a seen roamer of this kind is on
/// now (the caller gives it only for the player's roamer, once seen).
pub fn page(world: &World, wild: &encounter::Data, species: &str, both: bool, roamer: Option<&str>) -> AreaPage {
    let Some(map) = world.town_map.as_ref() else { return AreaPage::default() };
    let mut sections = sections_of(world, wild, species, both);
    let roamer = roamer.and_then(|m| town_map::section_of(world, m)).map(str::to_string);
    if let Some(r) = &roamer {
        sections.insert(r.clone());
    }
    let mut page = AreaPage { roamer, ..AreaPage::default() };
    for grid in map.pages() {
        let mut cells = Vec::new();
        for (y, row) in grid.iter().enumerate() {
            for (x, section) in row.iter().enumerate() {
                if sections.contains(section) {
                    cells.push((x as i32, y as i32));
                }
            }
        }
        page.pages.push(cells);
    }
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
        assert!(page.pages[0].contains(&route1));
        assert!(page.pages[0].iter().all(|&(x, y)| sections.contains(map.section(x, y))), "only the sections it is wild in are marked");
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
        assert!(seen.pages[0].contains(&map.cell_of("MAPSEC_ROUTE_5").unwrap()));
    }

    /// A kind wild only on the Sevii Islands is marked on a Sevii page (FireRed's own page, not a list of names), not on Kanto's, and the screen
    /// opens on that page.
    #[test]
    fn a_sevii_kind_is_marked_on_the_sevii_pages_and_the_screen_opens_there() {
        let (world, wild) = (world(), encounter::Data::source());
        let map = world.town_map.as_ref().unwrap();
        assert_eq!(map.pages().count(), 4, "Kanto and the three Sevii pages");
        assert_eq!(map.place_of("MAPSEC_ONE_ISLAND").map(|p| p.0), Some(1));
        assert_eq!(map.place_of("MAPSEC_FIVE_ISLAND").map(|p| p.0), Some(2));
        assert_eq!(map.place_of("MAPSEC_SEVEN_ISLAND").map(|p| p.0), Some(3));
        let mut kinds: Vec<String> = Vec::new();
        for m in world.maps.iter().filter(|m| map.place_of(&m.region_section).is_some_and(|p| p.0 > 0)) {
            let Some(t) = wild.encounters.get(&crate::fishing::table_key(&world, &m.id)) else { continue };
            for g in [t.land.as_ref(), t.water.as_ref(), t.rock_smash.as_ref()].into_iter().flatten() {
                kinds.extend(g.slots.iter().flat_map(|slot| slot.kinds(false).map(str::to_string)));
            }
        }
        assert!(!kinds.is_empty(), "the Sevii maps hold wild tables");
        let species = kinds.into_iter().find_map(|k| {
            let p = page(&world, &wild, &k, false, None);
            (p.pages[0].is_empty() && !p.unknown()).then_some((k, p))
        });
        let (kind, p) = species.expect("a kind wild only on the Sevii Islands");
        assert!(p.first_page() > 0, "{kind}: {p:?}");
        assert!(p.pages[p.first_page()].iter().all(|&(x, y)| !map.pages().nth(p.first_page()).unwrap()[y as usize][x as usize].eq(town_map::NONE)));
    }
}
