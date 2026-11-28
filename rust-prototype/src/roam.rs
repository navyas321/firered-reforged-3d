//! Wild Pokémon that roam the tall grass (BL-2866, Let's Go style; our own design, see
//! firered-build/design/BL-2866-roaming-wild-pokemon.md). Pure rules only: which Pokémon, where it
//! appears, where it walks next and when it touches the player. The game wires these to models and
//! battles; nothing here draws, saves or touches the persistent game RNG.
use crate::encounter::{WildGroup, choose_level};
use crate::{Cell, Map};

/// FireRed's land slot odds (wild_encounter.c ChooseWildMonIndex_Land): 20/20/10/10/10/10/5/5/4/4/1/1.
const SLOT_ENDS: [u32; 12] = [20, 40, 50, 60, 70, 80, 85, 90, 94, 98, 99, 100];

/// A small private generator for spawning and wandering (xorshift32), so these never advance the
/// game's own RNG and saves stay deterministic.
#[derive(Clone, Copy, Debug)]
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }
    pub fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    /// A float in [lo, hi).
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (self.next() % 10_000) as f32 / 10_000. * (hi - lo)
    }
}

/// The slot a 0..100 roll lands in.
pub fn slot_index(roll: u32) -> usize {
    SLOT_ENDS.iter().position(|&end| roll % 100 < end).unwrap_or(11)
}

/// Species and level for a roaming Pokémon from a map's land table, with the original odds and
/// level rule. `allowed` filters species (those with a model; the Repel level check).
pub fn pick(land: &WildGroup, rng: &mut Rng, allowed: impl Fn(&str, u8) -> bool) -> Option<(String, u8)> {
    if land.slots.len() != 12 {
        return None;
    }
    // A few tries, so a filtered-out common slot doesn't make the rare ones more likely.
    for _ in 0..8 {
        let slot = &land.slots[slot_index(rng.next())];
        let mut r = || rng.next();
        let level = choose_level(slot, &mut r);
        if allowed(&slot.species, level) {
            return Some((slot.species.clone(), level));
        }
    }
    None
}

/// Tiles a roaming Pokémon may stand on: walkable tall grass.
pub fn is_grass(map: &Map, c: Cell) -> bool {
    map.walkable(c) && map.encounter_type(c) == 1
}

fn chebyshev(a: Cell, b: Cell) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

/// Where a new Pokémon appears: a free grass tile 3-10 tiles from the player, never the tile the
/// player faces. None when there is no such tile.
pub fn spawn_tile(map: &Map, player: Cell, facing: Cell, occupied: &[Cell], rng: &mut Rng) -> Option<Cell> {
    let ahead = player.offset(facing);
    let mut candidates = Vec::new();
    for y in player.1 - 10..=player.1 + 10 {
        for x in player.0 - 10..=player.0 + 10 {
            let c = Cell(x, y);
            let d = chebyshev(c, player);
            if (3..=10).contains(&d) && c != ahead && is_grass(map, c) && !occupied.contains(&c) {
                candidates.push(c);
            }
        }
    }
    (!candidates.is_empty()).then(|| candidates[rng.next() as usize % candidates.len()])
}

/// The next tile a roaming Pokémon walks to: a neighbouring free grass tile, or None to stay.
/// It may step onto the player's tile (Let's Go: they can bump into you).
pub fn wander_tile(map: &Map, at: Cell, occupied: &[Cell], rng: &mut Rng) -> Option<Cell> {
    let options: Vec<Cell> = [Cell(1, 0), Cell(-1, 0), Cell(0, 1), Cell(0, -1)]
        .into_iter()
        .map(|d| at.offset(d))
        .filter(|&c| is_grass(map, c) && !occupied.contains(&c))
        .collect();
    (!options.is_empty()).then(|| options[rng.next() as usize % options.len()])
}

/// Whether the player touches a roaming Pokémon: the same tile in grid movement, within 0.6 tiles
/// in free movement (positions in tiles).
pub fn touches(player: [f32; 2], pokemon: [f32; 2], grid: bool) -> bool {
    if grid {
        player[0].round() == pokemon[0].round() && player[1].round() == pokemon[1].round()
    } else {
        (player[0] - pokemon[0]).hypot(player[1] - pokemon[1]) < 0.6
    }
}

/// Whether it has gone too far from the player to keep (more than 14 tiles).
pub fn too_far(player: Cell, at: Cell) -> bool {
    chebyshev(player, at) > 14
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encounter::WildSlot;

    fn table() -> WildGroup {
        let names = ["PIDGEY", "RATTATA", "PIDGEY", "RATTATA", "PIDGEY", "PIDGEY", "PIDGEY", "PIDGEY", "PIDGEY", "PIDGEY", "PIDGEY", "PIDGEY"];
        WildGroup {
            rate: 21,
            slots: names.iter().enumerate().map(|(i, n)| WildSlot { species: n.to_string(), min_level: 2 + i as u8 % 3, max_level: 3 + i as u8 % 3 }).collect(),
        }
    }

    fn field(width: usize, height: usize, grass: impl Fn(Cell) -> bool) -> Map {
        Map::test_grid(width, height, grass)
    }

    #[test]
    fn slot_odds_match_the_original() {
        let mut counts = [0u32; 12];
        for roll in 0..100 {
            counts[slot_index(roll)] += 1;
        }
        assert_eq!(counts, [20, 20, 10, 10, 10, 10, 5, 5, 4, 4, 1, 1]);
        // Over many draws the generator gives the same shares (within 1.5 points).
        let mut rng = Rng::new(7);
        let mut seen = [0u32; 12];
        for _ in 0..20_000 {
            seen[slot_index(rng.next())] += 1;
        }
        for (i, &want) in [20, 20, 10, 10, 10, 10, 5, 5, 4, 4, 1, 1].iter().enumerate() {
            let got = seen[i] as f32 / 200.;
            assert!((got - want as f32).abs() < 1.5, "slot {i}: {got}% vs {want}%");
        }
    }

    #[test]
    fn pick_follows_the_table_and_the_filter() {
        let land = table();
        let mut rng = Rng::new(3);
        for _ in 0..200 {
            let (species, level) = pick(&land, &mut rng, |_, _| true).unwrap();
            assert!(species == "PIDGEY" || species == "RATTATA");
            assert!((2..=5).contains(&level));
        }
        // Only Rattata allowed (e.g. the only modelled species): never anything else.
        for _ in 0..200 {
            if let Some((species, _)) = pick(&land, &mut rng, |s, _| s == "RATTATA") {
                assert_eq!(species, "RATTATA");
            }
        }
        // Repel-style filter: nothing below level 4.
        for _ in 0..200 {
            if let Some((_, level)) = pick(&land, &mut rng, |_, l| l >= 4) {
                assert!(level >= 4);
            }
        }
        assert!(pick(&WildGroup { rate: 21, slots: vec![] }, &mut rng, |_, _| true).is_none());
    }

    #[test]
    fn spawn_tile_is_free_grass_at_a_distance_and_not_ahead() {
        let map = field(30, 30, |c| c.0 >= 10);
        let player = Cell(12, 15);
        let facing = Cell(1, 0);
        let mut rng = Rng::new(11);
        for _ in 0..300 {
            let t = spawn_tile(&map, player, facing, &[Cell(15, 15)], &mut rng).unwrap();
            assert!(is_grass(&map, t), "{t:?} is grass");
            let d = (t.0 - player.0).abs().max((t.1 - player.1).abs());
            assert!((3..=10).contains(&d), "{t:?} at distance {d}");
            assert_ne!(t, Cell(15, 15), "not an occupied tile");
            assert_ne!(t, Cell(13, 15), "not the tile ahead");
        }
        let no_grass = field(30, 30, |_| false);
        assert!(spawn_tile(&no_grass, player, facing, &[], &mut rng).is_none());
    }

    #[test]
    fn wandering_stays_on_free_grass() {
        let map = field(20, 20, |c| (5..10).contains(&c.0) && (5..10).contains(&c.1));
        let mut rng = Rng::new(5);
        let mut at = Cell(7, 7);
        for _ in 0..2_000 {
            if let Some(next) = wander_tile(&map, at, &[Cell(8, 7)], &mut rng) {
                assert!(is_grass(&map, next) && next != Cell(8, 7));
                assert_eq!((next.0 - at.0).abs() + (next.1 - at.1).abs(), 1, "one tile at a time");
                at = next;
            }
        }
        // Boxed in by other Pokémon: stays put.
        let single = field(20, 20, |c| c == Cell(3, 3) || c == Cell(4, 3));
        assert!(wander_tile(&single, Cell(3, 3), &[Cell(4, 3)], &mut rng).is_none());
    }

    #[test]
    fn touching_and_distance_rules() {
        assert!(touches([4.0, 5.0], [4.2, 5.1], true));
        assert!(!touches([4.0, 5.0], [5.0, 5.0], true));
        assert!(touches([4.0, 5.0], [4.4, 5.3], false));
        assert!(!touches([4.0, 5.0], [4.5, 5.4], false));
        assert!(!too_far(Cell(0, 0), Cell(14, -14)));
        assert!(too_far(Cell(0, 0), Cell(15, 0)));
    }
}
