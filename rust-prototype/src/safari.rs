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

#[cfg(test)]
mod tests {
    use super::*;

    /// battle_main.c 2284-2287: the catch factor is the catch rate times 100 / 1275 and the flee factor the flee rate's, at least 2; the
    /// ball's rate (battle_script_commands.c 9496-9501) is the factor times 1275 / 100, a u8: 20 gives 255 and 3 gives 38.
    #[test]
    fn the_factors_start_from_the_species_rows_as_firered_makes_them() {
        for (catch_rate, flee_rate, catch, escape) in [(255u8, 0u8, 20u8, 2u8), (45, 0, 3, 2), (3, 30, 0, 2), (190, 25, 14, 2), (255, 255, 20, 20), (0, 130, 0, 10)] {
            let sf = SafariBattle::new(flee_rate, catch_rate, 30);
            assert_eq!((sf.catch, sf.escape, sf.species_catch), (catch, escape, catch), "catch {catch_rate} flee {flee_rate}");
        }
        assert_eq!((SafariBattle::new(0, 255, 30).throw_rate(), SafariBattle::new(0, 45, 30).throw_rate()), (255, 38));
        assert_eq!(SafariBattle::new(0, 0, 30).throw_rate(), 0, "a catch rate of 0 can never catch");
    }

    /// HandleAction_ThrowBait and HandleAction_ThrowRock (battle_main.c 4383-4410): each adds Random() % 5 + 2 to its count (at most 6) and
    /// clears the other's; bait halves the catch factor and never leaves 2 or less (it becomes 3), rock doubles it up to 20.
    #[test]
    fn bait_and_rock_change_the_counts_and_the_catch_factor_as_the_decomp_does() {
        let mut sf = SafariBattle::new(0, 255, 30);
        for want in [10u8, 5, 3, 3] {
            sf.throw_bait(0);
            assert_eq!(sf.catch, want);
        }
        assert_eq!((sf.bait, sf.rock), (6, 0), "2 + 2 + 2 = 6, and no more");
        sf.throw_rock(4);
        assert_eq!((sf.rock, sf.bait, sf.catch), (6, 0, 6), "4 % 5 + 2 = 6; the bait is cleared; 3 doubled");
        for want in [12u8, 20, 20] {
            sf.throw_rock(0);
            assert_eq!(sf.catch, want);
        }
        sf.throw_bait(7);
        assert_eq!((sf.bait, sf.rock, sf.catch), (4, 0, 10), "7 % 5 + 2 = 4");
        // A roll of any size: the count adds roll % 5 + 2.
        let mut sf = SafariBattle::new(0, 45, 30);
        sf.throw_rock(65535);
        assert_eq!(u32::from(sf.rock), 65535u32 % 5 + 2);
    }

    /// Cmd_if_random_safari_flee (battle_ai_script_commands.c 1713-1736): the flee percent is the factor times 5, doubled (at most 20 before
    /// the 5) while rocks count, quartered (at least 1) while bait counts; the foe flees when Random() % 100 is under it.
    #[test]
    fn the_foe_flees_by_the_factor_with_rock_and_bait() {
        let mut sf = SafariBattle::new(130, 255, 30);
        assert_eq!((sf.escape, sf.flee_percent()), (10, 50));
        assert!(sf.flees(49) && !sf.flees(50) && sf.flees(149) && !sf.flees(150), "a roll is taken % 100");
        sf.throw_rock(0);
        assert_eq!(sf.flee_percent(), 100, "doubled to 20, times 5");
        assert!(sf.flees(99));
        sf.throw_bait(0);
        assert_eq!(sf.flee_percent(), 10, "10 / 4 = 2, times 5");
        let mut slow = SafariBattle::new(0, 255, 30);
        assert_eq!(slow.flee_percent(), 10, "the factor is at least 2");
        slow.throw_bait(0);
        assert_eq!(slow.flee_percent(), 5, "2 / 4 is 0, kept at 1 : 5");
    }

    /// HandleAction_WatchesCarefully (battle_main.c 4335-4366): a rock count runs down one a turn ("is angry!" while it lasts; at 0 the catch
    /// factor goes back to the species' and the foe "is watching carefully!"); with none, a bait count does ("is eating!" while it lasts).
    #[test]
    fn the_foe_s_turn_runs_the_counts_down_and_restores_the_catch_factor() {
        let mut sf = SafariBattle::new(0, 255, 30);
        sf.throw_rock(0);
        assert_eq!((sf.rock, sf.catch), (2, 20));
        assert_eq!(sf.watch(), Watch::Angry);
        assert_eq!(sf.watch(), Watch::Carefully);
        assert_eq!((sf.rock, sf.catch), (0, 20), "back to the species' own 20");
        let mut sf = SafariBattle::new(0, 45, 30);
        sf.throw_rock(0);
        assert_eq!(sf.catch, 6);
        sf.watch();
        sf.watch();
        assert_eq!(sf.catch, 3, "the rock's doubling is undone with the count");
        let mut sf = SafariBattle::new(0, 255, 30);
        sf.throw_bait(1);
        assert_eq!(sf.bait, 3);
        assert_eq!((sf.watch(), sf.watch(), sf.watch()), (Watch::Eating, Watch::Eating, Watch::Carefully));
        assert_eq!(sf.catch, 10, "the bait's halving stays for the rest of the battle");
        assert_eq!(sf.watch(), Watch::Carefully, "no count: watching carefully");
    }

    /// safari_zone.c: 30 balls and 600 steps at the start; a step takes one and the last one ends the game; the count never goes below 0;
    /// the start menu's window shows the counts as FireRed's gText_SafariStats.
    #[test]
    fn the_steps_run_out_with_the_time_up_and_the_window_shows_them() {
        assert_eq!((START_BALLS, START_STEPS), (30, 600));
        let mut steps = START_STEPS;
        let mut taken = 0;
        loop {
            let (left, up) = take_step(steps);
            steps = left;
            taken += 1;
            if up {
                break;
            }
        }
        assert_eq!((taken, steps), (600, 0), "the time is up at the 600th step");
        assert_eq!(take_step(0), (0, true));
        assert_eq!(stats_text(600, 30), "600/600
BALLS  30");
        assert_eq!(stats_text(7, 3), "  7/600
BALLS   3");
    }
}
