//! PX-16 (design POKEDEX-every-kind-in-one-game.md): which of the 386 kinds a player can reach, computed from the game's own data:
//! the wild tables, the scripts' gifts and fixed battles (encounters.json), the in-game trades, the starters and roamers, the own
//! scenes' gifts, evolutions and the Day Care. Reachable means by some playthrough (a one-time choice counts for every choice).
//! tools/reach_report.py computes the same from the decomposition and writes tools/reach-allow.json; the test below holds the game's
//! own data to it.
use std::collections::BTreeSet;

use crate::core::Data;
use crate::encounter;

/// The three starters of OAK's lab and the roamers the SAPPHIRE's scene starts (InitRoamer picks one by the starter).
const FIXED: [&str; 6] = ["BULBASAUR", "CHARMANDER", "SQUIRTLE", "RAIKOU", "ENTEI", "SUICUNE"];
/// Beauty: no contest in the game, under either preset.
const NEVER_HERE: [&str; 1] = ["EVO_BEAUTY"];
/// Friendship by day or night: FireRed has no clock (pokemon.c 5061), so under FireRed original they are never here; Modern's evolution
/// reads the game's clock (`Rules::evo_world`: `daynight::rules_hour` always gives Modern an hour, even under ALWAYS DAY, which then follows
/// the PC's clock) and the National POKeDEX gate (`item_use::evolution_gated`) is the one the player opens in play, as for every kind past 151.
const CLOCK_ONLY: [&str; 2] = ["EVO_FRIENDSHIP_DAY", "EVO_FRIENDSHIP_NIGHT"];
const TRADE: [&str; 2] = ["EVO_TRADE", "EVO_TRADE_ITEM"];

/// The kinds of the 386: numbers 1 to 251 and 277 to 411 (252 to 276 are the unused OLD UNOWN).
fn kinds(data: &Data) -> BTreeSet<u16> {
    data.ids.iter().filter(|(k, v)| k.starts_with("SPECIES_") && ((1..=251).contains(*v) || (277..=411).contains(*v))).map(|(_, v)| *v).collect()
}

fn id(data: &Data, name: &str) -> u16 {
    data.ids[&format!("SPECIES_{name}")]
}

/// A wild table's species name (Nidoran_F, Mr. Mime) as the decomp spells it (NIDORAN_F, MR_MIME).
fn from_table(data: &Data, name: &str) -> Option<u16> {
    let key: String = name.to_uppercase().replace(' ', "_").replace(['.', '\''], "");
    data.ids.get(&format!("SPECIES_{key}")).copied()
}

/// The kinds the own scenes give by `givemon` or meet in a fixed battle by `seteventmon` (own-scenes.json: the starters, the fossils, the nine
/// legends of the later games).
fn own_gifts(data: &Data) -> BTreeSet<u16> {
    let file: serde_json::Value = serde_json::from_str(include_str!("../own-scenes.json")).expect("own-scenes.json");
    let mut out = BTreeSet::new();
    for script in file["scripts"].as_array().into_iter().flatten() {
        for line in script["commands"].as_array().into_iter().flatten().filter_map(|l| l.as_str()) {
            let name = line.strip_prefix("givemon SPECIES_").or_else(|| line.strip_prefix("seteventmon SPECIES_"));
            if let Some(v) = name.and_then(|n| data.ids.get(&format!("SPECIES_{}", n.split([',', ' ']).next().unwrap_or("")))) {
                out.insert(*v);
            }
        }
    }
    out
}

/// The kinds Modern adds on the map: the Johto and Hoenn visitors of visitors.rs and the roaming pair of the later games (roamer::LATI_ORDER).
fn modern_places(data: &Data) -> BTreeSet<u16> {
    let visitors = crate::visitors::HOENN.iter().chain(crate::visitors::JOHTO).flat_map(|p| p.kinds.iter().map(|k| k.species));
    visitors.chain(crate::roamer::LATI_ORDER).filter_map(|n| data.ids.get(&format!("SPECIES_{n}")).copied()).collect()
}

/// The kinds a player can reach: `modern` adds the LINKING CORD's trade evolutions and the own scenes' gifts.
pub fn reachable(data: &Data, wild: &encounter::Data, modern: bool) -> BTreeSet<u16> {
    let all = kinds(data);
    let mut got: BTreeSet<u16> = BTreeSet::new();
    for table in wild.encounters.values() {
        // PX-9: under Modern the ALTERING CAVE holds each of its nine tables in turn; FireRed's holds the first.
        let mut tables = vec![table];
        if modern {
            tables.extend(table.variants.iter().flat_map(|v| v.tables.iter()));
        }
        for table in tables {
            let slots = [&table.land, &table.water, &table.rock_smash].into_iter().flatten().flat_map(|g| g.slots.iter());
            let fishing = table.fishing.iter().flat_map(|g| g.slots.iter());
            // PX-1: Modern takes both versions' Pokemon, so a slot's LeafGreen kind is reached too; FireRed original has FireRed's alone.
            got.extend(slots.chain(fishing).flat_map(|s| s.kinds(modern)).filter_map(|name| from_table(data, name)));
        }
    }
    // FireRed's own cartridge reaches LUGIA, HO-OH and DEOXYS only by event tickets nobody can get: a kind only an event battle gives is Modern's.
    got.extend(wild.script_gives.iter().filter(|(_, how)| modern || how.iter().any(|h| h != "seteventmon")).filter_map(|(k, _)| data.ids.get(k).copied()));

    // A trade gives a kind the player does not have only when it asks for another: the Alolan traders (forms.rs) ask for the Kanto form of
    // the kind they give the Alolan form of, so they reach nothing (FireRed's own nine trades, ingame_trades.h, are the sources).
    got.extend(data.in_game_trades.iter().filter(|t| t.species != t.requested_species).map(|t| t.species));
    got.extend(FIXED.iter().map(|n| id(data, n)));
    if modern {
        got.extend(own_gifts(data));
        got.extend(modern_places(data));
    }
    got.retain(|k| all.contains(k));
    // The first stage a kind comes from, by evolution.h.
    let mut root_of = std::collections::HashMap::new();
    for (&from, kind) in &data.species {
        for (_, _, to) in &kind.evolutions {
            root_of.entry(*to).or_insert(from);
        }
    }
    let (nidoran_f, nidoran_m, illumise, volbeat) = (id(data, "NIDORAN_F"), id(data, "NIDORAN_M"), id(data, "ILLUMISE"), id(data, "VOLBEAT"));
    let ditto = id(data, "DITTO");
    loop {
        let before = got.len();
        let snapshot: Vec<u16> = got.iter().copied().collect();
        for sid in snapshot {
            let Some(kind) = data.species.get(&sid) else { continue };
            for (method, param, to) in &kind.evolutions {
                // MILOTIC comes by the PRISM SCALE's EVO_ITEM row (added_items.rs), Modern only; EVO_BEAUTY's own row stays unreachable.
                let scale = method == "EVO_ITEM" && !modern && data.ids.get(crate::added_items::PRISM_SCALE) == Some(param);
                if NEVER_HERE.contains(&method.as_str()) || (CLOCK_ONLY.contains(&method.as_str()) && !modern) || (TRADE.contains(&method.as_str()) && !modern) || scale {
                    continue;
                }
                if all.contains(to) {
                    got.insert(*to);
                }
            }
            // The Day Care: a parent that can breed (not UNDISCOVERED) gives the first stage of its line.
            let groups = kind.fields.get("eggGroups").map(String::as_str).unwrap_or("");
            let undiscovered = groups.contains("UNDISCOVERED") || groups.trim_matches(|c| c == '{' || c == '}').split(',').any(|t| t.trim() == "15");
            if groups.is_empty() || undiscovered || sid == ditto {
                continue;
            }
            let mut egg = sid;
            for _ in 0..5 {
                if let Some(root) = root_of.get(&egg) {
                    egg = *root;
                }
            }
            got.insert(egg);
            if egg == nidoran_f {
                got.insert(nidoran_m);
            }
            if egg == illumise {
                got.insert(volbeat);
            }
        }
        got.retain(|k| all.contains(k));
        if got.len() == before {
            return got;
        }
    }
}

/// The kinds none of the sources reach, by internal species number.
pub fn unreachable(data: &Data, wild: &encounter::Data, modern: bool) -> Vec<u16> {
    let got = reachable(data, wild, modern);
    kinds(data).into_iter().filter(|k| !got.contains(k)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(data: &Data, list: &[u16]) -> String {
        let by: std::collections::HashMap<u16, &str> = data.ids.iter().filter_map(|(k, v)| k.strip_prefix("SPECIES_").map(|n| (*v, n))).collect();
        list.iter().map(|k| by.get(k).copied().unwrap_or("?")).collect::<Vec<_>>().join(" ")
    }

    /// PX-16: under FireRed original the unreachable set is exactly FireRed's own (tools/reach-allow.json, from the decomposition);
    /// under Modern the kinds missing today are inside the allow-list, which shrinks as a release lands a source (and a kind the game
    /// reaches that the list still holds is a stale row to delete). Both lists print with `--nocapture`.
    #[test]
    fn every_kind_reach_by_preset() {
        let data = Data::source();
        let wild = encounter::Data::source();
        let allow: serde_json::Value = serde_json::from_str(include_str!("../tools/reach-allow.json")).expect("tools/reach-allow.json");
        let list = |key: &str| -> Vec<u16> { allow[key].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u16).collect() };
        let (firered, modern) = (unreachable(&data, &wild, false), unreachable(&data, &wild, true));
        println!("FireRed original: {} of 386 kinds unreachable: {}", firered.len(), names(&data, &firered));
        println!("Modern: {} of 386 kinds unreachable: {}", modern.len(), names(&data, &modern));
        assert_eq!(firered, list("firered"), "FireRed original must equal FireRed's own set");
        let allowed = list("modern");
        let missing: Vec<u16> = modern.iter().copied().filter(|k| !allowed.contains(k)).collect();
        assert!(missing.is_empty(), "kinds Modern cannot reach that the allow-list does not hold: {}", names(&data, &missing));
        let stale: Vec<u16> = allowed.iter().copied().filter(|k| !modern.contains(k)).collect();
        assert!(stale.is_empty(), "kinds Modern now reaches: delete them from tools/reach-allow.json: {}", names(&data, &stale));
        assert!(modern.iter().all(|k| firered.contains(k)), "Modern reaches everything FireRed does");
    }

    /// TD-12, TD-13: ESPEON and UMBREON are Modern's, by EEVEE's friendship on the game's clock (core.rs `evolution_target_in`); FireRed original
    /// has no clock (pokemon.c 5061), so the census keeps them unreachable there. The rule is asked at a day hour and a night hour, with the
    /// National POKeDEX on and off and with no hour (FireRed original's ALWAYS DAY), over the real species data.
    #[test]
    fn espeon_and_umbreon_come_by_the_clock_under_modern_only() {
        use crate::core::{EvoWorld, OtId, Pokemon, Rng};
        let data = Data::source();
        let wild = encounter::Data::source();
        let (espeon, umbreon) = (id(&data, "ESPEON"), id(&data, "UMBREON"));
        let firered = unreachable(&data, &wild, false);
        let modern = unreachable(&data, &wild, true);
        assert!(firered.contains(&espeon) && firered.contains(&umbreon), "FireRed original has no clock: {}", names(&data, &firered));
        assert!(!modern.contains(&espeon) && !modern.contains(&umbreon), "Modern's clock reaches both: {}", names(&data, &modern));
        let mut rng = Rng { state: 3, calls: 0 };
        let mut eevee = Pokemon::create(&data, &mut rng, id(&data, "EEVEE"), 20, 31, Some(0), OtId::Player, 1).unwrap();
        eevee.friendship = 220;
        let at = |national: bool, hour: Option<f32>| data.evolution_target_in(&eevee, EvoWorld { national, hour });
        assert_eq!(at(true, Some(12.0)), Some(espeon), "friendship 220 at noon");
        assert_eq!(at(true, Some(0.0)), Some(umbreon), "friendship 220 at midnight");
        assert_eq!(at(false, Some(12.0)), None, "not before the National POKeDEX (D-149)");
        assert_eq!(at(true, None), None, "no hour, no time-of-day evolution");
    }
}
