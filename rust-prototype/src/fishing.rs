//! Fishing, as FireRed does it (BL-3256; design 0.13.0-to-the-thunderbadge-and-riding.md T-6, R8). Rules only, no Bevy: the
//! game draws the bobber and the text and starts the battle. One part for the three rods: they differ only in the slots of
//! the map's fishing table they draw from.
//!
//! Source (pokefirered at the pin): item_use.c FieldUseFunc_Rod / CanFish (297-322), ItemUseOnFieldCB_Rod;
//! field_player_avatar.c StartFishing and Fishing1 to Fishing16 (1645-1960); wild_encounter.c FishingWildEncounter (519),
//! GenerateFishingEncounter (294), ChooseWildMonIndex_Fishing (117), DoesCurrentMapHaveFishingMons (509).
//!
//! What FireRed's code really does, which differs from what is often said of fishing: Fishing6 decides the bite once
//! (never on a map with no fishing table, else one time in two), and Fishing7 then adds 3 to the step, which jumps over
//! Fishing8 (the press window with its reel timeouts), Fishing9 (the extra rounds, by rod) and lands on Fishing10, "A
//! POKeMON's on the hook!". So a cast is ONE round of dots, one bite roll, and then the line; nothing is pressed in time and
//! no ability changes it. Dead code, never reached: Fishing8 and Fishing9 (the press window, the reel timeouts 36/33/30, the
//! extra-round chances), Fishing13 ("It got away..."), the rod-by-rod minimum rounds of Fishing2, the later-round branches of
//! Fishing4 and Fishing5. Nothing here models them.
use crate::encounter::{FishingGroup, choose_level};
use crate::{Cell, Collision, Game, World, collision};

/// Frames at 60 a second: Fishing3 waits one second after the cast; Fishing5 gives a dot every 20 frames.
pub const CAST_FRAMES: u32 = 60;
pub const DOT_FRAMES: u32 = 20;
/// "A POKeMON's on the hook!" and "Not even a nibble..." (strings.c 1059, 1060), each waiting for a press.
pub const ON_HOOK: &str = "A POK\u{e9}MON's on the hook!";
pub const NOT_A_NIBBLE: &str = "Not even a nibble...";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rod {
    Old,
    Good,
    Super,
}

impl Rod {
    /// The item's secondary id as the import writes it, a name (ItemId_GetSecondaryId, passed to StartFishing): the one place a
    /// rod's name becomes the rod.
    pub fn from_secondary(name: &str) -> Option<Self> {
        match name {
            "OLD_ROD" => Some(Self::Old),
            "GOOD_ROD" => Some(Self::Good),
            "SUPER_ROD" => Some(Self::Super),
            _ => None,
        }
    }
    /// The rod an item is: FieldUseFunc_Rod with its secondary id.
    pub fn of_item(data: &crate::core::Data, item: u16) -> Option<Self> {
        let it = data.items.get(&item)?;
        if it.fields.get("fieldUseFunc").and_then(|v| v.as_str()) != Some("FieldUseFunc_Rod") {
            return None;
        }
        Self::from_secondary(it.fields.get("secondaryId").and_then(|v| v.as_str())?)
    }
    /// The rod's rank for the Hoenn visitors' ways of meeting (visitors::Way::Rod): 0 the OLD ROD, 1 the GOOD ROD, 2 the SUPER ROD.
    pub fn rank(self) -> u8 {
        match self {
            Self::Old => 0,
            Self::Good => 1,
            Self::Super => 2,
        }
    }
    /// The rod's name in the fishing table's `rods`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Old => "old_rod",
            Self::Good => "good_rod",
            Self::Super => "super_rod",
        }
    }
}

/// CanFish for a player on foot (item_use.c 297-322, IsPlayerFacingSurfableFishableWater): the cell in front is water, and
/// the player stands at height 3 where the water is lower (a collision of the elevation kind). The player never surfs or
/// dives in this game, so those branches do not apply.
pub fn can_fish(world: &World, map: &str, at: Cell, facing: Cell, elevation: u8) -> bool {
    can_fish_at(world, map, at, facing, elevation, elevation)
}

/// [`can_fish`] with the two elevations FireRed keeps apart (field_player_avatar.c 1216-1219): the step is checked with `current` (currentElevation:
/// 0 on a 0 cell) and the height 3 is PlayerGetElevation's, `kept` (previousElevation).
pub fn can_fish_at(world: &World, map: &str, at: Cell, facing: Cell, kept: u8, current: u8) -> bool {
    let Some((target, q)) = world.destination(map, at.offset(facing)) else { return false };
    kept == 3 && collision(world, map, at, current, facing) == Collision::Elevation && world.map(&target).water(q)
}

/// [`can_fish`] for the game's own player.
pub fn can_fish_now(world: &World, game: &Game) -> bool {
    can_fish_at(world, &game.map, game.position, game.facing, game.elevation, game.collision_elevation(world))
}

/// The key of a map in the wild tables (encounters.json): the map's FireRed name in snake case (ViridianCity ->
/// viridian_city; FourIsland_IcefallCave_1F -> four_island_icefall_cave_1f, as the constant MAP_FOUR_ISLAND_ICEFALL_CAVE_1F reads: a
/// capital after a digit is not a new word), which is not always the world's own id ("viridian"). The one rule every wild lookup uses.
pub fn table_key(world: &World, map: &str) -> String {
    let source = &world.map(map).source;
    let mut out = String::new();
    let mut last: Option<char> = None;
    for c in source.chars() {
        if c.is_uppercase() && last.is_some_and(|l| l.is_lowercase()) {
            out.push('_');
        }
        out.extend(c.to_lowercase());
        last = Some(c);
    }
    out
}

/// What the cast does next, for the game to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The cast: the player has turned to the water; the one-second wait begins (Fishing1, Fishing2, Fishing3).
    Cast,
    /// The message box opens (Fishing4).
    BoxOpen,
    /// One more dot (Fishing5); the number now shown.
    Dot(u32),
    /// The fish bites (Fishing6 starts the bite animation).
    Bite,
    /// "A POKeMON's on the hook!" is shown and waits for a press (Fishing10).
    OnHook,
    /// "Not even a nibble..." is shown and waits for a press (Fishing12).
    NoBite,
    /// The text was dismissed after a bite: the wild battle starts now (Fishing11, FishingWildEncounter).
    Encounter,
    /// The text was dismissed after no bite: the player is free again (Fishing16).
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Start,
    Wait,
    Open,
    Dots,
    Decide,
    AfterBite,
    HookText,
    HookWait,
    HookGo,
    NibbleWait,
    Over,
}

/// One cast, advanced a game frame at a time (60 a second).
#[derive(Clone, Debug)]
pub struct Run {
    pub rod: Rod,
    step: Step,
    counter: u32,
    dots: u32,
    required: u32,
}

impl Run {
    pub fn new(rod: Rod) -> Self {
        Self { rod, step: Step::Start, counter: 0, dots: 0, required: 0 }
    }
    /// The dots the cast will show before it decides (4 to 10; known once the box is open).
    pub fn dots_required(&self) -> u32 {
        self.required
    }
    pub fn dots(&self) -> u32 {
        self.dots
    }
    pub fn finished(&self) -> bool {
        self.step == Step::Over
    }
    /// One game frame. `random` is the game's Random() (16 bits), `has_table` whether the map has a fishing table
    /// (DoesCurrentMapHaveFishingMons), `press` whether A (or B) went down this frame.
    pub fn frame(&mut self, random: &mut dyn FnMut() -> u16, has_table: bool, press: bool) -> Option<Event> {
        match self.step {
            Step::Start => {
                self.step = Step::Wait;
                Some(Event::Cast)
            }
            // Fishing3: one second.
            Step::Wait => {
                self.counter += 1;
                if self.counter >= CAST_FRAMES {
                    self.step = Step::Open;
                }
                None
            }
            // Fishing4: the first round wants randVal + 4 dots, randVal = Random() % 10, at most 10.
            Step::Open => {
                self.counter = 0;
                self.dots = 0;
                self.required = (u32::from(random() % 10) + 4).min(10);
                self.step = Step::Dots;
                Some(Event::BoxOpen)
            }
            // Fishing5: a dot every 20 frames until the count is reached, one more wait of 20, then on.
            Step::Dots => {
                self.counter += 1;
                if self.counter >= DOT_FRAMES {
                    self.counter = 0;
                    if self.dots >= self.required {
                        self.step = Step::Decide;
                    } else {
                        self.dots += 1;
                        return Some(Event::Dot(self.dots));
                    }
                }
                None
            }
            // Fishing6: no bite where the map has no fishing table, or when Random() & 1.
            Step::Decide => {
                if !has_table || random() & 1 != 0 {
                    self.step = Step::NibbleWait;
                    Some(Event::NoBite)
                } else {
                    self.step = Step::AfterBite;
                    Some(Event::Bite)
                }
            }
            // Fishing7 (+3 over the press window and the rounds) and the frame it takes to get to Fishing10.
            Step::AfterBite => {
                self.step = Step::HookText;
                None
            }
            Step::HookText => {
                self.step = Step::HookWait;
                Some(Event::OnHook)
            }
            // Fishing11: the line waits for a press, then one more frame, then the encounter.
            Step::HookWait => {
                if press {
                    self.step = Step::HookGo;
                }
                None
            }
            Step::HookGo => {
                self.step = Step::Over;
                Some(Event::Encounter)
            }
            Step::NibbleWait => {
                if press {
                    self.step = Step::Over;
                    return Some(Event::Done);
                }
                None
            }
            Step::Over => None,
        }
    }
}

/// Whether the map's fishing table has a group for the rod (a table without it can never bite: no bite, never a panic).
pub fn has_group(table: &FishingGroup, rod: Rod) -> bool {
    table.rods.get(rod.key()).is_some_and(|r| !r.slots.is_empty() && r.slots.iter().all(|&i| i < table.slots.len()))
}

/// ChooseWildMonIndex_Fishing and GenerateFishingEncounter: the slot among the rod's own by the chances of the file's fields
/// (Random() % 100 against the rod's running totals), and the level by ChooseWildMonLevel. None where the table has no group
/// for the rod.
pub fn catch_of(table: &FishingGroup, rod: Rod, random: &mut dyn FnMut() -> u16) -> Option<(String, u8)> {
    catch_with(table, rod, None, false, random)
}

/// `catch_of` with the map's Hoenn visitors for the rod (visitors.rs, SV-11): one draw in five (one in twenty for a lone rare kind) is a
/// visitor's, at the level of the slot the draw fell on. With none the draws are FireRed's exactly. `both` is PX-1's shared table (both versions'
/// Pokemon, `Rules::beyond_kanto`): a slot that holds another kind in LeafGreen draws either, half each, at that kind's own levels.
pub fn catch_with(table: &FishingGroup, rod: Rod, visitors: Option<&'static [crate::visitors::Kind]>, both: bool, random: &mut dyn FnMut() -> u16) -> Option<(String, u8)> {
    if !has_group(table, rod) {
        return None;
    }
    let r = &table.rods[rod.key()];
    let roll = u32::from(random()) % 100;
    let mut total = 0;
    let mut pick = *r.slots.last().unwrap_or(&0);
    for (&slot, &chance) in r.slots.iter().zip(&r.chances) {
        total += u32::from(chance);
        if roll < total {
            pick = slot;
            break;
        }
    }
    let slot = &table.slots[pick];
    let (species, level) = slot.draw(both, &mut || u32::from(random()));
    let visit = visitors.filter(|kinds| !kinds.is_empty()).and_then(|kinds| {
        (u32::from(random()) % crate::visitors::one_in(kinds) == 0).then(|| crate::visitors::pick(kinds, || u32::from(random())))
    });
    Some((visit.map_or(species, str::to_string), level))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encounter::Data;

    fn world() -> World {
        World::load(&crate::game_data("world.json")).expect("world.json")
    }

    /// A game frame loop for one cast: the events with the frame each came on.
    fn cast(rod: Rod, has_table: bool, seed: u32, press_at: impl Fn(u32) -> bool) -> Vec<(u32, Event)> {
        let mut rng = crate::core::Rng { state: seed, calls: 0 };
        let mut random = || rng.next16();
        let mut run = Run::new(rod);
        let mut events = Vec::new();
        for f in 0..2000 {
            if let Some(e) = run.frame(&mut random, has_table, press_at(f)) {
                events.push((f, e));
            }
            if run.finished() {
                break;
            }
        }
        events
    }

    /// The whole path a player takes with the OLD ROD at Viridian City's pond: facing the water it is cast (and facing the
    /// land it is refused), the dots come at FireRed's pace, a bite is followed by the line and, after a press, by the
    /// battle drawn from that map's old-rod slots at the file's chances; no bite is "Not even a nibble...".
    #[test]
    fn the_old_rod_at_viridian_city_s_pond_is_firered_s_cast() {
        let world = world();
        let (map, at, water, land) = ("viridian", Cell(10, 27), Cell(1, 0), Cell(-1, 0));
        assert!(can_fish(&world, map, at, water, 3), "facing the pond");
        assert!(!can_fish(&world, map, at, land, 3), "facing land is FireRed's refusal");
        assert!(!can_fish(&world, map, at, water, 0), "not standing at height 3");
        let enc = Data::source();
        let key = table_key(&world, map);
        assert_eq!(key, "viridian_city");
        let table = enc.encounters[&key].fishing.as_ref().expect("Viridian City has a fishing table");
        // Many casts: the bite comes about half the time, the line is dismissed by a press, the kind is one of the old rod's.
        let old = &table.rods["old_rod"].slots;
        let (mut bites, mut nibbles) = (0, 0);
        for seed in 1..400u32 {
            let events = cast(Rod::Old, true, seed, |f| f > 400);
            let kinds: Vec<Event> = events.iter().map(|(_, e)| *e).filter(|e| !matches!(e, Event::Dot(_))).collect();
            let dots = events.iter().filter(|(_, e)| matches!(e, Event::Dot(_))).count() as u32;
            assert!((4..=10).contains(&dots), "seed {seed}: {dots} dots");
            // The box opens after the 60 frames of the wait, the dots follow 20 frames apart.
            let opened = events.iter().find(|(_, e)| *e == Event::BoxOpen).unwrap().0;
            assert_eq!(opened, CAST_FRAMES + 1, "the box opens just after the one second");
            let dot_frames: Vec<u32> = events.iter().filter(|(_, e)| matches!(e, Event::Dot(_))).map(|(f, _)| *f).collect();
            assert!(dot_frames.windows(2).all(|w| w[1] - w[0] == DOT_FRAMES), "{dot_frames:?}");
            match kinds.as_slice() {
                [Event::Cast, Event::BoxOpen, Event::Bite, Event::OnHook, Event::Encounter] => {
                    bites += 1;
                    let mut rng = crate::core::Rng { state: seed ^ 0x5555, calls: 0 };
                    let (species, level) = catch_of(table, Rod::Old, &mut || rng.next16()).unwrap();
                    let slot = old.iter().map(|&i| &table.slots[i]).find(|s| s.species == species).expect("a slot of the old rod");
                    assert!((slot.min_level..=slot.max_level).contains(&level));
                }
                [Event::Cast, Event::BoxOpen, Event::NoBite, Event::Done] => nibbles += 1,
                other => panic!("seed {seed}: {other:?}"),
            }
        }
        assert!(bites > 120 && nibbles > 120, "one time in two: {bites} bites, {nibbles} without");
        // A map with no fishing table never bites.
        for seed in 1..50u32 {
            let kinds: Vec<Event> = cast(Rod::Old, false, seed, |f| f > 400).iter().map(|(_, e)| *e).filter(|e| !matches!(e, Event::Dot(_))).collect();
            assert_eq!(kinds, vec![Event::Cast, Event::BoxOpen, Event::NoBite, Event::Done]);
        }
        // The line waits for a press: with none it stays up (no press window, no "It got away").
        let events = cast(Rod::Old, true, 3, |_| false);
        assert!(events.iter().all(|(_, e)| *e != Event::Encounter && *e != Event::Done));
        // The rods draw among their own slots by the file's chances (old 70/30, good 60/20/20, super 40/40/15/4/1).
        let mut rng = crate::core::Rng { state: 9, calls: 0 };
        let mut seen = std::collections::HashMap::new();
        for _ in 0..20_000 {
            let (s, _) = catch_of(table, Rod::Super, &mut || rng.next16()).unwrap();
            *seen.entry(s).or_insert(0u32) += 1;
        }
        let share = |name: &str| f64::from(*seen.get(name).unwrap_or(&0)) / 200.;
        let (first, last) = (&table.slots[table.rods["super_rod"].slots[0]].species, &table.slots[*table.rods["super_rod"].slots.last().unwrap()].species);
        assert!(first != last && (share(first) - 40.).abs() < 5., "{first} {}", share(first));
        // A table without the rod's group is no bite, never a panic.
        let mut bare = table.clone();
        bare.rods.remove("super_rod");
        assert!(!has_group(&bare, Rod::Super) && catch_of(&bare, Rod::Super, &mut || 1).is_none() && has_group(&bare, Rod::Old));
        // The rod's name in the data is the rod (the import writes the secondary id as a name).
        let core = crate::core::Data::source();
        let rods: Vec<Option<Rod>> = ["ITEM_OLD_ROD", "ITEM_GOOD_ROD", "ITEM_SUPER_ROD", "ITEM_POTION"].iter().map(|n| Rod::of_item(&core, core.ids[*n])).collect();
        assert_eq!(rods, vec![Some(Rod::Old), Some(Rod::Good), Some(Rod::Super), None]);
    }
}
