//! Wild Pokémon that roam the grass and cave floors (BL-2866). Rules only, no Bevy: which Pokémon
//! appear, where, how many, how they move, and when one touches the player. The game turns the
//! events into models (or markers) and battles. Design: firered-build/design/BL-2866-roaming-wild-
//! pokemon.md (version 2). Nothing here is saved, and the game's saved RNG is never touched: a battle
//! started by a `Contact` uses it exactly as a step encounter does.
use crate::encounter::WildGroup;
use crate::{Cell, Map};
use std::collections::{HashMap, HashSet};

/// FireRed's land slot odds (wild_encounter.c ChooseWildMonIndex_Land): 20/20/10/10/10/10/5/5/4/4/1/1.
const SLOT_ENDS: [u32; 12] = [20, 40, 50, 60, 70, 80, 85, 90, 94, 98, 99, 100];

/// Let's Go's own spawn numbers for one map (D-513): how many wild Pokemon it lets out at once and the most seconds one
/// stays. Read from `assets/letsgo/spawns.json`, which Setup's Let's Go import writes on the player's PC
/// (tools/letsgo/import_letsgo_spawns.py); a map without a rule keeps the numbers below.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpawnRule {
    pub max_out: usize,
    pub stay_secs: f32,
}

#[derive(serde::Deserialize)]
struct RuleRow {
    max_out: usize,
    stay_secs: f32,
}

#[derive(serde::Deserialize)]
struct RuleFile {
    maps: HashMap<String, RuleRow>,
}

/// The rules of every map that has one.
#[derive(Clone, Debug, Default)]
pub struct SpawnRules(HashMap<String, SpawnRule>);

impl SpawnRules {
    /// Reads the importer's file. A row with a count or a stay of zero is no rule (nothing divides by it).
    pub fn parse(text: &str) -> Result<Self, String> {
        let file: RuleFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let rows = file.maps.into_iter().filter(|(_, r)| r.max_out > 0 && r.stay_secs >= 1.0);
        Ok(Self(rows.map(|(m, r)| (m, SpawnRule { max_out: r.max_out, stay_secs: r.stay_secs })).collect()))
    }

    /// The rules of the assets folder (`letsgo/spawns.json` in it); none when the file is missing or unreadable.
    pub fn load(assets: &std::path::Path) -> Self {
        std::fs::read_to_string(assets.join("letsgo").join("spawns.json")).ok().and_then(|t| Self::parse(&t).ok()).unwrap_or_default()
    }

    pub fn get(&self, map: &str) -> Option<SpawnRule> {
        self.0.get(map).copied()
    }
}

/// Tiles around the player in which roaming Pokémon live (Chebyshev distance).
pub const ACTIVE_RADIUS: i32 = 12;
/// Never more than this many out around the player, whatever the grass (BL-3220; 10 until D-460).
pub const MAX_OUT: usize = 16;
/// One Pokemon per 8 tiles of grass at FireRed's land encounter rate 21 (Routes 1, 2, 3, 4, 22); a rarer
/// map (Viridian Forest, 14) needs more grass for one. Kept as a ratio: cells for one = BASE_CELLS * BASE_RATE / rate
/// (D-460 WG-1; it was 12 under D-436).
pub const BASE_CELLS: usize = 8;
pub const BASE_RATE: usize = 21;
/// Grass of this many cells or more holds at least two; any grass holds at least one; never more than one for every
/// [`CELLS_PER_MAX`] cells (a small patch is not a crowd).
pub const MIN_PATCH: usize = 6;
pub const CELLS_PER_MAX: usize = 3;
/// Spawn distance from the player, in tiles.
pub const SPAWN_MIN: i32 = 4;
pub const SPAWN_MAX: i32 = 10;
/// Where grass has no cell 4 or more tiles from the player (the player stands in the middle of a small patch), one may
/// grow nearer, down to this many tiles (never on the player's own cell or the cells beside it, so none appears
/// where the player looks straight at it): the far side of a small patch. D-460: the count must be reachable wherever
/// the player stands.
pub const SPAWN_NEAR: i32 = 2;
/// How far round a step the way is looked at when a Pokemon steps onto plain ground (see `closes_way`).
const WAY_WINDOW: i32 = 4;
/// Minimum distance between two roaming Pokémon at spawn (4 until D-460: one for every 8 cells does not fit it).
pub const SPACING: i32 = 2;
/// Beyond this distance a roaming Pokémon leaves.
pub const FAR: i32 = 16;
/// Seconds: growing out of the grass, shrinking back, turning to notice the player.
pub const EMERGE: f32 = 0.35;
pub const LEAVE: f32 = 0.35;
pub const NOTICE: f32 = 0.4;
/// Tiles: noticing the player, touching the player (drawn positions).
pub const NOTICE_RANGE: f32 = 3.0;
pub const TOUCH: f32 = 0.5;
/// After a battle: no touch for GRACE s, and no spawn within NO_SPAWN_TILES of that spot for NO_SPAWN_SECS s.
pub const GRACE: f32 = 2.0;
pub const NO_SPAWN_TILES: i32 = 4;
pub const NO_SPAWN_SECS: f32 = 3.0;
/// Seconds a roaming Pokémon stays: between these two.
pub const LIFETIME: (f32, f32) = (40.0, 70.0);
/// Seconds of idling between steps.
pub const PAUSE: (f32, f32) = (0.5, 2.5);
/// A step onto plain ground beside the grass is taken one time in this many (BL-3216; this design's own number:
/// Let's Go's wandering table has no field names in the project's files).
pub const OUT_ODDS: u32 = 3;
/// Never more than this many steps from the patch a Pokemon came from.
pub const OUT_REACH: u8 = 3;
/// At most this many pauses outside the grass, the walk back included, unless it has noticed the player.
pub const OUT_PAUSES: u8 = 5;

/// RM-5: the player's legendary roamer among the wild Pokemon of its map. Each spawn draw on that map is the roamer 1 time in this many
/// (FireRed's 1 in 4, F-75; one is out at a time: there is one roamer). It runs from the player once the player is within
/// [`LEGEND_FLEE_RANGE`] tiles, at [`LEGEND_SPEED`] tiles a second, and touching it starts its battle.
pub const LEGEND_ODDS: u32 = 4;
pub const LEGEND_SPEED: f32 = 2.5;
pub const LEGEND_FLEE_RANGE: i32 = 6;
/// Seconds it idles between steps while it runs (a short breath, not a pause).
pub const LEGEND_PAUSE: (f32, f32) = (0.05, 0.25);

/// A small private generator (xorshift32) for spawning and wandering.
#[derive(Clone, Copy, Debug, PartialEq)]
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

/// Kind and level from a land table with the original slot odds and level rule. The table is never
/// filtered, so rarities stay FireRed's.
/// `both` is PX-1's shared table (both versions' Pokemon, `Rules::beyond_kanto`): a slot that holds another kind in LeafGreen gives either, half each.
pub fn draw(land: &WildGroup, rng: &mut Rng, both: bool) -> Option<(String, u8)> {
    if land.slots.len() != 12 {
        return None;
    }
    let slot = &land.slots[slot_index(rng.next())];
    let mut r = || rng.next();
    Some(slot.draw(both, &mut r))
}

/// Ground roaming Pokémon use: walkable tiles marked for land encounters (tall grass outdoors, the
/// marked floor in caves).
pub fn eligible(map: &Map, c: Cell) -> bool {
    map.walkable(c) && map.encounter_type(c) == 1
}

/// A map can have roaming Pokémon: a 12-slot land table whose every kind can start a battle, and not
/// a Pokémon Tower floor or the Safari Zone (their battles are not ported).
/// `battle_ready(kind, min_level, max_level)` says a wild battle with that kind can start at every
/// level in the range (the game passes [`battle_ready`]).
pub fn roamable(map_id: &str, table: Option<&WildGroup>, battle_ready: impl Fn(&str, u8, u8) -> bool) -> bool {
    roamable_with(map_id, table, false, battle_ready)
}

/// `roamable` for a game that takes both versions' Pokemon (PX-1, `both`): the LeafGreen kinds of the table must be ready to battle too.
pub fn roamable_with(map_id: &str, table: Option<&WildGroup>, both: bool, battle_ready: impl Fn(&str, u8, u8) -> bool) -> bool {
    !map_id.starts_with("pokemon_tower")
        && !map_id.starts_with("safari_zone")
        && table.is_some_and(|t| {
            t.slots.len() == 12
                && t.slots.iter().all(|s| {
                    battle_ready(&s.species, s.min_level, s.max_level)
                        && s.lg.as_ref().filter(|_| both).is_none_or(|l| battle_ready(&l.species, l.min_level, l.max_level))
                })
        })
}

/// A wild battle with `kind` can start at every level from `min_level` to `max_level`: the battle
/// data has the kind, and at each level it knows at least one open move (its last four open level-up moves,
/// as encounter::create_land_mon gives it; E-1c).
pub fn battle_ready(core: &crate::core::Data, battle: &crate::battle::Data, kind: &str, min_level: u8, max_level: u8) -> bool {
    let Some(kind_data) = battle.species.iter().find(|s| s.name.eq_ignore_ascii_case(kind)) else { return false };
    // E-1d (D-370): every battle is the engine's, so a kind battles only with both its abilities built whole.
    if !kind_data.abilities.iter().all(|&a| crate::engine::ability_whole(a)) {
        return false;
    }
    // E-1c (D-362, D-364 point 6): a move is open when the engine claims it under the battle's rules; a wild Pokemon
    // knows the last four OPEN moves of its level-up list (encounter::owe_unclaimed_moves), so it is ready at a level
    // where at least one is open (never STRUGGLE alone).
    let open = |m: u16| {
        core.ids.iter().any(|(name, &v)| {
            v == m && name.starts_with("MOVE_")
                && crate::engine::active().is_some_and(|all| crate::engine::claims(all, name, battle.modern_numbers))
        })
    };
    let Ok(species) = core.id(&format!("SPECIES_{}", kind.to_ascii_uppercase())) else { return false };
    (min_level..=max_level).all(|level| core.initial_moves_where(species, level, open).iter().any(|&m| m != 0))
}

/// Seconds between new roaming Pokémon: 3 s at FireRed rate 21, slower for rarer areas, clamped to
/// 2-12 s, then scaled by the step path's modifiers (`factor` < 1 means more encounters).
pub fn refill_interval(rate: u8, factor: f32) -> f32 {
    (3.0 * 21.0 / f32::from(rate.max(1))).clamp(2.0, 12.0) * factor
}

/// Whole Pokemon that `cells` tiles of grass hold at the map's land encounter rate: cells / (8 * 21 / rate),
/// worked as cells * rate / 252 so nothing rounds before the division.
fn per_grass(cells: usize, rate: u8) -> usize {
    cells * usize::from(rate.max(1)) / (BASE_CELLS * BASE_RATE)
}

/// How many `cells` tiles of grass hold: 1 per (8 * 21 / rate) tiles, at least 2 from [`MIN_PATCH`] cells and at
/// least 1 in any grass, never more than 1 for every [`CELLS_PER_MAX`] cells (but 1 in a patch smaller than that).
fn held(cells: usize, rate: u8) -> usize {
    if cells == 0 {
        return 0;
    }
    let least = if cells >= MIN_PATCH { 2 } else { 1 };
    per_grass(cells, rate).max(least).min((cells / CELLS_PER_MAX).max(1))
}

/// How many one patch of eligible ground holds (D-460).
pub fn patch_budget(size: usize, rate: u8) -> usize {
    patch_budget_with(size, rate, None)
}

/// `cells` tiles of grass under Let's Go's count: as many as the map's count, never more than one for every
/// [`CELLS_PER_MAX`] cells (and one in any grass).
fn held_by(cells: usize, rule: SpawnRule) -> usize {
    if cells == 0 {
        return 0;
    }
    (cells / CELLS_PER_MAX).max(1).min(rule.max_out)
}

/// [`patch_budget`] where the map may have Let's Go's numbers.
pub fn patch_budget_with(size: usize, rate: u8, rule: Option<SpawnRule>) -> usize {
    rule.map_or_else(|| held(size, rate), |r| held_by(size, r))
}

/// How many wild Pokemon are out around the player: `patches` gives each patch's whole size and how many of its
/// cells lie within the active area. The cells within the area are summed and held as one patch's are ([`held`]),
/// never above [`MAX_OUT`].
pub fn area_budget(patches: impl IntoIterator<Item = (usize, usize)>, rate: u8) -> usize {
    area_budget_with(patches, rate, None)
}

/// [`area_budget`] where the map may have Let's Go's numbers: its count replaces [`MAX_OUT`] and the grass's own
/// share of it (D-513).
pub fn area_budget_with(patches: impl IntoIterator<Item = (usize, usize)>, rate: u8, rule: Option<SpawnRule>) -> usize {
    let cells: usize = patches.into_iter().map(|(_, within)| within).sum();
    rule.map_or_else(|| held(cells, rate).min(MAX_OUT), |r| held_by(cells, r))
}

fn chebyshev(a: Cell, b: Cell) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

/// A cell a wild Pokemon may grow on: not within 2 cells of the map's edge or of a warp (a Pokemon never appears
/// there). Grass that can never hold one does not count toward the budget (D-460: not counted, so the number out
/// follows the grass that can really hold them).
pub fn can_hold(map: &Map, c: Cell) -> bool {
    let (w, h) = (map.width() as i32, map.height() as i32);
    !(c.0 < 2 || c.1 < 2 || c.0 >= w - 2 || c.1 >= h - 2) && !map.warps.iter().any(|wp| chebyshev(wp.at, c) <= 2)
}

/// A patch with no cell [`can_hold`] (a narrow strip along the map's edge, or beside a door) still gets the cells at least one tile from the
/// edge and from a warp: Let's Go lets Pokemon out of every grass patch, so no grass is left with none (the owner's "super low encounter rate").
fn can_hold_relaxed(map: &Map, c: Cell) -> bool {
    let (w, h) = (map.width() as i32, map.height() as i32);
    !(c.0 < 1 || c.1 < 1 || c.0 >= w - 1 || c.1 >= h - 1) && !map.warps.iter().any(|wp| chebyshev(wp.at, c) <= 1)
}

/// Eligible ground split into patches (4-connected), cached per map.
#[derive(Clone, Debug, Default)]
pub struct Grounds {
    pub patch_of: HashMap<Cell, usize>,
    /// Each patch's cells that can hold a Pokemon ([`can_hold`]).
    pub sizes: Vec<usize>,
    pub holds: HashSet<Cell>,
}

pub fn grounds(map: &Map) -> Grounds {
    let mut g = Grounds::default();
    for y in 0..map.height() as i32 {
        for x in 0..map.width() as i32 {
            let start = Cell(x, y);
            if g.patch_of.contains_key(&start) || !eligible(map, start) {
                continue;
            }
            let id = g.sizes.len();
            let mut stack = vec![start];
            let mut size = 0;
            let mut cells = Vec::new();
            g.patch_of.insert(start, id);
            while let Some(c) = stack.pop() {
                cells.push(c);
                if can_hold(map, c) {
                    size += 1;
                    g.holds.insert(c);
                }
                for d in [Cell(1, 0), Cell(-1, 0), Cell(0, 1), Cell(0, -1)] {
                    let n = c.offset(d);
                    if !g.patch_of.contains_key(&n) && eligible(map, n) {
                        g.patch_of.insert(n, id);
                        stack.push(n);
                    }
                }
            }
            if size == 0 {
                for c in cells.into_iter().filter(|&c| can_hold_relaxed(map, c)) {
                    size += 1;
                    g.holds.insert(c);
                }
            }
            g.sizes.push(size);
        }
    }
    g
}

/// How a kind gets around, from the model importer (design 3.4, BL-2913 hook).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Movement {
    /// Has a walking clip: walks tile to tile at this many tiles per second.
    Walk(f32),
    /// No walking clip: moves tile to tile on its idle animation with a small hop.
    Hop(f32),
    /// Does not move: sits and turns.
    Static,
}

impl Movement {
    fn speed(self) -> Option<f32> {
        match self {
            Self::Walk(v) | Self::Hop(v) => Some(v),
            Self::Static => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Growing out of the grass; cannot be touched yet.
    Emerging,
    /// Standing (idle) before the next step.
    Pause,
    /// Walking to the next tile.
    Wander,
    /// Turned to face the player who came close.
    Notice,
    /// Shrinking into the grass; removed at the end.
    Leaving,
}

#[derive(Clone, Debug)]
pub struct Roamer {
    pub id: u32,
    pub species: String,
    pub level: u8,
    /// The tile it is walking from and the tile it stands on or walks to; `progress` 0..1 between them.
    pub from: Cell,
    pub cell: Cell,
    pub progress: f32,
    pub facing: Cell,
    pub phase: Phase,
    timer: f32,
    age: f32,
    lifetime: f32,
    /// How it gets around.
    pub movement: Movement,
    noticed: bool,
    /// The patch it came from (set at its first step when it was placed): its count and its reach are that patch's.
    home: Option<usize>,
    /// Pauses spent in a row outside the grass.
    away: u8,
    /// RM-5: this is the player's legendary roamer (its battle is the roamer's, battle.rs `roamer`), not one of the map's wild kinds.
    pub legend: bool,
}

impl Roamer {
    /// Where it is drawn, in tiles.
    pub fn pos(&self) -> [f32; 2] {
        let t = self.progress.clamp(0., 1.);
        [
            self.from.0 as f32 + (self.cell.0 - self.from.0) as f32 * t,
            self.from.1 as f32 + (self.cell.1 - self.from.1) as f32 * t,
        ]
    }
    /// 0..1 growth while emerging or leaving, 1 otherwise.
    pub fn scale(&self) -> f32 {
        match self.phase {
            Phase::Emerging => (self.timer / EMERGE).clamp(0., 1.),
            Phase::Leaving => (1. - self.timer / LEAVE).clamp(0., 1.),
            _ => 1.,
        }
    }
    pub fn moving(&self) -> bool {
        self.phase == Phase::Wander
    }
    fn touchable(&self) -> bool {
        !matches!(self.phase, Phase::Emerging | Phase::Leaving)
    }
}

/// What the game knows this tick.
pub struct RoamCtx<'a> {
    pub map_id: &'a str,
    pub map: &'a Map,
    pub table: Option<&'a WildGroup>,
    /// `roamable(...)` for this map (the game checks the battle data).
    pub roamable: bool,
    /// PX-1: both versions' Pokemon (`Rules::beyond_kanto`): a spawn draws the LeafGreen kind of a slot half the time.
    pub both: bool,
    /// The setting is on (roaming, and wild Pokémon at all).
    pub enabled: bool,
    /// Dialogue, menus or scripts: nothing moves or touches.
    pub frozen: bool,
    /// A battle runs beside them: the Pokemon that are out go on living as in the field (they pause, notice, walk and leave in their time),
    /// but none touches the player, none appears, the one whose battle it is stands where it stood, and `blocked` holds the cells the battle stands on.
    pub battle: bool,
    /// The player's drawn position and tile.
    pub player_pos: [f32; 2],
    pub player_cell: Cell,
    /// A party Pokémon that can fight exists.
    pub can_battle: bool,
    /// The lead Pokémon's level while Repel is active.
    pub repel_lead_level: Option<u8>,
    /// The step path's rate modifiers as a factor on the refill interval (1.0 = none).
    pub rate_factor: f32,
    /// Let's Go's own numbers for this map, where it has them (D-513).
    pub spawn: Option<SpawnRule>,
    /// How a kind gets around (walk / hop at a speed, or static).
    pub movement_of: &'a dyn Fn(&str) -> Movement,
    /// Tiles taken by moving NPCs (the static ones are already not walkable).
    pub blocked: &'a dyn Fn(Cell) -> bool,
    /// Whether roaming Pokémon `id` can be shown yet (its model has loaded); it stays in the
    /// Emerging phase until then, so nothing pops in (design 3.6).
    pub ready: &'a dyn Fn(u32) -> bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoamEvent {
    Spawned(u32),
    Left(u32),
    /// The player and this Pokémon touched: start its battle, then call `battle_finished`.
    Contact(u32),
}

#[derive(Clone, Debug)]
pub struct RoamState {
    pub roamers: Vec<Roamer>,
    next_id: u32,
    /// The spawn clocks (the refill, the quiet after a battle and the spot nothing spawns near), read by the hand-over's test.
    pub refill: f32,
    pub grace: f32,
    pub no_spawn: Option<(Cell, f32)>,
    contact: Option<u32>,
    rng: Rng,
    map: String,
    grounds: Grounds,
    filled: HashSet<usize>,
    /// RM-5: the player's roamer on this map, as (kind, level) while it is here and active; the game sets it every tick from the save
    /// (`State::roamers`). While it is Some a spawn draw is the roamer 1 time in [`LEGEND_ODDS`], once at a time.
    pub legend: Option<(String, u8)>,
}

impl RoamState {
    pub fn new(seed: u32) -> Self {
        Self {
            roamers: Vec::new(),
            next_id: 1,
            refill: 0.,
            grace: 0.,
            no_spawn: None,
            contact: None,
            rng: Rng::new(seed),
            map: String::new(),
            grounds: Grounds::default(),
            filled: HashSet::new(),
            legend: None,
        }
    }

    /// Every roaming Pokemon on the map now (read only: the story smoke walks to one, as a player does).
    pub fn all(&self) -> &[Roamer] {
        &self.roamers
    }
    /// `c` is a legal place for `r` to stand: grass, or plain ground at most [`OUT_REACH`] steps from a cell of the
    /// patch it came from, on that cell's elevation (BL-3216). The tests and the hidden run check it on real maps.
    pub fn outside_ok(&self, map: &Map, r: &Roamer, c: Cell) -> bool {
        if eligible(map, c) {
            return true;
        }
        let Some(h) = r.home else { return false };
        let reach = i32::from(OUT_REACH);
        plain_ground(map, c)
            && (-reach..=reach).any(|dx| {
                (-reach..=reach).any(|dy| {
                    let p = Cell(c.0 + dx, c.1 + dy);
                    dx.abs() + dy.abs() <= reach && self.grounds.patch_of.get(&p) == Some(&h) && map.elevation(p) == map.elevation(c)
                })
            })
    }
    pub fn get(&self, id: u32) -> Option<&Roamer> {
        self.roamers.iter().find(|r| r.id == id)
    }

    /// The battle with roaming Pokémon `id` is over (any result): it is gone, nothing touches for
    /// GRACE s and nothing spawns near that spot for a while.
    pub fn battle_finished(&mut self, id: u32) {
        if let Some(i) = self.roamers.iter().position(|r| r.id == id) {
            let r = self.roamers.remove(i);
            self.no_spawn = Some((r.cell, NO_SPAWN_SECS));
        }
        self.grace = GRACE;
        self.contact = None;
    }

    /// Advance by `dt` seconds of game time (the game calls this on its ticks).
    pub fn tick(&mut self, dt: f32, ctx: &RoamCtx) -> Vec<RoamEvent> {
        let mut events = Vec::new();
        if self.map != ctx.map_id {
            events.extend(self.roamers.drain(..).map(|r| RoamEvent::Left(r.id)));
            self.map = ctx.map_id.to_string();
            self.grounds = grounds(ctx.map);
            self.filled.clear();
            self.refill = 0.;
            self.no_spawn = None;
            self.contact = None;
        }
        if !ctx.enabled || !ctx.roamable {
            events.extend(self.roamers.drain(..).map(|r| RoamEvent::Left(r.id)));
            return events;
        }
        if ctx.frozen {
            return events;
        }
        if ctx.battle {
            self.move_roamers(dt, ctx, &mut events);
            return events;
        }
        self.grace = (self.grace - dt).max(0.);
        if let Some((_, t)) = &mut self.no_spawn {
            *t -= dt;
            if *t <= 0. {
                self.no_spawn = None;
            }
        }
        self.move_roamers(dt, ctx, &mut events);
        if self.contact.is_none() && self.grace <= 0. {
            let touched = self.roamers.iter().find(|r| {
                r.touchable() && (r.pos()[0] - ctx.player_pos[0]).hypot(r.pos()[1] - ctx.player_pos[1]) < TOUCH
            });
            if let Some(r) = touched {
                self.contact = Some(r.id);
                events.push(RoamEvent::Contact(r.id));
            }
        }
        if ctx.can_battle && ctx.table.is_some() {
            self.first_fill(ctx, &mut events);
            self.refill -= dt;
            if self.refill <= 0. {
                if ctx.spawn.is_some() && self.in_active_area(ctx) >= self.budget(ctx) && self.empty_patches(ctx).is_empty() && self.retire_oldest(ctx) {
                    // Let's Go keeps its count by sending the oldest away when it spawns another: the new one
                    // follows as the old one has left.
                    self.refill = LEAVE + 0.05;
                } else {
                    self.refill = match ctx.spawn {
                        Some(r) => (r.stay_secs / r.max_out as f32).max(1.) * ctx.rate_factor,
                        None => refill_interval(Self::rate(ctx), ctx.rate_factor),
                    };
                    self.spawn(ctx, None, &mut events);
                }
            }
        }
        events
    }

    /// The oldest roaming Pokemon in the active area that is neither coming nor going nor touched starts to leave.
    fn retire_oldest(&mut self, ctx: &RoamCtx) -> bool {
        let contact = self.contact;
        // One that is not the only one out of its patch goes first: a patch keeps its one while another has two.
        let alone: Vec<bool> = self.roamers.iter().map(|r| self.in_patch(r.home.or_else(|| self.grounds.patch_of.get(&r.cell).copied()).unwrap_or(usize::MAX)) <= 1).collect();
        let pick = |spare: bool, roamers: &[Roamer]| -> Option<usize> {
            roamers
                .iter()
                .enumerate()
                .filter(|(i, r)| {
                    chebyshev(r.cell, ctx.player_cell) <= ACTIVE_RADIUS
                        && !matches!(r.phase, Phase::Leaving | Phase::Emerging)
                        && contact != Some(r.id)
                        && (!spare || !alone[*i])
                })
                .max_by(|a, b| a.1.age.total_cmp(&b.1.age))
                .map(|(i, _)| i)
        };
        let oldest = pick(true, &self.roamers).or_else(|| pick(false, &self.roamers));
        match oldest {
            Some(i) => {
                let r = &mut self.roamers[i];
                r.phase = Phase::Leaving;
                r.timer = 0.;
                true
            }
            None => false,
        }
    }

    /// The seconds to idle before the next step: the map's wild kinds' [`PAUSE`], the roamer's short breath.
    fn pause_for(&mut self, legend: bool) -> f32 {
        let (lo, hi) = if legend { LEGEND_PAUSE } else { PAUSE };
        self.rng.range(lo, hi)
    }

    fn occupied(&self, c: Cell, except: u32) -> bool {
        self.roamers.iter().any(|r| r.id != except && (r.cell == c || r.from == c))
    }

    fn move_roamers(&mut self, dt: f32, ctx: &RoamCtx, events: &mut Vec<RoamEvent>) {
        let mut gone = Vec::new();
        for i in 0..self.roamers.len() {
            let id = self.roamers[i].id;
            // The one whose battle runs stands where it stood (it is not drawn: the battle's own model is).
            if ctx.battle && self.contact == Some(id) {
                continue;
            }
            let mut r = self.roamers[i].clone();
            if ctx.battle && r.phase == Phase::Wander && (ctx.blocked)(r.cell) {
                // A step into a cell the battle stands on, begun before it: it turns back where it is, or, when it came from such a cell too, stands.
                if (ctx.blocked)(r.from) {
                    continue;
                }
                std::mem::swap(&mut r.from, &mut r.cell);
                r.progress = 1. - r.progress;
                r.facing = toward(r.from, r.cell);
            }
            r.age += dt;
            let repelled = ctx.repel_lead_level.is_some_and(|lead| r.level < lead);
            let far = chebyshev(r.cell, ctx.player_cell) > FAR;
            if r.phase != Phase::Leaving && (r.age >= r.lifetime || far || repelled) && self.contact != Some(id) {
                r.phase = Phase::Leaving;
                r.timer = 0.;
            }
            let player_dist = (r.pos()[0] - ctx.player_pos[0]).hypot(r.pos()[1] - ctx.player_pos[1]);
            if player_dist > NOTICE_RANGE + 1. {
                r.noticed = false;
            }
            match r.phase {
                Phase::Emerging => {
                    if (ctx.ready)(id) {
                        r.timer += dt;
                    }
                    if r.timer >= EMERGE {
                        r.phase = Phase::Pause;
                        r.timer = self.pause_for(r.legend);
                    }
                }
                Phase::Leaving => {
                    r.timer += dt;
                    if r.timer >= LEAVE {
                        gone.push(id);
                    }
                }
                Phase::Notice => {
                    r.timer -= dt;
                    if r.timer <= 0. {
                        r.phase = Phase::Pause;
                        r.timer = self.pause_for(r.legend);
                    }
                }
                Phase::Wander => {
                    r.progress += dt * r.movement.speed().unwrap_or(0.);
                    if r.progress >= 1. {
                        r.progress = 1.;
                        r.from = r.cell;
                        r.phase = Phase::Pause;
                        r.timer = self.pause_for(r.legend);
                    }
                }
                Phase::Pause => {
                    if !r.noticed && !r.legend && player_dist <= NOTICE_RANGE {
                        r.noticed = true;
                        r.phase = Phase::Notice;
                        r.timer = NOTICE;
                        r.facing = toward(r.cell, ctx.player_cell);
                    } else {
                        r.timer -= dt;
                        if r.timer <= 0. {
                            r.timer = self.pause_for(r.legend);
                            let (d, step) = self.pick_step(&mut r, ctx);
                            if let Some(next) = step {
                                r.from = r.cell;
                                r.cell = next;
                                r.progress = 0.;
                                r.phase = Phase::Wander;
                            }
                            r.facing = d;
                        }
                    }
                }
            }
            self.roamers[i] = r;
        }
        for id in gone {
            self.roamers.retain(|r| r.id != id);
            events.push(RoamEvent::Left(id));
        }
    }

    /// Whether `from` -> `to` is a step this Pokemon may take, whoever stands there aside: onto the grass of its own
    /// patch (as it always could), or, rarely chosen, onto plain ground beside it that does not plug a way (BL-3216).
    fn step_kind(&self, ctx: &RoamCtx, from: Cell, to: Cell, home: Option<usize>) -> StepKind {
        let map = ctx.map;
        if map.elevation(to) != map.elevation(from) || map.warps.iter().any(|w| w.at == to) {
            return StepKind::No;
        }
        if eligible(map, to) {
            return if home.is_none_or(|h| self.grounds.patch_of.get(&to) == Some(&h)) { StepKind::Grass } else { StepKind::No };
        }
        if home.is_some() && plain_ground(map, to) && keeps_way_open(map, from, to) { StepKind::Out } else { StepKind::No }
    }

    /// Whether this Pokemon stepping from `from` onto plain ground `to` would close a way: with every other wild
    /// Pokemon where it stands (and every person), the open sides of `to` no longer reach each other round it within
    /// [`WAY_WINDOW`] cells. One alone is kept off a one-cell way by `keeps_way_open`; two together could fill a way two
    /// cells wide, and this is what sees that.
    fn closes_way(&self, ctx: &RoamCtx, me: u32, from: Cell, to: Cell) -> bool {
        let map = ctx.map;
        let level = map.elevation(to);
        let open = |c: Cell| {
            c != to && (eligible(map, c) || plain_ground(map, c)) && map.elevation(c) == level && !(ctx.blocked)(c) && !self.occupied(c, me)
        };
        let sides: Vec<Cell> = DIRS.iter().map(|&d| to.offset(d)).filter(|&c| c == from || open(c)).collect();
        let Some(&first) = sides.first() else { return false };
        let mut seen = HashSet::from([first]);
        let mut stack = vec![first];
        while let Some(c) = stack.pop() {
            for d in DIRS {
                let n = c.offset(d);
                if chebyshev(n, to) <= WAY_WINDOW && !seen.contains(&n) && open(n) {
                    seen.insert(n);
                    stack.push(n);
                }
            }
        }
        sides.iter().any(|s| !seen.contains(s))
    }

    /// Steps from `c` back to the grass of `home`, within [`OUT_REACH`] (0 on the grass); None when too far.
    fn steps_home(&self, ctx: &RoamCtx, home: usize, c: Cell) -> Option<u8> {
        if self.grounds.patch_of.get(&c) == Some(&home) {
            return Some(0);
        }
        let mut frontier = vec![c];
        for depth in 1..=OUT_REACH {
            let mut next = Vec::new();
            for &x in &frontier {
                for d in DIRS {
                    let y = x.offset(d);
                    match self.step_kind(ctx, x, y, Some(home)) {
                        StepKind::Grass => return Some(depth),
                        StepKind::Out => next.push(y),
                        StepKind::No => {}
                    }
                }
            }
            frontier = next;
        }
        None
    }

    /// The direction a Pokemon turns to at the end of a pause and the cell it steps to, if any. On the grass:
    /// as before, and a step onto plain ground beside it is taken one time in [`OUT_ODDS`], within [`OUT_REACH`] of
    /// its patch. Outside: after [`OUT_PAUSES`] pauses (the walk back included) it goes back the shortest way,
    /// unless it has noticed the player.
    fn pick_step(&mut self, r: &mut Roamer, ctx: &RoamCtx) -> (Cell, Option<Cell>) {
        let first = DIRS[self.rng.next() as usize % 4];
        if r.movement.speed().is_none() {
            return (first, None);
        }
        let home = r.home.or_else(|| self.grounds.patch_of.get(&r.cell).copied());
        r.home = home;
        let id = r.id;
        // RM-5: the roamer runs from the player: of the steps onto its own patch's grass (or plain ground beside it, as the others may
        // take), the one that ends farthest from the player; where none gets it farther it stays, cornered.
        if r.legend && chebyshev(r.cell, ctx.player_cell) <= LEGEND_FLEE_RANGE {
            let far = |c: Cell| (c.0 - ctx.player_cell.0).pow(2) + (c.1 - ctx.player_cell.1).pow(2);
            let mut best: Option<(i32, Cell, Cell)> = None;
            for d in DIRS {
                let n = r.cell.offset(d);
                if (ctx.blocked)(n) || self.occupied(n, id) {
                    continue;
                }
                let kind = self.step_kind(ctx, r.cell, n, home);
                let allowed = match kind {
                    StepKind::Grass => true,
                    StepKind::Out => !self.closes_way(ctx, id, r.cell, n) && self.steps_home(ctx, home.unwrap_or_default(), n).is_some_and(|k| k >= 1),
                    StepKind::No => false,
                };
                if allowed && far(n) > far(r.cell) && best.is_none_or(|(b, ..)| far(n) > b) {
                    best = Some((far(n), d, n));
                }
            }
            return best.map_or((toward(ctx.player_cell, r.cell), None), |(_, d, n)| (d, Some(n)));
        }
        let free = |s: &Self, next: Cell| !(ctx.blocked)(next) && !s.occupied(next, id);
        let on_grass = home.is_none() || self.grounds.patch_of.get(&r.cell) == home.as_ref();
        let mut here = 0;
        if on_grass {
            r.away = 0;
        } else {
            r.away = r.away.saturating_add(1);
            let h = home.unwrap_or_default();
            here = self.steps_home(ctx, h, r.cell).unwrap_or(OUT_REACH + 1);
            if !r.noticed && r.away + here > OUT_PAUSES {
                // Back by the shortest way: the neighbour nearest the grass.
                let mut best: Option<(u8, Cell, Cell)> = None;
                for d in DIRS {
                    let n = r.cell.offset(d);
                    let left = match self.step_kind(ctx, r.cell, n, Some(h)) {
                        StepKind::Grass => 0,
                        StepKind::Out => self.steps_home(ctx, h, n).unwrap_or(u8::MAX),
                        StepKind::No => continue,
                    };
                    // Only a step that brings it closer; with none free it stays this pause.
                    if left < here && free(self, n) && best.is_none_or(|(b, ..)| left < b) {
                        best = Some((left, d, n));
                    }
                }
                return best.map_or((first, None), |(_, d, n)| (d, Some(n)));
            }
        }
        for attempt in 0..4 {
            let d = if attempt == 0 { first } else { DIRS[self.rng.next() as usize % 4] };
            let next = r.cell.offset(d);
            if !free(self, next) {
                return (d, None);
            }
            match self.step_kind(ctx, r.cell, next, home) {
                StepKind::No => return (d, None),
                StepKind::Grass => return (d, Some(next)),
                StepKind::Out => {
                    if self.closes_way(ctx, id, r.cell, next) {
                        return (d, None);
                    }
                    let h = home.unwrap_or_default();
                    let Some(there) = self.steps_home(ctx, h, next).filter(|&k| k >= 1) else { return (d, None) };
                    // Further out only while the pauses left still cover the walk back.
                    let room = r.noticed || there <= here || r.away + here + 1 <= OUT_PAUSES;
                    // A step toward its patch is always allowed; only a step along or further out is a 1 in [`OUT_ODDS`].
                    if there < here || (room && self.rng.next() % OUT_ODDS == 0) {
                        return (d, Some(next));
                    }
                }
            }
        }
        (first, None)
    }

    /// The land encounter rate of this map (21 when it has none).
    fn rate(ctx: &RoamCtx) -> u8 {
        ctx.table.map_or(BASE_RATE as u8, |t| t.rate)
    }

    /// Wild Pokemon wanted in the active area now: follows the grass within it and the map's rate.
    fn budget(&self, ctx: &RoamCtx) -> usize {
        let mut within = vec![0usize; self.grounds.sizes.len()];
        for (&c, &p) in &self.grounds.patch_of {
            if chebyshev(c, ctx.player_cell) <= ACTIVE_RADIUS && self.grounds.holds.contains(&c) {
                within[p] += 1;
            }
        }
        area_budget_with(self.grounds.sizes.iter().copied().zip(within), Self::rate(ctx), ctx.spawn)
    }

    fn in_active_area(&self, ctx: &RoamCtx) -> usize {
        self.roamers.iter().filter(|r| chebyshev(r.cell, ctx.player_cell) <= ACTIVE_RADIUS).count()
    }

    /// The patches with cells that can hold one within the active area and none out of them now.
    fn empty_patches(&self, ctx: &RoamCtx) -> HashSet<usize> {
        let mut patches: HashSet<usize> = HashSet::new();
        for (&c, &p) in &self.grounds.patch_of {
            if chebyshev(c, ctx.player_cell) <= ACTIVE_RADIUS && self.grounds.holds.contains(&c) {
                patches.insert(p);
            }
        }
        patches.retain(|&p| self.in_patch(p) == 0);
        patches
    }

    /// Wild Pokemon touch the player where the grass has roaming ones: grass of a patch that holds none (a map the game cannot roam, or
    /// ground that can never hold one) keeps FireRed's own step roll.
    pub fn covers(&self, map_id: &str, cell: Cell) -> bool {
        // Before the state has seen the map (its first tick) the answer is the old one: the grass is roamed.
        self.map != map_id || self.grounds.patch_of.get(&cell).is_none_or(|&p| self.grounds.sizes.get(p).is_some_and(|&n| n > 0))
    }

    fn in_patch(&self, patch: usize) -> usize {
        self.roamers.iter().filter(|r| r.home.or_else(|| self.grounds.patch_of.get(&r.cell).copied()) == Some(patch)).count()
    }

    /// On entering a map or when a patch first comes into the active area: half of the new budget at once
    /// (rounded up), spread over the patches that just came in, so the grass is not empty on arrival.
    fn first_fill(&mut self, ctx: &RoamCtx, events: &mut Vec<RoamEvent>) {
        let mut within: HashMap<usize, usize> = HashMap::new();
        for (&c, &p) in &self.grounds.patch_of {
            if chebyshev(c, ctx.player_cell) <= ACTIVE_RADIUS && self.grounds.holds.contains(&c) {
                *within.entry(p).or_default() += 1;
            }
        }
        let mut near: Vec<usize> = within.keys().copied().filter(|p| !self.filled.contains(p)).collect();
        if near.is_empty() {
            return;
        }
        near.sort_unstable();
        let rate = Self::rate(ctx);
        let new_cells = near.iter().map(|p| (self.grounds.sizes[*p], within[p]));
        // Let's Go fills the count; without its numbers half of it at once, as before.
        let whole = area_budget_with(new_cells, rate, ctx.spawn);
        let mut want = if ctx.spawn.is_some() { whole } else { whole.div_ceil(2) };
        for p in &near {
            self.filled.insert(*p);
        }
        let first_new = self.next_id;
        // One spawn per turn over the new patches, so a large patch cannot take everything.
        while want > 0 {
            let before = self.roamers.len();
            for &p in &near {
                if want > 0 {
                    self.spawn(ctx, Some(p), events);
                    want -= 1;
                }
            }
            if self.roamers.len() == before {
                break;
            }
        }
        // Let's Go's count builds up over time, one arrival after another: the ones that came at once leave one after
        // another too, a refill interval apart, not all at the end of one stay (a whole count gone together).
        if let Some(rule) = ctx.spawn {
            let interval = (rule.stay_secs / rule.max_out as f32).max(1.);
            for (k, r) in self.roamers.iter_mut().filter(|r| r.id >= first_new).enumerate() {
                r.age = (k as f32 * interval).min(rule.stay_secs * 0.9);
            }
        }
    }

    /// One spawn attempt (optionally inside one patch). Respects every budget and distance rule.
    fn spawn(&mut self, ctx: &RoamCtx, only_patch: Option<usize>, events: &mut Vec<RoamEvent>) {
        // Every patch of grass keeps at least one out (Let's Go lets Pokemon out of each area on its own): a patch with none out is served
        // first, and the map's count never keeps it empty (up to MAX_OUT in all).
        let empty = self.empty_patches(ctx);
        let in_area = self.in_active_area(ctx);
        let over = in_area >= self.budget(ctx);
        if over && (empty.is_empty() || in_area >= MAX_OUT || only_patch.is_some_and(|p| !empty.contains(&p))) {
            return;
        }
        let Some(table) = ctx.table else { return };
        let collect = |lo: i32, hi: i32, only_empty: bool| {
            let mut candidates = Vec::new();
            for (&c, &p) in &self.grounds.patch_of {
                if only_patch.is_some_and(|o| o != p) || (only_empty && !empty.contains(&p)) {
                    continue;
                }
                let d = chebyshev(c, ctx.player_cell);
                let spaced = self.roamers.iter().all(|r| chebyshev(r.cell, c) >= SPACING);
                let held_off = self.no_spawn.is_some_and(|(at, _)| chebyshev(at, c) <= NO_SPAWN_TILES);
                if (lo..=hi).contains(&d)
                    && self.grounds.holds.contains(&c)
                    && spaced
                    && !held_off
                    && !(ctx.blocked)(c)
                    && c != ctx.player_cell
                    && self.in_patch(p) < patch_budget_with(self.grounds.sizes[p], Self::rate(ctx), ctx.spawn)
                {
                    candidates.push(c);
                }
            }
            candidates
        };
        // Far first; where the grass has nothing that far (a small patch, the player in its middle) the far side of it,
        // as near as 2 tiles (never the player's cell or the ones beside it).
        let first = !empty.is_empty() && only_patch.is_none();
        let mut candidates = collect(SPAWN_MIN, SPAWN_MAX, first);
        let mut near = SPAWN_MIN - 1;
        while candidates.is_empty() && near >= SPAWN_NEAR {
            candidates = collect(near, near, first);
            near -= 1;
        }
        if candidates.is_empty() && first && !over {
            candidates = collect(SPAWN_MIN, SPAWN_MAX, false);
            near = SPAWN_MIN - 1;
            while candidates.is_empty() && near >= SPAWN_NEAR {
                candidates = collect(near, near, false);
                near -= 1;
            }
        }
        if candidates.is_empty() {
            return;
        }
        candidates.sort_unstable_by_key(|c| (c.1, c.0)); // stable order: same seed, same result
        let c = candidates[self.rng.next() as usize % candidates.len()];
        // RM-5: this draw is the player's legendary roamer 1 time in LEGEND_ODDS while it is on this map (and only one is out at once).
        // No draw of the private generator is made where there is no roamer, so every other map plays as it did.
        let legend = if self.legend.is_some() && !self.roamers.iter().any(|r| r.legend) && self.rng.next() % LEGEND_ODDS == 0 { self.legend.clone() } else { None };
        let is_legend = legend.is_some();
        let (species, level) = match legend {
            Some(kind) => kind,
            None => {
                let Some(drawn) = draw(table, &mut self.rng, ctx.both) else { return };
                drawn
            }
        };
        // REPEL at the roamer's own level 50, like every other kind (F-75).
        if ctx.repel_lead_level.is_some_and(|lead| level < lead) {
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        let lifetime = match ctx.spawn {
            Some(r) => r.stay_secs,
            None => self.rng.range(LIFETIME.0, LIFETIME.1),
        };
        let movement = if is_legend { Movement::Walk(LEGEND_SPEED) } else { (ctx.movement_of)(&species) };
        self.roamers.push(Roamer {
            id,
            species,
            level,
            from: c,
            cell: c,
            progress: 1.,
            facing: Cell(0, 1),
            phase: Phase::Emerging,
            timer: 0.,
            age: 0.,
            lifetime,
            movement,
            noticed: false,
            home: self.grounds.patch_of.get(&c).copied(),
            away: 0,
            legend: is_legend,
        });
        events.push(RoamEvent::Spawned(id));
    }

    /// Test and smoke helper: put a roaming Pokémon on `cell`, ready to move (not emerging).
    pub fn place(&mut self, species: &str, level: u8, cell: Cell, movement: Movement) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.roamers.push(Roamer {
            id,
            species: species.into(),
            level,
            from: cell,
            cell,
            progress: 1.,
            facing: Cell(0, 1),
            phase: Phase::Pause,
            timer: 1.,
            age: 0.,
            lifetime: 999.,
            movement,
            noticed: false,
            home: None,
            away: 0,
            legend: false,
        });
        id
    }
}

const DIRS: [Cell; 4] = [Cell(1, 0), Cell(-1, 0), Cell(0, 1), Cell(0, -1)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepKind {
    No,
    /// Onto the grass of its own patch.
    Grass,
    /// Onto plain ground beside it.
    Out,
}

/// Plain ground a Pokemon may wander onto beside its grass: walkable, not a warp or the cell in front of one
/// (a door's doorstep), not a ledge, an arrow tile, a door or stairs, not water (BL-3216).
pub fn plain_ground(map: &Map, c: Cell) -> bool {
    let b = map.behavior(c);
    map.walkable(c)
        && !map.warps.iter().any(|w| (w.at.0 - c.0).abs() + (w.at.1 - c.1).abs() <= 1)
        && !matches!(b, 0x10..=0x1b | 0x30..=0x3b | 0x50..=0x53 | 0x60..=0x6f)
}

/// Stepping from `from` onto `to` does not plug a one-cell-wide way: at least two of the other three sides of `to`
/// are ground a Pokemon (or the player) could really walk to from `to`: grass or plain ground on the same
/// elevation (so not water, a ledge, a person, or another level).
fn keeps_way_open(map: &Map, from: Cell, to: Cell) -> bool {
    let open = |c: Cell| (eligible(map, c) || plain_ground(map, c)) && map.elevation(c) == map.elevation(to);
    DIRS.iter().filter(|&&d| to.offset(d) != from && open(to.offset(d))).count() >= 2
}

fn toward(from: Cell, to: Cell) -> Cell {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    if dx.abs() >= dy.abs() { Cell(dx.signum(), 0) } else { Cell(0, dy.signum()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;
    use crate::encounter::Data;

    const DT: f32 = 1. / 60.;

    fn world() -> World {
        World::load(&crate::game_data("world.json")).expect("world.json")
    }

    struct Fixture {
        world: World,
        enc: Data,
    }

    impl Fixture {
        fn new() -> Self {
            Self { world: world(), enc: Data::source() }
        }
        fn ctx<'a>(&'a self, map: &'a str, player: Cell, movement: &'a dyn Fn(&str) -> Movement, blocked: &'a dyn Fn(Cell) -> bool) -> RoamCtx<'a> {
            let table = self.enc.encounters.get(map).and_then(|m| m.land.as_ref());
            RoamCtx {
                map_id: map,
                map: self.world.map(map),
                table,
                roamable: roamable(map, table, |_, _, _| true),
                both: false,
                enabled: true,
                frozen: false,
                battle: false,
                player_pos: [player.0 as f32, player.1 as f32],
                player_cell: player,
                can_battle: true,
                repel_lead_level: None,
                rate_factor: 1.,
                spawn: None,
                movement_of: movement,
                blocked,
                ready: &|_| true,
            }
        }
    }

    fn walk(_: &str) -> Movement {
        Movement::Walk(1.5)
    }
    fn nobody(_: Cell) -> bool {
        false
    }

    /// A walkable tile next to eligible ground in the middle of a map, for the player to stand on.
    fn stand(map: &Map) -> Cell {
        let g = grounds(map);
        let mut cells: Vec<Cell> = g.patch_of.keys().copied().collect();
        cells.sort_unstable_by_key(|c| (c.1, c.0));
        cells[cells.len() / 2]
    }

    // RM-5: the player's legendary roamer is one spawn draw in four on its map, one out at a time, at level 50, and it runs from the player;
    // with none on the map the draws are the map's own as before (the private generator is not used for it).
    #[test]
    fn the_players_roamer_is_one_spawn_in_four_one_at_a_time_and_runs() {
        let f = Fixture::new();
        let map_id = "route1";
        let map = f.world.map(map_id);
        let player = stand(map);
        let ctx = f.ctx(map_id, player, &walk, &nobody);
        let mut plain = RoamState::new(5);
        let mut st = RoamState::new(5);
        st.legend = Some(("RAIKOU".into(), 50));
        let (mut spawns, mut legends) = (0, 0);
        for _ in 0..60 * 600 {
            plain.tick(DT, &ctx);
            for e in st.tick(DT, &ctx) {
                if let RoamEvent::Spawned(id) = e {
                    spawns += 1;
                    let r = st.get(id).unwrap();
                    if r.legend {
                        legends += 1;
                        assert_eq!((r.species.as_str(), r.level), ("RAIKOU", 50));
                    }
                }
            }
            assert!(st.roamers.iter().filter(|r| r.legend).count() <= 1, "one roamer, one at a time");
            // It runs: a step it takes while the player is near does not bring it closer.
            for r in st.roamers.iter().filter(|r| r.legend && r.moving()) {
                let d = |c: Cell| (c.0 - player.0).pow(2) + (c.1 - player.1).pow(2);
                if chebyshev(r.from, player) <= LEGEND_FLEE_RANGE {
                    assert!(d(r.cell) >= d(r.from), "it ran toward the player: {:?} to {:?}", r.from, r.cell);
                }
            }
        }
        assert!(spawns > 8 && legends > 0, "{legends} of {spawns} spawns");
        assert!(plain.roamers.iter().all(|r| !r.legend));
    }

    // Test 1: slot odds on real tables; levels inside each slot's range.
    #[test]
    fn draws_follow_the_slot_odds_on_real_tables() {
        let enc = Data::source();
        for map in ["route1", "route22", "viridian_forest"] {
            let land = enc.encounters[map].land.as_ref().unwrap();
            let mut rng = Rng::new(9);
            let mut seen = [0u32; 12];
            for _ in 0..10_000 {
                let mut probe = rng;
                let slot = slot_index(probe.next());
                let (species, level) = draw(land, &mut rng, false).unwrap();
                assert_eq!(species, land.slots[slot].species);
                let s = &land.slots[slot];
                assert!((s.min_level.min(s.max_level)..=s.min_level.max(s.max_level)).contains(&level), "{map}: {level}");
                seen[slot] += 1;
            }
            for (i, want) in [20, 20, 10, 10, 10, 10, 5, 5, 4, 4, 1, 1].iter().enumerate() {
                let got = seen[i] as f32 / 100.;
                assert!((got - *want as f32).abs() < 1.5, "{map} slot {i}: {got}% vs {want}%");
            }
        }
    }

    // Tests 2 and 3: every spawn is on eligible ground at a legal distance, away from warps and edges,
    // with the cap, the per-patch limit and the spacing holding all the time.
    #[test]
    fn spawns_and_budgets_hold_on_route1_and_mt_moon() {
        let f = Fixture::new();
        for map_id in ["route1", "mt_moon_1f"] {
            let map = f.world.map(map_id);
            let player = stand(map);
            let ctx = f.ctx(map_id, player, &walk, &nobody);
            let g = grounds(map);
            let mut st = RoamState::new(77);
            let (mut spawned, mut peak) = (0, 0);
            for _ in 0..60 * 120 {
                for e in st.tick(DT, &ctx) {
                    if let RoamEvent::Spawned(id) = e {
                        spawned += 1;
                        let r = st.get(id).unwrap();
                        let d = chebyshev(r.cell, player);
                        assert!(eligible(map, r.cell), "{map_id} {:?}", r.cell);
                        assert!((SPAWN_NEAR..=SPAWN_MAX).contains(&d), "{map_id} distance {d}");
                        assert!(map.warps.iter().all(|w| chebyshev(w.at, r.cell) > 2), "{map_id} near a warp");
                        let (w, h) = (map.width() as i32, map.height() as i32);
                        assert!(r.cell.0 >= 2 && r.cell.1 >= 2 && r.cell.0 < w - 2 && r.cell.1 < h - 2, "{map_id} near an edge");
                        for o in st.roamers.iter().filter(|o| o.id != id) {
                            assert!(chebyshev(o.cell, r.cell) >= SPACING || chebyshev(o.from, r.cell) >= SPACING - 1, "{map_id} spacing");
                        }
                    }
                    if let RoamEvent::Contact(id) = e {
                        st.battle_finished(id);
                    }
                }
                assert!(st.in_active_area(&ctx) <= st.budget(&ctx), "{map_id} area budget");
                peak = peak.max(st.in_active_area(&ctx));
                for (p, &size) in g.sizes.iter().enumerate() {
                    let n = st.roamers.iter().filter(|r| g.patch_of.get(&r.cell) == Some(&p)).count();
                    let own = patch_budget(size, 21);
                    assert!(n <= own, "{map_id} patch {p}: {n} > {own}");
                    // A roaming Pokémon never goes into another patch (patches are separate areas of ground); it may
                    // be coming back from the plain ground beside its own (BL-3216).
                    for r in st.roamers.iter().filter(|r| g.patch_of.get(&r.cell) == Some(&p)) {
                        assert!(g.patch_of.get(&r.from) == Some(&p) || !eligible(map, r.from), "{map_id}: came from another patch");
                    }
                }
            }
            assert!(spawned > 0, "{map_id}: nothing spawned");
            if map_id == "mt_moon_1f" {
                assert!(peak > 4, "a large cave floor holds more than the old four (peak {peak})");
            }
        }
    }

    // Test 4: long wandering never puts a roaming Pokémon on bad ground, an NPC, a warp or another one.
    #[test]
    fn wandering_stays_on_legal_ground_for_100k_ticks() {
        let f = Fixture::new();
        for map_id in ["route1", "mt_moon_1f"] {
            let map = f.world.map(map_id);
            let player = stand(map);
            let ctx = f.ctx(map_id, player, &walk, &nobody);
            let mut st = RoamState::new(5);
            for _ in 0..100_000 {
                for e in st.tick(DT, &ctx) {
                    if let RoamEvent::Contact(id) = e {
                        st.battle_finished(id);
                    }
                }
                for r in &st.roamers {
                    for c in [r.from, r.cell] {
                        // On the grass, or (rarely, BL-3216) on plain ground beside it.
                        assert!(st.outside_ok(map, r, c), "{map_id}: {:?} neither grass nor plain ground within 2 steps of its patch", c);
                        assert!(!map.warps.iter().any(|w| w.at == c), "{map_id}: on a warp");
                    }
                    assert!(st.roamers.iter().filter(|o| o.cell == r.cell).count() == 1, "{map_id}: two on {:?}", r.cell);
                }
            }
        }
    }

    // BL-3216, BL-3252: through the real move step, on a 6 x 6 patch with plain ground round it and a one-cell way out of
    // the plain ground on the east side: a Pokemon is sometimes outside the grass; never more than 3 steps
    // out, never on the way, never out for more than OUT_PAUSES pauses in a row, and never appears outside.
    #[test]
    fn a_wild_pokemon_now_and_then_steps_a_little_way_out_of_its_grass() {
        let on_patch = |c: Cell| (3..=8).contains(&c.0) && (3..=8).contains(&c.1);
        let mut map = Map::test_grid(12, 12, on_patch);
        for y in 0..12usize {
            for x in 9..12usize {
                if y != 5 {
                    map.cells[y * 12 + x] |= 0x0c00; // walls east of the patch, but the way along row 5
                }
            }
        }
        let table = Data::source().encounters["route1"].land.clone();
        let ctx = |player: Cell, can_battle: bool| RoamCtx {
            map_id: "test",
            map: &map,
            table: table.as_ref(),
            roamable: true,
            both: false,
            enabled: true,
            frozen: false,
            battle: false,
            player_pos: [player.0 as f32, player.1 as f32],
            player_cell: player,
            can_battle,
            repel_lead_level: None,
            rate_factor: 1.,
            spawn: None,
            movement_of: &walk,
            blocked: &nobody,
            ready: &|_| true,
        };
        // Placed ones, the player far off (nothing is noticed): every pause is looked at.
        let far = ctx(Cell(16, 5), false);
        let (mut pauses, mut out_pauses, mut worst_run) = (0u32, 0u32, 0u8);
        for seed in 1..=8 {
            let mut st = RoamState::new(seed);
            st.tick(DT, &far);
            let id = st.place("Pidgey", 3, Cell(5, 5), Movement::Walk(1.5));
            let (mut was_pause, mut run) = (false, 0u8);
            for _ in 0..60 * 900 {
                st.tick(DT, &far);
                let r = st.get(id).unwrap();
                let pausing = r.phase == Phase::Pause;
                if pausing && !was_pause {
                    pauses += 1;
                    let c = r.cell;
                    if on_patch(c) {
                        run = 0;
                    } else {
                        out_pauses += 1;
                        run += 1;
                        worst_run = worst_run.max(run);
                        let reach = (3 - c.0).max(0).max(c.0 - 8) + (3 - c.1).max(0).max(c.1 - 8);
                        assert!(reach <= OUT_REACH as i32, "seed {seed}: {c:?} is {reach} steps out");
                        assert!(c.0 < 9, "seed {seed}: on the way east {c:?}");
                        assert!(plain_ground(&map, c));
                    }
                }
                was_pause = pausing;
            }
        }
        eprintln!("BL-3216 outside {out_pauses} of {pauses} pauses, longest run {worst_run}");
        assert!(out_pauses > 0, "never went out");
        // Measured with the D-460 numbers: 326 of 3175 (10.3%).
        assert!(out_pauses * 100 < pauses * 11, "outside too often: {out_pauses} of {pauses}");
        assert!(worst_run <= OUT_PAUSES, "out for {worst_run} pauses in a row");
        // Spawning: always on the grass, outside or not.
        let near = ctx(Cell(11, 11), true);
        for seed in 1..=4 {
            let mut st = RoamState::new(seed);
            for _ in 0..60 * 300 {
                for e in st.tick(DT, &near) {
                    match e {
                        RoamEvent::Spawned(id) => assert!(eligible(&map, st.get(id).unwrap().cell), "appeared outside the grass"),
                        RoamEvent::Contact(id) => st.battle_finished(id),
                        _ => {}
                    }
                }
            }
        }
    }

    // D-460 point 1: a small patch with the player in its middle still shows Pokemon: on its far side, never on the
    // player's cell or the cells beside it.
    #[test]
    fn a_small_patch_shows_one_on_its_far_side() {
        let on_patch = |c: Cell| (3..=7).contains(&c.0) && (3..=7).contains(&c.1);
        let map = Map::test_grid(11, 11, on_patch);
        let table = Data::source().encounters["route1"].land.clone();
        let player = Cell(5, 5);
        let ctx = RoamCtx {
            map_id: "test",
            map: &map,
            table: table.as_ref(),
            roamable: true,
            both: false,
            enabled: true,
            frozen: false,
            battle: false,
            player_pos: [5., 5.],
            player_cell: player,
            can_battle: true,
            repel_lead_level: None,
            rate_factor: 1.,
            spawn: None,
            movement_of: &|_: &str| Movement::Static,
            blocked: &nobody,
            ready: &|_| true,
        };
        let mut st = RoamState::new(3);
        let mut spawned = 0;
        for _ in 0..60 * 120 {
            for e in st.tick(DT, &ctx) {
                if let RoamEvent::Spawned(id) = e {
                    spawned += 1;
                    let d = chebyshev(st.get(id).unwrap().cell, player);
                    assert_eq!(d, 2, "a 5 x 5 patch's cells are at most 2 from the middle: the far side");
                }
                if let RoamEvent::Contact(id) = e {
                    st.battle_finished(id);
                }
            }
            assert!(st.roamers.iter().all(|r| chebyshev(r.cell, player) >= 2), "on or beside the player");
        }
        assert!(spawned >= 2, "a 5 x 5 patch holds at least 2 and showed {spawned}");
    }

    // The owner's "super low encounter rate" on a narrow patch: every patch of grass keeps at least one out, whatever the map's count (Let's
    // Go lets Pokemon out of each area on its own): a big patch under a count of 2 does not take both, and a strip along the map's edge
    // (no cell of it passes the usual margin) still holds one, and grass that holds none keeps FireRed's step roll.
    #[test]
    fn every_grass_patch_keeps_one_out() {
        let big = |c: Cell| (8..=15).contains(&c.0) && (4..=11).contains(&c.1);
        let edge_strip = |c: Cell| c.0 == 1 && (5..=8).contains(&c.1);
        let narrow = |c: Cell| c.0 == 20 && (5..=8).contains(&c.1);
        let map = Map::test_grid(24, 14, |c| big(c) || edge_strip(c) || narrow(c));
        let table = Data::source().encounters["route1"].land.clone();
        let player = Cell(10, 7);
        let rule = SpawnRule { max_out: 2, stay_secs: 20. };
        let ctx = RoamCtx {
            map_id: "test",
            map: &map,
            table: table.as_ref(),
            roamable: true,
            both: false,
            enabled: true,
            frozen: false,
            battle: false,
            player_pos: [10., 7.],
            player_cell: player,
            can_battle: true,
            repel_lead_level: None,
            rate_factor: 1.,
            spawn: Some(rule),
            movement_of: &|_: &str| Movement::Static,
            blocked: &nobody,
            ready: &|_| true,
        };
        let mut st = RoamState::new(5);
        let mut seen: HashSet<usize> = HashSet::new();
        for _ in 0..60 * 180 {
            for e in st.tick(DT, &ctx) {
                if let RoamEvent::Contact(id) = e {
                    st.battle_finished(id);
                }
            }
            for r in &st.roamers {
                if let Some(&p) = st.grounds.patch_of.get(&r.cell) {
                    seen.insert(p);
                }
            }
        }
        let patch = |c: Cell| st.grounds.patch_of[&c];
        assert!(seen.contains(&patch(Cell(10, 6))), "the big patch had none out");
        assert!(seen.contains(&patch(Cell(20, 6))), "the narrow patch had none out under a count of 2");
        assert!(seen.contains(&patch(Cell(1, 6))), "the strip along the edge had none out");
        assert!(st.covers("test", Cell(1, 6)), "the strip along the edge keeps no step roll of FireRed's though it holds one");
        // A patch with no cell that can hold one at all (one tile wide, on the very edge) keeps FireRed's step roll.
        let none = Map::test_grid(24, 14, |c| c.0 == 0 && (5..=8).contains(&c.1));
        let mut st = RoamState::new(5);
        st.tick(DT, &RoamCtx { map: &none, ..ctx });
        assert!(!st.covers("test", Cell(0, 6)), "grass that holds none is roamed by nothing");
    }

    // D-460 point 2: two Pokemon outside the grass together could fill a way two cells wide: the step that would close it
    // is refused, with every other wild Pokemon where it stands.
    #[test]
    fn two_outside_do_not_fill_a_way_two_cells_wide() {
        let on_patch = |c: Cell| (3..=8).contains(&c.0) && (3..=8).contains(&c.1);
        let mut map = Map::test_grid(12, 12, on_patch);
        for y in 0..12usize {
            for x in 9..12usize {
                if y != 5 && y != 6 {
                    map.cells[y * 12 + x] |= 0x0c00; // walls east of the patch but the way along rows 5 and 6
                }
            }
        }
        let table = Data::source().encounters["route1"].land.clone();
        let ctx = RoamCtx {
            map_id: "test",
            map: &map,
            table: table.as_ref(),
            roamable: true,
            both: false,
            enabled: true,
            frozen: false,
            battle: false,
            player_pos: [0., 0.],
            player_cell: Cell(0, 0),
            can_battle: false,
            repel_lead_level: None,
            rate_factor: 1.,
            spawn: None,
            movement_of: &walk,
            blocked: &nobody,
            ready: &|_| true,
        };
        let mut st = RoamState::new(1);
        let me = st.place("Pidgey", 3, Cell(8, 6), Movement::Static);
        // Alone, stepping onto the way's first cell closes nothing.
        assert!(!st.closes_way(&ctx, me, Cell(8, 6), Cell(9, 6)));
        // Another one stands in the way's other row one cell on: the step would fill it.
        st.place("Rattata", 3, Cell(10, 5), Movement::Static);
        assert!(st.closes_way(&ctx, me, Cell(8, 6), Cell(9, 6)));
        // And through the real move step: it never takes that step however long it tries.
        let mut st = RoamState::new(2);
        st.tick(DT, &ctx); // the map is entered
        let me = st.place("Pidgey", 3, Cell(8, 6), Movement::Walk(1.5));
        st.place("Rattata", 3, Cell(10, 5), Movement::Static);
        for _ in 0..60 * 900 {
            st.tick(DT, &ctx);
            let r = st.get(me).unwrap();
            assert!(r.cell != Cell(9, 6) && r.from != Cell(9, 6), "stood where it closes the way");
        }
    }

    // BL-2934: a blocked tile (a person) is never spawned on or stepped onto.
    #[test]
    fn roaming_keeps_off_blocked_tiles() {
        let f = Fixture::new();
        let map_id = "route1";
        let map = f.world.map(map_id);
        let player = stand(map);
        // Every other column of eligible ground is "people".
        let blocked = |c: Cell| c.0 % 2 == 0;
        let ctx = f.ctx(map_id, player, &walk, &blocked);
        let mut st = RoamState::new(11);
        let mut seen = 0;
        for _ in 0..60_000 {
            for e in st.tick(DT, &ctx) {
                if let RoamEvent::Contact(id) = e {
                    st.battle_finished(id);
                }
            }
            for r in &st.roamers {
                seen += 1;
                for c in [r.from, r.cell] {
                    assert!(!blocked(c), "on a blocked tile {:?}", c);
                }
            }
        }
        assert!(seen > 0, "no roaming Pokemon appeared at all");
    }

    // Test 5: touching gives exactly one Contact (head-on, side, standing still, swapping tiles).
    #[test]
    fn one_touch_gives_exactly_one_contact() {
        let map = Map::test_grid(20, 20, |_| true);
        let enc = Data::source();
        let table = enc.encounters["route1"].land.as_ref();
        let ctx_at = |pos: [f32; 2], cell: Cell| RoamCtx {
            map_id: "test",
            map: &map,
            table,
            roamable: true,
            both: false,
            enabled: true,
            frozen: false,
            battle: false,
            player_pos: pos,
            player_cell: cell,
            can_battle: false, // no spawns: only the placed Pokémon
            repel_lead_level: None,
            rate_factor: 1.,
            spawn: None,
            movement_of: &walk,
            blocked: &nobody,
            ready: &|_| true,
        };
        // Player walking head-on into a standing Pokémon.
        for (name, start, step) in [("head-on", [5.0f32, 10.0], [0.05f32, 0.0]), ("side", [10.0f32, 5.0], [0.0f32, 0.05])] {
            let mut st = RoamState::new(1);
            st.tick(DT, &ctx_at([0., 0.], Cell(0, 0)));
            let id = st.place("Pidgey", 3, Cell(10, 10), Movement::Static);
            let mut contacts = 0;
            let mut pos = start;
            for _ in 0..400 {
                pos = [pos[0] + step[0], pos[1] + step[1]];
                let cell = Cell(pos[0].round() as i32, pos[1].round() as i32);
                contacts += st.tick(DT, &ctx_at(pos, cell)).iter().filter(|e| **e == RoamEvent::Contact(id)).count();
            }
            assert_eq!(contacts, 1, "{name}");
        }
        // Player standing still; the Pokémon walks into them.
        let mut st = RoamState::new(2);
        st.tick(DT, &ctx_at([0., 0.], Cell(0, 0)));
        st.place("Pidgey", 3, Cell(10, 9), Movement::Walk(1.5));
        let mut contacts = 0;
        for _ in 0..60 * 60 {
            for e in st.tick(DT, &ctx_at([10., 10.], Cell(10, 10))) {
                if matches!(e, RoamEvent::Contact(_)) {
                    contacts += 1;
                }
            }
            if contacts > 0 {
                break;
            }
        }
        assert_eq!(contacts, 1, "standing still");
        // Swapping tiles: player moves 10->11 while the Pokémon moves 11->10 in the same ticks.
        let mut st = RoamState::new(3);
        st.tick(DT, &ctx_at([0., 0.], Cell(0, 0)));
        let id = st.place("Pidgey", 3, Cell(11, 10), Movement::Walk(1.5));
        if let Some(r) = st.roamers.iter_mut().find(|r| r.id == id) {
            r.from = Cell(11, 10);
            r.cell = Cell(10, 10);
            r.progress = 0.;
            r.phase = Phase::Wander;
        }
        let mut contacts = 0;
        for i in 0..60 {
            let x = 10. + (i as f32 * DT * 1.5).min(1.);
            contacts += st.tick(DT, &ctx_at([x, 10.], Cell(x.round() as i32, 10))).iter().filter(|e| matches!(e, RoamEvent::Contact(_))).count();
        }
        assert_eq!(contacts, 1, "swapping tiles");
        // From all eight directions, walking and running (a roaming Pokemon blocks nothing: touching it is the meeting).
        for speed in [0.0625f32, 0.125] {
            for (dx, dy) in [(-1., -1.), (0., -1.), (1., -1.), (-1., 0.), (1., 0.), (-1., 1.), (0., 1.), (1., 1.)] {
                let len = f32::hypot(dx, dy);
                let u = [dx / len * speed, dy / len * speed];
                let mut st = RoamState::new(5);
                st.tick(DT, &ctx_at([0., 0.], Cell(0, 0)));
                let id = st.place("Pidgey", 3, Cell(10, 10), Movement::Static);
                let mut pos = [10. - 3. * dx / len, 10. - 3. * dy / len];
                let mut contacts = 0;
                for _ in 0..200 {
                    pos = [pos[0] + u[0], pos[1] + u[1]];
                    contacts += st.tick(DT, &ctx_at(pos, Cell(pos[0].round() as i32, pos[1].round() as i32))).iter().filter(|e| **e == RoamEvent::Contact(id)).count();
                }
                assert_eq!(contacts, 1, "from {dx},{dy} at {speed}");
            }
        }
    }

    // Test 6: after a battle, no contact for 2 s and no spawn within 4 tiles for 3 s.
    #[test]
    fn after_a_battle_grace_and_no_spawn_near() {
        let f = Fixture::new();
        let map = f.world.map("route1");
        let player = stand(map);
        let ctx = f.ctx("route1", player, &walk, &nobody);
        let mut st = RoamState::new(8);
        st.tick(DT, &ctx);
        let id = st.place("Pidgey", 3, player, Movement::Static);
        let e = st.tick(DT, &ctx);
        assert!(e.contains(&RoamEvent::Contact(id)));
        st.battle_finished(id);
        let next = st.place("Rattata", 3, player, Movement::Static);
        let mut t = 0.;
        while t < GRACE - 0.05 {
            let e = st.tick(DT, &ctx);
            assert!(!e.contains(&RoamEvent::Contact(next)), "touched during the grace time at {t}");
            for ev in e {
                if let RoamEvent::Spawned(s) = ev {
                    if t < NO_SPAWN_SECS {
                        assert!(chebyshev(st.get(s).unwrap().cell, player) > NO_SPAWN_TILES, "spawned near the battle spot");
                    }
                }
            }
            t += DT;
        }
        let mut touched = false;
        for _ in 0..30 {
            touched |= st.tick(DT, &ctx).contains(&RoamEvent::Contact(next));
        }
        assert!(touched, "touch works again after the grace time");
    }

    // Test 7: Repel. No spawn below the lead level; those already out leave within 1 s.
    #[test]
    fn repel_keeps_weaker_ones_away() {
        let f = Fixture::new();
        let map = f.world.map("route1");
        let player = stand(map);
        let mut ctx = f.ctx("route1", player, &walk, &nobody);
        ctx.repel_lead_level = Some(4);
        let mut st = RoamState::new(4);
        let weak = st.place("Pidgey", 2, Cell(player.0 + 6, player.1), Movement::Static);
        let mut gone_at = None;
        for i in 0..60 * 30 {
            for e in st.tick(DT, &ctx) {
                match e {
                    RoamEvent::Spawned(id) => assert!(st.get(id).unwrap().level >= 4, "spawned below the lead level"),
                    RoamEvent::Left(id) if id == weak => gone_at = Some(i as f32 * DT),
                    RoamEvent::Contact(id) => st.battle_finished(id),
                    _ => {}
                }
            }
        }
        assert!(gone_at.is_some_and(|t| t <= 1.0), "the weak one left within 1 s ({gone_at:?})");
    }

    // Test 8: the refill interval follows the map's FireRed rate and the modifiers.
    #[test]
    fn refill_interval_follows_the_rate() {
        let enc = Data::source();
        let rate = |m: &str| enc.encounters[m].land.as_ref().unwrap().rate;
        assert!((refill_interval(rate("route1"), 1.) - 3.0).abs() < 1e-4);
        assert!((refill_interval(rate("viridian_forest"), 1.) - 4.5).abs() < 1e-4);
        assert!((refill_interval(rate("mt_moon_1f"), 1.) - 9.0).abs() < 1e-4);
        assert!((refill_interval(rate("route1"), 0.5) - 1.5).abs() < 1e-4, "a modifier that doubles encounters halves the wait");
        assert_eq!(refill_interval(1, 1.), 12.0);
        assert_eq!(refill_interval(200, 1.), 2.0);
    }

    // Test 9: frozen context. Nothing moves, nothing touches, nothing spawns.
    #[test]
    fn frozen_means_nothing_happens() {
        let f = Fixture::new();
        let map = f.world.map("route1");
        let player = stand(map);
        let mut ctx = f.ctx("route1", player, &walk, &nobody);
        let mut st = RoamState::new(6);
        st.tick(DT, &ctx);
        let id = st.place("Pidgey", 3, player, Movement::Walk(1.5));
        let before: Vec<_> = st.roamers.iter().map(|r| (r.id, r.cell, r.from)).collect();
        ctx.frozen = true;
        for _ in 0..600 {
            assert!(st.tick(DT, &ctx).is_empty());
        }
        let after: Vec<_> = st.roamers.iter().map(|r| (r.id, r.cell, r.from)).collect();
        assert_eq!(before, after);
        ctx.frozen = false;
        assert!(st.tick(DT, &ctx).contains(&RoamEvent::Contact(id)));
    }

    /// A battle runs beside the roaming Pokemon (D-1272): the ones out go on walking, none touches the player, none appears, the one whose
    /// battle it is stands where it stood.
    #[test]
    fn a_battle_beside_them_lets_them_live_but_starts_nothing() {
        let f = Fixture::new();
        let map = f.world.map("route1");
        let player = stand(map);
        let mut ctx = f.ctx("route1", player, &walk, &nobody);
        let mut st = RoamState::new(9);
        st.tick(DT, &ctx);
        let mut cells: Vec<Cell> = grounds(map).patch_of.keys().copied().filter(|c| (3..=8).contains(&chebyshev(*c, player))).collect();
        cells.sort_unstable_by_key(|c| (c.1, c.0));
        let walkers: Vec<u32> = [0, cells.len() / 3, 2 * cells.len() / 3].iter().map(|i| st.place("Pidgey", 3, cells[*i], Movement::Walk(1.5))).collect();
        let foe = st.place("Rattata", 3, player, Movement::Walk(1.5));
        st.contact = Some(foe);
        let at = |st: &RoamState, id: u32| st.get(id).map(|r| (r.cell, r.from));
        let foe_at = at(&st, foe);
        let start: Vec<_> = walkers.iter().map(|id| at(&st, *id)).collect();
        ctx.battle = true;
        let mut moved = false;
        for _ in 0..3_000 {
            for e in st.tick(DT, &ctx) {
                assert!(!matches!(e, RoamEvent::Contact(_) | RoamEvent::Spawned(_)), "a battle runs: {e:?}");
            }
            moved |= walkers.iter().zip(&start).any(|(id, a)| at(&st, *id).is_some_and(|b| Some(b) != *a));
            assert_eq!(at(&st, foe), foe_at, "the one whose battle it is stands where it stood");
        }
        assert!(moved, "the others walk about while the battle runs");
    }

    /// The same battle holds none of them onto a cell it stands on, neither by a new step nor by one begun before it (that one turns back).
    #[test]
    fn a_battle_beside_them_keeps_them_off_its_cells() {
        let f = Fixture::new();
        let map = f.world.map("route1");
        let player = stand(map);
        let ground = |c: Cell| chebyshev(c, player) <= 3;
        let mut ctx = f.ctx("route1", player, &walk, &ground);
        ctx.battle = true;
        let mut st = RoamState::new(21);
        ctx.battle = false;
        st.tick(DT, &ctx);
        ctx.battle = true;
        let mut cells: Vec<Cell> = grounds(map).patch_of.keys().copied().filter(|c| chebyshev(*c, player) >= 4).collect();
        cells.sort_unstable_by_key(|c| (c.1, c.0));
        let every = (cells.len() / 40).max(1);
        for i in 0..cells.len().min(40) {
            st.place("Pidgey", 3, cells[(i * every) % cells.len()], Movement::Walk(1.5));
        }
        // One that set out for a cell of the battle before it began.
        let next = |c: &Cell| [Cell(1, 0), Cell(-1, 0), Cell(0, 1), Cell(0, -1)].iter().map(|d| Cell(c.0 + d.0, c.1 + d.1)).find(|n| ground(*n) && map.elevation(*n) == map.elevation(*c));
        let edge = *cells.iter().find(|c| chebyshev(**c, player) == 4 && next(c).is_some()).expect("a cell at the edge");
        let inside = next(&edge).unwrap();
        let turning = st.place("Pidgey", 3, edge, Movement::Walk(1.5));
        {
            let r = st.roamers.iter_mut().find(|r| r.id == turning).unwrap();
            (r.phase, r.from, r.cell, r.progress) = (Phase::Wander, edge, inside, 0.3);
        }
        st.tick(DT, &ctx);
        let r = st.get(turning).unwrap();
        assert_eq!((r.cell, r.from), (edge, inside), "the step into the battle's cell turns back");
        for _ in 0..60_000 {
            st.tick(DT, &ctx);
            for r in &st.roamers {
                assert!(!ground(r.cell), "{} stands on or walks onto a cell of the battle: {:?}", r.id, r.cell);
            }
        }
    }

    // Test 10: same seed, same event log.
    #[test]
    fn same_seed_same_events() {
        let f = Fixture::new();
        let map = f.world.map("route1");
        let player = stand(map);
        let ctx = f.ctx("route1", player, &walk, &nobody);
        let run = |seed| {
            let mut st = RoamState::new(seed);
            let mut log = Vec::new();
            for _ in 0..60 * 90 {
                for e in st.tick(DT, &ctx) {
                    if let RoamEvent::Contact(id) = e {
                        st.battle_finished(id);
                    }
                    log.push(e);
                }
            }
            (log, st.roamers.iter().map(|r| (r.species.clone(), r.level, r.cell)).collect::<Vec<_>>())
        };
        assert_eq!(run(42), run(42));
        assert_ne!(run(42).0, run(43).0);
    }

    /// D-371/D-376, area by area: Mt. Moon's trainers' kinds (GRIMER, KOFFING, MAGNEMITE, VOLTORB) and Route 4's water
    /// (TENTACOOL), with their level evolutions, are battle-ready at the levels they are met (their abilities whole).
    #[test]
    fn mt_moon_and_route_4_kinds_can_battle() {
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        let kinds = ["Grimer", "Muk", "Koffing", "Weezing", "Magnemite", "Magneton", "Voltorb", "Electrode", "Tentacool", "Tentacruel"];
        for k in kinds {
            assert!(battle_ready(&core, &battle, k, 5, 60), "{k}");
        }
    }

    /// D-371, part 2: Cerulean City's and Route 25's kinds (the trainers' DROWZEE and MACHOP, Route 25's SLOWPOKE),
    /// with their level evolutions, are battle-ready at the levels they are met.
    #[test]
    fn cerulean_to_route_25_kinds_can_battle() {
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        for k in ["Drowzee", "Hypno", "Machop", "Machoke", "Slowpoke", "Slowbro"] {
            assert!(battle_ready(&core, &battle, k, 5, 60), "{k}");
        }
    }

    /// D-371, part 3: Routes 5 and 6 (their land tables' MEOWTH, with PERSIAN): ready, and every land table of the two
    /// routes is now one a wild battle can start from.
    #[test]
    fn routes_5_and_6_kinds_can_battle() {
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        for k in ["Meowth", "Persian"] {
            assert!(battle_ready(&core, &battle, k, 5, 60), "{k}");
        }
        let enc = Data::source();
        let has = |k: &str, lo: u8, hi: u8| battle_ready(&core, &battle, k, lo, hi);
        for m in ["route5", "route6"] {
            assert!(roamable(m, enc.encounters.get(m).and_then(|e| e.land.as_ref()), has), "{m}");
        }
    }

    /// D-371, part 4: Vermilion City's and the S.S. ANNE's trainers' kinds (GROWLITHE, PONYTA, RAICHU), with
    /// RAPIDASH, are battle-ready at the levels they are met.
    #[test]
    fn vermilion_kinds_can_battle() {
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        for k in ["Growlithe", "Ponyta", "Rapidash", "Raichu"] {
            assert!(battle_ready(&core, &battle, k, 5, 60), "{k}");
        }
    }

    /// D-371, part 5: Route 11's and DIGLETT's CAVE's kinds (the wild DIGLETT and DUGTRIO, the trainers' POLIWAG and
    /// VULPIX, with POLIWHIRL): ready, and Route 11's and the cave's land tables start wild battles.
    #[test]
    fn route_11_kinds_can_battle() {
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        for k in ["Diglett", "Dugtrio", "Poliwag", "Poliwhirl", "Vulpix"] {
            assert!(battle_ready(&core, &battle, k, 5, 60), "{k}");
        }
        let enc = Data::source();
        let has = |k: &str, lo: u8, hi: u8| battle_ready(&core, &battle, k, lo, hi);
        for m in ["route11", "digletts_cave_b1f"] {
            assert!(roamable(m, enc.encounters.get(m).and_then(|e| e.land.as_ref()), has), "{m}");
        }
    }

    /// D-371, part 6: Routes 9 and 10's trainers' kinds (CUBONE, LICKITUNG, RHYHORN, VENONAT, with MAROWAK, RHYDON,
    /// VENOMOTH) are battle-ready; ROCK TUNNEL's land tables start wild battles.
    #[test]
    fn routes_9_and_10_kinds_can_battle() {
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        for k in ["Cubone", "Marowak", "Lickitung", "Rhyhorn", "Rhydon", "Venonat", "Venomoth"] {
            assert!(battle_ready(&core, &battle, k, 5, 60), "{k}");
        }
        let enc = Data::source();
        let has = |k: &str, lo: u8, hi: u8| battle_ready(&core, &battle, k, lo, hi);
        for m in ["route9", "route10", "rock_tunnel_1f", "rock_tunnel_b1f"] {
            assert!(roamable(m, enc.encounters.get(m).and_then(|e| e.land.as_ref()), has), "{m}");
        }
    }

    /// D-371, part 7: LAVENDER TOWN's and the POKeMON TOWER's kinds (the wild GASTLY and HAUNTER, the trainers'
    /// EXEGGCUTE and GYARADOS) are battle-ready at the levels they are met.
    #[test]
    fn lavender_kinds_can_battle() {
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        for k in ["Gastly", "Haunter", "Exeggcute", "Gyarados"] {
            assert!(battle_ready(&core, &battle, k, 5, 60), "{k}");
        }
    }

    /// D-371, part 8: CELADON CITY's trainers' kinds (KANGASKHAN, TANGELA, VICTREEBEL, VILEPLUME) are battle-ready;
    /// Routes 7 and 8's land tables start wild battles.
    #[test]
    fn celadon_kinds_can_battle() {
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        for k in ["Kangaskhan", "Tangela", "Victreebel", "Vileplume"] {
            assert!(battle_ready(&core, &battle, k, 5, 60), "{k}");
        }
        let enc = Data::source();
        let has = |k: &str, lo: u8, hi: u8| battle_ready(&core, &battle, k, lo, hi);
        for m in ["route7", "route8"] {
            assert!(roamable(m, enc.encounters.get(m).and_then(|e| e.land.as_ref()), has), "{m}");
        }
    }

    /// D-371, part 9: the CYCLING ROAD's kinds (the wild DODUO and DODRIO, the trainers' MACHAMP and NINETALES) are
    /// battle-ready; Routes 16, 17 and 18's land tables start wild battles.
    #[test]
    fn cycling_road_kinds_can_battle() {
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        for k in ["Doduo", "Dodrio", "Machamp", "Ninetales"] {
            assert!(battle_ready(&core, &battle, k, 5, 60), "{k}");
        }
        let enc = Data::source();
        let has = |k: &str, lo: u8, hi: u8| battle_ready(&core, &battle, k, lo, hi);
        for m in ["route16", "route17", "route18"] {
            assert!(roamable(m, enc.encounters.get(m).and_then(|e| e.land.as_ref()), has), "{m}");
        }
    }

    /// D-371, part 10: Routes 12 to 15's kinds (the wild DITTO, the trainers' FARFETCH'D, HITMONCHAN, HITMONLEE,
    /// MAGIKARP, WIGGLYTUFF) are battle-ready; the four routes' land tables start wild battles.
    #[test]
    fn routes_12_to_15_kinds_can_battle() {
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        for k in ["Ditto", "Farfetchd", "Hitmonchan", "Hitmonlee", "Magikarp", "Wigglytuff"] {
            assert!(battle_ready(&core, &battle, k, 5, 60), "{k}");
        }
        let enc = Data::source();
        let has = |k: &str, lo: u8, hi: u8| battle_ready(&core, &battle, k, lo, hi);
        for m in ["route12", "route13", "route14", "route15"] {
            assert!(roamable(m, enc.encounters.get(m).and_then(|e| e.land.as_ref()), has), "{m}");
        }
    }

    /// D-371, part 11: the SAFARI ZONE's kinds (CHANSEY, PINSIR, TAUROS; its others were opened before) are
    /// battle-ready, so every kind of each SAFARI area's land table is (the SAFARI ZONE stays out of roaming).
    #[test]
    fn safari_zone_kinds_can_battle() {
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        for k in ["Chansey", "Pinsir", "Tauros"] {
            assert!(battle_ready(&core, &battle, k, 5, 60), "{k}");
        }
        let enc = Data::source();
        for m in ["safari_zone_center", "safari_zone_east", "safari_zone_north", "safari_zone_west"] {
            let table = enc.encounters.get(m).and_then(|e| e.land.as_ref()).unwrap();
            assert!(table.slots.iter().all(|s| battle_ready(&core, &battle, &s.species, s.min_level, s.max_level)), "{m}");
        }
    }

    /// D-371, part 12: SAFFRON CITY's and SILPH CO.'s trainers' kinds (ALAKAZAM, MR. MIME, NIDOQUEEN) are
    /// battle-ready, ahead of those maps' import.
    #[test]
    fn saffron_kinds_can_battle() {
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        for k in ["Alakazam", "Mr_Mime", "Nidoqueen"] {
            assert!(battle_ready(&core, &battle, k, 5, 60), "{k}");
        }
    }

    /// D-371, part 13: Routes 19 and 20's and the SEAFOAM ISLANDS' kinds (the wild SEEL, DEWGONG, KRABBY, with
    /// KINGLER; the trainers' CLOYSTER) are battle-ready, and so is every slot of the islands' land tables.
    #[test]
    fn seafoam_kinds_can_battle() {
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        for k in ["Seel", "Dewgong", "Krabby", "Kingler", "Cloyster"] {
            assert!(battle_ready(&core, &battle, k, 5, 60), "{k}");
        }
        let enc = Data::source();
        for (m, e) in enc.encounters.iter().filter(|(m, _)| m.starts_with("seafoam_islands")) {
            if let Some(t) = e.land.as_ref() {
                assert!(t.slots.iter().all(|s| battle_ready(&core, &battle, &s.species, s.min_level, s.max_level)), "{m}");
            }
        }
    }

    /// D-371, part 14: CINNABAR ISLAND's, the POKeMON MANSION's, Route 21's and the POWER PLANT's kinds (the trainers'
    /// ARCANINE; the rest were opened before) are battle-ready, and every slot of the MANSION's and the POWER
    /// PLANT's land tables is.
    #[test]
    fn cinnabar_kinds_can_battle() {
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        assert!(battle_ready(&core, &battle, "Arcanine", 5, 60));
        let enc = Data::source();
        for (m, e) in enc.encounters.iter().filter(|(m, _)| m.starts_with("pokemon_mansion") || m.as_str() == "power_plant") {
            if let Some(t) = e.land.as_ref() {
                assert!(t.slots.iter().all(|s| battle_ready(&core, &battle, &s.species, s.min_level, s.max_level)), "{m}");
            }
        }
    }

    /// D-371, part 15: Routes 22 and 23's and VICTORY ROAD's trainers' kinds (EXEGGUTOR, GOLDUCK, LAPRAS, NIDOKING)
    /// are battle-ready, and every slot of VICTORY ROAD's and Route 23's land tables is.
    #[test]
    fn victory_road_kinds_can_battle() {
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        for k in ["Exeggutor", "Golduck", "Lapras", "Nidoking"] {
            assert!(battle_ready(&core, &battle, k, 5, 60), "{k}");
        }
        let enc = Data::source();
        for (m, e) in enc.encounters.iter().filter(|(m, _)| m.starts_with("victory_road") || m.as_str() == "route23") {
            if let Some(t) = e.land.as_ref() {
                assert!(t.slots.iter().all(|s| battle_ready(&core, &battle, &s.species, s.min_level, s.max_level)), "{m}");
            }
        }
    }

    /// D-371, part 16: every one of Kanto's 151 kinds is battle-ready (the last 28: statics, gifts, fossils, prizes,
    /// trades, stone and trade evolutions, MEWTWO and MEW).
    #[test]
    fn all_of_kanto_s_151_can_battle() {
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        let names: Vec<String> = (1..=151u16)
            .map(|n| core.ids.iter().find(|(k, v)| **v == n && k.starts_with("SPECIES_")).map(|(k, _)| k["SPECIES_".len()..].to_string()).unwrap())
            .collect();
        let not: Vec<&String> = names.iter().filter(|k| !battle_ready(&core, &battle, k, 5, 70)).collect();
        assert!(not.is_empty(), "{not:?}");
    }

    /// BL-3254: the wild-table fix takes nothing from roaming: wherever a map could have roaming Pokemon under the old tables (the
    /// last header of each map, LeafGreen's where the versions differ), it still can under FireRed's (new kinds stand on
    /// Routes 4, 24, 25 and in Viridian Forest: EKANS, ODDISH, PSYDUCK and the swapped cocoons), on every map of the game.
    #[test]
    fn the_wild_table_fix_loses_no_roaming_map() {
        let text = std::fs::read_to_string("reference/pokefirered/src/data/wild_encounters.json").expect("the decomp's wild table file");
        let file: serde_json::Value = serde_json::from_str(&text).unwrap();
        let name = |s: &str| {
            let mut out = String::new();
            let mut start = true;
            for c in s.trim_start_matches("SPECIES_").chars() {
                out.extend(if start { c.to_uppercase().collect::<Vec<_>>() } else { c.to_lowercase().collect() });
                start = !c.is_alphabetic();
            }
            out
        };
        let land = |e: &serde_json::Value| -> Option<WildGroup> {
            let g = e.get("land_mons").filter(|v| !v.is_null())?;
            Some(WildGroup {
                rate: g["encounter_rate"].as_u64().unwrap() as u8,
                slots: g["mons"].as_array().unwrap().iter().map(|m| crate::encounter::WildSlot {
                    species: name(m["species"].as_str().unwrap()),
                    min_level: m["min_level"].as_u64().unwrap() as u8,
                    max_level: m["max_level"].as_u64().unwrap() as u8,
                    lg: None,
                }).collect(),
            })
        };
        let mut old: HashMap<String, WildGroup> = HashMap::new(); // the old importer: the last header of a map
        for e in file["wild_encounter_groups"][0]["encounters"].as_array().unwrap() {
            let map = e["map"].as_str().unwrap().trim_start_matches("MAP_").to_lowercase();
            match land(e) {
                Some(g) => { old.insert(map, g); }
                None => { old.remove(&map); }
            }
        }
        let enc = Data::source();
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        let has = |k: &str, lo: u8, hi: u8| battle_ready(&core, &battle, k, lo, hi);
        let (mut was, mut still) = (0, 0);
        for (map, table) in &old {
            if roamable(map, Some(table), has) {
                was += 1;
                let now = enc.encounters.get(map).and_then(|e| e.land.as_ref());
                assert!(roamable(map, now, has), "{map} could have roaming Pokemon before the fix and cannot now");
                still += 1;
            }
        }
        assert!(was > 0 && was == still, "{was} maps could roam before, {still} still can");
    }

    // Test 11: roamable is false for Tower floors, the Safari Zone and a table with a kind the battles lack.
    #[test]
    fn roamable_maps() {
        let enc = Data::source();
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        let has = |k: &str, lo: u8, hi: u8| battle_ready(&core, &battle, k, lo, hi);
        let table = |m: &str| enc.encounters.get(m).and_then(|e| e.land.as_ref());
        assert!(roamable("route1", table("route1"), has));
        assert!(!roamable("pokemon_tower_3f", table("pokemon_tower_3f"), has));
        assert!(!roamable("safari_zone_center", table("safari_zone_center"), has));
        assert!(!roamable("route1", table("route1"), |k, _, _| k != "Rattata"), "a kind the battle data lacks");
        // E-1d (D-370): a move is open when the engine claims it; today's battle data (battle.json's moves) no longer
        // decides, so RATTATA is ready with TACKLE and TAIL WHIP gone from it.
        let mut fewer = crate::battle::Data::source();
        fewer.moves.remove("MOVE_TACKLE");
        fewer.moves.remove("MOVE_TAIL_WHIP");
        assert!(battle_ready(&core, &fewer, "Rattata", 2, 4), "the engine's claim decides");
        // A kind with an ability the engine has not built whole is not ready (the sixteen of 0.17.2 are built; the first number
        // the list lacks stands for one that is not).
        let unbuilt = (1u8..=255).find(|a| !crate::engine::ability_whole(*a)).expect("some ability is still not built");
        let mut odd = crate::battle::Data::source();
        odd.species.iter_mut().find(|s| s.name == "Rattata").unwrap().abilities = [unbuilt, 0];
        assert!(!battle_ready(&core, &odd, "Rattata", 2, 4), "an ability not built whole");
        assert!(!roamable("pallet_town", table("pallet_town"), has), "no land table");
    }

    // BL-3220: how many are out follows the grass within the active area and the map's rate.
    #[test]
    fn the_number_out_follows_the_grass_and_the_rate() {
        // The forest's large patch filling the whole 25 x 25 box at rate 14: the plain sum is 34, the limit 10.
        assert_eq!(area_budget([(383, 625)], 14), MAX_OUT); // 52 by the cells, 16 at most
        assert_eq!(area_budget([(60, 60)], 21), 7); // Route 1's large patch, wholly in the area: one for 8 cells
        assert_eq!(area_budget([(10, 10)], 21), 2); // 6 cells or more hold at least two (and 3 at most)
        assert_eq!(area_budget([(5, 5)], 21), 1); // any grass holds one
        assert_eq!(area_budget([(4, 2)], 21), 1); // even two cells (one for every 3 cells does not shut it out)
        assert_eq!(area_budget([], 21), 0);
        // Only the cells within the area count; a single cell of a big patch gives one.
        assert_eq!(area_budget([(383, 36)], 14), 3);
        assert_eq!(area_budget([(60, 1)], 21), 1);
        assert_eq!(area_budget([(5, 5), (60, 0)], 21), 1);
        // Never more than one for every 3 cells.
        assert_eq!(area_budget([(100, 9)], 100), 3);
    }

    #[test]
    fn patches_and_budgets() {
        assert_eq!([0, 5, 6, 11, 12, 30, 60].map(|n| patch_budget(n, 21)), [0, 1, 2, 2, 2, 3, 7]);
        assert_eq!([383, 84, 30].map(|n| patch_budget(n, 14)), [31, 7, 2]);
        let g = grounds(&world().map("route1").clone());
        let mut sizes = g.sizes.clone();
        sizes.sort_unstable_by(|a, b| b.cmp(a));
        assert_eq!(sizes.iter().sum::<usize>(), g.holds.len(), "the sizes count the cells that can hold one");
        assert!(g.holds.len() < g.patch_of.len(), "some Route 1 grass lies within 2 cells of the edge or a warp");
        assert!(g.holds.iter().all(|c| can_hold(world().map("route1"), *c)));
        assert!(!sizes.is_empty());
    }

    /// BL-3270: Viridian Forest's grass has roaming Pokemon like Routes 1, 2 and 22: its table (FireRed's 12 slots: CATERPIE,
    /// WEEDLE, METAPOD, KAKUNA and PIKACHU) is one a wild battle can start from at every level it lists, so the map is roamable,
    /// and wherever the player stands in its grass the area holds some.
    #[test]
    fn viridian_forest_has_roaming_pokemon_in_its_grass() {
        let enc = Data::source();
        let battle = crate::battle::Data::source();
        let core = crate::core::Data::source();
        let table = enc.encounters.get("viridian_forest").and_then(|e| e.land.as_ref());
        let table = table.expect("the forest's land table");
        let not: Vec<String> = table
            .slots
            .iter()
            .filter(|s| !battle_ready(&core, &battle, &s.species, s.min_level, s.max_level))
            .map(|s| format!("{} {}-{}", s.species, s.min_level, s.max_level))
            .collect();
        assert!(not.is_empty(), "kinds a wild battle cannot start from: {not:?}; slots {}", table.slots.len());
        let has = |k: &str, lo: u8, hi: u8| battle_ready(&core, &battle, k, lo, hi);
        assert!(roamable("viridian_forest", Some(table), has), "the forest is not roamable ({} slots)", table.slots.len());
        let world = world();
        let map = world.map("viridian_forest");
        let g = grounds(map);
        let mut sizes = g.sizes.clone();
        sizes.sort_unstable_by(|a, b| b.cmp(a));
        let mut budgets = Vec::new();
        for (&c, _) in &g.patch_of {
            let mut within = vec![0usize; g.sizes.len()];
            for (&n, &p) in &g.patch_of {
                if chebyshev(n, c) <= ACTIVE_RADIUS && g.holds.contains(&n) {
                    within[p] += 1;
                }
            }
            budgets.push(area_budget(g.sizes.iter().copied().zip(within), table.rate));
        }
        budgets.sort_unstable();
        let (low, mid) = (budgets[budgets.len() / 10], budgets[budgets.len() / 2]);
        assert!(
            !budgets.is_empty() && low >= 1 && mid >= 2,
            "grass cells {} holding {} in patches {:?}; budget at the 10th percentile {low}, median {mid}",
            g.patch_of.len(),
            g.holds.len(),
            &sizes[..sizes.len().min(12)]
        );
    }

    // D-513, the real path: the importer's file in an assets folder -> the loader -> the rules the game gives each tick
    // -> Viridian Forest's big patch. The numbers here are the file's (made up for the test, above the old ceiling of 16).
    fn forest_with_file(max_out: usize, stay: f32) -> (World, SpawnRules) {
        let dir = crate::TestPath::new(format!("fr3d-spawns-test-{}-{max_out}", crate::test_run_id()));
        std::fs::create_dir_all(dir.join("letsgo")).unwrap();
        let text = format!(r#"{{"source": "t", "maps": {{"viridian_forest": {{"zone": "z", "max_out": {max_out}, "stay_secs": {stay}}}, "route1": {{"zone": "r", "max_out": 0, "stay_secs": 0}}}}}}"#);
        std::fs::write(dir.join("letsgo").join("spawns.json"), text).unwrap();
        let rules = SpawnRules::load(&dir);
        std::fs::remove_file(dir.join("letsgo").join("spawns.json")).unwrap();
        (world(), rules)
    }

    #[test]
    fn viridian_forest_shows_the_files_count_out_at_once_and_keeps_it() {
        let (_, rules) = forest_with_file(22, 60.);
        assert_eq!(rules.get("viridian_forest"), Some(SpawnRule { max_out: 22, stay_secs: 60. }));
        assert_eq!(rules.get("route1"), None, "a row of zeros is no rule");
        assert_eq!(rules.get("route2"), None);
        let f = Fixture::new();
        let map = f.world.map("viridian_forest");
        let player = stand(map);
        let mut ctx = f.ctx("viridian_forest", player, &walk, &nobody);
        ctx.spawn = rules.get("viridian_forest");
        let mut st = RoamState::new(5);
        let mut peak = 0;
        for _ in 0..60 * 20 {
            for e in st.tick(DT, &ctx) {
                if let RoamEvent::Contact(id) = e {
                    st.battle_finished(id);
                }
            }
            peak = peak.max(st.in_active_area(&ctx));
        }
        assert_eq!(peak, 22, "the file's count is out at once in the big patch (the old ceiling was {MAX_OUT})");
        // Over five stays: the count is kept (the oldest is sent away for each new one) and none outlives its stay.
        let (mut sum, mut seen) = (0usize, 0usize);
        for t in 0..60 * 300 {
            for e in st.tick(DT, &ctx) {
                if let RoamEvent::Contact(id) = e {
                    st.battle_finished(id);
                }
            }
            if t > 60 * 30 {
                sum += st.roamers.iter().filter(|r| chebyshev(r.cell, player) <= ACTIVE_RADIUS && r.phase != Phase::Leaving).count();
                seen += 1;
            }
            assert!(st.roamers.iter().all(|r| r.age <= 60. + LEAVE + 0.1), "one stayed past the file's seconds");
        }
        // Ones wander out of the area and are replaced one by one, so the count dips; on average it stays close to the file's.
        let mean = sum as f32 / seen as f32;
        assert!(mean >= 19., "the count is not kept: it averaged {mean}");
    }

    #[test]
    fn a_map_without_a_rule_keeps_todays_numbers() {
        let f = Fixture::new();
        let map = f.world.map("route1");
        let player = stand(map);
        let ctx = f.ctx("route1", player, &walk, &nobody);
        assert!(ctx.spawn.is_none());
        assert_eq!(area_budget_with([(60, 60)], 21, None), 7);
        assert_eq!(patch_budget_with(30, 21, None), patch_budget(30, 21));
        assert_eq!(area_budget_with([(60, 60)], 21, Some(SpawnRule { max_out: 10, stay_secs: 150. })), 10);
        assert_eq!(area_budget_with([(9, 9)], 21, Some(SpawnRule { max_out: 10, stay_secs: 150. })), 3, "never one for fewer than three cells");
    }
}
