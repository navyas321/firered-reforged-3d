//! Does a fixture cell of a room need a piece built, or does nothing stand there to build? (room-pieces-built-census)
//!
//! The answer is a rule from FireRed's own data, never a count: the metatile behavior of the cell (include/constants/metatile_behaviors.h,
//! kept as tests/fixtures/metatile_behaviors.h) says what the metatile DOES, and a cell with no behavior and only collision bits is solid
//! scenery whose kind the kind table (room-kinds.json) names. A behavior that is not in the header is a fault, not a guess: `needs` stops.
//!
//! - `Nothing(why)`: the cell is a property of the floor or a way through (a warp, a stair, a current, a jump ledge, grass, water, ice, a
//!   slide): the floor and the openings of the plan (rooms.rs) already are what stands there, and no piece belongs on it.
//! - `Piece`: FireRed made it interactive furniture (a counter, a bookshelf, a PC, a television, a cabinet, a machine): a piece stands there.
//! - `Hung`: interactive but flat on a wall (a sign, a painting, a poster, a window, a monitor): drawn on the wall it is on.
//! - `ByTable`: no behavior, solid (collision bits): a wall, a table, a plant, a bed: room-kinds.json names which, by the metatile.

/// What a fixture cell needs, by the cell's metatile behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    Nothing(&'static str),
    Piece,
    Hung,
    ByTable,
}

const FLOOR: &str = "a property of the floor it is on (the plan's floor already stands there)";
const WAY: &str = "a way through (a door, warp, stair, ladder or escalator: the plan's openings)";
const MOVES: &str = "moves or turns the player on the floor (a walk, slide, current, spin or jump): the floor already stands there";

/// The metatile behavior of a cell (`collision`: the cell's collision bits are set) to what it needs. Stops on a behavior FireRed's header
/// does not have.
pub fn needs(behavior: u16, collision: bool) -> Needs {
    match behavior {
        // MB_NORMAL: a plain cell has no behavior; solid, it is scenery the kind table names.
        0x00 => {
            if collision {
                Needs::ByTable
            } else {
                Needs::Nothing("a plain walkable cell (not a fixture)")
            }
        }
        // MB_UNUSED_01 and the unused water: FireRed's maps do not use them (the test over the maps proves it); a cell with one is a fault.
        0x01 | 0x1A => panic!("metatile behavior {behavior:#04x} is unused in FireRed and has no rule"),
        // Ground surfaces and flavors: tall grass, cave, running disallowed, indoor encounter, mountain top, water, puddle, sand, seaweed,
        // ice, hot springs, rock stairs, sand cave, cycling-road water.
        0x02 | 0x08 | 0x0A | 0x0B | 0x0C | 0x10..=0x13 | 0x15..=0x17 | 0x19 | 0x1B | 0x20..=0x23 | 0x26 | 0x27 | 0x28 | 0x2A | 0x2B => {
            if collision {
                Needs::ByTable
            } else {
                Needs::Nothing(FLOOR)
            }
        }
        // Impassable and jump edges: a direction one cannot cross, a ledge: movement rules of the floor.
        0x30..=0x37 | 0x38..=0x3B => {
            if collision {
                Needs::ByTable
            } else {
                Needs::Nothing(MOVES)
            }
        }
        // Walk, slide, trick house floor, currents, spin and stop-spin tiles.
        0x40..=0x48 | 0x50..=0x58 | 0xD0 | 0xD1 => {
            if collision {
                Needs::ByTable
            } else {
                Needs::Nothing(MOVES)
            }
        }
        // MB_CAVE_DOOR .. MB_UNION_ROOM_WARP: doors, ladders, arrow warps, fall warp, regular warps, escalators, stairs.
        0x60..=0x6F | 0x71 => Needs::Nothing(WAY),
        // Interactive furniture: counter, bookshelf, pokemart shelf, PC, region map, television, cabinet, kitchen, dresser, snacks, cable club
        // monitor, battle records, questionnaire, food, blueprints, power plant machine, telephone, computer, food smells tasty, trash bin, cup,
        // neatly lined up tools, impressive machine, video game, burglary.
        0x80 | 0x81 | 0x82 | 0x83 | 0x85 | 0x86 | 0x89 | 0x8A | 0x8B | 0x8C | 0x8D | 0x8E | 0x8F | 0x90 | 0x93 | 0x95 | 0x96 | 0x97 | 0x99 | 0x9A | 0x9B | 0x9F | 0xA0 | 0xA1 | 0xA2 => Needs::Piece,
        // Flat on a wall: signpost, Pokemon Center and Mart signs, the Indigo Plateau signs, painting, advertising poster, porthole, window,
        // blinking lights, the Trainer Tower monitor.
        0x84 | 0x87 | 0x88 | 0x91 | 0x92 | 0x94 | 0x98 | 0x9C | 0x9D | 0x9E | 0xA3 => Needs::Hung,
        _ => panic!("metatile behavior {behavior:#04x} is not in FireRed's metatile_behaviors.h"),
    }
}

/// What the cell `c` of `map` needs: `needs` by its behavior and collision bits, and for a solid cell with no behavior (`ByTable`) one step
/// more from FireRed's own drawing: a metatile that draws nothing (all 8 of its tile references are tile 0; `Map::layer_mark`) is an invisible
/// barrier with nothing standing on it. Every other solid cell is a wall, a table, a plant or a bed that the kind table names.
pub fn cell_needs(map: &crate::Map, c: crate::Cell) -> Needs {
    let n = needs(map.behavior(c), (map.shipped_cell(c) >> 10) & 3 != 0);
    if n == Needs::ByTable && matches!(map.layer_mark(c), Some((_, true))) {
        return Needs::Nothing("a solid cell whose metatile draws nothing (all 8 tile references are tile 0): nothing stands there");
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FireRed's header, as the decomp has it: every MB_ constant with its number.
    fn header() -> Vec<(String, u16)> {
        include_str!("../tests/fixtures/metatile_behaviors.h")
            .lines()
            .filter_map(|l| {
                let mut w = l.split_whitespace();
                (w.next()? == "#define").then_some(())?;
                let name = w.next()?.to_string();
                let value = w.next()?;
                name.starts_with("MB_").then_some(())?;
                Some((name, u16::from_str_radix(value.trim_start_matches("0x"), 16).ok()?))
            })
            .collect()
    }

    /// Every behavior of the header has a rule (but the two FireRed's data never uses, which stop), with and without collision bits, and no number
    /// outside the header has one: the rule is the header's whole list, so a new behavior in the data is a fault, not a guess.
    #[test]
    fn every_metatile_behavior_of_the_header_has_a_rule_and_no_other_does() {
        let table = header();
        assert_eq!(table.len(), 111, "the header has 111 behaviors: {}", table.len());
        let known: std::collections::HashSet<u16> = table.iter().map(|(_, v)| *v).collect();
        for value in 0..=0x1FFu16 {
            for collision in [false, true] {
                let r = std::panic::catch_unwind(|| needs(value, collision));
                let unused = matches!(value, 0x01 | 0x1A);
                if known.contains(&value) && !unused {
                    assert!(r.is_ok(), "behavior {value:#04x} has no rule");
                } else {
                    assert!(r.is_err(), "behavior {value:#04x} ({}) has a rule it should not have", if unused { "unused" } else { "not in the header" });
                }
            }
        }
    }

    /// The kinds of rule, by the header's own names: a way through is exactly the warps, doors and stairs; furniture that is not on a wall is a
    /// piece; what hangs on a wall is hung; and a collision-only cell goes to the kind table.
    #[test]
    fn the_rules_follow_the_names_of_the_header() {
        for (name, value) in header() {
            if matches!(value, 0x01 | 0x1A) {
                continue;
            }
            let got = needs(value, false);
            let way = ["_DOOR", "_WARP", "LADDER", "ESCALATOR", "STAIR_WARP"].iter().any(|k| name.contains(k)) && value != 0x08 && !name.contains("ROCK_STAIRS");
            assert_eq!(matches!(got, Needs::Nothing(w) if w == WAY), way, "{name}: {got:?}");
            if (0x80..=0xA3).contains(&value) {
                assert!(matches!(got, Needs::Piece | Needs::Hung), "{name}: furniture needs a piece or hangs on a wall: {got:?}");
            }
            if value != 0 && !(0x80..=0xA3).contains(&value) && !way {
                assert!(matches!(got, Needs::Nothing(_)), "{name}: {got:?}");
                assert_eq!(needs(value, true), Needs::ByTable, "{name}: solid, the kind table names it");
            }
        }
        assert_eq!(needs(0, true), Needs::ByTable);
        assert!(matches!(needs(0x83, false), Needs::Piece), "the PC is a piece");
        assert_eq!(needs(0x9D, false), Needs::Hung, "a window hangs on its wall");
    }
}
