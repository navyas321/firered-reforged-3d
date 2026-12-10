//! The scripts a tile starts when A is pressed facing it (field_control_avatar.c GetInteractedMetatileScript, 515-599): FireRed answers the tile in front
//! of the player by its metatile behaviour (metatile_behaviors.h) when no person, sign or hidden item answers first, and some of its rows ask the
//! player to face north (metatile_behavior.c MetatileBehavior_IsPlayerFacing..., which return FALSE for any other direction). One table, the decomp's
//! own order; `Game::interact_at` asks it. MsgSetSignpost (the Indigo Plateau signs, the Poke Mart and Pokemon Center signs) only changes how the
//! box is drawn, which the game does not tell a sign's box from another; MetatileBehavior_IsPolishedWindow and ..._IsBeautifulSkyWindow are FALSE for
//! every tile in FireRed, so those two rows of the C function start nothing and are not here.
use crate::{Cell, NORTH};

/// A row: the behaviour, whether it answers only a player who faces north, the script it starts.
pub type Row = (u16, bool, &'static str);

pub const ROWS: [Row; 32] = [
    (0x83, false, "EventScript_PC"),                                          // MB_PC
    (0x85, false, "EventScript_WallTownMap"),                                 // MB_REGION_MAP
    (0x81, false, "EventScript_Bookshelf"),                                   // MB_BOOKSHELF
    (0x82, false, "EventScript_PokeMartShelf"),                               // MB_POKEMART_SHELF
    (0x90, false, "EventScript_Food"),                                        // MB_FOOD
    (0xa0, false, "EventScript_ImpressiveMachine"),                           // MB_IMPRESSIVE_MACHINE
    (0x93, false, "EventScript_Blueprints"),                                  // MB_BLUEPRINTS
    (0xa1, false, "EventScript_VideoGame"),                                   // MB_VIDEO_GAME
    (0xa2, false, "EventScript_Burglary"),                                    // MB_BURGLARY
    (0x97, false, "EventScript_Computer"),                                    // MB_COMPUTER
    (0xa3, false, "TrainerTower_EventScript_ShowTime"),                       // MB_TRAINER_TOWER_MONITOR
    (0x86, true, "EventScript_PlayerFacingTVScreen"),                         // MB_TELEVISION
    (0x89, false, "EventScript_Cabinet"),                                     // MB_CABINET
    (0x8a, false, "EventScript_Kitchen"),                                     // MB_KITCHEN
    (0x8b, false, "EventScript_Dresser"),                                     // MB_DRESSER
    (0x8c, false, "EventScript_Snacks"),                                      // MB_SNACKS
    (0x94, false, "EventScript_Painting"),                                    // MB_PAINTING
    (0x95, false, "EventScript_PowerPlantMachine"),                           // MB_POWER_PLANT_MACHINE
    (0x96, false, "EventScript_Telephone"),                                   // MB_TELEPHONE
    (0x98, false, "EventScript_AdvertisingPoster"),                           // MB_ADVERTISING_POSTER
    (0x99, false, "EventScript_TastyFood"),                                   // MB_FOOD_SMELLS_TASTY
    (0x9a, false, "EventScript_TrashBin"),                                    // MB_TRASH_BIN
    (0x9b, false, "EventScript_Cup"),                                         // MB_CUP
    (0x9e, false, "EventScript_BlinkingLights"),                              // MB_BLINKING_LIGHTS
    (0x9f, false, "EventScript_NeatlyLinedUpTools"),                          // MB_NEATLY_LINED_UP_TOOLS
    (0x8d, true, "CableClub_EventScript_ShowWirelessCommunicationScreen"),    // MB_CABLE_CLUB_WIRELESS_MONITOR
    (0x8f, false, "EventScript_Questionnaire"),                               // MB_QUESTIONNAIRE
    (0x8e, true, "CableClub_EventScript_ShowBattleRecords"),                  // MB_BATTLE_RECORDS
    (0x91, false, "EventScript_Indigo_UltimateGoal"),                         // MB_INDIGO_PLATEAU_SIGN_1
    (0x92, false, "EventScript_Indigo_HighestAuthority"),                     // MB_INDIGO_PLATEAU_SIGN_2
    (0x88, true, "EventScript_PokemartSign"),                                 // MB_POKEMART_SIGN
    (0x87, true, "EventScript_PokecenterSign"),                               // MB_POKEMON_CENTER_SIGN
];

/// The script a tile of this behaviour starts for a player who faces `facing`, None when FireRed's table has no row for it (or the row wants him to face
/// north and he does not).
pub fn script(behavior: u16, facing: Cell) -> Option<&'static str> {
    ROWS.iter().find(|r| r.0 == behavior && (!r.1 || facing == NORTH)).map(|r| r.2)
}

/// Whether some row answers a tile of this behaviour (for the free walk, which looks for the cells around him that answer A).
pub fn answers(behavior: u16) -> bool {
    ROWS.iter().any(|r| r.0 == behavior)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{game_data, Game, World, EAST, SOUTH, WEST};

    fn world() -> World {
        World::load(&game_data("world.json")).unwrap()
    }

    /// Behaviours no map of the game has a tile of (FireRed's maps have none either: the decomp's rows are there for the table's sake).
    const NOT_ON_ANY_MAP: [u16; 2] = [0xa0, 0xa1];

    /// A cell the player can stand on that faces `q` along `d`, where nothing but the tile itself can answer A at `q` (no person, sign, hidden item or bed).
    fn stand_facing(world: &World, map: &str, q: Cell, d: Cell) -> Option<Cell> {
        let m = world.map(map);
        let p = Cell(q.0 - d.0, q.1 - d.1);
        let free = m.walkable(p) && !m.warps.iter().any(|w| w.at == p);
        let clear = !m.npcs.iter().any(|n| n.claims(q)) && !m.signs.iter().any(|s| s.at == q) && !m.hidden.iter().any(|h| h.at == q) && !crate::bed_cells(map).contains(&q);
        (free && clear).then_some(p)
    }

    /// The first tile of the world with this behaviour that a player can face along `d`: the map and the tile.
    fn find_tile(world: &World, behavior: u16, d: Cell) -> Option<(String, Cell, Cell)> {
        for m in &world.maps {
            for y in 0..m.height() as i32 {
                for x in 0..m.width() as i32 {
                    let q = Cell(x, y);
                    if m.behavior(q) == behavior {
                        if let Some(p) = stand_facing(world, &m.id, q, d) {
                            return Some((m.id.clone(), q, p));
                        }
                    }
                }
            }
        }
        None
    }

    fn pressed(world: &World, map: &str, at: Cell, facing: Cell, scripts: bool) -> Option<String> {
        let mut g = Game::new(world, map);
        g.position = at;
        g.facing = facing;
        g.field_scripts = scripts;
        g.interact(world);
        g.pending_script.map(|s| s.0)
    }

    /// The table is the decomp's: 32 rows, each behaviour once, the five that want him facing north (metatile_behavior.c IsPlayerFacingTVScreen, ...CableClubWirelessMonitor,
    /// ...BattleRecords, ...PokeMartSign, ...PokemonCenterSign).
    #[test]
    fn the_table_has_a_row_per_behaviour_of_the_decomp_and_the_facing_ones_want_north() {
        let all: Vec<&Row> = ROWS.iter().collect();
        assert_eq!(all.len(), 32, "GetInteractedMetatileScript's 34 rows less the two that are FALSE for every tile");
        let mut behaviours: Vec<u16> = all.iter().map(|r| r.0).collect();
        behaviours.sort();
        behaviours.dedup();
        assert_eq!(behaviours.len(), 32, "each behaviour once");
        let north: Vec<&str> = all.iter().filter(|r| r.1).map(|r| r.2).collect();
        assert_eq!(
            north,
            ["EventScript_PlayerFacingTVScreen", "CableClub_EventScript_ShowWirelessCommunicationScreen", "CableClub_EventScript_ShowBattleRecords", "EventScript_PokemartSign", "EventScript_PokecenterSign"],
            "the rows that ask for north"
        );
    }

    /// Pure rule: a row that wants north answers north and nothing else; every other row answers every way.
    #[test]
    fn a_row_that_wants_north_answers_north_alone() {
        for r in ROWS.iter() {
            for d in [NORTH, SOUTH, EAST, WEST] {
                assert_eq!(script(r.0, d), (!r.1 || d == NORTH).then_some(r.2), "{} facing {d:?}", r.2);
            }
        }
        assert_eq!(script(0x00, NORTH), None, "a plain tile starts nothing");
        assert_eq!(script(0x84, NORTH), None, "a signpost's own script is its sign's (a background event), not the tile's");
    }

    /// Every row, in the world's own maps: A facing a tile of the behaviour starts the row's script (a row that wants north is asked facing north, the others from
    /// whichever side a player can stand); a row that wants north starts nothing for a player who faces the tile from a side or from above.
    #[test]
    fn a_on_each_tile_starts_its_script_and_the_wrong_facing_starts_nothing() {
        let world = world();
        let mut shown = 0;
        for r in ROWS.iter() {
            let ways: &[Cell] = if r.1 { &[NORTH] } else { &[NORTH, SOUTH, EAST, WEST] };
            let found = ways.iter().find_map(|d| find_tile(&world, r.0, *d).map(|(m, q, p)| (*d, m, q, p)));
            let Some((d, map, q, p)) = found else {
                assert!(NOT_ON_ANY_MAP.contains(&r.0), "{}: a tile of behaviour {:#x} a player can face, on some map", r.2, r.0);
                assert!(!world.maps.iter().any(|m| (0..m.height() as i32).any(|y| (0..m.width() as i32).any(|x| m.behavior(Cell(x, y)) == r.0))), "{:#x} is on no map", r.0);
                continue;
            };
            assert_eq!(pressed(&world, &map, p, d, true).as_deref(), Some(r.2), "{map} {q:?}: A facing {d:?} starts {}", r.2);
            assert_eq!(pressed(&world, &map, p, d, false), None, "{map} {q:?}: with the story's scripts off no script starts (a PC opens the boxes)");
            if r.1 {
                let others = [SOUTH, EAST, WEST].into_iter().find_map(|d| find_tile(&world, r.0, d).map(|(m, q, p)| (d, m, q, p)));
                let (d, map, q, p) = others.unwrap_or_else(|| panic!("{}: a tile of behaviour {:#x} the player can face from a side or from above", r.2, r.0));
                assert_eq!(pressed(&world, &map, p, d, true), None, "{map} {q:?}: facing {d:?} the tile of {} starts nothing", r.2);
            }
            shown += 1;
        }
        assert_eq!(shown, 30, "thirty rows are tried (the machine and the video game are on no map)");
    }
}
