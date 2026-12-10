//! The name FireRed's map name popup prints for a map (map_name_popup.c MapNamePopupPrintMapNameOnWindow): the name of the map's section
//! (region_map.c GetMapName) and, when the map's floor number is not 0, the floor after it (MapNamePopupAppendFloorNum). The field's place
//! chip shows it; it is built from the map's `region_section` and `floor_number`, not typed by hand per map.
use crate::map_section_names::{section_name, CELADON_DEPT_MAPS, CELADON_DEPT_NAME};
use crate::Map;

/// FLOOR_ROOFTOP (the floor_number of the Celadon Dept. Store's roof in its map.json): the popup says ROOFTOP, not a number.
pub const FLOOR_ROOFTOP: i32 = 127;

/// MapNamePopupAppendFloorNum: " B1F" below 0, " 3F" above, " ROOFTOP" for FLOOR_ROOFTOP, nothing for 0 (ConvertIntToDecimalStringN, 2 digits).
pub fn floor_text(floor: i32) -> String {
    match floor {
        0 => String::new(),
        FLOOR_ROOFTOP => " ROOFTOP".to_string(),
        f if f < 0 => format!(" B{}F", -f),
        f => format!(" {f}F"),
    }
}

/// The section name GetMapName gives this map: the Celadon Dept. Store's maps print CELADON DEPT. in place of Celadon City's, any other map its
/// section's name. None where FireRed gives the section no name (GetMapName then prints spaces).
pub fn section_text(map: &Map) -> Option<&'static str> {
    if map.region_section == "MAPSEC_CELADON_CITY" && CELADON_DEPT_MAPS.contains(&map.source.as_str()) {
        return Some(CELADON_DEPT_NAME);
    }
    section_name(&map.region_section)
}

/// What the popup prints for the map: its section's name and the floor ("ROCKET HIDEOUT B1F", "CELADON DEPT. ROOFTOP"); None where the
/// section has no name.
pub fn popup_text(map: &Map) -> Option<String> {
    section_text(map).map(|name| format!("{name}{}", floor_text(map.floor_number)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> crate::World {
        crate::World::load(&crate::game_data("world.json")).unwrap()
    }
    fn text(w: &crate::World, id: &str) -> String {
        popup_text(w.maps.iter().find(|m| m.id == id).unwrap_or_else(|| panic!("no map {id}"))).unwrap_or_else(|| panic!("{id}: no section name"))
    }

    /// map_name_popup.c 205-221: nothing for 0, B and the number below 0, the number and F above, ROOFTOP for FLOOR_ROOFTOP.
    #[test]
    fn the_floor_follows_the_name_as_the_popup_writes_it() {
        assert_eq!(floor_text(0), "");
        assert_eq!(floor_text(-1), " B1F");
        assert_eq!(floor_text(-4), " B4F");
        assert_eq!(floor_text(3), " 3F");
        assert_eq!(floor_text(11), " 11F");
        assert_eq!(floor_text(FLOOR_ROOFTOP), " ROOFTOP");
    }

    /// The names of real maps, by their own map.json (region_map_section, floor_number) and region_map_sections.json (the section's name).
    #[test]
    fn real_maps_get_their_sections_name_and_floor() {
        let w = world();
        assert_eq!(text(&w, "rocket_hideout_b1f"), "ROCKET HIDEOUT B1F");
        assert_eq!(text(&w, "rocket_hideout_b4f"), "ROCKET HIDEOUT B4F");
        assert_eq!(text(&w, "silph_co_11f"), "SILPH CO. 11F");
        assert_eq!(text(&w, "route1"), "ROUTE 1");
        // data/maps/PokemonMansion_B1F/map.json has floor_number 0, so FireRed's popup names no floor there.
        assert_eq!(text(&w, "pokemon_mansion_b1f"), "POKéMON MANSION");
    }

    /// region_map.c GetMapName / IsCeladonDeptStoreMapsec: the Celadon Dept. Store prints CELADON DEPT. (not CELADON CITY), the roof ROOFTOP.
    #[test]
    fn the_celadon_dept_store_prints_its_own_name() {
        let w = world();
        assert_eq!(text(&w, "celadon_dept_store_3f"), "CELADON DEPT. 3F");
        assert_eq!(text(&w, "celadon_dept_store_roof"), "CELADON DEPT. ROOFTOP");
        assert_eq!(text(&w, "celadon"), "CELADON CITY");
    }

    /// Every map of the world has a section name to print (a map without one would show an empty place).
    #[test]
    fn every_map_has_a_name_to_print() {
        let w = world();
        let none: Vec<&str> = w.maps.iter().filter(|m| popup_text(m).is_none()).map(|m| m.id.as_str()).collect();
        assert!(none.is_empty(), "maps whose section FireRed gives no name: {none:?}");
    }
}
