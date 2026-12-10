"""Reproducible, local import from a pinned pret checkout. Never executes guest code."""
import hashlib, json, pathlib, re, struct, subprocess

ROOT = pathlib.Path(__file__).resolve().parents[1]
REF = ROOT / 'reference/pokefirered'
REV = '037335f4c725d7c9aecdac87066f2002b4bd7e14'
NAMES = {
    'PalletTown': 'pallet', 'Route1': 'route1', 'PalletTown_PlayersHouse_1F': 'home',
    'PalletTown_PlayersHouse_2F': 'bedroom', 'PalletTown_RivalsHouse': 'rival_home',
    'PalletTown_ProfessorOaksLab': 'lab',
    'ViridianCity': 'viridian', 'ViridianCity_Mart': 'viridian_mart',
    'ViridianCity_PokemonCenter_1F': 'viridian_center', 'ViridianCity_PokemonCenter_2F': 'viridian_center_2f',
    'ViridianCity_House': 'viridian_house',
    'ViridianCity_School': 'viridian_school', 'ViridianCity_Gym': 'viridian_gym',
    'Route22': 'route22', 'Route22_NorthEntrance': 'route22_gate_north', 'Route2': 'route2',
    'Route2_ViridianForest_SouthEntrance': 'route2_gate_south',
    'ViridianForest': 'viridian_forest',
    'Route2_ViridianForest_NorthEntrance': 'route2_gate_north',
    'Route2_House': 'route2_house', 'Route2_EastBuilding': 'route2_gate_east',
    'PewterCity': 'pewter', 'PewterCity_Gym': 'pewter_gym',
    'PewterCity_Mart': 'pewter_mart', 'PewterCity_PokemonCenter_1F': 'pewter_center',
    'PewterCity_PokemonCenter_2F': 'pewter_center_2f',
    'PewterCity_Museum_1F': 'pewter_museum', 'PewterCity_Museum_2F': 'pewter_museum_2f',
    'PewterCity_House1': 'pewter_house1',
    'PewterCity_House2': 'pewter_house2',
    'Route3': 'route3', 'Route4': 'route4', 'Route4_PokemonCenter_1F': 'route4_center',
    'Route4_PokemonCenter_2F': 'route4_center_2f',
    'MtMoon_1F': 'mt_moon_1f', 'MtMoon_B1F': 'mt_moon_b1f', 'MtMoon_B2F': 'mt_moon_b2f',
    'CeruleanCity': 'cerulean', 'CeruleanCity_Gym': 'cerulean_gym',
    'CeruleanCity_BikeShop': 'cerulean_bike_shop',
    'CeruleanCity_House1': 'cerulean_house1', 'CeruleanCity_House2': 'cerulean_house2',
    'CeruleanCity_House3': 'cerulean_house3', 'CeruleanCity_House4': 'cerulean_house4',
    'CeruleanCity_House5': 'cerulean_house5', 'CeruleanCity_Mart': 'cerulean_mart',
    'CeruleanCity_PokemonCenter_1F': 'cerulean_center',
    'Route24': 'route24', 'Route25': 'route25', 'Route25_SeaCottage': 'route25_sea_cottage',
    'Route5': 'route5', 'Route5_PokemonDayCare': 'route5_daycare',
    'Route5_SouthEntrance': 'route5_gate_south',
    'UndergroundPath_NorthEntrance': 'underground_path_north_entrance',
    'UndergroundPath_NorthSouthTunnel': 'underground_path_tunnel',
    'UndergroundPath_SouthEntrance': 'underground_path_south_entrance',
    'Route6': 'route6', 'Route6_NorthEntrance': 'route6_gate_north',
    'VermilionCity': 'vermilion', 'VermilionCity_Gym': 'vermilion_gym',
    'VermilionCity_PokemonCenter_1F': 'vermilion_center',
    'VermilionCity_Mart': 'vermilion_mart',
    'VermilionCity_PokemonFanClub': 'vermilion_fan_club',
    'VermilionCity_House1': 'vermilion_house1',
    'VermilionCity_House2': 'vermilion_house2',
    'VermilionCity_House3': 'vermilion_house3',
    'SSAnne_Exterior': 'ssanne_exterior',
    'DiglettsCave_NorthEntrance': 'digletts_cave_north_entrance',
    'DiglettsCave_B1F': 'digletts_cave_b1f',
    'DiglettsCave_SouthEntrance': 'digletts_cave_south_entrance',
    'Route11': 'route11',
    'Route11_EastEntrance_1F': 'route11_gate_1f',
    'Route11_EastEntrance_2F': 'route11_gate_2f',
    'SSAnne_1F_Corridor': 'ssanne_1f_corridor',
    'SSAnne_1F_Room1': 'ssanne_1f_room1',
    'SSAnne_1F_Room2': 'ssanne_1f_room2',
    'SSAnne_1F_Room3': 'ssanne_1f_room3',
    'SSAnne_1F_Room4': 'ssanne_1f_room4',
    'SSAnne_1F_Room5': 'ssanne_1f_room5',
    'SSAnne_1F_Room6': 'ssanne_1f_room6',
    'SSAnne_1F_Room7': 'ssanne_1f_room7',
    'SSAnne_2F_Corridor': 'ssanne_2f_corridor',
    'SSAnne_2F_Room1': 'ssanne_2f_room1',
    'SSAnne_2F_Room2': 'ssanne_2f_room2',
    'SSAnne_2F_Room3': 'ssanne_2f_room3',
    'SSAnne_2F_Room4': 'ssanne_2f_room4',
    'SSAnne_2F_Room5': 'ssanne_2f_room5',
    'SSAnne_2F_Room6': 'ssanne_2f_room6',
    'SSAnne_3F_Corridor': 'ssanne_3f_corridor',
    'SSAnne_B1F_Corridor': 'ssanne_b1f_corridor',
    'SSAnne_B1F_Room1': 'ssanne_b1f_room1',
    'SSAnne_B1F_Room2': 'ssanne_b1f_room2',
    'SSAnne_B1F_Room3': 'ssanne_b1f_room3',
    'SSAnne_B1F_Room4': 'ssanne_b1f_room4',
    'SSAnne_B1F_Room5': 'ssanne_b1f_room5',
    'SSAnne_Deck': 'ssanne_deck',
    'SSAnne_Kitchen': 'ssanne_kitchen',
    'SSAnne_CaptainsOffice': 'ssanne_captains_office',
    'Route9': 'route9',
    'Route10': 'route10',
    'Route10_PokemonCenter_1F': 'route10_center',
    'RockTunnel_1F': 'rock_tunnel_1f',
    'RockTunnel_B1F': 'rock_tunnel_b1f',
    'LavenderTown': 'lavender',
    'LavenderTown_PokemonCenter_1F': 'lavender_center',
    'LavenderTown_Mart': 'lavender_mart',
    'LavenderTown_VolunteerPokemonHouse': 'lavender_volunteer_house',
    'LavenderTown_House1': 'lavender_house1',
    'LavenderTown_House2': 'lavender_house2',
    'PokemonTower_1F': 'pokemon_tower_1f',
    'PokemonTower_2F': 'pokemon_tower_2f',
    'PokemonTower_3F': 'pokemon_tower_3f',
    'PokemonTower_4F': 'pokemon_tower_4f',
    'PokemonTower_5F': 'pokemon_tower_5f',
    'PokemonTower_6F': 'pokemon_tower_6f',
    'PokemonTower_7F': 'pokemon_tower_7f',
    'PowerPlant': 'power_plant',
    'CeladonCity': 'celadon',
    'CeladonCity_Gym': 'celadon_gym',
    'CeladonCity_DepartmentStore_1F': 'celadon_dept_store_1f',
    'CeladonCity_DepartmentStore_2F': 'celadon_dept_store_2f',
    'CeladonCity_DepartmentStore_3F': 'celadon_dept_store_3f',
    'CeladonCity_DepartmentStore_4F': 'celadon_dept_store_4f',
    'CeladonCity_DepartmentStore_5F': 'celadon_dept_store_5f',
    'CeladonCity_DepartmentStore_Roof': 'celadon_dept_store_roof',
    'CeladonCity_DepartmentStore_Elevator': 'celadon_dept_store_elevator',
    'CeladonCity_GameCorner': 'celadon_game_corner',
    'CeladonCity_GameCorner_PrizeRoom': 'celadon_prize_room',
    'RocketHideout_B1F': 'rocket_hideout_b1f',
    'RocketHideout_B2F': 'rocket_hideout_b2f',
    'RocketHideout_B3F': 'rocket_hideout_b3f',
    'RocketHideout_B4F': 'rocket_hideout_b4f',
    'RocketHideout_Elevator': 'rocket_hideout_elevator',
    'CeladonCity_Condominiums_1F': 'celadon_condo_1f',
    'CeladonCity_Condominiums_2F': 'celadon_condo_2f',
    'CeladonCity_Condominiums_3F': 'celadon_condo_3f',
    'CeladonCity_Condominiums_Roof': 'celadon_condo_roof',
    'CeladonCity_Condominiums_RoofRoom': 'celadon_condo_roof_room',
    'CeladonCity_Hotel': 'celadon_hotel',
    'CeladonCity_PokemonCenter_1F': 'celadon_center',
    'CeladonCity_Restaurant': 'celadon_restaurant',
    'CeladonCity_House1': 'celadon_house1',
    'Route7': 'route7',
    'Route7_EastEntrance': 'route7_gate_east',
    'Route8': 'route8',
    'Route8_WestEntrance': 'route8_gate_west',
    'UndergroundPath_EastEntrance': 'underground_path_east_entrance',
    'UndergroundPath_EastWestTunnel': 'underground_path_east_west_tunnel',
    'UndergroundPath_WestEntrance': 'underground_path_west_entrance',
    'Route16': 'route16',
    'Route16_House': 'route16_house',
    'Route16_NorthEntrance_1F': 'route16_gate_1f',
    'Route16_NorthEntrance_2F': 'route16_gate_2f',
    'Route17': 'route17',
    'Route18': 'route18',
    'Route18_EastEntrance_1F': 'route18_gate_1f',
    'Route18_EastEntrance_2F': 'route18_gate_2f',
    'Route12': 'route12',
    'Route12_FishingHouse': 'route12_fishing_house',
    'Route12_NorthEntrance_1F': 'route12_gate_1f',
    'Route12_NorthEntrance_2F': 'route12_gate_2f',
    'Route13': 'route13',
    'Route14': 'route14',
    'Route15': 'route15',
    'Route15_WestEntrance_1F': 'route15_gate_1f',
    'Route15_WestEntrance_2F': 'route15_gate_2f',
    'FuchsiaCity': 'fuchsia',
    'FuchsiaCity_Gym': 'fuchsia_gym',
    'FuchsiaCity_House1': 'fuchsia_house1',
    'FuchsiaCity_House2': 'fuchsia_house2',
    'FuchsiaCity_House3': 'fuchsia_house3',
    'FuchsiaCity_Mart': 'fuchsia_mart',
    'FuchsiaCity_PokemonCenter_1F': 'fuchsia_center',
    'FuchsiaCity_SafariZone_Entrance': 'safari_zone_entrance',
    'FuchsiaCity_SafariZone_Office': 'safari_zone_office',
    'FuchsiaCity_WardensHouse': 'safari_wardens_house',
    'SafariZone_Center': 'safari_zone_center',
    'SafariZone_Center_RestHouse': 'safari_center_rest_house',
    'SafariZone_East': 'safari_zone_east',
    'SafariZone_East_RestHouse': 'safari_east_rest_house',
    'SafariZone_North': 'safari_zone_north',
    'SafariZone_North_RestHouse': 'safari_north_rest_house',
    'SafariZone_West': 'safari_zone_west',
    'SafariZone_West_RestHouse': 'safari_west_rest_house',
    'SafariZone_SecretHouse': 'safari_secret_house',
    # 0.19.0 (stretches 6 and 7): Saffron City and its buildings (the Center's and the Cable Club's 2F is left out, as in every
    # Center), the roads' stand-in map Saffron City_Connection, Silph Co., Routes 19 to 21, the Seafoam Islands, Cinnabar Island with
    # its Lab, and the Pokemon Mansion. Route19_UnusedHouse is never linked to (like Route6_UnusedHouse).
    'SaffronCity': 'saffron',
    'SaffronCity_Connection': 'saffron_connection',
    'SaffronCity_CopycatsHouse_1F': 'saffron_copycat_1f',
    'SaffronCity_CopycatsHouse_2F': 'saffron_copycat_2f',
    'SaffronCity_Dojo': 'saffron_dojo',
    'SaffronCity_Gym': 'saffron_gym',
    'SaffronCity_House': 'saffron_house',
    'SaffronCity_Mart': 'saffron_mart',
    'SaffronCity_MrPsychicsHouse': 'saffron_mr_psychic',
    'SaffronCity_PokemonCenter_1F': 'saffron_center',
    'SaffronCity_PokemonTrainerFanClub': 'saffron_fan_club',
    'SilphCo_1F': 'silph_co_1f',
    'SilphCo_2F': 'silph_co_2f',
    'SilphCo_3F': 'silph_co_3f',
    'SilphCo_4F': 'silph_co_4f',
    'SilphCo_5F': 'silph_co_5f',
    'SilphCo_6F': 'silph_co_6f',
    'SilphCo_7F': 'silph_co_7f',
    'SilphCo_8F': 'silph_co_8f',
    'SilphCo_9F': 'silph_co_9f',
    'SilphCo_10F': 'silph_co_10f',
    'SilphCo_11F': 'silph_co_11f',
    'SilphCo_Elevator': 'silph_co_elevator',
    'Route19': 'route19',
    'Route20': 'route20',
    'Route21_North': 'route21_north',
    'Route21_South': 'route21_south',
    'SeafoamIslands_1F': 'seafoam_islands_1f',
    'SeafoamIslands_B1F': 'seafoam_islands_b1f',
    'SeafoamIslands_B2F': 'seafoam_islands_b2f',
    'SeafoamIslands_B3F': 'seafoam_islands_b3f',
    'SeafoamIslands_B4F': 'seafoam_islands_b4f',
    'CinnabarIsland': 'cinnabar_island',
    'CinnabarIsland_Gym': 'cinnabar_gym',
    'CinnabarIsland_Mart': 'cinnabar_mart',
    'CinnabarIsland_PokemonCenter_1F': 'cinnabar_center',
    'CinnabarIsland_PokemonLab_Entrance': 'cinnabar_lab_entrance',
    'CinnabarIsland_PokemonLab_ExperimentRoom': 'cinnabar_lab_experiment_room',
    'CinnabarIsland_PokemonLab_Lounge': 'cinnabar_lab_lounge',
    'CinnabarIsland_PokemonLab_ResearchRoom': 'cinnabar_lab_research_room',
    'PokemonMansion_1F': 'pokemon_mansion_1f',
    'PokemonMansion_2F': 'pokemon_mansion_2f',
    'PokemonMansion_3F': 'pokemon_mansion_3f',
    'PokemonMansion_B1F': 'pokemon_mansion_b1f',
    # 0.21.0 (stretch 8): Route 23, Victory Road (3 floors), the Indigo Plateau with its Center, the Elite Four's rooms, the Champion's room and
    # the Hall of Fame. Route 22 and its gate and the Viridian Gym were already in. Route23_UnusedHouse is never linked to.
    'Route23': 'route23',
    'VictoryRoad_1F': 'victory_road_1f',
    'VictoryRoad_2F': 'victory_road_2f',
    'VictoryRoad_3F': 'victory_road_3f',
    'IndigoPlateau_Exterior': 'indigo_plateau',
    'IndigoPlateau_PokemonCenter_1F': 'indigo_center',
    'IndigoPlateau_PokemonCenter_2F': 'indigo_center_2f',
    'PokemonLeague_LoreleisRoom': 'league_lorelei',
    'PokemonLeague_BrunosRoom': 'league_bruno',
    'PokemonLeague_AgathasRoom': 'league_agatha',
    'PokemonLeague_LancesRoom': 'league_lance',
    'PokemonLeague_ChampionsRoom': 'league_champion',
    'PokemonLeague_HallOfFame': 'hall_of_fame',
    # 0.24.0: Cerulean Cave (Cerulean City's warp 7 leads in; MEWTWO waits on the B1F, MEWTWONITE X and Y are given there).
    'CeruleanCave_1F': 'cerulean_cave_1f',
    'CeruleanCave_2F': 'cerulean_cave_2f',
    'CeruleanCave_B1F': 'cerulean_cave_b1f',
    # 0.19.0 (the first Sevii visit): One, Two and Three Island with their buildings and harbours, Kindle Road, Treasure Beach, Cape Brink,
    # Bond Bridge, the Berry Forest, Three Isle Port and every floor of Mt. Ember (the Pokemon Centers' 2F is left out, as in every Center;
    # Three Isle Port's Dunsparce Tunnel is the Rockets' story, a later visit).
    'OneIsland': 'one_island',
    'OneIsland_Harbor': 'one_island_harbor',
    'OneIsland_House1': 'one_island_house1',
    'OneIsland_House2': 'one_island_house2',
    'OneIsland_KindleRoad': 'kindle_road',
    'OneIsland_KindleRoad_EmberSpa': 'kindle_road_ember_spa',
    'OneIsland_PokemonCenter_1F': 'one_island_center',
    'OneIsland_TreasureBeach': 'treasure_beach',
    'TwoIsland': 'two_island',
    'TwoIsland_Harbor': 'two_island_harbor',
    'TwoIsland_House': 'two_island_house',
    'TwoIsland_JoyfulGameCorner': 'two_island_game_corner',
    'TwoIsland_PokemonCenter_1F': 'two_island_center',
    'TwoIsland_CapeBrink': 'cape_brink',
    'TwoIsland_CapeBrink_House': 'cape_brink_house',
    'ThreeIsland': 'three_island',
    'ThreeIsland_Harbor': 'three_island_harbor',
    'ThreeIsland_House1': 'three_island_house1',
    'ThreeIsland_House2': 'three_island_house2',
    'ThreeIsland_House3': 'three_island_house3',
    'ThreeIsland_House4': 'three_island_house4',
    'ThreeIsland_House5': 'three_island_house5',
    'ThreeIsland_Mart': 'three_island_mart',
    'ThreeIsland_PokemonCenter_1F': 'three_island_center',
    'ThreeIsland_BerryForest': 'berry_forest',
    'ThreeIsland_BondBridge': 'bond_bridge',
    'ThreeIsland_Port': 'three_isle_port',
    'MtEmber_Exterior': 'mt_ember_exterior',
    'MtEmber_RubyPath_1F': 'mt_ember_ruby_path_1f',
    'MtEmber_RubyPath_B1F': 'mt_ember_ruby_path_b1f',
    'MtEmber_RubyPath_B1F_Stairs': 'mt_ember_ruby_path_b1f_stairs',
    'MtEmber_RubyPath_B2F': 'mt_ember_ruby_path_b2f',
    'MtEmber_RubyPath_B2F_Stairs': 'mt_ember_ruby_path_b2f_stairs',
    'MtEmber_RubyPath_B3F': 'mt_ember_ruby_path_b3f',
    'MtEmber_RubyPath_B4F': 'mt_ember_ruby_path_b4f',
    'MtEmber_RubyPath_B5F': 'mt_ember_ruby_path_b5f',
    'MtEmber_Summit': 'mt_ember_summit',
    'MtEmber_SummitPath_1F': 'mt_ember_summit_path_1f',
    'MtEmber_SummitPath_2F': 'mt_ember_summit_path_2f',
    'MtEmber_SummitPath_3F': 'mt_ember_summit_path_3f',
    # 0.23.0 (the Sevii Islands, islands 4 to 7): Four, Five, Six and Seven Island with their buildings and harbours, the Icefall Cave, Five Isle
    # Meadow, the Rocket Warehouse, Memorial Pillar, the Water Labyrinth, Resort Gorgeous, the Lost Cave, Six Island's Dotted Hole, Ruin Valley,
    # Pattern Bush, Green Path, Outcast Island, Water Path and the Altering Cave, Seven Island's Tanoby Ruins and chambers, Sevault Canyon, the
    # Canyon Entrance and the Trainer Tower with its lobby and floors (the Pokemon Centers' 2F is left out, as in every Center; SevenIsland_UnusedHouse
    # has no warp and nothing leads to it; Navel Rock, Birth Island and the Prototype_SeviiIsle maps are not in FireRed's islands 4 to 7).
    'FourIsland': 'four_island',
    'FourIsland_Harbor': 'four_island_harbor',
    'FourIsland_House1': 'four_island_house1',
    'FourIsland_House2': 'four_island_house2',
    'FourIsland_LoreleisHouse': 'four_island_lorelei_house',
    'FourIsland_Mart': 'four_island_mart',
    'FourIsland_PokemonCenter_1F': 'four_island_center',
    'FourIsland_PokemonDayCare': 'four_island_day_care',
    'FourIsland_IcefallCave_Entrance': 'icefall_cave_entrance',
    'FourIsland_IcefallCave_1F': 'icefall_cave_1f',
    'FourIsland_IcefallCave_B1F': 'icefall_cave_b1f',
    'FourIsland_IcefallCave_Back': 'icefall_cave_back',
    'FiveIsland': 'five_island',
    'FiveIsland_Harbor': 'five_island_harbor',
    'FiveIsland_House1': 'five_island_house1',
    'FiveIsland_House2': 'five_island_house2',
    'FiveIsland_PokemonCenter_1F': 'five_island_center',
    'FiveIsland_Meadow': 'five_isle_meadow',
    'FiveIsland_MemorialPillar': 'memorial_pillar',
    'FiveIsland_WaterLabyrinth': 'water_labyrinth',
    'FiveIsland_ResortGorgeous': 'resort_gorgeous',
    'FiveIsland_ResortGorgeous_House': 'resort_gorgeous_house',
    'FiveIsland_RocketWarehouse': 'rocket_warehouse',
    'FiveIsland_LostCave_Entrance': 'lost_cave_entrance',
    'FiveIsland_LostCave_Room1': 'lost_cave_room1',
    'FiveIsland_LostCave_Room2': 'lost_cave_room2',
    'FiveIsland_LostCave_Room3': 'lost_cave_room3',
    'FiveIsland_LostCave_Room4': 'lost_cave_room4',
    'FiveIsland_LostCave_Room5': 'lost_cave_room5',
    'FiveIsland_LostCave_Room6': 'lost_cave_room6',
    'FiveIsland_LostCave_Room7': 'lost_cave_room7',
    'FiveIsland_LostCave_Room8': 'lost_cave_room8',
    'FiveIsland_LostCave_Room9': 'lost_cave_room9',
    'FiveIsland_LostCave_Room10': 'lost_cave_room10',
    'FiveIsland_LostCave_Room11': 'lost_cave_room11',
    'FiveIsland_LostCave_Room12': 'lost_cave_room12',
    'FiveIsland_LostCave_Room13': 'lost_cave_room13',
    'FiveIsland_LostCave_Room14': 'lost_cave_room14',
    'SixIsland': 'six_island',
    'SixIsland_Harbor': 'six_island_harbor',
    'SixIsland_House': 'six_island_house',
    'SixIsland_Mart': 'six_island_mart',
    'SixIsland_PokemonCenter_1F': 'six_island_center',
    'SixIsland_DottedHole_1F': 'dotted_hole_1f',
    'SixIsland_DottedHole_B1F': 'dotted_hole_b1f',
    'SixIsland_DottedHole_B2F': 'dotted_hole_b2f',
    'SixIsland_DottedHole_B3F': 'dotted_hole_b3f',
    'SixIsland_DottedHole_B4F': 'dotted_hole_b4f',
    'SixIsland_DottedHole_SapphireRoom': 'dotted_hole_sapphire_room',
    'SixIsland_RuinValley': 'ruin_valley',
    'SixIsland_PatternBush': 'pattern_bush',
    'SixIsland_GreenPath': 'green_path',
    'SixIsland_OutcastIsland': 'outcast_island',
    'SixIsland_WaterPath': 'water_path',
    'SixIsland_WaterPath_House1': 'water_path_house1',
    'SixIsland_WaterPath_House2': 'water_path_house2',
    'SixIsland_AlteringCave': 'altering_cave',
    'SevenIsland': 'seven_island',
    'SevenIsland_Harbor': 'seven_island_harbor',
    'SevenIsland_House_Room1': 'seven_island_house_room1',
    'SevenIsland_House_Room2': 'seven_island_house_room2',
    'SevenIsland_Mart': 'seven_island_mart',
    'SevenIsland_PokemonCenter_1F': 'seven_island_center',
    'SevenIsland_SevaultCanyon_Entrance': 'sevault_canyon_entrance',
    'SevenIsland_SevaultCanyon': 'sevault_canyon',
    'SevenIsland_SevaultCanyon_House': 'sevault_canyon_house',
    'SevenIsland_SevaultCanyon_TanobyKey': 'tanoby_key',
    'SevenIsland_TanobyRuins': 'tanoby_ruins',
    'SevenIsland_TanobyRuins_MoneanChamber': 'tanoby_ruins_monean_chamber',
    'SevenIsland_TanobyRuins_LiptooChamber': 'tanoby_ruins_liptoo_chamber',
    'SevenIsland_TanobyRuins_WeepthChamber': 'tanoby_ruins_weepth_chamber',
    'SevenIsland_TanobyRuins_DilfordChamber': 'tanoby_ruins_dilford_chamber',
    'SevenIsland_TanobyRuins_ScufibChamber': 'tanoby_ruins_scufib_chamber',
    'SevenIsland_TanobyRuins_RixyChamber': 'tanoby_ruins_rixy_chamber',
    'SevenIsland_TanobyRuins_ViapoisChamber': 'tanoby_ruins_viapois_chamber',
    'SevenIsland_TrainerTower': 'seven_island_trainer_tower',
    'TrainerTower_Lobby': 'trainer_tower_lobby',
    'TrainerTower_1F': 'trainer_tower_1f',
    'TrainerTower_2F': 'trainer_tower_2f',
    'TrainerTower_3F': 'trainer_tower_3f',
    'TrainerTower_4F': 'trainer_tower_4f',
    'TrainerTower_5F': 'trainer_tower_5f',
    'TrainerTower_6F': 'trainer_tower_6f',
    'TrainerTower_7F': 'trainer_tower_7f',
    'TrainerTower_8F': 'trainer_tower_8f',
    'TrainerTower_Elevator': 'trainer_tower_elevator',
    'TrainerTower_Roof': 'trainer_tower_roof',
    # 0.24.0 (Navel Rock and Birth Island, the MYSTIC and AURORA TICKETs' islands): LUGIA's and HO-OH's mountain with its two paths and the
    # harbours, and DEOXYS's triangle.
    'NavelRock_Exterior': 'navel_rock_exterior',
    'NavelRock_Harbor': 'navel_rock_harbor',
    'NavelRock_1F': 'navel_rock_1f',
    'NavelRock_B1F': 'navel_rock_b1f',
    'NavelRock_Fork': 'navel_rock_fork',
    'NavelRock_Summit': 'navel_rock_summit',
    'NavelRock_Base': 'navel_rock_base',
    'NavelRock_SummitPath_2F': 'navel_rock_summit_path_2f',
    'NavelRock_SummitPath_3F': 'navel_rock_summit_path_3f',
    'NavelRock_SummitPath_4F': 'navel_rock_summit_path_4f',
    'NavelRock_SummitPath_5F': 'navel_rock_summit_path_5f',
    'NavelRock_BasePath_B1F': 'navel_rock_base_path_b1f',
    'NavelRock_BasePath_B2F': 'navel_rock_base_path_b2f',
    'NavelRock_BasePath_B3F': 'navel_rock_base_path_b3f',
    'NavelRock_BasePath_B4F': 'navel_rock_base_path_b4f',
    'NavelRock_BasePath_B5F': 'navel_rock_base_path_b5f',
    'NavelRock_BasePath_B6F': 'navel_rock_base_path_b6f',
    'NavelRock_BasePath_B7F': 'navel_rock_base_path_b7f',
    'NavelRock_BasePath_B8F': 'navel_rock_base_path_b8f',
    'NavelRock_BasePath_B9F': 'navel_rock_base_path_b9f',
    'NavelRock_BasePath_B10F': 'navel_rock_base_path_b10f',
    'NavelRock_BasePath_B11F': 'navel_rock_base_path_b11f',
    'BirthIsland_Exterior': 'birth_island_exterior',
    'BirthIsland_Harbor': 'birth_island_harbor',
    # Maps batch 3: the Pokemon Centers' 2F every Center has (a warp of each 1F leads up; these maps were left out) and Three Isle's Dunsparce Tunnel.
    'CeruleanCity_PokemonCenter_2F': 'cerulean_center_2f',
    'VermilionCity_PokemonCenter_2F': 'vermilion_center_2f',
    'Route10_PokemonCenter_2F': 'route10_center_2f',
    'LavenderTown_PokemonCenter_2F': 'lavender_center_2f',
    'CeladonCity_PokemonCenter_2F': 'celadon_center_2f',
    'FuchsiaCity_PokemonCenter_2F': 'fuchsia_center_2f',
    'SaffronCity_PokemonCenter_2F': 'saffron_center_2f',
    'CinnabarIsland_PokemonCenter_2F': 'cinnabar_center_2f',
    'OneIsland_PokemonCenter_2F': 'one_island_center_2f',
    'TwoIsland_PokemonCenter_2F': 'two_island_center_2f',
    'ThreeIsland_PokemonCenter_2F': 'three_island_center_2f',
    'FourIsland_PokemonCenter_2F': 'four_island_center_2f',
    'FiveIsland_PokemonCenter_2F': 'five_island_center_2f',
    'SixIsland_PokemonCenter_2F': 'six_island_center_2f',
    'SevenIsland_PokemonCenter_2F': 'seven_island_center_2f',
    'ThreeIsland_DunsparceTunnel': 'three_island_dunsparce_tunnel',
}
TILESETS = {
    'gTileset_General': 'primary/general', 'gTileset_PalletTown': 'secondary/pallet_town',
    'gTileset_Building': 'primary/building', 'gTileset_GenericBuilding1': 'secondary/generic_building_1',
    'gTileset_GenericBuilding2': 'secondary/generic_building_2', 'gTileset_Lab': 'secondary/lab',
    'gTileset_ViridianCity': 'secondary/viridian_city', 'gTileset_Mart': 'secondary/mart',
    'gTileset_PokemonCenter': 'secondary/pokemon_center', 'gTileset_School': 'secondary/school',
    'gTileset_ViridianGym': 'secondary/viridian_gym',
    'gTileset_ViridianForest': 'secondary/viridian_forest',
    'gTileset_PewterCity': 'secondary/pewter_city',
    'gTileset_PewterGym': 'secondary/pewter_gym',
    'gTileset_Museum': 'secondary/museum',
    'gTileset_CeruleanCity': 'secondary/cerulean_city',
    'gTileset_Cave': 'secondary/cave',
    'gTileset_CeruleanGym': 'secondary/cerulean_gym',
    'gTileset_BikeShop': 'secondary/bike_shop',
    'gTileset_SeaCottage': 'secondary/sea_cottage',
    'gTileset_BurgledHouse': 'secondary/burgled_house',
    'gTileset_VermilionCity': 'secondary/vermilion_city',
    'gTileset_VermilionGym': 'secondary/vermilion_gym',
    'gTileset_FanClubDaycare': 'secondary/fan_club_daycare',
    'gTileset_UndergroundPath': 'secondary/underground_path',
    'gTileset_DiglettsCave': 'secondary/digletts_cave',
    'gTileset_SSAnne': 'secondary/ss_anne',
    'gTileset_LavenderTown': 'secondary/lavender_town',
    'gTileset_RockTunnel': 'secondary/rock_tunnel',
    'gTileset_PokemonTower': 'secondary/pokemon_tower',
    'gTileset_PowerPlant': 'secondary/power_plant',
    'gTileset_CeladonCity': 'secondary/celadon_city',
    'gTileset_CeladonGym': 'secondary/celadon_gym',
    'gTileset_DepartmentStore': 'secondary/department_store',
    'gTileset_GameCorner': 'secondary/game_corner',
    'gTileset_SilphCo': 'secondary/silph_co',
    'gTileset_Condominiums': 'secondary/condominiums',
    'gTileset_RestaurantHotel': 'secondary/restaurant_hotel',
    'gTileset_FuchsiaCity': 'secondary/fuchsia_city',
    'gTileset_FuchsiaGym': 'secondary/fuchsia_gym',
    'gTileset_SafariZoneBuilding': 'secondary/safari_zone_building',
    'gTileset_SaffronCity': 'secondary/saffron_city',
    'gTileset_SaffronGym': 'secondary/saffron_gym',
    'gTileset_CinnabarIsland': 'secondary/cinnabar_island',
    'gTileset_CinnabarGym': 'secondary/cinnabar_gym',
    'gTileset_SeafoamIslands': 'secondary/seafoam_islands',
    'gTileset_PokemonMansion': 'secondary/pokemon_mansion',
    'gTileset_IndigoPlateau': 'secondary/indigo_plateau',
    'gTileset_PokemonLeague': 'secondary/pokemon_league',
    'gTileset_HallOfFame': 'secondary/hall_of_fame',
    'gTileset_CeruleanCave': 'secondary/cerulean_cave',
    'gTileset_SeviiIslands123': 'secondary/sevii_islands_123',
    'gTileset_IslandHarbor': 'secondary/island_harbor',
    'gTileset_MtEmber': 'secondary/mt_ember',
    'gTileset_BerryForest': 'secondary/berry_forest',
    'gTileset_SeviiIslands45': 'secondary/sevii_islands_45',
    'gTileset_SeviiIslands67': 'secondary/sevii_islands_67',
    'gTileset_NavelRock': 'secondary/navel_rock',
    'gTileset_TanobyRuins': 'secondary/tanoby_ruins',
    'gTileset_TrainerTower': 'secondary/trainer_tower',
}
assert subprocess.check_output(['git','-C',str(REF),'rev-parse','HEAD'], text=True).strip() == REV
layouts = {x['id']:x for x in json.loads((REF/'data/layouts/layouts.json').read_text())['layouts'] if 'id' in x}
# FireRed's LAYOUT_ constants number the table from 1 (tools/import_field.py writes constants/layouts.h the same way): the number a
# script's `setmaplayoutindex` carries.
layout_numbers = {x['id']:i for i,x in enumerate(json.loads((REF/'data/layouts/layouts.json').read_text())['layouts'],1) if 'id' in x}
# Each map's own song by its number (U1, MUSIC-U0-what-the-file-holds.md): always by number, never by
# FireRed's name for it (its "Fuchsia" song is Cerulean City's).
SONGS = {m.group(1): int(m.group(2)) for m in re.finditer(r'#define\s+(MUS_\w+)\s+(\d+)', (REF/'include/constants/songs.h').read_text())}
# MUS_NONE (0xFFFF) is a map with no song at all (Birth Island's): the game plays none there (music.rs MUS_NONE), not the stand-in 0 a song it cannot name gets.
SONGS['MUS_NONE'] = 0xFFFF
source_hashes = {}
def read(path):
    data=(REF/path).read_bytes();source_hashes[path]=hashlib.sha256(data).hexdigest();return data
def labels(text):
    return {m.group(1):m.group(2) for m in re.finditer(r'^(\w+)::\s*\n(.*?)(?=^\w+::|\Z)',text,re.M|re.S)}
texts={};scripts={}
for name in NAMES:
    for file,store in [('text.inc',texts),('scripts.inc',scripts)]:
        try:
            content = read(f'data/maps/{name}/{file}').decode()
        except FileNotFoundError:
            continue
        for label,body in labels(content).items():
            if file=='text.inc':
                fragments=re.findall(r'\.string "(.*)"',body)
                value=''.join(fragments).replace('\\n','\n').replace('\\l','\n').replace('$','')
                store[label]=value.replace('{PLAYER}','RED').replace('{RIVAL}','BLUE').split('\\p')
            else:store[label]=body
def first_text(script):
    body=scripts.get(script,'')
    m=re.search(r'(?:msgbox|message)\s+(\w+)',body)
    return texts.get(m[1],[]) if m else []

# Which metatiles draw a tree (design WORLD-reads-as-it-plays WR-3, W2), worked out from the tile data so no
# tileset's numbers are written by hand. The one anchor is FireRed's own tree: the general tileset's tree
# metatiles, the 2x2 trees every route is lined with (data/tilesets/primary/general/metatiles.bin; the game drew
# these numbers as trees before W2). A metatile's "tree layer" is its upper layer, or its lower layer when the upper
# draws nothing (an all-zero layer). A metatile is a tree when its tree layer is, tile for tile, the tree layer of
# one of the anchor's metatiles: the same four tile numbers with the same flips (any palette), where a blank tile
# (tile 0) of it may stand for the anchor's as long as at least 3 of the 4 are the same (is_tree_layer). The anchor's layers
# draw primary tiles only (numbers under 640), which every tileset shares, so the same numbers are the same
# picture, whatever ground the metatile draws under it.
TREE_ANCHOR=[0x0e,0x0f,0x1c,0x1d,0x1e,0x1f,0x14,0x15,0x16,0x17,0x24,0x25,0x26,0x27]
def metatile_layers(folder):
    data=read('data/tilesets/'+folder+'/metatiles.bin')
    return [struct.unpack_from('<8H',data,i*16) for i in range(len(data)//16)]
def tree_layer(refs):
    upper=tuple(r&0xfff for r in refs[4:8]);lower=tuple(r&0xfff for r in refs[0:4])
    return lower if all((r&0x3ff)==0 for r in upper) else upper
TREE_LAYERS={tree_layer(metatile_layers('primary/general')[i]) for i in TREE_ANCHOR}
assert all(t&0x3ff<640 for layer in TREE_LAYERS for t in layer)
def is_tree_layer(layer):
    """A tree layer matches an anchor's when every tile of it that is not blank (tile 0) is the anchor's, tile for
    tile, and at least 3 of the 4 are: a tree's right half whose top-right tile is left blank (0xb5 in the general
    tileset) is still the tree (the build session's review, F1)."""
    for anchor in TREE_LAYERS:
        same=sum(1 for t,a in zip(layer,anchor) if t==a)
        if same>=3 and all(t==a or (t&0x3ff)==0 for t,a in zip(layer,anchor)):
            return True
    return False
_trees={}
def door_metatiles():
    """FireRed's door table (src/field_door.c sDoorGraphics) as the metatile numbers it names, by the sound its door makes: GetDoorGraphics
    finds a warp door's animation by the metatile at its cell, GetDoorSoundEffect (field_door.c) says SE_SLIDING_DOOR for DOOR_SOUND_SLIDING and
    SE_DOOR for DOOR_SOUND_NORMAL. A metatile in neither list has no door animation. The labels are include/constants/metatile_labels.h's."""
    labels_h={m.group(1):int(m.group(2),16) for m in re.finditer(r'^#define\s+(METATILE_\w+)\s+(0x[0-9A-Fa-f]+)',read('include/constants/metatile_labels.h').decode('utf-8'),re.M)}
    out=dict(normal=[],sliding=[])
    for label,sound in re.findall(r'^\s*\{(METATILE_\w+),\s*DOOR_SOUND_(NORMAL|SLIDING),',read('src/field_door.c').decode('utf-8'),re.M):
        out[sound.lower()].append(labels_h[label])
    rows=re.findall(r'^\s*\{METATILE_\w+,',read('src/field_door.c').decode('utf-8'),re.M)
    if len(rows)!=len(out['normal'])+len(out['sliding']) or not rows:
        raise ValueError(f"src/field_door.c: sDoorGraphics has {len(rows)} rows, {len(out['normal'])+len(out['sliding'])} of them read with a sound DOOR_SOUND_NORMAL or DOOR_SOUND_SLIDING")
    return {k:sorted(set(v)) for k,v in out.items()}
DOOR_METATILES=door_metatiles()
def tree_metatiles(primary,secondary):
    """Every metatile number of a map with these two tilesets that draws a tree (secondary numbers from 640)."""
    key=(primary,secondary)
    if key not in _trees:
        out=[i for i,refs in enumerate(metatile_layers(primary)) if is_tree_layer(tree_layer(refs))]
        out+=[640+i for i,refs in enumerate(metatile_layers(secondary)) if is_tree_layer(tree_layer(refs))]
        _trees[key]=out
    return _trees[key]

# What FireRed draws on the blocked cells nothing of the area shows (D-716, no size cut), by kind: 'stone' is FireRed's own block (a wall,
# window or roof panel, a pillar, a rock or cliff face, a fountain's rim: the kit's stone), 'fence' a post or a railing (the place's fence),
# 'bush' a round bush or a hedge (the kit's bush on its own cell, full size: world_fill.rs Filler::RoundBush). Worked out as the trees are:
# a metatile is of a kind when its drawn layer is, tile for tile and flip for flip (any palette), one of the kind's anchors. The anchors are the metatile numbers the census (tools/world_gaps_report.py
# `unclassified`, D-703 and D-716) found those cells to be, per tileset, each looked at in FireRed's own tiles (a secondary tileset's numbers
# start at 640; here they are given from 0). A blocked cell of no kind draws nothing and the census lists it (world_fill.rs fillers).
KIND_ANCHORS={
    'stone':{'primary/general':[6,7,52,54,55,60,63,66,67,68,69,70,76,77,78,86,92,100,101,102,104,105,106,107,108,109,111,112,113,114,115,117,
                                120,121,122,123,124,125,128,129,130,136,138,141,142,144,146,152,153,154,158,159,160,161,162,168,170,178,179,183,
                                186,187,271,279,287,315,368,369,387,388,389,392,393,394,400,402,437,439,497,498,499,500,527,535,542,543],
             'secondary/celadon_city':[8,9,10,13,14,15,16,17,18,21,22,23,25,26,27,28,29,30,31,80,81,82,83,84,85,96,97,98,99,100,104,105,106,107,
                                       108,111,112,113,114,115,116,119,120,121,122,123,124,128,129,130,131,136,137,138,139,144],
             'secondary/cerulean_city':[17,18,19,20,40,41,42,48,49,50,54,55,56,62,69,77,87,95,110,111,120,133],
             'secondary/indigo_plateau':[12,13,14,20,21,23,24,25,28,29,31,32,33,45,53,56,71,73,74,111],
             'secondary/lavender_town':[40,48,49,50,53,54,55,56,57,62,63,64,65,70,71,72,73,74,77,78,79,81,82,83,86,89,135,157,180,205,216,217],
             'secondary/vermilion_city':[17,18,19,36,40,41,42,63,84,86,92,94,124],
             'secondary/fuchsia_city':[5,6,32,33],
             'secondary/viridian_city':[53,54,55],
             'secondary/pewter_city':[9,14],
             'secondary/saffron_city':[8,9,14,16,20,24,28,29,36,162,165],
             'secondary/pallet_town':[51,52,59,60,68,69,76,77]},
    'fence':{'primary/general':[223,230,233,234,238,239,240,241,242,243,244,245,246,247,252,253,309,310],
             'secondary/cerulean_city':[5,6,85,103],
             'secondary/lavender_town':[88,182,183,190,191,204],
             'secondary/celadon_city':[165,166,183,211,212],
             'secondary/vermilion_city':[8]},
    # The general tileset's metatile 5 is the green round bush a city's hedge beds are made of.
    'bush':{'primary/general':[5,317,318,319,326,333,343],
            'secondary/pewter_city':[6],
            'secondary/fuchsia_city':[116,117,126],
            'secondary/indigo_plateau':[65]},
}
_kinds={}
# A primary anchor's layer draws primary tiles only (numbers under 640), so the same numbers are the same picture in every secondary tileset
# of a map with that primary tileset (and in no other primary: building's tile 130 is not general's); a secondary anchor's layer uses the
# secondary's own tiles, so it is matched in its own tileset alone.
assert all(t&0x3ff<640 for kind in KIND_ANCHORS.values() for name,anchors in kind.items() if name.startswith('primary/')
           for i in anchors for t in tree_layer(metatile_layers(name)[i]))
def kind_metatiles(kind,primary,secondary):
    """Every metatile number of a map with these two tilesets that draws `kind` (a KIND_ANCHORS key; secondary numbers from 640)."""
    key=(kind,primary,secondary)
    if key not in _kinds:
        anchors=KIND_ANCHORS[kind]
        shared={tree_layer(metatile_layers(n)[i]) for n in anchors if n==primary for i in anchors[n]}
        out=[]
        for base,name in ((0,primary),(640,secondary)):
            own={tree_layer(metatile_layers(name)[i]) for i in anchors.get(name,[])}
            out+=[base+i for i,refs in enumerate(metatile_layers(name)) if tree_layer(refs) in (shared|own)]
        _kinds[key]=out
    return _kinds[key]

def decode_layout(layout):
    """One layout's cells and what is read from them: behaviours, terrains, encounter types and the tile letters."""
    width=layout['width'];height=layout['height']
    raw=read(layout['blockdata_filepath']);words=list(struct.unpack(f'<{width*height}H',raw))
    attrs=[]
    for symbol in [layout['primary_tileset'],layout['secondary_tileset']]:
        data=read('data/tilesets/'+TILESETS[symbol]+'/metatile_attributes.bin')
        attrs.append(struct.unpack(f'<{len(data)//4}I',data))
    behaviors=[attrs[0][v&1023]&511 if (v&1023)<640 else attrs[1][(v&1023)-640]&511 for v in words]
    # The metatile's terrain (bits 9 to 13 of its attribute word): FireRed's TILE_TERRAIN_WATER (2, and the waterfall's 3) is what
    # CanFish and the surfing check read (item_use.c, field_player_avatar.c MetatileAtCoordsIsWaterTile).
    terrains=[((attrs[0][v&1023] >> 9) & 31) if (v&1023)<640 else ((attrs[1][(v&1023)-640] >> 9) & 31) for v in words]
    encounter_types=[((attrs[0][v&1023] >> 24) & 7) if (v&1023)<640 else ((attrs[1][(v&1023)-640] >> 24) & 7) for v in words]
    rows=[]
    for y in range(height):
        row=''
        for x in range(width):
            i=y*width+x;word=words[i];mid=word&1023;b=behaviors[i]
            row+=('W' if b in [0x10,0x11,0x12,0x15] else 'g' if b==2 else 'L' if b in [0x38,0x39,0x3a,0x3b] else
                  'X' if (word>>10)&3 else 'p' if mid in [1,4,0x20,0x21,0x28,0x29] else '.')
        rows.append(row)
    return dict(cells=words,behaviors=behaviors,terrains=terrains,encounter_types=encounter_types,tiles=rows)
def second_layouts(name,original):
    """The layouts a map's own scripts switch to (setmaplayoutindex: the Seafoam Islands' stopped currents), by the name FireRed's
    layout id has after the map's own (CURRENT_STOPPED). Same size and tilesets as the first: the switch is in place."""
    try:text=read(f'data/maps/{name}/scripts.inc').decode()
    except FileNotFoundError:return []
    first=layouts[original['layout']];out=[]
    # SevenIsland_House_Room1's DOOR_OPEN layout is the e-Reader trainer's visit (OnTransition: ValidateEReaderTrainer, which this game never
    # passes: no e-Reader) and draws another secondary tileset (GenericBuilding2, not the Seafoam one): not an in-place switch, not kept.
    if name=='SevenIsland_House_Room1':return []
    for lid in dict.fromkeys(re.findall(r'setmaplayoutindex\s+(LAYOUT_\w+)',text)):
        assert lid.startswith(original['layout']+'_'),(name,lid)
        other=layouts[lid]
        assert all(other[k]==first[k] for k in ('width','height','primary_tileset','secondary_tileset')),(name,lid)
        out.append(dict(name=lid[len(original['layout'])+1:].lower(),id=layout_numbers[lid],**decode_layout(other)))
    # The Trainer Tower's floors: trainer_tower.c's sFloorLayouts gives each floor its three layouts (singles, doubles, knockout) and
    # SetCurrentMapLayout switches among them as the challenge starts; the floor's own is the first, the other two are kept here.
    # The Tower's scripts are closed in 0.23.0 (the Tower is 0.24.0): the layouts are kept as they are, nobody switches to them yet.
    if name.startswith('TrainerTower_'):
        table=read('src/trainer_tower.c').decode()
        table=table[table.index('sFloorLayouts'):]
        for row in re.findall(r'\{(LAYOUT_\w+),\s*(LAYOUT_\w+),\s*(LAYOUT_\w+)\}',table[:table.index('};')]):
            if row[0]==original['layout']:
                for lid in row[1:]:
                    assert lid.startswith(original['layout']+'_'),(name,lid)
                    other=layouts[lid]
                    assert all(other[k]==first[k] for k in ('width','height','primary_tileset','secondary_tileset')),(name,lid)
                    out.append(dict(name=lid[len(original['layout'])+1:].lower(),id=layout_numbers[lid],**decode_layout(other)))
    return out
maps=[]; originals={}
for name,id in NAMES.items():
    original=json.loads(read(f'data/maps/{name}/map.json'))
    originals[id]=original
    layout=layouts[original['layout']]; width=layout['width'];height=layout['height']
    decoded=decode_layout(layout)
    words=decoded['cells'];behaviors=decoded['behaviors'];terrains=decoded['terrains'];encounter_types=decoded['encounter_types'];rows=decoded['tiles']
    npcs=[]
    for local_id,n in enumerate(original['object_events'],1):
        if n.get('type') == 'clone': continue
        script=n.get('script', '');lines=first_text(script)
        if script=='PalletTown_EventScript_SignLady':lines=texts['PalletTown_Text_RaisingMonsToo']
        if id=='home':lines=texts['PalletTown_PlayersHouse_1F_Text_YouShouldTakeQuickRest']+texts['PalletTown_PlayersHouse_1F_Text_LookingGreatTakeCare']
        npcs.append(dict(at=[n['x'],n['y']],name=n['graphics_id'].replace('OBJ_EVENT_GFX_','').replace('_',' ').title(),
                         lines=lines,script=script,elevation=n['elevation'],movement=n['movement_type'],graphics=n['graphics_id'],
                         local_id=local_id,local_name=n.get('local_id',''),flag=n.get('flag','0'),
                         trainer_type=n.get('trainer_type','0'),trainer_sight=n.get('trainer_sight_or_berry_tree_id','0')))
    # Hidden items (SO-8): a bg_event with an item and its flag; found later by pressing A on the tile (SO-c).
    hidden_items=[dict(at=[s['x'],s['y']],elevation=s['elevation'],item=s['item'],flag=s['flag'],
                       quantity=s.get('quantity',1),underfoot=s.get('underfoot',False))
                  for s in original['bg_events'] if s['type']=='hidden_item']
    # Every coord_event (SO-9): the tile, the variable and value it waits for, and its script.
    coords=[dict(at=[e['x'],e['y']],elevation=e['elevation'],type=e['type'],var=e.get('var',''),var_value=e.get('var_value',''),
                 script=e.get('script','')) for e in original['coord_events']]
    signs=[]
    for s in original['bg_events']:
        if 'script' not in s: continue
        lines=first_text(s['script'])
        if id=='home':lines=texts['PalletTown_PlayersHouse_1F_Text_MovieOnTVFourBoysOnRailroad']
        # The side the player must face to use it (BG_EVENT_PLAYER_FACING_*), when FireRed gives one (RC-11n).
        facing=s.get('player_facing_dir','').replace('BG_EVENT_PLAYER_FACING_','').lower()
        sign=dict(at=[s['x'],s['y']],script=s['script'],lines=lines)
        if facing in ('north','south','east','west'): sign['facing']=facing
        signs.append(sign)
    props=[]
    if id=='pallet':
        props=[dict(kind='house',at=[5,4],size=[5,3],door=[6,7],label='Your home'),dict(kind='house',at=[14,4],size=[5,3],door=[15,7],label='Rival home'),dict(kind='lab',at=[13,10],size=[7,3],door=[16,13],label='Oak laboratory')]
    # Presentation hints never determine collision: original map cells do.
    for s in signs:
        if id in ['pallet','route1']:props.append(dict(kind='sign',at=s['at'],size=[1,1]))
    # A map's spawn (where a hidden run, a tour or a test puts the player) is a cell one can stand on and no FireRed object's: where the old
    # hand value stood on one (the player drawn inside the Diglett's Cave hikers, on Route 2's CUT tree), it is FireRed's own arrival cell,
    # the destination of the warp into the map; Ruin Valley's arrival from the Dotted Hole is the door, and the cell below it is where its
    # scientist stands, so its spawn is the next one south (stills10-diglett-entrances-sealed; test every_spawn_is_free_of_objects in lib.rs).
    spawn = {
        'pallet': [10, 10], 'route1': [12, 36], 'home': [4, 7], 'bedroom': [10, 3],
        'rival_home': [4, 7], 'lab': [6, 11], 'viridian': [23, 26], 'viridian_mart': [4, 7],
        'viridian_center': [7, 8], 'viridian_house': [4, 7], 'viridian_school': [4, 7],
        'viridian_gym': [17, 21],
        'route22': [39, 13], 'route2': [5, 51], 'route2_gate_south': [6, 7],
        'viridian_forest': [29, 61], 'route2_gate_north': [6, 7],
        'route2_house': [4, 7], 'route2_gate_east': [6, 7],
        'pewter': [23, 38], 'pewter_gym': [5, 12], 'pewter_mart': [4, 7],
        'pewter_center': [7, 8], 'pewter_museum': [14, 8],
        'pewter_house1': [4, 7], 'pewter_house2': [4, 7],
        'route3': [5, 10], 'route4': [19, 6], 'route4_center': [7, 8],
        'viridian_center_2f': [1, 6], 'route22_gate_north': [7, 10], 'pewter_center_2f': [1, 6],
        'pewter_museum_2f': [11, 8], 'route4_center_2f': [1, 6],
        'mt_moon_1f': [18, 37], 'mt_moon_b1f': [5, 6], 'mt_moon_b2f': [25, 21],
        'cerulean': [22, 20], 'cerulean_gym': [8, 16], 'cerulean_bike_shop': [5, 6],
        'cerulean_house1': [3, 6], 'cerulean_house2': [3, 6], 'cerulean_house3': [4, 6],
        'cerulean_house4': [4, 6], 'cerulean_house5': [4, 6], 'cerulean_mart': [4, 6],
        'cerulean_center': [7, 7], 'route24': [11, 22], 'route25': [51, 5],
        'route25_sea_cottage': [7, 8],
        'route5': [31, 32], 'route5_daycare': [4, 6], 'route5_gate_south': [4, 4],
        'underground_path_north_entrance': [6, 6], 'underground_path_tunnel': [3, 5],
        'underground_path_south_entrance': [6, 6], 'route6': [19, 14],
        'route6_gate_north': [4, 4], 'vermilion': [15, 7], 'vermilion_gym': [5, 17],
        'vermilion_center': [7, 7], 'vermilion_mart': [4, 6],
        'vermilion_fan_club': [5, 8], 'vermilion_house1': [4, 6],
        'vermilion_house2': [4, 6], 'vermilion_house3': [4, 6],
        'ssanne_exterior': [32, 6],
        'digletts_cave_north_entrance': [4, 6], 'digletts_cave_b1f': [3, 4],
        'digletts_cave_south_entrance': [4, 6], 'route11': [10, 8],
        'route11_gate_1f': [5, 6], 'route11_gate_2f': [5, 6],
        'ssanne_1f_corridor': [3, 9],
        'ssanne_1f_room1': [2, 3], 'ssanne_1f_room2': [2, 3], 'ssanne_1f_room3': [2, 3],
        'ssanne_1f_room4': [2, 3], 'ssanne_1f_room5': [2, 3], 'ssanne_1f_room6': [2, 3],
        'ssanne_1f_room7': [2, 3],
        'ssanne_2f_corridor': [3, 11],
        'ssanne_2f_room1': [4, 5], 'ssanne_2f_room2': [4, 5], 'ssanne_2f_room3': [4, 5],
        'ssanne_2f_room4': [4, 5], 'ssanne_2f_room5': [4, 5], 'ssanne_2f_room6': [4, 5],
        'ssanne_3f_corridor': [3, 4],
        'ssanne_b1f_corridor': [5, 3],
        'ssanne_b1f_room1': [4, 5], 'ssanne_b1f_room2': [4, 5], 'ssanne_b1f_room3': [4, 5],
        'ssanne_b1f_room4': [4, 5], 'ssanne_b1f_room5': [4, 5],
        'ssanne_deck': [14, 8], 'ssanne_kitchen': [7, 3], 'ssanne_captains_office': [3, 5],
        'route9': [10, 8], 'route10': [13, 21], 'route10_center': [7, 7],
        'rock_tunnel_1f': [17, 3], 'rock_tunnel_b1f': [38, 28],
        'lavender': [6, 6], 'lavender_center': [7, 7],
        'lavender_mart': [4, 6], 'lavender_volunteer_house': [4, 6],
        'lavender_house1': [4, 6], 'lavender_house2': [4, 6],
        'pokemon_tower_1f': [11, 17], 'pokemon_tower_2f': [4, 10],
        'pokemon_tower_3f': [5, 10], 'pokemon_tower_4f': [5, 10],
        'pokemon_tower_5f': [4, 10], 'pokemon_tower_6f': [12, 16],
        'pokemon_tower_7f': [12, 16], 'power_plant': [5, 37],
        'celadon': [48, 12], 'celadon_gym': [6, 17],
        'celadon_dept_store_1f': [2, 13], 'celadon_dept_store_2f': [3, 3],
        'celadon_dept_store_3f': [9, 3], 'celadon_dept_store_4f': [3, 3],
        'celadon_dept_store_5f': [9, 3], 'celadon_dept_store_roof': [15, 7],
        'celadon_dept_store_elevator': [2, 4], 'celadon_game_corner': [10, 12],
        'celadon_prize_room': [4, 7], 'rocket_hideout_b1f': [12, 3],
        'rocket_hideout_b2f': [28, 3], 'rocket_hideout_b3f': [18, 3],
        'rocket_hideout_b4f': [11, 16], 'rocket_hideout_elevator': [2, 4],
        'celadon_condo_1f': [12, 17], 'celadon_condo_2f': [4, 3],
        'celadon_condo_3f': [2, 3], 'celadon_condo_roof': [4, 3],
        'celadon_condo_roof_room': [4, 6], 'celadon_hotel': [4, 8],
        'celadon_center': [7, 7], 'celadon_restaurant': [6, 8],
        'celadon_house1': [4, 6],
        'route7': [7, 15], 'route7_gate_east': [1, 5],
        'route8': [13, 5], 'route8_gate_west': [1, 4],
        'underground_path_east_entrance': [5, 8], 'underground_path_east_west_tunnel': [76, 3],
        'underground_path_west_entrance': [5, 8],
        'route16': [10, 6], 'route16_house': [3, 7],
        'route16_gate_1f': [1, 3], 'route16_gate_2f': [10, 9],
        'route17': [20, 77], 'route18': [41, 9],
        'route18_gate_1f': [1, 6], 'route18_gate_2f': [10, 9],
        'route12': [12, 87], 'route12_fishing_house': [2, 7],
        'route12_gate_1f': [5, 1], 'route12_gate_2f': [10, 9],
        'route13': [47, 12], 'route14': [14, 37],
        'route15': [9, 11], 'route15_gate_1f': [1, 6],
        'route15_gate_2f': [10, 9],
        'fuchsia': [24, 6], 'fuchsia_gym': [6, 21],
        'fuchsia_house1': [3, 7], 'fuchsia_house2': [2, 8],
        'fuchsia_house3': [4, 7], 'fuchsia_mart': [3, 7],
        'fuchsia_center': [6, 8], 'safari_zone_entrance': [4, 1],
        'safari_zone_office': [5, 9], 'safari_wardens_house': [5, 9],
        'safari_zone_center': [25, 30], 'safari_center_rest_house': [3, 9],
        'safari_zone_east': [8, 9], 'safari_east_rest_house': [3, 9],
        'safari_zone_north': [10, 34], 'safari_north_rest_house': [3, 9],
        'safari_zone_west': [30, 5], 'safari_west_rest_house': [3, 9],
        'safari_secret_house': [3, 9],
        'saffron': [24, 39],
        'saffron_connection': [24, 24],
        'saffron_copycat_1f': [3, 7],
        'saffron_copycat_2f': [10, 3],
        'saffron_dojo': [5, 13],
        'saffron_gym': [13, 22],
        'saffron_house': [3, 6],
        'saffron_mart': [3, 6],
        'saffron_mr_psychic': [3, 6],
        'saffron_center': [6, 7],
        'saffron_fan_club': [5, 14],
        'silph_co_1f': [7, 20],
        'silph_co_2f': [28, 3],
        'silph_co_3f': [28, 3],
        'silph_co_4f': [28, 3],
        'silph_co_5f': [28, 3],
        'silph_co_6f': [14, 3],
        'silph_co_7f': [19, 3],
        'silph_co_8f': [16, 3],
        'silph_co_9f': [16, 3],
        'silph_co_10f': [6, 3],
        'silph_co_11f': [7, 3],
        'silph_co_elevator': [2, 4],
        'route19': [12, 30],
        'route20': [60, 9],
        'route21_north': [12, 25],
        'route21_south': [12, 25],
        'seafoam_islands_1f': [10, 7],
        'seafoam_islands_b1f': [10, 7],
        'seafoam_islands_b2f': [7, 18],
        'seafoam_islands_b3f': [31, 5],
        'seafoam_islands_b4f': [15, 10],
        'cinnabar_island': [8, 4],
        'cinnabar_gym': [24, 22],
        'cinnabar_mart': [3, 6],
        'cinnabar_center': [7, 7],
        'cinnabar_lab_entrance': [3, 8],
        'cinnabar_lab_experiment_room': [7, 8],
        'cinnabar_lab_lounge': [7, 8],
        'cinnabar_lab_research_room': [7, 8],
        'pokemon_mansion_1f': [7, 32],
        'pokemon_mansion_2f': [9, 4],
        'pokemon_mansion_3f': [8, 4],
        'pokemon_mansion_b1f': [34, 30],
        'route23': [8, 152],
        'victory_road_1f': [11, 19],
        'victory_road_2f': [1, 9],
        'victory_road_3f': [5, 3],
        'indigo_plateau': [11, 7],
        'indigo_center': [11, 16],
        'indigo_center_2f': [1, 6],
        'cerulean_center_2f': [1, 6],
        'vermilion_center_2f': [1, 6],
        'route10_center_2f': [1, 6],
        'lavender_center_2f': [1, 6],
        'celadon_center_2f': [1, 6],
        'fuchsia_center_2f': [1, 6],
        'saffron_center_2f': [1, 6],
        'cinnabar_center_2f': [1, 6],
        'one_island_center_2f': [1, 6],
        'two_island_center_2f': [1, 6],
        'three_island_center_2f': [1, 6],
        'four_island_center_2f': [1, 6],
        'five_island_center_2f': [1, 6],
        'six_island_center_2f': [1, 6],
        'seven_island_center_2f': [1, 6],
        'three_island_dunsparce_tunnel': [3, 4],
        'league_lorelei': [6, 10],
        'league_bruno': [6, 10],
        'league_agatha': [6, 10],
        'league_lance': [23, 13],
        'league_champion': [6, 19],
        'hall_of_fame': [5, 12],
        'cerulean_cave_1f': [33, 20],
        'cerulean_cave_2f': [33, 4],
        'cerulean_cave_b1f': [5, 8],
        'one_island': [14, 6],
        'one_island_harbor': [8, 3],
        'one_island_house1': [4, 6],
        'one_island_house2': [4, 6],
        'kindle_road': [11, 7],
        'kindle_road_ember_spa': [13, 35],
        'one_island_center': [9, 8],
        'treasure_beach': [11, 18],
        'two_island': [39, 10],
        'two_island_harbor': [8, 3],
        'two_island_house': [4, 6],
        'two_island_game_corner': [5, 7],
        'two_island_center': [7, 7],
        'cape_brink': [12, 17],
        'cape_brink_house': [4, 6],
        'three_island': [3, 32],
        'three_island_harbor': [8, 3],
        'three_island_house1': [4, 6],
        'three_island_house2': [4, 6],
        'three_island_house3': [4, 6],
        'three_island_house4': [4, 6],
        'three_island_house5': [4, 6],
        'three_island_mart': [4, 6],
        'three_island_center': [7, 7],
        'berry_forest': [43, 40],
        'bond_bridge': [12, 7],
        'three_isle_port': [11, 13],
        'mt_ember_exterior': [27, 48],
        'mt_ember_ruby_path_1f': [21, 17],
        'mt_ember_ruby_path_b1f': [8, 21],
        'mt_ember_ruby_path_b1f_stairs': [3, 2],
        'mt_ember_ruby_path_b2f': [2, 8],
        'mt_ember_ruby_path_b2f_stairs': [5, 2],
        'mt_ember_ruby_path_b3f': [1, 5],
        'mt_ember_ruby_path_b4f': [13, 14],
        'mt_ember_ruby_path_b5f': [11, 8],
        'mt_ember_summit': [9, 14],
        'mt_ember_summit_path_1f': [2, 14],
        'mt_ember_summit_path_2f': [7, 39],
        'mt_ember_summit_path_3f': [2, 3],
        'four_island': [18, 21],
        'four_island_harbor': [8, 3],
        'four_island_house1': [4, 6],
        'four_island_house2': [4, 6],
        'four_island_lorelei_house': [4, 6],
        'four_island_mart': [4, 6],
        'four_island_center': [7, 7],
        'four_island_day_care': [4, 6],
        'icefall_cave_entrance': [17, 29],
        'icefall_cave_1f': [3, 16],
        'icefall_cave_b1f': [11, 12],
        'icefall_cave_back': [12, 22],
        'five_island': [12, 13],
        'five_island_harbor': [8, 3],
        'five_island_house1': [4, 6],
        'five_island_house2': [4, 6],
        'five_island_center': [7, 7],
        'five_isle_meadow': [12, 22],
        'memorial_pillar': [16, 52],
        'water_labyrinth': [13, 12],
        'resort_gorgeous': [64, 14],
        'resort_gorgeous_house': [4, 6],
        'rocket_warehouse': [24, 24],
        'lost_cave_entrance': [5, 7],
        'lost_cave_room1': [8, 3],
        'lost_cave_room2': [5, 2],
        'lost_cave_room3': [5, 2],
        'lost_cave_room4': [5, 2],
        'lost_cave_room5': [5, 2],
        'lost_cave_room6': [5, 2],
        'lost_cave_room7': [5, 2],
        'lost_cave_room8': [5, 2],
        'lost_cave_room9': [5, 2],
        'lost_cave_room10': [5, 7],
        'lost_cave_room11': [5, 2],
        'lost_cave_room12': [5, 7],
        'lost_cave_room13': [2, 6],
        'lost_cave_room14': [8, 6],
        'six_island': [11, 22],
        'six_island_harbor': [8, 3],
        'six_island_house': [4, 6],
        'six_island_mart': [4, 6],
        'six_island_center': [7, 7],
        'dotted_hole_1f': [6, 8],
        'dotted_hole_b1f': [6, 8],
        'dotted_hole_b2f': [6, 8],
        'dotted_hole_b3f': [6, 8],
        'dotted_hole_b4f': [6, 8],
        'dotted_hole_sapphire_room': [11, 8],
        'ruin_valley': [24, 26],
        'pattern_bush': [54, 25],
        'green_path': [63, 11],
        'outcast_island': [7, 22],
        'water_path': [5, 14],
        'water_path_house1': [3, 6],
        'water_path_house2': [4, 6],
        'altering_cave': [18, 21],
        'seven_island': [11, 10],
        'seven_island_harbor': [8, 3],
        'seven_island_house_room1': [4, 6],
        'seven_island_house_room2': [3, 2],
        'seven_island_mart': [4, 6],
        'seven_island_center': [7, 7],
        'sevault_canyon_entrance': [18, 32],
        'sevault_canyon': [7, 18],
        'sevault_canyon_house': [4, 6],
        'tanoby_key': [7, 12],
        'tanoby_ruins': [120, 11],
        'tanoby_ruins_monean_chamber': [11, 14],
        'tanoby_ruins_liptoo_chamber': [11, 14],
        'tanoby_ruins_weepth_chamber': [11, 14],
        'tanoby_ruins_dilford_chamber': [11, 14],
        'tanoby_ruins_scufib_chamber': [11, 14],
        'tanoby_ruins_rixy_chamber': [11, 14],
        'tanoby_ruins_viapois_chamber': [11, 14],
        'seven_island_trainer_tower': [58, 8],
        'trainer_tower_lobby': [9, 3],
        'trainer_tower_1f': [15, 7],
        'trainer_tower_2f': [15, 7],
        'trainer_tower_3f': [15, 7],
        'trainer_tower_4f': [15, 7],
        'trainer_tower_5f': [15, 7],
        'trainer_tower_6f': [15, 7],
        'trainer_tower_7f': [15, 7],
        'trainer_tower_8f': [15, 7],
        'trainer_tower_elevator': [2, 4],
        'trainer_tower_roof': [13, 6],
        'navel_rock_exterior': [9, 9],
        'navel_rock_harbor': [8, 3],
        'navel_rock_1f': [8, 5],
        'navel_rock_b1f': [4, 3],
        'navel_rock_fork': [13, 96],
        'navel_rock_summit': [10, 19],
        'navel_rock_base': [12, 20],
        'navel_rock_summit_path_2f': [4, 3],
        'navel_rock_summit_path_3f': [2, 3],
        'navel_rock_summit_path_4f': [4, 3],
        'navel_rock_summit_path_5f': [2, 3],
        'navel_rock_base_path_b1f': [2, 3],
        'navel_rock_base_path_b2f': [3, 4],
        'navel_rock_base_path_b3f': [2, 3],
        'navel_rock_base_path_b4f': [3, 4],
        'navel_rock_base_path_b5f': [2, 3],
        'navel_rock_base_path_b6f': [3, 4],
        'navel_rock_base_path_b7f': [2, 3],
        'navel_rock_base_path_b8f': [3, 4],
        'navel_rock_base_path_b9f': [2, 3],
        'navel_rock_base_path_b10f': [3, 4],
        'navel_rock_base_path_b11f': [2, 3],
        'birth_island_exterior': [15, 23],
        'birth_island_harbor': [8, 3],
    }[id]
    name_map = {
        'pallet': 'Pallet Town', 'route1': 'Route 1', 'home': 'Your home - downstairs',
        'bedroom': 'Your bedroom', 'rival_home': "Rival's house", 'lab': "Oak's laboratory",
        'viridian': 'Viridian City', 'viridian_mart': 'Viridian Poké Mart',
        'viridian_center': 'Viridian Pokémon Center', 'viridian_house': 'Viridian City house',
        'viridian_school': 'Viridian Pokémon Academy', 'viridian_gym': 'Viridian Gym',
        'route22': 'Route 22', 'route2': 'Route 2', 'route2_gate_south': 'Route 2 South Gate',
        'viridian_forest': 'Viridian Forest', 'route2_gate_north': 'Route 2 North Gate',
        'route2_house': 'Route 2 House', 'route2_gate_east': 'Route 2 East Gate',
        'pewter': 'Pewter City', 'pewter_gym': 'Pewter Gym', 'pewter_mart': 'Pewter Poké Mart',
        'pewter_center': 'Pewter Pokémon Center', 'pewter_museum': 'Pewter Museum',
        'pewter_house1': 'Pewter City House 1', 'pewter_house2': 'Pewter City House 2',
        'route3': 'Route 3', 'route4': 'Route 4', 'route4_center': 'Route 4 Pokémon Center',
        'viridian_center_2f': 'Viridian Pokémon Center 2F', 'route22_gate_north': 'Route 22 North Gate',
        'pewter_center_2f': 'Pewter Pokémon Center 2F', 'pewter_museum_2f': 'Pewter Museum 2F',
        'route4_center_2f': 'Route 4 Pokémon Center 2F',
        'mt_moon_1f': 'Mt. Moon 1F', 'mt_moon_b1f': 'Mt. Moon B1F', 'mt_moon_b2f': 'Mt. Moon B2F',
        'cerulean': 'Cerulean City', 'cerulean_gym': 'Cerulean Gym', 'cerulean_bike_shop': 'Cerulean Bike Shop',
        'cerulean_house1': 'Cerulean House 1', 'cerulean_house2': 'Burgled House', 'cerulean_house3': 'Cerulean House 3',
        'cerulean_house4': 'Cerulean House 4', 'cerulean_house5': 'Cerulean House 5', 'cerulean_mart': 'Cerulean Poké Mart',
        'cerulean_center': 'Cerulean Pokémon Center', 'route24': 'Route 24', 'route25': 'Route 25',
        'route25_sea_cottage': "Bill's Sea Cottage",
        'route5': 'Route 5', 'route5_daycare': 'Route 5 Day Care',
        'route5_gate_south': 'Route 5 South Gate',
        'underground_path_north_entrance': 'Underground Path North Entrance',
        'underground_path_tunnel': 'Underground Path',
        'underground_path_south_entrance': 'Underground Path South Entrance',
        'route6': 'Route 6', 'route6_gate_north': 'Route 6 North Gate',
        'vermilion': 'Vermilion City', 'vermilion_gym': 'Vermilion Gym',
        'vermilion_center': 'Vermilion Pokémon Center',
        'vermilion_mart': 'Vermilion Poké Mart',
        'vermilion_fan_club': 'Pokémon Fan Club',
        'vermilion_house1': 'Vermilion City House 1',
        'vermilion_house2': 'Vermilion City House 2',
        'vermilion_house3': 'Vermilion City House 3',
        'ssanne_exterior': 'S.S. Anne Exterior',
        'digletts_cave_north_entrance': "Diglett's Cave North Entrance",
        'digletts_cave_b1f': "Diglett's Cave",
        'digletts_cave_south_entrance': "Diglett's Cave South Entrance",
        'route11': 'Route 11',
        'route11_gate_1f': 'Route 11 East Gate 1F',
        'route11_gate_2f': 'Route 11 East Gate 2F',
        'ssanne_1f_corridor': 'S.S. Anne 1F Corridor',
        'ssanne_1f_room1': 'S.S. Anne 1F Cabin 1',
        'ssanne_1f_room2': 'S.S. Anne 1F Cabin 2',
        'ssanne_1f_room3': 'S.S. Anne 1F Cabin 3',
        'ssanne_1f_room4': 'S.S. Anne 1F Cabin 4',
        'ssanne_1f_room5': 'S.S. Anne 1F Cabin 5',
        'ssanne_1f_room6': 'S.S. Anne 1F Cabin 6',
        'ssanne_1f_room7': 'S.S. Anne 1F Cabin 7',
        'ssanne_2f_corridor': 'S.S. Anne 2F Corridor',
        'ssanne_2f_room1': 'S.S. Anne 2F Cabin 1',
        'ssanne_2f_room2': 'S.S. Anne 2F Cabin 2',
        'ssanne_2f_room3': 'S.S. Anne 2F Cabin 3',
        'ssanne_2f_room4': 'S.S. Anne 2F Cabin 4',
        'ssanne_2f_room5': 'S.S. Anne 2F Cabin 5',
        'ssanne_2f_room6': 'S.S. Anne 2F Cabin 6',
        'ssanne_3f_corridor': 'S.S. Anne 3F Corridor',
        'ssanne_b1f_corridor': 'S.S. Anne B1F Corridor',
        'ssanne_b1f_room1': 'S.S. Anne B1F Cabin 1',
        'ssanne_b1f_room2': 'S.S. Anne B1F Cabin 2',
        'ssanne_b1f_room3': 'S.S. Anne B1F Cabin 3',
        'ssanne_b1f_room4': 'S.S. Anne B1F Cabin 4',
        'ssanne_b1f_room5': 'S.S. Anne B1F Cabin 5',
        'ssanne_deck': 'S.S. Anne Deck',
        'ssanne_kitchen': 'S.S. Anne Kitchen',
        'ssanne_captains_office': "S.S. Anne Captain's Office",
        'route9': 'Route 9',
        'route10': 'Route 10',
        'route10_center': 'Route 10 Pokémon Center',
        'rock_tunnel_1f': 'Rock Tunnel 1F',
        'rock_tunnel_b1f': 'Rock Tunnel B1F',
        'lavender': 'Lavender Town',
        'lavender_center': 'Lavender Pokémon Center',
        'lavender_mart': 'Lavender Poké Mart',
        'lavender_volunteer_house': "Volunteer Pokémon House",
        'lavender_house1': "Lavender Town House 1",
        'lavender_house2': "Lavender Town House 2",
        'pokemon_tower_1f': 'Pokémon Tower 1F',
        'pokemon_tower_2f': 'Pokémon Tower 2F',
        'pokemon_tower_3f': 'Pokémon Tower 3F',
        'pokemon_tower_4f': 'Pokémon Tower 4F',
        'pokemon_tower_5f': 'Pokémon Tower 5F',
        'pokemon_tower_6f': 'Pokémon Tower 6F',
        'pokemon_tower_7f': 'Pokémon Tower 7F',
        'power_plant': 'Power Plant',
        'celadon': 'Celadon City',
        'celadon_gym': 'Celadon Gym',
        'celadon_dept_store_1f': 'Celadon Dept. Store 1F',
        'celadon_dept_store_2f': 'Celadon Dept. Store 2F',
        'celadon_dept_store_3f': 'Celadon Dept. Store 3F',
        'celadon_dept_store_4f': 'Celadon Dept. Store 4F',
        'celadon_dept_store_5f': 'Celadon Dept. Store 5F',
        'celadon_dept_store_roof': 'Celadon Dept. Store Roof',
        'celadon_dept_store_elevator': 'Celadon Dept. Store Elevator',
        'celadon_game_corner': 'Celadon Game Corner',
        'celadon_prize_room': 'Celadon Prize Room',
        'rocket_hideout_b1f': 'Rocket Hideout B1F',
        'rocket_hideout_b2f': 'Rocket Hideout B2F',
        'rocket_hideout_b3f': 'Rocket Hideout B3F',
        'rocket_hideout_b4f': 'Rocket Hideout B4F',
        'rocket_hideout_elevator': 'Rocket Hideout Elevator',
        'celadon_condo_1f': 'Celadon Mansion 1F',
        'celadon_condo_2f': 'Celadon Mansion 2F',
        'celadon_condo_3f': 'Celadon Mansion 3F',
        'celadon_condo_roof': 'Celadon Mansion Roof',
        'celadon_condo_roof_room': 'Celadon Mansion Roof Room',
        'celadon_hotel': 'Celadon Hotel',
        'celadon_center': 'Celadon Pokémon Center',
        'celadon_restaurant': 'Celadon Restaurant',
        'celadon_house1': 'Celadon City House 1',
        'route7': 'Route 7',
        'route7_gate_east': 'Route 7 East Gate',
        'route8': 'Route 8',
        'route8_gate_west': 'Route 8 West Gate',
        'underground_path_east_entrance': 'Underground Path East Entrance',
        'underground_path_east_west_tunnel': 'Underground Path (East-West)',
        'underground_path_west_entrance': 'Underground Path West Entrance',
        'route16': 'Route 16',
        'route16_house': 'Route 16 House',
        'route16_gate_1f': 'Route 16 Gate 1F',
        'route16_gate_2f': 'Route 16 Gate 2F',
        'route17': 'Route 17',
        'route18': 'Route 18',
        'route18_gate_1f': 'Route 18 Gate 1F',
        'route18_gate_2f': 'Route 18 Gate 2F',
        'route12': 'Route 12',
        'route12_fishing_house': 'Route 12 Fishing House',
        'route12_gate_1f': 'Route 12 Gate 1F',
        'route12_gate_2f': 'Route 12 Gate 2F',
        'route13': 'Route 13',
        'route14': 'Route 14',
        'route15': 'Route 15',
        'route15_gate_1f': 'Route 15 Gate 1F',
        'route15_gate_2f': 'Route 15 Gate 2F',
        'fuchsia': 'Fuchsia City',
        'fuchsia_gym': 'Fuchsia Gym',
        'fuchsia_house1': 'Fuchsia City House 1',
        'fuchsia_house2': 'Fuchsia City House 2',
        'fuchsia_house3': 'Fuchsia City House 3',
        'fuchsia_mart': 'Fuchsia Poké Mart',
        'fuchsia_center': 'Fuchsia Pokémon Center',
        'safari_zone_entrance': 'Safari Zone Entrance',
        'safari_zone_office': 'Safari Zone Office',
        'safari_wardens_house': "Safari Zone Warden's House",
        'safari_zone_center': 'Safari Zone Center',
        'safari_center_rest_house': 'Safari Zone Center Rest House',
        'safari_zone_east': 'Safari Zone East',
        'safari_east_rest_house': 'Safari Zone East Rest House',
        'safari_zone_north': 'Safari Zone North',
        'safari_north_rest_house': 'Safari Zone North Rest House',
        'safari_zone_west': 'Safari Zone West',
        'safari_west_rest_house': 'Safari Zone West Rest House',
        'safari_secret_house': 'Safari Zone Secret House',
        'saffron': 'Saffron City',
        'saffron_connection': 'Saffron City (the roads round it)',
        'saffron_copycat_1f': "Copycat's House 1F",
        'saffron_copycat_2f': "Copycat's House 2F",
        'saffron_dojo': 'Fighting Dojo',
        'saffron_gym': 'Saffron Gym',
        'saffron_house': 'Saffron City House',
        'saffron_mart': 'Saffron Poké Mart',
        'saffron_mr_psychic': "Mr. Psychic's House",
        'saffron_center': 'Saffron Pokémon Center',
        'saffron_fan_club': 'Pokémon Trainer Fan Club',
        'silph_co_1f': 'Silph Co. 1F',
        'silph_co_2f': 'Silph Co. 2F',
        'silph_co_3f': 'Silph Co. 3F',
        'silph_co_4f': 'Silph Co. 4F',
        'silph_co_5f': 'Silph Co. 5F',
        'silph_co_6f': 'Silph Co. 6F',
        'silph_co_7f': 'Silph Co. 7F',
        'silph_co_8f': 'Silph Co. 8F',
        'silph_co_9f': 'Silph Co. 9F',
        'silph_co_10f': 'Silph Co. 10F',
        'silph_co_11f': 'Silph Co. 11F',
        'silph_co_elevator': 'Silph Co. Elevator',
        'route19': 'Route 19',
        'route20': 'Route 20',
        'route21_north': 'Route 21 North',
        'route21_south': 'Route 21 South',
        'seafoam_islands_1f': 'Seafoam Islands 1F',
        'seafoam_islands_b1f': 'Seafoam Islands B1F',
        'seafoam_islands_b2f': 'Seafoam Islands B2F',
        'seafoam_islands_b3f': 'Seafoam Islands B3F',
        'seafoam_islands_b4f': 'Seafoam Islands B4F',
        'cinnabar_island': 'Cinnabar Island',
        'cinnabar_gym': 'Cinnabar Gym',
        'cinnabar_mart': 'Cinnabar Poké Mart',
        'cinnabar_center': 'Cinnabar Pokémon Center',
        'cinnabar_lab_entrance': 'Pokémon Lab Entrance',
        'cinnabar_lab_experiment_room': 'Pokémon Lab Experiment Room',
        'cinnabar_lab_lounge': 'Pokémon Lab Lounge',
        'cinnabar_lab_research_room': 'Pokémon Lab Research Room',
        'pokemon_mansion_1f': 'Pokémon Mansion 1F',
        'pokemon_mansion_2f': 'Pokémon Mansion 2F',
        'pokemon_mansion_3f': 'Pokémon Mansion 3F',
        'pokemon_mansion_b1f': 'Pokémon Mansion B1F',
        'route23': 'Route 23',
        'victory_road_1f': 'Victory Road 1F',
        'victory_road_2f': 'Victory Road 2F',
        'victory_road_3f': 'Victory Road 3F',
        'indigo_plateau': 'Indigo Plateau',
        'indigo_center': 'Indigo Plateau Pokémon Center',
        'indigo_center_2f': 'Indigo Plateau Pokémon Center 2F',
        'cerulean_center_2f': 'Cerulean City Pokémon Center 2F',
        'vermilion_center_2f': 'Vermilion City Pokémon Center 2F',
        'route10_center_2f': 'Route 10 Pokémon Center 2F',
        'lavender_center_2f': 'Lavender Town Pokémon Center 2F',
        'celadon_center_2f': 'Celadon City Pokémon Center 2F',
        'fuchsia_center_2f': 'Fuchsia City Pokémon Center 2F',
        'saffron_center_2f': 'Saffron City Pokémon Center 2F',
        'cinnabar_center_2f': 'Cinnabar Island Pokémon Center 2F',
        'one_island_center_2f': 'One Island Pokémon Center 2F',
        'two_island_center_2f': 'Two Island Pokémon Center 2F',
        'three_island_center_2f': 'Three Island Pokémon Center 2F',
        'four_island_center_2f': 'Four Island Pokémon Center 2F',
        'five_island_center_2f': 'Five Island Pokémon Center 2F',
        'six_island_center_2f': 'Six Island Pokémon Center 2F',
        'seven_island_center_2f': 'Seven Island Pokémon Center 2F',
        'three_island_dunsparce_tunnel': 'Dunsparce Tunnel',
        'league_lorelei': "Lorelei's Room",
        'league_bruno': "Bruno's Room",
        'league_agatha': "Agatha's Room",
        'league_lance': "Lance's Room",
        'league_champion': "Champion's Room",
        'hall_of_fame': 'Hall of Fame',
        'cerulean_cave_1f': 'Cerulean Cave 1F',
        'cerulean_cave_2f': 'Cerulean Cave 2F',
        'cerulean_cave_b1f': 'Cerulean Cave B1F',
        'one_island': "One Island",
        'one_island_harbor': "One Island Harbor",
        'one_island_house1': "One Island House",
        'one_island_house2': "One Island House (the Celio house)",
        'kindle_road': "Kindle Road",
        'kindle_road_ember_spa': "Ember Spa",
        'one_island_center': "One Island Pokémon Center",
        'treasure_beach': "Treasure Beach",
        'two_island': "Two Island",
        'two_island_harbor': "Two Island Harbor",
        'two_island_house': "Two Island House",
        'two_island_game_corner': "Joyful Game Corner",
        'two_island_center': "Two Island Pokémon Center",
        'cape_brink': "Cape Brink",
        'cape_brink_house': "Cape Brink House",
        'three_island': "Three Island",
        'three_island_harbor': "Three Island Harbor",
        'three_island_house1': "Three Island House (the Lab)",
        'three_island_house2': "Three Island House",
        'three_island_house3': "Three Island House",
        'three_island_house4': "Three Island House",
        'three_island_house5': "Three Island House",
        'three_island_mart': "Three Island Poké Mart",
        'three_island_center': "Three Island Pokémon Center",
        'berry_forest': "Berry Forest",
        'bond_bridge': "Bond Bridge",
        'three_isle_port': "Three Isle Port",
        'mt_ember_exterior': "Mt. Ember",
        'mt_ember_ruby_path_1f': "Mt. Ember Ruby Path 1F",
        'mt_ember_ruby_path_b1f': "Mt. Ember Ruby Path B1F",
        'mt_ember_ruby_path_b1f_stairs': "Mt. Ember Ruby Path B1F (stairs)",
        'mt_ember_ruby_path_b2f': "Mt. Ember Ruby Path B2F",
        'mt_ember_ruby_path_b2f_stairs': "Mt. Ember Ruby Path B2F (stairs)",
        'mt_ember_ruby_path_b3f': "Mt. Ember Ruby Path B3F",
        'mt_ember_ruby_path_b4f': "Mt. Ember Ruby Path B4F",
        'mt_ember_ruby_path_b5f': "Mt. Ember Ruby Path B5F",
        'mt_ember_summit': "Mt. Ember Summit",
        'mt_ember_summit_path_1f': "Mt. Ember Summit Path 1F",
        'mt_ember_summit_path_2f': "Mt. Ember Summit Path 2F",
        'mt_ember_summit_path_3f': "Mt. Ember Summit Path 3F",
        'four_island': "Four Island",
        'four_island_harbor': "Four Island Harbor",
        'four_island_house1': "Four Island House",
        'four_island_house2': "Four Island House",
        'four_island_lorelei_house': "Lorelei's House",
        'four_island_mart': "Four Island Poké Mart",
        'four_island_center': "Four Island Pokémon Center",
        'four_island_day_care': "Four Island Pokémon Day Care",
        'icefall_cave_entrance': "Icefall Cave Entrance",
        'icefall_cave_1f': "Icefall Cave 1F",
        'icefall_cave_b1f': "Icefall Cave B1F",
        'icefall_cave_back': "Icefall Cave Back",
        'five_island': "Five Island",
        'five_island_harbor': "Five Island Harbor",
        'five_island_house1': "Five Island House",
        'five_island_house2': "Five Island House",
        'five_island_center': "Five Island Pokémon Center",
        'five_isle_meadow': "Five Isle Meadow",
        'memorial_pillar': "Memorial Pillar",
        'water_labyrinth': "Water Labyrinth",
        'resort_gorgeous': "Resort Gorgeous",
        'resort_gorgeous_house': "Resort Gorgeous House",
        'rocket_warehouse': "Rocket Warehouse",
        'lost_cave_entrance': "Lost Cave Entrance",
        'lost_cave_room1': "Lost Cave Room 1",
        'lost_cave_room2': "Lost Cave Room 2",
        'lost_cave_room3': "Lost Cave Room 3",
        'lost_cave_room4': "Lost Cave Room 4",
        'lost_cave_room5': "Lost Cave Room 5",
        'lost_cave_room6': "Lost Cave Room 6",
        'lost_cave_room7': "Lost Cave Room 7",
        'lost_cave_room8': "Lost Cave Room 8",
        'lost_cave_room9': "Lost Cave Room 9",
        'lost_cave_room10': "Lost Cave Room 10",
        'lost_cave_room11': "Lost Cave Room 11",
        'lost_cave_room12': "Lost Cave Room 12",
        'lost_cave_room13': "Lost Cave Room 13",
        'lost_cave_room14': "Lost Cave Room 14",
        'six_island': "Six Island",
        'six_island_harbor': "Six Island Harbor",
        'six_island_house': "Six Island House",
        'six_island_mart': "Six Island Poké Mart",
        'six_island_center': "Six Island Pokémon Center",
        'dotted_hole_1f': "Dotted Hole 1F",
        'dotted_hole_b1f': "Dotted Hole B1F",
        'dotted_hole_b2f': "Dotted Hole B2F",
        'dotted_hole_b3f': "Dotted Hole B3F",
        'dotted_hole_b4f': "Dotted Hole B4F",
        'dotted_hole_sapphire_room': "Dotted Hole Sapphire Room",
        'ruin_valley': "Ruin Valley",
        'pattern_bush': "Pattern Bush",
        'green_path': "Green Path",
        'outcast_island': "Outcast Island",
        'water_path': "Water Path",
        'water_path_house1': "Water Path House",
        'water_path_house2': "Water Path House",
        'altering_cave': "Altering Cave",
        'seven_island': "Seven Island",
        'seven_island_harbor': "Seven Island Harbor",
        'seven_island_house_room1': "Seven Island House",
        'seven_island_house_room2': "Seven Island House (the back room)",
        'seven_island_mart': "Seven Island Poké Mart",
        'seven_island_center': "Seven Island Pokémon Center",
        'sevault_canyon_entrance': "Canyon Entrance",
        'sevault_canyon': "Sevault Canyon",
        'sevault_canyon_house': "Sevault Canyon House",
        'tanoby_key': "Tanoby Key",
        'tanoby_ruins': "Tanoby Ruins",
        'tanoby_ruins_monean_chamber': "Tanoby Ruins Monean Chamber",
        'tanoby_ruins_liptoo_chamber': "Tanoby Ruins Liptoo Chamber",
        'tanoby_ruins_weepth_chamber': "Tanoby Ruins Weepth Chamber",
        'tanoby_ruins_dilford_chamber': "Tanoby Ruins Dilford Chamber",
        'tanoby_ruins_scufib_chamber': "Tanoby Ruins Scufib Chamber",
        'tanoby_ruins_rixy_chamber': "Tanoby Ruins Rixy Chamber",
        'tanoby_ruins_viapois_chamber': "Tanoby Ruins Viapois Chamber",
        'seven_island_trainer_tower': "Trainer Tower",
        'trainer_tower_lobby': "Trainer Tower Lobby",
        'trainer_tower_1f': "Trainer Tower 1F",
        'trainer_tower_2f': "Trainer Tower 2F",
        'trainer_tower_3f': "Trainer Tower 3F",
        'trainer_tower_4f': "Trainer Tower 4F",
        'trainer_tower_5f': "Trainer Tower 5F",
        'trainer_tower_6f': "Trainer Tower 6F",
        'trainer_tower_7f': "Trainer Tower 7F",
        'trainer_tower_8f': "Trainer Tower 8F",
        'trainer_tower_elevator': "Trainer Tower Elevator",
        'trainer_tower_roof': "Trainer Tower Roof",
        'navel_rock_exterior': "Navel Rock Exterior",
        'navel_rock_harbor': "Navel Rock Harbor",
        'navel_rock_1f': "Navel Rock 1F",
        'navel_rock_b1f': "Navel Rock B1F",
        'navel_rock_fork': "Navel Rock Fork",
        'navel_rock_summit': "Navel Rock Summit",
        'navel_rock_base': "Navel Rock Base",
        'navel_rock_summit_path_2f': "Navel Rock Summit Path 2F",
        'navel_rock_summit_path_3f': "Navel Rock Summit Path 3F",
        'navel_rock_summit_path_4f': "Navel Rock Summit Path 4F",
        'navel_rock_summit_path_5f': "Navel Rock Summit Path 5F",
        'navel_rock_base_path_b1f': "Navel Rock Base Path B1F",
        'navel_rock_base_path_b2f': "Navel Rock Base Path B2F",
        'navel_rock_base_path_b3f': "Navel Rock Base Path B3F",
        'navel_rock_base_path_b4f': "Navel Rock Base Path B4F",
        'navel_rock_base_path_b5f': "Navel Rock Base Path B5F",
        'navel_rock_base_path_b6f': "Navel Rock Base Path B6F",
        'navel_rock_base_path_b7f': "Navel Rock Base Path B7F",
        'navel_rock_base_path_b8f': "Navel Rock Base Path B8F",
        'navel_rock_base_path_b9f': "Navel Rock Base Path B9F",
        'navel_rock_base_path_b10f': "Navel Rock Base Path B10F",
        'navel_rock_base_path_b11f': "Navel Rock Base Path B11F",
        'birth_island_exterior': "Birth Island Exterior",
        'birth_island_harbor': "Birth Island Harbor",
    }
    maps.append(dict(id=id,name=name_map[id],spawn=spawn,tiles=rows,cells=words,behaviors=behaviors,terrains=terrains,encounter_types=encounter_types,
                     indoor=original['map_type']=='MAP_TYPE_INDOOR',map_type=original['map_type'],weather=original['weather'],allow_running=original['allow_running'],allow_escaping=original['allow_escaping'],allow_cycling=original['allow_cycling'],requires_flash=bool(original.get('requires_flash',False)),region_section=original.get('region_map_section',''),floor_number=original['floor_number'],music=SONGS.get(original.get('music',''),0),props=props,npcs=npcs,signs=signs,hidden_items=hidden_items,coords=coords,warps=[],dynamic_warps=[],connections=[],source=name,alt_layouts=second_layouts(name,original),
                     # FireRed's border pattern (2x2 metatiles), drawn outside the map (S2, SW-5)
                     border=list(struct.unpack('<4H',read(layout['border_filepath'])[:8])),
                     # The map's two tilesets (pret's folders): a metatile number above 639 is the secondary
                     # tileset's own, so what it shows (a tree in Pallet Town's, a wall in Cerulean's) depends on
                     # which one (W2, design WORLD-reads-as-it-plays WR-3)
                     tilesets=[TILESETS[layout['primary_tileset']],TILESETS[layout['secondary_tileset']]],
                     # The metatiles that draw FireRed's tree (tree_metatiles above): the game puts a tree or
                     # undergrowth on a blocked cell of these, never on an open one
                     # FireRed's door table (door_metatiles above): the metatiles a warp door's animation is found by, by the sound it makes (normal door or sliding)
                     door_metatiles=DOOR_METATILES,
                     tree_metatiles=tree_metatiles(TILESETS[layout['primary_tileset']],TILESETS[layout['secondary_tileset']])
                     if original['map_type']!='MAP_TYPE_INDOOR' else [],
                     # The metatiles of each kind of blocked cell (kind_metatiles above): a round bush or hedge, a post or railing,
                     # a wall or rock face
                     **{kind+'_metatiles':kind_metatiles(kind,TILESETS[layout['primary_tileset']],TILESETS[layout['secondary_tileset']])
                        if original['map_type']!='MAP_TYPE_INDOOR' else [] for kind in ('bush','fence','stone')}))
# The maps a warp may lead to that the game does not hold, on purpose: the Union Room and the Trade Center are link-play rooms (a second
# player by cable or wireless), and this game has no link play (owner 12-07, D-678). Their warps are deleted by name and listed in
# world-report.json as `deleted_link_warps`; any OTHER warp to a missing map is `dropped_warps`, which test_dropped_warps.py requires empty.
LINK_ROOM_TARGETS={'MAP_UNION_ROOM','MAP_TRADE_CENTER'}
dropped_warps=[]
deleted_link_warps=[]
for m in maps:
    original=originals[m['id']]
    for warp in original['warp_events']:
        # A lift's doors (dest_map MAP_DYNAMIC) go where the script or the way in set the dynamic warp: only their cells are kept.
        if warp['dest_map']=='MAP_DYNAMIC':
            m['dynamic_warps'].append([warp['x'],warp['y']])
            continue
        target=next((v for v in maps if originals[v['id']]['id']==warp['dest_map']),None)
        if not target:
            # A warp whose target map is not imported is left out of the world, and said so in world-report.json (never silently).
            (deleted_link_warps if warp['dest_map'] in LINK_ROOM_TARGETS else dropped_warps).append(dict(map=m['id'],at=[warp['x'],warp['y']],source_index=original['warp_events'].index(warp),dest_map=warp['dest_map']))
            continue
        destination=originals[target['id']]['warp_events'][int(warp['dest_warp_id'])]
        m['warps'].append(dict(at=[warp['x'],warp['y']],map=target['id'],to=[destination['x'],destination['y']],source_index=original['warp_events'].index(warp)))
    for c in original.get('connections') or []:
        target=next((v for v in maps if originals[v['id']]['id']==c['map']),None)
        # A connection is kept when the other map connects back to this one at the same place (the game's walking, drawing and border
        # rules read both sides): FireRed's Saffron City lists the four roads, but they join SaffronCity_Connection, the map made for
        # them, and its Route 6 edge is 12 cells off from Route 6's own (a stand-in map's slip, behind a gate building).
        if target and any(b['map']==original['id'] and b['offset']==-c['offset'] for b in originals[target['id']].get('connections') or []):m['connections'].append(dict(direction=c['direction'],offset=c['offset'],map=target['id']))

# Independently compare all imported map cells and used behavior attributes against a local
# USA FireRed ROM (v1.0 or Rev 1) when one is present. Without a ROM (e.g. CI), the maps come from
# the pinned pret source alone and the cross-check is skipped.
project=ROOT.parent;rom_path=ROOT/'rom/firered_usa.gba'  # the player's own file (BL-2990)
rom=rom_path.read_bytes() if rom_path.exists() else None
if rom is None:
    print('No ROM at', rom_path, '- skipping the ROM cross-check')
else:
    assert hashlib.sha1(rom).hexdigest() in ('41cb23d8dccc8ebd7c649cd8fbb58eeace6e2fdc','dd5945db9b930750cb39d00c84da8571feebf417'), 'unsupported ROM (needs USA FireRed v1.0 or Rev 1)'
    SYMBOLS='firered_rev1.tsv' if rom is not None and hashlib.sha1(rom).hexdigest()=='dd5945db9b930750cb39d00c84da8571feebf417' else 'firered.tsv'  # Rev 1 addresses differ
    symbols={}
    for line in (ROOT/'data/symbols'/SYMBOLS).read_text().splitlines():
        f=line.split('\t')
        if len(f)>=3 and not line.startswith('#'):symbols[f[-1]]=int(f[0],16)-0x08000000
    def u32(offset):return struct.unpack_from('<I',rom,offset)[0]
    for m in maps:
        layout_name = layouts[originals[m['id']]['layout']]['name']
        offset = symbols[layout_name]
        w,h,_,ptr,prim,sec = struct.unpack_from('<6I',rom,offset)
        assert [w,h]==[len(m['tiles'][0]),len(m['tiles'])]
        assert list(struct.unpack_from(f'<{w*h}H',rom,ptr-0x08000000))==m['cells'],m['id']+' map mismatch'
        for i,word in enumerate(m['cells']):
            mid=word&1023;ts=(prim if mid<640 else sec)-0x08000000;idx=mid if mid<640 else mid-640
            attr=u32(ts+20)-0x08000000
            val=u32(attr+idx*4)
            assert val&511==m['behaviors'][i],m['id']+' behavior mismatch'
            assert (val>>24)&7==m['encounter_types'][i],m['id']+' encounter type mismatch'

# Whiteout wake-up places, in heal-location order (the save's respawn index is 1-based into this list):
# heal_locations.json gives each place's respawn map; heal_location.c SetWhiteoutRespawnWarpAndHealerNpc
# puts the player at (8,5) at home, (13,12) at Indigo Plateau, (5,4) on One Island, (4,11) in Trainer
# Tower and (7,4) in every other Pokemon Center. A map this game does not have yet is null.
heal=json.loads((REF/'src/data/heal_locations.json').read_text(encoding='utf-8'))['heal_locations']
by_const={re.sub(r'(?<=[a-z])(?=[A-Z])','_',m['source']).upper():m['id'] for m in maps if m.get('source')}
spots={'MAP_PALLET_TOWN_PLAYERS_HOUSE_1F':(8,5),'MAP_INDIGO_PLATEAU_POKEMON_CENTER_1F':(13,12),
    'MAP_ONE_ISLAND_POKEMON_CENTER_1F':(5,4),'MAP_TRAINER_TOWER_LOBBY':(4,11)}
respawns=[dict(map=by_const.get(h['respawn_map'][len('MAP_'):]),x=spots.get(h['respawn_map'],(7,4))[0],
    y=spots.get(h['respawn_map'],(7,4))[1]) for h in heal]
assert respawns[0]['map'] is not None, 'home must exist: every unknown place falls back to it'
# The fly spot of each heal location (heal_locations.json "map", "x", "y": SetWarpDestinationToHealLocation, overworld.c
# 615-620 sets the warp to it), where FLY lands the player.
for r,h in zip(respawns,heal):
    r.update(fly_map=by_const.get(h['map'][len('MAP_'):]),fly_x=h['x'],fly_y=h['y'])
# The town map (region_map.c): the Kanto grid of map sections (region_map_layout_kanto.h, LAYER_MAP), each section's name
# (region_map_sections.json), the flag that makes it VISITED (GetMapsecType, region_map.c 2952-3003) and the heal
# location FLY takes it to (sMapFlyDestinations, region_map.c 828-). Read as text: the checkout's own files, not hashed.
def flag_values():
    raw={m.group(1):m.group(2) for m in re.finditer(r'^#define\s+(\w+)\s+(.+?)\s*$',(REF/'include/constants/flags.h').read_text(encoding='utf-8'),re.M)}
    known={m.group(1):int(m.group(2)) for m in re.finditer(r'^#define\s+(MAX_TRAINERS_COUNT)\s+(\d+)',(REF/'include/constants/opponents.h').read_text(encoding='utf-8'),re.M)}
    for _ in range(8):
        for k,v in raw.items():
            if k in known: continue
            expr=re.sub(r'//.*','',v).strip()
            try: known[k]=int(eval(expr,{'__builtins__':{}},dict(known)))
            except Exception: pass
    return known
FLAGS=flag_values()
region_c=(REF/'src/region_map.c').read_text(encoding='utf-8')
sections={m['id']:m['name'] for m in json.loads((REF/'src/data/region_map/region_map_sections.json').read_text(encoding='utf-8'))['map_sections'] if 'name' in m}
# The pages of the town map: Kanto's grid, then the three Sevii pages (region_map_layout_sevii_123/45/67.h, LAYER_MAP). `sections` is the page's
# own list in region_map.c sSeviiMapsecs (which page the player's map section puts him on, InitRegionMapType 1007-1050); the Kanto page has none.
PAGES=(('kanto','region_map_layout_kanto.h',None),('sevii123','region_map_layout_sevii_123.h','123'),
       ('sevii45','region_map_layout_sevii_45.h','45'),('sevii67','region_map_layout_sevii_67.h','67'))
def page_grid(file):
    text=(REF/'src/data/region_map/'/file).read_text(encoding='utf-8')
    layer=text[text.index('[LAYER_MAP]'):text.index('[LAYER_DUNGEON]')]
    grid=[re.findall(r'MAPSEC_\w+',row) for row in re.findall(r'\{([^{}]*)\}',layer)]
    assert len(grid)==15 and all(len(r)==22 for r in grid),file+': a page of the town map is 22 by 15'
    return grid
seviis=region_c[region_c.index('sSeviiMapsecs[3][30]'):]
seviis=seviis[:seviis.index('};')]
def sevii_sections(index):
    body=re.search(r'\[REGIONMAP_SEVII%s - 1\]\s*=\s*\{(.*?)MAPSEC_NONE'%index,seviis,re.S)
    return re.findall(r'MAPSEC_\w+',body.group(1))
pages=[dict(id=pid,grid=page_grid(file),sections=sevii_sections(idx) if idx else []) for pid,file,idx in PAGES]
# InitRegionMapType (region_map.c 1032-1045) looks a section from SEVII_MAPSEC_START (= MAPSEC_ONE_ISLAND, in region_map_sections.json's order) up in
# sSeviiMapsecs and would run past the array for one in no list: stop on a map whose section is such.
_all_sections=[e['id'] for e in json.loads((REF/'src/data/region_map/region_map_sections.json').read_text(encoding='utf-8'))['map_sections']]
_sevii_start=_all_sections.index('MAPSEC_ONE_ISLAND')
_listed={s for pg in pages for s in pg['sections']}
for _m in maps:
    _sec=_m['region_section']
    assert _sec not in _all_sections[_sevii_start:] or _sec in _listed,_m['id']+': section '+_sec+' is from SEVII_MAPSEC_START on and in no sSeviiMapsecs list (region_map.c 1032-1045 would read past the array)'
grid=pages[0]['grid']
visited_flag={m.group(1):FLAGS[m.group(2)] for m in re.finditer(r'case (MAPSEC_\w+):\s*(?:if \(!GetRegionMapPermission\(MAPPERM_HAS_FLY_DESTINATIONS\)\)\s*return MAPSECTYPE_NONE;\s*)?return FlagGet\((FLAG_\w+)\)',region_c[region_c.index('static u8 GetMapsecType(u8 mapsec)'):region_c.index('static u8 GetDungeonMapsecType(u8 mapsec)')])}
heal_ids=[h['id'] for h in heal]
fly_to={m.group(1):heal_ids.index(m.group(2))+1 for m in re.finditer(r'\[(MAPSEC_\w+)\s*-\s*KANTO_MAPSEC_START\]\s*=\s*\{MAP\(\w+\),\s*(HEAL_LOCATION_\w+)\}',region_c) if m.group(2)!='HEAL_LOCATION_NONE'}
used={x for pg in pages for row in pg['grid'] for x in row if x!='MAPSEC_NONE'}
# The Sevii pages open with FLAG_SYS_SEVII_MAP_123 (the switch button, InitRegionMapType 1028) and FLAG_SYS_SEVII_MAP_4567 (InitSwitchMapMenu 1556-1559);
# Navel Rock and Birth Island are not there to the cursor until FLAG_WORLD_MAP_NAVEL_ROCK_EXTERIOR (GetMapsecUnderCursor 2932).
unlock=dict(sevii_123=FLAGS['FLAG_SYS_SEVII_MAP_123'],sevii_4567=FLAGS['FLAG_SYS_SEVII_MAP_4567'])
hidden_until=dict(MAPSEC_NAVEL_ROCK=FLAGS['FLAG_WORLD_MAP_NAVEL_ROCK_EXTERIOR'],MAPSEC_BIRTH_ISLAND=FLAGS['FLAG_WORLD_MAP_NAVEL_ROCK_EXTERIOR'])
# sMapSectionTopLeftCorners and sMapSectionDimensions (region_map_entries.h, made from region_map_sections.json's x, y, width, height): where each section
# sits on its page and its size in cells, for GetPlayerPositionOnRegionMap (region_map.c 3096-3171). A section with none of the four has no row (the
# decomp reads zeros there, and divides by a zero width: the player is never there).
boxes={e['id']:[e['x'],e['y'],e['width'],e['height']] for e in json.loads((REF/'src/data/region_map/region_map_sections.json').read_text(encoding='utf-8'))['map_sections'] if all(k in e for k in ('x','y','width','height'))}
assert boxes['MAPSEC_PALLET_TOWN']==[4,11,1,1],boxes['MAPSEC_PALLET_TOWN']
town_map=dict(pages=pages,boxes=boxes,kanto=_all_sections[:_sevii_start],sevii=_all_sections[_sevii_start:],names={k:sections[k] for k in sorted(used) if k in sections},visited_flag={k:v for k,v in visited_flag.items() if k in used},fly={k:v for k,v in fly_to.items() if k in used},unlock=unlock,hidden_until=hidden_until)
assert town_map['visited_flag'].get('MAPSEC_PALLET_TOWN')==0x890,town_map['visited_flag'].get('MAPSEC_PALLET_TOWN')
assert town_map['fly'].get('MAPSEC_PALLET_TOWN')==1
assert all(town_map['fly'].get(k) for k in ('MAPSEC_ONE_ISLAND','MAPSEC_SEVEN_ISLAND')),'the Sevii islands are FLY destinations'
(ROOT/'data/world.json').write_text(json.dumps(dict(maps=maps,respawns=respawns,town_map=town_map),ensure_ascii=False,indent=2),encoding='utf-8')
report={m['id']:dict(objects=len(m['npcs']),flagged=sum(n['flag']!='0' for n in m['npcs']),
                     flags=len({n['flag'] for n in m['npcs']}-{'0'}),hidden_items=len(m['hidden_items']),coords=len(m['coords']))
        for m in maps}
(ROOT/'data/world-report.json').write_text(json.dumps(dict(report,dropped_warps=dropped_warps,deleted_link_warps=deleted_link_warps),indent=2)+'\n',encoding='utf-8')
print('Kept',sum(r['objects'] for r in report.values()),'objects (',sum(r['flagged'] for r in report.values()),'flagged),',
      sum(r['hidden_items'] for r in report.values()),'hidden items and',sum(r['coords'] for r in report.values()),'coord events')
# BL-3157: the tracked provenance is what this import computes from the pinned sources alone (CI compares it); the
# player's own file's check goes to an untracked file beside it.
if rom:
    (ROOT/'data/rom-check-world.json').write_text(json.dumps(dict(rom_sha1=hashlib.sha1(rom).hexdigest(),rom_verified_maps=[m['id'] for m in maps]),indent=2))
(ROOT/'data/provenance.json').write_text(json.dumps(dict(repository='https://github.com/pret/pokefirered',revision=REV,
    source_hashes=source_hashes,
    checkpoint='Post-intro exploration; running shoes granted; sign-lady scene complete. Static NPC snapshots; scripted progression and battles not yet ported.'),indent=2))
print('Imported and ROM-verified' if rom else 'Imported (no ROM check)',len(maps),'maps;',sum(len(m['cells']) for m in maps),'original cells')
