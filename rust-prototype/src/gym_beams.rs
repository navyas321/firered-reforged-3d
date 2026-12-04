//! The electric beams of the Vermilion Gym (T-5, 0.13.0, R4): the locks of LT. SURGE's puzzle as a player sees them. FireRed draws them in
//! the map's own tiles (metatiles 0x285 to 0x2C7: a glowing bar between two posts, two rows of it across the way to the leader); the
//! script changes those tiles with `setmetatile` (VermilionCity_Gym_EventScript_SetBeamsOn, SetOneBeamOff, SetBeamsOff), so what is on
//! show is read from the map's cells, never from a second copy of the puzzle's state: on at entry, half after the first switch, gone
//! after the second. The game's own tileset art is not shipped, so the picture is the kit's: a glowing bar between two posts, drawn
//! by `presentation.rs`; this module only says WHERE and HOW MUCH, so a test can assert what the player sees without a window.
use crate::{Cell, Map};

/// The map the beams belong to.
pub const MAP: &str = "vermilion_gym";
/// The two rows the beams cross (script coordinates), and the posts' columns (the nodes at both ends of a bar).
pub const ROWS: [i32; 2] = [6, 7];
pub const POSTS: [i32; 2] = [3, 7];

// include/constants/metatile_labels.h, METATILE_VermilionGym_Beam_*.
const FULL: [u16; 6] = [0x285, 0x28D, 0x2AA, 0x2AB, 0x2B2, 0x2B3];
const HALF: [u16; 6] = [0x2BD, 0x2C5, 0x2BC, 0x2BE, 0x2C4, 0x2C6];

/// How much of the beam a cell between the posts shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glow {
    /// The lock is closed: the full bar.
    Full,
    /// The first switch is found: the bar flickers, half of it lit.
    Half,
    /// Both switches are found: nothing, the way through.
    Off,
}

/// What the map shows now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beams {
    /// The cells of the two posts at each end of each row (always standing).
    pub posts: Vec<Cell>,
    /// Every cell between the posts, with what it shows.
    pub bars: Vec<(Cell, Glow)>,
}

impl Beams {
    /// The beams of `map`, when it is the Vermilion Gym.
    pub fn of(map: &Map) -> Option<Beams> {
        if map.id != MAP {
            return None;
        }
        let mut posts = Vec::new();
        let mut bars = Vec::new();
        for y in ROWS {
            for x in POSTS {
                posts.push(Cell(x, y));
            }
            for x in POSTS[0] + 1..POSTS[1] {
                let id = map.cell(Cell(x, y)) & 0x3ff;
                let glow = if FULL.contains(&id) {
                    Glow::Full
                } else if HALF.contains(&id) {
                    Glow::Half
                } else {
                    Glow::Off
                };
                bars.push((Cell(x, y), glow));
            }
        }
        Some(Beams { posts, bars })
    }
    /// The one state every bar cell is in (they change together), or None while they differ.
    pub fn state(&self) -> Option<Glow> {
        let first = self.bars.first()?.1;
        self.bars.iter().all(|b| b.1 == first).then_some(first)
    }
}

impl Beams {
    /// The cells that show a beam now (a bar lit, in full or half): where the drawing puts a bar and takes the wall block away.
    pub fn marked(&self) -> Vec<Cell> {
        self.bars.iter().filter(|b| b.1 != Glow::Off).map(|b| b.0).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The beams as a player sees them are on the cells FireRed blocks: with the lock closed every blocked cell between the posts has a
    /// beam mark (and no walkable one has), so the picture shows what stops him.
    #[test]
    fn a_closed_lock_has_a_beam_mark_on_every_blocked_cell() {
        let world = crate::World::load(std::path::Path::new("data/world.json")).unwrap();
        let map = world.map(MAP);
        let beams = Beams::of(map).unwrap();
        let marked = beams.marked();
        let blocked: Vec<Cell> = beams.bars.iter().map(|b| b.0).filter(|c| !map.walkable(*c)).collect();
        assert!(!blocked.is_empty(), "the gym's way is blocked at entry");
        assert_eq!(marked, blocked);
    }
}
