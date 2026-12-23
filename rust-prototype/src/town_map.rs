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

/// One page of the town map: Kanto's, or one of the three Sevii pages (region_map_layout_*.h).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Page {
    /// "kanto", "sevii123", "sevii45", "sevii67".
    pub id: String,
    /// LAYER_MAP, row by row: the section of each of the 22 by 15 cells.
    pub grid: Vec<Vec<String>>,
    /// A Sevii page's own list of sections (region_map.c sSeviiMapsecs): a player standing in one is on this page when the map opens. Kanto's
    /// page has an empty list; the import writes it for every page, and a world without it does not load.
    pub sections: Vec<String>,
    /// LAYER_DUNGEON, the same 22 by 15 cells: the dungeon on each (MAPSEC_NONE: none). Empty in a world made before it was written.
    #[serde(default)]
    pub dungeons: Vec<Vec<String>>,
}

/// The flags that open the Sevii pages.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct Unlock {
    /// FLAG_SYS_SEVII_MAP_123: the switch button, and the Sevii 1-2-3 page.
    pub sevii_123: u16,
    /// FLAG_SYS_SEVII_MAP_4567: the other two Sevii pages.
    pub sevii_4567: u16,
}

/// The town map as the import wrote it: its pages, the Kanto page first.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct TownMap {
    /// Kanto, Sevii 1-2-3, Sevii 4-5, Sevii 6-7, in the order of region_map.c's REGIONMAP_ constants.
    pub pages: Vec<Page>,
    /// Each section's box on its page: x, y (sMapSectionTopLeftCorners) and width, height in cells (sMapSectionDimensions). The import writes it.
    pub boxes: HashMap<String, [i32; 4]>,
    /// Every section from SEVII_MAPSEC_START (= MAPSEC_ONE_ISLAND) on, in the order of region_map_sections.json (InitRegionMapType 1032 looks only
    /// these up in the pages' lists). The import writes it; a world without it does not load.
    pub sevii: Vec<String>,
    /// Every section before SEVII_MAPSEC_START, in region_map_sections.json's order: the ones InitRegionMapType opens Kanto's page for. The import writes it.
    pub kanto: Vec<String>,
    pub unlock: Unlock,
    /// Navel Rock and Birth Island are no section to the cursor until this flag (GetMapsecUnderCursor, region_map.c 2932).
    pub hidden_until: HashMap<String, u16>,
    /// The dungeons that are none to the cursor until a flag (GetDungeonMapsecUnderCursor: the Cerulean Cave).
    #[serde(default)]
    pub dungeon_hidden: HashMap<String, u16>,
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
    /// The Kanto page's grid (the first page): what a map without the Sevii pages is.
    pub fn grid(&self) -> &[Vec<String>] {
        self.pages.first().expect("the town map has no Kanto page").grid.as_slice()
    }
    pub fn width(&self) -> i32 {
        self.grid().first().map_or(0, |r| r.len() as i32)
    }
    pub fn height(&self) -> i32 {
        self.grid().len() as i32
    }
    /// The section of a cell of the Kanto page; `MAPSEC_NONE` outside the map.
    pub fn section(&self, x: i32, y: i32) -> &str {
        self.section_on(0, x, y)
    }
    /// The section of a cell of a page; `MAPSEC_NONE` outside the page.
    pub fn section_on(&self, page: usize, x: i32, y: i32) -> &str {
        let page = self.pages.get(page).unwrap_or_else(|| panic!("the town map has no page {page}"));
        if x < 0 || y < 0 {
            return NONE;
        }
        page.grid.get(y as usize).and_then(|r| r.get(x as usize)).map_or(NONE, String::as_str)
    }
    /// GetDungeonMapsecUnderCursor (region_map.c 2937): whether the cell has a dungeon on it.
    pub fn dungeon_at(&self, page: usize, x: i32, y: i32, flag: impl Fn(u16) -> bool) -> bool {
        let cell = (x >= 0 && y >= 0).then(|| self.pages.get(page)?.dungeons.get(y as usize)?.get(x as usize)).flatten();
        cell.is_some_and(|s| s != NONE && self.dungeon_hidden.get(s).is_none_or(|f| flag(*f)))
    }
    /// InitRegionMapType (region_map.c 1007-1050): the page the map opens on is Kanto's for a section before SEVII_MAPSEC_START, else the Sevii
    /// page whose sSeviiMapsecs list holds it (the loop at 1032-1045). A section from SEVII_MAPSEC_START on that is in no list would run that
    /// loop past its array: it stops here with its name (the import stops on a map that has one, import_world.py). A player always stands in a
    /// section: none (MAPSEC_NONE, an empty name) is an error too.
    pub fn start_page(&self, section: &str) -> usize {
        if section == NONE || section.is_empty() {
            panic!("the player stands in no map section, so the town map has no page to open on");
        }
        if let Some(i) = self.pages.iter().position(|p| p.sections.iter().any(|s| s == section)) {
            return i;
        }
        if self.sevii.iter().any(|s| s == section) {
            panic!("section {section} is from SEVII_MAPSEC_START on and in no sSeviiMapsecs list (region_map.c 1032-1045 would read past the array)");
        }
        assert!(self.kanto.iter().any(|s| s == section), "{section} is no map section of region_map_sections.json, so the town map has no page to open on");
        0
    }
    /// The pages the player can show. Without FLAG_SYS_SEVII_MAP_123 there is no switch button (InitRegionMapType 1028-1029), so the map shows
    /// the one page it opened on (1047-1048: selectedRegion = playersRegion = `start_page(standing)`), never another. With the flag: Kanto and
    /// Sevii 1-2-3; with FLAG_SYS_SEVII_MAP_4567 all four (InitSwitchMapMenu 1556-1559: maxSelection 3, 1 or 0); the page the player stands on
    /// is one of them too, whatever the flags say, since the map opens on it.
    pub fn open_pages(&self, standing: &str, flag: impl Fn(u16) -> bool) -> Vec<usize> {
        let here = self.start_page(standing);
        if !flag(self.unlock.sevii_123) {
            return vec![here];
        }
        let last = if flag(self.unlock.sevii_4567) { 3 } else { 1 };
        assert!(self.pages.len() > last, "the town map has {} pages and the flags open pages up to {last}", self.pages.len());
        let mut open: Vec<usize> = (0..=last).collect();
        if !open.contains(&here) {
            open.push(here);
        }
        open
    }
    /// Whether the switch button is on the map (MAPPERM_HAS_SWITCH_BUTTON): only the Town Map item's map has it (sRegionMapPermissions,
    /// region_map.c 596-616: NORMAL yes, WALL and FLY no), and InitRegionMapType 1028-1029 turns it off without FLAG_SYS_SEVII_MAP_123.
    pub fn has_switch(&self, ty: MapType, flag: impl Fn(u16) -> bool) -> bool {
        ty == MapType::Item && flag(self.unlock.sevii_123)
    }
    /// GetMapsecUnderCursor (region_map.c 2932): Navel Rock and Birth Island are no section to the cursor until the player has been to
    /// Navel Rock's exterior.
    pub fn under_cursor<'a>(&'a self, section: &'a str, flag: impl Fn(u16) -> bool) -> &'a str {
        match self.hidden_until.get(section) {
            Some(f) if !flag(*f) => NONE,
            _ => section,
        }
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
        self.fly_icons_on(0, fly, flag)
    }
    /// The same on one page.
    pub fn fly_icons_on(&self, page: usize, fly: bool, flag: impl Fn(u16) -> bool) -> Vec<(i32, i32)> {
        if !fly {
            return Vec::new();
        }
        let mut cells = Vec::new();
        for (y, row) in self.pages.get(page).unwrap_or_else(|| panic!("the town map has no page {page}")).grid.iter().enumerate() {
            for (x, section) in row.iter().enumerate() {
                if self.kind(section, true, &flag) == Kind::Visited {
                    cells.push((x as i32, y as i32));
                }
            }
        }
        cells
    }
    /// The first cell (row by row) of a section on the Kanto page.
    pub fn cell_of(&self, section: &str) -> Option<(i32, i32)> {
        self.cell_of_on(0, section)
    }
    /// The first cell (row by row) of a section on a page.
    pub fn cell_of_on(&self, page: usize, section: &str) -> Option<(i32, i32)> {
        self.pages.get(page).unwrap_or_else(|| panic!("the town map has no page {page}")).grid.iter().enumerate().find_map(|(y, row)| row.iter().position(|s| s == section).map(|x| (x as i32, y as i32)))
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

/// GetPlayerPositionOnRegionMap (region_map.c 3096-3171): the player's map section and the cell of his icon on the page. The section and the
/// position come from the map he stands on in a town, city, route, underwater or ocean route map; from the escape warp's map in an underground
/// map (or one of no known type); from the dynamic warp's map in a secret base; indoors from the escape warp's map too, the section being the
/// room's own unless that is MAPSEC_SPECIAL_AREA (then the dynamic warp's map gives both). The position is scaled into the section's box
/// (3157-3170: divided by width / box width, at least 1, and kept inside the box) and moved by the box's corner. Each missing piece is a named error.
pub fn player_icon(world: &World, map_id: &str, position: (i32, i32), escape: Option<&(String, Cell)>, dynamic: Option<&(String, Cell)>) -> Result<(String, (i32, i32)), String> {
    let town = world.town_map.as_ref().ok_or("the world has no town map")?;
    let find = |id: &str| world.maps.iter().find(|m| m.id == id).ok_or_else(|| format!("no map {id}"));
    let here = find(map_id)?;
    // A made zone's cell is shown where FireRed's own cell of it lies: the box is divided by FireRed's map.
    let own = |m: &crate::Map, x: i32, y: i32| {
        let made = world.laid.as_deref().and_then(|laid| laid.firered_at(&m.id, Cell(x, y)));
        made.map_or((x, y, m.width(), m.height()), |(c, w, h)| (c.0, c.1, w, h))
    };
    let via = |warp: Option<&(String, Cell)>, what: &str| -> Result<(String, i32, i32, usize, usize), String> {
        let (id, cell) = warp.ok_or_else(|| format!("map {map_id} ({}) needs the {what}, which this game does not have", here.map_type))?;
        let m = find(id)?;
        let (x, y, w, h) = own(m, cell.0, cell.1);
        Ok((m.region_section.clone(), x, y, w, h))
    };
    let (section, x, y, width, height) = match here.map_type.as_str() {
        "MAP_TYPE_UNDERGROUND" | "MAP_TYPE_UNKNOWN" => via(escape, "escape warp")?,
        "MAP_TYPE_SECRET_BASE" => via(dynamic, "dynamic warp")?,
        "MAP_TYPE_INDOOR" => {
            if here.region_section != "MAPSEC_SPECIAL_AREA" {
                let (_, x, y, w, h) = via(escape, "escape warp")?;
                (here.region_section.clone(), x, y, w, h)
            } else {
                via(dynamic, "dynamic warp")?
            }
        }
        _ => {
            let (x, y, w, h) = own(here, position.0, position.1);
            (here.region_section.clone(), x, y, w, h)
        }
    };
    let [bx, by, bw, bh] = *town.boxes.get(&section).ok_or_else(|| format!("section {section} has no box in sMapSectionDimensions"))?;
    if bw <= 0 || bh <= 0 {
        return Err(format!("section {section} has a box of {bw} by {bh} cells in sMapSectionDimensions (the decomp would divide by zero)"));
    }
    Ok((section, (bx + scale_into_box(x, width, bw), by + scale_into_box(y, height, bh))))
}

/// region_map.c 3157-3170 for one axis: `pos` and `size` are the map's (u16 and the layout's), `cells` the box's. The C divides `size / cells`
/// (a zero quotient becomes 1), divides the position by it and keeps it inside the box. The position is a u16 there: a negative one wraps.
fn scale_into_box(pos: i32, size: usize, cells: i32) -> i32 {
    let divisor = (size as i32 / cells).max(1);
    (i32::from(pos as u16) / divisor).min(cells - 1)
}

/// A on `section` of the FLY map: the heal location's cell where the player lands, or why not. Nothing about the party or the
/// move: that is the caller's.
pub fn fly_destination(world: &World, standing: &str, section: &str, flag: impl Fn(u16) -> bool + Copy) -> Result<Destination, Refusal> {
    let map = world.town_map.as_ref().ok_or(Refusal::NotVisited)?;
    // The FLY map has no switch button (sRegionMapPermissions[REGIONMAP_TYPE_FLY], region_map.c 612): it shows the one page it opened on
    // (InitRegionMapType 1047-1048), so the cursor is only ever on a section of the page the player stands on, and never on Navel Rock or
    // Birth Island before the player has been there.
    let section = map.under_cursor(section, flag);
    if !map.pages[map.start_page(standing)].grid.iter().flatten().any(|s| s == section) || map.kind(section, true, flag) != Kind::Visited {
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

/// The cells of the buttons on a page (region_map.c 23-27): the switch button and the cancel button, in the grid's own cells.
pub const SWITCH_CELL: (i32, i32) = (21, 11);
pub const CANCEL_CELL: (i32, i32) = (21, 13);
/// MAP_WIDTH and MAP_HEIGHT (region_map.c 20-21): every page is this many cells.
pub const MAP_W: i32 = 22;
pub const MAP_H: i32 = 15;

/// The switch menu (InitSwitchMapMenu 1553-1588, HandleSwitchMapInput 1786-1830): a list of pages, the cursor on one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Menu {
    /// currentSelection: the page the cursor is on (and the page shown behind the menu).
    pub selection: usize,
    /// maxSelection: 3 with FLAG_SYS_SEVII_MAP_4567, 1 with FLAG_SYS_SEVII_MAP_123, else 0.
    pub max: usize,
}

/// The kinds of region map (region_map.c REGIONMAP_TYPE_*): the Town Map item (NORMAL), a wall map in a building (WALL) and the FLY map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MapType {
    #[default]
    Item,
    Wall,
    Fly,
}

/// What A did on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// The switch button's menu opened, or nothing happened.
    Nothing,
    /// A on the cancel button (MAP_INPUT_CANCEL): the map closes.
    Cancel,
    /// A on any other cell: the section under the cursor is chosen (FLY's Task_FlyMap case 3, the wall map's dungeon preview).
    Choose,
}

/// The map as the player drives it: the page shown, the cursor on it, the START snap and the switch menu (region_map.c Task_RegionMap,
/// HandleRegionMapInput, SnapToIconOrButton, Task_SwitchMapMenu). The rules only: the screen draws it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Nav {
    /// Which kind of map this is: only the item's has the switch button.
    pub ty: MapType,
    /// sRegionMap->selectedRegion: the page shown.
    pub page: usize,
    /// sRegionMap->playersRegion: the page the player stands on.
    pub players_page: usize,
    /// The cursor's cell on the page.
    pub cursor: (i32, i32),
    /// Where the player's icon sits on its page.
    pub icon: (i32, i32),
    /// sMapCursor->snapId: which stop START last snapped the cursor to.
    pub snap: u8,
    pub menu: Option<Menu>,
}

impl Nav {
    /// The map opens (InitRegionMapType 1007-1050) on the page of the player's section, the cursor on the player's icon.
    pub fn open(map: &TownMap, standing: &str, icon: (i32, i32), ty: MapType) -> Nav {
        let page = map.start_page(standing);
        Nav { ty, page, players_page: page, cursor: icon, icon, snap: 0, menu: None }
    }
    /// A step of the d-pad, one cell, stopped at the page's edge (HandleRegionMapInput 2753-2780: not past x 0 and MAP_WIDTH - 1, y 0 and
    /// MAP_HEIGHT - 1). A step that lands resets the snap (MAP_INPUT_MOVE_END: ResetCursorSnap).
    pub fn step(&mut self, dx: i32, dy: i32) {
        if self.menu.is_some() {
            return;
        }
        let to = ((self.cursor.0 + dx).clamp(0, MAP_W - 1), (self.cursor.1 + dy).clamp(0, MAP_H - 1));
        if to != self.cursor {
            self.cursor = to;
            self.snap = 0;
        }
    }
    /// START (SnapToIconOrButton 2863-2910): the cursor goes to the player's icon, the switch button (only with the switch button), the cancel
    /// button, and round again. The player's icon is skipped on a page the player is not on.
    pub fn snap(&mut self, map: &TownMap, flag: impl Fn(u16) -> bool) {
        if self.menu.is_some() {
            return;
        }
        if map.has_switch(self.ty, flag) {
            self.snap = (self.snap + 1) % 3;
            if self.snap == 0 && self.page != self.players_page {
                self.snap += 1;
            }
            self.cursor = match self.snap {
                0 => self.icon,
                1 => SWITCH_CELL,
                _ => CANCEL_CELL,
            };
        } else {
            self.snap = (self.snap + 1) % 2;
            self.cursor = if self.snap == 0 { self.icon } else { CANCEL_CELL };
        }
    }
    /// A on the map (HandleRegionMapInput 2788-2806): on the cancel button it closes the map; on the switch button, when the map has one, it
    /// opens the switch menu on the page shown; anywhere else the section under the cursor is chosen.
    pub fn press_a(&mut self, map: &TownMap, flag: impl Fn(u16) -> bool) -> Pressed {
        if self.menu.is_some() {
            return Pressed::Nothing;
        }
        if self.cursor == CANCEL_CELL {
            return Pressed::Cancel;
        }
        if self.cursor == SWITCH_CELL && map.has_switch(self.ty, &flag) {
            let max = if flag(map.unlock.sevii_4567) {
                3
            } else if flag(map.unlock.sevii_123) {
                1
            } else {
                0
            };
            self.menu = Some(Menu { selection: self.page, max });
            return Pressed::Nothing;
        }
        Pressed::Choose
    }
    /// Up and down in the switch menu (HandleSwitchMapInput 1794-1805): one page, stopped at the first and at maxSelection. The map behind
    /// it shows the page the cursor is on at once (BufferRegionMapBg).
    pub fn menu_step(&mut self, down: bool) {
        if let Some(m) = self.menu.as_mut() {
            if down && m.selection < m.max {
                m.selection += 1;
            }
            if !down && m.selection > 0 {
                m.selection -= 1;
            }
            self.page = m.selection;
        }
    }
    /// A in the switch menu (1806-1811): the page the cursor is on is the page shown; the map cursor stays where it was (SetSelectedRegionMap).
    pub fn menu_ok(&mut self) {
        if let Some(m) = self.menu.take() {
            self.page = m.selection;
        }
    }
    /// B in the switch menu (1812-1820): the selection goes back to chosenRegion, which InitSwitchMapMenu sets to the player's page (1585), and that
    /// page is shown; the menu closes.
    pub fn menu_back(&mut self) {
        if self.menu.take().is_some() {
            self.page = self.players_page;
        }
    }
    /// The section under the cursor on the page shown, as the cursor sees it (GetMapsecUnderCursor).
    pub fn section<'a>(&self, map: &'a TownMap, flag: impl Fn(u16) -> bool) -> &'a str {
        map.under_cursor(map.section_on(self.page, self.cursor.0, self.cursor.1), flag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map() -> TownMap {
        let mut m = TownMap { pages: vec![Page { id: "kanto".into(), grid: vec![vec![NONE.into(); 3]; 2], sections: vec![], dungeons: Vec::new() }], ..Default::default() };
        m.pages[0].grid[0][1] = "MAPSEC_PALLET_TOWN".into();
        m.pages[0].grid[1][2] = "MAPSEC_ROUTE_1".into();
        m.pages[0].grid[1][0] = "MAPSEC_ROUTE_4_POKECENTER".into();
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
        let to = fly_destination(&world, "MAPSEC_PALLET_TOWN", "MAPSEC_PALLET_TOWN", visited).unwrap();
        assert_eq!((to.map.as_str(), to.cell), ("pallet", Cell(6, 8)));
        assert_eq!(fly_destination(&world, "MAPSEC_PALLET_TOWN", "MAPSEC_VIRIDIAN_CITY", visited), Err(Refusal::NotVisited));
        assert_eq!(fly_destination(&world, "MAPSEC_PALLET_TOWN", "MAPSEC_ROUTE_1", |_| true), Err(Refusal::NotVisited));
        assert_eq!(fly_destination(&world, "MAPSEC_PALLET_TOWN", NONE, |_| true), Err(Refusal::NotVisited));
    }

    /// A save whose flags are exactly these.
    fn with<const N: usize>(set: [u16; N]) -> impl Fn(u16) -> bool + Copy {
        move |f| set.contains(&f)
    }

    /// The import's four pages: Kanto's grid as before, then the three Sevii pages, each 22 by 15, the Sevii pages' own section lists, and the flags that open them.
    #[test]
    fn the_imported_map_has_the_kanto_page_and_the_three_sevii_pages() {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let t = world.town_map.as_ref().expect("the import wrote the town map");
        let ids: Vec<&str> = t.pages.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["kanto", "sevii123", "sevii45", "sevii67"]);
        for p in &t.pages {
            assert!(p.grid.len() == 15 && p.grid.iter().all(|r| r.len() == 22), "{} is 22 by 15", p.id);
        }
        assert!(t.pages[0].sections.is_empty());
        // region_map.c 527-590 sSeviiMapsecs: the three lists, every section in order.
        let list1: Vec<&str> = vec!["MAPSEC_ONE_ISLAND", "MAPSEC_TWO_ISLAND", "MAPSEC_THREE_ISLAND", "MAPSEC_KINDLE_ROAD", "MAPSEC_TREASURE_BEACH", "MAPSEC_CAPE_BRINK", "MAPSEC_BOND_BRIDGE", "MAPSEC_THREE_ISLE_PORT", "MAPSEC_MT_EMBER", "MAPSEC_BERRY_FOREST", "MAPSEC_THREE_ISLE_PATH", "MAPSEC_EMBER_SPA"];
        assert_eq!(t.pages[1].sections.iter().map(String::as_str).collect::<Vec<_>>(), list1, "page 1");
        let list2: Vec<&str> = vec!["MAPSEC_FOUR_ISLAND", "MAPSEC_FIVE_ISLAND", "MAPSEC_SEVII_ISLE_6", "MAPSEC_SEVII_ISLE_7", "MAPSEC_SEVII_ISLE_8", "MAPSEC_SEVII_ISLE_9", "MAPSEC_RESORT_GORGEOUS", "MAPSEC_WATER_LABYRINTH", "MAPSEC_FIVE_ISLE_MEADOW", "MAPSEC_MEMORIAL_PILLAR", "MAPSEC_NAVEL_ROCK", "MAPSEC_ICEFALL_CAVE", "MAPSEC_ROCKET_WAREHOUSE", "MAPSEC_LOST_CAVE"];
        assert_eq!(t.pages[2].sections.iter().map(String::as_str).collect::<Vec<_>>(), list2, "page 2");
        let list3: Vec<&str> = vec!["MAPSEC_SEVEN_ISLAND", "MAPSEC_SIX_ISLAND", "MAPSEC_OUTCAST_ISLAND", "MAPSEC_GREEN_PATH", "MAPSEC_WATER_PATH", "MAPSEC_RUIN_VALLEY", "MAPSEC_TRAINER_TOWER", "MAPSEC_CANYON_ENTRANCE", "MAPSEC_SEVAULT_CANYON", "MAPSEC_TANOBY_RUINS", "MAPSEC_SEVII_ISLE_22", "MAPSEC_SEVII_ISLE_23", "MAPSEC_SEVII_ISLE_24", "MAPSEC_TRAINER_TOWER_2", "MAPSEC_DOTTED_HOLE", "MAPSEC_PATTERN_BUSH", "MAPSEC_ALTERING_CAVE", "MAPSEC_TANOBY_CHAMBERS", "MAPSEC_TANOBY_KEY", "MAPSEC_BIRTH_ISLAND", "MAPSEC_MONEAN_CHAMBER", "MAPSEC_LIPTOO_CHAMBER", "MAPSEC_WEEPTH_CHAMBER", "MAPSEC_DILFORD_CHAMBER", "MAPSEC_SCUFIB_CHAMBER", "MAPSEC_RIXY_CHAMBER", "MAPSEC_VIAPOIS_CHAMBER"];
        assert_eq!(t.pages[3].sections.iter().map(String::as_str).collect::<Vec<_>>(), list3, "page 3");
        assert_eq!((t.unlock.sevii_123, t.unlock.sevii_4567), (0x845, 0x846), "FLAG_SYS_SEVII_MAP_123 and _4567");
        // Every Sevii island has its name, its visited flag (flags.h SYS_FLAGS 0x800 + 0x9B..0xA1, region_map.c 2979-2991) and a heal spot FLY takes it to:
        // One to Seven Island (the other Sevii sections are places, not FLY spots).
        for (section, name, flag) in [("MAPSEC_ONE_ISLAND", "ONE ISLAND", 0x89B), ("MAPSEC_TWO_ISLAND", "TWO ISLAND", 0x89C), ("MAPSEC_THREE_ISLAND", "THREE ISLAND", 0x89D),
            ("MAPSEC_FOUR_ISLAND", "FOUR ISLAND", 0x89E), ("MAPSEC_FIVE_ISLAND", "FIVE ISLAND", 0x89F), ("MAPSEC_SIX_ISLAND", "SIX ISLAND", 0x8A1), ("MAPSEC_SEVEN_ISLAND", "SEVEN ISLAND", 0x8A0)] {
            assert_eq!(t.name(section), name, "{section}");
            assert_eq!(t.visited_flag.get(section), Some(&flag), "{section}'s visited flag");
            let heal = t.fly.get(section).unwrap_or_else(|| panic!("{section} has no heal spot"));
            let to = fly_destination(&world, section, section, |f| f == flag).unwrap_or_else(|e| panic!("{section}: {e:?}"));
            assert_eq!(world.respawns[usize::from(*heal) - 1].fly_map.as_deref(), Some(to.map.as_str()), "{section}'s FLY spot");
        }
    }

    /// Which pages are open (InitRegionMapType 1028, InitSwitchMapMenu 1556-1559): no flag, Kanto only and no switch button; the first flag adds
    /// Sevii 1-2-3; the second adds the other two. Each flag opens exactly its pages.
    #[test]
    fn each_unlock_flag_opens_exactly_its_pages() {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let t = world.town_map.as_ref().unwrap();
        let (f123, f4567) = (t.unlock.sevii_123, t.unlock.sevii_4567);
        let pallet = "MAPSEC_PALLET_TOWN";
        assert_eq!(t.open_pages(pallet, |_| false), vec![0], "a save without the flags shows Kanto only");
        assert!(!t.has_switch(MapType::Item, |_| false));
        assert_eq!(t.open_pages(pallet, |f| f == f123), vec![0, 1]);
        assert!(t.has_switch(MapType::Item, |f| f == f123));
        assert_eq!(t.open_pages(pallet, |f| f == f123 || f == f4567), vec![0, 1, 2, 3]);
        assert_eq!(t.open_pages(pallet, |f| f == f4567), vec![0], "the second flag alone gives no switch button, so no page");
        // Standing on Navel Rock without the first flag: no switch button, so the map shows that page and only that page (1028-1029, 1047-1048).
        assert_eq!(t.open_pages("MAPSEC_NAVEL_ROCK", |_| false), vec![2]);
        assert_eq!(t.open_pages("MAPSEC_NAVEL_ROCK", |f| f == f4567), vec![2]);
        // With the first flag its page is open as well as Kanto's and Sevii 1-2-3.
        assert_eq!(t.open_pages("MAPSEC_NAVEL_ROCK", |f| f == f123), vec![0, 1, 2]);
    }

    /// A section from SEVII_MAPSEC_START on that is in no list would run InitRegionMapType's loop past its array: the town map stops with its name.
    #[test]
    #[should_panic(expected = "MAPSEC_SPECIAL_AREA is from SEVII_MAPSEC_START on and in no sSeviiMapsecs list")]
    fn a_sevii_section_in_no_list_stops_with_its_name() {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let t = world.town_map.as_ref().unwrap();
        assert!(t.sevii.iter().any(|s| s == "MAPSEC_SPECIAL_AREA"), "the import lists it among the Sevii sections");
        t.start_page("MAPSEC_SPECIAL_AREA");
    }

    /// A player stands in some section: none is an error, not Kanto.
    #[test]
    #[should_panic(expected = "stands in no map section")]
    fn standing_in_no_section_stops() {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        world.town_map.as_ref().unwrap().start_page(NONE);
    }

    #[test]
    #[should_panic(expected = "is no map section of region_map_sections.json")]
    fn a_name_that_is_no_section_stops() {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        world.town_map.as_ref().unwrap().start_page("MAPSEC_NOT_A_SECTION");
    }

    /// Every imported map's section has a page to open on, and the Sevii sections are the ones on the Sevii pages.
    #[test]
    fn every_imported_maps_section_has_a_start_page() {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let t = world.town_map.as_ref().unwrap();
        for m in &world.maps {
            let page = t.start_page(&m.region_section);
            assert_eq!(page != 0, t.sevii.contains(&m.region_section), "{}: {} opens page {page}", m.id, m.region_section);
        }
    }

    /// InitRegionMapType: the map opens on the Sevii page whose list holds the player's section, else on Kanto's.
    #[test]
    fn the_map_opens_on_the_page_of_the_players_section() {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let t = world.town_map.as_ref().unwrap();
        assert_eq!(t.start_page("MAPSEC_PALLET_TOWN"), 0);
        assert_eq!(t.start_page("MAPSEC_ONE_ISLAND"), 1);
        assert_eq!(t.start_page("MAPSEC_THREE_ISLAND"), 1);
        assert_eq!(t.start_page("MAPSEC_FOUR_ISLAND"), 2);
        assert_eq!(t.start_page("MAPSEC_NAVEL_ROCK"), 2);
        assert_eq!(t.start_page("MAPSEC_SIX_ISLAND"), 3);
        assert_eq!(t.start_page("MAPSEC_TRAINER_TOWER"), 3);
    }

    /// FLY stays on the page the player stands on (no switch button on the FLY map, region_map.c 612, InitRegionMapType 1047-1048): from Pallet Town
    /// a Sevii island is never reached, whatever the flags; on an island, the islands of its own page, each once visited; Navel Rock and Birth
    /// Island are no section to the cursor until Navel Rock's exterior flag.
    #[test]
    fn fly_goes_to_an_island_only_on_the_standing_page_where_it_was_visited() {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let t = world.town_map.as_ref().unwrap();
        let (f123, f4567) = (t.unlock.sevii_123, t.unlock.sevii_4567);
        let flag = |section: &str| t.visited_flag[section];
        let (one, two, four, seven) = (flag("MAPSEC_ONE_ISLAND"), flag("MAPSEC_TWO_ISLAND"), flag("MAPSEC_FOUR_ISLAND"), flag("MAPSEC_SEVEN_ISLAND"));
        // From Pallet Town (Kanto's page) no island is reached, with every flag there is.
        for island in ["MAPSEC_ONE_ISLAND", "MAPSEC_FOUR_ISLAND", "MAPSEC_SEVEN_ISLAND"] {
            assert_eq!(fly_destination(&world, "MAPSEC_PALLET_TOWN", island, with([f123, f4567, one, four, seven])), Err(Refusal::NotVisited), "{island} from Kanto");
        }
        // On One Island (Sevii 1-2-3's page): Two Island once visited, whatever the Sevii flags say; not Kanto's towns, not another Sevii page.
        assert_eq!(fly_destination(&world, "MAPSEC_ONE_ISLAND", "MAPSEC_TWO_ISLAND", with([])), Err(Refusal::NotVisited), "Two Island was not visited");
        let to = fly_destination(&world, "MAPSEC_ONE_ISLAND", "MAPSEC_TWO_ISLAND", with([two])).unwrap();
        assert_eq!(world.respawns[usize::from(t.fly["MAPSEC_TWO_ISLAND"]) - 1].fly_map.as_deref(), Some(to.map.as_str()), "the landing is the heal spot's map");
        let pallet = flag("MAPSEC_PALLET_TOWN");
        assert_eq!(fly_destination(&world, "MAPSEC_ONE_ISLAND", "MAPSEC_PALLET_TOWN", with([pallet, f123, f4567])), Err(Refusal::NotVisited));
        assert_eq!(fly_destination(&world, "MAPSEC_ONE_ISLAND", "MAPSEC_FOUR_ISLAND", with([four, f123, f4567])), Err(Refusal::NotVisited));
        assert!(fly_destination(&world, "MAPSEC_FOUR_ISLAND", "MAPSEC_FOUR_ISLAND", with([four])).is_ok());
        assert!(fly_destination(&world, "MAPSEC_PALLET_TOWN", "MAPSEC_PALLET_TOWN", with([pallet])).is_ok());
        let navel = t.hidden_until["MAPSEC_NAVEL_ROCK"];
        assert!(!t.visited_flag.contains_key("MAPSEC_NAVEL_ROCK") && !t.visited_flag.contains_key("MAPSEC_BIRTH_ISLAND"), "GetMapsecType gives both a ROUTE (the dungeon layer's types are not the map layer's)");
        assert_eq!(t.under_cursor("MAPSEC_NAVEL_ROCK", with([navel + 1])), NONE);
        assert_eq!(t.under_cursor("MAPSEC_BIRTH_ISLAND", with([])), NONE);
        assert_eq!(t.under_cursor("MAPSEC_NAVEL_ROCK", with([navel])), "MAPSEC_NAVEL_ROCK");
        assert_eq!(t.under_cursor("MAPSEC_BIRTH_ISLAND", with([navel])), "MAPSEC_BIRTH_ISLAND", "both wait for the one flag (region_map.c 2932)");
    }

    /// A Nav opened with the icon on the section's first cell of its page (the screen uses `player_icon`, tested below).
    fn open_at_first_cell(t: &TownMap, standing: &str, ty: MapType) -> Nav {
        let icon = t.cell_of_on(t.start_page(standing), standing).expect("the section is on its page");
        Nav::open(t, standing, icon, ty)
    }

    fn real() -> (World, TownMap) {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let t = world.town_map.clone().expect("the import wrote the town map");
        (world, t)
    }

    /// InitRegionMapType: the map opens on the page of the player's section, the cursor on the player's icon (his section's first cell on that page).
    #[test]
    fn the_map_opens_on_the_players_page_with_the_cursor_on_his_icon() {
        let (_, t) = real();
        let kanto = open_at_first_cell(&t, "MAPSEC_PALLET_TOWN", MapType::Item);
        assert_eq!((kanto.page, kanto.players_page, kanto.cursor, kanto.icon, kanto.menu), (0, 0, (4, 11), (4, 11), None));
        let sevii = open_at_first_cell(&t, "MAPSEC_ONE_ISLAND", MapType::Item);
        assert_eq!((sevii.page, sevii.players_page), (1, 1));
        assert_eq!(sevii.cursor, t.cell_of_on(1, "MAPSEC_ONE_ISLAND").unwrap());
        assert_eq!(t.section_on(1, sevii.cursor.0, sevii.cursor.1), "MAPSEC_ONE_ISLAND");
        assert_eq!((open_at_first_cell(&t, "MAPSEC_NAVEL_ROCK", MapType::Item).page, open_at_first_cell(&t, "MAPSEC_BIRTH_ISLAND", MapType::Item).page), (2, 3), "sSeviiMapsecs: Navel Rock is on the 4-5 list, Birth Island on the 6-7 list");
    }

    /// The cursor stops at the page's edge (x 0 and 21, y 0 and 14); a step that moves it resets the START snap.
    #[test]
    fn the_cursor_stops_at_the_pages_edge() {
        let (_, t) = real();
        let mut n = open_at_first_cell(&t, "MAPSEC_PALLET_TOWN", MapType::Item);
        n.cursor = (0, 0);
        n.step(-1, -1);
        assert_eq!(n.cursor, (0, 0));
        n.cursor = (MAP_W - 1, MAP_H - 1);
        n.step(1, 1);
        assert_eq!(n.cursor, (21, 14));
        n.snap = 2;
        n.step(0, 0);
        assert_eq!(n.snap, 2, "a step that goes nowhere is no move");
        n.step(-1, 0);
        assert_eq!((n.cursor, n.snap), ((20, 14), 0));
    }

    /// START: the player's icon, the switch button, the cancel button, round again; without the switch button the icon and the cancel button;
    /// the player's icon is skipped on a page the player is not on (SnapToIconOrButton).
    #[test]
    fn start_snaps_the_cursor_to_the_icon_the_switch_button_and_the_cancel_button() {
        let (_, t) = real();
        let mut n = open_at_first_cell(&t, "MAPSEC_PALLET_TOWN", MapType::Item);
        let seen: Vec<(i32, i32)> = (0..4).map(|_| { n.snap(&t, |_| true); n.cursor }).collect();
        assert_eq!(seen, vec![SWITCH_CELL, CANCEL_CELL, (4, 11), SWITCH_CELL]);
        let mut n = open_at_first_cell(&t, "MAPSEC_PALLET_TOWN", MapType::Item);
        let seen: Vec<(i32, i32)> = (0..4).map(|_| { n.snap(&t, |_| false); n.cursor }).collect();
        assert_eq!(seen, vec![CANCEL_CELL, (4, 11), CANCEL_CELL, (4, 11)]);
        let mut n = open_at_first_cell(&t, "MAPSEC_PALLET_TOWN", MapType::Item);
        n.page = 2;
        let seen: Vec<(i32, i32)> = (0..4).map(|_| { n.snap(&t, |_| true); n.cursor }).collect();
        assert_eq!(seen, vec![SWITCH_CELL, CANCEL_CELL, SWITCH_CELL, CANCEL_CELL], "no icon on a page the player is not on");
    }

    /// Every map type takes its icon from the map the C names: an underground or unknown map and any indoor room from the escape warp, a secret base
    /// and a MAPSEC_SPECIAL_AREA room from the dynamic warp, each placed in the box of that map's town; and each is a named error without its warp.
    #[test]
    fn each_map_type_places_the_icon_from_the_warp_the_c_reads() {
        let (world, t) = real();
        let (pallet, other) = (("pallet".to_string(), Cell(6, 8)), ("viridian".to_string(), Cell(1, 1)));
        let want_pallet = ("MAPSEC_PALLET_TOWN".to_string(), (4, 11));
        let mut seen = std::collections::BTreeSet::new();
        for m in &world.maps {
            let ty = m.map_type.as_str();
            let special = m.region_section == "MAPSEC_SPECIAL_AREA";
            let by_dynamic = ty == "MAP_TYPE_SECRET_BASE" || (ty == "MAP_TYPE_INDOOR" && special);
            let by_escape = matches!(ty, "MAP_TYPE_UNDERGROUND" | "MAP_TYPE_UNKNOWN") || (ty == "MAP_TYPE_INDOOR" && !special);
            if !by_dynamic && !by_escape {
                continue;
            }
            seen.insert((ty.to_string(), special));
            let (used, unused, name) = if by_dynamic { (Some(&pallet), Some(&other), "dynamic") } else { (Some(&pallet), Some(&other), "escape") };
            let (escape, dynamic) = if by_dynamic { (unused, used) } else { (used, unused) };
            let got = player_icon(&world, &m.id, (0, 0), escape, dynamic).unwrap_or_else(|e| panic!("{}: {e}", m.id));
            // The section is the room's own indoors (unless special), else the warp map's; the position is the warp's (6, 8) on Pallet Town's layout.
            let section = if ty == "MAP_TYPE_INDOOR" && !special { m.region_section.clone() } else { want_pallet.0.clone() };
            let [bx, by, bw, bh] = t.boxes[&section];
            let pallet_map = world.maps.iter().find(|p| p.id == "pallet").unwrap();
            let cell = (bx + scale_into_box(6, pallet_map.width(), bw), by + scale_into_box(8, pallet_map.height(), bh));
            assert_eq!(got, (section, cell), "{} ({ty}): the {name} warp's position in the right box", m.id);
            let missing = if by_dynamic { player_icon(&world, &m.id, (0, 0), escape, None) } else { player_icon(&world, &m.id, (0, 0), None, dynamic) };
            assert!(missing.unwrap_err().contains(if by_dynamic { "dynamic warp" } else { "escape warp" }), "{}", m.id);
        }
        assert!(seen.iter().any(|(t, s)| t == "MAP_TYPE_INDOOR" && !s) && seen.iter().any(|(t, _)| t == "MAP_TYPE_UNDERGROUND"), "{seen:?}");
    }

    #[test]
    fn on_a_made_zone_the_town_map_shows_firered_s_own_position() {
        // The zone's grid is not FireRed's (wider, another origin, two zones under each other): scaled by it, the head stood in the wrong cell.
        let (world, _) = real();
        let by = Cell(40, 7);
        let made = crate::made_grids::laid(&world, &["route4"], by);
        for x in [2, 50, 100] {
            let plain = player_icon(&world, "route4", (x, 9), None, None).unwrap();
            assert_eq!(player_icon(&made, "route4", (x + by.0, 9 + by.1), None, None).unwrap(), plain, "x {x}");
        }
    }

    /// Routes whose boxes are several cells, on the real data, worked by hand from region_map.c 3157-3170 (divisor = map size / box size, the
    /// position divided by it, plus the box's corner):
    /// Route 4: box (8, 3), 6 by 1 cells, layout 108 by 20. x divisor 108 / 6 = 18, y divisor 20 / 1 = 20.
    ///   tile (17, 5): 17 / 18 = 0, 5 / 20 = 0 gives (8 + 0, 3 + 0) = (8, 3); tile (54, 19): 54 / 18 = 3, 19 / 20 = 0 gives (11, 3);
    ///   tile (107, 10): 107 / 18 = 5, 10 / 20 = 0 gives (13, 3).
    /// Route 1: box (4, 9), 1 by 2 cells, layout 24 by 40. x divisor 24 / 1 = 24, y divisor 40 / 2 = 20.
    ///   tile (5, 19): 5 / 24 = 0, 19 / 20 = 0 gives (4, 9); tile (5, 20): 20 / 20 = 1 gives (4, 10).
    #[test]
    fn a_route_with_a_box_of_several_cells_puts_the_icon_on_the_decomps_cells() {
        let (world, _) = real();
        let at = |map: &str, p: (i32, i32)| player_icon(&world, map, p, None, None).unwrap_or_else(|e| panic!("{map}: {e}")).1;
        assert_eq!([at("route4", (17, 5)), at("route4", (54, 19)), at("route4", (107, 10))], [(8, 3), (11, 3), (13, 3)]);
        assert_eq!([at("route1", (5, 19)), at("route1", (5, 20))], [(4, 9), (4, 10)]);
    }

    /// The scaling of one axis (region_map.c 3157-3170): the position divided by size / box cells (a zero quotient is 1), kept inside the box; a
    /// negative position is a u16 there and lands on the last cell.
    #[test]
    fn a_position_scales_into_its_box_as_the_c_does() {
        assert_eq!(scale_into_box(10, 20, 4), 2, "20 / 4 = 5 per cell: 10 is cell 2");
        assert_eq!(scale_into_box(19, 20, 4), 3);
        assert_eq!(scale_into_box(29, 20, 4), 3, "past the map: the box's last cell");
        assert_eq!(scale_into_box(2, 3, 4), 2, "3 / 4 = 0 is 1: one map cell per box cell");
        assert_eq!(scale_into_box(9, 3, 4), 3);
        assert_eq!(scale_into_box(-1, 20, 4), 3, "a u16 wraps to 65535");
        assert_eq!(scale_into_box(6, 12, 1), 0, "a one-cell box");
    }

    /// GetPlayerPositionOnRegionMap on the real data: Pallet Town's box is one cell at (4, 11), so the icon is there from anywhere in the town; a
    /// room (an indoor map) takes its position from the escape warp's map; with no escape warp it is a named error.
    #[test]
    fn the_players_icon_sits_in_his_sections_box() {
        let (world, _) = real();
        let outside = player_icon(&world, "pallet", (6, 8), None, None).unwrap();
        assert_eq!(outside, ("MAPSEC_PALLET_TOWN".to_string(), (4, 11)));
        let escape = ("pallet".to_string(), Cell(6, 8));
        assert_eq!(player_icon(&world, "home", (3, 3), Some(&escape), None).unwrap(), outside, "a room: the town's own box");
        assert!(player_icon(&world, "home", (3, 3), None, None).unwrap_err().contains("escape warp"));
    }

    /// Only the Town Map item's map has the switch button (sRegionMapPermissions, region_map.c 596-616): the wall map and the FLY map have none,
    /// whatever the flags say, so START goes from the icon to the cancel button and back, and A on the switch cell chooses it like any cell.
    #[test]
    fn the_wall_map_and_the_fly_map_have_no_switch_button() {
        let (_, t) = real();
        let all = |_: u16| true;
        for ty in [MapType::Wall, MapType::Fly] {
            assert!(!t.has_switch(ty, all), "{ty:?}");
            let mut n = open_at_first_cell(&t, "MAPSEC_PALLET_TOWN", ty);
            let seen: Vec<(i32, i32)> = (0..4).map(|_| { n.snap(&t, all); n.cursor }).collect();
            assert_eq!(seen, vec![CANCEL_CELL, (4, 11), CANCEL_CELL, (4, 11)], "{ty:?}: START");
            n.cursor = SWITCH_CELL;
            assert_eq!((n.press_a(&t, all), n.menu), (Pressed::Choose, None), "{ty:?}: A on the switch cell");
        }
        assert!(t.has_switch(MapType::Item, all));
    }

    /// A: on the cancel button the map closes; on the switch button the menu opens when the map has one (FLAG_SYS_SEVII_MAP_123), with the last
    /// page the flags open (maxSelection 1 or 3); anywhere else a section is chosen. Without the flag the switch cell is a cell like any other.
    #[test]
    fn a_on_the_buttons_cancels_or_opens_the_switch_menu() {
        let (_, t) = real();
        let (f123, f4567) = (t.unlock.sevii_123, t.unlock.sevii_4567);
        let mut n = open_at_first_cell(&t, "MAPSEC_PALLET_TOWN", MapType::Item);
        n.cursor = CANCEL_CELL;
        assert_eq!(n.press_a(&t, |_| false), Pressed::Cancel);
        n.cursor = SWITCH_CELL;
        assert_eq!((n.press_a(&t, |_| false), n.menu), (Pressed::Choose, None));
        assert_eq!((n.press_a(&t, |f| f == f123), n.menu), (Pressed::Nothing, Some(Menu { selection: 0, max: 1 })));
        let mut n = open_at_first_cell(&t, "MAPSEC_PALLET_TOWN", MapType::Item);
        n.cursor = SWITCH_CELL;
        assert_eq!((n.press_a(&t, |f| f == f123 || f == f4567), n.menu), (Pressed::Nothing, Some(Menu { selection: 0, max: 3 })));
        n.cursor = (4, 11);
        assert_eq!(n.press_a(&t, |_| true), Pressed::Nothing, "the open menu takes the buttons");
    }

    /// The switch menu: up and down one page, stopped at the first and at maxSelection, the map behind it showing the page the cursor is on; A keeps
    /// that page and the map cursor where it was; B shows the player's own page (chosenRegion, 1585).
    #[test]
    fn the_switch_menu_picks_a_page_and_b_goes_back_to_the_players() {
        let (_, t) = real();
        let both = |f: u16| f == t.unlock.sevii_123 || f == t.unlock.sevii_4567;
        let mut n = open_at_first_cell(&t, "MAPSEC_PALLET_TOWN", MapType::Item);
        n.cursor = SWITCH_CELL;
        n.press_a(&t, both);
        n.menu_step(false);
        assert_eq!((n.page, n.menu.unwrap().selection), (0, 0), "stopped at the first");
        n.menu_step(true);
        n.menu_step(true);
        assert_eq!((n.page, n.menu.unwrap().selection), (2, 2), "the page behind the menu follows the cursor");
        n.menu_ok();
        assert_eq!((n.page, n.menu, n.cursor), (2, None, SWITCH_CELL));
        n.press_a(&t, both);
        for _ in 0..5 {
            n.menu_step(true);
        }
        assert_eq!(n.page, 3, "stopped at maxSelection 3");
        n.menu_back();
        assert_eq!((n.page, n.menu), (0, None), "B shows the player's page");
        let mut one = open_at_first_cell(&t, "MAPSEC_PALLET_TOWN", MapType::Item);
        one.cursor = SWITCH_CELL;
        one.press_a(&t, |f| f == t.unlock.sevii_123);
        for _ in 0..5 {
            one.menu_step(true);
        }
        assert_eq!(one.page, 1, "with only the first flag the list ends at Sevii 1-2-3");
    }

    /// FLY from a Sevii page: the FLY map opens on the page the player stands on (no switch button), the cursor on his icon; moved to a visited
    /// island's cell, A lands on that island's heal spot; not visited, it is refused.
    #[test]
    fn fly_on_a_sevii_page_lands_on_the_islands_heal_spot() {
        let (world, t) = real();
        let one = t.visited_flag["MAPSEC_ONE_ISLAND"];
        let flags = |f: u16| f == t.unlock.sevii_123 || f == one;
        let mut n = open_at_first_cell(&t, "MAPSEC_TWO_ISLAND", MapType::Fly);
        assert_eq!(n.page, 1, "Two Island is on Sevii 1-2-3");
        n.cursor = t.cell_of_on(1, "MAPSEC_ONE_ISLAND").unwrap();
        let section = n.section(&t, flags).to_string();
        assert_eq!(section, "MAPSEC_ONE_ISLAND");
        let to = fly_destination(&world, "MAPSEC_TWO_ISLAND", &section, flags).expect("One Island is visited");
        let heal = &world.respawns[usize::from(t.fly["MAPSEC_ONE_ISLAND"]) - 1];
        assert_eq!((Some(to.map.as_str()), to.cell), (heal.fly_map.as_deref(), Cell(heal.fly_x, heal.fly_y)));
        assert_eq!(fly_destination(&world, "MAPSEC_TWO_ISLAND", &section, |f| f == t.unlock.sevii_123), Err(Refusal::NotVisited), "not visited");
    }

    /// Every FLY spot of each Sevii page (the exact lists): the player stands on that page, the cursor on the spot's cell, and with the spot's
    /// visited flag A lands on its heal spot; without the flag it is refused. A spot of another page is never offered from this one.
    #[test]
    fn fly_lands_on_each_spot_of_each_sevii_page_and_no_other_page_is_reached() {
        let (world, t) = real();
        let expected: [(usize, &[&str]); 3] = [
            (1, &["MAPSEC_ONE_ISLAND", "MAPSEC_THREE_ISLAND", "MAPSEC_TWO_ISLAND"]),
            (2, &["MAPSEC_FIVE_ISLAND", "MAPSEC_FOUR_ISLAND"]),
            (3, &["MAPSEC_SEVEN_ISLAND", "MAPSEC_SIX_ISLAND"]),
        ];
        for (page, want) in expected {
            let spots: Vec<String> = t.pages[page].grid.iter().flatten().filter(|sec| t.fly.contains_key(sec.as_str())).cloned().collect::<std::collections::BTreeSet<_>>().into_iter().collect();
            assert_eq!(spots, want, "the FLY spots of page {page}");
            for section in &spots {
                let have = [t.visited_flag[section]];
                let flags = |f: u16| have.contains(&f);
                let mut n = open_at_first_cell(&t, section, MapType::Fly);
                assert_eq!(n.page, page, "{section}: the FLY map opens on its page");
                n.cursor = t.cell_of_on(page, section).unwrap();
                assert_eq!(n.section(&t, flags), section, "{section}: the cursor sees it");
                let heal = &world.respawns[usize::from(t.fly[section]) - 1];
                let to = fly_destination(&world, section, section, flags).unwrap_or_else(|e| panic!("FLY to {section}: {e:?}"));
                assert_eq!((Some(to.map.as_str()), to.cell), (heal.fly_map.as_deref(), Cell(heal.fly_x, heal.fly_y)), "{section}: its heal spot");
                assert_eq!(fly_destination(&world, section, section, |_| false), Err(Refusal::NotVisited), "{section}: not visited");
                for other in want_all(&expected).iter().filter(|o| !spots.contains(*o)) {
                    assert_eq!(fly_destination(&world, section, other, |_| true), Err(Refusal::NotVisited), "{other} is on another page than {section}");
                }
            }
        }
    }

    fn want_all(expected: &[(usize, &[&str])]) -> Vec<String> {
        expected.iter().flat_map(|(_, l)| l.iter().map(|s| s.to_string())).collect()
    }

    /// The FLY map has no switch menu: A on the switch cell chooses it, wherever the player stands, with every flag set.
    #[test]
    fn the_fly_map_never_opens_a_switch_menu() {
        let (_, t) = real();
        let mut n = open_at_first_cell(&t, "MAPSEC_PALLET_TOWN", MapType::Fly);
        n.cursor = SWITCH_CELL;
        assert_eq!((n.press_a(&t, |_| true), n.menu), (Pressed::Choose, None));
        assert_eq!(t.open_pages("MAPSEC_PALLET_TOWN", |f| f == t.unlock.sevii_123), vec![0, 1], "the Town Map item still switches");
    }

}
