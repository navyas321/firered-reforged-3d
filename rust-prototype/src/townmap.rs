//! The TOWN MAP's rules, FireRed's own (region_map.c): the 22 x 15 grid of sections, where the cursor starts (the player's
//! place), how a press moves it and what is under it. The data is tools/import_townmap.py's (data/townmap.json), read from
//! the decomp; nothing here knows a town's name. The screen that draws it is town_map_screen.rs.
use crate::{Cell, World};
use serde::Deserialize;
use std::collections::HashMap;

pub const WIDTH: i32 = 22;
pub const HEIGHT: i32 = 15;

#[derive(Debug, Deserialize)]
pub struct Section {
    pub name: String,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default)]
    pub w: i32,
    #[serde(default)]
    pub h: i32,
}

#[derive(Debug, Deserialize)]
pub struct Flagged {
    pub id: u16,
}

#[derive(Debug, Deserialize)]
pub struct Fixed {
    pub map: Option<String>,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Deserialize)]
pub struct MapRow {
    pub id: String,
    pub section: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub w: i32,
    pub h: i32,
}

#[derive(Debug, Deserialize)]
pub struct Data {
    pub cancel: [i32; 2],
    pub sections: HashMap<String, Section>,
    pub map_layer: Vec<Vec<String>>,
    pub dungeon_layer: Vec<Vec<String>>,
    pub map_types: HashMap<String, Flagged>,
    pub dungeon_types: HashMap<String, Flagged>,
    pub overrides: HashMap<String, Vec<Fixed>>,
    pub maps: HashMap<String, MapRow>,
    pub texts: HashMap<String, String>,
}

/// What a section is on the map (GetMapsecType): nothing, a route (always shown), a town or place the player has been to
/// (its FLAG_WORLD_MAP_ flag), or one he has not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    None,
    Route,
    Visited,
    NotVisited,
}

impl Data {
    pub fn source() -> &'static Data {
        static DATA: std::sync::OnceLock<Data> = std::sync::OnceLock::new();
        DATA.get_or_init(|| serde_json::from_str(include_str!("../data/townmap.json")).expect("FireRed's region map data"))
    }
    /// The section id in a cell of the map layer or the dungeon layer; None for MAPSEC_NONE or off the grid.
    pub fn section_at(&self, dungeon: bool, x: i32, y: i32) -> Option<&str> {
        if !(0..WIDTH).contains(&x) || !(0..HEIGHT).contains(&y) {
            return None;
        }
        let id = &(if dungeon { &self.dungeon_layer } else { &self.map_layer })[y as usize][x as usize];
        (id != "MAPSEC_NONE").then_some(id.as_str())
    }
    pub fn name(&self, id: &str) -> &str {
        self.sections.get(id).map_or("", |s| s.name.as_str())
    }
    /// GetMapsecType / GetDungeonMapsecType: the kind of a section by the world-map flags the player has.
    pub fn kind(&self, dungeon: bool, id: Option<&str>, flag: &dyn Fn(u16) -> bool) -> Kind {
        let Some(id) = id else { return Kind::None };
        match (if dungeon { &self.dungeon_types } else { &self.map_types }).get(id) {
            Some(f) if flag(f.id) => Kind::Visited,
            Some(_) => Kind::NotVisited,
            None => Kind::Route,
        }
    }
    /// Where the cursor starts (GetPlayerPositionOnRegionMap and its overrides): `source` the player's map (pret's name),
    /// `cell` his cell there, `escape` the map (pret's name) and cell outside the door he came in by, for a building.
    pub fn start(&self, source: &str, cell: Cell, escape: Option<(&str, Cell)>) -> (i32, i32) {
        let Some(here) = self.maps.get(source) else { return (0, 0) };
        // The fixed cells (the section of the map the player is in; a row that names a map is for that map only).
        if let Some(rows) = self.overrides.get(&here.section) {
            if let Some(f) = rows.iter().find(|f| f.map.as_deref().is_none_or(|m| m == here.id)) {
                return (f.x, f.y);
            }
        }
        // Indoors, the place is the door's outside (the escape warp's map and cell, and that map's own section).
        let (row, at) = match (here.kind.as_str(), escape.and_then(|(s, c)| self.maps.get(s).map(|r| (r, c)))) {
            ("MAP_TYPE_INDOOR" | "MAP_TYPE_UNDERGROUND", Some(found)) => found,
            _ => (here, cell),
        };
        let Some(sec) = self.sections.get(&row.section).filter(|s| s.w > 0 && s.h > 0) else { return (0, 0) };
        let scale = |at: i32, size: i32, over: i32| ((at / (size / over).max(1)).min(over - 1)).max(0);
        (sec.x + scale(at.0, row.w, sec.w), sec.y + scale(at.1, row.h, sec.h))
    }
}

/// The map (our id) and cell outside the door of a building: the destination of the first warp that leads outdoors, following
/// the building's warps floor by floor (a stair to the floor below) until one does. FireRed keeps this as the "escape warp".
pub fn escape_of(world: &World, map: &str) -> Option<(String, Cell)> {
    let mut at = map.to_string();
    for _ in 0..4 {
        let m = world.maps.iter().find(|m| m.id == at)?;
        if !m.indoor {
            return None;
        }
        let outside = m.warps.iter().find(|w| world.maps.iter().any(|o| o.id == w.map && !o.indoor));
        if let Some(w) = outside {
            return Some((w.map.clone(), w.to));
        }
        at = m.warps.iter().map(|w| w.map.clone()).find(|d| *d != at)?;
    }
    None
}

/// One press on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
}

/// What a press did: the cursor moved (the name under it changes), the map closes, or nothing happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    Moved,
    Close,
}

/// The cursor (HandleRegionMapInput): a cell a press, held to the grid's edge; A on the CANCEL cell and B close the map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor {
    pub x: i32,
    pub y: i32,
}

impl Cursor {
    pub fn press(&mut self, data: &Data, press: Press) -> Outcome {
        let (dx, dy) = match press {
            Press::Up => (0, -1),
            Press::Down => (0, 1),
            Press::Left => (-1, 0),
            Press::Right => (1, 0),
            Press::A if [self.x, self.y] == data.cancel => return Outcome::Close,
            Press::A => return Outcome::Nothing,
            Press::B => return Outcome::Close,
        };
        let (x, y) = (self.x + dx, self.y + dy);
        if !(0..WIDTH).contains(&x) || !(0..HEIGHT).contains(&y) {
            return Outcome::Nothing;
        }
        (self.x, self.y) = (x, y);
        Outcome::Moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        World::load(std::path::Path::new("data/world.json")).unwrap()
    }
    /// The player's start from our world's map: pret's name for it, and the escape for a building.
    fn start(world: &World, map: &str, cell: Cell) -> (i32, i32) {
        let m = world.maps.iter().find(|m| m.id == map).unwrap();
        let escape = escape_of(world, map);
        let escape = escape.as_ref().map(|(id, c)| (world.maps.iter().find(|m| m.id == *id).unwrap().source.as_str(), *c));
        Data::source().start(&m.source, cell, escape)
    }

    /// region_map.c: the cursor of a player in a town starts in the town's section (the town is one cell: Pallet Town's is
    /// (4, 11)); on a route it is scaled into the route's cells; in a building it is the door's outside.
    #[test]
    fn the_cursor_starts_at_the_players_place() {
        let (d, w) = (Data::source(), world());
        let pallet = start(&w, "pallet", Cell(10, 10));
        assert_eq!(pallet, (4, 11));
        assert_eq!(d.section_at(false, pallet.0, pallet.1), Some("MAPSEC_PALLET_TOWN"));
        assert_eq!(d.name("MAPSEC_PALLET_TOWN"), "PALLET TOWN");
        // Route 1 is two cells tall (y 9 and 10): its top half is the upper cell, its bottom half the lower.
        let route1 = w.maps.iter().find(|m| m.id == "route1").unwrap();
        let top = start(&w, "route1", Cell(10, 2));
        let bottom = start(&w, "route1", Cell(10, route1.height() as i32 - 2));
        assert_eq!((top, bottom), ((4, 9), (4, 10)));
        // Inside the player's house he is where the door is: Pallet Town's cell.
        assert_eq!(start(&w, "home", Cell(4, 7)), (4, 11));
        assert_eq!(start(&w, "bedroom", Cell(3, 3)), (4, 11));
    }

    #[test]
    fn a_press_moves_one_cell_to_the_grids_edge_and_cancel_and_b_close() {
        let d = Data::source();
        let mut c = Cursor { x: 0, y: 0 };
        assert_eq!(c.press(d, Press::Up), Outcome::Nothing);
        assert_eq!(c.press(d, Press::Left), Outcome::Nothing);
        assert_eq!(c.press(d, Press::Right), Outcome::Moved);
        assert_eq!((c.x, c.y), (1, 0));
        assert_eq!(c.press(d, Press::A), Outcome::Nothing);
        c = Cursor { x: d.cancel[0], y: d.cancel[1] };
        assert_eq!(c.press(d, Press::A), Outcome::Close);
        assert_eq!(Cursor::default().press(d, Press::B), Outcome::Close);
        c = Cursor { x: WIDTH - 1, y: HEIGHT - 1 };
        assert_eq!((c.press(d, Press::Right), c.press(d, Press::Down)), (Outcome::Nothing, Outcome::Nothing));
    }

    /// GetMapsecType: a town is NOT_VISITED until its FLAG_WORLD_MAP flag is set (by the town's own script, setworldmapflag), a
    /// route is a route always, an empty cell nothing.
    #[test]
    fn a_town_is_visited_by_its_world_map_flag() {
        let d = Data::source();
        let flag = d.map_types["MAPSEC_PALLET_TOWN"].id;
        assert_eq!(d.kind(false, Some("MAPSEC_PALLET_TOWN"), &|_| false), Kind::NotVisited);
        assert_eq!(d.kind(false, Some("MAPSEC_PALLET_TOWN"), &|f| f == flag), Kind::Visited);
        assert_eq!(d.kind(false, Some("MAPSEC_ROUTE_1"), &|_| false), Kind::Route);
        assert_eq!(d.kind(false, None, &|_| true), Kind::None);
    }
}
