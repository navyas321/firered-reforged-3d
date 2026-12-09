//! The POKeDEX's AREA screen (pokedex_screen.c DexScreen_DrawMonAreaPage; wild_pokemon_area.c GetSpeciesPokedexAreaMarkers): for a kind, the red
//! markers FireRed puts on the Pokedex's own area map. Pure rules over the world and the wild tables; pokedex_screen.rs draws them.
//!
//! The rule, as FireRed has it:
//! - a roamer kind (ENTEI, SUICUNE, RAIKOU: `ROAMERS`, sRoamerPairs) is never looked up in the wild tables: it has one marker, and only when it pairs
//!   with the player's starter, on the Kanto area of the map section the roamer is in now (GetRoamerPokedexAreaMarkers, the Kanto table only);
//! - any other kind has a marker for every map whose wild table holds it (land, water, ROCK SMASH, fishing), at the Pokedex area of the map's section
//!   (`DEX_AREAS_KANTO`; a section of a Sevii island counts only once the island is unlocked, `DEX_AREAS_SEVII`, GetUnlockedSeviiAreas);
//! - the ALTERING CAVE has several tables and only the one the game is on now counts (VAR_ALTERING_CAVE_WILD_SET).
//!
//! No marker: the screen says "AREA UNKNOWN".
use crate::encounter::{self, MapEncounters, WildGroup};
use crate::pokedex_area_tables::{Marker, AREA_MARKERS, DEX_AREAS_KANTO, DEX_AREAS_SEVII};
use crate::World;

/// sRoamerPairs: the roamer kind and the starter it pairs with.
pub const ROAMERS: [(&str, &str); 3] = [("ENTEI", "BULBASAUR"), ("SUICUNE", "CHARMANDER"), ("RAIKOU", "SQUIRTLE")];

/// What the screen needs to know of the game to find a kind's markers.
#[derive(Clone, Copy, Debug, Default)]
pub struct Know<'a> {
    /// GetUnlockedSeviiAreas: bit 0 to 6 for One to Seven Island (FLAG_WORLD_MAP_*_ISLAND).
    pub unlocked: u8,
    /// VAR_ALTERING_CAVE_WILD_SET (`encounter::altering_variant`): the ALTERING CAVE's table that counts.
    pub variant: u16,
    /// LeafGreen's kinds of a slot count too (`Rules::beyond_kanto`).
    pub both: bool,
    /// The roamer kind the player's starter pairs with (`roamer::species_for_starter`), and the map the roamer is on now when it roams.
    pub roamer: Option<(&'a str, &'a str)>,
}

/// What the AREA screen shows for one kind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AreaPage {
    /// One marker per area found, in FireRed's order (a duplicate is drawn twice, on the same place).
    pub markers: Vec<Marker>,
    /// The islands drawn (GetUnlockedSeviiAreas), bit 0 to 6.
    pub unlocked: u8,
}

impl AreaPage {
    /// FireRed's "AREA UNKNOWN": no marker.
    pub fn unknown(&self) -> bool {
        self.markers.is_empty()
    }
    /// kantoMapVoff (DexScreen_DrawMonAreaPage): the Kanto map stands 4 tiles down, and flush with the top when any of the islands Four to Seven is drawn.
    pub fn kanto_voff(&self) -> i32 {
        if self.unlocked >> 3 & 0xf != 0 { 0 } else { 4 }
    }
}

fn holds(group: &WildGroup, species: &str, both: bool) -> bool {
    group.slots.iter().any(|s| s.kinds(both).any(|k| k.eq_ignore_ascii_case(species)))
}

/// IsSpeciesOnMap (wild_pokemon_area.c:262-280): the kind is in the map's land, water, fishing or ROCK SMASH table. (FireRed reads the fishing table with the land table's
/// length, past its end: the real ten slots are what is read here.)
fn on_map(t: &MapEncounters, species: &str, both: bool) -> bool {
    [t.land.as_ref(), t.water.as_ref(), t.rock_smash.as_ref()].into_iter().flatten().any(|g| holds(g, species, both))
        || t.fishing.as_ref().is_some_and(|f| f.slots.iter().any(|s| s.kinds(both).any(|k| k.eq_ignore_ascii_case(species))))
}

/// FindDexAreaByMapSec (wild_pokemon_area.c:304-317) over a whole table: every Pokedex area the section has there.
fn areas_of<'a>(table: &'a [(&'a str, &'a str)], section: &'a str) -> impl Iterator<Item = &'a str> {
    table.iter().filter(move |(s, _)| *s == section).map(|(_, a)| *a)
}

/// GetAreaMarkerSubsprite (pokedex_area_markers.c:263-268): the marker of a Pokedex area (DEX_AREA_NONE has none).
pub fn marker_of(area: &str) -> Option<Marker> {
    AREA_MARKERS.iter().find(|(a, _)| *a == area).map(|(_, m)| *m)
}

/// The markers for a kind (`species`, the name as the wild tables write it, e.g. PIDGEY). A map the roamer is on that the world lacks, or a map
/// with wild tables and no map section (FireRed gives every wild table's map one), is a named error.
pub fn page(world: &World, wild: &encounter::Data, species: &str, know: Know) -> Result<AreaPage, String> {
    // The wild tables write NIDORAN_F and NIDORAN_M with an underscore where the kind's name has a space.
    let species = &species.replace(' ', "_");
    let mut page = AreaPage { markers: Vec::new(), unlocked: know.unlocked };
    if ROAMERS.iter().any(|(r, _)| r.eq_ignore_ascii_case(species)) {
        // GetRoamerPokedexAreaMarkers (wild_pokemon_area.c:235-261).
        if let Some((_, map)) = know.roamer.filter(|(paired, _)| paired.eq_ignore_ascii_case(species)) {
            let section = &world.maps.iter().find(|m| m.id == map).ok_or_else(|| format!("the roamer's map {map} is not in the world"))?.region_section;
            if let Some(m) = areas_of(DEX_AREAS_KANTO, section).next().and_then(marker_of) {
                page.markers.push(m);
            }
        }
        return Ok(page);
    }
    // The wild tables are named by the map's constant (crate::fishing::table_key), not by the world's id (the Sevii maps differ).
    for m in &world.maps {
        let Some(tables) = wild.encounters.get(&crate::fishing::table_key(world, &m.id)) else { continue };
        if m.region_section.is_empty() {
            return Err(format!("the map {} has wild tables and no map section", m.id));
        }
        if !on_map(tables.chosen(know.variant), species, know.both) {
            continue;
        }
        page.markers.extend(areas_of(DEX_AREAS_KANTO, &m.region_section).filter_map(marker_of));
        for (i, table) in DEX_AREAS_SEVII.iter().enumerate() {
            if know.unlocked >> i & 1 != 0 {
                page.markers.extend(areas_of(table, &m.region_section).filter_map(marker_of));
            }
        }
    }
    Ok(page)
}


/// A picture: `w` by `h` pixels of RGBA bytes, row by row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

impl Picture {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, rgba: vec![0; w * h * 4] }
    }
    fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.w + x) * 4;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }
    fn put(&mut self, x: i32, y: i32, px: [u8; 4]) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = (y as usize * self.w + x as usize) * 4;
            self.rgba[i..i + 4].copy_from_slice(&px);
        }
    }
}

/// The pictures Setup made from the player's file (import_battle_art.py pokedex_area_art).
pub struct Pictures {
    /// Kanto's map (96 by 72), then the seven islands' (32 by 24 for One to Three, 32 by 32 for the rest).
    pub maps: Vec<Picture>,
    /// The markers' tiles: one column of 37 tiles, 8 by 8 pixels each, a pixel clear where the shape has none.
    pub markers: Picture,
    /// The ellipse behind "AREA UNKNOWN" (88 by 16).
    pub unknown: Picture,
    /// The red of the BG1 tile the markers show through (the one colour of BG1's tile 15, pokedex_area_markers.c:237, read by the importer), and the layer under the markers where no map window is: BG3, tile 1
    /// everywhere and the frame's bottom edge (pokedex_screen.c 928, 3000-3019), solid in the Kanto palette's colour 5: both read from
    /// the importer's `pokedex_area_colours.png`.
    pub red: [u8; 3],
    pub backdrop: [u8; 3],
}

/// Where the windows stand, in pixels from the markers' origin (the sprite at (104, 32 + the Kanto map's offset)): sWindowTemplate_AreaMap_Kanto
/// at tile (17, 4), the islands at x 13 (One to Four) and 17, 21, 25 (Five to Seven), y 4, 7, 10 and 13.
pub const KANTO_AT: (i32, i32) = (32, 0);
pub const ISLAND_AT: [(i32, i32); 7] = [(0, 0), (0, 24), (0, 48), (0, 72), (32, 72), (64, 72), (96, 72)];
/// The area of the screen the windows take: 128 by 104 pixels from the origin, and the rows above and below it that a marker reaches into
/// (ROUTE_25's is at y = -2, the Tanoby chambers' end at y = 106): the picture is `AREA_PAD` rows taller at each end.
pub const AREA_W: usize = 128;
pub const AREA_H: usize = 104;
pub const AREA_PAD: usize = 2;
/// "AREA UNKNOWN"'s ellipse is blitted into the Kanto window at (4, 28).
pub const UNKNOWN_AT: (i32, i32) = (4, 28);

/// FLAG_WORLD_MAP_ONE_ISLAND to SEVEN_ISLAND (SYS_FLAGS 0x9B to 0xA1; Seven's flag comes before Six's).
pub const ISLAND_FLAGS: [u16; 7] = [0x89B, 0x89C, 0x89D, 0x89E, 0x89F, 0x8A1, 0x8A0];

/// GetUnlockedSeviiAreas (field_specials.c:1690-1708): bit `i` for the island whose flag is set.
pub fn unlocked_islands(flag: impl Fn(u16) -> bool) -> u8 {
    ISLAND_FLAGS.iter().enumerate().fold(0, |m, (i, f)| if flag(*f) { m | 1 << i } else { m })
}

/// The markers' shapes, as the sprite sheet holds them: the first tile and the width and height in tiles (sSubsprite_*: tileOffset, SPRITE_SIZE).
const SHAPES: [(usize, usize, usize); 7] = [(0, 1, 1), (1, 2, 1), (3, 1, 2), (5, 4, 2), (13, 2, 4), (21, 4, 2), (29, 2, 4)];

/// What the AREA screen shows: Kanto's map and each unlocked island's picture side by side over BG3's solid colour, "AREA UNKNOWN"'s ellipse for no marker
/// (its colour 0 pixels are not blitted, window.c 321-334), then every marker as FireRed draws it: the object window of the markers lets BG1's red tile
/// through, BLDALPHA 12/16 of the red over 8/16 of whatever is under it (the map, or BG3's tile 1 where no window is), each 5 bit channel at most 31
/// (pokedex_area_markers.c 218-245). The picture is `AREA_PAD` rows taller at the top and the bottom than the area, for the markers that reach there.
/// kantoMapVoff moves the Kanto map, the islands' windows and the markers down together (pokedex_screen.c 3028-3045, CreatePokedexAreaMarkers'
/// `kantoMapVoff * 8`): with islands Four to Seven locked the area's top 32 rows are BG3's own tile, above the map.
pub fn compose(pictures: &Pictures, page: &AreaPage) -> Picture {
    let mut out = Picture::new(AREA_W, AREA_H + 2 * AREA_PAD);
    for px in out.rgba.chunks_exact_mut(4) {
        px.copy_from_slice(&[pictures.backdrop[0], pictures.backdrop[1], pictures.backdrop[2], 255]);
    }
    let pad = AREA_PAD as i32 + page.kanto_voff() * 8;
    let blit = |out: &mut Picture, pic: &Picture, at: (i32, i32)| {
        for y in 0..pic.h {
            for x in 0..pic.w {
                let px = pic.at(x, y);
                if px[3] != 0 {
                    out.put(at.0 + x as i32, at.1 + y as i32 + pad, px);
                }
            }
        }
    };
    blit(&mut out, &pictures.maps[0], KANTO_AT);
    for (i, at) in ISLAND_AT.iter().enumerate() {
        if page.unlocked >> i & 1 != 0 {
            blit(&mut out, &pictures.maps[i + 1], *at);
        }
    }
    if page.unknown() {
        blit(&mut out, &pictures.unknown, (KANTO_AT.0 + UNKNOWN_AT.0, KANTO_AT.1 + UNKNOWN_AT.1));
    }
    let mut inside = vec![false; out.w * out.h];
    for m in &page.markers {
        let (first, wide, high) = SHAPES[usize::from(m.shape)];
        for y in 0..high * 8 {
            for x in 0..wide * 8 {
                let tile = first + (y / 8) * wide + x / 8;
                if pictures.markers.at(x % 8, tile * 8 + y % 8)[3] != 0 {
                    let (px, py) = (i32::from(m.x) + x as i32, i32::from(m.y) + y as i32 + pad);
                    assert!(px >= 0 && py >= 0 && (px as usize) < out.w && (py as usize) < out.h, "a marker reaches past the picture: {m:?}");
                    inside[py as usize * out.w + px as usize] = true;
                }
            }
        }
    }
    // The five bit channel of an eight bit one, and back: the importer wrote each as `c * 255 / 31`, and this is that exactly undone.
    let five = |v: u8| (u32::from(v) * 31 + 254) / 255;
    let eight = |v: u32| (v * 255 / 31) as u8;
    for (i, on) in inside.iter().enumerate() {
        if *on {
            for c in 0..3 {
                let blended = (five(pictures.red[c]) * 12 + five(out.rgba[i * 4 + c]) * 8) >> 4;
                out.rgba[i * 4 + c] = eight(blended.min(31));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        World::load(&crate::game_data("world.json")).unwrap()
    }

    fn at(area: &str) -> Marker {
        marker_of(area).unwrap()
    }

    /// A page's markers in a fixed order, and the markers of FireRed's areas in the same order: the two compared are the same areas, each as
    /// many times.
    fn sorted(mut markers: Vec<Marker>) -> Vec<(u8, i16, i16)> {
        let mut out: Vec<(u8, i16, i16)> = markers.drain(..).map(|m| (m.shape, m.x, m.y)).collect();
        out.sort();
        out
    }
    fn firered(areas: &[&str]) -> Vec<(u8, i16, i16)> {
        sorted(areas.iter().map(|a| at(a)).collect())
    }

    /// The one test (the reviewer's): kinds through `page`, each against the areas FireRed's GetSpeciesPokedexAreaMarkers gives it (worked out
    /// from the decomp's wild_encounters.json, map.json sections and sDexAreas tables, FireRed's tables only). PIDGEY is wild on thirteen Kanto
    /// routes, and on Berry Forest and Bond Bridge once islands One to Three are unlocked; TENTACOOL's S.S. ANNE water is Vermilion's area (the
    /// S.S. ANNE has none of its own) and ROUTE 21 counts twice (north and south); NIDORAN's wild tables write the name with an underscore; a
    /// roamer has one marker at the section it is in, and only when it pairs with the starter; a kind found nowhere is AREA UNKNOWN; a Sevii kind
    /// is marked only once its island is unlocked, and the Kanto map moves up when islands Four to Seven are.
    #[test]
    fn pidgey_a_roamer_and_a_sevii_kind_are_marked_as_firered_marks_them() {
        let (world, wild) = (world(), encounter::Data::source());
        let of = |kind: &str, know: Know| page(&world, &wild, kind, know).unwrap();
        let routes = ["DEX_AREA_ROUTE_1", "DEX_AREA_ROUTE_2", "DEX_AREA_ROUTE_3", "DEX_AREA_ROUTE_5", "DEX_AREA_ROUTE_6", "DEX_AREA_ROUTE_7",
            "DEX_AREA_ROUTE_8", "DEX_AREA_ROUTE_12", "DEX_AREA_ROUTE_13", "DEX_AREA_ROUTE_14", "DEX_AREA_ROUTE_15", "DEX_AREA_ROUTE_24", "DEX_AREA_ROUTE_25"];
        let pidgey = of("PIDGEY", Know::default());
        assert_eq!(sorted(pidgey.markers.clone()), firered(&routes), "{pidgey:?}");
        assert_eq!(pidgey.kanto_voff(), 4);
        let islands = [&routes[..], &["DEX_AREA_BERRY_FOREST", "DEX_AREA_BOND_BRIDGE"][..]].concat();
        assert_eq!(sorted(of("PIDGEY", Know { unlocked: 0b111, ..Know::default() }).markers), firered(&islands));
        assert_eq!(
            sorted(of("TENTACOOL", Know::default()).markers),
            firered(&["DEX_AREA_VERMILION_CITY", "DEX_AREA_ROUTE_4", "DEX_AREA_ROUTE_10", "DEX_AREA_ROUTE_11", "DEX_AREA_ROUTE_12", "DEX_AREA_ROUTE_13",
                "DEX_AREA_ROUTE_19", "DEX_AREA_ROUTE_20", "DEX_AREA_ROUTE_21", "DEX_AREA_ROUTE_21", "DEX_AREA_ROUTE_24", "DEX_AREA_PALLET_TOWN",
                "DEX_AREA_CERULEAN_CITY", "DEX_AREA_VERMILION_CITY", "DEX_AREA_CINNABAR_ISLAND"])
        );
        assert_eq!(sorted(of("NIDORAN F", Know::default()).markers), firered(&["DEX_AREA_SAFARI_ZONE", "DEX_AREA_SAFARI_ZONE", "DEX_AREA_ROUTE_3"]));
        assert_eq!(
            sorted(of("NIDORAN M", Know::default()).markers),
            firered(&["DEX_AREA_SAFARI_ZONE", "DEX_AREA_SAFARI_ZONE", "DEX_AREA_SAFARI_ZONE", "DEX_AREA_SAFARI_ZONE", "DEX_AREA_ROUTE_3"])
        );
        // A kind no table holds is unknown (a starter).
        assert_eq!(of("BULBASAUR", Know::default()).markers, Vec::<Marker>::new());
        // A roamer: the paired one marks the section it is in; one of another starter, or none roaming, is unknown; the wild tables are never read.
        let paired = Know { roamer: Some(("RAIKOU", "route5")), ..Know::default() };
        assert_eq!(of("RAIKOU", paired).markers, vec![at("DEX_AREA_ROUTE_5")]);
        assert_eq!(of("ENTEI", paired).markers, Vec::<Marker>::new(), "a roamer that does not pair with the starter has no marker");
        assert_eq!(of("RAIKOU", Know::default()).markers, Vec::<Marker>::new());
        let lost = Know { roamer: Some(("RAIKOU", "no_such_map")), ..Know::default() };
        assert_eq!(page(&world, &wild, "RAIKOU", lost), Err("the roamer's map no_such_map is not in the world".to_string()));
        // A Sevii kind: nothing while its island is locked, its five Mt. Ember tables once island One is unlocked.
        let sevii = |unlocked| of("SLUGMA", Know { unlocked, ..Know::default() });
        assert_eq!(sevii(0).markers, Vec::<Marker>::new(), "SLUGMA lives on the Sevii Islands only (Mt. Ember): its island is locked");
        let one = sevii(1);
        assert_eq!(sorted(one.markers.clone()), firered(&["DEX_AREA_MT_EMBER"; 5]), "{one:?}");
        assert_eq!(one.kanto_voff(), 4);
        assert_eq!(sevii(1 << 3).kanto_voff(), 0, "island Four drawn: the Kanto map stands flush with the top");
    }

    /// The ALTERING CAVE's table that counts is the current one: ZUBAT's and the rest of the cave's kinds mark the cave's area only for the table the
    /// game is on.
    #[test]
    fn the_altering_cave_counts_only_its_current_table() {
        let (world, wild) = (world(), encounter::Data::source());
        let cave = world.maps.iter().find(|m| m.region_section == "MAPSEC_ALTERING_CAVE").expect("the Altering Cave");
        let tables = wild.encounters.get(&crate::fishing::table_key(&world, &cave.id)).expect("its tables");
        let variants = tables.variants.as_ref().map_or(0, |v| v.tables.len());
        assert!(variants > 1, "the cave has several tables");
        let kinds_of = |v: u16| -> Vec<String> { tables.chosen(v).land.iter().flat_map(|g| g.slots.iter().flat_map(|s| s.kinds(true).map(str::to_string))).collect() };
        // A kind of table 1 that table 0 lacks marks the cave on 6 (island Six unlocked) only while table 1 is current.
        let only_one = kinds_of(1).into_iter().find(|k| !kinds_of(0).contains(k)).expect("a kind of the second table only");
        let know = |variant| Know { unlocked: 1 << 5, variant, both: true, ..Know::default() };
        assert!(page(&world, &wild, &only_one, know(1)).unwrap().markers.contains(&at("DEX_AREA_ALTERING_CAVE")));
        assert!(!page(&world, &wild, &only_one, know(0)).unwrap().markers.contains(&at("DEX_AREA_ALTERING_CAVE")));
    }

    /// The markers are drawn as FireRed's hardware blends them: inside a marker's shape 12/16 of the red and 8/16 of the map under it, each five bit
    /// channel at most 31; outside it the map; a locked island has no picture; "AREA UNKNOWN" stands on its ellipse.
    #[test]
    fn a_marker_blends_its_red_over_the_map_and_a_locked_island_is_not_drawn() {
        let solid = |w: usize, h: usize, px: [u8; 4]| Picture { w, h, rgba: (0..w * h).flat_map(|_| px).collect() };
        let mut markers = Picture::new(8, 8 * 37);
        for y in 0..8 {
            for x in 0..4 {
                markers.rgba[(y * 8 + x) * 4 + 3] = 255; // tile 0 (circular): its left half
            }
        }
        // The Kanto map is a mid grey (5 bit 16, 8 bit 131), the islands white, BG3's colour a lavender.
        let grey = [131, 131, 131, 255];
        let maps = vec![solid(96, 72, grey), solid(32, 24, [255, 255, 255, 255]), solid(32, 24, [255, 255, 255, 255])]
            .into_iter().chain((0..5).map(|_| solid(32, 32, [255, 255, 255, 255]))).collect();
        // The ellipse: its right half is colour 0 (clear: the blit's colour key), its left half a green.
        let mut unknown = solid(88, 16, [9, 200, 9, 255]);
        for y in 0..16 {
            for x in 44..88 {
                unknown.rgba[(y * 88 + x) * 4 + 3] = 0;
            }
        }
        let pictures = Pictures { maps, markers, unknown, red: [205, 65, 57], backdrop: [156, 156, 189] };
        let marker = Marker { shape: 0, x: 40, y: 10 };
        let page = AreaPage { markers: vec![marker], unlocked: 1 };
        let out = compose(&pictures, &page);
        // Islands Four to Seven locked: kantoMapVoff is 4 tiles, the map, the islands and the markers stand 32 rows down, BG3's tile above them.
        let pad = AREA_PAD;
        let at = |x: usize, y: usize| out.at(x, y + pad + 32);
        // Every pixel of the 32 rows above the moved-down map (and of the top pad), across the whole width: the backdrop (BG3's tile 1).
        for y in 0..pad + 32 {
            for x in 0..AREA_W {
                assert_eq!(out.at(x, y), [156, 156, 189, 255], "above the moved-down map, ({x}, {y}): the backdrop");
            }
        }
        let ch = |v: u32| (v * 255 / 31) as u8;
        // Over the grey (5 bit 16): (12 * red + 8 * 16) / 16 for the red's 5 bit channels (205 -> 25, 65 -> 8, 57 -> 7): 26, 14, 13.
        assert_eq!(at(40, 10), [ch((12 * 25 + 8 * 16) >> 4), ch((12 * 8 + 8 * 16) >> 4), ch((12 * 7 + 8 * 16) >> 4), 255]);
        assert_eq!(at(45, 10), grey, "the right half of the tile is outside the shape");
        assert_eq!(at(0, 0), [255, 255, 255, 255], "island One is unlocked: its picture stands at the origin");
        assert_eq!(at(0, 30), [156, 156, 189, 255], "island Two is locked: the backdrop shows");
        assert_eq!(at(KANTO_AT.0 as usize + 4, 28 + 8), grey, "a marker was found: no ellipse");
        let none = compose(&pictures, &AreaPage { markers: vec![], unlocked: 0 });
        assert_eq!(none.at(KANTO_AT.0 as usize + 4, 28 + pad + 32), [9, 200, 9, 255], "no marker: the ellipse of AREA UNKNOWN, moved down with the map");
        assert_eq!(none.at(KANTO_AT.0 as usize + 4 + 50, 28 + pad + 32), grey, "the ellipse's colour 0 pixels leave the map as it was");
        // A marker that reaches above the area (ROUTE_25, y = -2, island Four unlocked so the map is flush with the top) blends over BG3's colour
        // there: (12 * 25 + 8 * 19) / 16 with the backdrop's 5 bit channels 19, 19, 23.
        let top = compose(&pictures, &AreaPage { markers: vec![Marker { shape: 0, x: 90, y: -2 }], unlocked: 1 << 3 });
        assert_eq!(top.at(90, 0), [ch((12 * 25 + 8 * 19) >> 4), ch((12 * 8 + 8 * 19) >> 4), ch((12 * 7 + 8 * 23) >> 4), 255], "over the backdrop above the map");
    }

    /// GetUnlockedSeviiAreas: island Six's flag is after Seven's in the flag list, but its bit is the sixth.
    #[test]
    fn the_islands_unlocked_follow_their_flags() {
        assert_eq!(unlocked_islands(|_| false), 0);
        assert_eq!(unlocked_islands(|f| f == 0x8A1), 1 << 5, "0x8A1 is SIX_ISLAND");
        assert_eq!(unlocked_islands(|f| f == 0x8A0), 1 << 6, "0x8A0 is SEVEN_ISLAND");
        assert_eq!(unlocked_islands(|f| (0x89B..=0x89D).contains(&f)), 0b111);
    }
}
