//! Field moves as FireRed's party menu lists and runs them, and the one scene part every field move shares (0.12.0, T-3).
//!
//! The list (party_menu.c SetPartyMonFieldSelectionActions, data/party_menu.h sFieldMoves): for each of the Pokemon's four
//! moves in turn, the entry of that move when it is a field move, after SUMMARY and before SWITCH. Choosing one
//! (CursorCB_FieldMove): every field move up to WATERFALL needs the badge of the same number (`FLAG_BADGE01_GET + the
//! move's number`, "This can't be used until a new BADGE is obtained."), then the move's own check says whether it can be used
//! here (CUT: a tree in front of the player, else "There's nothing to CUT."), and every field move has its answer.
//!
//! The scene (field_effect.c, fldeff_cut.c; the order is Let's Go's): the Pokemon that knows the move comes out beside RED,
//! plays its attack towards the target, the effect ends (`SE_M_CUT` and the script goes on) and the Pokemon goes back. The
//! frames here are sixtieths of a second; the drawing is models.rs (`Role::FieldMove`), the script's wait is field_screen.rs.
use crate::core::{Data, Pokemon, State};

/// The field moves in FireRed's own order (sFieldMoves): the move and the word its entry shows.
pub const FIELD_MOVES: [(&str, &str); 12] = [
    ("MOVE_FLASH", "FLASH"),
    ("MOVE_CUT", "CUT"),
    ("MOVE_FLY", "FLY"),
    ("MOVE_STRENGTH", "STRENGTH"),
    ("MOVE_SURF", "SURF"),
    ("MOVE_ROCK_SMASH", "ROCK SMASH"),
    ("MOVE_WATERFALL", "WATERFALL"),
    ("MOVE_TELEPORT", "TELEPORT"),
    ("MOVE_DIG", "DIG"),
    ("MOVE_MILK_DRINK", "MILK DRINK"),
    ("MOVE_SOFT_BOILED", "SOFTBOILED"),
    ("MOVE_SWEET_SCENT", "SWEET SCENT"),
];
pub const FLASH: usize = 0;
pub const CUT: usize = 1;
pub const FLY: usize = 2;
pub const TELEPORT: usize = 7;
pub const DIG: usize = 8;
pub const MILK_DRINK: usize = 9;
pub const SOFT_BOILED: usize = 10;
pub const SWEET_SCENT: usize = 11;
/// The last field move that is an HM: those need a badge (`fieldMove <= FIELD_MOVE_WATERFALL`).
const LAST_HM: usize = 6;
/// FLAG_BADGE01_GET (include/constants/flags.h); the badge of field move `k` is this plus `k`.
const FLAG_BADGE01_GET: u16 = 0x820;

/// gText_CantUseUntilNewBadge, gText_NothingToCut and gText_CantUseHere (strings.c 262, 315, 318).
pub const CANT_USE_UNTIL_NEW_BADGE: &str = "This can't be used until a new\nBADGE is obtained.";
pub const NOTHING_TO_CUT: &str = "There's nothing to CUT.";
pub const CANT_USE_HERE: &str = "Can't use that here.";
/// FireRed's own words for STRENGTH once it is in use (Text_StrengthMadeMovingBouldersPossible): the card's STRENGTH says them under
/// Modern, where it is always in use.
pub const STRENGTH_IN_USE: &str = "STRENGTH made it possible to move\nboulders around.";
/// FLAG_USED_CUT_ON_RUIN_VALLEY_BRAILLE (include/constants/flags.h 766): the Dotted Hole's door in Ruin Valley is open.
pub const FLAG_USED_CUT_ON_RUIN_VALLEY_BRAILLE: u16 = 0x2E3;
/// METATILE_SeviiIslands67_DottedHoleDoor_Open (include/constants/metatile_labels.h 207).
pub const DOTTED_HOLE_DOOR_OPEN: u16 = 0x358;
/// The Dotted Hole's door, a map cell: CutMoveOpenDottedHoleDoor's (31, 31) less the map border of 7 (MAP_OFFSET), the cell
/// SixIsland_RuinValley_EventScript_OpenDottedHoleDoor sets on load (`setmetatile 24, 24`).
pub const DOTTED_HOLE_DOOR: crate::Cell = crate::Cell(24, 24);

/// CutMoveRuinValleyCheck (field_specials.c 2296-2307), the first thing SetUpFieldMove_Cut asks (fldeff_cut.c 118-126): CUT opens the
/// Dotted Hole's door when it is not open yet, in Ruin Valley (`map_source` the map's FireRed name), from (24, 25) facing north.
pub fn cuts_the_dotted_hole_door(state: &State, map_source: &str, at: crate::Cell, facing: crate::Cell) -> bool {
    !state.events.flag_get(FLAG_USED_CUT_ON_RUIN_VALLEY_BRAILLE) && map_source == "SixIsland_RuinValley" && at == crate::Cell(24, 25) && facing == crate::NORTH
}

/// CutMoveOpenDottedHoleDoor (field_specials.c 2309-2316): the door's metatile is the open one (MapGridSetMetatileIdAt with no collision
/// bit: one walks into it, onto its warp) and the flag is set. The caller redraws the map (DrawWholeMapView) and plays SE_BANG.
pub fn open_dotted_hole_door(map: &mut crate::Map, state: &mut State) -> Result<(), String> {
    if map.source != "SixIsland_RuinValley" {
        return Err(format!("The Dotted Hole's door is in Ruin Valley, not on {}", map.source));
    }
    map.set_metatile(DOTTED_HOLE_DOOR, DOTTED_HOLE_DOOR_OPEN, false);
    // FlagSet (event_data.c 287-293) always returns FALSE, and CutMoveOpenDottedHoleDoor (field_specials.c 2315) ignores it: no answer to check.
    state.events.flag_set(FLAG_USED_CUT_ON_RUIN_VALLEY_BRAILLE);
    Ok(())
}

/// The field move a move number is (the index into FIELD_MOVES), if it is one.
pub fn index_of(data: &Data, move_id: u16) -> Option<usize> {
    FIELD_MOVES.iter().position(|(name, _)| move_id != 0 && data.ids.get(*name) == Some(&move_id))
}

/// The field moves the Pokemon's card lists, in FireRed's order: for each of its four moves in turn, that move's entry when it
/// is a field move (a move known twice is listed once for each slot, as FireRed's loop does).
pub fn listed(data: &Data, mon: &Pokemon) -> Vec<usize> {
    let mut out = Vec::new();
    for mv in mon.moves {
        if let Some(k) = FIELD_MOVES.iter().position(|(name, _)| mv != 0 && data.ids.get(*name) == Some(&mv)) {
            out.push(k);
        }
    }
    out
}

/// The move's number in the game's data.
pub fn move_id(data: &Data, k: usize) -> u16 {
    data.ids.get(FIELD_MOVES[k].0).copied().unwrap_or(0)
}

/// Whether the badge the field move needs is missing (CursorCB_FieldMove: every move up to WATERFALL).
pub fn badge_missing(state: &State, k: usize) -> bool {
    k <= LAST_HM && !state.events.flag_get(FLAG_BADGE01_GET + k as u16)
}

/// A field technique (design FIELD-no-hms.md FH-15 to FH-18, the owner 2026-11-29 and 2026-12-04): the player's, not a Pokemon's.
/// It is ON once the player holds its badge AND has been given its HM (the HM in the BAG; teaching it stays optional and does not
/// use the HM up, FH-10); a Pokemon that knows the move is never needed. `wired` says whether the game's world uses the technique
/// this way yet (CUT, FLASH, FLY, STRENGTH, SURF and WATERFALL now; ROCK SMASH comes with its own piece and stay as they are until then).
#[derive(Clone, Copy, Debug)]
pub struct Technique {
    /// The field move's number (the index into FIELD_MOVES).
    pub k: usize,
    /// The HM that is given (data.ids).
    pub hm: &'static str,
    /// The technique's own default Pokemon (A-150), all seven different: it is lent for the moment of the use only when nobody
    /// in the team knows the move (D-583).
    pub default: &'static str,
    pub wired: bool,
    /// The sound the scene plays when the effect is released (D-585 / HM-whole-fix 2.4); None where the scene's own code plays it.
    pub sound: Option<&'static str>,
}

pub const STRENGTH: usize = 3;
/// FLAG_SYS_USE_STRENGTH (include/constants/flags.h: SYS_FLAGS 0x800 + 0x5): the flag FireRed's boulder script reads (and its push), which a
/// technique that is on keeps set for good (FH-6).
pub const FLAG_SYS_USE_STRENGTH: u16 = 0x805;
pub const SURF: usize = 4;
pub const ROCK_SMASH: usize = 5;
pub const WATERFALL: usize = 6;

/// The seven, in FIELD_MOVES order (so `TECHNIQUES[k]` is the technique of field move `k`).
pub const TECHNIQUES: [Technique; 7] = [
    Technique { k: FLASH, hm: "ITEM_HM05", default: "SPECIES_STARYU", wired: true, sound: None },
    Technique { k: CUT, hm: "ITEM_HM01", default: "SPECIES_FARFETCHD", wired: true, sound: Some("SE_M_CUT") },
    Technique { k: FLY, hm: "ITEM_HM02", default: "SPECIES_PIDGEOT", wired: true, sound: None },
    Technique { k: STRENGTH, hm: "ITEM_HM04", default: "SPECIES_MACHOP", wired: true, sound: Some("SE_M_STRENGTH") },
    Technique { k: SURF, hm: "ITEM_HM03", default: "SPECIES_LAPRAS", wired: true, sound: None },
    Technique { k: ROCK_SMASH, hm: "ITEM_HM06", default: "SPECIES_RHYHORN", wired: true, sound: Some("SE_M_ROCK_THROW") },
    Technique { k: WATERFALL, hm: "ITEM_HM07", default: "SPECIES_GYARADOS", wired: true, sound: None },
];

/// The party slot the script and the scene give to a lent default Pokemon (FireRed's PARTY_SIZE, 6, means none; no party has a seventh).
pub const LENT_SLOT: usize = 7;

/// The technique of a field move, if it is one of the seven.
pub fn technique(k: usize) -> Option<&'static Technique> {
    TECHNIQUES.get(k).filter(|t| t.k == k)
}

/// The machine number of the technique's HM as CanMonLearnTMHM counts (0 is TM01, 50 is HM01).
fn machine(data: &Data, t: &Technique) -> Option<usize> {
    let (hm, first) = (data.ids.get(t.hm)?, data.ids.get("ITEM_HM01")?);
    Some(50 + usize::from(hm.checked_sub(*first)?))
}

/// FH-15: the technique works when the player holds its badge and has been given its HM, both, and the game uses it this way. One
/// rule for all seven: a save that already holds the badge and the HM has the technique at once.
pub fn is_on(data: &Data, state: &State, k: usize) -> bool {
    let Some(t) = technique(k).filter(|t| t.wired) else { return false };
    // FH-14: under FireRed original there are HMs, not techniques.
    state.rules().no_hms() && !badge_missing(state, k) && data.ids.get(t.hm).is_some_and(|hm| state.bag.has(data, *hm, 1))
}

/// PartyHasMonWithSurf and its like (field_specials / party_menu.c): some Pokemon of the party knows the field move (a fainted one too,
/// FireRed only reads its moves). The HM game's test; the techniques of Modern never ask it.
pub fn party_knows(data: &Data, state: &State, k: usize) -> bool {
    state.party.iter().any(|m| listed_knows(data, m, k))
}

/// FH-5, FH-15 (Modern): A at a small tree with CUT on cuts it at once, no question (the question is FireRed's, and stays where the
/// HMs do): the script that runs the effect (FireRed's own EventScript_FldEffCut, as the card's CUT does) and who does it.
pub fn tree_visit(data: &Data, state: &State) -> Option<(&'static str, Doer)> {
    doer(data, state, CUT, None).map(|d| ("EventScript_FldEffCut", d))
}

/// FH-5, FH-15 (Modern): A at a breakable rock with ROCK SMASH on smashes it at once, no question: FireRed's own effect script
/// (EventScript_FldEffRockSmash, as the card's ROCK SMASH runs it) and who does it.
pub fn rock_visit(data: &Data, state: &State) -> Option<(&'static str, Doer)> {
    doer(data, state, ROCK_SMASH, None).map(|d| ("EventScript_FldEffRockSmash", d))
}

/// The techniques that are on, in FIELD_MOVES order.
pub fn on_list(data: &Data, state: &State) -> Vec<usize> {
    TECHNIQUES.iter().map(|t| t.k).filter(|k| is_on(data, state, *k)).collect()
}

/// Whether a Pokemon does the technique in the world (D-583, owner 12-07, replacing the learner list of A-150/FH-17): it KNOWS the move and has
/// not fainted. A kind that could learn the HM but was never taught it does not: the technique's default is lent instead.
pub fn knows(data: &Data, mon: &Pokemon, k: usize) -> bool {
    mon.hp > 0 && listed_knows(data, mon, k)
}

fn listed_knows(data: &Data, mon: &Pokemon, k: usize) -> bool {
    let id = move_id(data, k);
    id != 0 && mon.moves.contains(&id)
}

/// Who is seen doing a technique (FH-17, FH-18).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doer {
    /// The team Pokemon in this slot.
    Team(usize),
    /// The technique's own default Pokemon (this kind), lent for the moment: not in the team, never in a battle or the POKeDEX.
    Lent(u16),
}

impl Doer {
    /// The slot the scene and the script carry (LENT_SLOT for a lent one).
    pub fn slot(self) -> usize {
        match self {
            Doer::Team(slot) => slot,
            Doer::Lent(_) => LENT_SLOT,
        }
    }
    /// The kind that is drawn.
    pub fn species(self, party: &[Pokemon]) -> Option<u16> {
        match self {
            Doer::Team(slot) => party.get(slot).map(|m| m.species),
            Doer::Lent(species) => Some(species),
        }
    }
}

/// The party slot of the Pokemon walking behind him, under the rules that have a follower (D-589).
pub fn follower_slot(state: &State) -> Option<usize> {
    state.rules().following_pokemon().then(|| crate::follower::who(&state.party)).flatten()
}

/// D-589: whether the scene of `who` draws a model of its own. The follower stepping up is its own model already walking beside him: no
/// second one is made and it goes back to following after the scene. A team Pokemon that is not the follower, or a lent default, comes
/// out of its ball as a new model.
pub fn scene_spawns_model(state: &State, who: Doer) -> bool {
    !matches!(who, Doer::Team(slot) if follower_slot(state) == Some(slot))
}

/// FH-17: who does technique `k`: `preferred` (the Pokemon already doing something for the player: a follower, a mount) if it is on
/// the list (it knows the move), else the first team Pokemon in team order that knows it and has not fainted (D-583), else the technique's default.
/// None when the technique is not on (FH-15), or when the data names no default.
pub fn doer(data: &Data, state: &State, k: usize, preferred: Option<usize>) -> Option<Doer> {
    if !is_on(data, state, k) {
        return None;
    }
    pick(data, state, k, preferred, &|_| true)
}

/// FH-17's order itself, for a technique that is on or for an avatar already in the state it gave (a save made on the water): the
/// preferred Pokemon, else the first team Pokemon on the list that has not fainted and that `fit` accepts (a rider whose model can carry
/// him), else the technique's default. The one function every caller of FH-17 goes through.
pub fn pick(data: &Data, state: &State, k: usize, preferred: Option<usize>, fit: &dyn Fn(&Pokemon) -> bool) -> Option<Doer> {
    let on_list = |slot: usize| state.party.get(slot).is_some_and(|m| knows(data, m, k) && fit(m));
    if let Some(slot) = preferred.filter(|s| on_list(*s)) {
        return Some(Doer::Team(slot));
    }
    // D-589 (owner 12-07): the Pokemon that is following him steps up before another knower does.
    if let Some(slot) = follower_slot(state).filter(|s| on_list(*s)) {
        return Some(Doer::Team(slot));
    }
    if let Some(slot) = (0..state.party.len().min(6)).find(|s| on_list(*s)) {
        return Some(Doer::Team(slot));
    }
    technique(k).and_then(|t| data.ids.get(t.default)).map(|s| Doer::Lent(*s))
}

/// 0.20.0 (owner D-1056, Modern): FLY from the TOWN MAP of the main menu. It flies only when the technique is on (the badge and HM02) and the
/// player stands where FireRed allows FLY (Overworld_MapTypeAllowsTeleportAndFly: `town_map::allows_fly`: a route, town, city or ocean route;
/// not a cave, not a building). FireRed original has the party card's FLY only.
pub fn menu_fly(data: &Data, state: &State, world: &crate::World, map: &str) -> Option<Doer> {
    if !crate::town_map::allows_fly(world, map) {
        return None;
    }
    doer(data, state, FLY, None)
}

/// Who does `k` when it is chosen on the card of the Pokemon in `card`. Modern (D-583): the card's Pokemon if it knows the move, else the first
/// that does, else the default, and only when the technique is on (the badge AND the HM). FireRed original: that Pokemon when it knows the move
/// and has not fainted (FireRed only reads the card's moves), else the same.
pub fn doer_from_card(data: &Data, state: &State, k: usize, card: usize) -> Option<Doer> {
    if state.rules().no_hms() {
        return doer(data, state, k, Some(card));
    }
    if state.party.get(card).is_some_and(|m| listed_knows(data, m, k)) {
        return Some(Doer::Team(card));
    }
    doer(data, state, k, None)
}

/// D-585 (owner 12-07): FireRed's own "{mon} used {MOVE}!" when a team Pokemon does it (Text_MonUsedMove; WATERFALL ends with FireRed's full
/// stop); for a lent default one more line first, in the one box: "A wild {SPECIES} came to help!". The same for all seven.
pub fn use_line(data: &Data, state: &State, k: usize, who: Doer) -> String {
    let word = FIELD_MOVES[k].1;
    let stop = if k == WATERFALL { "." } else { "!" };
    match who {
        Doer::Team(slot) => {
            let name = state.party.get(slot).map(|m| m.nickname.clone().unwrap_or_else(|| data.species_label(m.species))).unwrap_or_default();
            format!("{name} used {word}{stop}")
        }
        Doer::Lent(species) => {
            let name = data.species_label(species);
            format!("A wild {name} came to help!
{name} used {word}{stop}")
        }
    }
}

/// Frames of the scene. The Pokemon comes out over `OUT`, stands, attacks from `ATTACK_AT`; at `RELEASE` the effect is over (the
/// sound, and the script goes on with the tree's own cut); at `BACK_AT` it goes back over `BACK`.
pub const OUT: u32 = 24;
pub const ATTACK_AT: u32 = 32;
pub const RELEASE: u32 = 62;
pub const BACK_AT: u32 = 96;
pub const BACK: u32 = 24;
pub const END: u32 = BACK_AT + BACK;
/// FLY (fldeff FLY_OUT: FlyOutFieldEffect_FieldMovePose, _ShowMon, _BirdLeaveBall, field_effect.c 3200-3290): the frame the Pokemon is out
/// and the bird sets off with RED (the scene of fly_scene.rs); the Pokemon stays out from here, it does not go back.
pub const FLY_OUT_FRAMES: u32 = 40;

/// How the Pokemon stands at a frame of the scene: how large it is (0 inside the ball) and whether its attack plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub scale: f32,
    pub attack: bool,
}

pub fn pose(frame: u32) -> Pose {
    let smooth = |t: f32| {
        let t = t.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let scale = if frame < BACK_AT { smooth(frame as f32 / OUT as f32) } else { 1. - smooth((frame - BACK_AT) as f32 / BACK as f32) };
    Pose { scale, attack: (ATTACK_AT..BACK_AT).contains(&frame) }
}

/// The effect is over for the script (`FieldMoveCallback_CutTree`: the sound, then ScriptContext_Enable).
pub fn released(frame: u32) -> bool {
    frame >= RELEASE
}

/// The scene is over: the Pokemon is back in its ball.
pub fn over(frame: u32) -> bool {
    frame >= END
}

/// palette.c's normal fade, as it is: BeginNormalPaletteFade (151-190, which runs UpdatePaletteFade once itself, 180),
/// UpdateNormalPaletteFade (393-469) and IsSoftwarePaletteFadeFinishing (757-777). `update` is one frame's UpdatePaletteFade
/// (OverworldBasic calls it once a frame, after RunTasks). The background palettes are blended at `y` on one pass and the object palettes
/// on the next, after the delay; y moves by deltaY (2) after the object pass; when y has reached the target, four more frames pass
/// (softwareFadeFinishing) and the fifth clears `active`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NormalFade {
    delay: u8,
    delay_counter: u8,
    y: u8,
    target: u8,
    y_dec: bool,
    obj_toggle: bool,
    finishing: bool,
    finishing_counter: u8,
    /// gPaletteFade.active.
    pub active: bool,
    /// The y last blended into the background palettes: how far the world is faded, in sixteenths.
    pub bg_y: u8,
    /// The y last blended into the object (sprite) palettes, on the pass after the background's (objPaletteToggle): the people's.
    pub obj_y: u8,
}

impl NormalFade {
    /// BeginNormalPaletteFade with a delay of 0 or more (deltaY 2).
    pub fn begin(delay: u8, start: u8, target: u8) -> Self {
        let mut f = Self { delay, delay_counter: delay, y: start, target, y_dec: start >= target, active: true, bg_y: start, obj_y: start, ..Self::default() };
        f.update();
        f
    }
    /// One UpdatePaletteFade of a normal fade.
    pub fn update(&mut self) {
        if !self.active {
            return;
        }
        if self.finishing {
            if self.finishing_counter == 4 {
                self.active = false;
                self.finishing = false;
                self.finishing_counter = 0;
            } else {
                self.finishing_counter += 1;
            }
            return;
        }
        if !self.obj_toggle {
            if self.delay_counter < self.delay {
                self.delay_counter += 1;
                return;
            }
            self.delay_counter = 0;
            self.bg_y = self.y;
        } else {
            // palette.c 424-437: the second pass blends the object palettes (selectedPalettes >> 16) at the same y.
            self.obj_y = self.y;
        }
        self.obj_toggle = !self.obj_toggle;
        if !self.obj_toggle {
            if self.y == self.target {
                self.finishing = true;
            } else if !self.y_dec {
                self.y = (self.y + 2).min(self.target);
            } else {
                self.y = self.y.saturating_sub(2).max(self.target);
            }
        }
    }
}

/// SWEET SCENT's scene after the Pokemon's (fldeff_sweetscent.c 49-100): the screen fades toward red, all but the player's own sprite
/// (BeginNormalPaletteFade(..., 4, 0, 8, RGB(31, 0, 0)), 57); TrySweetScentEncounter waits until the fade is no longer active, counts
/// data[0] to 64 and tries on the frame that sees 64 (63-88); where nothing answers, FailSweetScentEncounter fades back (8 to 0, 80) and
/// runs EventScript_FailSweetScent on the first frame the fade is no longer active (90-100). Frame by frame from the frame it starts on
/// (frame 0): the red is 2 from frame 5, 4 from 11, 6 from 17, 8 from 23; the fade is no longer active from frame 29 (its four finishing
/// frames), the count runs on frames 30 to 93 and the encounter is tried on frame 94; the fade back clears on its frame 23 and the script
/// runs on its frame 30.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scent {
    /// The palette fade (None before StartSweetScentFieldEffect).
    pub fade: Option<NormalFade>,
    /// TrySweetScentEncounter's data[0].
    pub count: u8,
    /// FailSweetScentEncounter: nothing answered and the red fades back.
    pub failing: bool,
    /// A battle answered: the red stays on into it (the success path restores no palette, fldeff_sweetscent.c 72-75).
    pub answered: bool,
}

/// What one frame of the scent asks of the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScentFrame {
    /// StartSweetScentFieldEffect ran: SE_M_SWEET_SCENT (53).
    Started,
    /// Nothing for the field this frame.
    Holding,
    /// SweetScentWildEncounter is tried now: on a battle the scene ends; on none the field calls [`Scent::fail`] on this same frame.
    Try,
    /// EventScript_FailSweetScent runs now and the scene ends.
    FailScript,
}

impl Scent {
    /// The screen held at the full red (the fade toward red run until it is no longer active), for a still.
    pub fn tinted() -> Self {
        let mut fade = NormalFade::begin(4, 0, 8);
        while fade.active {
            fade.update();
        }
        Self { fade: Some(fade), ..Self::default() }
    }
    /// One frame: the task's part first, then UpdatePaletteFade (OverworldBasic runs RunTasks before UpdatePaletteFade). The task created by
    /// StartSweetScentFieldEffect has priority 0 and is put ahead of the running show-mon task, so it first runs on the next frame.
    pub fn frame(&mut self) -> ScentFrame {
        let Some(fade) = self.fade.as_mut() else {
            let mut fade = NormalFade::begin(4, 0, 8);
            fade.update();
            self.fade = Some(fade);
            return ScentFrame::Started;
        };
        if !fade.active {
            if self.failing {
                return ScentFrame::FailScript;
            }
            if self.count == 64 {
                self.count = 0;
                return ScentFrame::Try;
            }
            self.count += 1;
        }
        fade.update();
        ScentFrame::Holding
    }
    /// Nothing answered the try (80): the fade back begins on the try's frame, and that frame's UpdatePaletteFade follows it.
    pub fn fail(&mut self) {
        let mut fade = NormalFade::begin(4, 8, 0);
        fade.update();
        self.fade = Some(fade);
        self.failing = true;
    }
    /// How red the world is, in sixteenths (the y last blended into the background palettes).
    pub fn y(self) -> u32 {
        self.fade.map_or(0, |f| u32::from(f.bg_y))
    }
    /// The blend over the picture, 0 to 0.5, toward RGB(31, 0, 0).
    pub fn red(self) -> f32 {
        self.y() as f32 / 16.
    }
    /// How red the people and Pokemon on the field are, in sixteenths: the object palettes, blended on the pass after the background's,
    /// so each step reaches them one frame after the world (palette.c 411-437).
    pub fn people_y(self) -> u32 {
        self.fade.map_or(0, |f| u32::from(f.obj_y))
    }
    /// The people's blend, 0 to 0.5.
    pub fn people_red(self) -> f32 {
        self.people_y() as f32 / 16.
    }
}

/// What SweetScentWildEncounter (wild_encounter.c 464-505) makes of the place he stands on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SweetScent {
    /// The roamer on this map answered first (TryStartRoamerEncounter: it is here and Random() % 4 is 0): StartRoamerBattle.
    Roamer,
    /// A kind of the map's land or water table (TryGenerateWildMon, StartWildBattle).
    Wild { species: String, level: u8, water: bool },
    /// The map has no header, or he stands on neither land nor water, or the table is missing: EventScript_FailSweetScent.
    Nothing,
}

/// SweetScentWildEncounter: the map must have a wild header (and a Tanoby chamber its flag); the tile's encounter type is land or water; then
/// the roamer is tried first and, if it does not take it, the land table (or water table) draws a kind with no rate test, no cooldown, no
/// Repel. `locked` says a header is withheld (`encounter::Data::locked`).
pub fn sweet_scent(world: &crate::World, game: &crate::Game, state: &mut State, data: &crate::encounter::Data, encounter: &mut crate::encounter::EncounterState) -> SweetScent {
    let key = crate::fishing::table_key(world, &game.map);
    let kind = world.map(&game.map).encounter_type(game.position);
    let water = kind == 2;
    if !data.encounters.contains_key(&key) || data.locked(&key, |flag| state.events.flag_get(flag)) || !(kind == 1 || water) {
        return SweetScent::Nothing;
    }
    // TryStartRoamerEncounter: IsRoamerAt, then Random() % 4 == 0 (the draw is made only where the roamer is, as the && has it).
    if crate::roamer::on_map(state, &game.map).is_some() && state.rng.next16() % 4 == 0 {
        return SweetScent::Roamer;
    }
    let variant = crate::encounter::altering_variant(state);
    let both = state.rules().beyond_kanto();
    let mut draw = || u32::from(state.rng.next16());
    match data.sweet_scent(&key, water, encounter, variant, both, &mut draw) {
        Some((species, level)) => SweetScent::Wild { species, level, water },
        None => SweetScent::Nothing,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn mon_with(data: &Data, moves: [&str; 4]) -> Pokemon {
        let mut rng = crate::core::Rng { state: 3, calls: 0 };
        let mut m = Pokemon::create(data, &mut rng, data.ids["SPECIES_BULBASAUR"], 20, 31, Some(0), crate::core::OtId::Player, 1).unwrap();
        m.moves = moves.map(|n| data.ids.get(n).copied().unwrap_or(0));
        m
    }

    /// The card lists a Pokemon's field moves in the order of its moves (FireRed's loop), once for each slot; none for others.
    #[test]
    fn a_pokemon_s_field_moves_are_listed_in_the_order_of_its_moves() {
        let d = Data::source();
        assert_eq!(listed(&d, &mon_with(&d, ["MOVE_TACKLE", "MOVE_CUT", "MOVE_FLASH", "MOVE_DIG"])), vec![CUT, FLASH, DIG]);
        assert!(listed(&d, &mon_with(&d, ["MOVE_TACKLE", "MOVE_GROWL", "", ""])).is_empty());
        assert_eq!(FIELD_MOVES[CUT].1, "CUT");
    }

    /// The badge check is the move's number from BADGE 1 up to WATERFALL; TELEPORT and the rest need none.
    #[test]
    fn the_badge_of_a_field_move_is_the_one_of_its_number() {
        let d = Data::source();
        let mut state = State::new(&d, 1, 2);
        assert!(badge_missing(&state, CUT) && badge_missing(&state, FLASH));
        state.events.flag_set(FLAG_BADGE01_GET + CUT as u16);
        assert!(!badge_missing(&state, CUT) && badge_missing(&state, FLASH), "CUT is BADGE 2, FLASH BADGE 1");
        assert!(!badge_missing(&state, 7) && !badge_missing(&state, 11), "TELEPORT and SWEET SCENT need no badge");
    }

    /// The scene: it comes out, attacks from its frame, the effect is released before it goes back, and it is over once back.
    #[test]
    fn the_scene_comes_out_attacks_is_released_and_goes_back() {
        assert_eq!(pose(0).scale, 0.);
        assert_eq!(pose(OUT).scale, 1.);
        assert!(!pose(ATTACK_AT - 1).attack && pose(ATTACK_AT).attack && !pose(BACK_AT).attack);
        assert!(released(RELEASE) && !released(RELEASE - 1) && RELEASE < BACK_AT);
        assert!(pose(END).scale < 0.001 && over(END) && !over(END - 1));
    }

    /// FIELD-no-hms.md, tests of A-150: each default is on its technique's list in the game data, the seven differ, and the table is in
    /// FIELD_MOVES' own order, so one lookup serves every technique.
    #[test]
    fn the_seven_default_pokemon_can_do_their_technique_and_differ() {
        let d = Data::source();
        let mut seen = std::collections::HashSet::new();
        for (k, t) in TECHNIQUES.iter().enumerate() {
            assert_eq!((t.k, technique(k).map(|t| t.k)), (k, Some(k)), "the table is in FIELD_MOVES' order");
            let (species, tm) = (d.ids[t.default], machine(&d, t).expect("the HM is in the data"));
            assert!(d.can_learn_tmhm(species, tm), "{} must be on the learner list of {}", t.default, FIELD_MOVES[k].1);
            assert!(seen.insert(species), "{} is the default of two techniques", t.default);
            assert_eq!(d.tm_hm_move(d.ids[t.hm]), Some(move_id(&d, k)), "{} teaches {}", t.hm, FIELD_MOVES[k].1);
        }
        assert_eq!(seen.len(), 7);
    }

    fn party_of(d: &Data, state: &mut State, kinds: &[&str]) {
        state.party = kinds
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let mut rng = crate::core::Rng { state: 3 + i as u32, calls: 0 };
                Pokemon::create(d, &mut rng, d.ids[*name], 20, 31, Some(i as u32), crate::core::OtId::Player, 1).unwrap()
            })
            .collect();
    }

    /// FH-15: a technique is on only with the badge AND the HM (neither, one of the two, both), for every wired one; and a save that
    /// already holds both has it with no further step. Every one of the seven is wired.
    #[test]
    pub(crate) fn a_technique_is_on_only_with_its_badge_and_its_hm() {
        let d = Data::source();
        for k in [CUT, FLASH, FLY, STRENGTH, SURF, ROCK_SMASH, WATERFALL] {
            let mut state = State::new(&d, 1, 2);
            assert!(!is_on(&d, &state, k), "{}: neither", FIELD_MOVES[k].1);
            state.events.flag_set(FLAG_BADGE01_GET + k as u16);
            assert!(!is_on(&d, &state, k), "{}: the badge alone", FIELD_MOVES[k].1);
            state.events.flag_clear(FLAG_BADGE01_GET + k as u16);
            state.bag.add(&d, &mut state.events, d.ids[TECHNIQUES[k].hm], 1);
            assert!(!is_on(&d, &state, k), "{}: the HM alone", FIELD_MOVES[k].1);
            state.events.flag_set(FLAG_BADGE01_GET + k as u16);
            assert!(is_on(&d, &state, k), "{}: both", FIELD_MOVES[k].1);
            assert!(on_list(&d, &state).contains(&k));
        }
        // FH-14: under FireRed original nothing of it: HMs are HMs, whatever is held.
        let mut original = State::new(&d, 1, 2);
        original.rules = Some(crate::core::Rules::firered());
        assert!(!original.rules().no_hms() && State::new(&d, 1, 2).rules().no_hms());
        for k in [CUT, FLASH, FLY, STRENGTH, SURF, ROCK_SMASH, WATERFALL] {
            original.events.flag_set(FLAG_BADGE01_GET + k as u16);
            original.bag.add(&d, &mut original.events, d.ids[TECHNIQUES[k].hm], 1);
            assert!(!is_on(&d, &original, k) && doer(&d, &original, k, None).is_none(), "{}: FireRed original", FIELD_MOVES[k].1);
        }
        assert!(tree_visit(&d, &original).is_none() && rock_visit(&d, &original).is_none());
        // ROCK SMASH is gated by BADGE06 (FireRed's EventScript_RockSmash reads FLAG_BADGE06_GET): the flag five after BADGE01.
        let mut state = State::new(&d, 1, 2);
        assert!(rock_visit(&d, &state).is_none());
        state.events.flag_set(FLAG_BADGE01_GET + 5);
        state.bag.add(&d, &mut state.events, d.ids["ITEM_HM06"], 1);
        assert_eq!(rock_visit(&d, &state).map(|(script, who)| (script, who.species(&state.party))), Some(("EventScript_FldEffRockSmash", Some(d.ids["SPECIES_RHYHORN"]))));
    }

    /// D-583's order over made-up teams: the preferred Pokemon when it knows the move; else the first that knows it in team order; a fainted
    /// one passed over; a kind that could learn the HM but does not know it is NOT the doer; nobody: the technique's own default, lent.
    #[test]
    fn who_does_it_is_a_pokemon_that_knows_the_move_in_order_and_ends_at_the_default() {
        let d = Data::source();
        let mut state = State::new(&d, 1, 2);
        state.events.flag_set(FLAG_BADGE01_GET + CUT as u16);
        assert_eq!(doer(&d, &state, CUT, None), None, "off: nobody");
        state.bag.add(&d, &mut state.events, d.ids["ITEM_HM01"], 1);
        let cut_tm = machine(&d, &TECHNIQUES[CUT]).unwrap();
        let mut cannot: Vec<(&u16, &str)> = d.tmhm_learnsets.keys().filter(|s| !d.can_learn_tmhm(**s, cut_tm)).map(|s| (s, "")).collect();
        cannot.sort();
        let cannot_name = d.ids.iter().find(|(k, v)| k.starts_with("SPECIES_") && **v == *cannot[0].0).map(|(k, _)| k.clone()).unwrap();
        let can = ["SPECIES_BULBASAUR", "SPECIES_FARFETCHD"];
        assert!(d.can_learn_tmhm(d.ids[can[0]], cut_tm));
        let lent = Some(Doer::Lent(d.ids["SPECIES_FARFETCHD"]));
        party_of(&d, &mut state, &[&cannot_name, can[0], can[1]]);
        assert_eq!(doer(&d, &state, CUT, None), lent, "a team that could learn CUT but does not know it: the default is lent");
        state.party[1].moves[0] = move_id(&d, CUT);
        state.party[2].moves[0] = move_id(&d, CUT);
        assert_eq!(doer(&d, &state, CUT, None), Some(Doer::Team(1)), "the first that knows it, in team order");
        assert_eq!(doer(&d, &state, CUT, Some(2)), Some(Doer::Team(2)), "the preferred one, when it knows it");
        assert_eq!(doer(&d, &state, CUT, Some(0)), Some(Doer::Team(1)), "a preferred one that does not know it is passed over");
        state.party[1].hp = 0;
        assert_eq!(doer(&d, &state, CUT, None), Some(Doer::Team(2)), "a fainted one is passed over");
        state.party[2].hp = 0;
        assert_eq!(doer(&d, &state, CUT, None), lent, "nobody who knows it and stands: the default");
        party_of(&d, &mut state, &[&cannot_name]);
        let lent_one = doer(&d, &state, CUT, None).unwrap();
        assert_eq!((lent_one.slot(), lent_one.species(&state.party)), (LENT_SLOT, Some(d.ids["SPECIES_FARFETCHD"])));
        assert_eq!(state.party.len(), 1, "a lent Pokemon never enters the team");
        // From a card: the Pokemon that knows the move does it itself, else FH-17's.
        state.party[0].moves[0] = move_id(&d, CUT);
        assert_eq!(doer_from_card(&d, &state, CUT, 0), Some(Doer::Team(0)));
        state.party[0].moves[0] = 0;
        assert_eq!(doer_from_card(&d, &state, CUT, 0), Some(lent_one));
    }

    /// D-589: when several know the move, the one chosen on the card does it, else the follower, else the first healthy knower in team order, else
    /// the lent default; the follower stepping up draws no second model, anyone else comes out as a new one.
    #[test]
    fn the_follower_steps_up_and_several_knowers_are_ordered() {
        let d = Data::source();
        let mut state = State::new(&d, 1, 2);
        state.events.flag_set(FLAG_BADGE01_GET + CUT as u16);
        state.bag.add(&d, &mut state.events, d.ids["ITEM_HM01"], 1);
        party_of(&d, &mut state, &["SPECIES_BULBASAUR", "SPECIES_FARFETCHD", "SPECIES_PIDGEOT"]);
        let cut = move_id(&d, CUT);
        let lent = Doer::Lent(d.ids["SPECIES_FARFETCHD"]);
        let set = |state: &mut State, knows: [bool; 3], follows: Option<usize>| {
            for (i, m) in state.party.iter_mut().enumerate() {
                m.moves[0] = if knows[i] { cut } else { 0 };
                m.hp = m.stats[0].max(1);
                m.follows = follows == Some(i);
            }
        };
        // (who knows, who follows, who fainted, the card's pick) -> the doer, and whether the scene makes a model.
        let table: [([bool; 3], Option<usize>, Option<usize>, Option<usize>, Doer, bool); 7] = [
            ([true, false, false], Some(0), None, None, Doer::Team(0), false),
            ([false, true, false], Some(0), None, None, Doer::Team(1), true),
            ([true, true, false], Some(1), None, None, Doer::Team(1), false),
            ([true, true, false], Some(1), None, Some(0), Doer::Team(0), true),
            ([false, true, true], Some(0), None, None, Doer::Team(1), true),
            ([true, true, false], Some(1), Some(1), None, Doer::Team(0), true),
            ([false, false, false], Some(0), None, None, lent, true),
        ];
        for (n, (knows, follows, fainted, card, want, spawns)) in table.into_iter().enumerate() {
            set(&mut state, knows, follows);
            if let Some(i) = fainted {
                state.party[i].hp = 0;
            }
            let got = doer(&d, &state, CUT, card).unwrap();
            assert_eq!((got, scene_spawns_model(&state, got)), (want, spawns), "row {n}");
        }
    }

    /// D-583 for all seven through the one `pick`: a team whose Pokemon can learn the HM but was not taught it gets the technique's default,
    /// lent; a team with a Pokemon that knows the move gets that Pokemon.
    #[test]
    fn all_seven_techniques_lend_the_default_unless_a_team_pokemon_knows_the_move() {
        let d = Data::source();
        for t in TECHNIQUES.iter() {
            let mut state = State::new(&d, 1, 2);
            state.events.flag_set(FLAG_BADGE01_GET + t.k as u16);
            state.bag.add(&d, &mut state.events, d.ids[t.hm], 1);
            let tm = machine(&d, t).unwrap();
            // A kind that can learn it and is not the default: found in the data itself.
            let mut learners: Vec<u16> = d.tmhm_learnsets.keys().copied().filter(|s| *s != d.ids[t.default] && d.can_learn_tmhm(*s, tm)).collect();
            learners.sort();
            let name = d.ids.iter().filter(|(k, v)| k.starts_with("SPECIES_") && learners.contains(*v)).map(|(k, _)| k.clone()).min().unwrap();
            party_of(&d, &mut state, &[&name]);
            assert_eq!(pick(&d, &state, t.k, None, &|_| true), Some(Doer::Lent(d.ids[t.default])), "{}: can learn it, does not know it: the default", t.default);
            state.party[0].moves[0] = move_id(&d, t.k);
            assert_eq!(pick(&d, &state, t.k, None, &|_| true), Some(Doer::Team(0)), "{}: the team Pokemon that knows it", t.default);
        }
    }

    /// D-585 for all seven: a team Pokemon's line is FireRed's ("{NICK} used CUT!", WATERFALL's ends with a full stop); a lent default's is the
    /// two-line form with the default's name; and the sounds of the table are the scene's own (CUT, ROCK SMASH, STRENGTH have one).
    #[test]
    fn the_use_line_is_firereds_for_a_team_pokemon_and_two_lines_for_a_lent_default() {
        let d = Data::source();
        let mut state = State::new(&d, 1, 2);
        for t in TECHNIQUES.iter() {
            party_of(&d, &mut state, &["SPECIES_BULBASAUR"]);
            let word = FIELD_MOVES[t.k].1;
            let stop = if t.k == WATERFALL { "." } else { "!" };
            assert_eq!(use_line(&d, &state, t.k, Doer::Team(0)), format!("{} used {word}{stop}", d.species_label(d.ids["SPECIES_BULBASAUR"])));
            state.party[0].nickname = Some("LEAFY".into());
            assert_eq!(use_line(&d, &state, t.k, Doer::Team(0)), format!("LEAFY used {word}{stop}"));
            let name = d.species_label(d.ids[t.default]);
            assert_eq!(use_line(&d, &state, t.k, Doer::Lent(d.ids[t.default])), format!("A wild {name} came to help!
{name} used {word}{stop}"));
        }
        assert_eq!(TECHNIQUES.iter().filter(|t| t.sound.is_some()).count(), 3);
    }

    /// The card under Modern asks the same rule as the world: the technique must be on (the badge AND the HM), then the card's Pokemon if it
    /// knows the move, else a knower, else the default.
    #[test]
    fn the_card_asks_the_same_rule_and_needs_the_badge_and_the_hm() {
        let d = Data::source();
        let mut state = State::new(&d, 1, 2);
        party_of(&d, &mut state, &["SPECIES_BULBASAUR", "SPECIES_FARFETCHD"]);
        state.party[1].moves[0] = move_id(&d, CUT);
        state.events.flag_set(FLAG_BADGE01_GET + CUT as u16);
        assert!(state.rules().no_hms());
        assert_eq!(doer_from_card(&d, &state, CUT, 0), None, "the badge alone is not enough under Modern: the HM must be in the bag");
        state.bag.add(&d, &mut state.events, d.ids["ITEM_HM01"], 1);
        assert_eq!(doer_from_card(&d, &state, CUT, 0), Some(Doer::Team(1)), "the card's Pokemon does not know it: the knower does");
        state.party[0].moves[0] = move_id(&d, CUT);
        assert_eq!(doer_from_card(&d, &state, CUT, 0), Some(Doer::Team(0)), "the card's own Pokemon when it knows it");
    }

    /// The scent frame by frame against palette.c and fldeff_sweetscent.c (worked through by hand from the decomp: the start frame runs
    /// BeginNormalPaletteFade's own update and the frame's; then 4 delay frames, the background pass, the object pass, per step; four
    /// finishing frames; the task counts 64 once the fade is no longer active and tries on the frame that sees 64). The red is 0 on frames
    /// 0-4, 2 on 5-10, 4 on 11-16, 6 on 17-22, 8 from 23 to the try on frame 94; on a fail the red falls back the same way from the try's frame
    /// and EventScript_FailSweetScent runs on that fade's frame 30. The people's red (the object palettes, blended on the pass after the
    /// background's) takes each step one frame later: 6, 12, 18 and 24, and 6, 12, 18 and 24 on the way back.
    #[test]
    fn the_scent_s_red_rises_in_four_steps_holds_and_falls_back() {
        let mut s = Scent::default();
        assert_eq!(s.y(), 0, "nothing before the scent starts");
        let mut reds = Vec::new();
        let mut people = Vec::new();
        let mut frames = Vec::new();
        loop {
            let f = s.frame();
            reds.push(s.y());
            people.push(s.people_y());
            frames.push(f);
            if f == ScentFrame::Try {
                break;
            }
            assert!(frames.len() < 1000, "the scent never tried");
        }
        assert_eq!(frames[0], ScentFrame::Started);
        assert_eq!(frames.len() - 1, 94, "tried on frame 94");
        assert!(frames[1..94].iter().all(|f| *f == ScentFrame::Holding));
        let want: Vec<u32> = (0..=94u32).map(|t| match t { 0..=4 => 0, 5..=10 => 2, 11..=16 => 4, 17..=22 => 6, _ => 8 }).collect();
        assert_eq!(reds, want);
        let want: Vec<u32> = (0..=94u32).map(|t| match t { 0..=5 => 0, 6..=11 => 2, 12..=17 => 4, 18..=23 => 6, _ => 8 }).collect();
        assert_eq!(people, want, "the people's step lands one frame after the world's");
        assert_eq!(s.fade.map(|f| f.active), Some(false), "no longer active from frame 29");
        // Nothing answered: the fade back on the try's frame, the script on its frame 30.
        s.fail();
        let mut back = vec![s.y()];
        let mut people_back = vec![s.people_y()];
        loop {
            let f = s.frame();
            if f == ScentFrame::FailScript {
                break;
            }
            assert_eq!(f, ScentFrame::Holding);
            back.push(s.y());
            people_back.push(s.people_y());
            assert!(back.len() < 1000, "the fail script never ran");
        }
        assert_eq!(back.len(), 30, "the script runs on the fade back's frame 30");
        let want: Vec<u32> = (0..30u32).map(|t| match t { 0..=4 => 8, 5..=10 => 6, 11..=16 => 4, 17..=22 => 2, _ => 0 }).collect();
        assert_eq!(back, want);
        let want: Vec<u32> = (0..30u32).map(|t| match t { 0..=5 => 8, 6..=11 => 6, 12..=17 => 4, 18..=23 => 2, _ => 0 }).collect();
        assert_eq!(people_back, want);
        assert_eq!((Scent::tinted().y(), Scent::tinted().people_y()), (8, 8), "8 of 16 toward red");
    }

    /// SweetScentWildEncounter (wild_encounter.c): the roamer on the map answers first on a one-in-four draw; the table otherwise; a tile that
    /// is neither land nor water, or a map with no header, gives nothing (and the roamer is not tried there).
    #[test]
    fn sweet_scent_tries_the_roamer_first_then_the_table_and_nothing_off_land_and_water() {
        let world = crate::World::load(&crate::game_data("world.json")).expect("world.json");
        let data = Data::source();
        let enc = crate::encounter::Data::source();
        let mut state = State::new(&data, 7, 3);
        crate::roamer::init(&data, &mut state).expect("a roamer starts");
        let mut game = crate::Game::new(&world, "route1");
        let map = world.map("route1");
        let cell = (0..map.height() as i32).flat_map(|y| (0..map.width() as i32).map(move |x| crate::Cell(x, y))).find(|c| map.encounter_type(*c) == 1).expect("Route 1 has grass");
        game.position = cell;
        let mut encounter = crate::encounter::EncounterState::default();
        // The roamer elsewhere: only the table answers.
        state.roamers.current.as_mut().expect("a roamer").location = "route22".into();
        for _ in 0..40 {
            assert!(matches!(sweet_scent(&world, &game, &mut state, &enc, &mut encounter), SweetScent::Wild { water: false, .. }));
        }
        // The roamer here: each try's first Random() decides it (TryStartRoamerEncounter: Random() % 4 == 0 takes the roamer), every other
        // draw gets the table. Each try is checked against the draw the game's own RNG gives next; both branches are met.
        state.roamers.current.as_mut().expect("a roamer").location = "route1".into();
        let (mut roamer, mut wild) = (0, 0);
        for _ in 0..400 {
            let takes_roamer = state.rng.clone().next16() % 4 == 0;
            match sweet_scent(&world, &game, &mut state, &enc, &mut encounter) {
                SweetScent::Roamer => {
                    assert!(takes_roamer, "the roamer only on a draw of 0 mod 4");
                    roamer += 1;
                }
                SweetScent::Wild { .. } => {
                    assert!(!takes_roamer, "the table only on a draw that is not 0 mod 4");
                    wild += 1;
                }
                SweetScent::Nothing => panic!("grass on Route 1 always answers"),
            }
        }
        assert!(roamer > 0 && wild > 0, "both branches met: {roamer} roamer, {wild} wild");
        // A tile that is not grass: nothing, and no draw spent on the roamer.
        let plain = (0..map.height() as i32).flat_map(|y| (0..map.width() as i32).map(move |x| crate::Cell(x, y))).find(|c| map.encounter_type(*c) == 0).expect("Route 1 has plain ground");
        game.position = plain;
        let mut before = state.rng.clone();
        assert_eq!(sweet_scent(&world, &game, &mut state, &enc, &mut encounter), SweetScent::Nothing);
        assert_eq!(state.rng.next16(), before.next16(), "no roamer draw off land and water");
        // A map with no header: nothing, even with the roamer there.
        let mut house = crate::Game::new(&world, "viridian_center");
        state.roamers.current.as_mut().expect("a roamer").location = "viridian_center".into();
        house.position = game.position;
        assert_eq!(sweet_scent(&world, &house, &mut state, &enc, &mut encounter), SweetScent::Nothing);
    }
    /// Owner D-1056 (Modern): FLY from the main menu's TOWN MAP. It is usable only with the badge AND HM02 (neither, one, both), only where FireRed
    /// allows FLY (a route, a town: not a building, not a cave), flown by the same Pokemon the card's FLY picks (a team Pokemon that knows it, else
    /// the lent PIDGEOT), and never under FireRed original.
    #[test]
    fn the_town_maps_fly_is_usable_only_with_the_technique_and_where_firered_allows_fly() {
        let d = Data::source();
        let world = crate::World::load(&crate::game_data("world.json")).expect("data/world.json");
        let outdoors = "route12";
        let indoors = world.maps.iter().find(|m| m.indoor && !crate::town_map::allows_fly(&world, &m.id)).expect("a building").id.clone();
        let cave = world.maps.iter().find(|m| m.map_type == "MAP_TYPE_UNDERGROUND").expect("a cave").id.clone();
        assert!(crate::town_map::allows_fly(&world, outdoors) && !crate::town_map::allows_fly(&world, &indoors) && !crate::town_map::allows_fly(&world, &cave));
        let mut state = State::new(&d, 1, 2);
        party_of(&d, &mut state, &["SPECIES_BULBASAUR", "SPECIES_PIDGEY"]);
        let hm = d.ids[TECHNIQUES[FLY].hm];
        assert!(menu_fly(&d, &state, &world, outdoors).is_none(), "neither the badge nor HM02");
        state.events.flag_set(FLAG_BADGE01_GET + FLY as u16);
        assert!(menu_fly(&d, &state, &world, outdoors).is_none(), "the badge without HM02");
        state.events.flag_clear(FLAG_BADGE01_GET + FLY as u16);
        state.bag.add(&d, &mut state.events, hm, 1);
        assert!(menu_fly(&d, &state, &world, outdoors).is_none(), "HM02 without the badge");
        state.events.flag_set(FLAG_BADGE01_GET + FLY as u16);
        assert_eq!(menu_fly(&d, &state, &world, outdoors), Some(Doer::Lent(d.ids["SPECIES_PIDGEOT"])), "nobody knows FLY: the lent PIDGEOT");
        assert!(menu_fly(&d, &state, &world, &indoors).is_none(), "not in a building");
        assert!(menu_fly(&d, &state, &world, &cave).is_none(), "not in a cave");
        state.party[1].moves = [d.ids["MOVE_FLY"], 0, 0, 0];
        assert_eq!(menu_fly(&d, &state, &world, outdoors), Some(Doer::Team(1)), "a team Pokemon that knows FLY");
        assert_eq!(menu_fly(&d, &state, &world, outdoors), doer_from_card(&d, &state, FLY, 0), "the card's FLY picks the same flyer");
        state.rules = Some(crate::core::Rules::firered());
        assert!(menu_fly(&d, &state, &world, outdoors).is_none(), "FireRed original has no technique");
    }
}
