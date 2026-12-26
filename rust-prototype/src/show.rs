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
    /// `form` is the model key it wears beyond its kind's own (a Mega Evolution's, `_shiny` after it for a shiny one): None for a
    /// Pokemon that is not in a form, and so for every Pokemon of a battle without the Mega Evolution rule.
    SwitchInAnim { side: u8, name: String, species: String, level: u16, hp: u16, max: u16, status: u32, ball: u16, form: Option<String> },
    /// ALLY SWITCH (`Battle::swap_battlers`): the Pokemon of the two allied places `a` and `b` trade places on the stage.
    SwapPlaces { a: u8, b: u8 },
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
    /// The weather changed its kind (0 none, 1 sun, 2 rain, 3 hail or snow, 4 sandstorm: Brilliant Diamond's numbers), said ahead
    /// of what the script shows next.
    WeatherChanged { kind: u8 },
    /// playse: a sound effect by FireRed's name (BattleScript_UseFluffyTail's SE_FLEE).
    Effect { name: String },
    /// drawlvlupbox (battle_script_commands.c 5665-5750, BattleScript_LevelUp): the level-up window after "grew to LV.": page 1 the gains,
    /// page 2 the new stats, each waiting for a button. Stats are the Pokemon's own order (HP, Attack, Defense, Speed, Sp. Atk, Sp. Def).
    LevelUpStats { side: u8, before: [u16; 6], after: [u16; 6] },
    BallRock,
    BallClick,
    BallBreakOut,
    /// A GHOST dodges the thrown ball (Cmd_handleballthrow's BALL_GHOST_DODGE: Special_BallThrow's BallThrowGhostDodged): the
    /// ball (its item number) flies to it, the GHOST winds back and lunges, and the ball drops. Nothing is caught.
    BallDodged { ball: u16 },
    /// The engine's own state: the side is away from the stage (semi-invulnerable: FLY, DIG, DIVE, BOUNCE) or back.
    AwayChanged { side: u8, away: bool },
    /// A Mega Evolution (MG-10, G2): the scene between its two lines. `key` is the form (`charizard_mega_x`), whose model the
    /// Pokemon on `side` has from here on (`shiny`: its shiny model, the form's own shiny textures).
    MegaEvolve { side: u8, key: String, shiny: bool },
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
            Self::Effect { .. } => "playse",
            Self::ExpBar { .. } | Self::AwayChanged { .. } | Self::LevelUpStats { .. } | Self::SwapPlaces { .. } | Self::WeatherChanged { .. } => return None,
            Self::Line { .. } | Self::PlayFaintCry { .. } | Self::FaintAnimation { .. } | Self::BallThrow { .. } | Self::BallRock | Self::BallClick | Self::BallBreakOut | Self::BallDodged { .. } | Self::MegaEvolve { .. } => return None,
        })
    }
}

/// The level-up window's stat names (sLevelUpWindowStatNames, pokemon_special_anim_scene.c 1486-1493; strings.c 914-919), in the order the window
/// lists them: HP, Attack, Defense, Sp. Atk, Sp. Def, Speed.
pub const LEVEL_UP_NAMES: [&str; 6] = ["MAX. HP", "ATTACK", "DEFENSE", "SP. ATK", "SP. DEF", "SPEED"];

/// The window's order of the Pokemon's own stat order (HP, Attack, Defense, Speed, Sp. Atk, Sp. Def): DrawLevelUpWindowPg1 and Pg2 take
/// stats 0, 1, 2, then 4, 5, then 3.
const LEVEL_UP_ORDER: [usize; 6] = [0, 1, 2, 4, 5, 3];

/// DrawLevelUpWindowPg1 (pokemon_special_anim_scene.c 1495-1526): each row a stat's name and its gain, "+" (or "-" when it fell) and the
/// number.
pub fn level_up_gains(before: &[u16; 6], after: &[u16; 6]) -> Vec<(&'static str, String)> {
    LEVEL_UP_ORDER
        .iter()
        .zip(LEVEL_UP_NAMES)
        .map(|(&i, name)| {
            let diff = i32::from(after[i]) - i32::from(before[i]);
            (name, format!("{} {}", if diff >= 0 { '+' } else { '-' }, diff.abs()))
        })
        .collect()
}

/// DrawLevelUpWindowPg2 (1528-1563): each row a stat's name and its new value.
pub fn level_up_new_stats(after: &[u16; 6]) -> Vec<(&'static str, String)> {
    LEVEL_UP_ORDER.iter().zip(LEVEL_UP_NAMES).map(|(&i, name)| (name, after[i].to_string())).collect()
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

/// The party menu's HP pace (party_menu.c 1675-1693, Task_PartyMenuModifyHP): the HP moves exactly one a frame, whatever the maximum is,
/// until it is `to`. The value after `frames` frames.
pub fn party_bar_value(from: u16, to: u16, frames: u32) -> u16 {
    let moved = u16::try_from(frames).unwrap_or(u16::MAX);
    if to < from { from.saturating_sub(moved).max(to) } else { from.saturating_add(moved).min(to) }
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
    /// The party menu's bar moves one HP a frame, up or down, whatever the maximum, and stops on the target (party_menu.c 1678).
    #[test]
    fn the_party_menus_hp_moves_one_a_frame() {
        assert_eq!(party_bar_value(10, 30, 0), 10);
        assert_eq!(party_bar_value(10, 30, 7), 17);
        assert_eq!(party_bar_value(10, 30, 500), 30);
        assert_eq!(party_bar_value(30, 10, 7), 23);
        assert_eq!(party_bar_value(30, 10, 500), 10);
    }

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

#[cfg(test)]
mod level_up_tests {
    use super::*;

    /// The window lists HP, ATTACK, DEFENSE, SP. ATK, SP. DEF, SPEED while the Pokemon keeps Speed fourth: page 1 shows each gain, page 2 each new value.
    #[test]
    fn the_level_up_window_lists_stats_in_its_own_order() {
        // HP, Attack, Defense, Speed, Sp. Atk, Sp. Def
        let before = [20, 11, 10, 12, 12, 10];
        let after = [22, 13, 12, 14, 15, 11];
        let gains = level_up_gains(&before, &after);
        assert_eq!(gains.iter().map(|(n, v)| format!("{n} {v}")).collect::<Vec<_>>(), ["MAX. HP + 2", "ATTACK + 2", "DEFENSE + 2", "SP. ATK + 3", "SP. DEF + 1", "SPEED + 2"]);
        let now = level_up_new_stats(&after);
        assert_eq!(now.iter().map(|(n, v)| format!("{n} {v}")).collect::<Vec<_>>(), ["MAX. HP 22", "ATTACK 13", "DEFENSE 12", "SP. ATK 15", "SP. DEF 11", "SPEED 14"]);
        // A stat that fell shows "-" (diffStats < 0).
        assert_eq!(level_up_gains(&after, &before)[0].1, "- 2");
    }
}
