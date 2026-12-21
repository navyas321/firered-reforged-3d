//! `--roam-smoke [route1|route22|steps|baseline|mtmoon|mtmoon-baseline]` (BL-2866), hidden and silent:
//! - route1 / route22: picks a starter, stands in the grass and waits for roaming Pokémon; checks
//!   they appear within 5 s, move, and only ever stand on eligible ground; then steps onto one and
//!   checks the battle is with that kind and level and the music switches; runs away and checks the
//!   Pokémon is gone and no other battle starts within the grace time. Route 22 has kinds without a
//!   Let's Go model, so its roaming Pokémon are drawn as markers.
//! - steps: walks Route 1's grass for 500 steps with roaming on: no battle may start from a hidden
//!   step roll (only from touching a roaming Pokémon, which is run from).
//! - mtmoon: the route1 checks on Mt. Moon 1F (a cave floor instead of tall grass). Roaming applies
//!   there only once the battles have every move its wild Pokémon know (Astonish, Encore, Mud Sport,
//!   Stun Spore are missing today), so this mode fails until then.
//! - baseline / mtmoon-baseline: the same watch with roaming off, for the frame-time comparison.
//! - hitch: the felt-hitch walk (D-34), cold: walks Route 1's grass for 15 s, stands in Viridian City
//!   for 5 s, walks Route 22's grass for 15 s (battles run from), and counts frames over 25 ms while
//!   walking (not in a battle, nor in the half second after a map cut or a battle). Add `--no-warm` for
//!   the same walk without model warming. A measurement: it passes when the walk completes.
//! Writes roam-smoke-result.json next to the exe; exit 1 on failure. Add `--roam-seed N` to vary.
use super::{Simulation, battle_screen, music, persistence, roaming};
use bevy::prelude::*;
use firered_native_prototype::{Cell, roam};
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::path::PathBuf;

/// `--roam-smoke count <map> <big|small> <dir>` (BL-3252): what a player sees. The player stands in the middle of the
/// map's largest grass (big) or a few cells from its smallest patch of 6 or more cells (small); after COUNT_SETTLE_S
/// the run counts, for COUNT_S seconds, how many wild Pokemon are out and how many stand outside the grass, the frame
/// times, and takes one picture (`<dir>/count.png`). A measurement: it passes when the run completes.
const COUNT_SETTLE_S: f32 = 4.;
const COUNT_S: f32 = 60.;
/// A run that has not counted its minute after this many frames ends with what it has (a minute is about 14000).
const COUNT_FRAME_CAP: u32 = 24_000;
/// `--roam-smoke fish <dir>`: where the strip's pictures go.
fn fish_args() -> &'static Option<PathBuf> {
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let a: Vec<String> = std::env::args().collect();
        // The pictures go where the run was told, else beside the game (the smoke set's run folder).
        a.iter().position(|x| x == "--roam-smoke").and_then(|i| a.get(i + 2)).map(PathBuf::from).or_else(|| std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("fish-stills"))))
    })
}
static COUNT_ARGS: std::sync::OnceLock<(String, bool, Option<PathBuf>)> = std::sync::OnceLock::new();
fn count_args() -> &'static (String, bool, Option<PathBuf>) {
    COUNT_ARGS.get_or_init(|| {
        let a: Vec<String> = std::env::args().collect();
        let i = a.iter().position(|x| x == "--roam-smoke").unwrap_or(0);
        let at = |n: usize| a.get(i + n).cloned();
        (at(2).unwrap_or_else(|| "route1".into()), at(3).as_deref() != Some("small"), at(4).map(PathBuf::from))
    })
}

/// The strip's six pictures, in order, and how long the cast has stood in its phase.
const FISH_STILLS: [&str; 6] = ["cast", "dots-a", "dots-b", "bite", "hook", "battle"];
#[derive(Default)]
struct FishStats {
    /// The rod is in the bag; the player has turned to land once; FireRed's refusal was shown, and the line shown.
    gave: bool,
    turned: bool,
    refused: bool,
    refusal: String,
    /// The cell and the direction of the water the player stands at, and the BAG keys' step and wait (frames).
    spot: Option<(Cell, Cell)>,
    step: u8,
    wait: u32,
    /// The fished battle's kind and level are in the old rod's slots.
    catch_ok: Option<bool>,
    taken: usize,
    phase: super::fishing_scene::Phase,
    since: f32,
    pressed_at: Option<f32>,
}

/// What the DIG run saw.
#[derive(Default)]
struct DigStats {
    gave: bool,
    /// 0 walking into the cave, 1 the keys in the cave, 2 landed (waiting for the field to let him go), 3 the keys in the CENTER, 4 done.
    phase: u8,
    step: u8,
    wait: u32,
    /// The Pokemon's scene was drawn, the spin turned him to three facings, he rose, and where he landed.
    saw_scene: bool,
    facings: std::collections::HashSet<(i32, i32)>,
    peak_lift: f32,
    landed: Option<(String, Cell)>,
    landed_at: f32,
    free_after: Option<bool>,
    /// In the CENTER: the card's note (FireRed's refusal) and whether he stayed where he was.
    refusal: String,
    stayed: bool,
}

#[derive(Default)]
struct EscStats {
    gave: bool,
    /// 0 walking into the cave, 1 the rope in the cave, 2 the rope in the CENTER, 3 done.
    phase: u8,
    step: u8,
    wait: u32,
    line: String,
    ropes_before: u16,
    ropes_after: Option<u16>,
    facings: std::collections::HashSet<(i32, i32)>,
    landed: Option<(String, Cell)>,
    refusal: String,
    refused: bool,
    ropes_end: Option<u16>,
    /// When he landed (seconds), and whether the field has let him go four seconds later.
    landed_at: f32,
    free_after: Option<bool>,
    /// The strip's pictures taken, the phase last seen and how long it has stood (seconds).
    taken: usize,
    seen: super::escape_scene::Phase,
    since: f32,
    /// What the lift and the arrival showed: the highest the model was, and that it came down to the ground.
    peak_lift: f32,
    came_down: bool,
    /// Rendered frames the game's time stays held while a picture lands.
    hold: u32,
}

const ESC_STILLS: [&str; 6] = ["line", "spin", "lift", "arrive-high", "arrive-spin", "landed"];
/// `--roam-smoke escape <dir>`: where the strip's pictures go.
fn esc_args() -> &'static Option<PathBuf> {
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let a: Vec<String> = std::env::args().collect();
        // The pictures go where the run was told, else beside the game (the smoke set's run folder).
        a.iter().position(|x| x == "--roam-smoke").and_then(|i| a.get(i + 2)).map(PathBuf::from).or_else(|| std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("escape-stills"))))
    })
}

#[derive(Default)]
struct CountStats {
    frames: u32,
    sum: u64,
    peak: usize,
    out_sum: u64,
    out_peak: usize,
    out_frames: u32,
    ms: Vec<f32>,
    shot: bool,
    /// Frames spent in a battle (a touch starts one), and whether the run ended on its frame cap, not its minute.
    battle_frames: u32,
    capped: bool,
    patch_size: usize,
    stand: Option<Cell>,
    /// `--roam-aura-close` (SZ-4): 0 looking for an XL and an XS Pokemon near each other, 1 the player placed 3 to 4 tiles from both and
    /// the camera settling (frames waited), 2 the picture taken and its facts noted.
    close: u8,
    close_wait: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Mode {
    #[default]
    Route1,
    Route22,
    Steps,
    /// Route 1 with roaming off: the frame-time baseline (design test 16).
    Baseline,
    /// The Route 1 checks on Mt. Moon 1F.
    MtMoon,
    /// Mt. Moon 1F with roaming off.
    MtMoonBaseline,
    /// The felt-hitch walk, Route 1 to Route 22 (D-34).
    Hitch,
    /// Moving pictures of a walk (walk_stills.rs): its own driver and result.
    Stills,
    /// Pictures of a scene that walks the player (script_stills.rs): its own driver and result.
    ScriptWalk,
    /// What a player sees: the counts of a minute in one place (BL-3252).
    Count,
    /// Pictures of a person talked to, through the game's own path (talk_stills.rs): its own driver and result.
    Talk,
    /// The ESCAPE ROPE through the player's own keys (BL-3258): walks from Route 4 into Mt. Moon, opens the BAG, uses the rope
    /// (the line, the spin, the warp to the cave's door), then tries it in the POKeMON CENTER (FireRed's refusal).
    Escape,
    /// The strip of fishing (BL-3256): `--roam-smoke fish <dir>` casts the OLD ROD at Viridian City's pond until it has six
    /// pictures (the cast, two moments of the dots, the bite, the line, the battle); `<dir>/fish-NN-<name>.png`.
    Fish,
    /// DIG through the player's own keys (0.13.0 T-6): walks from Route 4 into Mt. Moon, opens the START MENU, the POKeMON screen and the first
    /// Pokemon's card, chooses DIG (the Pokemon's scene, then the spin, the lift, the warp and the arrival at the cave's door) and, in the
    /// POKeMON CENTER, chooses it again (FireRed's "Can't use that here.").
    Dig,
}

/// The felt-hitch walk: map and seconds on it.
const HITCH_LEGS: [(&str, f32); 3] = [("route1", 15.), ("viridian", 5.), ("route22", 15.)];
/// A frame this long while walking is felt.
const HITCH_MS: f32 = 25.;

impl Mode {
    pub fn parse(arg: Option<&str>) -> Self {
        match arg {
            Some("route22") => Self::Route22,
            Some("steps") => Self::Steps,
            Some("baseline") => Self::Baseline,
            Some("mtmoon") => Self::MtMoon,
            Some("mtmoon-baseline") => Self::MtMoonBaseline,
            Some("hitch") => Self::Hitch,
            Some("stills") => Self::Stills,
            Some("script-walk") => Self::ScriptWalk,
            Some("count") => Self::Count,
            Some("fish") => Self::Fish,
            Some("talk") => Self::Talk,
            Some("escape") => Self::Escape,
            Some("dig") => Self::Dig,
            _ => Self::Route1,
        }
    }
    fn map(self) -> &'static str {
        match self {
            Self::Route22 => "route22",
            Self::MtMoon | Self::MtMoonBaseline => "mt_moon_1f",
            Self::Count => count_args().0.as_str(),
            Self::Escape | Self::Dig => "route4",
            Self::Fish => "viridian",
            _ => "route1",
        }
    }
    /// Roaming is off in this mode (a frame-time baseline).
    pub fn baseline(self) -> bool {
        matches!(self, Self::Baseline | Self::MtMoonBaseline)
    }
}

#[derive(Default, PartialEq, Clone, Copy, Debug)]
enum Stage {
    #[default]
    Starter,
    Watch,
    Touch,
    Battle,
    After,
    Walk,
    Count,
    Escape,
    Fish,
    Dig,
}

#[derive(Resource, Default)]
pub(super) struct RoamSmoke {
    result: Option<PathBuf>,
    mode: Mode,
    stage: Stage,
    frame: u32,
    /// The frames in which nothing was loading: `frame` counts these only (smoke_clock.rs, D-946).
    clock: super::smoke_clock::Frames,
    stage_frames: u32,
    seconds: f32,
    first_seen: Option<f32>,
    moved: bool,
    bad_ground: Vec<String>,
    target: Option<(u32, String, u8)>,
    fought: Option<(String, u16)>,
    music: Option<&'static str>,
    gone_after: bool,
    second_battle: bool,
    strip: Option<(Cell, Cell)>,
    steps: u32,
    last: Option<Cell>,
    roaming_battles: u32,
    step_battles: u32,
    markers_used: bool,
    battle_seen: bool,
    /// Frames a roaming Pokémon was out of the grass before its model was ready (must stay 0).
    wandered_unready: u32,
    /// Design test 16: frame time and roaming cost while watching.
    watch_frames: u32,
    frame_ms_sum: f32,
    roamers_sum: u32,
    cost_us_sum: f32,
    /// Design test 17: frames a walking roaming Pokémon was drawn where it was the frame before.
    drawn_last: std::collections::HashMap<u32, [f32; 2]>,
    wander_frames: u32,
    wander_still: u32,
    done: Option<bool>,
    notes: Vec<String>,
    /// The felt-hitch walk: leg, seconds on it, seconds since a cut or a battle, frame counts.
    leg: usize,
    leg_time: f32,
    calm: f32,
    hitch_frames: u32,
    hitch_over: u32,
    hitch_worst: f32,
    all_over: u32,
    was_battle: bool,
    count: CountStats,
    esc: EscStats,
    fish: FishStats,
    dig: DigStats,
}

/// Two grass tiles one above the other on the map, for walking up and down.
fn strip_on(map: &firered_native_prototype::Map) -> Option<(Cell, Cell)> {
    for y in 2..map.height() as i32 - 3 {
        for x in 2..map.width() as i32 - 2 {
            let (a, b) = (Cell(x, y), Cell(x, y + 1));
            if roam::eligible(map, a) && roam::eligible(map, b) {
                return Some((a, b));
            }
        }
    }
    None
}

impl RoamSmoke {
    pub fn new(enabled: bool, mode: Mode, result: PathBuf) -> Self {
        Self { result: enabled.then_some(result), mode, ..default() }
    }
}

fn set_stage(sm: &mut RoamSmoke, stage: Stage) {
    sm.stage = stage;
    sm.stage_frames = 0;
}

/// `--roam-aura-close` (SZ-4): the aura as a player meets it. Finds an XL (red) and an XS (blue) Pokemon (`--roam-force-size`) near each other, stands
/// the player on open ground 3 to 4 tiles from both, lets the field camera settle behind him and takes one picture (`<dir>/close.png`) at the
/// game's own field camera. A fact is noted: the distances.
fn aura_close(sm: &mut RoamSmoke, s: &mut Simulation, roamers: &roaming::Roamers, commands: &mut Commands) {
    let map = s.game.map.clone();
    match sm.count.close {
        0 => {
            let ready = |r: &roam::Roamer| !matches!(r.phase, roam::Phase::Emerging | roam::Phase::Leaving) && roamers.entity(r.id).is_some();
            let dist = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
            let (mut reds, mut blues) = (Vec::new(), Vec::new());
            for r in &roamers.state.roamers {
                if ready(r) {
                    match roamers.auras().iter().find(|(id, _)| *id == r.id).map(|(_, a)| *a) {
                        Some(firered_native_prototype::size::Aura::Red) => reds.push(r),
                        Some(firered_native_prototype::size::Aura::Blue) => blues.push(r),
                        None => {}
                    }
                }
            }
            let pair = reds.iter().flat_map(|a| blues.iter().map(move |b| (*a, *b))).min_by(|(a, b), (c, d)| dist(a.pos(), b.pos()).total_cmp(&dist(c.pos(), d.pos())));
            let Some((a, b)) = pair else { return };
            if dist(a.pos(), b.pos()) > 6. {
                return;
            }
            let m = s.world.map(&map);
            let centre = a.pos();
            let mut best: Option<(f32, Cell)> = None;
            for dx in -6i32..=6 {
                for dy in -6i32..=6 {
                    let c = Cell(centre[0].round() as i32 + dx, centre[1].round() as i32 + dy);
                    if !m.walkable(c) {
                        continue;
                    }
                    let p = [c.0 as f32, c.1 as f32];
                    let (da, db) = (dist(p, a.pos()), dist(p, b.pos()));
                    if da < 3. || db < 3. || da > 4.5 || db > 4.5 {
                        continue;
                    }
                    let score = (da - 3.5).abs() + (db - 3.5).abs();
                    if best.is_none_or(|(s0, _)| score < s0) {
                        best = Some((score, c));
                    }
                }
            }
            let Some((_, c)) = best else { return };
            let p = [c.0 as f32, c.1 as f32];
            sm.notes.push(format!("close: player at {:?}, XL {} tiles away, XS {} tiles away, the two {:.1} apart", c, dist(p, a.pos()), dist(p, b.pos()), dist(a.pos(), b.pos())));
            s.place(&map, c, None);
            sm.count.close = 1;
            sm.count.close_wait = 0;
        }
        1 => {
            sm.count.close_wait += 1;
            if sm.count.close_wait == 120 {
                if let Some(dir) = count_args().2.clone() {
                    let _ = std::fs::create_dir_all(&dir);
                    crate::flat_check::shoot(commands, dir.join("close.png"));
                }
                sm.notes.push(format!("close: picture taken, auras {:?}", roamers.auras()));
            }
            if sm.count.close_wait == 200 {
                sm.count.close = 2;
            }
        }
        _ => {}
    }
}

/// Plays the keyboard and moves the player for each stage.
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut sm: ResMut<RoamSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    battle: Res<battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
    roamers: Res<roaming::Roamers>,
    time: Res<Time>,
    mut fishing: ResMut<super::fishing_scene::FishingScene>,
    (bag, menu, team): (Res<super::bag_screen::BagScreen>, Res<super::start_menu::StartMenu>, Res<super::team_screen::Team>),
    mut commands: Commands,
    loading: super::smoke_clock::Loading,
) {
    if sm.result.is_none() || sm.done.is_some() || matches!(sm.mode, Mode::Stills | Mode::ScriptWalk | Mode::Talk) {
        return;
    }
    // The frame bounds count the game's own frames: a frame with files or people still loading is not one (smoke_clock.rs, D-946).
    if !sm.clock.counts(loading.pending(), "scene files and people") {
        return;
    }
    sm.frame = sm.clock.counted;
    sm.stage_frames += 1;
    for k in [KeyCode::Digit1, KeyCode::Digit5, KeyCode::Escape, KeyCode::Space, KeyCode::ArrowUp, KeyCode::ArrowDown] {
        keys.release(k);
    }
    // In any battle: run away, then leave the battle screen.
    if battle.active {
        // The opening's and the ending's lines wait for the button as a player gives it (A, Space): pressed
        // the way the battle-flow smoke does, whenever the buttons are not up.
        if director.directing() && !director.choosing() {
            if sm.stage_frames % 8 == 0 {
                keys.press(KeyCode::Space);
            }
            return;
        }
        if battle.battle.fled || battle.battle.winner.is_some() {
            if sm.stage_frames % 6 == 0 {
                keys.press(KeyCode::Escape);
            }
        } else if sm.stage_frames % 10 == 0 {
            keys.press(KeyCode::Digit5);
        }
        return;
    }
    match sm.stage {
        Stage::Starter => {
            if session.state.party.is_empty() {
                if sm.frame > 10 {
                    keys.press(KeyCode::Digit1);
                }
                return;
            }
            let map = sm.mode.map();
            if sm.mode == Mode::Dig {
                // Route 4, one step south of the cave's mouth, facing north; the POKeMON CENTER's refusal comes last.
                s.place("route4", Cell(19, 6), Some(Cell(0, -1)));
                s.game.elevation = s.world.map("route4").elevation(Cell(19, 6));
                sm.dig.wait = 40;
                set_stage(&mut sm, Stage::Dig);
                return;
            }
            if sm.mode == Mode::Escape {
                // The POKeMON CENTER first (the refusal), then Route 4, one step south of the cave's mouth, facing north.
                let center = "route4_center";
                let at = s.world.map(center).spawn;
                s.place(center, at, None);
                sm.esc.phase = 2;
                sm.esc.wait = 40;
                set_stage(&mut sm, Stage::Escape);
                return;
            }
            if sm.mode == Mode::Fish {
                // Stand on land where FireRed's CanFish accepts the cell in front (Viridian City's pond), facing the water.
                let found = {
                    let m = s.world.map(map);
                    let mut found = None;
                    for y in 0..m.height() as i32 {
                        for x in 0..m.width() as i32 {
                            for d in [Cell(0, -1), Cell(1, 0), Cell(-1, 0), Cell(0, 1)] {
                                let at = Cell(x, y);
                                // Open ground behind him for the camera: no tree within three cells, the three cells behind walkable.
                                let trees = m.tree_metatiles.as_deref().unwrap_or(&[]);
                                let tree_near = (-3..=3).any(|dx| (-3..=3).any(|dy| trees.contains(&(m.cell(Cell(at.0 + dx, at.1 + dy)) & 0x3ff))));
                                let open = m.props.iter().all(|p| (p.at.0 - at.0).abs().max((p.at.1 - at.1).abs()) > 3)
                                    && !tree_near
                                    && (1..=3).all(|n| m.walkable(Cell(at.0 - d.0 * n, at.1 - d.1 * n)));
                                if found.is_none() && open && m.walkable(at) && !roam::eligible(m, at) && m.elevation(at) == 3
                                    && firered_native_prototype::fishing::can_fish(&s.world, map, at, d, 3)
                                {
                                    found = Some((at, d));
                                }
                            }
                        }
                    }
                    found
                };
                let Some((at, facing)) = found else { return };
                s.place(map, at, Some(facing));
                s.game.elevation = 3;
                sm.fish.spot = Some((at, facing));
                set_stage(&mut sm, Stage::Fish);
                return;
            }
            if sm.mode == Mode::Count {
                let m = s.world.map(map);
                let g = roam::grounds(m);
                let big = count_args().1;
                let pick = if big {
                    g.sizes.iter().enumerate().max_by_key(|(i, n)| (**n, std::cmp::Reverse(*i)))
                } else {
                    g.sizes.iter().enumerate().filter(|(_, n)| **n >= roam::MIN_PATCH).min_by_key(|(i, n)| (**n, *i))
                };
                let Some((patch, &size)) = pick else { return };
                let mut cells: Vec<Cell> = g.patch_of.iter().filter(|(_, p)| **p == patch).map(|(c, _)| *c).collect();
                cells.sort_unstable_by_key(|c| (c.1, c.0));
                let n = cells.len() as i32;
                let (mx, my) = (cells.iter().map(|c| c.0).sum::<i32>() / n, cells.iter().map(|c| c.1).sum::<i32>() / n);
                let middle = *cells.iter().min_by_key(|c| (c.0 - mx).abs() + (c.1 - my).abs()).unwrap_or(&cells[0]);
                // A small patch grows nothing within 4 cells of the player: stand 6 to 9 cells off, on plain ground.
                let stand = if big {
                    middle
                } else {
                    (6..=9)
                        .flat_map(|r| (-r..=r).flat_map(move |dx| (-r..=r).map(move |dy| (r, dx, dy))))
                        .map(|(r, dx, dy)| (r, Cell(middle.0 + dx, middle.1 + dy)))
                        .find(|(r, c)| (c.0 - middle.0).abs().max((c.1 - middle.1).abs()) == *r && m.walkable(*c) && !roam::eligible(m, *c))
                        .map_or(middle, |(_, c)| c)
                };
                sm.count.patch_size = size;
                sm.count.stand = Some(stand);
                s.place(map, stand, None);
                set_stage(&mut sm, Stage::Count);
                return;
            }
            let strip = {
                let m = s.world.map(map);
                let mut found = None;
                for y in 2..m.height() as i32 - 3 {
                    for x in 2..m.width() as i32 - 2 {
                        let (a, b) = (Cell(x, y), Cell(x, y + 1));
                        if roam::eligible(m, a) && roam::eligible(m, b) && found.is_none() {
                            found = Some((a, b));
                        }
                    }
                }
                found
            };
            let Some(strip) = strip else { return };
            sm.strip = Some(strip);
            s.game.map = map.into();
            s.game.position = strip.0;
            s.game.motion = None;
            s.dirty = true;
            let next = if matches!(sm.mode, Mode::Steps | Mode::Hitch) { Stage::Walk } else { Stage::Watch };
            set_stage(&mut sm, next);
            sm.calm = 0.;
        }
        Stage::Watch => {
            sm.seconds += time.delta_secs();
            if sm.seconds > 8. {
                set_stage(&mut sm, Stage::Touch);
            }
        }
        Stage::Touch => {
            // Step onto a roaming Pokémon that can be touched (not emerging or leaving).
            if sm.target.is_none() {
                if let Some(r) = roamers.state.roamers.iter().find(|r| matches!(r.phase, roam::Phase::Pause | roam::Phase::Notice)) {
                    sm.target = Some((r.id, r.species.clone(), r.level));
                    s.game.position = r.cell;
                    s.game.motion = None;
                }
            }
        }
        Stage::Walk => {
            if sm.mode == Mode::Hitch {
                sm.leg_time += time.delta_secs();
                if sm.leg_time > HITCH_LEGS[sm.leg.min(HITCH_LEGS.len() - 1)].1 {
                    sm.leg += 1;
                    sm.leg_time = 0.;
                    sm.calm = 0.;
                    let Some(&(map, _)) = HITCH_LEGS.get(sm.leg) else { return };
                    sm.strip = strip_on(s.world.map(map));
                    let cell = sm.strip.map_or_else(|| s.world.map(map).spawn, |st| st.0);
                    s.place(map, cell, None);
                    sm.last = None;
                    return;
                }
            }
            let Some((top, _)) = sm.strip else { return };
            let here = s.game.position;
            if sm.last.is_some_and(|l| l != here) {
                sm.steps += 1;
            }
            sm.last = Some(here);
            if !s.game.busy() {
                keys.press(if here == top { KeyCode::ArrowDown } else { KeyCode::ArrowUp });
            }
        }
        Stage::Count => {
            sm.seconds += time.delta_secs();
            if std::env::args().any(|a| a == "--roam-aura-close") && sm.seconds >= 6. && !battle.active {
                aura_close(&mut sm, &mut s, &roamers, &mut commands);
            }
        }
        Stage::Escape => {
            sm.seconds += time.delta_secs();
            let now = sm.seconds;
            let rope = session.data.ids["ITEM_ESCAPE_ROPE"];
            if !sm.esc.gave {
                let persistence::Session { data, state, .. } = &mut *session;
                state.bag.add(data, &mut state.events, rope, 2);
                sm.esc.gave = true;
            }
            let ropes = |session: &persistence::Session| super::bag_screen::items(session, 0).iter().find(|(id, _)| *id == rope).map_or(0, |(_, q)| *q);
            let mut tap = |k: KeyCode| {
                keys.release(k);
                keys.press(k);
            };
            if now < 3. {
                return;
            }
            if sm.esc.phase == 0 {
                if s.game.map == "route4" {
                    // Walking north onto the cave's mouth, as the player does.
                    keys.release(KeyCode::ArrowUp);
                    keys.press(KeyCode::ArrowUp);
                } else if s.game.map == "mt_moon_1f" && !s.game.busy() {
                    sm.esc.phase = 1;
                    sm.esc.step = 0;
                    sm.esc.wait = 40;
                }
                return;
            }
            if sm.esc.phase == 4 {
                // Four seconds on: the field has let him go (the map's entry scripts are over), unless a battle has begun.
                if now - sm.esc.landed_at > 4. {
                    sm.esc.free_after = Some(!s.game.script_locked);
                    sm.esc.phase = 3;
                }
                return;
            }
            if sm.esc.phase >= 3 {
                return;
            }
            // The effect under way: the line, the spin, the warp.
            if sm.esc.step >= 6 && sm.esc.phase == 1 {
                sm.esc.facings.insert((s.game.facing.0, s.game.facing.1));
                if let Some((_, lines, i)) = &s.game.dialogue {
                    sm.esc.line = lines[*i].clone();
                }
                sm.esc.wait = sm.esc.wait.saturating_sub(1);
                // With pictures asked for, the line stays up until its own picture is taken (the Mt. Moon arrival's dark may still hold).
                let line_shot_done = esc_args().is_none() || sm.esc.taken & 1 == 1 || sm.esc.since > 6.;
                if sm.esc.step == 6 && s.game.dialogue.is_some() && sm.esc.wait == 0 && line_shot_done {
                    tap(KeyCode::Space);
                    sm.esc.step = 7;
                } else if sm.esc.step == 7 && s.game.map == "route4" {
                    // Where the warp put him (a trainer may see him afterwards: that is FireRed's own rule).
                    sm.esc.landed = Some((s.game.map.clone(), s.game.position));
                    sm.esc.ropes_after = Some(ropes(&session));
                    sm.esc.landed_at = now;
                    sm.esc.phase = 4;
                }
                return;
            }
            sm.esc.wait = sm.esc.wait.saturating_sub(1);
            if sm.esc.wait > 0 {
                return;
            }
            let has_dex = session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG);
            match sm.esc.step {
                0 => {
                    tap(KeyCode::Enter);
                    sm.esc.step = 1;
                    sm.esc.wait = 20;
                }
                1 => {
                    if !menu.open {
                        sm.esc.step = 0;
                    } else if menu.current(true, has_dex) == Some(super::start_menu::Entry::Bag) {
                        tap(KeyCode::Space);
                        sm.esc.step = 2;
                        sm.esc.wait = 20;
                    } else {
                        tap(KeyCode::ArrowDown);
                        sm.esc.wait = 8;
                    }
                }
                2 => {
                    if bag.open && bag.pocket != 0 {
                        tap(KeyCode::KeyQ);
                        sm.esc.wait = 8;
                    } else if bag.open {
                        sm.esc.step = 3;
                    }
                }
                3 => {
                    let want = super::bag_screen::items(&session, 0).iter().position(|(id, _)| *id == rope).unwrap_or(0);
                    let at = bag.cursors[0];
                    if at < want {
                        tap(KeyCode::ArrowDown);
                        sm.esc.wait = 6;
                    } else if at > want {
                        tap(KeyCode::ArrowUp);
                        sm.esc.wait = 6;
                    } else {
                        tap(KeyCode::Space);
                        sm.esc.step = 4;
                        sm.esc.wait = 10;
                    }
                }
                4 => {
                    // USE.
                    tap(KeyCode::Space);
                    sm.esc.step = 5;
                    sm.esc.wait = 15;
                }
                5 => {
                    if let super::bag_screen::Mode::Message(m) = &bag.mode {
                        // In the CENTER: FireRed's refusal, nothing used up; then out of the menus and on to Route 4.
                        sm.esc.refused = m.contains("isn't the time to use that");
                        sm.esc.refusal = m.clone();
                        sm.esc.ropes_end = Some(ropes(&session));
                        sm.esc.ropes_before = ropes(&session);
                        sm.esc.step = 8;
                        sm.esc.wait = 10;
                    } else if !bag.open && sm.esc.phase == 1 {
                        sm.esc.step = 6;
                        sm.esc.wait = 40;
                    }
                }
                8 => {
                    if bag.open || menu.open {
                        tap(KeyCode::ShiftLeft);
                        sm.esc.wait = 12;
                    } else {
                        s.place("route4", Cell(19, 6), Some(Cell(0, -1)));
                        s.game.elevation = s.world.map("route4").elevation(Cell(19, 6));
                        sm.esc.phase = 0;
                        sm.esc.step = 0;
                        sm.esc.wait = 40;
                    }
                }
                _ => {}
            }
        }
        Stage::Dig => {
            // DIG through the player's own keys: the START MENU, POKeMON, the first Pokemon's card, the entry after SUMMARY (its field move).
            sm.seconds += time.delta_secs();
            let now = sm.seconds;
            if !sm.dig.gave {
                let dig = session.data.ids["MOVE_DIG"];
                if let Some(m) = session.state.party.get_mut(0) {
                    m.moves[3] = dig;
                    sm.dig.gave = true;
                }
                return;
            }
            let mut tap = |k: KeyCode| {
                keys.release(k);
                keys.press(k);
            };
            if now < 3. {
                return;
            }
            match sm.dig.phase {
                0 => {
                    // Walking north onto the cave's mouth, as the player does.
                    if s.game.map == "route4" {
                        keys.release(KeyCode::ArrowUp);
                        keys.press(KeyCode::ArrowUp);
                    } else if s.game.map == "mt_moon_1f" && !s.game.busy() {
                        sm.dig.phase = 1;
                        sm.dig.step = 0;
                        sm.dig.wait = 40;
                    }
                    return;
                }
                2 => {
                    // Four seconds after landing: the field has let him go (the map's entry scripts are over).
                    if now - sm.dig.landed_at > 4. {
                        sm.dig.free_after = Some(!s.game.script_locked);
                        let center = "route4_center";
                        // One cell in from the door (the spawn is the door's own cell: standing on it is leaving by it).
                        let at = s.world.map(center).spawn;
                        s.place(center, Cell(at.0, at.1 - 1), Some(Cell(0, -1)));
                        sm.dig.phase = 3;
                        sm.dig.step = 0;
                        sm.dig.wait = 60;
                    }
                    return;
                }
                4 => return,
                _ => {}
            }
            // Phases 1 (in the cave) and 3 (in the CENTER) press the same keys.
            sm.dig.wait = sm.dig.wait.saturating_sub(1);
            if sm.dig.wait > 0 {
                return;
            }
            let has_dex = session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG);
            match sm.dig.step {
                0 => {
                    tap(KeyCode::Enter);
                    sm.dig.step = 1;
                    sm.dig.wait = 20;
                }
                1 => {
                    if !menu.open {
                        sm.dig.step = 0;
                    } else if menu.current(true, has_dex) == Some(super::start_menu::Entry::Pokemon) {
                        tap(KeyCode::Space);
                        sm.dig.step = 2;
                        sm.dig.wait = 40;
                    } else {
                        tap(KeyCode::ArrowDown);
                        sm.dig.wait = 8;
                    }
                }
                2 => {
                    // A on the first Pokemon: its card.
                    tap(KeyCode::Space);
                    sm.dig.step = 3;
                    sm.dig.wait = 25;
                }
                3 => {
                    // One to the right of SUMMARY: DIG, the field move after it (field_move.rs).
                    tap(KeyCode::ArrowRight);
                    sm.dig.step = 4;
                    sm.dig.wait = 15;
                }
                4 => {
                    tap(KeyCode::Space);
                    sm.dig.step = 5;
                    sm.dig.wait = 20;
                }
                _ => {
                    if sm.dig.phase == 1 {
                        if s.game.map == "route4" {
                            sm.dig.landed = Some((s.game.map.clone(), s.game.position));
                            sm.dig.landed_at = now;
                            sm.dig.phase = 2;
                        }
                    } else {
                        // In the CENTER the card stays open with FireRed's refusal, and he stays where he is.
                        sm.dig.refusal = team.note.clone().unwrap_or_default();
                        sm.dig.stayed = s.game.map == "route4_center" && team.open;
                        sm.dig.phase = 4;
                    }
                }
            }
        }
        Stage::Fish => {
            // The strip goes through the player's own keys: the START MENU, the BAG's KEY ITEMS, the OLD ROD, USE. First
            // facing land (FireRed's refusal), then facing the water (the cast), again after a cast that did not bite.
            use super::fishing_scene::Phase;
            let now = sm.seconds + time.delta_secs();
            sm.seconds = now;
            let rod = session.data.ids["ITEM_OLD_ROD"];
            if !sm.fish.gave {
                // The rod is in the bag, as the fishing guru's script puts it there.
                let persistence::Session { data, state, .. } = &mut *session;
                state.bag.add(data, &mut state.events, rod, 1);
                sm.fish.gave = true;
            }
            let mut tap = |k: KeyCode| {
                keys.release(k);
                keys.press(k);
            };
            if fishing.busy() || fishing.phase != Phase::Idle {
                // A cast is out: the line waits for a press, given a moment after it is shown.
                if matches!(fishing.phase, Phase::OnHook | Phase::NoBite) {
                    let since = sm.fish.since;
                    if since > 0.9 && sm.fish.pressed_at.is_none_or(|t| now - t > 1.) && sm.fish.taken >= if fishing.phase == Phase::OnHook { 5 } else { 0 } {
                        tap(KeyCode::Space);
                        sm.fish.pressed_at = Some(now);
                    }
                }
                sm.fish.step = 0;
            } else if now > 3. && sm.fish.taken < FISH_STILLS.len() && fishing.casts < 14 {
                sm.fish.wait = sm.fish.wait.saturating_sub(1);
                if sm.fish.wait == 0 {
                    let has_dex = session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG);
                    match sm.fish.step {
                        0 => {
                            if !sm.fish.refused && !sm.fish.turned {
                                if let Some((_, facing)) = sm.fish.spot {
                                    s.game.facing = Cell(-facing.0, -facing.1);
                                }
                                sm.fish.turned = true;
                            }
                            tap(KeyCode::Enter);
                            sm.fish.step = 1;
                            sm.fish.wait = 20;
                        }
                        1 => {
                            if !menu.open {
                                sm.fish.step = 0;
                            } else if menu.current(true, has_dex) == Some(super::start_menu::Entry::Bag) {
                                tap(KeyCode::Space);
                                sm.fish.step = 2;
                                sm.fish.wait = 20;
                            } else {
                                tap(KeyCode::ArrowDown);
                                sm.fish.wait = 8;
                            }
                        }
                        2 => {
                            if bag.open && bag.pocket != 1 {
                                tap(KeyCode::KeyE);
                                sm.fish.wait = 8;
                            } else if bag.open {
                                sm.fish.step = 3;
                            }
                        }
                        3 => {
                            let want = super::bag_screen::items(&session, 1).iter().position(|(id, _)| *id == rod).unwrap_or(0);
                            let at = bag.cursors[1];
                            if at < want {
                                tap(KeyCode::ArrowDown);
                                sm.fish.wait = 6;
                            } else if at > want {
                                tap(KeyCode::ArrowUp);
                                sm.fish.wait = 6;
                            } else {
                                tap(KeyCode::Space);
                                sm.fish.step = 4;
                                sm.fish.wait = 10;
                            }
                        }
                        4 => {
                            // USE.
                            tap(KeyCode::Space);
                            sm.fish.step = 5;
                            sm.fish.wait = 15;
                        }
                        5 => {
                            if let super::bag_screen::Mode::Message(m) = &bag.mode {
                                // FireRed's refusal facing land, as the BAG says it.
                                sm.fish.refused |= m.contains("isn't the time to use that");
                                sm.fish.refusal = m.clone();
                                tap(KeyCode::ShiftLeft);
                                sm.fish.step = 6;
                                sm.fish.wait = 10;
                            } else if !bag.open {
                                sm.fish.step = 0;
                            }
                        }
                        _ => {
                            // Out of the BAG and the menu again, then facing the water.
                            if bag.open || menu.open {
                                tap(KeyCode::ShiftLeft);
                                sm.fish.wait = 12;
                            } else {
                                if let Some((_, facing)) = sm.fish.spot {
                                    s.game.facing = facing;
                                }
                                sm.fish.step = 0;
                                sm.fish.wait = 20;
                            }
                        }
                    }
                }
            }
        }
        Stage::Battle | Stage::After => {}
    }
}

/// Watches the outcome and writes the result.
#[allow(clippy::too_many_arguments)]
pub(super) fn check(
    mut sm: ResMut<RoamSmoke>,
    s: Res<Simulation>,
    battle: Res<battle_screen::Screen>,
    roamers: Res<roaming::Roamers>,
    music: Res<music::Music>,
    session: Res<persistence::Session>,
    markers: Query<&roaming::Marker>,
    characters: Query<&super::models::Character>,
    time: Res<Time>,
    warmer: Res<super::models::Warmer>,
    mut exit: MessageWriter<AppExit>,
    mut commands: Commands,
    escape: Res<super::escape_scene::EscapeScene>,
    (fishing, field, mut vtime, fade): (Res<super::fishing_scene::FishingScene>, Res<super::field_screen::Field>, ResMut<Time<Virtual>>, Res<super::fade::Fade>),
) {
    let Some(path) = sm.result.clone() else { return };
    if sm.done.is_some() || matches!(sm.mode, Mode::Stills | Mode::ScriptWalk | Mode::Talk) {
        return;
    }
    let map = s.world.map(&s.game.map);
    if sm.mode == Mode::Hitch && sm.stage == Stage::Walk {
        // Felt hitches: frames over 25 ms while walking, not in a battle nor just after a cut or one.
        let ms = time.delta_secs() * 1000.;
        sm.calm += time.delta_secs();
        if battle.active || sm.was_battle != battle.active {
            sm.calm = 0.;
        }
        sm.was_battle = battle.active;
        if ms > HITCH_MS {
            sm.all_over += 1;
        }
        if sm.calm > 0.5 {
            sm.hitch_frames += 1;
            if ms > HITCH_MS {
                sm.hitch_over += 1;
                if sm.notes.len() < 40 {
                    let note = format!("{:.0} ms on {} after {:.1} s", ms, s.game.map, sm.leg_time);
                    sm.notes.push(note);
                }
            }
            sm.hitch_worst = sm.hitch_worst.max(ms);
        }
    }
    if sm.stage == Stage::Watch && s.game.map == sm.mode.map() {
        sm.watch_frames += 1;
        sm.frame_ms_sum += time.delta_secs() * 1000.;
        sm.roamers_sum += roamers.state.roamers.len() as u32;
        sm.cost_us_sum += roamers.cost_us;
        let mut now = std::collections::HashMap::new();
        for r in &roamers.state.roamers {
            if let Some((pos, _)) = roamers.drawn(r.id) {
                if r.moving() && r.progress > 0.05 && r.progress < 0.95 {
                    if let Some(&last) = sm.drawn_last.get(&r.id) {
                        sm.wander_frames += 1;
                        if (pos[0] - last[0]).abs() < 1e-5 && (pos[1] - last[1]).abs() < 1e-5 {
                            sm.wander_still += 1;
                        }
                    }
                }
                now.insert(r.id, pos);
            }
        }
        sm.drawn_last = now;
    }
    if s.game.map == sm.mode.map() {
        for r in &roamers.state.roamers {
            // D-14: a roaming Pokémon stays in the grass until its model is ready.
            if !matches!(r.phase, roam::Phase::Emerging)
                && roamers.entity(r.id).and_then(|e| characters.get(e).ok()).is_some_and(|ch| !ch.ready)
            {
                sm.wandered_unready += 1;
            }
            let ok = |c| roamers.state.outside_ok(map, r, c); // grass, or plain ground within 2 steps of its patch (BL-3216)
            if !ok(r.cell) || !ok(r.from) {
                // BUG-c7b2fd22 (C05): the ground rule reads the world's live map, where a person standing on a cell makes it not ground; name that cause
                // (the Pokémon and the person on one cell) apart from a cell that really is bad ground.
                let person = field.actors.actors.iter().find(|a| a.present && (a.covers(r.cell) || a.covers(r.from)));
                sm.bad_ground.push(match person {
                    Some(a) => format!("{} at {:?} (from {:?}): a person on the Pokémon's cell: the person {} at {:?}", r.species, r.cell, r.from, a.object.local_id, a.at),
                    None => format!("{} at {:?}: bad ground", r.species, r.cell),
                });
            }
            if r.moving() {
                sm.moved = true;
            }
        }
        if sm.mode == Mode::Count && battle.active {
            sm.count.battle_frames += 1;
        }
        if sm.mode == Mode::Count && sm.stage == Stage::Count && sm.seconds >= COUNT_SETTLE_S && !battle.active {
            let n = roamers.state.roamers.len();
            let out = roamers
                .state
                .roamers
                .iter()
                .filter(|r| !matches!(r.phase, roam::Phase::Emerging | roam::Phase::Leaving) && !roam::eligible(map, r.cell))
                .count();
            let secs = sm.seconds;
            let c = &mut sm.count;
            c.frames += 1;
            c.sum += n as u64;
            c.peak = c.peak.max(n);
            c.out_sum += out as u64;
            c.out_peak = c.out_peak.max(out);
            c.out_frames += u32::from(out > 0);
            c.ms.push(time.delta_secs() * 1000.);
            if !c.shot && secs >= COUNT_SETTLE_S + COUNT_S / 2. {
                sm.count.shot = true;
                sm.notes.push(format!("auras at the picture: {:?}", roamers.auras()));
                if let Some(dir) = count_args().2.clone() {
                    let _ = std::fs::create_dir_all(&dir);
                    crate::flat_check::shoot(&mut commands, dir.join("count.png"));
                }
            }
        }
        if !roamers.state.roamers.is_empty() && sm.first_seen.is_none() && sm.stage != Stage::Starter {
            sm.first_seen = Some(sm.seconds);
        }
        if !markers.is_empty() {
            sm.markers_used = true;
        }
    }
    if battle.active && battle.integrated {
        if !sm.battle_seen {
            sm.battle_seen = true;
            // A battle with no roaming Pokémon behind it came from a hidden step roll.
            if roamers.in_battle.is_none() {
                sm.step_battles += 1;
            }
        }
        if roamers.in_battle.is_some() {
            if sm.stage == Stage::Touch || sm.stage == Stage::Watch {
                sm.fought = Some((battle.battle.mons[1].name.clone(), battle.battle.mons[1].level));
                set_stage(&mut sm, Stage::Battle);
            }
            if sm.music.is_none() && music.wanted == Some("battle_wild") {
                sm.music = music.wanted;
            }
        }
    } else {
        sm.battle_seen = false;
    }
    sm.roaming_battles = roamers.battles;
    let error = (!session.error.is_empty()).then(|| session.error.clone());
    let mut finish: Option<bool> = None;
    match sm.mode {
        Mode::Baseline | Mode::MtMoonBaseline => {
            if sm.stage == Stage::Touch {
                finish = Some(roamers.state.roamers.is_empty() && error.is_none());
            }
        }
        Mode::Escape => {
            // The pictures of the effect, in order, each at its moment.
            use super::escape_scene::Phase;
            let dt = time.delta_secs();
            if escape.phase == sm.esc.seen {
                sm.esc.since += dt;
            } else {
                sm.esc.seen = escape.phase;
                sm.esc.since = 0.;
            }
            // A picture lands a few rendered frames after it is asked for, and a hitch lets the scene run on: the game's time is held.
            if sm.esc.hold > 0 {
                sm.esc.hold -= 1;
                if sm.esc.hold == 0 {
                    vtime.unpause();
                }
            }
            let (phase, since, lift) = (escape.phase, sm.esc.since, escape.lift);
            sm.esc.peak_lift = sm.esc.peak_lift.max(lift);
            sm.esc.came_down |= phase == Phase::Land && lift == 0.;
            // A picture is taken once the screen is not under a dark of a map load (the fade draws over everything).
            let clear = fade.alpha() < 0.05;
            // `taken` is a mask: a picture that never comes (its moment under a dark) does not hold the others back.
            let moments = [
                phase == Phase::Line && since > 0.3,
                phase == Phase::Spin && since > 0.45,
                phase == Phase::Lift && lift > 3.5,
                phase == Phase::Land && lift > 3.0,
                phase == Phase::Land && lift == 0. && since > 0.1,
                phase == Phase::Idle && sm.esc.came_down && since > 0.8,
            ];
            let due = moments.iter().enumerate().find(|(i, m)| clear && **m && sm.esc.taken & (1 << i) == 0).map(|(i, _)| i);
            if let Some(i) = due {
                if let Some(dir) = esc_args().clone() {
                    let _ = std::fs::create_dir_all(&dir);
                    let file = format!("escape-{:02}-{}.png", i + 1, ESC_STILLS[i]);
                    crate::flat_check::shoot(&mut commands, dir.join(file));
                    sm.esc.hold = 20;
                    vtime.pause();
                }
                sm.esc.taken |= 1 << i;
            }
            if sm.esc.phase == 3 || sm.frame > 40_000 || error.is_some() {
                let e = &sm.esc;
                let ok = e.line.contains("used the ESCAPE ROPE")
                    && e.ropes_after == Some(e.ropes_before - 1)
                    && e.landed == Some(("route4".to_string(), Cell(19, 6)))
                    && e.facings.len() >= 3
                    && e.refused
                    && e.free_after == Some(true)
                    && e.peak_lift > 5.
                    && e.came_down
                    && e.ropes_end == Some(e.ropes_before);
                let note = format!(
                    "escape: the CENTER's answer {:?} (refused {}), ropes after it {:?}; then in Mt. Moon: line {:?}; ropes {} -> {:?}; {} facings in the spin; landed {:?}; free four seconds after landing {:?}; peak lift {:.2}, came down {}, pictures {:#b}; end state map {} at {:?}, locked {}, battle {}",
                    e.refusal, e.refused, e.ropes_end, e.line, e.ropes_before, e.ropes_after, e.facings.len(), e.landed, e.free_after, e.peak_lift, e.came_down, e.taken, s.game.map, s.game.position, s.game.script_locked, battle.active
                );
                sm.notes.push(note);
                finish = Some(error.is_none() && ok);
            }
        }
        Mode::Dig => {
            use super::escape_scene::Phase;
            let d = &mut sm.dig;
            d.saw_scene |= field.fx.is_some();
            if matches!(escape.phase, Phase::Spin | Phase::Lift) {
                d.facings.insert((s.game.facing.0, s.game.facing.1));
            }
            d.peak_lift = d.peak_lift.max(escape.lift);
            if d.phase >= 4 || sm.frame > 40_000 || error.is_some() {
                let d = &sm.dig;
                let ok = d.saw_scene
                    && d.facings.len() >= 3
                    && d.peak_lift > 5.
                    && d.landed == Some(("route4".to_string(), Cell(19, 6)))
                    && d.free_after == Some(true)
                    && d.refusal.contains("Can't use that here")
                    && d.stayed;
                let note = format!(
                    "dig: the Pokemon's scene {}; {} facings in the spin; peak lift {:.1}; landed {:?}; free four seconds after landing {:?}; in the CENTER the card said {:?}, stayed {}; end state map {} at {:?}, locked {}, battle {}",
                    d.saw_scene, d.facings.len(), d.peak_lift, d.landed, d.free_after, d.refusal, d.stayed, s.game.map, s.game.position, s.game.script_locked, battle.active
                );
                sm.notes.push(note);
                finish = Some(error.is_none() && ok);
            }
        }
        Mode::Fish => {
            // The pictures of the strip, in order, each at its moment of the cast.
            use super::fishing_scene::Phase;
            let dt = time.delta_secs();
            if fishing.phase == sm.fish.phase {
                sm.fish.since += dt;
            } else {
                sm.fish.phase = fishing.phase;
                sm.fish.since = 0.;
            }
            let (phase, since, dots) = (fishing.phase, sm.fish.since, fishing.dots);
            let due = match sm.fish.taken {
                0 => phase == Phase::Cast && since > 0.8,
                1 => phase == Phase::Dots && dots >= 2 && since > 0.05,
                2 => phase == Phase::Dots && dots >= 4 && since > 0.05,
                // The bite and the line come within three frames of each other (Fishing6, 7, 10): the float is under at both.
                3 => phase == Phase::OnHook && since > 0.05,
                4 => phase == Phase::OnHook && since > 0.5,
                5 => phase == Phase::Battle && since > 1.0,
                _ => false,
            };
            if phase == Phase::Battle && sm.fish.catch_ok.is_none() {
                // The kind and level are drawn from this map's old-rod slots.
                let key = firered_native_prototype::fishing::table_key(&s.world, &s.game.map);
                let ok = fishing.last_catch.as_ref().is_some_and(|(species, level)| {
                    field.encounter_data.encounters.get(&key).and_then(|e| e.fishing.as_ref()).is_some_and(|t| {
                        t.rods["old_rod"].slots.iter().map(|&i| &t.slots[i]).any(|sl| &sl.species == species && (sl.min_level..=sl.max_level).contains(level))
                    })
                });
                sm.fish.catch_ok = Some(ok);
            }
            if due {
                if let Some(dir) = fish_args().clone() {
                    let _ = std::fs::create_dir_all(&dir);
                    let file = format!("fish-{:02}-{}.png", sm.fish.taken + 1, FISH_STILLS[sm.fish.taken]);
                    crate::flat_check::shoot(&mut commands, dir.join(file));
                }
                sm.fish.taken += 1;
            }
            if sm.fish.taken >= FISH_STILLS.len() && since > 1.6 || sm.frame > 60_000 || error.is_some() {
                let note = format!(
                    "fishing: {} pictures, {} casts, {} battles; refusal facing land {:?} ({}); the fished battle {:?} in the old rod's slots: {:?}",
                    sm.fish.taken, fishing.casts, fishing.battles, sm.fish.refused, sm.fish.refusal, fishing.last_catch, sm.fish.catch_ok
                );
                sm.notes.push(note);
                finish = Some(error.is_none() && sm.fish.taken == FISH_STILLS.len() && sm.fish.refused && sm.fish.catch_ok == Some(true));
            }
        }
        Mode::Count => {
            if sm.seconds >= COUNT_SETTLE_S + COUNT_S || sm.count.close == 2 || sm.frame > COUNT_FRAME_CAP || error.is_some() {
                sm.count.capped = sm.seconds < COUNT_SETTLE_S + COUNT_S;
                finish = Some(error.is_none() && sm.count.frames > 0 && sm.bad_ground.is_empty());
            }
        }
        Mode::Hitch => {
            if sm.leg >= HITCH_LEGS.len() || sm.frame > 60_000 || error.is_some() {
                finish = Some(sm.leg >= HITCH_LEGS.len() && error.is_none() && sm.bad_ground.is_empty());
            }
        }
        Mode::Steps => {
            if sm.steps >= 500 || sm.frame > 60_000 || error.is_some() {
                finish = Some(sm.steps >= 500 && sm.step_battles == 0 && error.is_none() && sm.bad_ground.is_empty());
            }
        }
        _ => {
            if sm.stage == Stage::Battle && !battle.active && roamers.in_battle.is_none() {
                set_stage(&mut sm, Stage::After);
            }
            if sm.stage == Stage::After {
                if let Some((id, _, _)) = &sm.target {
                    sm.gone_after = roamers.state.get(*id).is_none();
                }
                if battle.active {
                    sm.second_battle = true;
                }
                if sm.stage_frames as f32 * (1. / 60.) > 1.5 || sm.second_battle {
                    let target_ok = match (&sm.target, &sm.fought) {
                        (Some((_, species, level)), Some((name, fought_level))) => {
                            name.eq_ignore_ascii_case(species) && u16::from(*level) == *fought_level
                        }
                        _ => false,
                    };
                    finish = Some(
                        sm.first_seen.is_some_and(|t| t <= 5.)
                            && sm.moved
                            && sm.bad_ground.is_empty()
                            && sm.wandered_unready == 0
                            && target_ok
                            && sm.music == Some("battle_wild")
                            && sm.gone_after
                            && !sm.second_battle
                            && error.is_none()
                            && (sm.mode != Mode::Route22 || sm.markers_used),
                    );
                }
            }
            if sm.frame > 60_000 || error.is_some() {
                finish = Some(false);
            }
        }
    }
    let Some(passed) = finish else { return };
    sm.done = Some(passed);
    let count = (sm.mode == Mode::Count).then(|| {
        let c = &sm.count;
        let mut ms = c.ms.clone();
        ms.sort_by(|a, b| a.total_cmp(b));
        let f = c.frames.max(1) as f32;
        serde_json::json!({
            "map": count_args().0, "spot": if count_args().1 { "big" } else { "small" },
            "patch_cells": c.patch_size, "stand": c.stand.map(|s| [s.0, s.1]), "frames": c.frames,
            "out_mean": c.sum as f32 / f, "out_peak": c.peak,
            "outside_mean": c.out_sum as f32 / f, "outside_peak": c.out_peak,
            "outside_share_of_time": c.out_frames as f32 / f,
            "frame_ms_mean": ms.iter().sum::<f32>() / ms.len().max(1) as f32,
            "frame_ms_p99": ms.get((ms.len() as f32 * 0.99) as usize).copied(),
            "frame_ms_worst": ms.last().copied(), "frames_over_25ms": ms.iter().filter(|m| **m > HITCH_MS).count(),
            "battles": roamers.battles, "battle_frames": c.battle_frames, "ended_on_frame_cap": c.capped,
            "seconds_counted": sm.seconds - COUNT_SETTLE_S,
        })
    });
    let json = serde_json::json!({
        "count": count,
        "passed": passed,
        "mode": format!("{:?}", sm.mode),
        "first_seen_s": sm.first_seen,
        "moved": sm.moved,
        "bad_ground": sm.bad_ground.iter().take(5).collect::<Vec<_>>(),
        "target": sm.target.as_ref().map(|(_, s, l)| format!("{s} Lv{l}")),
        "fought": sm.fought.as_ref().map(|(s, l)| format!("{s} Lv{l}")),
        "music": sm.music,
        "gone_after_battle": sm.gone_after,
        "second_battle_in_grace": sm.second_battle,
        "markers_used": sm.markers_used,
        "steps": sm.steps,
        "step_battles": sm.step_battles,
        "roaming_battles": sm.roaming_battles,
        "frames": sm.frame,
        "frames_wandering_before_model_ready": sm.wandered_unready,
        "watch_frame_ms_mean": sm.frame_ms_sum / sm.watch_frames.max(1) as f32,
        "watch_roamers_mean": sm.roamers_sum as f32 / sm.watch_frames.max(1) as f32,
        "roaming_update_us_mean": sm.cost_us_sum / sm.watch_frames.max(1) as f32,
        "wander_frames": sm.wander_frames,
        "wander_frames_not_moved": sm.wander_still,
        "hitch": (sm.mode == Mode::Hitch).then(|| serde_json::json!({
            "walking_frames": sm.hitch_frames,
            "walking_frames_over_25ms": sm.hitch_over,
            "walking_worst_ms": sm.hitch_worst,
            "all_frames_over_25ms": sm.all_over,
            "warming": warmer.enabled,
            "warming_draws": warmer.drawn,
            "warming_draws_while_walking": warmer.drawn_outdoors,
        })),
        "error": error,
        "notes": sm.notes,
    });
    let _ = crate::smoke_report::write(&path, serde_json::to_string_pretty(&json).unwrap_or_default());
    println!("roam smoke: {}", if passed { "PASS" } else { "FAIL" });
    exit.write(if passed { AppExit::Success } else { AppExit::error() });
}
