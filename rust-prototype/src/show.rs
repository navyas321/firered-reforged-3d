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
    AttackAnimation { side: u8, target: u8, move_id: String, class: AttackClass, at_self: bool, plays: bool },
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
    /// playanimation / playanimation_var: a battle animation by FireRed's name (B_ANIM_...).
    PlayAnimation { side: u8, anim: String },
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
    /// fanfare: a fanfare by FireRed's name (BattleScript_LevelUp's MUS_LEVEL_UP before "grew to LV.").
    Fanfare { song: String },
    BallRock,
    BallClick,
    BallBreakOut,
}

impl ShowEvent {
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
