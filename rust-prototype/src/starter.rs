//! The starter choice as FireRed records it, and the lab rival it brings (BL-3113, D-296 rules RB-1, RB-4, RB-5).
//!
//! FireRed keeps the choice in VAR_STARTER_MON (include/constants/vars.h: 0 BULBASAUR, 1 SQUIRTLE, 2 CHARMANDER; set by
//! `copyvar VAR_STARTER_MON, PLAYER_STARTER_NUM` in PalletTown_ProfessorOaksLab_EventScript_ChoseStarter). The lab's
//! script sends the rival with the kind that beats it (PalletTown_ProfessorOaksLab scripts.inc 299-301: 0 to
//! RivalApproachForBattleCharmander, 1 to ...Bulbasaur, 2 to ...Squirtle), each the trainer
//! TRAINER_RIVAL_OAKS_LAB_<KIND>. The lab's three balls hide by their objects' own flags, found here by the ball's
//! script (PalletTown_ProfessorOaksLab_EventScript_<Kind>Ball) in the imported map, not by numbers written by hand.
use crate::actors::Data as Actors;
use crate::core::{Data, State};

/// VAR_STARTER_MON (include/constants/vars.h).
pub const VAR_STARTER_MON: u16 = 0x4031;
/// FLAG_SYS_POKEMON_GET (SYS_FLAGS + 0x28): the player has a Pokemon, so a starter was chosen.
pub const FLAG_SYS_POKEMON_GET: u16 = 0x828;
/// The starters by VAR_STARTER_MON's value.
pub const BY_VAR: [&str; 3] = ["BULBASAUR", "SQUIRTLE", "CHARMANDER"];
/// The rival's kind for each value (the lab script's branches).
pub const RIVAL_BY_VAR: [&str; 3] = ["CHARMANDER", "BULBASAUR", "SQUIRTLE"];
/// The imported Oak's lab map.
const LAB: &str = "lab";

/// The value VAR_STARTER_MON takes for a starter (its SPECIES_ name without the prefix, any case).
pub fn var_of(kind: &str) -> Option<u16> {
    BY_VAR.iter().position(|k| k.eq_ignore_ascii_case(kind)).map(|i| i as u16)
}

/// The lab rival trainer FireRed pairs with the recorded starter, by the trainer's name in the game data.
pub fn rival_trainer(data: &Data, state: &State) -> Option<u16> {
    let rival = RIVAL_BY_VAR.get(usize::from(state.events.var_get(VAR_STARTER_MON).ok()?))?;
    let key = format!("TRAINER_RIVAL_OAKS_LAB_{rival}");
    data.trainers.iter().find(|(_, t)| t.key == key).and_then(|(n, _)| n.parse().ok())
}

/// The flag that hides a starter's ball in the lab: its object's flag, the object found by its script's name.
pub fn ball_flag(actors: &Actors, kind: &str) -> Option<u16> {
    let mut name = kind.to_ascii_lowercase(); // not-a-kind-key: the script label's spelling (BulbasaurBall)
    name[..1].make_ascii_uppercase();
    let script = format!("PalletTown_ProfessorOaksLab_EventScript_{name}Ball");
    actors.maps.get(LAB)?.objects.iter().find(|o| o.script == script).map(|o| o.flag).filter(|f| *f != 0)
}

/// Records a choice as FireRed does (VAR_STARTER_MON) and leaves the lab as it is after it: the player's ball and the
/// rival's hidden, the third on the table.
pub fn record(actors: &Actors, state: &mut State, var: u16) -> Result<(), String> {
    let (mine, rival) = (BY_VAR.get(usize::from(var)).ok_or("Not a starter")?, RIVAL_BY_VAR[usize::from(var)]);
    state.events.var_set(VAR_STARTER_MON, var)?;
    for kind in BY_VAR {
        let flag = ball_flag(actors, kind).ok_or_else(|| format!("No ball for {kind} in the lab"))?;
        if kind == *mine || kind == rival {
            state.events.flag_set(flag);
        } else {
            state.events.flag_clear(flag);
        }
    }
    Ok(())
}

/// The starter family a kind belongs to (it or what it evolves from, back to the starter), if any.
fn family(data: &Data, species: u16) -> Option<u16> {
    let name_of = |id: u16| data.ids.iter().find(|(k, v)| **v == id && k.starts_with("SPECIES_")).map(|(k, _)| k.trim_start_matches("SPECIES_").to_owned());
    let mut kind = species;
    for _ in 0..3 {
        if let Some(var) = name_of(kind).and_then(|n| var_of(&n)) {
            return Some(var);
        }
        kind = *data.species.iter().find(|(_, s)| s.evolutions.iter().any(|e| e.2 == kind))?.0;
    }
    None
}

/// Whether a save whose VAR_STARTER_MON reads 0 is a true BULBASAUR one (planning ruling on D-296 point 2): BULBASAUR's
/// family marked caught and the lab's hidden balls exactly BULBASAUR's pair (the player's BULBASAUR ball and the rival's
/// CHARMANDER ball). Then nothing else is looked at, whatever it caught or leads with later.
pub fn is_bulbasaur_save(data: &Data, actors: &Actors, state: &State) -> bool {
    let caught = data.species.keys().any(|&s| state.pokedex.caught(s) && family(data, s) == Some(0));
    let hidden = |kind: &str| ball_flag(actors, kind).is_some_and(|f| state.events.flag_get(f));
    caught && hidden("BULBASAUR") && hidden("CHARMANDER") && !hidden("SQUIRTLE")
}

/// RB-4's answer for a save that never recorded the choice: the one starter family marked caught in the POKeDEX; else
/// the first team Pokemon's family; else the starter of the first team Pokemon's type, its first then its second (the
/// pair FireRed gives against a Pokemon of that type: GRASS is BULBASAUR's, FIRE CHARMANDER's, WATER SQUIRTLE's); else
/// 2 (trainer 326, SQUIRTLE).
pub fn worked_out(data: &Data, state: &State) -> u16 {
    let mut caught: Vec<u16> = data.species.keys().filter(|&&s| state.pokedex.caught(s)).filter_map(|&s| family(data, s)).collect();
    caught.sort();
    caught.dedup();
    if let [one] = caught.as_slice() {
        return *one;
    }
    let first = state.party.first().map(|m| m.species);
    if let Some(var) = first.and_then(|s| family(data, s)) {
        return var;
    }
    let types: Vec<String> = first
        .and_then(|s| data.species.get(&s))
        .and_then(|s| s.fields.get("types"))
        .map(|t| t.trim_matches(|c| c == '{' || c == '}').split(',').map(|t| t.trim().to_owned()).collect())
        .unwrap_or_default();
    // TYPE_GRASS 12, TYPE_WATER 11, TYPE_FIRE 10 (include/constants/pokemon.h).
    types
        .iter()
        .find_map(|t| match t.as_str() {
            "12" => Some(0),
            "11" => Some(1),
            "10" => Some(2),
            _ => None,
        })
        .unwrap_or(2)
}

/// On loading a save (RB-4, RB-5): one whose starter was chosen but whose VAR_STARTER_MON is 0 (never recorded, or
/// BULBASAUR) is a BULBASAUR save if is_bulbasaur_save says so, else gets RB-4's answer; then the lab is left as
/// FireRed's script leaves it for the recorded choice (a save already so is unchanged). A save with the choice recorded
/// (1 or 2) keeps it, so an older CHARMANDER or SQUIRTLE save is corrected once and never read again.
pub fn settle(data: &Data, actors: &Actors, state: &mut State) -> Result<(), String> {
    if !state.events.flag_get(FLAG_SYS_POKEMON_GET) {
        return Ok(());
    }
    let var = match state.events.var_get(VAR_STARTER_MON)? {
        0 if is_bulbasaur_save(data, actors, state) => 0,
        0 => worked_out(data, state),
        v => v,
    };
    record(actors, state, var.min(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> (Data, Actors, State) {
        let data = Data::source();
        let state = State::new(&data, 42, 1234);
        (data, Actors::source(), state)
    }

    /// The balls' flags come from the lab's objects by name, and are FireRed's (flags.h: FLAG_HIDE_BULBASAUR_BALL 0x028,
    /// FLAG_HIDE_SQUIRTLE_BALL 0x029, FLAG_HIDE_CHARMANDER_BALL 0x02A).
    #[test]
    fn the_lab_balls_by_name() {
        let (_, actors, _) = fresh();
        assert_eq!([ball_flag(&actors, "BULBASAUR"), ball_flag(&actors, "SQUIRTLE"), ball_flag(&actors, "CHARMANDER")], [Some(0x28), Some(0x29), Some(0x2A)]);
    }

    /// Each choice: the variable as FireRed sets it, the rival trainer the lab sends, and the two balls gone.
    #[test]
    fn each_choice_records_its_rival_and_lab() {
        let (data, actors, _) = fresh();
        for (kind, var, trainer, rival_kind) in [("Bulbasaur", 0, 328, "CHARMANDER"), ("Squirtle", 1, 327, "BULBASAUR"), ("Charmander", 2, 326, "SQUIRTLE")] {
            let mut state = fresh().2;
            assert_eq!(var_of(kind), Some(var));
            record(&actors, &mut state, var).unwrap();
            assert_eq!(state.events.var_get(VAR_STARTER_MON).unwrap(), var);
            assert_eq!(rival_trainer(&data, &state), Some(trainer), "{kind}");
            let party = &data.trainer(trainer).unwrap().party;
            assert_eq!(party[0].0, data.ids[&format!("SPECIES_{rival_kind}")], "{kind}");
            for other in BY_VAR {
                let hidden = state.events.flag_get(ball_flag(&actors, other).unwrap());
                assert_eq!(hidden, other.eq_ignore_ascii_case(kind) || other == rival_kind, "{kind}: {other}");
            }
        }
    }

    /// RB-4/RB-5: a save made before (the choice never recorded, the lab's balls as the old quick start left them) is
    /// worked out on load and its lab put right; a save without a Pokemon is left alone; settling twice is settling once.
    #[test]
    fn an_older_save_is_worked_out_on_load() {
        let (data, actors, _) = fresh();
        let id = |n: &str| data.ids[n];
        for (kind, var) in [("SPECIES_BULBASAUR", 0), ("SPECIES_CHARMANDER", 2), ("SPECIES_SQUIRTLE", 1)] {
            let mut state = fresh().2;
            state.events.flag_set(FLAG_SYS_POKEMON_GET);
            state.pokedex.set_caught(id(kind), 1).unwrap();
            // The old quick start's wrong rival ball: BULBASAUR's for CHARMANDER, SQUIRTLE's own for SQUIRTLE.
            for f in match var { 0 => [0x28, 0x2A], 2 => [0x2A, 0x28], _ => [0x29, 0x29] } {
                state.events.flag_set(f);
            }
            settle(&data, &actors, &mut state).unwrap();
            assert_eq!(state.events.var_get(VAR_STARTER_MON).unwrap(), var, "{kind}");
            let again = state.clone();
            settle(&data, &actors, &mut state).unwrap();
            assert_eq!(format!("{:?}", state.events.var_get(VAR_STARTER_MON)), format!("{:?}", again.events.var_get(VAR_STARTER_MON)));
            let rival = RIVAL_BY_VAR[usize::from(var)];
            for other in BY_VAR {
                let hidden = state.events.flag_get(ball_flag(&actors, other).unwrap());
                assert_eq!(hidden, kind.ends_with(other) || other == rival, "{kind}: {other}");
            }
        }
        // No starter yet: nothing changes.
        let mut state = fresh().2;
        settle(&data, &actors, &mut state).unwrap();
        assert!(!state.events.flag_get(0x28) && state.events.var_get(VAR_STARTER_MON).unwrap() == 0);
    }

    /// Planning ruling (D-296 point 2): a true BULBASAUR save stays BULBASAUR whatever it caught or leads with later;
    /// point 3: a save already as FireRed's script leaves it comes out of loading byte for byte unchanged.
    #[test]
    fn a_bulbasaur_save_stays_and_a_right_save_is_unchanged() {
        let (data, actors, _) = fresh();
        let id = |n: &str| data.ids[n];
        let mon = |s: &str| crate::core::Pokemon::create(&data, &mut crate::core::Rng { state: 1, calls: 0 }, id(s), 5, 32, None, crate::core::OtId::Player, 1).unwrap();
        let mut state = fresh().2;
        state.events.flag_set(FLAG_SYS_POKEMON_GET);
        record(&actors, &mut state, 0).unwrap();
        state.pokedex.set_caught(id("SPECIES_BULBASAUR"), 1).unwrap();
        // It caught a CHARMELEON and leads with it.
        state.pokedex.set_caught(id("SPECIES_CHARMELEON"), 2).unwrap();
        state.party.push(mon("SPECIES_CHARMELEON"));
        state.party.push(mon("SPECIES_BULBASAUR"));
        assert_eq!(worked_out(&data, &state), 2, "RB-4 alone would read it as CHARMANDER's");
        let before = serde_json::to_string(&state).unwrap();
        settle(&data, &actors, &mut state).unwrap();
        assert_eq!(serde_json::to_string(&state).unwrap(), before, "a BULBASAUR save, already right: unchanged");
        // A recorded SQUIRTLE or CHARMANDER save, as the script leaves it, is unchanged too.
        for var in [1, 2] {
            let mut right = fresh().2;
            right.events.flag_set(FLAG_SYS_POKEMON_GET);
            record(&actors, &mut right, var).unwrap();
            let before = serde_json::to_string(&right).unwrap();
            settle(&data, &actors, &mut right).unwrap();
            assert_eq!(serde_json::to_string(&right).unwrap(), before, "{var}");
        }
    }

    /// RB-4's order: one caught family; else the first team Pokemon's family (two families caught); else its type; else
    /// trainer 326's pairing.
    #[test]
    fn rb4_order() {
        let (data, _, _) = fresh();
        let id = |n: &str| data.ids[n];
        let mut state = fresh().2;
        assert_eq!(worked_out(&data, &state), 2, "nothing applies: trainer 326");
        state.pokedex.set_caught(id("SPECIES_IVYSAUR"), 1).unwrap();
        assert_eq!(worked_out(&data, &state), 0, "an evolved one counts for its family");
        state.pokedex.set_caught(id("SPECIES_WARTORTLE"), 1).unwrap();
        assert_eq!(worked_out(&data, &state), 2, "two families, no team: trainer 326");
        let mon = |s: &str| crate::core::Pokemon::create(&data, &mut crate::core::Rng { state: 1, calls: 0 }, id(s), 5, 32, None, crate::core::OtId::Player, 1).unwrap();
        state.party.push(mon("SPECIES_SQUIRTLE"));
        assert_eq!(worked_out(&data, &state), 1, "the first team Pokemon's family");
        let mut typed = fresh().2;
        typed.party.push(mon("SPECIES_VULPIX"));
        assert_eq!(worked_out(&data, &typed), 2, "a FIRE Pokemon: CHARMANDER's pair");
        typed.party[0] = mon("SPECIES_ODDISH");
        assert_eq!(worked_out(&data, &typed), 0, "a GRASS Pokemon: BULBASAUR's pair");
        typed.party[0] = mon("SPECIES_PSYDUCK");
        assert_eq!(worked_out(&data, &typed), 1, "a WATER Pokemon: SQUIRTLE's pair");
        typed.party[0] = mon("SPECIES_GEODUDE");
        assert_eq!(worked_out(&data, &typed), 2, "ROCK and GROUND: neither, trainer 326");
        typed.party[0] = mon("SPECIES_EXEGGCUTE");
        assert_eq!(worked_out(&data, &typed), 0, "GRASS and PSYCHIC: GRASS decides");
    }
}
