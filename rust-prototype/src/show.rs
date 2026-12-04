//! The battle's show as a list of events (0.11.0 W-1, rule WS-1). The engine runs FireRed's battle scripts command by
//! command; the commands that only show something (battle_script_commands.c: Cmd_attackanimation, Cmd_hitanimation,
//! Cmd_healthbarupdate, Cmd_waitmessage ...) each leave one event here, in the order the script ran them, carrying what
//! they showed. The log's lines stay what they are; each line is also an event, in its place among the others. The
//! director (battle_director.rs) plays this list: nothing reads an HP number or a line's text to guess what happened.
//!
//! The list never changes a rule and never draws a random number.
use serde::Serialize;

/// How FireRed's Cmd_effectivenesssound classed a hit (gMoveResultFlags).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Effect {
    /// MOVE_RESULT_MISSED: no sound.
    Missed,
    /// DOESNT_AFFECT_FOE or FAILED: no sound.
    NoEffect,
    SuperEffective,
    NotVeryEffective,
    Normal,
}

/// Which clip a move's attacker plays (WS-3): the rules' own physical or special choice (the split, or FireRed's type
/// rule), or a status move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum AttackClass {
    Physical,
    Special,
    Status,
}

/// One thing the battle showed.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum ShowEvent {
    /// A line of the log, in its place. `id` is FireRed's string id where a script said it.
    Line { text: String, id: Option<String> },
    /// attackanimation: the attacker's clip. `plays` is false for a move with NO_EFFECT (Cmd_attackanimation skips it).
    /// `charging`: the FIRST turn of a move whose effect takes two (FireRed runs the animation on both turns): the user
    /// charges and the move's own look is for the second turn. `turn`: FireRed's gAnimMoveTurn for this animation (the engine's
    /// sB_ANIM_TURN before it counts up: 0 on a first turn, 1 on a two-turn move's second, the hit's number in a multi-hit move).
    AttackAnimation { side: u8, target: u8, move_id: String, class: AttackClass, at_self: bool, plays: bool, charging: bool, turn: u8 },
    /// waitanimation: wait for it to end.
    WaitAnimation,
    /// effectivenesssound: what the hit sounded like (the sounds are W-3's).
    EffectivenessSound { side: u8, result: Effect },
    /// hitanimation: the target's hurt clip. `plays` is false with NO_EFFECT, or a SUBSTITUTE that took the hit.
    HitAnimation { side: u8, plays: bool },
    /// waitstate: wait for what was started.
    WaitState,
    /// healthbarupdate: the bar runs from `from` to `to` (`plays` false: NO_EFFECT, or a SUBSTITUTE took it).
    HealthBarUpdate { side: u8, from: u16, to: u16, max: u16, plays: bool },
    /// datahpupdate: the HP the battle really took or gave back.
    DataHpUpdate { side: u8, from: u16, to: u16, max: u16, substitute: bool },
    /// waitmessage: FireRed's wait after a message, in sixtieths of a second.
    WaitMessage { frames: u16 },
    /// pause: a wait of its own, in sixtieths.
    Pause { frames: u16 },
    /// playanimation / playanimation_var: a battle animation by FireRed's name (B_ANIM_...). `arg` is the animation's own
    /// argument where the script passes sB_ANIM_ARG1 (gBattleScripting.animArg1, set by setgraphicalstatchangevalues: which
    /// stat's arrows and which way); 0 where it passes none.
    PlayAnimation { side: u8, anim: String, arg: u8 },
    /// playstatchangeanimation: the arrows. `stats` are the stats that change (STAT_ATK 1 to STAT_EVASION 7);
    /// `plays` false where FireRed's command shows nothing.
    PlayStatChangeAnimation { side: u8, stats: Vec<u8>, down: bool, by_two: bool, multiple: bool, plays: bool },
    /// statusanimation: the status condition's own animation (status1 as it stands).
    StatusAnimation { side: u8, status: u32 },
    /// status2animation (the battler's status2 masked by the script's bits) / chosenstatus2animation (the script's
    /// bits): the status2 it shows.
    Status2Animation { side: u8, status2: u32 },
    /// updatestatusicon: the icons change now: (side, status1, status2) for each battler it names.
    UpdateStatusIcon { icons: Vec<(u8, u32, u32)> },
    /// makevisible: the battler's sprite shows again.
    MakeVisible { side: u8 },
    /// playfaintcry, then dofaintanimation: the faint (the cry is W-3's).
    PlayFaintCry { side: u8 },
    FaintAnimation { side: u8 },
    /// returntoball / returnatktoball: the Pokemon goes back into its ball.
    ReturnToBall { side: u8, ball: u16 },
    /// switchinanim: the Pokemon comes out of its ball; what the battle box shows of it as it stands.
    SwitchInAnim { side: u8, name: String, species: String, level: u16, hp: u16, max: u16, status: u32, ball: u16 },
    /// The catch's five beats (WS-5): the throw (the ball item's number), one rock per shake, then the click or the
    /// break-out.
    BallThrow { ball: u16 },
    /// The experience bar's fill (WS-7; Cmd_getexp's EmitExpUpdate, Task_GiveExpWithExpBar): whose bar, the experience
    /// before and after within the level, the level's span (`max`); `level_up` when the fill ends at the full bar and a
    /// level is gained (the next fill starts from empty). `stats`: with a level gained, the current and maximum HP at the
    /// new level (Task_UpdateLvlInHealthbox redraws the whole box).
    ExpBar { side: u8, from: u32, to: u32, max: u32, level_up: bool, stats: Option<(u16, u16)> },
    /// fanfare: a fanfare by FireRed's name (BattleScript_LevelUp's MUS_LEVEL_UP before "grew to LV.").
    Fanfare { song: String },
    BallRock,
    BallClick,
    BallBreakOut,
}

impl ShowEvent {
    /// Whether the event is about a battler of a double battle's second pair (2 or 3: the player's right place or the foe's):
    /// the stage and its director draw two battlers, so what it shows of the others waits for the double's stage (R-2 D-9).
    /// The lines that tell of them are `Line` events and are kept.
    pub fn is_beyond_two_battlers(&self) -> bool {
        match self {
            Self::AttackAnimation { side, target, .. } => *side >= 2 || *target >= 2,
            Self::EffectivenessSound { side, .. }
            | Self::HitAnimation { side, .. }
            | Self::HealthBarUpdate { side, .. }
            | Self::DataHpUpdate { side, .. }
            | Self::PlayAnimation { side, .. }
            | Self::PlayStatChangeAnimation { side, .. }
            | Self::StatusAnimation { side, .. }
            | Self::Status2Animation { side, .. }
            | Self::MakeVisible { side }
            | Self::PlayFaintCry { side }
            | Self::FaintAnimation { side }
            | Self::ReturnToBall { side, .. }
            | Self::SwitchInAnim { side, .. }
            | Self::ExpBar { side, .. } => *side >= 2,
            Self::UpdateStatusIcon { icons } => icons.iter().any(|(side, _, _)| *side >= 2),
            _ => false,
        }
    }
    /// Whether the event changes only what a battle box shows (its health bar, HP number, status icon or experience bar), so the
    /// HUD can play it for any of the four battlers of a double battle while the stage cannot yet (R-2 D-8).
    pub fn only_changes_a_box(&self) -> bool {
        matches!(self, Self::HealthBarUpdate { .. } | Self::DataHpUpdate { .. } | Self::UpdateStatusIcon { .. } | Self::ExpBar { .. })
    }
    /// The script command an event stands for (None for a line, and for the events the battle itself makes).
    pub fn command(&self) -> Option<&'static str> {
        Some(match self {
            Self::AttackAnimation { .. } => "attackanimation",
            Self::WaitAnimation => "waitanimation",
            Self::EffectivenessSound { .. } => "effectivenesssound",
            Self::HitAnimation { .. } => "hitanimation",
            Self::WaitState => "waitstate",
            Self::HealthBarUpdate { .. } => "healthbarupdate",
            Self::DataHpUpdate { .. } => "datahpupdate",
            Self::WaitMessage { .. } => "waitmessage",
            Self::Pause { .. } => "pause",
            Self::PlayAnimation { .. } => "playanimation",
            Self::PlayStatChangeAnimation { .. } => "playstatchangeanimation",
            Self::StatusAnimation { .. } => "statusanimation",
            Self::Status2Animation { .. } => "status2animation",
            Self::UpdateStatusIcon { .. } => "updatestatusicon",
            Self::MakeVisible { .. } => "makevisible",
            Self::ReturnToBall { .. } => "returntoball",
            Self::SwitchInAnim { .. } => "switchinanim",
            Self::Fanfare { .. } => "fanfare",
            Self::ExpBar { .. } => return None,
            Self::Line { .. } | Self::PlayFaintCry { .. } | Self::FaintAnimation { .. } | Self::BallThrow { .. } | Self::BallRock | Self::BallClick | Self::BallBreakOut => return None,
        })
    }
}

/// FireRed's wait constants (include/constants/battle.h 308-310) or a number, in sixtieths of a second.
pub fn wait_frames(arg: &str) -> u16 {
    match arg {
        "B_WAIT_TIME_LONG" => 64,
        "B_WAIT_TIME_MED" => 48,
        "B_WAIT_TIME_SHORT" => 32,
        n => n.parse().unwrap_or(0),
    }
}

/// The HP bar's pace (battle_interface.c MoveBattleBar and CalcNewBarValue, called once a frame at 60 frames a second):
/// a Pokemon with 48 HP or more (the bar is B_HEALTHBAR_NUM_TILES 6 tiles of 8 pixels) loses or gains one HP a frame;
/// one with less moves max / 48 a frame (kept in Q24.8, so the bar still crosses all 48 pixels in 48 frames). The value
/// after `frames` frames, never past `to`.
pub fn bar_value(max: u16, from: u16, to: u16, frames: u32) -> u16 {
    const PIXELS: u32 = 48;
    // HP in 1/256ths.
    let step_q8: u32 = if u32::from(max) < PIXELS { u32::from(max) * 256 / PIXELS } else { 256 };
    let moved_q8 = step_q8.saturating_mul(frames);
    let (f, t) = (u32::from(from) * 256, u32::from(to) * 256);
    let q8 = if to < from { f.saturating_sub(moved_q8).max(t) } else { f.saturating_add(moved_q8).min(t) };
    // A falling bar rounds up (the last pixel stays until it is empty), a rising one down, as CalcNewBarValue does.
    let v = if to < from { q8.div_ceil(256) } else { q8 / 256 };
    v.min(u32::from(max)) as u16
}

/// The experience bar's fills for experience going from `before` to `after` (WS-7): one per level, each within its
/// level's bounds (`table`: the growth curve's experience per level, from `level`); a fill that reaches the next level's
/// experience ends full and marks a level gained (Task_GiveExpWithExpBar: currExp + gainedExp >= expOnNextLvl). Level
/// 100 takes no fill.
pub fn exp_fills(table: &[u32], level: u16, before: u32, after: u32) -> Vec<(u32, u32, u32, bool)> {
    let mut fills = Vec::new();
    let (mut level, mut at) = (usize::from(level), before);
    while level < 100 {
        let (Some(&lo), Some(&hi)) = (table.get(level), table.get(level + 1)) else { break };
        let span = hi.saturating_sub(lo).max(1);
        if after >= hi {
            fills.push((at.saturating_sub(lo), span, span, true));
            level += 1;
            at = hi;
        } else {
            // A fill with nothing to fill (the experience lands exactly on a level's bound) is no fill.
            if after > at {
                fills.push((at.saturating_sub(lo), after.saturating_sub(lo), span, false));
            }
            break;
        }
    }
    fills
}

/// The experience bar's pace (battle_interface.c MoveBattleBar for EXP_BAR, CalcNewBarValue with
/// B_EXPBAR_NUM_PIXELS 64): a span under 64 moves span/64 a frame (in Q24.8); a larger one moves the fill's value by
/// its pixels (GetReceivedValueInPixels), one pixel a frame. The value after `frames` frames, never past `to`.
pub fn exp_bar_value(max: u32, from: u32, to: u32, frames: u32) -> u32 {
    const PIXELS: u32 = 64;
    if to <= from {
        return to;
    }
    let max = max.max(1);
    if max < PIXELS {
        let step_q8 = max * 256 / PIXELS;
        return ((from * 256 + step_q8.saturating_mul(frames)) / 256).min(to);
    }
    let pixels = (to * PIXELS / max).abs_diff(from * PIXELS / max).max(1);
    let step = ((to - from) / pixels).max(1);
    from.saturating_add(step.saturating_mul(frames)).min(to)
}

/// Frames the bar needs to go from `from` to `to`.
pub fn bar_frames(max: u16, from: u16, to: u16) -> u32 {
    let mut n = 0;
    while bar_value(max, from, to, n) != to && n < 100_000 {
        n += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WS-7: a gain within the level is one fill; one past the next level ends a fill full (a level gained) and starts
    /// the next from empty; level 100 takes none.
    #[test]
    fn experience_fills_a_level_at_a_time() {
        let table: Vec<u32> = (0..=101).map(|l| l * 100).collect();
        assert_eq!(exp_fills(&table, 5, 520, 560), [(20, 60, 100, false)]);
        assert_eq!(exp_fills(&table, 5, 520, 730), [(20, 100, 100, true), (0, 100, 100, true), (0, 30, 100, false)]);
        assert!(exp_fills(&table, 100, 10_000, 10_500).is_empty());
        // Landing exactly on the next level: the full fill and nothing after it; no gain: no fill.
        assert_eq!(exp_fills(&table, 5, 520, 600), [(20, 100, 100, true)]);
        assert!(exp_fills(&table, 5, 520, 520).is_empty());
    }

    /// WS-7: the bar's pace (CalcNewBarValue for 64 pixels): a span under 64 fills its whole bar in 64 frames; a larger
    /// one moves a pixel's worth a frame, so a fill across n pixels takes n frames.
    #[test]
    fn the_experience_bar_moves_at_firered_s_pace() {
        assert_eq!(exp_bar_value(32, 0, 32, 32), 16);
        assert_eq!(exp_bar_value(32, 0, 32, 64), 32);
        // 640 a level: 10 experience a pixel; 0 to 320 is 32 pixels, 10 a frame.
        assert_eq!(exp_bar_value(640, 0, 320, 1), 10);
        assert_eq!(exp_bar_value(640, 0, 320, 31), 310);
        assert_eq!(exp_bar_value(640, 0, 320, 40), 320);
        assert_eq!(exp_bar_value(640, 100, 100, 5), 100, "nothing to fill");
    }

    /// battle_interface.c: a full bar of a Pokemon with 48 HP or more loses one HP a frame; one with fewer HP crosses its
    /// 48 pixels in 48 frames.
    #[test]
    fn the_bar_moves_at_firered_s_pace() {
        assert_eq!(bar_value(100, 100, 40, 0), 100);
        assert_eq!(bar_value(100, 100, 40, 10), 90);
        assert_eq!(bar_frames(100, 100, 40), 60);
        assert_eq!(bar_value(100, 40, 100, 10), 50);
        assert_eq!(bar_frames(100, 40, 100), 60);
        // 24 HP: the whole bar in 48 frames, half of it in 24.
        assert_eq!(bar_frames(24, 24, 0), 48);
        assert_eq!(bar_frames(24, 24, 12), 24);
        // Never jumps, never passes its end.
        assert_eq!(bar_value(100, 100, 98, 500), 98);
        assert_eq!(bar_frames(100, 50, 50), 0);
        let mut last = 100;
        for f in 0..70 {
            let v = bar_value(100, 100, 30, f);
            assert!(v <= last && last - v <= 1);
            last = v;
        }
    }

    #[test]
    fn waits_are_firered_s() {
        assert_eq!(wait_frames("B_WAIT_TIME_LONG"), 64);
        assert_eq!(wait_frames("B_WAIT_TIME_SHORT"), 32);
        assert_eq!(wait_frames("1"), 1);
    }
}
