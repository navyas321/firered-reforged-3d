//! The Game Corner's slot machines, ported from FireRed's own `src/slot_machine.c` (the pinned pokefirered), the rules and the
//! game's loop, with no drawing: reels, the bias that decides what a machine gives, the stops, the payout and the betting
//! rounds. The screen (src/slot_screen.rs) draws what `Game` says and feeds it the player's keys, sixty times a second as the
//! GBA ran it. Every function says the C function it is. Randomness is `Random()` (`State::rng`), so a game's draws are the
//! original's.
//!
//! Where the C reads outside an array (a position below 0 in StopReel1's first loop, line 1361) the bytes are the ones that lie
//! before `sReelIconAnimByReelAndPos` in the ROM, see `before_reel_zero`; where the C waits on a task or a fanfare of the GBA's own, the wait is
//! a number of frames named below: `FADE_FRAMES` and `HELP_FRAMES` are this port's reading of the GBA's fade and slide, the
//! fanfares' lengths are the source's (sound.c).
use crate::core::State;

pub const NUM_REELS: usize = 3;
/// Total number of icons per reel.
pub const REEL_LENGTH: i16 = 21;
/// 3 horizontal, 2 diagonal.
pub const NUM_MATCH_LINES: usize = 5;
/// sSlotMachineIndices (field_specials.c 365-386): GetRandomSlotMachineId's table; machine 0 is the commonest.
pub const MACHINE_INDICES: [u8; 22] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 5];

// The icons (enum in slot_machine.c). FireRed's art: Psyduck, Magnemite, Shellder.
pub const ICON_7: u8 = 0;
pub const ICON_ROCKET: u8 = 1;
pub const ICON_PIKACHU: u8 = 2;
pub const ICON_PSYDUCK: u8 = 3;
pub const ICON_CHERRIES: u8 = 4;
pub const ICON_MAGNEMITE: u8 = 5;
pub const ICON_SHELLDER: u8 = 6;

// The payout classes (enum in slot_machine.c).
pub const PAYOUT_NONE: usize = 0;
pub const PAYOUT_CHERRIES2: usize = 1;
pub const PAYOUT_CHERRIES3: usize = 2;
pub const PAYOUT_MAGSHELL: usize = 3;
pub const PAYOUT_PIKAPSY: usize = 4;
pub const PAYOUT_ROCKET: usize = 5;
pub const PAYOUT_7: usize = 6;
const NUM_PAYOUT_TYPES: usize = 7;

/// sSecondReelBiasCheckIndices.
const SECOND_REEL_BIAS_CHECK: [[usize; 2]; 15] = [
    [0, 3], [0, 6], [3, 6],
    [1, 4], [1, 7], [4, 7],
    [2, 5], [2, 8], [5, 8],
    [0, 4], [0, 8], [4, 8],
    [2, 4], [2, 6], [4, 6],
];
/// sThirdReelBiasCheckIndices: top row, middle row, bottom row, tl-br, bl-tr.
const THIRD_REEL_BIAS_CHECK: [[usize; 3]; NUM_MATCH_LINES] = [[0, 3, 6], [1, 4, 7], [2, 5, 8], [0, 4, 8], [2, 4, 6]];
/// sRowAttributes: the three cells of a line and the least bet that plays it: tl-br, top, middle, bottom, bl-tr.
const ROW_ATTRIBUTES: [[usize; 4]; NUM_MATCH_LINES] = [[0, 4, 8, 3], [0, 3, 6, 2], [1, 4, 7, 1], [2, 5, 8, 2], [2, 4, 6, 3]];
/// sReelBiasChances: per machine (0 to 5), the cumulative chance (out of 0x4000) of each class.
const REEL_BIAS_CHANCES: [[u16; NUM_PAYOUT_TYPES]; 6] = [
    [0x1fa1, 0x2eab, 0x3630, 0x39f3, 0x3bd4, 0x3bfc, 0x0049],
    [0x1f97, 0x2ea2, 0x3627, 0x39e9, 0x3bca, 0x3bf8, 0x0049],
    [0x1f91, 0x2e9b, 0x3620, 0x39e3, 0x3bc4, 0x3bf4, 0x0049],
    [0x1f87, 0x2e92, 0x3617, 0x39d9, 0x3bba, 0x3bef, 0x0050],
    [0x1f7f, 0x2e89, 0x360e, 0x39d1, 0x3bb2, 0x3bea, 0x0050],
    [0x1fc9, 0x2efc, 0x3696, 0x3a63, 0x3c49, 0x3c8b, 0x0073],
];
/// sReelIconAnimByReelAndPos: the icons of each reel, top to bottom of its 21 places.
pub const REEL_ICONS: [[u8; 21]; NUM_REELS] = [
    [
        ICON_7, ICON_PSYDUCK, ICON_CHERRIES, ICON_ROCKET, ICON_PIKACHU, ICON_SHELLDER, ICON_PIKACHU, ICON_MAGNEMITE, ICON_7, ICON_SHELLDER,
        ICON_PSYDUCK, ICON_ROCKET, ICON_CHERRIES, ICON_PIKACHU, ICON_SHELLDER, ICON_7, ICON_MAGNEMITE, ICON_PIKACHU, ICON_ROCKET, ICON_SHELLDER,
        ICON_PIKACHU,
    ],
    [
        ICON_7, ICON_MAGNEMITE, ICON_CHERRIES, ICON_PSYDUCK, ICON_ROCKET, ICON_MAGNEMITE, ICON_CHERRIES, ICON_PSYDUCK, ICON_PIKACHU, ICON_MAGNEMITE,
        ICON_CHERRIES, ICON_PSYDUCK, ICON_7, ICON_MAGNEMITE, ICON_CHERRIES, ICON_ROCKET, ICON_PSYDUCK, ICON_SHELLDER, ICON_MAGNEMITE, ICON_PSYDUCK,
        ICON_CHERRIES,
    ],
    [
        ICON_7, ICON_PSYDUCK, ICON_SHELLDER, ICON_MAGNEMITE, ICON_PIKACHU, ICON_PSYDUCK, ICON_SHELLDER, ICON_MAGNEMITE, ICON_PIKACHU, ICON_PSYDUCK,
        ICON_MAGNEMITE, ICON_SHELLDER, ICON_PIKACHU, ICON_PSYDUCK, ICON_MAGNEMITE, ICON_SHELLDER, ICON_PIKACHU, ICON_PSYDUCK, ICON_MAGNEMITE,
        ICON_SHELLDER, ICON_ROCKET,
    ],
];
/// sPayoutTable: coins for each class (per winning line).
pub const PAYOUT_TABLE: [u16; NUM_PAYOUT_TYPES] = [0, 2, 6, 8, 15, 100, 300];

/// How many frames the leaving fade takes (SlotsTask_FadeOut: BeginNormalPaletteFade 0 to 16, two steps a frame).
pub const FADE_FRAMES: u32 = 8;
/// How many frames the COMBOS window takes to slide open or shut (SlotsTask_ShowHelp: 16 pixels of 256 a frame).
pub const HELP_FRAMES: u32 = 16;
/// How long the fanfares are, in frames (sFanfares, sound.c 50; sound.rs FANFARES): MUS_SLOTS_WIN 150, MUS_SLOTS_JACKPOT 250.
pub const FANFARE_WIN: u32 = 150;
pub const FANFARE_JACKPOT: u32 = 250;

/// TestReelIconAttribute (slot_machine.c 1638-1658).
pub fn test_icon(attr: usize, icon: u8) -> bool {
    match attr {
        PAYOUT_NONE => icon != ICON_CHERRIES,
        PAYOUT_CHERRIES2 | PAYOUT_CHERRIES3 => icon == ICON_CHERRIES,
        PAYOUT_MAGSHELL => icon == ICON_MAGNEMITE || icon == ICON_SHELLDER,
        PAYOUT_PIKAPSY => icon == ICON_PIKACHU || icon == ICON_PSYDUCK,
        PAYOUT_ROCKET => icon == ICON_ROCKET,
        PAYOUT_7 => icon == ICON_7,
        _ => false,
    }
}

/// The machines standing on the Game Corner's floor: every bg event whose script starts a slot machine (SlotMachine0 to 21; three are
/// the broken ones, UnusableSlotMachine), with the side the machine's face points to: toward the player, who stands on the side the
/// bg event says he must face the machine from (`player_facing_dir`: facing west, he stands east of it, so its face points east).
pub fn machines(signs: &[crate::Sign]) -> Vec<(crate::Cell, crate::Cell)> {
    use crate::{EAST, NORTH, SOUTH, WEST};
    signs
        .iter()
        .filter(|s| s.script.contains("SlotMachine"))
        .map(|s| {
            let toward = match s.facing.as_deref() {
                Some("west") => EAST,
                Some("east") => WEST,
                Some("north") => SOUTH,
                Some("south") => NORTH,
                _ => SOUTH,
            };
            (s.at, toward)
        })
        .collect()
}

/// ReelIconToPayoutRank.
fn icon_rank(icon: u8) -> usize {
    match icon {
        ICON_MAGNEMITE | ICON_SHELLDER => PAYOUT_MAGSHELL,
        ICON_PIKACHU | ICON_PSYDUCK => PAYOUT_PIKAPSY,
        ICON_ROCKET => PAYOUT_ROCKET,
        ICON_7 => PAYOUT_7,
        _ => PAYOUT_CHERRIES2,
    }
}

/// The bytes before `sReelIconAnimByReelAndPos[0][0]` (slot_machine.c 318). `StopReel1`'s first loop (line 1357 sets
/// `destPos = nextPos - i + 1`, the check on lines 1359-1360 only guards `>= REEL_LENGTH`) reads `[0][destPos]` with `destPos` as low
/// as -3 (nextPos 0, i 4) on reel 0 when the machine has no bias (`machineBias == 0 && whichReel == 0`, line 1353). That table is
/// the next object after `sReelBiasChances` (line 261), a `u16[][7]` whose last entries are `[PAYOUT_ROCKET] = 0x3c8b` and
/// `[PAYOUT_7] = 0x0073`; the compiler lays const data out in source order and a `u8` array needs no padding, so (little endian)
/// the bytes at -3, -2 and -1 are 0x3c, 0x73 and 0x00. Not the reel's icons wrapped round. This holds only while the ROM keeps the
/// source order; the original ROM was not read here.
fn before_reel_zero(pos: i16) -> u8 {
    match pos {
        -3 => 0x3c,
        -2 => 0x73,
        _ => 0x00,
    }
}

fn icon_at(reel: usize, pos: i16) -> u8 {
    if reel == 0 && pos < 0 {
        return before_reel_zero(pos);
    }
    REEL_ICONS[reel][pos.rem_euclid(REEL_LENGTH) as usize]
}

/// struct SlotMachineState: what the reels and the machine hold.
#[derive(Clone, Debug, Default)]
pub struct Machine {
    pub machine_idx: usize,
    pub current_reel: usize,
    pub machine_bias: usize,
    pub reward_class: usize,
    pub bias_cooldown: u16,
    pub bet: u16,
    pub reel_spinning: [bool; NUM_REELS],
    pub reel_pos: [i16; NUM_REELS],
    pub reel_subpixel: [i16; NUM_REELS],
    pub dest_pos: [i16; NUM_REELS],
    pub stop_order: [usize; NUM_REELS],
    pub reel2_bias_in_play: bool,
    pub win_flags: [bool; NUM_MATCH_LINES],
    pub payout: u16,
}

impl Machine {
    /// PlaySlotMachine + InitSlotMachineState: a machine above 5 is machine 0.
    pub fn new(machine_idx: usize) -> Self {
        Self {
            machine_idx: if machine_idx >= REEL_BIAS_CHANCES.len() { 0 } else { machine_idx },
            dest_pos: [REEL_LENGTH; NUM_REELS],
            ..Default::default()
        }
    }

    /// Task_SpinReels: one frame of the three reels.
    pub fn spin(&mut self) {
        for i in 0..NUM_REELS {
            if self.reel_spinning[i] || self.reel_subpixel[i] != 0 {
                if self.reel_subpixel[i] != 0 || self.reel_pos[i] != self.dest_pos[i] {
                    self.reel_subpixel[i] += 1;
                    if self.reel_subpixel[i] > 2 {
                        self.reel_subpixel[i] = 0;
                        self.reel_pos[i] -= 1;
                        if self.reel_pos[i] < 0 {
                            self.reel_pos[i] = REEL_LENGTH - 1;
                        }
                    }
                    if self.reel_pos[i] != self.dest_pos[i] {
                        continue;
                    }
                }
                self.dest_pos[i] = REEL_LENGTH;
                self.reel_spinning[i] = false;
            }
        }
    }

    /// StartReels.
    pub fn start_reels(&mut self) {
        self.reel_spinning = [true; NUM_REELS];
    }

    /// GetNextReelPosition.
    fn next_pos(&self, reel: usize) -> i16 {
        let mut p = self.reel_pos[reel];
        if self.reel_subpixel[reel] != 0 {
            p -= 1;
            if p < 0 {
                p = REEL_LENGTH - 1;
            }
        }
        p
    }

    /// StopCurrentReel: the player pressed A for reel `which`.
    pub fn stop_reel(&mut self, which: usize, state: &mut State) {
        match which {
            0 => self.stop_reel1(which, state),
            1 => self.stop_reel2(which),
            _ => self.stop_reel3(which),
        }
    }

    /// StopReel1 (slot_machine.c 1345-1408).
    fn stop_reel1(&mut self, which: usize, state: &mut State) {
        let next = self.next_pos(which);
        let mut sample: Vec<i16> = Vec::new();
        if self.machine_bias == 0 && which == 0 {
            for i in 0..5i16 {
                let mut dest = next - i + 1;
                let mut j = 0;
                while j < 3 {
                    if dest >= REEL_LENGTH {
                        dest = 0;
                    }
                    if test_icon(1, icon_at(which, dest)) {
                        break;
                    }
                    j += 1;
                    dest += 1;
                }
                if j == 3 {
                    sample.push(i);
                }
            }
        } else if self.machine_bias != 1 || which == 0 {
            let mut dest = next + 1;
            for _ in 0..3 {
                if dest >= REEL_LENGTH {
                    dest = 0;
                }
                if test_icon(self.machine_bias, icon_at(which, dest)) {
                    sample = vec![0];
                    break;
                }
                dest += 1;
            }
            let mut dest = next;
            for i in 0..4i16 {
                if dest < 0 {
                    dest = REEL_LENGTH - 1;
                }
                if test_icon(self.machine_bias, icon_at(which, dest)) {
                    sample.push(i + 1);
                }
                dest -= 1;
            }
        }
        let pick = if sample.is_empty() {
            (state.rng.next16() % 5) as i16
        } else {
            sample[usize::from(state.rng.next16()) % sample.len()]
        };
        let mut dest = next - pick;
        if dest < 0 {
            dest += REEL_LENGTH;
        }
        self.stop_order[0] = which;
        self.dest_pos[which] = dest;
    }

    /// StopReel2 (slot_machine.c 1410-1455).
    fn stop_reel2(&mut self, which: usize) {
        let first = self.stop_order[0];
        let mut first_pos = self.reel_pos[first] + 1;
        if first_pos >= REEL_LENGTH {
            first_pos = 0;
        }
        let next = self.next_pos(which);
        let mut pos = next + 1;
        if pos >= REEL_LENGTH {
            pos = 0;
        }
        let mut possible: Vec<i16> = Vec::new();
        for i in 0..5i16 {
            if two_reel_bias_check(first, first_pos, which, pos, self.machine_bias) {
                possible.push(i);
            }
            pos -= 1;
            if pos < 0 {
                pos = REEL_LENGTH - 1;
            }
        }
        let pick = if possible.is_empty() {
            self.reel2_bias_in_play = false;
            if self.machine_bias == PAYOUT_ROCKET || self.machine_bias == PAYOUT_7 { 4 } else { 0 }
        } else {
            self.reel2_bias_in_play = true;
            possible[0]
        };
        let mut dest = next - pick;
        if dest < 0 {
            dest += REEL_LENGTH;
        }
        self.stop_order[1] = which;
        self.dest_pos[which] = dest;
    }

    /// StopReel3 (slot_machine.c 1457-1493).
    fn stop_reel3(&mut self, which: usize) {
        let next = self.next_pos(which);
        let mut test = next;
        let mut possible: Vec<i16> = Vec::new();
        for i in 0..5i16 {
            if self.one_reel_bias_check(which, test, self.machine_bias) {
                possible.push(i);
            }
            test -= 1;
            if test < 0 {
                test = 20;
            }
        }
        let pick = if possible.is_empty() {
            if self.machine_bias == PAYOUT_ROCKET || self.machine_bias == PAYOUT_7 { 4 } else { 0 }
        } else {
            possible[0]
        };
        let mut dest = next - pick;
        if dest < 0 {
            dest += REEL_LENGTH;
        }
        self.dest_pos[which] = dest;
    }

    /// OneReelBiasCheck (slot_machine.c 1568-1636).
    fn one_reel_bias_check(&self, reel: usize, reel_pos: i16, bias: usize) -> bool {
        let mut icons = [0u8; 9];
        let wrap = |p: i16| if p >= REEL_LENGTH { 0 } else { p };
        let mut first = wrap(self.reel_pos[self.stop_order[0]] + 1);
        let mut second = wrap(self.reel_pos[self.stop_order[1]] + 1);
        let mut third = wrap(reel_pos + 1);
        for i in 0..3 {
            icons[self.stop_order[0] * 3 + i] = icon_at(self.stop_order[0], first);
            icons[self.stop_order[1] * 3 + i] = icon_at(self.stop_order[1], second);
            icons[reel * 3 + i] = icon_at(reel, third);
            first = wrap(first + 1);
            second = wrap(second + 1);
            third = wrap(third + 1);
        }
        let pair = |l: &[usize; 3]| icons[l[0]] == icons[l[1]];
        let triple = |l: &[usize; 3]| icons[l[0]] == icons[l[1]] && icons[l[0]] == icons[l[2]];
        match bias {
            PAYOUT_NONE => {
                if icons[..3].iter().any(|&i| test_icon(1, i)) {
                    return false;
                }
                !THIRD_REEL_BIAS_CHECK.iter().any(triple)
            }
            PAYOUT_CHERRIES2 => {
                if THIRD_REEL_BIAS_CHECK.iter().any(|l| pair(l) && test_icon(bias, icons[l[0]])) {
                    return false;
                }
                icons[..3].iter().any(|&i| test_icon(bias, i))
            }
            PAYOUT_CHERRIES3 => THIRD_REEL_BIAS_CHECK.iter().any(|l| pair(l) && test_icon(bias, icons[l[0]])),
            _ => THIRD_REEL_BIAS_CHECK.iter().any(|l| triple(l) && test_icon(bias, icons[l[0]])),
        }
    }

    /// CalcSlotBias (slot_machine.c 1680-1705).
    pub fn calc_bias(&mut self, state: &mut State) {
        let rval = state.rng.next16() / 4;
        let chances = &REEL_BIAS_CHANCES[self.machine_idx];
        let mut i = 0;
        while i < NUM_PAYOUT_TYPES - 1 {
            if rval < chances[i] {
                break;
            }
            i += 1;
        }
        if self.machine_bias < PAYOUT_ROCKET {
            if self.bias_cooldown == 0 && (state.rng.next16() & 0x3FFF) < chances[PAYOUT_7] {
                self.bias_cooldown = if state.rng.next16() & 1 != 0 { 5 } else { 60 };
            }
            if self.bias_cooldown != 0 {
                // (int)(0.7 * 0x3FFF): the 70 percent.
                if i == 0 && (state.rng.next16() & 0x3FFF) < 11468 {
                    self.bias_cooldown = if state.rng.next16() & 1 != 0 { 5 } else { 60 };
                }
                self.bias_cooldown -= 1;
            }
            self.machine_bias = i;
        }
    }

    /// ResetMachineBias.
    pub fn reset_bias(&mut self) {
        self.machine_bias = 0;
    }

    /// The nine cells the player sees: reel by reel, top to bottom (CalcPayout's visibleIcons).
    pub fn visible(&self) -> [u8; 9] {
        let mut v = [0u8; 9];
        for reel in 0..NUM_REELS {
            for row in 0..3 {
                v[reel * 3 + row] = icon_at(reel, self.reel_pos[reel] + 1 + row as i16);
            }
        }
        v
    }

    /// CalcPayout (slot_machine.c 1712-1764): sets `win_flags` and `payout` from where the reels stand and the bet; the best class.
    pub fn calc_payout(&mut self) -> usize {
        self.win_flags = [false; NUM_MATCH_LINES];
        let v = self.visible();
        self.payout = 0;
        let mut best = 0;
        for (i, row) in ROW_ATTRIBUTES.iter().enumerate() {
            if self.bet < row[3] as u16 {
                continue;
            }
            let (a, b, c) = (v[row[0]], v[row[1]], v[row[2]]);
            let cur = if test_icon(1, a) {
                if test_icon(2, b) { 2 } else { 1 }
            } else if a == b && a == c {
                icon_rank(a)
            } else {
                0
            };
            if cur != 0 {
                self.win_flags[i] = true;
                self.payout += PAYOUT_TABLE[cur];
            }
            best = best.max(cur);
        }
        best
    }
}

/// TwoReelBiasCheck (slot_machine.c 1495-1566).
fn two_reel_bias_check(reel0: usize, mut pos0: i16, reel1: usize, mut pos1: i16, icon: usize) -> bool {
    let mut icons = [7u8; 9];
    for i in 0..3 {
        icons[3 * reel0 + i] = icon_at(reel0, pos0);
        icons[3 * reel1 + i] = icon_at(reel1, pos1);
        pos0 += 1;
        if pos0 >= REEL_LENGTH {
            pos0 = 0;
        }
        pos1 += 1;
        if pos1 >= REEL_LENGTH {
            pos1 = 0;
        }
    }
    let same = |k: usize| icons[SECOND_REEL_BIAS_CHECK[k][0]] == icons[SECOND_REEL_BIAS_CHECK[k][1]];
    match icon {
        0 => {
            if icons[..3].iter().any(|&i| test_icon(1, i)) {
                return false;
            }
            return (0..15).any(same);
        }
        1 => {
            if reel0 == 0 || reel1 == 0 {
                if (reel0 == 1 || reel1 == 1) && (0..15).step_by(3).any(same) {
                    return false;
                }
                return icons[..3].iter().any(|&i| test_icon(icon, i));
            }
            return true;
        }
        2 => {
            if reel0 == 2 || reel1 == 2 {
                // "wrong level" in the source: a cherry anywhere of the nine.
                return icons.iter().any(|&i| test_icon(icon, i));
            }
        }
        _ => {}
    }
    (0..15).any(|k| same(k) && test_icon(icon, icons[SECOND_REEL_BIAS_CHECK[k][0]]))
}

/// The keys of one frame (JOY_NEW and JOY_HELD of the C).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub down: bool,
    pub r: bool,
    pub a: bool,
    pub b: bool,
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub start: bool,
    /// A is held (JOY_HELD(A_BUTTON)): the payout counts faster.
    pub a_held: bool,
    /// Yes (true) or no (false) of the QUIT question: the screen's cursor, read where the C reads Menu_ProcessInput.
    pub quit_yes: bool,
}

/// The main task (the MainTask_* functions of the C).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Loop,
    NoCoins,
    Help,
    ConfirmExit,
    DarnNoPayout,
    WinPayout,
    Exit,
}

/// The clefairies' animation (SetClefairySpriteAnim).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clefairy {
    Neutral,
    Spinning,
    Payout,
    Lose,
}

/// What the screen should say aloud: the C's PlaySE and PlayFanfare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// SE_RS_SHOP: a coin bet.
    Bet,
    /// SE_CONTEST_PLACE: a reel stopped.
    Stop,
    /// SE_PIN: a coin paid out.
    Pin,
    /// SE_WIN_OPEN: the COMBOS window.
    Window,
    /// MUS_SLOTS_WIN or MUS_SLOTS_JACKPOT.
    Fanfare { jackpot: bool },
}

/// One play at a machine, from the question to the exit.
#[derive(Clone, Debug)]
pub struct Game {
    pub machine: Machine,
    pub task: Task,
    /// data[0], data[1] of the running task.
    d: [i32; 2],
    /// IsSlotMachineSetupTaskActive(0): frames the screen's own work (fade, window) still takes.
    busy: u32,
    /// The COMBOS window, 0 (shut) to HELP_FRAMES (open).
    pub help: u32,
    pub clefairy: Clefairy,
    /// The winning lines flash (Task_FlashWinningLine) until the win is over.
    pub flashing: bool,
    /// Which reel's button is down (PressReelButton), until the buttons are released.
    pub pressed: [bool; NUM_REELS],
    /// The QUIT? question is asked.
    pub asking_quit: bool,
    /// The "run out of COINS" line is on the screen.
    pub out_of_coins: bool,
    /// Frames of the fanfare left (IsFanfareTaskInactive is zero).
    fanfare: u32,
    /// The coins the payout counts to, for the screen's digits: the machine's `payout` is what is left.
    pub fading: u32,
    pub done: bool,
    pub sounds: Vec<Sound>,
    /// How many times 7 7 7 paid (GAME_STAT_SLOT_JACKPOTS).
    /// The reels were set spinning since this was last taken (SetQLPlayedTheSlots, slot_machine.c 1008).
    pub played: bool,
    pub jackpots: u32,
}

impl Game {
    pub fn new(machine_idx: usize) -> Self {
        Self {
            machine: Machine::new(machine_idx),
            task: Task::Loop,
            d: [0, 0],
            busy: 0,
            help: 0,
            clefairy: Clefairy::Neutral,
            flashing: false,
            pressed: [false; NUM_REELS],
            asking_quit: false,
            out_of_coins: false,
            fanfare: 0,
            fading: 0,
            done: false,
            sounds: Vec::new(),
            jackpots: 0,
            played: false,
        }
    }
    fn set_task(&mut self, task: Task) {
        self.task = task;
        self.d = [0, 0];
    }
    fn fanfare_inactive(&self) -> bool {
        self.fanfare == 0
    }
    /// The bet lights of SetLineStatesByBet: which of the five lines are lit for the bet (tl-br, top, middle, bottom, bl-tr).
    pub fn lit_lines(&self) -> [bool; NUM_MATCH_LINES] {
        let b = self.machine.bet;
        [b >= 3, b >= 2, b >= 1, b >= 2, b >= 3]
    }
    /// One frame: MainTask (priority 0), Task_SpinReels (1), then the screen's own tasks (2). `keys` are the new presses.
    pub fn step(&mut self, keys: Keys, state: &mut State) {
        if self.done {
            return;
        }
        match self.task {
            Task::Loop => self.main_loop(keys, state),
            Task::NoCoins => self.no_coins(keys),
            Task::Help => self.help_task(keys),
            Task::ConfirmExit => self.confirm_exit(keys, state),
            Task::DarnNoPayout => self.darn(),
            Task::WinPayout => self.win(keys, state),
            Task::Exit => self.exit(),
        }
        self.machine.spin();
        self.fanfare = self.fanfare.saturating_sub(1);
        self.busy = self.busy.saturating_sub(1);
    }

    /// MainTask_SlotsGameLoop.
    fn main_loop(&mut self, keys: Keys, state: &mut State) {
        let m = &mut self.machine;
        match self.d[0] {
            0 => {
                if state.coins == 0 {
                    self.set_task(Task::NoCoins);
                } else if keys.down {
                    m.bet += 1;
                    state.remove_coins(1);
                    self.sounds.push(Sound::Bet);
                    self.d[0] = 1;
                } else if keys.r {
                    let to_add = 3 - i32::from(m.bet);
                    if i32::from(state.coins) >= to_add {
                        m.bet = 3;
                        state.remove_coins(to_add as u16);
                    } else {
                        m.bet += state.coins;
                        state.coins = 0;
                    }
                    self.sounds.push(Sound::Bet);
                    self.d[0] = 1;
                } else if keys.a && m.bet != 0 {
                    self.d[0] = 2;
                } else if keys.b {
                    self.set_task(Task::ConfirmExit);
                } else if keys.right {
                    self.set_task(Task::Help);
                }
            }
            1 => {
                self.d[0] = if m.bet == 3 || state.coins == 0 { 2 } else { 0 };
            }
            2 => {
                m.calc_bias(state);
                m.start_reels();
                self.played = true;
                m.current_reel = 0;
                self.clefairy = Clefairy::Spinning;
                self.d[0] = 3;
            }
            3 => {
                if self.busy == 0 && keys.a {
                    self.sounds.push(Sound::Stop);
                    let reel = m.current_reel;
                    m.stop_reel(reel, state);
                    if reel < NUM_REELS {
                        self.pressed[reel] = true;
                    }
                    self.d[0] = 4;
                }
            }
            _ => {
                if !m.reel_spinning[m.current_reel] && self.busy == 0 {
                    m.current_reel += 1;
                    if m.current_reel >= NUM_REELS {
                        m.reward_class = m.calc_payout();
                        m.bet = 0;
                        m.current_reel = 0;
                        if m.reward_class == PAYOUT_NONE {
                            self.set_task(Task::DarnNoPayout);
                        } else {
                            if m.reward_class == PAYOUT_7 {
                                self.jackpots += 1;
                            }
                            m.reset_bias();
                            self.set_task(Task::WinPayout);
                        }
                    } else {
                        self.d[0] = 3;
                    }
                }
            }
        }
    }

    /// MainTask_NoCoinsGameOver.
    fn no_coins(&mut self, keys: Keys) {
        match self.d[0] {
            0 => {
                self.out_of_coins = true;
                self.d[0] = 1;
            }
            1 => self.d[0] = 2,
            _ => {
                if keys.a || keys.b || keys.left || keys.right || keys.up || keys.down {
                    self.set_task(Task::Exit);
                }
            }
        }
    }

    /// MainTask_ShowHelp.
    fn help_task(&mut self, keys: Keys) {
        match self.d[0] {
            0 => {
                self.sounds.push(Sound::Window);
                self.busy = HELP_FRAMES + 1;
                self.d[0] = 1;
            }
            1 => {
                self.help = HELP_FRAMES - self.busy.min(HELP_FRAMES);
                if self.busy == 0 {
                    self.help = HELP_FRAMES;
                    self.d[0] = 2;
                }
            }
            2 => {
                if keys.left {
                    self.sounds.push(Sound::Window);
                    self.busy = HELP_FRAMES + 1;
                    self.d[0] = 3;
                }
            }
            _ => {
                self.help = self.busy.min(HELP_FRAMES);
                if self.busy == 0 {
                    self.help = 0;
                    self.set_task(Task::Loop);
                }
            }
        }
    }

    /// MainTask_ConfirmExitGame: QUIT? YES gives the bet back and leaves; NO or B plays on.
    fn confirm_exit(&mut self, keys: Keys, state: &mut State) {
        match self.d[0] {
            0 => {
                self.asking_quit = true;
                self.d[0] = 1;
            }
            1 => self.d[0] = 2,
            2 => {
                // Menu_ProcessInputNoWrapClearOnChoose: A on a row answers it, B answers no.
                if keys.a {
                    if keys.quit_yes {
                        state.add_coins(self.machine.bet);
                        self.asking_quit = false;
                        self.set_task(Task::Exit);
                    } else {
                        self.asking_quit = false;
                        self.set_task(Task::Loop);
                    }
                } else if keys.b {
                    self.asking_quit = false;
                    self.set_task(Task::Loop);
                }
            }
            _ => {}
        }
    }

    /// MainTask_DarnNoPayout.
    fn darn(&mut self) {
        match self.d[0] {
            0 => {
                self.clefairy = Clefairy::Lose;
                self.d[1] = 0;
                self.d[0] = 1;
            }
            1 => {
                self.d[1] += 1;
                if self.d[1] > 60 {
                    self.clefairy = Clefairy::Neutral;
                    self.pressed = [false; NUM_REELS];
                    self.d[0] = 2;
                }
            }
            _ => self.set_task(Task::Loop),
        }
    }

    /// MainTask_WinHandlePayout.
    fn win(&mut self, keys: Keys, state: &mut State) {
        let jackpot = self.machine.reward_class == PAYOUT_ROCKET || self.machine.reward_class == PAYOUT_7;
        match self.d[0] {
            0 => {
                self.sounds.push(Sound::Fanfare { jackpot });
                self.fanfare = if jackpot { FANFARE_JACKPOT } else { FANFARE_WIN };
                self.clefairy = Clefairy::Payout;
                self.flashing = true;
                self.d[1] = 8;
                self.d[0] = 1;
            }
            1 => {
                self.d[1] += 1;
                if self.d[1] > 120 {
                    self.d[1] = if keys.a_held { 2 } else { 8 };
                    self.d[0] = 2;
                }
            }
            2 => {
                if self.fanfare_inactive() && keys.start {
                    state.add_coins(self.machine.payout);
                    self.machine.payout = 0;
                } else {
                    self.d[1] -= 1;
                    if self.d[1] == 0 {
                        if self.fanfare_inactive() {
                            self.sounds.push(Sound::Pin);
                        }
                        if self.machine.payout != 0 {
                            state.add_coins(1);
                            self.machine.payout -= 1;
                        }
                        self.d[1] = if keys.a_held { 2 } else { 8 };
                    }
                }
                if self.machine.payout == 0 {
                    self.d[0] = 3;
                }
            }
            3 => {
                if self.fanfare_inactive() {
                    self.flashing = false;
                    self.clefairy = Clefairy::Neutral;
                    self.d[0] = 4;
                }
            }
            4 => {
                self.pressed = [false; NUM_REELS];
                self.d[0] = 5;
            }
            _ => self.set_task(Task::Loop),
        }
    }

    /// MainTask_ExitSlots: the fade, then the field again.
    fn exit(&mut self) {
        match self.d[0] {
            0 => {
                self.busy = FADE_FRAMES + 1;
                self.d[0] = 1;
            }
            _ => {
                self.fading = FADE_FRAMES - self.busy.min(FADE_FRAMES);
                if self.busy == 0 {
                    self.done = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_corner_floor_has_its_twenty_two_machines_each_facing_the_player() {
        let world = crate::World::load(&crate::game_data("world.json")).expect("the world");
        let map = world.map("celadon_game_corner");
        let found = machines(&map.signs);
        // SlotMachine0 to SlotMachine21 of the decomp's CeladonCity_GameCorner map (three of them the broken ones).
        assert_eq!(found.len(), 22, "{found:?}");
        let mut cells: Vec<_> = found.iter().map(|(c, _)| (c.0, c.1)).collect();
        cells.sort_unstable();
        cells.dedup();
        assert_eq!(cells.len(), 22, "two machines on one cell");
        // The west wall's three machines (x 0) face east, into the room; the first room-side one at (5, 6) faces west, to the aisle.
        for (c, toward) in &found {
            assert!(toward.0 != 0 || toward.1 != 0);
            if c.0 == 0 {
                assert_eq!(*toward, crate::EAST, "{c:?}");
            }
        }
        assert!(found.iter().any(|(c, t)| *c == crate::Cell(5, 6) && *t == crate::WEST));
    }


    fn state() -> State {
        State::new(&crate::core::Data::source(), 7, 1234)
    }

    /// CalcPayout reads the table: three 7s on the middle row pay 300 with one coin in, and no coin in pays nothing.
    #[test]
    fn the_payout_reads_the_lines_and_the_bet_as_firered_does() {
        let mut m = Machine::new(0);
        // Reel positions: the visible rows are p+1..p+3. Put 7, 7, 7 on the middle row: reel 0 has 7 at 0, 8, 15; reel 1 at 0, 12;
        // reel 2 at 0. Middle row = position p+2: p = -2 -> 19 for a 7 at 0 of each reel (reel 0 pos 0, reel 1 pos 0, reel 2 pos 0).
        m.reel_pos = [19, 19, 19];
        m.bet = 1;
        assert_eq!(m.visible()[1], ICON_7);
        assert_eq!(m.calc_payout(), PAYOUT_7);
        assert_eq!(m.payout, 300);
        assert_eq!(m.win_flags, [false, false, true, false, false]);
        // The same reels with a bet of 0 pay nothing.
        m.bet = 0;
        assert_eq!(m.calc_payout(), 0);
        assert_eq!(m.payout, 0);
        // TestReelIconAttribute: NONE is every icon but the cherries.
        assert!(test_icon(PAYOUT_NONE, ICON_7) && !test_icon(PAYOUT_NONE, ICON_CHERRIES));
        // The table.
        assert_eq!(PAYOUT_TABLE, [0, 2, 6, 8, 15, 100, 300]);
    }

    #[test]
    fn a_spin_says_the_slots_were_played() {
        let mut s = State::new(&crate::core::Data::source(), 3, 1234);
        s.coins = 100;
        let mut g = Game::new(0);
        g.step(Keys { r: true, ..Default::default() }, &mut s);
        for _ in 0..3 {
            g.step(Keys::default(), &mut s);
        }
        assert!(g.played);
    }

    /// A whole play through the real loop: the bet comes out of the coins, A stops each reel, the win is paid coin by coin and
    /// the coins end at start - bet + payout, whatever the draws were; the machine ends in the betting round with the bet spent.
    #[test]
    fn a_play_pays_exactly_what_the_reels_show() {
        for seed in 0..40u32 {
            let mut s = State::new(&crate::core::Data::source(), seed, 1234);
            s.coins = 100;
            let mut g = Game::new(0);
            let press = |a: bool, r: bool| Keys { a, r, ..Default::default() };
            g.step(press(false, true), &mut s);
            assert_eq!((g.machine.bet, s.coins), (3, 97));
            for _ in 0..3 {
                g.step(Keys::default(), &mut s);
            }
            // Reels spin; stop them one at a time at different moments.
            let mut stopped = 0;
            let mut frames = 0;
            while stopped < 3 && frames < 5000 {
                frames += 1;
                let a = frames % (7 + seed as i32 % 5) == 0 && g.task == Task::Loop && g.d_state() == 3;
                if a {
                    stopped += 1;
                }
                g.step(press(a, false), &mut s);
            }
            assert_eq!(stopped, 3, "seed {seed}");
            // Wait for the round to end.
            let mut guard = 0;
            let mut payout_at_stop = None;
            while !(g.task == Task::Loop && g.d_state() == 0) && guard < 200000 {
                guard += 1;
                if g.task == Task::DarnNoPayout || g.task == Task::WinPayout {
                    payout_at_stop.get_or_insert(g.machine.payout);
                }
                g.step(Keys::default(), &mut s);
            }
            assert!(guard < 200000, "seed {seed}: the round ends");
            let paid = payout_at_stop.unwrap_or(0);
            assert_eq!(i32::from(s.coins), 97 + i32::from(paid), "seed {seed}");
        }
    }

    /// The bias thresholds are the source's cumulative ones: every machine's rise to the last class but 7 and 7's own chance below
    /// the first. A machine above 5 is machine 0; the lucky draw table has 22 entries with machine 0 eleven times.
    #[test]
    fn the_machines_and_their_chances_are_the_tables_of_the_source() {
        for row in &REEL_BIAS_CHANCES {
            assert!(row[..6].windows(2).all(|w| w[0] < w[1]) && row[6] < row[0]);
        }
        assert_eq!(Machine::new(9).machine_idx, 0);
        assert_eq!(MACHINE_INDICES.len(), 22);
        assert_eq!(MACHINE_INDICES.iter().filter(|&&i| i == 0).count(), 11);
        assert!(MACHINE_INDICES.iter().all(|&i| i < 6));
    }

    /// Leaving at the QUIT? question gives the bet back and ends after the fade; with no coins the game is over at once.
    #[test]
    fn quitting_returns_the_bet_and_no_coins_ends_the_game() {
        let mut s = state();
        s.coins = 10;
        let mut g = Game::new(1);
        g.step(Keys { down: true, ..Default::default() }, &mut s);
        g.step(Keys::default(), &mut s);
        g.step(Keys { b: true, ..Default::default() }, &mut s);
        g.step(Keys::default(), &mut s);
        g.step(Keys::default(), &mut s);
        assert!(g.asking_quit);
        g.step(Keys { a: true, quit_yes: true, ..Default::default() }, &mut s);
        for _ in 0..40 {
            g.step(Keys::default(), &mut s);
        }
        assert!(g.done);
        assert_eq!(s.coins, 10);
        let mut s2 = state();
        s2.coins = 0;
        let mut g2 = Game::new(0);
        g2.step(Keys::default(), &mut s2);
        for _ in 0..3 {
            g2.step(Keys::default(), &mut s2);
        }
        assert!(g2.out_of_coins);
        g2.step(Keys { a: true, ..Default::default() }, &mut s2);
        for _ in 0..40 {
            g2.step(Keys::default(), &mut s2);
        }
        assert!(g2.done);
    }
}

impl Game {
    /// The main task's own step (data[0]), for the tests and the screen.
    pub fn d_state(&self) -> i32 {
        self.d[0]
    }
}
