//! FireRed's map sections (pret `src/data/region_map/region_map_sections.json`, whose order is `include/constants/region_map_sections.h`'s enum: the byte a section has in
//! FireRed, MAPSEC_PALLET_TOWN being 0x58) with the name each says on the region map (`sMapNames`; empty for a Hoenn section, which has none). The quest log's events keep
//! this byte, so a saved scene's section is FireRed's own.

/// (constant, name) of every section by its byte; MAPSEC_NONE is the last.
pub const SECTIONS: &[(&str, &str)] = &[
    ("MAPSEC_LITTLEROOT_TOWN", ""),
    ("MAPSEC_OLDALE_TOWN", ""),
    ("MAPSEC_DEWFORD_TOWN", ""),
    ("MAPSEC_LAVARIDGE_TOWN", ""),
    ("MAPSEC_FALLARBOR_TOWN", ""),
    ("MAPSEC_VERDANTURF_TOWN", ""),
    ("MAPSEC_PACIFIDLOG_TOWN", ""),
    ("MAPSEC_PETALBURG_CITY", ""),
    ("MAPSEC_SLATEPORT_CITY", ""),
    ("MAPSEC_MAUVILLE_CITY", ""),
    ("MAPSEC_RUSTBORO_CITY", ""),
    ("MAPSEC_FORTREE_CITY", ""),
    ("MAPSEC_LILYCOVE_CITY", ""),
    ("MAPSEC_MOSSDEEP_CITY", ""),
    ("MAPSEC_SOOTOPOLIS_CITY", ""),
    ("MAPSEC_EVER_GRANDE_CITY", ""),
    ("MAPSEC_ROUTE_101", ""),
    ("MAPSEC_ROUTE_102", ""),
    ("MAPSEC_ROUTE_103", ""),
    ("MAPSEC_ROUTE_104", ""),
    ("MAPSEC_ROUTE_105", ""),
    ("MAPSEC_ROUTE_106", ""),
    ("MAPSEC_ROUTE_107", ""),
    ("MAPSEC_ROUTE_108", ""),
    ("MAPSEC_ROUTE_109", ""),
    ("MAPSEC_ROUTE_110", ""),
    ("MAPSEC_ROUTE_111", ""),
    ("MAPSEC_ROUTE_112", ""),
    ("MAPSEC_ROUTE_113", ""),
    ("MAPSEC_ROUTE_114", ""),
    ("MAPSEC_ROUTE_115", ""),
    ("MAPSEC_ROUTE_116", ""),
    ("MAPSEC_ROUTE_117", ""),
    ("MAPSEC_ROUTE_118", ""),
    ("MAPSEC_ROUTE_119", ""),
    ("MAPSEC_ROUTE_120", ""),
    ("MAPSEC_ROUTE_121", ""),
    ("MAPSEC_ROUTE_122", ""),
    ("MAPSEC_ROUTE_123", ""),
    ("MAPSEC_ROUTE_124", ""),
    ("MAPSEC_ROUTE_125", ""),
    ("MAPSEC_ROUTE_126", ""),
    ("MAPSEC_ROUTE_127", ""),
    ("MAPSEC_ROUTE_128", ""),
    ("MAPSEC_ROUTE_129", ""),
    ("MAPSEC_ROUTE_130", ""),
    ("MAPSEC_ROUTE_131", ""),
    ("MAPSEC_ROUTE_132", ""),
    ("MAPSEC_ROUTE_133", ""),
    ("MAPSEC_ROUTE_134", ""),
    ("MAPSEC_UNDERWATER_124", ""),
    ("MAPSEC_UNDERWATER_125", ""),
    ("MAPSEC_UNDERWATER_126", ""),
    ("MAPSEC_UNDERWATER_127", ""),
    ("MAPSEC_UNDERWATER_SOOTOPOLIS", ""),
    ("MAPSEC_GRANITE_CAVE", ""),
    ("MAPSEC_MT_CHIMNEY", ""),
    ("MAPSEC_SAFARI_ZONE", ""),
    ("MAPSEC_BATTLE_FRONTIER", ""),
    ("MAPSEC_PETALBURG_WOODS", ""),
    ("MAPSEC_RUSTURF_TUNNEL", ""),
    ("MAPSEC_ABANDONED_SHIP", ""),
    ("MAPSEC_NEW_MAUVILLE", ""),
    ("MAPSEC_METEOR_FALLS", ""),
    ("MAPSEC_METEOR_FALLS2", ""),
    ("MAPSEC_MT_PYRE", ""),
    ("MAPSEC_AQUA_HIDEOUT_OLD", ""),
    ("MAPSEC_SHOAL_CAVE", ""),
    ("MAPSEC_SEAFLOOR_CAVERN", ""),
    ("MAPSEC_UNDERWATER_128", ""),
    ("MAPSEC_VICTORY_ROAD", ""),
    ("MAPSEC_MIRAGE_ISLAND", ""),
    ("MAPSEC_CAVE_OF_ORIGIN", ""),
    ("MAPSEC_SOUTHERN_ISLAND", ""),
    ("MAPSEC_FIERY_PATH", ""),
    ("MAPSEC_FIERY_PATH2", ""),
    ("MAPSEC_JAGGED_PASS", ""),
    ("MAPSEC_JAGGED_PASS2", ""),
    ("MAPSEC_SEALED_CHAMBER", ""),
    ("MAPSEC_UNDERWATER_SEALED_CHAMBER", ""),
    ("MAPSEC_SCORCHED_SLAB", ""),
    ("MAPSEC_ISLAND_CAVE", ""),
    ("MAPSEC_DESERT_RUINS", ""),
    ("MAPSEC_ANCIENT_TOMB", ""),
    ("MAPSEC_INSIDE_OF_TRUCK", ""),
    ("MAPSEC_SKY_PILLAR", ""),
    ("MAPSEC_SECRET_BASE", ""),
    ("MAPSEC_DYNAMIC", ""),
    ("MAPSEC_PALLET_TOWN", "PALLET TOWN"),
    ("MAPSEC_VIRIDIAN_CITY", "VIRIDIAN CITY"),
    ("MAPSEC_PEWTER_CITY", "PEWTER CITY"),
    ("MAPSEC_CERULEAN_CITY", "CERULEAN CITY"),
    ("MAPSEC_LAVENDER_TOWN", "LAVENDER TOWN"),
    ("MAPSEC_VERMILION_CITY", "VERMILION CITY"),
    ("MAPSEC_CELADON_CITY", "CELADON CITY"),
    ("MAPSEC_FUCHSIA_CITY", "FUCHSIA CITY"),
    ("MAPSEC_CINNABAR_ISLAND", "CINNABAR ISLAND"),
    ("MAPSEC_INDIGO_PLATEAU", "INDIGO PLATEAU"),
    ("MAPSEC_SAFFRON_CITY", "SAFFRON CITY"),
    ("MAPSEC_ROUTE_4_POKECENTER", "ROUTE 4"),
    ("MAPSEC_ROUTE_10_POKECENTER", "ROUTE 10"),
    ("MAPSEC_ROUTE_1", "ROUTE 1"),
    ("MAPSEC_ROUTE_2", "ROUTE 2"),
    ("MAPSEC_ROUTE_3", "ROUTE 3"),
    ("MAPSEC_ROUTE_4", "ROUTE 4"),
    ("MAPSEC_ROUTE_5", "ROUTE 5"),
    ("MAPSEC_ROUTE_6", "ROUTE 6"),
    ("MAPSEC_ROUTE_7", "ROUTE 7"),
    ("MAPSEC_ROUTE_8", "ROUTE 8"),
    ("MAPSEC_ROUTE_9", "ROUTE 9"),
    ("MAPSEC_ROUTE_10", "ROUTE 10"),
    ("MAPSEC_ROUTE_11", "ROUTE 11"),
    ("MAPSEC_ROUTE_12", "ROUTE 12"),
    ("MAPSEC_ROUTE_13", "ROUTE 13"),
    ("MAPSEC_ROUTE_14", "ROUTE 14"),
    ("MAPSEC_ROUTE_15", "ROUTE 15"),
    ("MAPSEC_ROUTE_16", "ROUTE 16"),
    ("MAPSEC_ROUTE_17", "ROUTE 17"),
    ("MAPSEC_ROUTE_18", "ROUTE 18"),
    ("MAPSEC_ROUTE_19", "ROUTE 19"),
    ("MAPSEC_ROUTE_20", "ROUTE 20"),
    ("MAPSEC_ROUTE_21", "ROUTE 21"),
    ("MAPSEC_ROUTE_22", "ROUTE 22"),
    ("MAPSEC_ROUTE_23", "ROUTE 23"),
    ("MAPSEC_ROUTE_24", "ROUTE 24"),
    ("MAPSEC_ROUTE_25", "ROUTE 25"),
    ("MAPSEC_VIRIDIAN_FOREST", "VIRIDIAN FOREST"),
    ("MAPSEC_MT_MOON", "MT. MOON"),
    ("MAPSEC_S_S_ANNE", "S.S. ANNE"),
    ("MAPSEC_UNDERGROUND_PATH", "UNDERGROUND PATH"),
    ("MAPSEC_UNDERGROUND_PATH_2", "UNDERGROUND PATH"),
    ("MAPSEC_DIGLETTS_CAVE", "DIGLETT'S CAVE"),
    ("MAPSEC_KANTO_VICTORY_ROAD", "VICTORY ROAD"),
    ("MAPSEC_ROCKET_HIDEOUT", "ROCKET HIDEOUT"),
    ("MAPSEC_SILPH_CO", "SILPH CO."),
    ("MAPSEC_POKEMON_MANSION", "POKéMON MANSION"),
    ("MAPSEC_KANTO_SAFARI_ZONE", "SAFARI ZONE"),
    ("MAPSEC_POKEMON_LEAGUE", "POKéMON LEAGUE"),
    ("MAPSEC_ROCK_TUNNEL", "ROCK TUNNEL"),
    ("MAPSEC_SEAFOAM_ISLANDS", "SEAFOAM ISLANDS"),
    ("MAPSEC_POKEMON_TOWER", "POKéMON TOWER"),
    ("MAPSEC_CERULEAN_CAVE", "CERULEAN CAVE"),
    ("MAPSEC_POWER_PLANT", "POWER PLANT"),
    ("MAPSEC_ONE_ISLAND", "ONE ISLAND"),
    ("MAPSEC_TWO_ISLAND", "TWO ISLAND"),
    ("MAPSEC_THREE_ISLAND", "THREE ISLAND"),
    ("MAPSEC_FOUR_ISLAND", "FOUR ISLAND"),
    ("MAPSEC_FIVE_ISLAND", "FIVE ISLAND"),
    ("MAPSEC_SEVEN_ISLAND", "SEVEN ISLAND"),
    ("MAPSEC_SIX_ISLAND", "SIX ISLAND"),
    ("MAPSEC_KINDLE_ROAD", "KINDLE ROAD"),
    ("MAPSEC_TREASURE_BEACH", "TREASURE BEACH"),
    ("MAPSEC_CAPE_BRINK", "CAPE BRINK"),
    ("MAPSEC_BOND_BRIDGE", "BOND BRIDGE"),
    ("MAPSEC_THREE_ISLE_PORT", "THREE ISLE PORT"),
    ("MAPSEC_SEVII_ISLE_6", "SEVII ISLE 6"),
    ("MAPSEC_SEVII_ISLE_7", "SEVII ISLE 7"),
    ("MAPSEC_SEVII_ISLE_8", "SEVII ISLE 8"),
    ("MAPSEC_SEVII_ISLE_9", "SEVII ISLE 9"),
    ("MAPSEC_RESORT_GORGEOUS", "RESORT GORGEOUS"),
    ("MAPSEC_WATER_LABYRINTH", "WATER LABYRINTH"),
    ("MAPSEC_FIVE_ISLE_MEADOW", "FIVE ISLE MEADOW"),
    ("MAPSEC_MEMORIAL_PILLAR", "MEMORIAL PILLAR"),
    ("MAPSEC_OUTCAST_ISLAND", "OUTCAST ISLAND"),
    ("MAPSEC_GREEN_PATH", "GREEN PATH"),
    ("MAPSEC_WATER_PATH", "WATER PATH"),
    ("MAPSEC_RUIN_VALLEY", "RUIN VALLEY"),
    ("MAPSEC_TRAINER_TOWER", "TRAINER TOWER"),
    ("MAPSEC_CANYON_ENTRANCE", "CANYON ENTRANCE"),
    ("MAPSEC_SEVAULT_CANYON", "SEVAULT CANYON"),
    ("MAPSEC_TANOBY_RUINS", "TANOBY RUINS"),
    ("MAPSEC_SEVII_ISLE_22", "SEVII ISLE 22"),
    ("MAPSEC_SEVII_ISLE_23", "SEVII ISLE 23"),
    ("MAPSEC_SEVII_ISLE_24", "SEVII ISLE 24"),
    ("MAPSEC_NAVEL_ROCK", "NAVEL ROCK"),
    ("MAPSEC_MT_EMBER", "MT. EMBER"),
    ("MAPSEC_BERRY_FOREST", "BERRY FOREST"),
    ("MAPSEC_ICEFALL_CAVE", "ICEFALL CAVE"),
    ("MAPSEC_ROCKET_WAREHOUSE", "ROCKET WAREHOUSE"),
    ("MAPSEC_TRAINER_TOWER_2", "TRAINER TOWER"),
    ("MAPSEC_DOTTED_HOLE", "DOTTED HOLE"),
    ("MAPSEC_LOST_CAVE", "LOST CAVE"),
    ("MAPSEC_PATTERN_BUSH", "PATTERN BUSH"),
    ("MAPSEC_ALTERING_CAVE", "ALTERING CAVE"),
    ("MAPSEC_TANOBY_CHAMBERS", "TANOBY CHAMBERS"),
    ("MAPSEC_THREE_ISLE_PATH", "THREE ISLE PATH"),
    ("MAPSEC_TANOBY_KEY", "TANOBY KEY"),
    ("MAPSEC_BIRTH_ISLAND", "BIRTH ISLAND"),
    ("MAPSEC_MONEAN_CHAMBER", "MONEAN CHAMBER"),
    ("MAPSEC_LIPTOO_CHAMBER", "LIPTOO CHAMBER"),
    ("MAPSEC_WEEPTH_CHAMBER", "WEEPTH CHAMBER"),
    ("MAPSEC_DILFORD_CHAMBER", "DILFORD CHAMBER"),
    ("MAPSEC_SCUFIB_CHAMBER", "SCUFIB CHAMBER"),
    ("MAPSEC_RIXY_CHAMBER", "RIXY CHAMBER"),
    ("MAPSEC_VIAPOIS_CHAMBER", "VIAPOIS CHAMBER"),
    ("MAPSEC_EMBER_SPA", "EMBER SPA"),
    ("MAPSEC_SPECIAL_AREA", "CELADON DEPT."),
    ("MAPSEC_NONE", ""),
];

/// The byte of a map's region section ("MAPSEC_ROUTE_1"); None for a name the table does not hold.
pub fn id_of(section: &str) -> Option<u8> {
    SECTIONS.iter().position(|s| s.0 == section).and_then(|i| u8::try_from(i).ok())
}

/// The name a sentence says for a byte ("ROUTE 1", "MT. MOON"); None past the table or for a section with no name.
pub fn name_of(id: u8) -> Option<String> {
    SECTIONS.get(usize::from(id)).map(|s| s.1).filter(|n| !n.is_empty()).map(str::to_string)
}

/// sGymCityMapSecs (quest_log_events.c 415): the map section of each gym's city, in the badges' order. The badge a departed gym's sentence asks about.
const GYM_CITIES: [&str; 8] = ["MAPSEC_PEWTER_CITY", "MAPSEC_CERULEAN_CITY", "MAPSEC_VERMILION_CITY", "MAPSEC_CELADON_CITY", "MAPSEC_FUCHSIA_CITY", "MAPSEC_SAFFRON_CITY", "MAPSEC_CINNABAR_ISLAND", "MAPSEC_VIRIDIAN_CITY"];

/// The number (0 to 7) of the badge whose gym stands in the city of a map section; None for any other section.
pub fn gym_badge_of(section: u8) -> Option<usize> {
    GYM_CITIES.iter().position(|c| id_of(c) == Some(section))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_firereds_own_numbering() {
        assert_eq!(id_of("MAPSEC_PALLET_TOWN"), Some(0x58), "KANTO_MAPSEC_START");
        assert_eq!(id_of("MAPSEC_NONE").map(usize::from), Some(SECTIONS.len() - 1));
        assert!(SECTIONS.len() <= 256);
        let mut seen = std::collections::HashSet::new();
        assert!(SECTIONS.iter().all(|s| s.0.starts_with("MAPSEC_") && seen.insert(s.0)), "no section twice");
    }

    #[test]
    fn a_section_goes_to_its_byte_and_back_as_the_name_the_region_map_says() {
        assert_eq!(name_of(id_of("MAPSEC_PALLET_TOWN").unwrap()).unwrap(), "PALLET TOWN");
        assert_eq!(name_of(id_of("MAPSEC_ROUTE_1").unwrap()).unwrap(), "ROUTE 1");
        assert_eq!(name_of(id_of("MAPSEC_MT_MOON").unwrap()).unwrap(), "MT. MOON");
        assert_eq!(name_of(0), None, "a Hoenn section has no name here");
        assert_eq!(id_of("MAPSEC_NOWHERE"), None);
        assert_eq!(name_of(255), None);
    }

    #[test]
    fn a_gym_city_gives_its_badge_in_the_games_order() {
        let cities = ["PEWTER_CITY", "CERULEAN_CITY", "VERMILION_CITY", "CELADON_CITY", "FUCHSIA_CITY", "SAFFRON_CITY", "CINNABAR_ISLAND", "VIRIDIAN_CITY"];
        for (badge, city) in cities.iter().enumerate() {
            assert_eq!(gym_badge_of(id_of(&format!("MAPSEC_{city}")).unwrap()), Some(badge), "{city}");
        }
        assert_eq!(gym_badge_of(id_of("MAPSEC_PALLET_TOWN").unwrap()), None);
        assert_eq!(gym_badge_of(id_of("MAPSEC_LAVENDER_TOWN").unwrap()), None);
        assert_eq!(gym_badge_of(255), None);
    }
}
