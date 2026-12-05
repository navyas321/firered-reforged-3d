//! Mega Evolution part 2 (0.17.0): which trainers' teams hold a Mega Stone and how a team is made to hold one
//! (MEGA-evolution.md section 9: MG-13a to MG-13f; D-292 as changed by D-521 and D-533).
//!
//! THE RULE, in one function (`apply`): a team that has a Pokemon of the Mega kind gives it the stone; a team that has none has its
//! CLOSEST Pokemon REPLACED by one of the Mega kind, at the same level; a Pokemon is never added, so no team grows (the owner,
//! D-521 and D-533: "when a team has no Mega kind, REPLACE its closest Pokemon, never add one"). "Closest" is the Pokemon that shares
//! the most types with the Mega Evolution; of those the one of the highest level, and of those the last in the team (the one FireRed
//! keeps for the end: MG-13d's own order). The replacing Pokemon is the kind's own, with the moves FireRed gives its kind at that
//! level (the same path every trainer without set moves takes).
//!
//! Who: `TEAMS`, one table. A row is a trainer of FireRed's own data and the Mega Evolution its team gets. A trainer is in the table
//! only while its place is in the game's story; the Leaders and bosses of the later stretches are added with their stretch. The
//! rule holds under MODERN only: with the Mega Evolution row off, or in FireRed original, every team is FireRed's own (MG-13f). And
//! from MG-13b on, an opponent Mega Evolves only when the player holds the KEY STONE; the one exception is the first one the
//! player ever sees, GIOVANNI's KANGASKHAN in the Rocket Hideout (MG-13a), which comes before the player has a Key Stone.
use crate::core::{Data, Trainer};
use crate::mega::{form_named, Form};

/// One trainer's Mega Evolution.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// FireRed's trainer number (include/constants/opponents.h).
    pub trainer: u16,
    /// The Mega Evolution's key (mega::KEYS).
    pub form: &'static str,
    /// Whether the player needs the KEY STONE for the opponent to Mega Evolve (MG-13b). False for the first one (MG-13a).
    pub needs_key_stone: bool,
}

/// The trainers whose teams hold a stone (opponents.h: 348 and 349 the Rocket Hideout's and Silph Co.'s GIOVANNI, 350 the Viridian
/// Gym's, 417 ERIKA, 418 KOGA). Their teams in FireRed's own data (core.json): GIOVANNI 348 ONIX 25, RHYHORN 24, KANGASKHAN 29;
/// 349 NIDORINO 37, KANGASKHAN 35, RHYHORN 37, NIDOQUEEN 41; 350 RHYHORN 45, DUGTRIO 42, NIDOQUEEN 44, NIDOKING 45, RHYHORN 50;
/// ERIKA VICTREEBEL 29, TANGELA 24, VILEPLUME 29; KOGA KOFFING 37, MUK 39, KOFFING 37, WEEZING 43.
/// 0.19.0 (stretch 7): 419 BLAINE GROWLITHE 42, PONYTA 40, RAPIDASH 42, ARCANINE 47 (no CHARIZARD: his ARCANINE, the last of the highest
/// level, is replaced by CHARIZARD with the Y stone, D-289); 420 SABRINA KADABRA 38, MR. MIME 37, VENOMOTH 38, ALAKAZAM 43; 432 to 434 the
/// rival in Silph Co.: PIDGEOT 37, a Pokemon of 38, 35, 35 (ALAKAZAM in each) and his first partner fully grown at 40 (BLASTOISE, VENUSAUR,
/// CHARIZARD): MG-13d gives the stone to the highest level of the Mega kinds, so the partner holds it; the Charmander rival's is the X stone
/// (the Y stone is BLAINE's, D-289).
/// 0.21.0 (stretch 8, opponents.h 410 to 413 and 438 to 440): the Elite Four and the Champion, from MEGA-evolution.md section 9 and D-292:
/// 410 LORELEI DEWGONG 52, CLOYSTER 51, SLOWBRO 52, JYNX 54, LAPRAS 54 (her own SLOWBRO holds the stone); 411 BRUNO ONIX 51, HITMONCHAN 53,
/// HITMONLEE 53, ONIX 54, MACHAMP 56 (no PINSIR: no Pokemon of his shares a type with it, so his MACHAMP, the highest, the last, is replaced,
/// the owner's "give bruno mega pinsir"); 412 AGATHA GENGAR 54, GOLBAT 54, HAUNTER 53, ARBOK 56, GENGAR 58 (her last GENGAR); 438 to 440 the
/// Champion PIDGEOT 59, ALAKAZAM 57, RHYDON 59 and three more by his first partner (SQUIRTLE: ARCANINE, EXEGGUTOR, BLASTOISE 63; BULBASAUR:
/// GYARADOS, ARCANINE, VENUSAUR 63; CHARMANDER: EXEGGUTOR, GYARADOS, CHARIZARD 63): his first partner's last form. LANCE (413) is not in
/// this table: his form is drawn anew for each battle (`LANCE`, league::lance_draw).
/// 0.17.x (ROAD 0.24.0, "one Mega each, the first team's"): the League's SECOND teams (opponents.h 735 to 741: the rematch of the Elite Four and
/// the Champion, fought once FLAG_SYS_CAN_LINK_WITH_RS is set after the SAPPHIRE's delivery) hold the Mega Evolution their trainer's first team
/// holds, by the same rule (`apply`): 735 LORELEI's SLOWBRO (her LAPRAS, the last of the highest level that shares a type, is replaced at 66), 736
/// BRUNO's PINSIR (his last MACHAMP, 68, is replaced: no Pokemon of his shares a type with it), 737 AGATHA's GENGAR (her own, the 70), 738 LANCE's
/// draw of three (`LANCE`, the same draw and the same last form as his first team's: league::lance_draw), 739 to 741 the Champion's first partner,
/// whom the rematch keeps as its last Pokemon (BLASTOISE, VENUSAUR, CHARIZARD X; each holds its own). No second team gets a Mega the first one
/// does not have, and none grows.
/// opponents.h 735 to 741: TRAINER_ELITE_FOUR_LORELEI_2, BRUNO_2, AGATHA_2, LANCE_2 and the Champion's rematch (TERRY by the starter: SQUIRTLE
/// 739, BULBASAUR 740, CHARMANDER 741). The League's rooms switch to them exactly where FireRed does (`call_if_set FLAG_SYS_CAN_LINK_WITH_RS`).
pub const SECOND_TEAMS: [u16; 7] = [735, 736, 737, 738, 739, 740, 741];

pub const TEAMS: [Row; 22] = [
    Row { trainer: 348, form: "kangaskhan_mega", needs_key_stone: false },
    Row { trainer: 349, form: "kangaskhan_mega", needs_key_stone: true },
    Row { trainer: 350, form: "kangaskhan_mega", needs_key_stone: true },
    Row { trainer: 417, form: "venusaur_mega", needs_key_stone: true },
    Row { trainer: 418, form: "beedrill_mega", needs_key_stone: true },
    Row { trainer: 419, form: "charizard_mega_y", needs_key_stone: true },
    Row { trainer: 420, form: "alakazam_mega", needs_key_stone: true },
    Row { trainer: 432, form: "blastoise_mega", needs_key_stone: true },
    Row { trainer: 433, form: "venusaur_mega", needs_key_stone: true },
    Row { trainer: 434, form: "charizard_mega_x", needs_key_stone: true },
    Row { trainer: 410, form: "slowbro_mega", needs_key_stone: true },
    Row { trainer: 411, form: "pinsir_mega", needs_key_stone: true },
    Row { trainer: 412, form: "gengar_mega", needs_key_stone: true },
    Row { trainer: 438, form: "blastoise_mega", needs_key_stone: true },
    Row { trainer: 439, form: "venusaur_mega", needs_key_stone: true },
    Row { trainer: 440, form: "charizard_mega_x", needs_key_stone: true },
    // The second teams (SECOND_TEAMS): LANCE's (738) is the draw, below.
    Row { trainer: 735, form: "slowbro_mega", needs_key_stone: true },
    Row { trainer: 736, form: "pinsir_mega", needs_key_stone: true },
    Row { trainer: 737, form: "gengar_mega", needs_key_stone: true },
    Row { trainer: 739, form: "blastoise_mega", needs_key_stone: true },
    Row { trainer: 740, form: "venusaur_mega", needs_key_stone: true },
    Row { trainer: 741, form: "charizard_mega_x", needs_key_stone: true },
];

/// LANCE's three (D-292): AERODACTYL and GYARADOS are on his team, CHARIZARD X joins in place of his closest Pokemon (DRAGONITE). Which of
/// them he has in a battle is `league::lance_draw`'s.
pub const LANCE: [Row; 3] = [
    Row { trainer: 413, form: "aerodactyl_mega", needs_key_stone: true },
    Row { trainer: 413, form: "gyarados_mega", needs_key_stone: true },
    Row { trainer: 413, form: "charizard_mega_x", needs_key_stone: true },
];

/// LANCE's two teams: the first (413) and the League's second (738), which draw their form the same way and share the memory of the last one.
pub fn is_lance(trainer: u16) -> bool {
    trainer == 413 || trainer == 738
}

/// The Mega Evolution a trainer has in the battle that starts now, or None: LANCE's two teams draw one of his three forms anew for each battle,
/// never the one of the last (league::lance_draw, from the save's own random numbers, remembered in VAR_GAME_LANCE_LAST_MEGA); every other
/// trainer has its row of `TEAMS`. The one place both the field's trainer battle and the tests ask.
pub fn row_in_battle(state: &mut crate::core::State, trainer: u16, rule_on: bool, player_has_key_stone: bool) -> Result<Option<&'static Row>, String> {
    if !is_lance(trainer) {
        return Ok(row_for(trainer, rule_on, player_has_key_stone));
    }
    if !(rule_on && player_has_key_stone) {
        return Ok(None);
    }
    let last = state.events.var_get(crate::league::VAR_LANCE_LAST_MEGA)?;
    let number = crate::league::lance_draw(state.rng.next32(), last);
    state.events.var_set(crate::league::VAR_LANCE_LAST_MEGA, number)?;
    Ok(lance_row(number, rule_on, player_has_key_stone))
}

/// LANCE's row for a battle (the rule on and the KEY STONE held, as `row_for`): the form numbered `number` (1 to 3, league::lance_draw).
pub fn lance_row(number: u16, rule_on: bool, player_has_key_stone: bool) -> Option<&'static Row> {
    if !rule_on || !player_has_key_stone {
        return None;
    }
    LANCE.get(usize::from(number.clamp(1, 3)) - 1)
}

/// The row for a trainer's battle, or None: the rule's row is on (MODERN), the trainer has a row, and the player holds the KEY STONE
/// unless the row is the first Mega Evolution of the story.
pub fn row_for(trainer: u16, rule_on: bool, player_has_key_stone: bool) -> Option<&'static Row> {
    if !rule_on {
        return None;
    }
    TEAMS.iter().find(|r| r.trainer == trainer && (player_has_key_stone || !r.needs_key_stone))
}

/// How near a Pokemon of `species` is to the Mega Evolution: the number of its types the Mega Evolution has too (0, 1 or 2).
fn nearness(data: &Data, species: u16, form: &Form) -> Result<usize, String> {
    let mut types = form.types.to_vec();
    types.dedup();
    let mut shared = 0;
    for t in types {
        if data.species_has_type(species, t)? {
            shared += 1;
        }
    }
    Ok(shared)
}

/// Makes the team hold the stone (the rule at the top): returns the place in the team that holds it and whether it was replaced.
pub fn apply(data: &Data, trainer: &mut Trainer, row: &Row) -> Result<(usize, bool), String> {
    let form = form_named(row.form).ok_or_else(|| format!("{}: not a Mega Evolution", row.form))?;
    let kind = data.id(&format!("SPECIES_{}", form.kind_key.to_uppercase()))?;
    let stone = data.id(&form.stone)?;
    // A Pokemon of the kind is there already: the highest level of them, the last on a tie, holds the stone.
    let pick = |ok: &dyn Fn(usize) -> Result<bool, String>| -> Result<Option<usize>, String> {
        let mut best: Option<(u8, usize)> = None;
        for (i, p) in trainer.party.iter().enumerate() {
            if ok(i)? && best.is_none_or(|(level, _)| p.1 >= level) {
                best = Some((p.1, i));
            }
        }
        Ok(best.map(|(_, i)| i))
    };
    if let Some(i) = pick(&|i| Ok(trainer.party[i].0 == kind))? {
        trainer.party[i].3 = stone;
        return Ok((i, false));
    }
    // None: the closest Pokemon is replaced. The most types shared first; among those, the highest level, the last on a tie.
    let mut near = Vec::new();
    for p in &trainer.party {
        near.push(nearness(data, p.0, form)?);
    }
    let most = *near.iter().max().ok_or("a trainer with no Pokemon")?;
    let i = pick(&|i| Ok(near[i] == most))?.ok_or("a trainer with no Pokemon")?;
    let (level, iv) = (trainer.party[i].1, trainer.party[i].2);
    trainer.party[i] = (kind, level, iv, stone, Vec::new());
    Ok((i, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kinds of a team by name, from the game's own table.
    fn team(data: &Data, t: &Trainer) -> Vec<(String, u8, bool)> {
        t.party.iter().map(|p| (data.species_id_name(p.0), p.1, crate::mega::is_stone(&data.ids.iter().find(|(k, v)| **v == p.3 && k.starts_with("ITEM_")).map(|(k, _)| k.clone()).unwrap_or_default()))).collect()
    }

    /// D-521 / D-533 on every row of the table, against FireRed's own teams (the lists in `TEAMS`' comment, read from the decomp's
    /// trainer_parties.h): a team with a Pokemon of the Mega kind gives it the stone (GIOVANNI's KANGASKHAN, in the Hideout and in Silph
    /// Co.); a team without one has its closest Pokemon REPLACED at the same level (ERIKA's last grass Pokemon, KOGA's WEEZING, the
    /// Viridian Gym's last RHYHORN), the team never grows, and no other Pokemon changes.
    #[test]
    fn a_team_with_no_mega_kind_has_its_closest_pokemon_replaced_and_never_grows() {
        let data = Data::source();
        let expected: [(u16, usize, bool, &str, u8); 16] = [
            (348, 2, false, "KANGASKHAN", 29),
            (349, 1, false, "KANGASKHAN", 35),
            (350, 4, true, "KANGASKHAN", 50),
            (417, 2, true, "VENUSAUR", 29),
            (418, 3, true, "BEEDRILL", 43),
            // 0.19.0: BLAINE's ARCANINE (47) is the closest of the highest level and is replaced; SABRINA's ALAKAZAM (43) holds its own
            // stone; the rival's partner (40, slot 4) holds the stone of its kind and the team keeps its other four.
            (419, 3, true, "CHARIZARD", 47),
            (420, 3, false, "ALAKAZAM", 43),
            (432, 4, false, "BLASTOISE", 40),
            (433, 4, false, "VENUSAUR", 40),
            (434, 4, false, "CHARIZARD", 40),
            // 0.21.0: LORELEI's own SLOWBRO; BRUNO's MACHAMP (56, none of his shares a type with PINSIR) is replaced; AGATHA's last GENGAR; the
            // Champion's first partner, the last of his six, 63.
            (410, 2, false, "SLOWBRO", 52),
            (411, 4, true, "PINSIR", 56),
            (412, 4, false, "GENGAR", 58),
            (438, 5, false, "BLASTOISE", 63),
            (439, 5, false, "VENUSAUR", 63),
            (440, 5, false, "CHARIZARD", 63),
        ];
        for (number, slot, replaced, kind, level) in expected {
            let row = TEAMS.iter().find(|r| r.trainer == number).unwrap();
            let own = data.trainer(number).unwrap().clone();
            let mut made = own.clone();
            assert_eq!(apply(&data, &mut made, row).unwrap(), (slot, replaced), "trainer {number}");
            assert_eq!(made.party.len(), own.party.len(), "trainer {number}: a Pokemon is never added");
            let after = team(&data, &made);
            assert_eq!((after[slot].0.as_str(), after[slot].1, after[slot].2), (kind, level, true), "trainer {number}");
            for i in (0..own.party.len()).filter(|&i| i != slot) {
                assert_eq!(made.party[i], own.party[i], "trainer {number}: only the one place changes");
            }
            assert_eq!(after.iter().filter(|p| p.2).count(), 1, "trainer {number}: one stone in the team");
            if replaced {
                assert!(made.party[slot].4.is_empty(), "trainer {number}: FireRed's own moves for the kind and level");
            } else {
                assert_eq!(made.party[slot].4, own.party[slot].4, "trainer {number}: the Pokemon keeps its moves");
            }
        }
    }

    /// D-292: LANCE's three forms, each against his team: AERODACTYL (58) and GYARADOS (56) hold their own stone, CHARIZARD X replaces
    /// DRAGONITE (60: the closest, a Dragon, of the highest level); the team never grows.
    #[test]
    fn lances_three_forms_each_leave_his_team_of_five() {
        let data = Data::source();
        let own = data.trainer(413).unwrap().clone();
        assert_eq!(own.party.len(), 5);
        for (row, slot, replaced, kind, level) in [(&LANCE[0], 3, false, "AERODACTYL", 58), (&LANCE[1], 0, false, "GYARADOS", 56), (&LANCE[2], 4, true, "CHARIZARD", 60)] {
            let mut made = own.clone();
            assert_eq!(apply(&data, &mut made, row).unwrap(), (slot, replaced), "{}", row.form);
            assert_eq!(made.party.len(), 5, "{}: no sixth", row.form);
            let after = team(&data, &made);
            assert_eq!((after[slot].0.as_str(), after[slot].1, after[slot].2), (kind, level, true), "{}", row.form);
        }
        assert!(lance_row(2, true, false).is_none() && lance_row(2, false, true).is_none(), "no stone, no Mega; FireRed original, none");
        assert_eq!(lance_row(2, true, true).map(|r| r.form), Some("gyarados_mega"));
    }

    /// MG-13a, MG-13b, MG-13f: the Hideout's GIOVANNI Mega Evolves before the player has a KEY STONE, every other row only after; with
    /// the rule off (FireRed original) nobody does, and a trainer outside the table never does.
    #[test]
    fn only_with_the_rule_on_and_the_key_stone_but_the_first_one() {
        for r in &TEAMS {
            assert_eq!(row_for(r.trainer, true, true).map(|x| x.trainer), Some(r.trainer), "{}", r.trainer);
            assert_eq!(row_for(r.trainer, true, false).is_some(), r.trainer == 348, "{}: no stone, no Mega but the first", r.trainer);
            assert!(row_for(r.trainer, false, true).is_none(), "{}: FireRed original", r.trainer);
        }
        assert!(row_for(102, true, true).is_none(), "an ordinary trainer");
    }

    /// 0.24.0: the League's second teams are FireRed's own rematch parties (opponents.h 735 to 741), each stronger than the first team of its
    /// trainer; 0.17.x gives each the Mega Evolution of its trainer's first team (ROAD: "one Mega each, the first team's"). The proof starts where the
    /// field's trainer battle does (`row_in_battle`, with the rule on and the KEY STONE in the bag) and ends at the team that fights: the team never
    /// grows, one stone is held, and every other Pokemon is FireRed's own. FireRed original and a bag without the stone give none.
    #[test]
    fn the_second_teams_hold_the_mega_of_the_first_team() {
        let data = Data::source();
        let mut state = crate::core::State::new(&data, 42, 1234);
        // (second, first, size, level of its last Pokemon, the place that holds the stone, replaced, the Mega's kind, its level)
        let rows: [(u16, u16, usize, u8, usize, bool, &str, u8); 6] = [
            (735, 410, 5, 66, 4, true, "SLOWBRO", 66),
            (736, 411, 5, 68, 4, true, "PINSIR", 68),
            (737, 412, 5, 70, 4, false, "GENGAR", 70),
            (739, 438, 6, 75, 5, false, "BLASTOISE", 75),
            (740, 439, 6, 75, 5, false, "VENUSAUR", 75),
            (741, 440, 6, 75, 5, false, "CHARIZARD", 75),
        ];
        for (second, first, size, last_level, slot, replaced, kind, level) in rows {
            let own = data.trainer(second).unwrap().clone();
            let one = data.trainer(first).unwrap();
            assert_eq!(own.party.len(), size, "trainer {second}");
            assert_eq!(own.party.last().unwrap().1, last_level, "trainer {second}: the ace's level");
            assert!(own.party.iter().map(|p| p.1 as u32).sum::<u32>() > one.party.iter().map(|p| p.1 as u32).sum::<u32>(), "trainer {second}: stronger than the first team");
            assert!(own.party.iter().all(|p| p.4.len() == 4), "trainer {second}: custom moves");
            assert!(SECOND_TEAMS.contains(&second));
            assert!(row_in_battle(&mut state, second, false, true).unwrap().is_none(), "trainer {second}: FireRed original");
            assert!(row_in_battle(&mut state, second, true, false).unwrap().is_none(), "trainer {second}: no KEY STONE, no Mega");
            let row = row_in_battle(&mut state, second, true, true).unwrap().expect("a row for the second team");
            assert_eq!(row.form, TEAMS.iter().find(|r| r.trainer == first).unwrap().form, "trainer {second}: the first team's Mega");
            let mut made = own.clone();
            assert_eq!(apply(&data, &mut made, row).unwrap(), (slot, replaced), "trainer {second}");
            assert_eq!(made.party.len(), size, "trainer {second}: a Pokemon is never added");
            let after = team(&data, &made);
            assert_eq!((after[slot].0.as_str(), after[slot].1, after[slot].2), (kind, level, true), "trainer {second}");
            assert_eq!(after.iter().filter(|p| p.2).count(), 1, "trainer {second}: one stone in the team");
            for i in (0..size).filter(|&i| i != slot) {
                assert_eq!(made.party[i], own.party[i], "trainer {second}: only the one place changes");
            }
        }
        assert_eq!(data.trainer(738).unwrap().party[0].0, data.id("SPECIES_GYARADOS").unwrap(), "LANCE's second team opens with GYARADOS");
    }

    /// LANCE's second team (738) draws his form as his first team does (the same memory of the last one, never the same twice running) and each
    /// of the three leaves the team of five: AERODACTYL (70) and GYARADOS (68) hold their own stone, CHARIZARD X replaces the last DRAGONITE (72).
    #[test]
    fn lances_second_team_draws_one_of_his_three_forms() {
        let data = Data::source();
        let mut state = crate::core::State::new(&data, 42, 1234);
        let own = data.trainer(738).unwrap().clone();
        assert_eq!(own.party.len(), 5);
        let mut seen = std::collections::BTreeSet::new();
        let mut last = None;
        for _ in 0..24 {
            let row = row_in_battle(&mut state, 738, true, true).unwrap().expect("a form");
            assert_ne!(Some(row.form), last, "never the form of the last battle");
            last = Some(row.form);
            seen.insert(row.form);
            let mut made = own.clone();
            let (slot, replaced) = apply(&data, &mut made, row).unwrap();
            let expected = match row.form {
                "aerodactyl_mega" => (3, false, "AERODACTYL", 70),
                "gyarados_mega" => (0, false, "GYARADOS", 68),
                _ => (4, true, "CHARIZARD", 72),
            };
            assert_eq!((slot, replaced), (expected.0, expected.1), "{}", row.form);
            let after = team(&data, &made);
            assert_eq!((after[slot].0.as_str(), after[slot].1, after[slot].2), (expected.2, expected.3, true), "{}", row.form);
            assert_eq!((made.party.len(), after.iter().filter(|p| p.2).count()), (5, 1), "{}", row.form);
        }
        assert_eq!(seen.len(), 3, "all three forms come up");
        // His first team keeps the memory too: the form of the battle just fought is not drawn for 413.
        let before = state.events.var_get(crate::league::VAR_LANCE_LAST_MEGA).unwrap();
        let next = row_in_battle(&mut state, 413, true, true).unwrap().unwrap();
        assert_ne!(next.form, crate::league::lance_form(before));
        assert!(row_in_battle(&mut state, 738, false, true).unwrap().is_none() && row_in_battle(&mut state, 738, true, false).unwrap().is_none());
    }
}
