//! 0.11.0 "a look for every move", step L2 (ML-6), the game's half: each move's own sounds, FireRed's, at FireRed's frames.
//! The cues are read by tools/move_sounds.py from FireRed's animation scripts (data/move-sounds.json: 536 moves, frames at 60 a
//! second from the start of the move's animation, raw pans -64 the attacker's side and 63 the target's). This module turns a
//! move's cues into a timeline of sounds to ask for: each loop (`loopsewithpan`) unrolled, each slide (`panse`) as a first sound
//! and the steps of its pan, each pan as FireRed's BattleAnimAdjustPanning makes it for who attacks whom (the player's side is the
//! left, the foe's the right), and the cries of the user and the target (GROWL, ROAR). The director plays the timeline from the
//! frame its look begins (battle_director.rs); a missing sound file is silence (sound.rs), never a panic.
//!
//! One rule keeps the battle's own hit sound the only hit sound (ML-6): a cue that is FireRed's generic hit sound
//! (SE_EFFECTIVE, SE_SUPER_EFFECTIVE, SE_NOT_EFFECTIVE, the sounds the battle plays on a hit by the move's effectiveness) is
//! dropped from a move's cues. No move of the data has one (the script's own sounds are the SE_M_ ones), so today the rule drops
//! nothing; it stands so a later import cannot make a hit sound twice.
use crate::sound::{song_number, CryMode};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

const FILE: &str = include_str!(concat!(env!("FR3D_DATA_DIR"), "/move-sounds.json"));
/// Frames a second of the move scripts and of the data's frames.
pub const FRAMES_PER_SEC: f32 = 60.0;
/// The generic hit sounds the battle plays itself (sound_hooks.rs `hit.normal`, `hit.super`, `hit.weak`).
pub const BATTLE_HIT_SOUNDS: [&str; 3] = ["SE_EFFECTIVE", "SE_SUPER_EFFECTIVE", "SE_NOT_EFFECTIVE"];

#[derive(Deserialize)]
struct File {
    moves: HashMap<String, Move>,
}
#[derive(Deserialize)]
struct Move {
    turns: Vec<Turn>,
    /// How the engine's turn number picks an entry: "bit" (choosetwoturnanim) or "value" (jumpifmoveturn).
    turn_by: Option<String>,
}
#[derive(Deserialize)]
struct Turn {
    turn: Option<u32>,
    cues: Vec<RawCue>,
}
#[derive(Deserialize)]
struct RawCue {
    frame: u32,
    kind: String,
    number: Option<u16>,
    pan: Option<i32>,
    count: Option<u32>,
    gap: Option<u32>,
    pan_to: Option<i32>,
    step: Option<i32>,
    pan_delay: Option<u32>,
    who: Option<String>,
    mode: Option<String>,
}

fn table() -> &'static HashMap<String, Move> {
    static T: OnceLock<HashMap<String, Move>> = OnceLock::new();
    T.get_or_init(|| serde_json::from_str::<File>(FILE).expect("data/move-sounds.json (made by tools/move_sounds.py)").moves)
}

/// One sound to ask for.
#[derive(Clone, Debug, PartialEq)]
pub enum Sound {
    /// An effect by its number at a pan (PlaySE12WithPanning).
    Effect { number: u16, pan: i32 },
    /// The pan of a sounding effect slides (SE12PanpotControl).
    Pan { number: u16, pan: i32 },
    /// The cry of the Pokemon on a side.
    Cry { side: usize, mode: CryMode, pan: i32 },
}

/// A sound and the frame (60 a second, from the start of the move's animation) it is asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Timed {
    pub frame: u32,
    pub sound: Sound,
}

/// Which of a move's turn entries plays for `turn`, the engine's own sB_ANIM_TURN at the move's `attackanimation` (FireRed's
/// gAnimMoveTurn, battle_script_commands.c 1662-1690: it counts up with each animation that plays; a two-turn move's second turn,
/// PURSUIT and BRICK BREAK set it to 1; STOCKPILE's moves set it to the stockpile level). A turn number that has an entry plays that
/// entry (a two-turn move's 0 and 1, TRIPLE KICK's 0, 1 and 2). Any other turn plays as its script does: a move whose script tells
/// turns apart by `choosetwoturnanim` takes the turn's lowest bit (a multi-hit move's third hand is the first again), and one
/// that uses `jumpifmoveturn` plays its last entry for a turn past its numbers and its first for a number between them.
pub fn turn_index(move_id: &str, turn: u8) -> usize {
    let Some(m) = table().get(move_id) else { return 0 };
    let numbers: Vec<Option<u32>> = m.turns.iter().map(|t| t.turn).collect();
    if let Some(i) = numbers.iter().position(|t| *t == Some(u32::from(turn))) {
        return i;
    }
    if m.turn_by.as_deref() == Some("bit") {
        return usize::from(turn & 1);
    }
    let last = numbers.iter().flatten().max().copied().unwrap_or(0);
    if u32::from(turn) > last { m.turns.len().saturating_sub(1) } else { 0 }
}

/// FireRed's BattleAnimAdjustPanning (battle_anim.c 1160-1195) for a single battle: `pan` as a script writes it (-64 the
/// attacker's side, 63 the target's) for the attacker on `attacker` (0 the player, 1 the foe) and the target on `target`.
pub fn adjust_pan(pan: i32, attacker: usize, target: usize) -> i32 {
    let p = if attacker == 0 {
        if target == 0 {
            if pan == 63 {
                -64
            } else if pan != -64 {
                -pan
            } else {
                pan
            }
        } else {
            pan
        }
    } else if target == 1 {
        if pan == -64 { 63 } else { pan }
    } else {
        -pan
    };
    p.clamp(-64, 63)
}

fn cry_mode(name: &str) -> Option<CryMode> {
    Some(match name {
        "high_pitch" => CryMode::HighPitch,
        "growl_1" => CryMode::Growl1,
        "growl_2" => CryMode::Growl2,
        "roar_1" => CryMode::Roar1,
        "roar_2" => CryMode::Roar2,
        "echo_start" => CryMode::EchoStart,
        "echo_end" => CryMode::EchoEnd,
        _ => return None,
    })
}

/// A move's sounds for `turn` (0 for a move with one) with `attacker` using it on `target`: in frame order, the loops unrolled,
/// the slides as their first sound and the steps of their pan. Empty for a move the data does not hold (never a shipped one: the
/// hidden run "every move plays" fails it).
pub fn timeline(move_id: &str, turn: usize, attacker: usize, target: usize) -> Vec<Timed> {
    let Some(m) = table().get(move_id) else { return Vec::new() };
    let Some(t) = m.turns.get(turn).or_else(|| m.turns.first()) else { return Vec::new() };
    let hit_sounds: Vec<u16> = BATTLE_HIT_SOUNDS.iter().filter_map(|n| song_number(n)).collect();
    let mut out = Vec::new();
    for c in &t.cues {
        match c.kind.as_str() {
            "se" => {
                let (Some(number), Some(raw)) = (c.number, c.pan) else { continue };
                if hit_sounds.contains(&number) {
                    continue;
                }
                let pan = adjust_pan(raw, attacker, target);
                let plays = c.count.unwrap_or(1).max(1);
                let gap = c.gap.unwrap_or(0);
                for k in 0..plays {
                    out.push(Timed { frame: c.frame + k * gap, sound: Sound::Effect { number, pan } });
                }
                if let (Some(to), Some(step)) = (c.pan_to, c.step) {
                    // panse (Cmd_panse, Task_PanFromInitialToTarget): the pan moves by |step| toward the target pan every
                    // delay + 1 frames, the k-th move on frame F + k (delay + 1) - 1, and ends on the target pan.
                    let (from, to) = (pan, adjust_pan(to, attacker, target));
                    let inc = step.abs().max(1);
                    let dir = (to - from).signum();
                    let steps = ((to - from).abs() + inc - 1) / inc;
                    let every = c.pan_delay.unwrap_or(0) + 1;
                    for k in 1..=steps as u32 {
                        let at = if k as i32 == steps { to } else { from + dir * inc * k as i32 };
                        out.push(Timed { frame: c.frame + k * every - 1, sound: Sound::Pan { number, pan: at } });
                    }
                }
            }
            "cry" => {
                let (Some(who), Some(mode)) = (c.who.as_deref(), c.mode.as_deref().and_then(cry_mode)) else { continue };
                let side = if who == "attacker" { attacker } else { target };
                // The cry tasks pan by the attacker's side whichever Pokemon cries (battle_anim_sound_tasks.c).
                out.push(Timed { frame: c.frame, sound: Sound::Cry { side, mode, pan: adjust_pan(-64, attacker, target) } });
            }
            _ => {}
        }
    }
    out.sort_by_key(|t| t.frame);
    out
}

/// How many cues a move's turn asks for (0 only for a move the data lacks).
pub fn cue_count(move_id: &str, turn: usize, attacker: usize, target: usize) -> usize {
    timeline(move_id, turn, attacker, target).len()
}

/// How many turn entries a move's cues have.
pub fn turn_count(move_id: &str) -> usize {
    table().get(move_id).map_or(0, |m| m.turns.len())
}

/// Every move id the data holds (FireRed's and the added ones).
pub fn move_ids() -> Vec<&'static str> {
    let mut v: Vec<&str> = table().keys().map(String::as_str).collect();
    v.sort_unstable();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn effects(t: &[Timed]) -> Vec<(u32, u16, i32)> {
        t.iter().filter_map(|x| if let Sound::Effect { number, pan } = x.sound { Some((x.frame, number, pan)) } else { None }).collect()
    }

    /// EMBER's script: loadspritegfx (3 frames: Cmd_loadspritegfx waits as delay 1 does), then loopsewithpan SE_M_EMBER (144) at the attacker every 5 frames twice, then 30 frames on
    /// playsewithpan SE_M_FLAME_WHEEL (137) at the target (read by hand from battle_anim_scripts.s 936-949; the delays are 4 + 4 + 16
    /// frames of 2 more each; 3 + 6 + 6 + 18 = 33).
    #[test]
    fn ember_plays_its_loop_then_the_flame_at_the_target_on_the_users_side_and_mirrored() {
        assert_eq!(effects(&timeline("MOVE_EMBER", 0, 0, 1)), [(3, 144, -64), (8, 144, -64), (33, 137, 63)]);
        // The foe uses it: its side is the right and the player's the left (BattleAnimAdjustPanning).
        assert_eq!(effects(&timeline("MOVE_EMBER", 0, 1, 0)), [(3, 144, 63), (8, 144, 63), (33, 137, -63)]);
    }

    /// SURF: panse SE_M_SURF (156) from the attacker to the target, +2 a frame from frame 26: a first sound and 64 pan steps, the
    /// last on the target's pan.
    #[test]
    fn a_slide_is_a_first_sound_and_the_steps_of_its_pan() {
        let t = timeline("MOVE_SURF", 0, 0, 1);
        let first = effects(&t);
        assert_eq!((first.len(), first[0].1, first[0].2), (1, 156, -64));
        let start = first[0].0;
        let pans: Vec<(u32, i32)> = t.iter().filter_map(|x| if let Sound::Pan { number: 156, pan } = x.sound { Some((x.frame, pan)) } else { None }).collect();
        assert_eq!(pans.len(), 64);
        assert_eq!(pans[0], (start, -62));
        assert_eq!(pans[63], (start + 63, 63));
        assert!(pans.windows(2).all(|w| w[1].0 == w[0].0 + 1 && w[1].1 > w[0].1));
        // The foe's slide runs the other way.
        let foe = timeline("MOVE_SURF", 0, 1, 0);
        assert_eq!(effects(&foe), [(start, 156, 63)]);
        assert!(foe.iter().any(|x| x.sound == Sound::Pan { number: 156, pan: -63 }));
    }

    #[test]
    fn pans_are_firereds_for_who_attacks_whom() {
        assert_eq!([adjust_pan(-64, 0, 1), adjust_pan(63, 0, 1)], [-64, 63]);
        assert_eq!([adjust_pan(-64, 1, 0), adjust_pan(63, 1, 0)], [63, -63]);
        assert_eq!([adjust_pan(-64, 0, 0), adjust_pan(63, 0, 0), adjust_pan(10, 0, 0)], [-64, -64, -10]);
        assert_eq!([adjust_pan(-64, 1, 1), adjust_pan(63, 1, 1)], [63, 63]);
    }

    /// THUNDERBOLT's three bolts (111) at the target, 9 frames apart, from its script (battle_anim_scripts.s 1101-1118).
    #[test]
    fn thunderbolt_strikes_the_target_three_times() {
        let t = effects(&timeline("MOVE_THUNDERBOLT", 0, 0, 1));
        // Three bolts of SE_M_THUNDERBOLT at the target, 9 frames apart (a delay of 7 and its two frames), from the script.
        assert_eq!(t[..3].iter().map(|x| (x.1, x.2)).collect::<Vec<_>>(), [(111, 63); 3]);
        assert_eq!([t[1].0 - t[0].0, t[2].0 - t[1].0], [9, 9]);
    }

    /// GROWL: the user's cry, panned by the attacker's side. A two-turn move has a cue list for each turn, picked by the engine's
    /// turn number: FLY's charge is 0 and its release 1; TRIPLE KICK's hits are 0, 1, 2; a two-handed move alternates; SPIT UP
    /// (stockpile levels) plays its first entry.
    #[test]
    fn a_cry_and_the_turns_of_a_move() {
        let t = timeline("MOVE_GROWL", 0, 0, 1);
        assert!(t.iter().all(|x| matches!(x.sound, Sound::Cry { side: 0, .. })));
        assert_eq!(t.iter().filter(|x| matches!(x.sound, Sound::Cry { mode: CryMode::Growl1, .. })).count(), 1);
        assert_eq!([turn_index("MOVE_FLY", 0), turn_index("MOVE_FLY", 1)], [0, 1]);
        assert_ne!(timeline("MOVE_FLY", turn_index("MOVE_FLY", 0), 0, 1), timeline("MOVE_FLY", turn_index("MOVE_FLY", 1), 0, 1));
        assert_eq!([0u8, 1, 2, 5].map(|n| turn_index("MOVE_TRIPLE_KICK", n)), [0, 1, 2, 2]);
        assert_eq!([0u8, 1, 2, 3].map(|n| turn_index("MOVE_ARM_THRUST", n)), [0, 1, 0, 1], "choosetwoturnanim: the lowest bit");
        assert_eq!([turn_index("MOVE_EMBER", 0), turn_index("MOVE_EMBER", 5)], [0, 0]);
        assert_eq!([turn_index("MOVE_SPIT_UP", 1), turn_index("MOVE_SPIT_UP", 2), turn_index("MOVE_SPIT_UP", 3)], [0, 1, 2]);
    }

    /// ML-6: every move the game ships has at least one cue for each of its turns, and the generic hit sounds are in none.
    #[test]
    fn every_move_has_cues_and_none_is_the_battles_hit_sound() {
        let data = table();
        assert_eq!(data.len(), 536);
        let hit: Vec<u16> = BATTLE_HIT_SOUNDS.iter().map(|n| song_number(n).unwrap()).collect();
        for (id, m) in data {
            for (i, t) in m.turns.iter().enumerate() {
                assert!(!t.cues.is_empty() && cue_count(id, i, 0, 1) > 0, "{id} turn {i}");
                assert!(t.cues.iter().all(|c| c.number.is_none_or(|n| !hit.contains(&n))), "{id}: the battle's hit sound is in its cues");
            }
        }
    }
}
