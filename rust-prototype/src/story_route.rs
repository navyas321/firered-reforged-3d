//! The play test's route (0.18.0, piece 1): `playtest-route.json` read. The whole story is 38 legs in FireRed's order (K01 to K20 in Kanto,
//! S01 to S03 the Sevii Islands' first visit, P01 to P15 after the Hall of Fame); a leg is played once from a saved state and ends at a named
//! beat of the story smoke's chain (`story_smoke::chain`) or at a bug record. This file is the one table the runner (tools/playtest.ps1),
//! the watcher (story_watch.rs: the proofs read when a leg's end beat is reached) and the state-maker (state_maker.rs: `makes` and the
//! seeds) all read. The test at the foot checks it against the real beats and the decomp's own names, so a renamed beat, a wrong flag number
//! or a gap in the chain stops the build.
use serde::Deserialize;
use std::sync::OnceLock;

const FILE: &str = include_str!("../playtest-route.json");

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Route {
    #[serde(rename = "_about")]
    _about: String,
    pub legs: Vec<Leg>,
    pub seeds: Vec<Seed>,
    /// The targeted checks C01 to C14 (piece 9 adds their rows).
    #[serde(default)]
    pub checks: Vec<serde_json::Value>,
    /// D-1029: the given team of the fast story run (`--team fast`): no training, every made start holds it.
    #[serde(default)]
    pub fast: Option<Fast>,
}

/// The fast team (D-1029): the lead, the members that may carry the field moves, the bag's extras and the save's two options, all by FireRed's own names.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Fast {
    /// The lead's species and level (above every trainer of the story).
    pub lead: String,
    pub level: u8,
    /// Moves the lead is taught over its level's own, by FireRed's names, so its damaging moves' PP last a leg's longest trainer stretch
    /// (state_maker.rs, the_fast_lead_keeps_psychic_and_confusion_with_every_hm_it_can_carry). Each counts as one of its field moves.
    #[serde(default)]
    pub teach: Vec<String>,
    /// The lead's friendship, 0 to 255 (none keeps its kind's base): the Water Labyrinth's man gives the EGG only for a lead at 255
    /// (state_maker.rs, the_fast_lead_is_as_friendly_as_the_water_labyrinth_s_egg_asks).
    #[serde(default)]
    pub friendship: Option<u8>,
    /// The species that may join the party, in the order they are tried, when no member of it can learn a field move the story has given.
    pub members: Vec<Member>,
    /// Items the made bag holds at least this many of (MAX REPEL).
    pub bag: Vec<(String, u16)>,
    /// The options menu's own words: TEXT SPEED SLOW, MID, FAST, INSTANT; BATTLE SCENES FULL, PLAIN, OFF.
    pub text_speed: String,
    pub battle_scenes: String,
}

/// A species that may join the fast party at a level. Which field move it carries is not written here: the state maker reads, for every HM the
/// made bag holds, the member the game's own TM/HM compatibility table lets learn it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Member {
    pub species: String,
    pub level: u8,
}

/// One leg. `start` is the leg its start state is the end of ("NEW GAME" for the first), `after` the beat that state was left after (the start
/// leg's `end`, FR3D_STORY_AFTER). `written` is true when the chain holds `end` (the islands' beats are pieces 6 to 8's: until then `end` is
/// the design's words).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Leg {
    pub id: String,
    pub title: String,
    pub start: String,
    pub after: Option<String>,
    pub end: String,
    pub written: bool,
    pub proofs: Vec<Proof>,
    pub makes: Makes,
}

/// What the game's own state must say when the leg's end beat is reached: FireRed's flag or variable, read by number (the file carries the number
/// and the test checks it against the decomp's flags.h and vars.h).
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(super) enum Proof {
    /// A flag set (`state` absent) or clear (`"clear"`).
    Flag { name: String, number: String, state: Option<String>, note: Option<String> },
    /// One of these flags set.
    Any { flags: Vec<FlagRow>, note: Option<String> },
    /// A variable equal to `value`, or at least `min`.
    Var { name: String, number: String, value: Option<u16>, min: Option<u16>, note: Option<String> },
    /// The player stands on this map.
    Map { map: String },
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FlagRow {
    pub name: String,
    pub number: String,
    pub state: Option<String>,
    /// Where FireRed sets it (a decomp script's file and line), as a proof's note says it: read by people, not by the state-maker.
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct VarRow {
    pub name: String,
    pub number: String,
    pub value: u16,
    /// Where FireRed sets it (a decomp script's file and line), as a proof's note says it: read by people, not by the state-maker.
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ItemRow {
    pub item: String,
    pub quantity: u16,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Place {
    pub map: String,
}

/// The lead's level by the smoke's own G-2 rule (story_smoke::Goal): `leader` is that trainer's highest Pokemon, `level` a level named.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Team {
    pub leader: Option<String>,
    pub level: Option<u8>,
}

/// A Pokemon the state-maker gives (its `party`): the species by the decomp's name, the level, and the moves taught after the level's own.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Give {
    pub species: String,
    pub level: u8,
    #[serde(default)]
    pub teach: Vec<String>,
    /// Its friendship, 0 to 255 (the kind's own base when none is named): EVO_FRIENDSHIP_DAY and _NIGHT need 220.
    #[serde(default)]
    pub friendship: Option<u8>,
    /// All six IVs at this value (31 for a made team); none keeps the kind's own draw (`Pokemon::create`).
    #[serde(default)]
    pub ivs: Option<u8>,
    #[serde(default)]
    pub evs: Option<[u8; 6]>,
    /// The item it holds, by the decomp's name.
    #[serde(default)]
    pub held_item: Option<String>,
    /// Exactly these four moves, in this order (the walker presses them in it); `teach` fills the last slots backwards instead.
    #[serde(default)]
    pub moves: Option<Vec<String>>,
}

/// What the leg's play would have given, applied by the state-maker when a bug blocks the leg (and the proofs of the leg hold in the state it
/// makes: the test checks that). The last nine keys are the ones the state-maker (state_maker.rs) reads under the same names: what a played leg
/// also leaves that no flag or item says (trainers beaten, balls taken, people removed, the sky opened, the party, money, the Center, the National POKeDEX on).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Makes {
    pub flags: Vec<FlagRow>,
    pub vars: Vec<VarRow>,
    pub items: Vec<ItemRow>,
    pub place: Option<Place>,
    pub team: Option<Team>,
    /// Trainers beaten, by TRAINER_ name.
    #[serde(default)]
    pub trainers: Vec<String>,
    /// Every trainer of these maps beaten.
    #[serde(default)]
    pub trainers_on: Vec<String>,
    /// Item balls picked up: (map, the ball's script after `_EventScript_`).
    #[serde(default)]
    pub taken: Vec<(String, String)>,
    /// People taken off a map by a script: (map, local id).
    #[serde(default)]
    pub removed: Vec<(String, u16)>,
    /// Outdoor maps the player has stood on.
    #[serde(default)]
    pub stood_on: Vec<String>,
    /// The team, replacing the one the state in held.
    #[serde(default)]
    pub party: Option<Vec<Give>>,
    /// Items taken out of the bag (the bag's own `remove`, all of each): the mirror of `items` (a start with no revives).
    #[serde(default)]
    pub items_none: Vec<String>,
    #[serde(default)]
    pub money: Option<u32>,
    /// The Pokemon Center last healed at, by its map.
    #[serde(default)]
    pub healed_at: Option<String>,
    /// The game's clock set to this hour, 0 to 23 (`state.day_time` is seconds): a state made for a time-of-day rule (ESPEON by day, UMBREON by night).
    #[serde(default)]
    pub hour: Option<u8>,
    /// The National POKeDEX turned on (EnableNationalPokedex: the flag, VAR_NATIONAL_DEX and the dex's own mark; state_maker.rs).
    #[serde(default)]
    pub national_dex: bool,
}

/// A made starting state: the legs before `for_leg`, their `makes` applied in order to a NEW GAME's first Pokemon (`lead`).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Seed {
    pub id: String,
    pub for_leg: String,
    pub from: String,
    pub lead: String,
    pub apply: Vec<String>,
    pub made: bool,
    pub dex_owned: Option<u16>,
    pub note: Option<String>,
}

/// What a proof reads: the game's own state.
pub(super) trait Facts {
    fn flag(&self, number: u16) -> bool;
    fn var(&self, number: u16) -> Option<u16>;
    fn map(&self) -> &str;
}

/// The beats a leg plays: its place in the chain, first to last (the end beat).
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Span {
    pub leg: usize,
    pub first: usize,
    pub last: usize,
}

fn number(s: &str) -> u16 {
    u16::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or_else(|_| panic!("playtest-route.json: {s} is not a hex number"))
}

impl FlagRow {
    pub fn id(&self) -> u16 {
        number(&self.number)
    }
    /// The state the row asks for.
    pub fn wanted(&self) -> bool {
        self.state.as_deref() != Some("clear")
    }
}

impl VarRow {
    pub fn id(&self) -> u16 {
        number(&self.number)
    }
}

impl Proof {
    /// The name a record's signature carries ("the proof's name"): the flag's or variable's, or the map's.
    pub fn label(&self) -> String {
        match self {
            Proof::Flag { name, .. } | Proof::Var { name, .. } => name.clone(),
            Proof::Any { flags, .. } => flags.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join("+"),
            Proof::Map { map } => format!("MAP:{map}"),
        }
    }

    /// Ok when the state holds it; otherwise the words that say what it holds instead.
    pub fn check(&self, f: &dyn Facts) -> Result<(), String> {
        match self {
            Proof::Flag { name, number: n, state, .. } => {
                let (id, want) = (number(n), state.as_deref() != Some("clear"));
                if f.flag(id) == want {
                    Ok(())
                } else {
                    Err(format!("{name} (0x{id:X}) is {}, the leg needs it {}", if want { "clear" } else { "set" }, if want { "set" } else { "clear" }))
                }
            }
            Proof::Any { flags, .. } => {
                if flags.iter().any(|r| f.flag(r.id()) == r.wanted()) {
                    Ok(())
                } else {
                    Err(format!("none of {} is set", flags.iter().map(|r| r.name.as_str()).collect::<Vec<_>>().join(", ")))
                }
            }
            Proof::Var { name, number: n, value, min, .. } => {
                let id = number(n);
                let now = f.var(id);
                let holds = match (value, min, now) {
                    (Some(v), _, Some(now)) => now == *v,
                    (None, Some(m), Some(now)) => now >= *m,
                    _ => false,
                };
                if holds {
                    Ok(())
                } else {
                    let need = value.map_or_else(|| format!("at least {}", min.unwrap_or(0)), |v| format!("{v}"));
                    Err(format!("{name} (0x{id:X}) is {}, the leg needs {need}", now.map_or_else(|| "unreadable".to_string(), |v| v.to_string())))
                }
            }
            Proof::Map { map } => {
                if f.map() == map {
                    Ok(())
                } else {
                    Err(format!("the player stands on {}, the leg needs {map}", f.map()))
                }
            }
        }
    }
}

pub(super) fn route() -> &'static Route {
    static ROUTE: OnceLock<Route> = OnceLock::new();
    ROUTE.get_or_init(|| serde_json::from_str(FILE).unwrap_or_else(|e| panic!("playtest-route.json: {e}")))
}

impl Route {
    pub fn leg(&self, id: &str) -> Option<&Leg> {
        self.legs.iter().find(|l| l.id == id)
    }

    /// The written leg whose end beat has this name.
    pub fn ending_at(&self, beat: &str) -> Option<&Leg> {
        self.legs.iter().find(|l| l.written && l.end == beat)
    }

    /// The written legs' places in the chain (`names`, the beats' names in order), in the file's order: each starts right after the one before
    /// it and ends at its `end` beat, so together they cover every beat once. Err says which leg breaks that and why.
    pub fn spans(&self, names: &[&str]) -> Result<Vec<Span>, String> {
        let at = |n: &str| -> Result<Option<usize>, String> {
            let found: Vec<usize> = names.iter().enumerate().filter(|(_, b)| **b == n).map(|(i, _)| i).collect();
            match found.len() {
                0 | 1 => Ok(found.first().copied()),
                k => Err(format!("the beat name {n:?} is in the chain {k} times: a run started after it could not say which")),
            }
        };
        let (mut out, mut cursor) = (Vec::new(), 0);
        for (i, leg) in self.legs.iter().enumerate() {
            match (leg.written, at(&leg.end)?) {
                (true, Some(last)) => {
                    if last < cursor {
                        return Err(format!("leg {} ends at {:?} (beat {last}), before the beat {cursor} that its first beat would be", leg.id, leg.end));
                    }
                    // Its start state was left after the beat before its first, when the chain holds that beat.
                    match (&leg.after, at(leg.after.as_deref().unwrap_or(""))?) {
                        (None, _) if cursor != 0 => return Err(format!("leg {} has no `after` but is not the chain's first", leg.id)),
                        (Some(a), Some(idx)) if idx + 1 != cursor => return Err(format!("leg {} starts after {a:?} (beat {idx}) but the chain's beats before it end at {}", leg.id, cursor.wrapping_sub(1))),
                        (Some(a), None) if self.leg(&leg.start).is_none_or(|s| s.written) => return Err(format!("leg {} starts after {a:?}, which the chain does not hold", leg.id)),
                        _ => {}
                    }
                    out.push(Span { leg: i, first: cursor, last });
                    cursor = last + 1;
                }
                (true, None) => return Err(format!("leg {} is written but its end beat {:?} is not in the chain", leg.id, leg.end)),
                (false, Some(_)) => return Err(format!("leg {} is marked not written but the chain holds {:?}", leg.id, leg.end)),
                (false, None) => {}
            }
        }
        if cursor != names.len() {
            return Err(format!("the chain has {} beats and the legs end at beat {}: the beats after belong to no leg", names.len(), cursor.wrapping_sub(1)));
        }
        Ok(out)
    }
}

