//! The Safari Zone game's own rules, from FireRed's code: safari_zone.c (the balls, the step count), battle_main.c
//! (SAFARI battle setup, HandleAction_ThrowBait / ThrowRock / WatchesCarefully, 2282-2287, 4339-4430), battle_script_commands.c
//! (Cmd_handleballthrow's Safari branch, 9496-9560) and battle_ai_script_commands.c (Cmd_if_random_safari_flee).
//! One place, so the field (the step count, the entry), the battle (bait, rock, the catch, the flee roll) and the start menu all
//! go through the same numbers.
use serde::{Deserialize, Serialize};

/// FLAG_SYS_SAFARI_MODE: set by EnterSafariMode, cleared by ExitSafariMode.
pub const SAFARI_MODE_FLAG: u16 = 0x800;
/// EnterSafariMode (safari_zone.c): gNumSafariBalls = 30.
pub const START_BALLS: u8 = 30;
/// EnterSafariMode: gSafariZoneStepCounter = 600.
pub const START_STEPS: u16 = 600;
/// The walk's end, at the gate: SafariZone_EventScript_TimesUp (data/scripts/safari_zone.inc).
pub const TIMES_UP_SCRIPT: &str = "SafariZone_EventScript_TimesUp";
/// SafariZoneRetirePrompt runs this.
pub const RETIRE_SCRIPT: &str = "SafariZone_EventScript_RetirePrompt";
/// The battle's end with no ball left after a throw that did not catch (CB2_EndSafariBattle, B_OUTCOME_NO_SAFARI_BALLS).
pub const OUT_OF_BALLS_MID_BATTLE_SCRIPT: &str = "SafariZone_EventScript_OutOfBallsMidBattle";
/// The battle's end after the last ball caught the Pokemon (CB2_EndSafariBattle, gNumSafariBalls == 0 after a catch).
pub const OUT_OF_BALLS_SCRIPT: &str = "SafariZone_EventScript_OutOfBalls";

/// SafariZoneTakeStep (safari_zone.c): one step in the Safari Zone. Returns the new count and whether the time is up
/// (the count reached 0, TimesUp runs). A count already at 0 in Safari mode (it cannot come by FireRed's own play) is up too,
/// so the player is never left walking without a limit, and the count never goes below 0.
pub fn take_step(steps: u16) -> (u16, bool) {
    let left = steps.saturating_sub(1);
    (left, left == 0)
}

/// The window the start menu draws in the Safari Zone (safari_zone.c GetSafariZoneStepsAndBalls / the start menu's
/// gText_SafariStats): "{steps}/600" with the steps right-aligned to three digits, then "BALLS  {balls}" with two.
pub fn stats_text(steps: u16, balls: u8) -> String {
    format!("{:>3}/{}\nBALLS  {:>2}", steps.min(START_STEPS), START_STEPS, balls.min(99))
}

/// What a foe does in its turn of a Safari battle (HandleAction_WatchesCarefully).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Watch {
    /// "{FOE} is watching carefully!" (STRINGID_PKMNWATCHINGCAREFULLY)
    Carefully,
    /// "{FOE} is angry!" (STRINGID_PKMNANGRY): a rock was thrown and the count is not out.
    Angry,
    /// "{FOE} is eating!" (STRINGID_PKMNEATING): bait was thrown and the count is not out.
    Eating,
}

/// The Safari battle's numbers (gBattleStruct->safariRockThrowCounter, safariBaitThrowCounter, safariEscapeFactor,
/// safariCatchFactor) and the balls left.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafariBattle {
    pub rock: u8,
    pub bait: u8,
    /// The foe's flee factor: safariZoneFleeRate * 100 / 1275, at least 2 (battle_main.c 2284-2286).
    pub escape: u8,
    /// The catch factor now: the species' catchRate * 100 / 1275 at first, changed by bait and rock.
    pub catch: u8,
    /// The species' own value, which a spent rock count returns to.
    pub species_catch: u8,
    /// gNumSafariBalls.
    pub balls: u8,
    /// The last throw failed with no ball left: the battle ends as B_OUTCOME_NO_SAFARI_BALLS.
    pub out_of_balls: bool,
}

impl SafariBattle {
    /// The battle's start: `flee_rate` is the species' safariZoneFleeRate, `catch_rate` its catchRate.
    pub fn new(flee_rate: u8, catch_rate: u8, balls: u8) -> Self {
        let catch = (u32::from(catch_rate) * 100 / 1275) as u8;
        let mut escape = (u32::from(flee_rate) * 100 / 1275) as u8;
        if escape <= 1 {
            escape = 2;
        }
        Self { rock: 0, bait: 0, escape, catch, species_catch: catch, balls, out_of_balls: false }
    }
    /// The catch rate Cmd_handleballthrow uses (battle_script_commands.c 9501): safariCatchFactor * 1275 / 100, a u8.
    pub fn throw_rate(&self) -> u16 {
        (u32::from(self.catch) * 1275 / 100) as u8 as u16
    }
    /// HandleAction_ThrowBait: `roll` is Random(). The bait count grows by roll % 5 + 2 up to 6, the rock count is cleared and the
    /// catch factor is halved (never under 3 once it is 2 or less).
    pub fn throw_bait(&mut self, roll: u16) {
        self.bait = (u32::from(self.bait) + u32::from(roll % 5) + 2).min(6) as u8;
        self.rock = 0;
        self.catch >>= 1;
        if self.catch <= 2 {
            self.catch = 3;
        }
    }
    /// HandleAction_ThrowRock: the rock count grows by roll % 5 + 2 up to 6, the bait count is cleared and the catch factor doubles
    /// (at most 20).
    pub fn throw_rock(&mut self, roll: u16) {
        self.rock = (u32::from(self.rock) + u32::from(roll % 5) + 2).min(6) as u8;
        self.bait = 0;
        self.catch = (u32::from(self.catch) << 1).min(20) as u8;
    }
    /// Cmd_if_random_safari_flee: the percent chance the foe flees this turn, before the roll. With a rock count the factor doubles
    /// (at most 20), with a bait count it falls to a quarter (at least 1); then times 5.
    pub fn flee_percent(&self) -> u32 {
        let mut rate = u32::from(self.escape);
        if self.rock != 0 {
            rate = (rate * 2).min(20);
        } else if self.bait != 0 {
            rate = (rate / 4).max(1);
        }
        rate * 5
    }
    /// The foe flees when `roll` % 100 is under the percent.
    pub fn flees(&self, roll: u16) -> bool {
        u32::from(roll % 100) < self.flee_percent()
    }
    /// HandleAction_WatchesCarefully: the foe does not flee. A rock count runs down (at 0 the catch factor goes back to the species'),
    /// else a bait count does.
    pub fn watch(&mut self) -> Watch {
        if self.rock != 0 {
            self.rock -= 1;
            if self.rock == 0 {
                self.catch = self.species_catch;
                return Watch::Carefully;
            }
            Watch::Angry
        } else if self.bait != 0 {
            self.bait -= 1;
            if self.bait == 0 {
                Watch::Carefully
            } else {
                Watch::Eating
            }
        } else {
            Watch::Carefully
        }
    }
}
