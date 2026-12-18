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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn decomp(file: &str) -> String {
        std::fs::read_to_string(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("reference/pokefirered/include/constants").join(file))
            .unwrap_or_else(|e| panic!("the decomp's {file} ({e}): the importers' reference folder is needed (tools/fetch-reference.ps1)"))
    }

    /// A `#define` of the decomp's headers worked out: a number, or sums of numbers and other defines (flags.h' `SYS_FLAGS + 0x20`).
    fn define(text: &str, name: &str) -> Option<u32> {
        // SYS_FLAGS is worked out from the trainers' count in another header; its own comment says 0x800.
        if name == "SYS_FLAGS" {
            return Some(0x800);
        }
        let line = text.lines().find(|l| l.starts_with("#define") && l.split_whitespace().nth(1) == Some(name))?;
        line.split_whitespace()
            .skip(2)
            .take_while(|t| !t.starts_with("//"))
            .flat_map(|t| t.trim_matches(|c| c == '(' || c == ')').split('+'))
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .try_fold(0u32, |sum, t| {
                let n = t.strip_prefix("0x").map_or_else(|| t.parse().ok(), |h| u32::from_str_radix(h, 16).ok());
                Some(sum + n.or_else(|| define(text, t))?)
            })
    }

    struct State {
        flags: Vec<u16>,
        vars: HashMap<u16, u16>,
        map: String,
    }
    impl Facts for State {
        fn flag(&self, number: u16) -> bool {
            self.flags.contains(&number)
        }
        fn var(&self, number: u16) -> Option<u16> {
            self.vars.get(&number).copied()
        }
        fn map(&self) -> &str {
            &self.map
        }
    }

    /// The real path: the route file as the game reads it, against the real chain of the story smoke's beats, FireRed's own names and numbers
    /// (the decomp's flags.h, vars.h, items.h, opponents.h, species.h) and the game's own maps. Every leg's beats exist and the chain has no gap
    /// a made state carries its proofs.
    #[test]
    fn the_route_file_is_the_story_s_own_beats_and_firered_s_own_names() {
        let route = route();
        let ids: Vec<&str> = route.legs.iter().map(|l| l.id.as_str()).collect();
        let want: Vec<String> = (1..=17).map(|n| format!("K{n:02}")).chain((1..=3).map(|n| format!("S{n:02}"))).chain((18..=20).map(|n| format!("K{n}"))).chain((1..=15).map(|n| format!("P{n:02}"))).collect();
        assert_eq!(ids, want.iter().map(String::as_str).collect::<Vec<_>>(), "38 legs in the order the story is played");
        // Each leg starts from the one before it, after the beat that one ended at.
        for (i, leg) in route.legs.iter().enumerate() {
            let (start, after) = if i == 0 { ("NEW GAME", None) } else { (route.legs[i - 1].id.as_str(), Some(route.legs[i - 1].end.as_str())) };
            assert_eq!((leg.start.as_str(), leg.after.as_deref()), (start, after), "leg {}", leg.id);
        }
        // The real chain: every written leg's beats, no gap, no beat twice.
        let chain = super::super::story_smoke::chain();
        let names: Vec<&str> = chain.iter().map(|b| b.name).collect();
        let spans = route.spans(&names).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(spans.len(), route.legs.iter().filter(|l| l.written).count());
        assert!(spans.iter().all(|s| route.legs[s.leg].written), "only written legs have beats");
        assert_eq!(route.legs.iter().filter(|l| l.written).count(), 38, "the twenty Kanto legs, the three of the first Sevii visit and the fifteen after the credits are played by beats that exist");
        assert_eq!(spans.last().map(|s| s.last), Some(names.len() - 1), "P15 ends at the chain's last beat");

        // FireRed's own names and numbers.
        let (flags, vars, items, opponents, species) = (decomp("flags.h"), decomp("vars.h"), decomp("items.h"), decomp("opponents.h"), decomp("species.h"));
        let flag = |name: &str, number: &str| {
            assert!(name.starts_with("FLAG_"), "{name}");
            assert_eq!(define(&flags, name), Some(u32::from(super::number(number))), "{name}'s number in flags.h");
        };
        let var = |name: &str, number: &str| {
            assert!(name.starts_with("VAR_"), "{name}");
            assert_eq!(define(&vars, name), Some(u32::from(super::number(number))), "{name}'s number in vars.h");
        };
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let is_map = |m: &str| world.maps.iter().any(|x| x.id == m);
        for leg in &route.legs {
            let id = &leg.id;
            for p in &leg.proofs {
                match p {
                    Proof::Flag { name, number, state, .. } => {
                        flag(name, number);
                        assert!(matches!(state.as_deref(), None | Some("clear")), "{id} {name}: state");
                    }
                    Proof::Any { flags, .. } => {
                        assert!(flags.len() > 1, "{id}: an `any` of one is a flag");
                        flags.iter().for_each(|f| flag(&f.name, &f.number));
                    }
                    Proof::Var { name, number, value, min, .. } => {
                        var(name, number);
                        assert!(value.is_some() != min.is_some(), "{id} {name}: exactly one of value and min");
                    }
                    Proof::Map { map } => assert!(is_map(map), "{id}: map {map}"),
                }
            }
            let m = &leg.makes;
            m.flags.iter().for_each(|f| flag(&f.name, &f.number));
            // The game's own variables and items (the Hideout's gifts under the mega rule, K08) by the game's own names.
            let own_var = |name: &str, number: &str| firered_native_prototype::own_scenes::TAKEN_VARIABLES.iter().any(|(n, v)| *n == name && *v == super::number(number));
            m.vars.iter().filter(|v| !own_var(&v.name, &v.number)).for_each(|v| var(&v.name, &v.number));
            let own_item = |name: &str| name == firered_native_prototype::mega::KEY_STONE || firered_native_prototype::mega::forms().iter().any(|f| f.stone == name);
            for i in &m.items {
                assert!(i.quantity > 0 && (define(&items, &i.item).is_some() || own_item(&i.item)), "{id}: item {}", i.item);
            }
            if let Some(t) = &m.team {
                assert!(t.leader.is_some() != t.level.is_some(), "{id}: team has one of leader and level");
                if let Some(l) = &t.leader {
                    assert!(define(&opponents, l).is_some(), "{id}: trainer {l}");
                }
            }
            if let Some(p) = &m.place {
                assert!(is_map(&p.map), "{id}: place {}", p.map);
            }
            for t in &m.trainers {
                assert!(define(&opponents, t).is_some(), "{id}: trainer {t}");
            }
            for g in m.party.iter().flatten() {
                assert!(define(&species, &g.species).is_some(), "{id}: party {}", g.species);
            }
            for map in m.trainers_on.iter().chain(&m.stood_on).chain(m.healed_at.iter()).chain(m.taken.iter().map(|(map, _)| map)).chain(m.removed.iter().map(|(map, _)| map)) {
                assert!(is_map(map), "{id}: map {map}");
            }
            // A made state passes the proofs of the leg it stands in for.
            let made = State {
                flags: m.flags.iter().filter(|f| f.wanted()).map(FlagRow::id).collect(),
                vars: m.vars.iter().map(|v| (v.id(), v.value)).collect(),
                map: m.place.as_ref().map(|p| p.map.clone()).unwrap_or_default(),
            };
            for p in &leg.proofs {
                if let Err(e) = p.check(&made) {
                    panic!("{id}: the state its `makes` gives fails its own proof: {e}");
                }
                // A flag asked clear holds in a state that never set it; `makes` lists it as clear so the state-maker clears it on purpose.
                if let Proof::Flag { name, state: Some(_), .. } = p {
                    assert!(m.flags.iter().any(|f| &f.name == name && !f.wanted()), "{id}: {name} is asked clear and `makes` does not clear it");
                }
            }
        }
        // The seeds: one for every leg from K03 on, in the route's order (playtest-seeds-and-k02: every leg can start without the legs
        // before it; K01 starts from a new game and K02 from K01's end), each the legs before its leg, in order, NEW GAME's first Pokemon.
        assert_eq!(route.seeds.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ids[2..]);
        for s in &route.seeds {
            assert_eq!(s.for_leg, s.id, "seed {} is for its own leg", s.id);
            let at = ids.iter().position(|i| *i == s.for_leg).unwrap();
            assert_eq!(s.apply.iter().map(String::as_str).collect::<Vec<_>>(), ids[..at], "seed {}", s.id);
            assert!(s.made && s.from == "NEW GAME", "seed {}", s.id);
            assert!(define(&species, &s.lead).is_some(), "seed {}: {}", s.id, s.lead);
        }
        assert_eq!(route.seeds.iter().find(|s| s.id == "P01").and_then(|s| s.dex_owned), Some(60));
    }

    /// Every place FireRed's own scripts fight the rival (a decomp map whose scripts.inc has a TRAINER_RIVAL_ battle) has a beat of its own in the
    /// chain, and a leg whose proof reads the variable its script sets (0.18.2): a rival fight can no longer fall out of the route unseen. No window.
    #[test]
    fn every_place_the_rival_is_fought_has_a_beat_and_a_proof() {
        // (decomp map, its beat's name in the chain, the variable its script sets after the fight, the value the leg proves, the leg that proves it).
        // The beat lies inside that leg's span, so the proof is read at the end of the leg the fight is in.
        const PLACES: [(&str, &str, &str, u16, &str); 7] = [
            // PalletTown_ProfessorOaksLab/scripts.inc 478: the lab's scene moves on after the first battle; K01 proves its later value 6 (678).
            ("PalletTown_ProfessorOaksLab", "Your rival's first battle", "VAR_MAP_SCENE_PALLET_TOWN_PROFESSOR_OAKS_LAB", 6, "K01"),
            // Route22/scripts.inc 45: the early fight sets 2 (Oak's lab set 1; Cerulean sets 2 for a player who skipped it, after K02 ends).
            ("Route22", "Route 22's rival", "VAR_MAP_SCENE_ROUTE22", 2, "K02"),
            // Route22/scripts.inc 195: the second fight, before Victory Road, sets 4 (the Viridian Gym's 3 comes before it).
            ("Route22", "Route 22's rival, the second fight", "VAR_MAP_SCENE_ROUTE22", 4, "K19"),
            ("CeruleanCity", "The rival at the Nugget Bridge's end", "VAR_MAP_SCENE_CERULEAN_CITY_RIVAL", 1, "K05"),
            ("SSAnne_2F_Corridor", "The ship's trainers and the rival", "VAR_MAP_SCENE_S_S_ANNE_2F_CORRIDOR", 1, "K06"),
            ("PokemonTower_2F", "The rival on the Tower's second floor", "VAR_MAP_SCENE_POKEMON_TOWER_2F", 1, "K10"),
            ("SilphCo_7F", "The rival on 7F", "VAR_MAP_SCENE_SILPH_CO_7F", 1, "K14"),
        ];
        let root = std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("reference/pokefirered/data/maps");
        let mut fought_in: Vec<String> = Vec::new();
        for d in std::fs::read_dir(&root).unwrap_or_else(|e| panic!("the decomp's maps ({e}): the importers' reference folder is needed (tools/fetch-reference.ps1)")) {
            let d = d.unwrap_or_else(|e| panic!("reading {}: {e}", root.display()));
            // The maps folder also holds files (map_groups.json, .gitignore); each map is a folder.
            if !d.file_type().unwrap_or_else(|e| panic!("{}: {e}", d.path().display())).is_dir() {
                continue;
            }
            let scripts = d.path().join("scripts.inc");
            // Every map folder of the decomp has its scripts.inc; one that cannot be read stops the census by name.
            let text = std::fs::read_to_string(&scripts).unwrap_or_else(|e| panic!("{}: {e}", scripts.display()));
            if text.contains("TRAINER_RIVAL_") {
                fought_in.push(d.file_name().to_string_lossy().into_owned());
            }
        }
        fought_in.sort();
        let mut known: Vec<&str> = PLACES.iter().map(|p| p.0).collect();
        known.sort();
        known.dedup();
        assert_eq!(fought_in.iter().map(String::as_str).collect::<Vec<_>>(), known, "FireRed fights the rival in these maps; each needs a row here, a beat and a proof");
        let chain = super::super::story_smoke::chain();
        let route = route();
        let names: Vec<&str> = chain.iter().map(|b| b.name).collect();
        let spans = route.spans(&names).unwrap_or_else(|e| panic!("the route's legs: {e}"));
        for (map, beat, var, value, leg) in PLACES {
            let at = names.iter().position(|n| *n == beat).unwrap_or_else(|| panic!("{map}: no beat of the chain is named {beat:?}"));
            let li = route.legs.iter().position(|l| l.id == leg).unwrap_or_else(|| panic!("no leg {leg}"));
            let span = spans.iter().find(|s| s.leg == li).unwrap_or_else(|| panic!("{map}: leg {leg} is not written, so it has no span"));
            assert!((span.first..=span.last).contains(&at), "{map}: the beat {beat:?} (beat {at}) is not in leg {leg} (beats {}..={})", span.first, span.last);
            let proofs = &route.legs[li].proofs;
            assert!(proofs.iter().any(|p| matches!(p, Proof::Var { name, value: Some(v), .. } if name == var && *v == value)), "{map}: leg {leg} does not prove {var} = {value}");
        }
    }

    /// A made state wakes from a whiteout where the real run would (the K04.1 stop, 12-08: K03.made.json kept the new game's home, the real K03
    /// run had healed under Mt. Moon, and K04 woke at home after one lost battle on Route 4). FireRed sets the place in its scripts, and the
    /// story runs them: walking into a Pokemon Center (every Center's on-transition script calls `setrespawn`, Route4_PokemonCenter_1F/
    /// scripts.inc 10, OneIsland_PokemonCenter_1F/scripts.inc 28; this game runs a map's on-transition script in story mode, field_screen.rs
    /// MAP_SCRIPT_ON_TRANSITION, and `setrespawn` in field.rs), MISTY's and BLAINE's defeat (CeruleanCity_Gym/scripts.inc 16, CinnabarIsland_Gym/
    /// scripts.inc 60: their town) and the Hall of Fame (PokemonLeague_HallOfFame/scripts.inc 38: Pallet Town). The maps whose entry sets it are
    /// read from the decomp: each map's on-transition script (its `source` folder's scripts.inc, the block of `<source>_OnTransition::`) that
    /// itself calls `setrespawn HEAL_LOCATION_X`, X's respawn map being world.json's respawn of the same index (heal_locations.json's order,
    /// import_world.py). Every act that puts the player on a map (Go, Talk, Meet, Read, Heal, Sprint, Sail, Unlock, Push) enters it; a `Train`'s
    /// heal is left out, as it heals only when the lead needs it. Every leg's `makes` names the place the beats up to its end beat leave; all
    /// the legs that differ are named at once.
    #[test]
    fn every_leg_s_made_state_wakes_where_its_beats_leave_the_whiteout_place() {
        use super::super::story_smoke::{chain, Act};
        let route = route();
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        // HEAL_LOCATION_X -> its respawn map in this game.
        let heal: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("reference/pokefirered/src/data/heal_locations.json")).expect("the decomp's heal_locations.json")).unwrap();
        let heal_ids: Vec<&str> = heal["heal_locations"].as_array().expect("heal_locations").iter().map(|h| h["id"].as_str().unwrap()).collect();
        assert_eq!(heal_ids.len(), world.respawns.len(), "world.json's respawns are heal_locations.json's, in order");
        let respawn_of = |id: &str| -> String { world.respawns[heal_ids.iter().position(|h| *h == id).unwrap_or_else(|| panic!("{id}"))].map.clone().unwrap() };
        // The maps whose on-transition script itself sets the place.
        let mut sets: HashMap<String, String> = HashMap::new();
        for m in &world.maps {
            let Ok(text) = std::fs::read_to_string(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("reference/pokefirered/data/maps").join(&m.source).join("scripts.inc")) else { continue };
            let label = format!("{}_OnTransition::", m.source);
            let Some(at) = text.find(&label) else { continue };
            for line in text[at + label.len()..].lines().map(str::trim) {
                if line == "end" || line.ends_with("::") {
                    break;
                }
                if let Some(h) = line.strip_prefix("setrespawn ") {
                    sets.insert(m.id.clone(), respawn_of(h.trim()));
                }
            }
        }
        assert_eq!(sets.get("route4_center").map(String::as_str), Some("route4_center"), "Route4_PokemonCenter_1F/scripts.inc 10");
        assert_eq!(sets.get("one_island_center").map(String::as_str), Some("one_island_center"), "OneIsland_PokemonCenter_1F/scripts.inc 28");
        // FireRed's 19 Centers: the 9 towns from Viridian to Cinnabar, Route 4, Route 10, Indigo Plateau and One to Seven Island.
        assert_eq!(sets.values().filter(|m| m.ends_with("_center")).count(), 19, "the decomp's 19 Centers");
        let chain = chain();
        let names: Vec<&str> = chain.iter().map(|b| b.name).collect();
        let spans = route.spans(&names).unwrap_or_else(|e| panic!("{e}"));
        let mut place: Option<String> = None;
        let mut left = Vec::new();
        for beat in &chain {
            for act in beat.acts {
                let entered = match act {
                    Act::Go(m, _) | Act::Talk(m, _) | Act::Meet(m, _) | Act::Read(m, _) | Act::Heal(m) | Act::Sprint(m, _) | Act::Sail(m, _) | Act::Push(m) | Act::Clear(m, _) => Some(*m),
                    Act::Unlock(_, _, m, _) => Some(*m),
                    _ => None,
                };
                if let Some(p) = entered.and_then(|m| sets.get(m)) {
                    place = Some(p.clone());
                }
                match act {
                    Act::Talk("cerulean_gym", "Misty") => place = Some(respawn_of("HEAL_LOCATION_CERULEAN_CITY")),
                    Act::Talk("cinnabar_gym", "Blaine") => place = Some(respawn_of("HEAL_LOCATION_CINNABAR_ISLAND")),
                    _ => {}
                }
            }
            if beat.name.starts_with("The Hall of Fame") {
                place = Some(respawn_of("HEAL_LOCATION_PALLET_TOWN"));
            }
            left.push(place.clone());
        }
        let wrong: Vec<String> = spans
            .iter()
            .map(|s| &route.legs[s.leg])
            .zip(spans.iter().map(|s| left[s.last].as_deref()))
            .filter(|(leg, want)| leg.makes.healed_at.as_deref() != *want)
            .map(|(leg, want)| format!("{}: healed_at {:?}, the beats leave {want:?}", leg.id, leg.makes.healed_at))
            .collect();
        assert!(wrong.is_empty(), "the whiteout place each made state wakes at:\n{}", wrong.join("\n"));
        assert_eq!(route.leg("K03").unwrap().makes.healed_at.as_deref(), Some("route4_center"), "the stop: K03 ends having healed under Mt. Moon");
        assert_eq!(route.leg("P02").unwrap().makes.healed_at.as_deref(), Some("one_island_center"), "the review: P02 talks to CELIO in One Island's Center");
    }

    /// BUG-d61710df (P12 round 129): a state made past K16 must hold what a PLAYED K16 leaves (K16.end.json): ARTICUNO fought (the flag the beat
    /// "ARTICUNO fought on B4F" is witnessed by) and hidden, both Seafoam currents stopped, the boulders pushed down. With the flag at 0 the P12 beat
    /// "ARTICUNO fought in the Seafoam Islands" is not passed at once and its Sail act looked ARTICUNO up in a world that hides him.
    #[test]
    fn k16_s_makes_hold_what_a_played_k16_leaves_of_the_seafoam_islands() {
        let leg = route().leg("K16").expect("K16");
        let set: Vec<u16> = leg.makes.flags.iter().filter(|f| f.wanted()).map(|f| f.id()).collect();
        for (name, n) in [
            ("FLAG_FOUGHT_ARTICUNO", 0x2BE),
            ("FLAG_HIDE_ARTICUNO", 0x082),
            ("FLAG_STOPPED_SEAFOAM_B3F_CURRENT", 0x2D2),
            ("FLAG_STOPPED_SEAFOAM_B4F_CURRENT", 0x2D3),
            ("FLAG_HIDE_SEAFOAM_1F_BOULDER_1", 0x040),
            ("FLAG_HIDE_SEAFOAM_B2F_BOULDER_2", 0x045),
            ("FLAG_HIDE_SEAFOAM_B3F_BOULDER_3", 0x048),
            ("FLAG_HIDE_SEAFOAM_B3F_BOULDER_5", 0x04A),
        ] {
            assert!(set.contains(&n), "K16's makes lack {name} ({n:#x}): a played K16 leaves it set");
        }
    }

    /// Round 128/131 (the coordinator's call 12-17): a state made from K20's makes is a finished game's: it holds HM02 and the visited flag of every town an
    /// `Act::Fly` of the chain names, else the walker's Fly falls back to a walk across Kanto (no state held HM02, Fuchsia's or Indigo's flag).
    #[test]
    fn an_after_credits_start_can_fly_to_every_town_the_legs_name() {
        use super::super::story_smoke::{chain, Act};
        let makes = &route().leg("K20").expect("K20").makes;
        assert!(makes.items.iter().any(|i| i.item == "ITEM_HM02"), "K20's makes give HM02 (FLY): the technique is on with it and the badge");
        let set: Vec<u16> = makes.flags.iter().filter(|f| f.wanted()).map(|f| f.id()).collect();
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let town_map = world.town_map.as_ref().expect("the town map");
        let mut named = 0;
        for beat in chain() {
            for act in beat.acts {
                let Act::Fly(to) = act else { continue };
                let section = firered_native_prototype::town_map::section_of(&world, to).unwrap_or_else(|| panic!("{to} has no map section"));
                let flag = town_map.visited_flag.get(section).unwrap_or_else(|| panic!("{section} ({to}) has no visited flag"));
                assert!(set.contains(flag), "K20's makes lack the visited flag {flag:#x} of {to} ({section}): the Fly in \"{}\" cannot go there", beat.name);
                named += 1;
            }
        }
        assert!(named >= 4, "the chain names its Fly towns ({named})");
    }

    /// The proofs read a state as FireRed's scripts leave it: a flag set or clear, one of two flags, a variable's value or floor, the map.
    #[test]
    fn a_proof_holds_when_the_state_says_so_and_says_what_it_found_when_not() {
        let route = route();
        let state = |flags: &[u16], map: &str| State { flags: flags.to_vec(), vars: HashMap::new(), map: map.into() };
        // RocketHideout_B4F/scripts.inc 33: GIOVANNI's defeat sets FLAG_HIDE_CELADON_ROCKETS (0x05F); taking the scope sets FLAG_HIDE_SILPH_SCOPE (0x037).
        let k08 = &route.leg("K08").unwrap().proofs;
        let holds = |flags: &[u16]| k08.iter().map(|p| p.check(&state(flags, "rocket_hideout_b4f"))).collect::<Vec<_>>();
        assert!(holds(&[0x5F, 0x37]).iter().all(Result::is_ok));
        assert!(holds(&[0x5F])[1].as_ref().unwrap_err().contains("FLAG_HIDE_SILPH_SCOPE"));
        assert!(holds(&[0x37])[0].as_ref().unwrap_err().contains("FLAG_HIDE_CELADON_ROCKETS"));
        let k03 = &route.leg("K03").unwrap().proofs[0];
        assert!(k03.check(&state(&[0x273], "cerulean")).is_ok() && k03.check(&state(&[], "cerulean")).is_err());
        let k07 = &route.leg("K07").unwrap().proofs[0];
        assert!(k07.check(&state(&[], "celadon_center")).is_ok() && k07.check(&state(&[], "celadon")).is_err());
        let (k01, k17) = (&route.leg("K01").unwrap().proofs[1], &route.leg("K17").unwrap().proofs[1]);
        let with = |n: u16, v: u16| State { flags: vec![], vars: HashMap::from([(n, v)]), map: String::new() };
        assert!(k01.check(&with(0x4055, 6)).is_ok() && k01.check(&with(0x4055, 5)).is_err() && k01.check(&state(&[], "")).is_err());
        // CinnabarIsland_Gym/scripts.inc 61: BLAINE's win sets VAR_MAP_SCENE_CINNABAR_ISLAND (0x4071) to 1; the proof is its floor.
        assert!(k17.check(&with(0x4071, 1)).is_ok() && k17.check(&with(0x4071, 2)).is_ok() && k17.check(&with(0x4071, 0)).unwrap_err().contains("at least 1"));
    }
}
