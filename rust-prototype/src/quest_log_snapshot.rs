//! The quest log's scene snapshot of the story (slice 6a): what pret's `SetGameStateAtScene` copies at a scene's start (`CpuCopy16` of every flag byte and every
//! var into the scene) and what playback puts back into its throwaway state before the first action (`QL_CopySaveState`). A save here is JSON, so the snapshot
//! keeps only what is set: the ids of the flags that are on and the vars that are not 0, both sorted. Restoring clears everything else, exactly as a whole copy does.
//! The game keeps its story in two places, FireRed's numbered events (flags and vars) and the named flags the scripts here set, so a snapshot keeps both.
//! Nothing here reads or writes the live game: `Store` is what the game gives it.
use serde::{Deserialize, Serialize};

/// The flags that are on and the vars that are not 0 when a scene began, each sorted by id with no id twice.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub flags: Vec<u16>,
    pub vars: Vec<(u16, u16)>,
    /// The named flags that are on, sorted.
    pub named: Vec<String>,
}

/// The flags and vars of a game, as far as a snapshot needs them.
pub trait Store {
    /// The id of every flag that is on.
    fn flags_on(&self) -> Vec<u16>;
    /// Every var that is not 0, as (id, value).
    fn vars_set(&self) -> Vec<(u16, u16)>;
    fn set_flag(&mut self, id: u16, on: bool);
    fn set_var(&mut self, id: u16, value: u16);
    /// The named flags that are on.
    fn named_on(&self) -> Vec<String>;
    fn set_named(&mut self, name: &str, on: bool);
}

impl Snapshot {
    /// SetGameStateAtScene: the store's flags and vars now.
    pub fn take(store: &dyn Store) -> Snapshot {
        let mut flags = store.flags_on();
        flags.sort_unstable();
        flags.dedup();
        let mut vars: Vec<(u16, u16)> = store.vars_set().into_iter().filter(|&(_, v)| v != 0).collect();
        vars.sort_unstable_by_key(|&(id, _)| id);
        vars.dedup_by_key(|&mut (id, _)| id);
        let mut named = store.named_on();
        named.sort();
        named.dedup();
        Snapshot { flags, vars, named }
    }

    /// Nothing kept (a scene recorded before snapshots, or on a game with nothing set): a save then writes nothing of it.
    pub fn is_empty(&self) -> bool {
        self.flags.is_empty() && self.vars.is_empty() && self.named.is_empty()
    }

    /// QL_CopySaveState's flags and vars: the store ends exactly as the snapshot says, every flag it names on, every var it names at its value, all others off and 0.
    pub fn restore(&self, store: &mut dyn Store) {
        for id in store.flags_on() {
            if self.flags.binary_search(&id).is_err() {
                store.set_flag(id, false);
            }
        }
        for (id, _) in store.vars_set() {
            if self.vars.binary_search_by_key(&id, |&(i, _)| i).is_err() {
                store.set_var(id, 0);
            }
        }
        for name in store.named_on() {
            if self.named.binary_search(&name).is_err() {
                store.set_named(&name, false);
            }
        }
        for name in &self.named {
            store.set_named(name, true);
        }
        for &id in &self.flags {
            store.set_flag(id, true);
        }
        for &(id, value) in &self.vars {
            store.set_var(id, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    #[derive(Default)]
    struct Game {
        flags: BTreeSet<u16>,
        vars: BTreeMap<u16, u16>,
        named: BTreeSet<String>,
    }

    impl Store for Game {
        fn flags_on(&self) -> Vec<u16> {
            self.flags.iter().copied().collect()
        }
        fn vars_set(&self) -> Vec<(u16, u16)> {
            self.vars.iter().map(|(&i, &v)| (i, v)).filter(|&(_, v)| v != 0).collect()
        }
        fn set_flag(&mut self, id: u16, on: bool) {
            if on {
                self.flags.insert(id);
            } else {
                self.flags.remove(&id);
            }
        }
        fn set_var(&mut self, id: u16, value: u16) {
            self.vars.insert(id, value);
        }
        fn named_on(&self) -> Vec<String> {
            self.named.iter().cloned().collect()
        }
        fn set_named(&mut self, name: &str, on: bool) {
            if on {
                self.named.insert(name.to_string());
            } else {
                self.named.remove(name);
            }
        }
    }

    #[test]
    fn a_snapshot_keeps_only_what_is_set_in_order() {
        let mut g = Game::default();
        g.flags.extend([0x820, 0x20, 0x400]);
        g.vars.extend([(0x4050, 3), (0x4001, 0), (0x4000, 9)]);
        let s = Snapshot::take(&g);
        assert_eq!(s.flags, vec![0x20, 0x400, 0x820]);
        assert_eq!(s.vars, vec![(0x4000, 9), (0x4050, 3)], "a var at 0 is the same as a var never set");
        g.named.extend(["b".to_string(), "a".to_string()]);
        assert_eq!(Snapshot::take(&g).named, ["a", "b"]);
        assert!(!s.is_empty());
        assert!(Snapshot::take(&Game::default()).is_empty());
    }

    #[test]
    fn restoring_makes_the_game_exactly_what_it_was_not_what_it_has_become() {
        let mut g = Game::default();
        g.flags.extend([1, 2]);
        g.vars.insert(10, 5);
        g.named.insert("met_oak".to_string());
        let then = Snapshot::take(&g);
        g.flags.remove(&1);
        g.flags.insert(7);
        g.vars.insert(10, 6);
        g.vars.insert(11, 1);
        g.named.remove("met_oak");
        g.named.insert("got_parcel".to_string());
        then.restore(&mut g);
        assert_eq!(g.named_on(), ["met_oak"], "the named flag turned off is on again, the one turned on is off");
        assert_eq!(g.flags_on(), vec![1, 2], "the flag turned off is on again, the one turned on is off");
        assert_eq!(g.vars_set(), vec![(10, 5)], "the var changed is back, the var begun is 0");
    }

    #[test]
    fn a_snapshot_survives_a_save_and_an_empty_one_is_all_that_an_old_scene_has() {
        let mut g = Game::default();
        g.flags.insert(0x264);
        g.vars.insert(0x4010, 2);
        let s = Snapshot::take(&g);
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Snapshot>(&json).unwrap(), s);
        assert_eq!(serde_json::from_str::<Snapshot>("{}").unwrap(), Snapshot::default(), "a scene saved before snapshots reads as none");
    }
}
