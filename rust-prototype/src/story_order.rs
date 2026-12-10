//! The order of the story's beats, checked against FireRed's own compiled scripts (not a list): a beat that talks to a person, reads a sign or
//! takes the ferry runs that person's script; a script is a few gates (`compare var, value` or `checkflag`, then `goto_if`) in front of
//! branches, and a branch that does something (sets a flag or a scene variable, gives or takes an item or a Pokemon) is only reached when its
//! gate holds. Such a branch needs a state some other script sets: that setter has to be a script of a beat that comes EARLIER in the chain
//! (`story_smoke::chain`), or one that a map-script row starts once an earlier beat has set that row's variable. A beat none of whose branches can
//! be reached by then, with a branch whose only setters stand in later beats and no gate on a bag or party check (whose intent is not read), is out of order (the Sevii half had the METEORITE hand-over before
//! the rescue that enables it). What the check does not read is listed by the test as not checked, never assumed fine: a person or sign that is not
//! found on the map, a setter that is no beat's script (a trainer, a map script, the engine), a flag no script sets, and what the scripts ask
//! of the bag and the party (`checkitem`, `checkpartymove`: the result variables 0x8000 and up are not a state).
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
    }

    /// What a branch needs: a flag set, a variable equal to a value, or a variable at least a value.
    enum Want {
        Free,
        Unread,
        State(Need),
    }

    #[derive(Clone, PartialEq, Eq, Debug)]
    enum Need {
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
            for i in 0..b.len() {
                if i + 11 <= b.len() && b[i] == cmp && (b[i + 5] == goto_if || b[i + 5] == call_if) && self.is_start(w(i + 7)) {
                    out.push(Gate { flag: false, what: h(i + 1), value: h(i + 3), cond: b[i + 6], target: w(i + 7) });
                }
                if i + 9 <= b.len() && b[i] == cf && (b[i + 3] == goto_if || b[i + 3] == call_if) && self.is_start(w(i + 5)) {
                    out.push(Gate { flag: true, what: h(i + 1), value: 0, cond: b[i + 4], target: w(i + 5) });
                }
            }
            out
        }
        /// What reaching the branch behind a gate needs, when it needs a state: a flag that is set, a variable that has a value or at least one
        /// (the condition numbers are scripts.inc's: 1 equal, 2 greater, 4 greater or equal, 5 not equal to 0; any other gate needs no state: Free; a result variable, 0x8000 and up, is no state to read: Unread).
        fn need(g: &Gate) -> Want {
            if g.flag {
                return if g.cond == 1 { Want::State(Need::Flag(g.what)) } else { Want::Free };
            }
            if g.what >= 0x8000 {
                return Want::Unread;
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
        let mut out = Vec::new();
        let mut here = "";
        for (n, beat) in chain().into_iter().enumerate() {
            for act in beat.acts {
                let (map, who, signs_first) = match *act {
                    Act::Go(map, _) => {
                        here = map;
                        continue;
                    }
                    Act::Talk(map, who) | Act::Meet(map, who) => (map, who, false),
                    Act::Read(map, who) => (map, who, true),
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
                let script = match found {
                    None => Err(format!("{map} is no map")),
                    Some(s) if s.len() == 1 => {
                        let l = *s.iter().next().unwrap();
                        labels.get(l).copied().filter(|x| a.is_start(*x)).ok_or_else(|| format!("{l} is no script of FireRed's"))
                    }
                    Some(s) => Err(format!("{} scripts on {map} end with {who}", s.len())),
                };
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
        let world: World = serde_json::from_str(&std::fs::read_to_string(firered_native_prototype::game_data("world.json")).unwrap()).unwrap();
        let found = script_beats(&a, &s.labels, &world);
        let mut reached: HashMap<usize, BTreeSet<u32>> = HashMap::new();
        for (n, _, _, _, script) in &found {
            if let Ok(l) = script {
                reached.entry(*n).or_default().extend(a.reach(*l));
            }
        }
        let (mut checked, mut free, mut out_of_order, mut not_checked) = (0, 0, Vec::new(), Vec::new());
        for (n, name, map, who, script) in &found {
            let l = match script {
                Ok(l) => *l,
                Err(why) => {
                    not_checked.push(format!("{name} ({map}, {who}): {why}"));
                    continue;
                }
            };
            // The branches that do something, with what each needs (None: it needs no state, a flag not set or a variable at 0).
            let needs: Vec<Want> = a.gates(l).iter().filter(|g| a.does_something(g.target)).map(Archive::need).collect();
            if needs.is_empty() {
                free += 1;
                continue;
            }
            let results: Vec<Result<Met, Want>> = needs.into_iter().map(|w| if let Want::State(nd) = w { Ok(met(&a, &nd, *n, &reached, &mut Vec::new())) } else { Err(w) }).collect();
            if results.iter().any(|r| matches!(r, Err(Want::Free) | Ok(Met::Earlier(_)) | Ok(Met::InThisBeat))) {
                checked += 1;
            } else if let (false, Some(j)) = (results.iter().any(|r| matches!(r, Err(Want::Unread))), results.iter().filter_map(|r| if let Ok(Met::OnlyLater(j)) = r { Some(*j) } else { None }).min()) {
                out_of_order.push(format!("{name} ({map}, {who}) needs a state that only beat {j}'s script sets, and that beat comes later"));
            } else {
                not_checked.push(format!("{name} ({map}, {who}): {:?}", results.iter().map(|r| match r { Ok(m) => m.says(), Err(_) => "a gate on a result variable (bag or party), not read".to_string() }).collect::<Vec<_>>()));
            }
        }
        println!("story order: {} beats run a script; {checked} reach a branch that an earlier beat enables or that needs no state, {free} have no gated branch, {} out of order, {} not checked", found.len(), out_of_order.len(), not_checked.len());
        for l in &not_checked {
            println!("not checked: {l}");
        }
        assert!(out_of_order.is_empty(), "beats out of order:\n{}", out_of_order.join("\n"));
        assert!(found.iter().any(|f| f.4.is_ok()), "no beat's script was found: the person lookup reads nothing");
    }
}
