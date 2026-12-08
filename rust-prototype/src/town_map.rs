//! The town map and FLY's destinations (0.15.0 R-8). Rules only: the screen is town_map_screen.rs.
//!
//! Source (pokefirered at the pin): region_map.c GetMapsecType (2952-3003: a town is VISITED when its FLAG_WORLD_MAP_ flag is set,
//! NOT_VISITED when it is not, a route is a ROUTE, empty sea NONE; the ROUTE 4 and ROUTE 10 POKe CENTER spots only count when the
//! map is the FLY map, MAPPERM_HAS_FLY_DESTINATIONS), Task_FlyMap case 4 (3935-3950: A on a VISITED section chooses it, and a map
//! that is underground or indoors refuses), SetFlyWarpDestination (4021-4034: the heal location of sMapFlyDestinations, 828-,
//! where SetWarpDestinationToHealLocation, overworld.c 615-620, puts the player at that location's own map, x and y),
//! party_menu.c SetUpFieldMove_Fly (4180: only where Overworld_MapTypeAllowsTeleportAndFly, overworld.c 1240-1249). The grid is
//! region_map_layout_kanto.h LAYER_MAP (22 by 15); tools/import_world.py writes it, and the flags and heal locations, to
//! data/world.json.
//!
//! The picture of FireRed's own map (the graphics/region_map tiles) comes from the player's file (import_battle_art.py town_map_art, found by
//! the symbol map's sTopBar_Pal to sKanto_Tilemap); the screen draws plain blocks of the same grid where the file's pictures are not there.
use crate::escape::Destination;
use crate::{Cell, World};
use serde::Deserialize;
use std::collections::HashMap;

/// MAPSEC_NONE: nothing on the map there.
pub const NONE: &str = "MAPSEC_NONE";

/// The Kanto map as the import wrote it.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct TownMap {
    /// LAYER_MAP, row by row: the section of each of the 22 by 15 cells.
    pub grid: Vec<Vec<String>>,
    /// The Sevii Islands' three pages (region_map_layout_sevii_123.h, _45, _67), each 22 by 15 like `grid`.
    #[serde(default)]
    pub sevii: Vec<Vec<Vec<String>>>,
    /// The words of each section (region_map_sections.json "name").
    pub names: HashMap<String, String>,
    /// The flag that makes a section VISITED (GetMapsecType).
    pub visited_flag: HashMap<String, u16>,
    /// The heal location (1-based, as `World::respawns`) FLY takes a section to.
    pub fly: HashMap<String, u16>,
}

/// GetMapsecType's answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    None,
    Route,
    Visited,
    NotVisited,
}

/// Why FLY does not go to a section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The section is not a place the player has visited (FireRed ignores A there).
    NotVisited,
    /// A visited place whose map this game does not hold yet.
    NowhereToGo,
}

impl TownMap {
    pub fn width(&self) -> i32 {
        self.grid.first().map_or(0, |r| r.len() as i32)
    }
    pub fn height(&self) -> i32 {
        self.grid.len() as i32
    }
    /// The section of a cell; `MAPSEC_NONE` outside the map.
    pub fn section(&self, x: i32, y: i32) -> &str {
        if x < 0 || y < 0 {
            return NONE;
        }
        self.grid.get(y as usize).and_then(|r| r.get(x as usize)).map_or(NONE, String::as_str)
    }
    /// The section's name; empty for the sea.
    pub fn name(&self, section: &str) -> &str {
        self.names.get(section).map_or("", String::as_str)
    }
    /// GetMapsecType: `fly` is the FLY map (MAPPERM_HAS_FLY_DESTINATIONS), `flag` reads the player's flags.
    pub fn kind(&self, section: &str, fly: bool, flag: impl Fn(u16) -> bool) -> Kind {
        if section == NONE {
            return Kind::None;
        }
        if section == "MAPSEC_ROUTE_4_POKECENTER" && !fly {
            return Kind::None;
        }
        match self.visited_flag.get(section) {
            Some(f) if flag(*f) => Kind::Visited,
            Some(_) => Kind::NotVisited,
            None => Kind::Route,
        }
    }
    /// CreateFlyIcons (region_map.c 3558-3575): on the FLY map an icon sits on every cell whose section is a town visited, row by row.
    /// The wall map has none (MAPPERM_HAS_FLY_DESTINATIONS is FALSE there).
    pub fn fly_icons(&self, fly: bool, flag: impl Fn(u16) -> bool) -> Vec<(i32, i32)> {
        if !fly {
            return Vec::new();
        }
        let mut cells = Vec::new();
        for (y, row) in self.grid.iter().enumerate() {
            for (x, section) in row.iter().enumerate() {
                if self.kind(section, true, &flag) == Kind::Visited {
                    cells.push((x as i32, y as i32));
                }
            }
        }
        cells
    }
    /// FireRed's pages in order: Kanto, then the Sevii Islands' three (REGIONMAP_KANTO, REGIONMAP_SEVII123, 45, 67).
    pub fn pages(&self) -> impl Iterator<Item = &Vec<Vec<String>>> {
        std::iter::once(&self.grid).chain(self.sevii.iter())
    }
    /// The page (0 Kanto, 1 to 3 the Sevii pages) and cell of the first cell of a section on any page.
    pub fn place_of(&self, section: &str) -> Option<(usize, (i32, i32))> {
        self.pages().enumerate().find_map(|(page, grid)| {
            grid.iter().enumerate().find_map(|(y, row)| row.iter().position(|s| s == section).map(|x| (page, (x as i32, y as i32))))
        })
    }
    /// The first cell (row by row) of a section.
    pub fn cell_of(&self, section: &str) -> Option<(i32, i32)> {
        self.grid.iter().enumerate().find_map(|(y, row)| row.iter().position(|s| s == section).map(|x| (x as i32, y as i32)))
    }
}

/// sAnim_FlyIcon (region_map.c 784-788): picture 0 for 30 frames, picture 1 (tile 4) for 60, then again; `frames` counts 60ths of a second.
pub fn fly_icon_frame(frames: u32) -> usize {
    usize::from(frames % 90 >= 30)
}

/// Overworld_MapTypeAllowsTeleportAndFly: a route, a town, a city or an ocean route. An import with no map types reads its
/// indoor flag, as `Map::outdoors` does.
pub fn allows_fly(world: &World, map: &str) -> bool {
    world.maps.iter().find(|m| m.id == map).is_some_and(|m| {
        if m.map_type.is_empty() {
            !m.indoor
        } else {
            matches!(m.map_type.as_str(), "MAP_TYPE_ROUTE" | "MAP_TYPE_TOWN" | "MAP_TYPE_OCEAN_ROUTE" | "MAP_TYPE_CITY")
        }
    })
}

/// The section the map belongs to (its header's regionMapSectionId).
pub fn section_of<'a>(world: &'a World, map: &str) -> Option<&'a str> {
    world.maps.iter().find(|m| m.id == map).map(|m| m.region_section.as_str()).filter(|s| !s.is_empty())
}

/// A on `section` of the FLY map: the heal location's cell where the player lands, or why not. Nothing about the party or the
/// move: that is the caller's.
pub fn fly_destination(world: &World, section: &str, flag: impl Fn(u16) -> bool) -> Result<Destination, Refusal> {
    let map = world.town_map.as_ref().ok_or(Refusal::NotVisited)?;
    if map.kind(section, true, flag) != Kind::Visited {
        return Err(Refusal::NotVisited);
    }
    let heal = *map.fly.get(section).ok_or(Refusal::NowhereToGo)?;
    let spot = world.respawns.get(usize::from(heal).wrapping_sub(1)).ok_or(Refusal::NowhereToGo)?;
    let name = spot.fly_map.as_ref().ok_or(Refusal::NowhereToGo)?;
    let target = world.maps.iter().find(|m| &m.id == name).ok_or(Refusal::NowhereToGo)?;
    let cell = Cell(spot.fly_x, spot.fly_y);
    if !target.in_bounds(cell) {
        return Err(Refusal::NowhereToGo);
    }
    Ok(Destination { map: name.clone(), cell })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map() -> TownMap {
        let mut m = TownMap { grid: vec![vec![NONE.into(); 3]; 2], ..Default::default() };
        m.grid[0][1] = "MAPSEC_PALLET_TOWN".into();
        m.grid[1][2] = "MAPSEC_ROUTE_1".into();
        m.grid[1][0] = "MAPSEC_ROUTE_4_POKECENTER".into();
        m.names.insert("MAPSEC_PALLET_TOWN".into(), "PALLET TOWN".into());
        m.visited_flag.insert("MAPSEC_PALLET_TOWN".into(), 0x890);
        m.visited_flag.insert("MAPSEC_ROUTE_4_POKECENTER".into(), 0x8A2);
        m
    }

    /// GetMapsecType: visited, not visited, a route, the sea, and the POKe CENTER spot only on the FLY map.
    #[test]
    fn a_section_is_what_get_mapsec_type_says() {
        let m = map();
        let none = |_| false;
        assert_eq!(m.kind("MAPSEC_PALLET_TOWN", true, none), Kind::NotVisited);
        assert_eq!(m.kind("MAPSEC_PALLET_TOWN", true, |f| f == 0x890), Kind::Visited);
        assert_eq!(m.kind("MAPSEC_ROUTE_1", true, none), Kind::Route);
        assert_eq!(m.kind(NONE, true, none), Kind::None);
        assert_eq!(m.kind("MAPSEC_ROUTE_4_POKECENTER", false, |_| true), Kind::None);
        assert_eq!(m.kind("MAPSEC_ROUTE_4_POKECENTER", true, |_| true), Kind::Visited);
        assert_eq!((m.section(1, 0), m.section(9, 9), m.name("MAPSEC_PALLET_TOWN"), m.cell_of("MAPSEC_ROUTE_1")), ("MAPSEC_PALLET_TOWN", NONE, "PALLET TOWN", Some((2, 1))));
    }

    /// The import's own data: the grid is 22 by 15, Pallet Town is where FireRed has it, and each town FLY can reach names a
    /// heal location whose map and cell exist.
    #[test]
    fn the_imported_map_is_firered_s() {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let t = world.town_map.as_ref().expect("the import wrote the town map");
        assert_eq!((t.width(), t.height()), (22, 15));
        assert_eq!(t.section(4, 11), "MAPSEC_PALLET_TOWN");
        assert_eq!(t.visited_flag["MAPSEC_PALLET_TOWN"], 0x890);
        assert!(allows_fly(&world, "pallet") && !allows_fly(&world, "home"));
    }

    /// CreateFlyIcons: the FLY map puts an icon on each cell of a visited town, the wall map none; the icon blinks 30 frames, then 60.
    #[test]
    fn the_fly_map_has_an_icon_on_every_visited_town_cell() {
        let m = map();
        let visited = |f: u16| f == 0x890;
        assert_eq!(m.fly_icons(true, visited), vec![(1, 0)]);
        assert!(m.fly_icons(false, visited).is_empty());
        assert!(m.fly_icons(true, |_| false).is_empty());
        assert_eq!(m.fly_icons(true, |_| true), vec![(1, 0), (0, 1)]);
        assert_eq!((fly_icon_frame(0), fly_icon_frame(29), fly_icon_frame(30), fly_icon_frame(89), fly_icon_frame(90)), (0, 0, 1, 1, 0));
    }

    /// FLY lands at the heal location's own cell (heal_locations.json: Pallet Town (6, 8)); a town not visited is refused.
    #[test]
    fn fly_lands_on_the_heal_location_and_refuses_an_unvisited_town() {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let visited = |f: u16| f == 0x890;
        let to = fly_destination(&world, "MAPSEC_PALLET_TOWN", visited).unwrap();
        assert_eq!((to.map.as_str(), to.cell), ("pallet", Cell(6, 8)));
        assert_eq!(fly_destination(&world, "MAPSEC_VIRIDIAN_CITY", visited), Err(Refusal::NotVisited));
        assert_eq!(fly_destination(&world, "MAPSEC_ROUTE_1", |_| true), Err(Refusal::NotVisited));
        assert_eq!(fly_destination(&world, NONE, |_| true), Err(Refusal::NotVisited));
    }
}
