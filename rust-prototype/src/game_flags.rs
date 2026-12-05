//! The game's own event flags (D-297): one list in game-flags.json, each row a name, a number among FireRed's unused
//! ones, its meaning and the design that asked for it. A flag of the game's own is read here by name, never written
//! as a number elsewhere.
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Debug, Deserialize)]
pub struct Flag {
    pub name: String,
    pub number: String,
    /// FireRed's name for the number (flags.h), which says it is unused.
    pub firered: String,
    pub meaning: String,
    pub design: String,
}
impl Flag {
    pub fn id(&self) -> u16 {
        u16::from_str_radix(self.number.trim_start_matches("0x"), 16).expect("a flag number in hex")
    }
}
#[derive(Deserialize)]
struct File {
    flags: Vec<Flag>,
}

pub fn all() -> &'static [Flag] {
    static FLAGS: OnceLock<Vec<Flag>> = OnceLock::new();
    FLAGS.get_or_init(|| serde_json::from_str::<File>(include_str!("../game-flags.json")).expect("game-flags.json").flags)
}

/// The number of the game's own flag `name`.
pub fn id(name: &str) -> u16 {
    all().iter().find(|f| f.name == name).unwrap_or_else(|| panic!("{name} is not in game-flags.json")).id()
}

/// Oak's aide on Route 15 handed the LUCKY EGG in place of the EXP. SHARE (ES-5).
pub const LUCKY_EGG_FROM_OAKS_AIDE: &str = "FLAG_GAME_LUCKY_EGG_FROM_OAKS_AIDE";
/// Oak's aide on Route 11 gave the JUDGE (JE-2): set when his line after the ITEMFINDER's is said under Modern.
pub const JUDGE_FROM_OAKS_AIDE: &str = "FLAG_GAME_JUDGE_FROM_OAKS_AIDE";

#[cfg(test)]
mod tests {
    use super::*;

    /// No number twice; each is FireRed's unused one by name (FLAG_UNUSED_0x... or FLAG_0x...) and outside the temporary
    /// flags (0x00-0x1F, cleared on every map); and FireRed's scripts and source data never set, clear or check it: no
    /// setflag (0x29), clearflag (0x2A) or checkflag (0x2B) with it in the script archive, and no map object hidden by it.
    #[test]
    fn the_games_own_flags_are_unused_by_firered_and_listed_once() {
        let flags = all();
        assert!(!flags.is_empty());
        let mut ids: Vec<u16> = flags.iter().map(Flag::id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), flags.len(), "a number listed twice");
        for f in flags {
            let n = f.id();
            assert!(f.firered == format!("FLAG_UNUSED_0x{n:03X}") || f.firered == format!("FLAG_0x{n:03X}"), "{}: FireRed's name for {}", f.name, f.number);
            assert!(f.id() >= 0x20, "{}: a temporary flag", f.name);
            assert!(!f.meaning.is_empty() && !f.design.is_empty(), "{}", f.name);
        }
        let scripts = crate::field::Data::source();
        // FireRed's own bytes only: the game's own scenes' scripts follow them and set these flags on purpose.
        let b = &scripts.bytes[..scripts.firered_len];
        // Strict: any 0x29-0x2B byte followed by a listed number counts, command or not (a false hit is resolved by
        // choosing another number).
        for w in b.windows(3) {
            let n = u16::from_le_bytes([w[1], w[2]]);
            assert!(!(matches!(w[0], 0x29..=0x2B) && ids.contains(&n)), "FireRed's scripts set, clear or check {n:#x}");
        }
        let actors = crate::actors::Data::source();
        for (map, m) in &actors.maps {
            for o in &m.objects {
                assert!(!ids.contains(&o.flag), "{map}: object {} is hidden by {:#x}", o.local_id, o.flag);
            }
        }
        assert_eq!(id(LUCKY_EGG_FROM_OAKS_AIDE), 0x4A7);
    }

}
