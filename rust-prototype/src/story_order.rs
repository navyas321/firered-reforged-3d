//! The order of the story's beats, checked against FireRed's own compiled scripts (not a list): a beat that talks to a person, reads a sign or
//! takes the ferry runs that person's script; a script is a few gates (`compare var, value` or `checkflag`, then `goto_if`) in front of
//! branches, and a branch that does something (sets a flag or a scene variable, gives or takes an item or a Pokemon) is only reached when its
//! gate holds. Such a branch needs a state some other script sets: that setter has to be a script of a beat that comes EARLIER in the chain
//! (`story_smoke::chain`), or one that a map-script row starts once an earlier beat has set that row's variable. A beat none of whose branches can
//! be reached by then, with a branch whose only setters stand in later beats and no gate on a bag or party check (whose intent is not read), is out of order (the Sevii half had the METEORITE hand-over before
//! the rescue that enables it). What the check does not read is listed by the test as not checked, never assumed fine: a person or sign that is not
//! found on the map, a setter that is no beat's script (a trainer, a map script, the engine), a flag no script sets, and what the scripts ask
//! of the party and a special's result (`checkpartymove`, `getpartysize`, `specialvar`: the result variable 0x800D is read from the command just before the
//! compare: the player's answer or gender, the bag's room and a battle just fought need no state; `checkitem` needs an earlier beat's `additem`).
//! The scripts are read as byte patterns at every offset (the archive has no command table of operand sizes): a gate counts only when its jump goes to a
//! label, a map-script row only when its address is a label's; a chance match elsewhere could only name a setter that is not there, so a beat marked
//! as met by it is the one limit of this reading.
#[cfg(test)]
mod tests {
    use super::super::story_smoke::{Act, chain};
    use firered_native_prototype::World;
    use firered_native_prototype::field::Data as Scripts;
    use std::collections::{BTreeSet, HashMap};

    /// One gate in front of a branch: what it reads and the branch's address (scripts.inc `goto_if_eq`, `goto_if_set`, ...).
    struct Gate {
        flag: bool,
        what: u16,
        value: u16,
        cond: u8,
        target: u32,
        /// Whether the jump lands on the start of a script of FireRed's. One that does not is no gate this reading can follow: its beat is "not checked".
        lands: bool,
        /// Where a result variable (0x800D) the gate reads comes from, as the command just before the compare.
        made: Made,
    }

    /// What the command just before a gate on a result variable (VAR_RESULT, 0x800D) was.
    #[derive(Clone, Copy)]
    enum Made {
        /// Not a result variable.
        NoResult,
        /// The player's own answer or gender, the bag having room, or a battle just fought in the script (`specialvar ..., GetBattleOutcome`): no state.
        Inside,
        /// `checkitem item, count`: the bag holds the item.
        Item(u16),
        /// A special's result (the number is the SPECIAL_ constant of field.json) or a command whose result is not read.
        Other(&'static str),
    }

    /// What a branch needs: a flag set, a variable equal to a value, or a variable at least a value.
    enum Want {
        Free,
        Unread(&'static str),
        State(Need),
    }

    #[derive(Clone, PartialEq, Eq, Debug)]
    enum Need {
        /// The bag holds the item: some script of an earlier beat gives it (additem).
        Item(u16),
        Flag(u16),
        Var(u16, u16),
        VarFrom(u16, u16),
    }

    enum Met {
        Earlier(usize),
        InThisBeat,
        OnlyLater(usize),
        NotChecked(&'static str),
    }

    impl Met {
        fn says(&self) -> String {
            match self {
                Met::Earlier(j) => format!("set by beat {j}"),
                Met::InThisBeat => "set by this beat".to_string(),
                Met::OnlyLater(j) => format!("only beat {j} sets it"),
                Met::NotChecked(why) => (*why).to_string(),
            }
        }
    }

    struct Archive<'a> {
        b: &'a [u8],
        starts: Vec<u32>,
        op: HashMap<&'a str, u8>,
    }

    impl<'a> Archive<'a> {
        fn h(&self, i: usize) -> u16 {
            u16::from_le_bytes([self.b[i], self.b[i + 1]])
        }
        fn w(&self, i: usize) -> u32 {
            u32::from_le_bytes(self.b[i..i + 4].try_into().unwrap())
        }
        fn op(&self, n: &str) -> u8 {
            self.op[n]
        }
        fn is_start(&self, a: u32) -> bool {
            self.starts.binary_search(&a).is_ok()
        }
        /// The script (the run of bytes from one label to the next) the byte at `at` belongs to.
        fn owner(&self, at: usize) -> u32 {
            self.starts[self.starts.partition_point(|s| *s as usize <= at).saturating_sub(1)]
        }
        fn body(&self, a: u32) -> &'a [u8] {
            let i = self.starts.partition_point(|s| *s <= a);
            let end = self.starts.get(i).map_or(self.b.len(), |e| *e as usize);
            &self.b[a as usize..end]
        }
        /// Every script a script can go on to: goto, call, goto_if, call_if to a label.
        fn reach(&self, from: u32) -> BTreeSet<u32> {
            let (goto, call, goto_if, call_if) = (self.op("goto"), self.op("call"), self.op("goto_if"), self.op("call_if"));
            let mut seen = BTreeSet::from([from]);
            let mut todo = vec![from];
            while let Some(a) = todo.pop() {
                let b = self.body(a);
                for i in 0..b.len().saturating_sub(4) {
                    let target = if b[i] == goto || b[i] == call {
                        u32::from_le_bytes(b[i + 1..i + 5].try_into().unwrap())
                    } else if (b[i] == goto_if || b[i] == call_if) && i + 6 <= b.len() {
                        u32::from_le_bytes(b[i + 2..i + 6].try_into().unwrap())
                    } else {
                        continue;
                    };
                    if self.is_start(target) && seen.insert(target) {
                        todo.push(target);
                    }
                }
            }
            seen
        }
        /// Whether a command at `i` of this script does something to the game's state: setvar or setflag of a real variable or flag,
        /// additem, removeitem and givemon with an item or a species that exists.
        fn acts_at(&self, b: &[u8], i: usize) -> bool {
            if i + 5 > b.len() {
                return false;
            }
            let h = |j: usize| u16::from_le_bytes([b[j], b[j + 1]]);
            let c = b[i];
            (c == self.op("setvar") && (0x4000..0x8000).contains(&h(i + 1)))
                || (c == self.op("setflag") && h(i + 1) < 0x960)
                || ((c == self.op("additem") || c == self.op("removeitem")) && (1..=400).contains(&h(i + 1)) && (1..=99).contains(&h(i + 3)))
                || (c == self.op("givemon") && (1..=1500).contains(&h(i + 1)) && (1..=100).contains(&b[i + 3]))
        }
        fn does_something(&self, from: u32) -> bool {
            self.reach(from).into_iter().any(|a| {
                let b = self.body(a);
                (0..b.len()).any(|i| self.acts_at(b, i))
            })
        }
        fn gates(&self, script: u32) -> Vec<Gate> {
            let (cmp, cf, goto_if, call_if) = (self.op("compare_var_to_value"), self.op("checkflag"), self.op("goto_if"), self.op("call_if"));
            let b = self.body(script);
            let h = |j: usize| u16::from_le_bytes([b[j], b[j + 1]]);
            let w = |j: usize| u32::from_le_bytes(b[j..j + 4].try_into().unwrap());
            let mut out = Vec::new();
            let made_before = |i: usize, n: u16| -> Made {
                if n != 0x800D {
                    return Made::Other("a temporary variable that is no result");
                }
                // A chain of compares of the same result (compare, goto_if / call_if, compare, goto_if ...) reads the result one command made, before
                // the first of them: step back over each pair (5 and 6 bytes) of the chain.
                let mut i = i;
                while i >= 11 && b[i - 11] == cmp && (b[i - 6] == goto_if || b[i - 6] == call_if) && h(i - 10) == n {
                    i -= 11;
                }
                let at = |back: usize, name: &str| i >= back && b[i - back] == self.op(name);
                if at(5, "specialvar") && h(i - 4) == 0x800D {
                    // SPECIAL_GetBattleOutcome (field.json constants 180): the battle the script just ran.
                    return if h(i - 2) == 180 { Made::Inside } else { Made::Other("a special's result (specialvar)") };
                }
                if at(5, "checkitem") {
                    return Made::Item(h(i - 4));
                }
                if at(3, "yesnobox") || at(5, "multichoice") || at(6, "multichoicedefault") || at(1, "checkplayergender") || at(5, "checkitemspace") {
                    return Made::Inside;
                }
                // `givemon` (species u16, level u8, item u16, two u32, one u8: 15 bytes with the opcode, asm/macros/event.inc 989-997) leaves VAR_RESULT 0, 1 or 2 (ScrCmd_givemon,
                // scrcmd.c 1734-1757: gSpecialVar_Result = ScriptGiveMon; include/constants/pokemon.h 193-195): the party had room, the PC took it, no room.
                // The party's room is no story state. `callstd 5` (MSGBOX_YESNO = 5, event.inc 60; Std_MsgboxYesNo, data/scripts/std_msgbox.inc 24-28: `yesnobox 20, 8`) leaves the player's answer.
                if at(15, "givemon") || (at(2, "callstd") && b[i - 1] == 5) {
                    return Made::Inside;
                }
                if at(3, "checkpartymove") {
                    return Made::Other("a party check (checkpartymove)");
                }
                if at(1, "getpartysize") {
                    return Made::Other("a party check (getpartysize)");
                }
                Made::Other("a result whose command is not read")
            };
            for i in 0..b.len() {
                if i + 11 <= b.len() && b[i] == cmp && (b[i + 5] == goto_if || b[i + 5] == call_if) {
                    out.push(Gate { flag: false, what: h(i + 1), value: h(i + 3), cond: b[i + 6], target: w(i + 7), lands: self.is_start(w(i + 7)), made: if h(i + 1) >= 0x8000 { made_before(i, h(i + 1)) } else { Made::NoResult } });
                }
                if i + 9 <= b.len() && b[i] == cf && (b[i + 3] == goto_if || b[i + 3] == call_if) {
                    out.push(Gate { flag: true, what: h(i + 1), value: 0, cond: b[i + 4], target: w(i + 5), lands: self.is_start(w(i + 5)), made: Made::NoResult });
                }
            }
            out
        }
        /// What reaching the branch behind a gate needs, when it needs a state: a flag that is set, a variable that has a value or at least one
        /// (the condition numbers are scripts.inc's: 1 equal, 2 greater, 4 greater or equal, 5 not equal to 0; any other gate needs no state: Free; a result variable, 0x8000 and up, is read by the command before it (`Made`): Free, an item the bag must hold, or Unread with the reason).
        fn need(g: &Gate) -> Want {
            if !g.lands {
                return Want::Unread("a gate whose jump does not land on a script of FireRed's");
            }
            if g.flag {
                return if g.cond == 1 { Want::State(Need::Flag(g.what)) } else { Want::Free };
            }
            if g.what >= 0x8000 {
                return match g.made {
                    Made::Inside | Made::NoResult => Want::Free,
                    Made::Item(item) => if (g.cond == 1 && g.value == 1) || (g.cond == 5 && g.value == 0) { Want::State(Need::Item(item)) } else { Want::Free },
                    Made::Other(why) => Want::Unread(why),
                };
            }
            match g.cond {
                1 if g.value != 0 => Want::State(Need::Var(g.what, g.value)),
                2 => Want::State(Need::VarFrom(g.what, g.value.saturating_add(1))),
                4 if g.value > 0 => Want::State(Need::VarFrom(g.what, g.value)),
                5 if g.value == 0 => Want::State(Need::VarFrom(g.what, 1)),
                _ => Want::Free,
            }
        }
        /// The scripts that set the state: every `setvar` of the value, or `setflag` of the flag, in FireRed's scripts.
        fn setters(&self, n: &Need) -> BTreeSet<u32> {
            let (setvar, setflag) = (self.op("setvar"), self.op("setflag"));
            let mut out = BTreeSet::new();
            for i in 0..self.b.len().saturating_sub(4) {
                let hit = match n {
                    // An item is given by additem, or by giveitem / finditem: setorcopyvar VAR_0x8000 item, setorcopyvar VAR_0x8001 count,
                    // callstd (STD_OBTAIN_ITEM 0 or STD_FIND_ITEM 1), the three commands those macros are.
                    Need::Item(x) => {
                        (self.b[i] == self.op("additem") && self.h(i + 1) == *x)
                            || (i + 12 <= self.b.len()
                                && self.b[i] == self.op("setorcopyvar")
                                && self.h(i + 1) == 0x8000
                                && self.h(i + 3) == *x
                                && self.b[i + 5] == self.op("setorcopyvar")
                                && self.h(i + 6) == 0x8001
                                && self.b[i + 10] == self.op("callstd")
                                && self.b[i + 11] <= 1)
                    }
                    Need::Flag(f) => self.b[i] == setflag && self.h(i + 1) == *f,
                    Need::Var(v, x) => self.b[i] == setvar && self.h(i + 1) == *v && self.h(i + 3) == *x,
                    Need::VarFrom(v, x) => self.b[i] == setvar && self.h(i + 1) == *v && self.h(i + 3) >= *x,
                };
                if hit {
                    out.insert(self.owner(i));
                }
            }
            out
        }
        /// The map-script rows (a variable, a value, the script at the address) that start the script.
        fn rows(&self, script: u32) -> Vec<(u16, u16)> {
            (0..self.b.len().saturating_sub(8)).filter(|i| self.w(i + 4) == script && self.h(*i) >= 0x4000).map(|i| (self.h(i), self.h(i + 2))).collect()
        }
    }

    /// Whether `need` is set before beat `n`, given the scripts every beat reaches: by an earlier beat's script, or by a script a map-script row
    /// starts once an earlier beat has set the row's variable.
    fn met(a: &Archive, need: &Need, n: usize, reached: &HashMap<usize, BTreeSet<u32>>, seen: &mut Vec<Need>) -> Met {
        if seen.contains(need) {
            return Met::NotChecked("a cycle of map-script rows");
        }
        let setters = a.setters(need);
        if setters.is_empty() {
            return Met::NotChecked("no script sets it");
        }
        seen.push(need.clone());
        let (mut later, mut unknown) = (None::<usize>, false);
        for s in &setters {
            let beats: Vec<usize> = reached.iter().filter(|(_, r)| r.contains(s)).map(|(j, _)| *j).collect();
            if let Some(j) = beats.iter().filter(|j| **j < n).min() {
                seen.pop();
                return Met::Earlier(*j);
            }
            if beats.contains(&n) {
                seen.pop();
                return Met::InThisBeat;
            }
            if let Some(j) = beats.iter().min() {
                later = Some(later.map_or(*j, |l| l.min(*j)));
                continue;
            }
            let rows = a.rows(*s);
            if rows.is_empty() {
                unknown = true;
            }
            for (var, value) in rows {
                if value == 0 {
                    // A row at 0 starts when the map is entered: which beat enters it is not read.
                    unknown = true;
                    continue;
                }
                match met(a, &Need::Var(var, value), n, reached, seen) {
                    Met::Earlier(j) => {
                        seen.pop();
                        return Met::Earlier(j);
                    }
                    Met::InThisBeat => {
                        seen.pop();
                        return Met::InThisBeat;
                    }
                    Met::OnlyLater(j) => later = Some(later.map_or(j, |l| l.min(j))),
                    Met::NotChecked(_) => unknown = true,
                }
            }
        }
        seen.pop();
        match (later, unknown) {
            (Some(j), false) => Met::OnlyLater(j),
            _ => Met::NotChecked("a setter that is no beat's script"),
        }
    }

    /// The beats that run a person's, a sign's or a ferry sailor's script: (the beat, its name, the map, the one who, the script address or why not).
    fn script_beats(a: &Archive, labels: &HashMap<String, u32>, world: &World) -> Vec<(usize, &'static str, String, String, Result<u32, String>)> {
        fn norm(s: &str) -> String {
            s.chars().filter(|c| *c != '_').flat_map(char::to_lowercase).collect()
        }
        let mut out = Vec::new();
        let mut here = "";
        // The game's own people: (map, id, what shows them), from own-scenes.json.
        let own_scenes: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("own-scenes.json")).expect("own-scenes.json cannot be read")).expect("own-scenes.json is not JSON");
        let own: Vec<(String, String, String)> = own_scenes["people"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                let when = p["when"].as_array().map(|w| w.iter().map(|c| c["flag"].as_str().map_or_else(|| format!("by {c}"), |f| format!("when {f} is {}", c["set"]))).collect::<Vec<_>>().join(", ")).unwrap_or_default();
                let game_clear = if when.contains("FLAG_SYS_GAME_CLEAR") { " (FLAG_SYS_GAME_CLEAR is set by the EnterHallOfFame special, field_screen.rs)" } else { "" };
                (p["map"].as_str().unwrap().to_string(), p["id"].as_str().unwrap().to_string(), format!("{when}{game_clear}"))
            })
            .collect();
        for (n, beat) in chain().into_iter().enumerate() {
            for act in beat.acts {
                let (map, who, signs_first) = match *act {
                    Act::Go(map, _) => {
                        here = map;
                        continue;
                    }
                    Act::Talk(map, who) | Act::Meet(map, who) => {
                        here = map;
                        (map, who, false)
                    }
                    Act::Read(map, who) => {
                        here = map;
                        (map, who, true)
                    }
                    Act::Unlock(_, _, map, _) => {
                        here = map;
                        continue;
                    }
                    Act::Ferry(map, who, _) => {
                        // The ferry takes the player off the map: a Take that follows names no map until a Go does.
                        here = "";
                        (map, who, false)
                    }
                    Act::Take(who) => (here, who, false),
                    _ => continue,
                };
                let found = world.maps.iter().find(|m| m.id == map).map(|m| {
                    let npcs = m.npcs.iter().map(|p| p.script.as_str());
                    let signs = m.signs.iter().map(|p| p.script.as_str());
                    fn pick<'x>(it: Vec<&'x str>, who: &str) -> BTreeSet<&'x str> {
                        it.into_iter().filter(|s| s.ends_with(who)).collect()
                    }
                    let (first, second) = if signs_first { (signs.collect::<Vec<_>>(), npcs.collect::<Vec<_>>()) } else { (npcs.collect(), signs.collect()) };
                    let one = pick(first, who);
                    if one.is_empty() { pick(second, who) } else { one }
                });
                let none_matched = found.as_ref().is_some_and(|s| s.is_empty());
                let script = match found {
                    None => Err(format!("{map} is no map")),
                    Some(s) if s.len() == 1 => {
                        let l = *s.iter().next().unwrap();
                        labels.get(l).copied().filter(|x| a.is_start(*x)).ok_or_else(|| format!("{l} is no script of FireRed's"))
                    }
                    Some(s) => Err(format!("{} scripts on {map} end with {who}", s.len())),
                };
                // A Take of a ball that is no object of the map (GIOVANNI's SILPH SCOPE comes from his own script) is judged through the person
                // the same beat talks to; a Take with nobody else in its beat stays listed.
                if matches!(act, Act::Take(_)) && none_matched && out.iter().any(|o: &(usize, &'static str, String, String, Result<u32, String>)| o.0 == n && o.4.is_ok()) {
                    continue;
                }
                let script = script.map_err(|why| match own.iter().find(|p| p.0 == map && norm(&p.1) == norm(who)) {
                    Some(p) => format!("{why}; {who} is the game's own person {} (own-scenes.json), shown {}, its script is read from own_scenes.rs, not FireRed's", p.1, p.2),
                    None => why,
                });
                out.push((n, beat.name, map.to_string(), who.to_string(), script));
            }
        }
        out
    }

    #[test]
    fn every_beat_that_needs_a_state_comes_after_the_beat_whose_script_sets_it() {
        let s = Scripts::source();
        let fr = &s.bytes[..s.firered_len];
        let mut starts: Vec<u32> = s.labels.values().copied().filter(|a| (*a as usize) < fr.len()).collect();
        starts.sort_unstable();
        starts.dedup();
        let op: HashMap<&str, u8> = s.handlers.iter().enumerate().filter_map(|(i, h)| h.strip_prefix("ScrCmd_").map(|n| (n, i as u8))).collect();
        let a = Archive { b: fr, starts, op };
        let world: World = serde_json::from_str(&std::fs::read_to_string(firered_native_prototype::game_data("world.json")).expect("world.json cannot be read")).expect("world.json is not JSON");
        let found = script_beats(&a, &s.labels, &world);
        let mut reached: HashMap<usize, BTreeSet<u32>> = HashMap::new();
        for (n, _, _, _, script) in &found {
            if let Ok(l) = script {
                reached.entry(*n).or_default().extend(a.reach(*l));
            }
        }
        // The result, one entry per beat that runs a script, in the chain's order: the committed file (story-order-result.json) is what the scripts
        // give now. A new "not checked" beat, a beat that falls out of order, or a change in what a beat needs shows as a difference, with the beat named.
        let names: Vec<&str> = chain().iter().map(|b| b.name).collect();
        let by = |j: usize| format!("set by the beat \"{}\"", names[j]);
        let mut result: Vec<serde_json::Value> = Vec::new();
        let mut out_of_order = Vec::new();
        for (n, name, map, who, script) in &found {
            let (verdict, why) = match script {
                Err(why) => ("not checked", why.clone()),
                Ok(l) => {
                    // The branches that do something, with what each needs.
                    let needs: Vec<Want> = a.gates(*l).iter().filter(|g| !g.lands || a.does_something(g.target)).map(Archive::need).collect();
                    if needs.is_empty() {
                        ("no gated branch", "no branch of the script that does something stands behind a gate".to_string())
                    } else {
                        let results: Vec<Result<Met, Want>> = needs.into_iter().map(|w| if let Want::State(nd) = w { Ok(met(&a, &nd, *n, &reached, &mut Vec::new())) } else { Err(w) }).collect();
                        // A branch whose need is met: set by an earlier beat's script, by this beat's own, or needing no state.
                        let met_by = |r: &Result<Met, Want>| match r {
                            Ok(Met::Earlier(j)) => Some(by(*j)),
                            Ok(Met::InThisBeat) => Some("set by this beat's own script".to_string()),
                            Err(Want::Free) => Some("a branch that does something needs no state".to_string()),
                            _ => None,
                        };
                        let met: Vec<String> = results.iter().filter_map(met_by).collect();
                        let rest: Vec<String> = results.iter().filter(|r| met_by(r).is_none()).map(|r| match r { Ok(Met::OnlyLater(j)) => format!("only the beat \"{}\" sets it", names[*j]), Ok(m) => m.says(), Err(Want::Unread(why)) => (*why).to_string(), Err(_) => "no state".to_string() }).collect();
                        if !met.is_empty() && rest.is_empty() {
                            ("in order", met.join("; "))
                        } else if !met.is_empty() {
                            // Some branch is met, but the script has others that are not: which branch the beat takes is not proven.
                            ("in order on a branch not proven taken", format!("{}, on a branch not proven taken; the other branches: {}", met.join("; "), rest.join("; ")))
                        } else if let (false, Some(j)) = (results.iter().any(|r| matches!(r, Err(Want::Unread(_)))), results.iter().filter_map(|r| if let Ok(Met::OnlyLater(j)) = r { Some(*j) } else { None }).min()) {
                            out_of_order.push(format!("{name} ({map}, {who}) needs a state that only the beat \"{}\" sets, and that beat comes later", names[j]));
                            ("out of order", format!("only the beat \"{}\" sets what it needs, and that beat comes later", names[j]))
                        } else {
                            let says: Vec<String> = results.iter().map(|r| match r { Ok(Met::OnlyLater(j)) => format!("only the beat \"{}\" sets it", names[*j]), Ok(m) => m.says(), Err(Want::Unread(why)) => (*why).to_string(), Err(_) => "no state".to_string() }).collect();
                            ("not checked", says.join("; "))
                        }
                    }
                }
            };
            result.push(serde_json::json!({ "beat": name, "map": map, "who": who, "result": verdict, "why": why }));
        }
        assert!(out_of_order.is_empty(), "beats out of order:
{}", out_of_order.join("
"));
        assert!(found.iter().any(|f| f.4.is_ok()), "no beat's script was found: the person lookup reads nothing");
        let now = serde_json::to_string_pretty(&result).unwrap();
        let path = std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("story-order-result.json");
        let committed = match std::fs::read_to_string(&path) {
            Ok(text) => text.replace("\r\n", "\n"),
            Err(e) => panic!("story-order-result.json cannot be read ({e}). Create it with exactly this:\n{now}"),
        };
        // The beats whose result is not the committed one, each named with both results, before the whole file is printed.
        let was: Vec<serde_json::Value> = serde_json::from_str(&committed).expect("story-order-result.json is not a JSON list");
        let mut changed = Vec::new();
        for (i, r) in result.iter().enumerate() {
            let old = was.get(i);
            if old != Some(r) {
                changed.push(format!("{} ({}): now {}, committed {}", r["beat"], r["map"], r["result"], old.map_or("nothing at this place".to_string(), |o| format!("{} for {} ({})", o["result"], o["beat"], o["map"]))));
            }
        }
        for w in was.iter().skip(result.len()) {
            changed.push(format!("{} ({}): committed, but no longer a beat of the chain", w["beat"], w["map"]));
        }
        assert!(
            committed.trim_end() == now.trim_end(),
            "story-order-result.json is not what FireRed's scripts give now; these beats differ:{nl}{list}{nl}Replace the file with exactly this:{nl}{now}{nl}",
            nl = "\n",
            list = changed.join("\n")
        );

    }

    /// A gate whose jump does not land on the start of a script is not dropped: it is a gate the reading cannot follow, so it reads as "unread" (its
    /// beat is "not checked", with the reason), while one that lands on a script is read as before.
    #[test]
    fn a_gate_whose_jump_lands_nowhere_is_unread_not_skipped() {
        let op: HashMap<&str, u8> = HashMap::from([("compare_var_to_value", 1), ("checkflag", 2), ("goto_if", 3), ("call_if", 4)]);
        // compare VAR 0x4000 to 1, goto_if equal (1) to `target`; two scripts start at 0 and at 20.
        let mut b = vec![1u8, 0x00, 0x40, 1, 0, 3, 1];
        b.extend_from_slice(&20u32.to_le_bytes());
        b.resize(20, 0);
        b.extend_from_slice(&[0; 8]);
        let a = Archive { b: &b, starts: vec![0, 20], op: op.clone() };
        let gates = a.gates(0);
        assert_eq!(gates.len(), 1, "the gate to a script start is found");
        assert!(gates[0].lands);
        assert!(matches!(Archive::need(&gates[0]), Want::State(Need::Var(0x4000, 1))), "a gate that lands is read: it needs VAR 0x4000 = 1");
        let mut b2 = b.clone();
        b2[7..11].copy_from_slice(&13u32.to_le_bytes());
        let a2 = Archive { b: &b2, starts: vec![0, 20], op };
        let gates = a2.gates(0);
        assert_eq!(gates.len(), 1, "a gate whose jump lands inside a script is still a gate, not dropped");
        assert!(!gates[0].lands);
        assert!(matches!(Archive::need(&gates[0]), Want::Unread(_)), "it is unread, so its beat is not checked");
    }

    fn ops() -> HashMap<&'static str, u8> {
        let names = ["compare_var_to_value", "checkflag", "goto_if", "call_if", "specialvar", "checkitem", "yesnobox", "multichoice", "multichoicedefault", "checkplayergender", "checkitemspace", "checkpartymove", "getpartysize", "setorcopyvar", "callstd", "additem", "setvar", "setflag", "goto", "call", "givemon"];
        names.iter().enumerate().map(|(i, n)| (*n, i as u8 + 1)).collect()
    }

    /// A chain of compares of VAR_RESULT after a multichoice (compare 0 / goto_if, compare 1 / goto_if): the second gate's result is the multichoice's, read
    /// back over the first pair of the chain, not "a result whose command is not read".
    #[test]
    fn a_gate_in_a_chain_of_compares_reads_the_command_that_made_the_result() {
        let op = ops();
        let (mc, cmp, gi) = (op["multichoice"], op["compare_var_to_value"], op["goto_if"]);
        let mut b = vec![mc, 0, 0, 0, 0];
        for val in [0u8, 1] {
            b.extend_from_slice(&[cmp, 0x0D, 0x80, val, 0, gi, 1, 40, 0, 0, 0]);
        }
        b.resize(60, 0);
        let a = Archive { b: &b, starts: vec![0, 40], op };
        let gates = a.gates(0);
        assert_eq!(gates.len(), 2);
        assert!(matches!(gates[0].made, Made::Inside), "the first gate follows the multichoice");
        assert!(matches!(gates[1].made, Made::Inside), "the second gate of the chain reads the same multichoice back over the first pair");
    }

    /// The result of `givemon` (the party had room, the PC took it, no room) and of `msgbox ..., MSGBOX_YESNO` (`callstd 5`, the player's answer) needs no
    /// story state; `callstd 4` (a plain message) leaves no answer and stays "a result whose command is not read".
    #[test]
    fn the_result_of_givemon_and_of_a_yes_no_box_needs_no_state() {
        let op = ops();
        let (gm, cs, cmp, gi) = (op["givemon"], op["callstd"], op["compare_var_to_value"], op["goto_if"]);
        let gate = |b: &mut Vec<u8>| b.extend_from_slice(&[cmp, 0x0D, 0x80, 0, 0, gi, 1, 40, 0, 0, 0]);
        let mut give = vec![gm];
        give.extend_from_slice(&[0x85, 0, 25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        gate(&mut give);
        give.resize(60, 0);
        let a = Archive { b: &give, starts: vec![0, 40], op: ops() };
        assert!(matches!(a.gates(0)[0].made, Made::Inside), "givemon's result is the party's room");
        let mut yes = vec![cs, 5];
        gate(&mut yes);
        yes.resize(60, 0);
        let a = Archive { b: &yes, starts: vec![0, 40], op: ops() };
        assert!(matches!(a.gates(0)[0].made, Made::Inside), "callstd 5 is the player's yes or no");
        let mut plain = vec![cs, 4];
        gate(&mut plain);
        plain.resize(60, 0);
        let a = Archive { b: &plain, starts: vec![0, 40], op };
        assert!(matches!(a.gates(0)[0].made, Made::Other("a result whose command is not read")), "callstd 4 leaves no answer");
    }

    /// An item given by an item ball or giveitem (setorcopyvar VAR_0x8000 item, setorcopyvar VAR_0x8001 count, callstd 0 or 1) is a setter of the item.
    #[test]
    fn an_item_given_by_an_item_ball_is_found_as_the_setter_of_the_item() {
        let op = ops();
        let (sv, cs) = (op["setorcopyvar"], op["callstd"]);
        let mut b = vec![0u8; 5];
        b.extend_from_slice(&[sv, 0, 0x80, 34, 0, sv, 1, 0x80, 1, 0, cs, 1, 2]);
        let at = b.len();
        b.extend_from_slice(&[sv, 0, 0x80, 35, 0, sv, 1, 0x80, 1, 0, cs, 1, 2]);
        b.resize(60, 0);
        let a = Archive { b: &b, starts: vec![0, at as u32 - 1, 40], op };
        assert!(!a.setters(&Need::Item(34)).is_empty(), "the item ball of item 34 sets it");
        assert!(a.setters(&Need::Item(36)).is_empty(), "no script gives item 36");
    }
}
