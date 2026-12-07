//! WS-11 (0.11.0 W-3's proof, design 0.11.0-battles-worth-watching-the-cut.md): a battle's sound requests checked
//! against what its own lines say happened, as rules, never as a fixed list. The battle-flow smoke records, for each
//! case, the lines as they are shown and the sounds as they are asked for (`Sounds::requests`, with no device: a
//! hidden run plays nothing), in one timeline; `check` reads it. What the rules cannot see is named in NOT_CHECKED,
//! so nothing is taken for proved that was not.
use firered_native_prototype::sound::{CryMode, Request, song_number};

/// One thing that happened in a case, in order: a line shown, or a sound asked for, with the smoke's frame.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Moment {
    Line(u32, String),
    Sound(u32, Request),
}

/// What the rules found: each fault in words, and how many times each rule was checked.
#[derive(Debug, Default)]
pub(super) struct Proof {
    pub faults: Vec<String>,
    pub checked: Vec<(&'static str, u32)>,
}

/// What the rules do not check (WS-11d), said in every result.
pub(super) const NOT_CHECKED: [&str; 7] = [
    "a plain hit's SE_EFFECTIVE: the lines do not tell a damaging move with no effectiveness line from a status move",
    "each move's own sounds (its animation's) are played by move_sounds.rs and proved by their own log (battle_director.rs's tests and the looks smoke), not by these lines",
    "the later bounces of a thrown ball (SE_BALL_BOUNCE_2 to 4)",
    "the experience bar's sound (SE_EXP) until WS-7",
    "that the low-HP beep loops (WS-8): the requests show it asked and then stopped, as a loop is; its repeat is proved by sound.rs's mixer test and Setup's test_import_sound.py, not by a battle",
    "whether a send-out's cry is NORMAL or WEAK (its HP and status are not in the lines)",
    "the side a sound is panned to (the request log keeps no pan for an effect)",
];

fn effect(name: &str) -> Request {
    Request::Effect(song_number(name).unwrap_or(u16::MAX))
}

fn is_effect(r: &Request, name: &str) -> bool {
    *r == effect(name)
}

/// The kind a line names, after "Wild " or "Foe ": a name the lines show (a nickname has no kind here).
fn named(text: &str) -> &str {
    text.trim_start_matches("Wild ").trim_start_matches("Foe ").trim()
}

impl Proof {
    fn rule(&mut self, name: &'static str) {
        match self.checked.iter_mut().find(|(n, _)| *n == name) {
            Some((_, c)) => *c += 1,
            None => self.checked.push((name, 1)),
        }
    }
    fn fault(&mut self, frame: u32, line: &str, what: String) {
        self.faults.push(format!("frame {frame}, \"{line}\": {what}"));
    }
}

/// Checks a case's timeline. `kind` gives a shown name's species number (None for a nickname: then any kind's cry
/// is taken for it).
pub(super) fn check(timeline: &[Moment], kind: impl Fn(&str) -> Option<u16>) -> Proof {
    let mut p = Proof::default();
    // Each line with the sounds asked since the line before it, and those asked after it until the next line.
    let lines: Vec<(usize, u32, String)> = timeline
        .iter()
        .enumerate()
        .filter_map(|(i, m)| match m {
            Moment::Line(f, t) => Some((i, *f, t.replace('\n', " "))),
            Moment::Sound(..) => None,
        })
        .collect();
    let sounds = |from: usize, to: usize| -> Vec<Request> {
        timeline[from..to].iter().filter_map(|m| if let Moment::Sound(_, r) = m { Some(r.clone()) } else { None }).collect()
    };
    let cry_of = |r: &Request, who: &str, mode: Option<CryMode>| match r {
        Request::Cry { species, mode: m, .. } => kind(who).is_none_or(|k| k == *species) && mode.is_none_or(|want| want == *m),
        _ => false,
    };
    for (n, (at, frame, text)) in lines.iter().enumerate() {
        let start = if n == 0 { 0 } else { lines[n - 1].0 + 1 };
        let end = lines.get(n + 1).map_or(timeline.len(), |l| l.0);
        let before = sounds(start, *at);
        let after = sounds(at + 1, end);
        let has = |list: &[Request], name: &str| list.iter().any(|r| is_effect(r, name));
        let place = |list: &[Request], name: &str| list.iter().position(|r| is_effect(r, name));
        if text.contains("It's super effective") {
            p.rule("SE_SUPER_EFFECTIVE before \"It's super effective!\"");
            if !has(&before, "SE_SUPER_EFFECTIVE") {
                p.fault(*frame, text, "no SE_SUPER_EFFECTIVE at its hit".into());
            }
        }
        if text.contains("not very effective") {
            p.rule("SE_NOT_EFFECTIVE before \"It's not very effective…\"");
            if !has(&before, "SE_NOT_EFFECTIVE") {
                p.fault(*frame, text, "no SE_NOT_EFFECTIVE at its hit".into());
            }
        }
        if text.contains("missed") || text.contains("doesn't affect") {
            p.rule("no hit sound before a miss or \"It doesn't affect\"");
            if ["SE_EFFECTIVE", "SE_SUPER_EFFECTIVE", "SE_NOT_EFFECTIVE"].iter().any(|s| has(&before, s)) {
                p.fault(*frame, text, "a hit sound for a move that did not hit".into());
            }
        }
        if let Some(who) = text.strip_suffix(" fainted!") {
            p.rule("the fainted kind's FAINT cry, then SE_FAINT, before \"fainted!\"");
            let cry = before.iter().position(|r| cry_of(r, named(who), Some(CryMode::Faint)));
            let faint = place(&before, "SE_FAINT");
            if !matches!((cry, faint), (Some(c), Some(f)) if c < f) {
                p.fault(*frame, text, format!("FAINT cry at {cry:?}, SE_FAINT at {faint:?} (the cry first, then the faint)"));
            }
        }
        let sent = text.strip_prefix("Go! ").and_then(|t| t.strip_suffix('!')).or_else(|| text.split_once(" sent out ").map(|(_, w)| w.trim_end_matches('!')));
        if let Some(who) = sent {
            // WS-12: FireRed plays the ball's opening, then the Pokemon's cry, and no throw (the throw is the catch's: pokeball.c
            // 680-701, battle_anim_special.c 1438, 794). The window ends at the cry, not at the next line, so a later beat's
            // sounds (a catch's throw) are never read as this one's.
            p.rule("a send-out: SE_BALL_OPEN, then its kind's cry, after its line, and no SE_BALL_THROW");
            let open = place(&after, "SE_BALL_OPEN");
            let cry = after.iter().position(|r| cry_of(r, named(who), None));
            let window = &after[..cry.map_or(after.len(), |c| c + 1)];
            let throw = place(window, "SE_BALL_THROW");
            if !matches!((open, cry), (Some(o), Some(c)) if o < c) || throw.is_some() {
                p.fault(*frame, text, format!("open at {open:?}, cry at {cry:?} (in that order, after the line), throw at {throw:?} (none)"));
            }
        }
        if text.contains(" grew to LV.") {
            p.rule("MUS_LEVEL_UP before \"grew to LV.\"");
            let level_up = Request::Fanfare(song_number("MUS_LEVEL_UP").unwrap_or(u16::MAX));
            if !before.contains(&level_up) {
                p.fault(*frame, text, "no MUS_LEVEL_UP".into());
            }
        }
        if let Some(who) = text.strip_prefix("Wild ").and_then(|t| t.strip_suffix(" appeared!")) {
            p.rule("a wild battle opens with the wild kind's cry before \"appeared!\"");
            let since_start = sounds(0, *at);
            if !since_start.iter().any(|r| cry_of(r, who, None)) {
                p.fault(*frame, text, "no cry of the wild kind".into());
            }
        }
        if text == "Got away safely!" {
            p.rule("SE_FLEE before \"Got away safely!\"");
            if !has(&before, "SE_FLEE") {
                p.fault(*frame, text, "no SE_FLEE".into());
            }
        }
        if text.ends_with(" fell!") || text.ends_with(" harshly fell!") {
            p.rule("SE_M_STAT_DECREASE before a stat's \"fell!\"");
            if !has(&before, "SE_M_STAT_DECREASE") {
                p.fault(*frame, text, "no SE_M_STAT_DECREASE".into());
            }
        }
        if text.ends_with(" rose!") || text.ends_with(" sharply rose!") {
            p.rule("SE_M_STAT_INCREASE before a stat's \"rose!\"");
            if !has(&before, "SE_M_STAT_INCREASE") {
                p.fault(*frame, text, "no SE_M_STAT_INCREASE".into());
            }
        }
        if text.contains("is hurt by poison") {
            // BattleScript_PoisonTurnDmg (battle_scripts_1.s 3676-3680): the line is printed first, then statusanimation.
            p.rule("SE_M_TOXIC (the poison's own animation) after \"is hurt by poison!\"");
            if !has(&after, "SE_M_TOXIC") {
                p.fault(*frame, text, "no SE_M_TOXIC".into());
            }
        }
        if let Some(shakes) = super::battle_director::catch_shakes(text) {
            p.rule("a throw: SE_BALL_THROW, SE_BALL_TRADE, SE_BALL_BOUNCE_1, one SE_BALL a shake, then the click or the break-out");
            let order = ["SE_BALL_THROW", "SE_BALL_TRADE", "SE_BALL_BOUNCE_1"].map(|s| place(&before, s));
            let rocks = before.iter().filter(|r| is_effect(r, "SE_BALL")).count();
            let want_rocks = usize::from(shakes.min(3));
            let ending = if shakes == 4 { place(&before, "SE_BALL_CLICK") } else { before.iter().rposition(|r| is_effect(r, "SE_BALL_OPEN")) };
            let in_order = matches!(order, [Some(a), Some(b), Some(c)] if a < b && b < c) && ending.is_some_and(|e| order[2].is_some_and(|c| c < e));
            if !in_order || rocks != want_rocks {
                p.fault(*frame, text, format!("throw, pull-in, landing at {order:?}, {rocks} SE_BALL for {want_rocks} shakes, ending at {ending:?}"));
            }
            if shakes == 4 {
                // SpriteCB_ThrowBall_DoClick: the click on frame 40, MUS_CAUGHT_INTRO on frame 95, the line after frame 315.
                p.rule("a catch: the fanfare MUS_CAUGHT_INTRO after the click and before \"Gotcha!\"");
                let fanfare = place(&before, "MUS_CAUGHT_INTRO");
                if !matches!((ending, fanfare), (Some(click), Some(f)) if click < f) {
                    p.fault(*frame, text, format!("the click at {ending:?}, MUS_CAUGHT_INTRO at {fanfare:?}"));
                }
            }
        }
    }
    // The low-HP beep: every start has its stop later in the case (out of the red, or the battle's end).
    let low = song_number("SE_LOW_HEALTH").unwrap_or(u16::MAX);
    let mut beeping: Option<u32> = None;
    for m in timeline {
        if let Moment::Sound(f, r) = m {
            match r {
                Request::Effect(n) if *n == low => {
                    p.rule("SE_LOW_HEALTH asked, then stopped before the case ends");
                    beeping.get_or_insert(*f);
                }
                Request::Stop(n) if *n == low => beeping = None,
                _ => {}
            }
        }
    }
    if let Some(f) = beeping {
        p.faults.push(format!("frame {f}: SE_LOW_HEALTH asked and never stopped"));
    }
    p
}

fn low_health(r: &Request, stop: bool) -> bool {
    let low = song_number("SE_LOW_HEALTH").unwrap_or(u16::MAX);
    if stop { *r == Request::Stop(low) } else { *r == Request::Effect(low) }
}

/// The low-HP beep was asked for in the case.
pub(super) fn beep_asked(timeline: &[Moment]) -> bool {
    timeline.iter().any(|m| matches!(m, Moment::Sound(_, r) if low_health(r, false)))
}

/// The beep was asked, then stopped, and both before the first line containing `line`.
pub(super) fn beep_stopped_before(timeline: &[Moment], line: &str) -> bool {
    let start = timeline.iter().position(|m| matches!(m, Moment::Sound(_, r) if low_health(r, false)));
    let stop = start.and_then(|s| timeline[s..].iter().position(|m| matches!(m, Moment::Sound(_, r) if low_health(r, true))).map(|i| s + i));
    let at = timeline.iter().position(|m| matches!(m, Moment::Line(_, t) if t.replace('\n', " ").contains(line)));
    matches!((stop, at), (Some(s), Some(a)) if s < a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(f: u32, t: &str) -> Moment {
        Moment::Line(f, t.into())
    }
    fn fx(f: u32, n: &str) -> Moment {
        Moment::Sound(f, effect(n))
    }
    fn cry(f: u32, species: u16, mode: CryMode) -> Moment {
        Moment::Sound(f, Request::Cry { species, mode, pan: 0 })
    }
    const PIDGEY: u16 = 16;
    fn kind(name: &str) -> Option<u16> {
        (name == "PIDGEY").then_some(PIDGEY)
    }

    /// A wild battle won as FireRed plays it passes every rule it meets; the rules count what they checked.
    #[test]
    fn a_wild_battle_with_its_sounds_passes() {
        let t = vec![
            cry(1, PIDGEY, CryMode::Encounter),
            line(2, "Wild PIDGEY appeared!"),
            line(7, "SKY used GUST!"),
            fx(8, "SE_SUPER_EFFECTIVE"),
            line(9, "It's super effective!"),
            cry(10, PIDGEY, CryMode::Faint),
            fx(11, "SE_FAINT"),
            line(12, "Wild PIDGEY\nfainted!"),
        ];
        let p = check(&t, kind);
        assert!(p.faults.is_empty(), "{:?}", p.faults);
        assert_eq!(p.checked.len(), 3, "{:?}", p.checked);
    }

    /// A missing sound, a hit sound on a miss, a cry after the faint, and a beep never stopped are each named.
    #[test]
    fn each_broken_rule_is_named() {
        let t = vec![
            line(1, "Wild PIDGEY appeared!"),
            line(2, "PIDGEY used TACKLE!"),
            fx(3, "SE_EFFECTIVE"),
            line(4, "PIDGEY's attack missed!"),
            fx(5, "SE_LOW_HEALTH"),
            fx(6, "SE_FAINT"),
            cry(7, PIDGEY, CryMode::Faint),
            line(8, "Wild PIDGEY\nfainted!"),
        ];
        let p = check(&t, kind);
        assert_eq!(p.faults.len(), 4, "{:?}", p.faults);
    }

    /// A catch of three shakes and a click, and a break-out after one shake, each by its own line.
    #[test]
    fn a_catch_and_a_break_out_follow_their_shakes() {
        let throw = |f: u32| vec![fx(f, "SE_BALL_THROW"), fx(f + 1, "SE_BALL_TRADE"), fx(f + 2, "SE_BALL_BOUNCE_1")];
        let mut caught = throw(1);
        caught.extend([fx(4, "SE_BALL"), fx(5, "SE_BALL"), fx(6, "SE_BALL"), fx(7, "SE_BALL_CLICK"), fx(8, "MUS_CAUGHT_INTRO"), line(9, "Gotcha! PIDGEY was caught!")]);
        assert!(check(&caught, kind).faults.is_empty(), "{:?}", check(&caught, kind).faults);
        // The catch's fanfare missing, or before the click: named (BL-3203).
        let mut quiet = throw(1);
        quiet.extend([fx(4, "SE_BALL"), fx(5, "SE_BALL"), fx(6, "SE_BALL"), fx(7, "SE_BALL_CLICK"), line(9, "Gotcha! PIDGEY was caught!")]);
        assert_eq!(check(&quiet, kind).faults.len(), 1, "{:?}", check(&quiet, kind).faults);
        let mut broke = throw(1);
        broke.extend([fx(4, "SE_BALL"), fx(5, "SE_BALL_OPEN"), line(6, "Aww! It appeared to be caught!")]);
        assert!(check(&broke, kind).faults.is_empty(), "{:?}", check(&broke, kind).faults);
        let mut short = throw(1);
        short.extend([fx(4, "SE_BALL_CLICK"), fx(5, "MUS_CAUGHT_INTRO"), line(6, "Gotcha! PIDGEY was caught!")]);
        assert_eq!(check(&short, kind).faults.len(), 1);
    }
}
