//! The Sevii Islands' story specials (0.23.0, SV-6, SV-8, SV-9): the few pieces of FireRed's C that the scripts of Celio, Lostelle,
//! Selphy and the Egg Gentleman call and that no other part of the game answers. FireRed's code is the design; each function names its
//! source (pokefirered at the pin: src/field_specials.c, src/script_pokemon_util.c, src/save_location.c, src/daycare.c).
//!
//! - SV-6 `SetPostgameFlags` (save_location.c 105-111): the champion save-warp flag and nothing else (the four GameCube link bits it also
//!   sets belong to a link this game does not have). `State::champion_save_warp`.
//! - SV-8 `BufferBigGuyOrBigGirlString`, `DoesPlayerPartyContainSpecies`, `SampleResortGorgeousMonAndReward` and the step counter of
//!   Selphy's wish (`IncrementResortGorgeousStepCounter`), each as field_specials.c has it.
//! - SV-9 `giveegg` (ScriptGiveEgg, script_pokemon_util.c 75-88) and `PlayerPartyContainsSpeciesWithPlayerID` (the Egg Gentleman's
//!   TOGEPI check).
use crate::core::{Data, GiveMonResult, Pokemon, State};

/// VAR_RESORT_GOREGEOUS_STEP_COUNTER, VAR_RESORT_GORGEOUS_REQUESTED_MON and VAR_RESORT_GORGEOUS_REWARD (constants/vars.h 103, 104, 109).
pub const VAR_RESORT_GORGEOUS_STEP_COUNTER: u16 = 0x4035;
pub const VAR_RESORT_GORGEOUS_REQUESTED_MON: u16 = 0x4036;
pub const VAR_RESORT_GORGEOUS_REWARD: u16 = 0x403B;
/// NUM_SPECIES (constants/species.h 423): SPECIES_EGG, the number that stands for an egg in `MON_DATA_SPECIES_OR_EGG`.
pub const NUM_SPECIES: u16 = 412;
/// How many steps the wish waits (field_specials.c 668): at 250 she is tired of waiting.
pub const WISH_STEPS: u16 = 250;
/// sResortGorgeousDeluxeRewards (field_specials.c 652-659): the one reward in ten that is not a LUXURY BALL.
const DELUXE_REWARDS: [&str; 6] = ["ITEM_BIG_PEARL", "ITEM_PEARL", "ITEM_STARDUST", "ITEM_STAR_PIECE", "ITEM_NUGGET", "ITEM_RARE_CANDY"];

/// The specials this file answers, by name (the runner's own table, field.rs `VM_SPECIALS`).
pub const SPECIALS: [&str; 5] = [
    "BufferBigGuyOrBigGirlString",
    "DoesPlayerPartyContainSpecies",
    "PlayerPartyContainsSpeciesWithPlayerID",
    "SampleResortGorgeousMonAndReward",
    "SetPostgameFlags",
];

/// IncrementResortGorgeousStepCounter (field_specials.c 661-677), at every step the player takes (field_control_avatar.c 221): while Selphy
/// waits for her Pokemon the counter grows, and at 250 the wish is spent (0xFFFF) and the counter starts over.
pub fn resort_step(state: &mut State) -> Result<(), String> {
    if state.events.var_get(VAR_RESORT_GORGEOUS_REQUESTED_MON)? == 0 {
        return Ok(());
    }
    let steps = state.events.var_get(VAR_RESORT_GORGEOUS_STEP_COUNTER)?.wrapping_add(1);
    if steps >= WISH_STEPS {
        state.events.var_set(VAR_RESORT_GORGEOUS_REQUESTED_MON, 0xFFFF)?;
        state.events.var_set(VAR_RESORT_GORGEOUS_STEP_COUNTER, 0)?;
    } else {
        state.events.var_set(VAR_RESORT_GORGEOUS_STEP_COUNTER, steps)?;
    }
    Ok(())
}

/// SampleResortGorgeousMon (field_specials.c 691-709): a kind the player has seen, drawn from 1 to NUM_SPECIES - 1 up to 100 times, then
/// the first one seen counting down from the last draw (BULBASAUR wraps to the last kind). FireRed loops for ever when nothing has been
/// seen; here a game that has seen nothing is given BULBASAUR after one lap.
fn sample_mon(state: &mut State) -> u16 {
    let mut species = 1;
    for _ in 0..100 {
        species = state.rng.next16() % (NUM_SPECIES - 1) + 1;
        if state.pokedex.seen(species) {
            return species;
        }
    }
    for _ in 0..NUM_SPECIES {
        if state.pokedex.seen(species) {
            return species;
        }
        species = if species == 1 { NUM_SPECIES - 1 } else { species - 1 };
    }
    1
}

/// SampleResortGorgeousReward (field_specials.c 711-717): seven times in ten a LUXURY BALL, else one of the six deluxe rewards.
fn sample_reward(data: &Data, state: &mut State) -> Result<u16, String> {
    let name = if state.rng.next16() % 100 >= 30 {
        "ITEM_LUXURY_BALL"
    } else {
        DELUXE_REWARDS[usize::from(state.rng.next16()) % DELUXE_REWARDS.len()]
    };
    data.ids.get(name).copied().ok_or_else(|| format!("{name}: not an item of the game"))
}

/// MON_DATA_SPECIES_OR_EGG: an egg is SPECIES_EGG, whatever it will hatch into.
fn species_or_egg(mon: &Pokemon) -> u16 {
    if mon.is_egg {
        NUM_SPECIES
    } else {
        mon.species
    }
}

/// ScriptGiveEgg (script_pokemon_util.c 75-88): the egg joins the team, or goes to a box when the team is full; the answer is
/// GiveMonToPlayer's (0 to the team, 1 to a box, 2 nowhere). No egg is registered in the POKeDEX.
pub fn give_egg(data: &Data, state: &mut State, species: u16) -> Result<u16, String> {
    let egg = crate::breeding::create_gift_egg(data, state, species)?;
    Ok(match state.give_mon(data, egg)? {
        GiveMonResult::Party => 0,
        GiveMonResult::Pc { .. } => 1,
        GiveMonResult::Full => 2,
    })
}

/// The specials of this file: what each puts in VAR_RESULT (None for a `special` that answers nothing) and in the script's string buffers.
pub fn special(name: &str, data: &Data, state: &mut State, strings: &mut [String; 3]) -> Result<Option<u16>, String> {
    match name {
        // BufferBigGuyOrBigGirlString (field_specials.c 137-143): "Big guy" for a boy. The game's player is RED (State::player_name, the
        // `checkplayergender` answer is 0 everywhere), so the buffer holds gText_BigGuy (strings.c 553).
        "BufferBigGuyOrBigGirlString" => {
            strings[0] = "Big guy".into();
            Ok(None)
        }
        // DoesPlayerPartyContainSpecies (field_specials.c 1767-1777): VAR_0x8004's kind is in the team (an egg is not its kind).
        "DoesPlayerPartyContainSpecies" => {
            let wanted = state.events.var_get(0x8004)?;
            Ok(Some(u16::from(state.party.iter().any(|m| species_or_egg(m) == wanted))))
        }
        // PlayerPartyContainsSpeciesWithPlayerID (field_specials.c 2494-2506): and it is the player's own (its trainer id is his).
        "PlayerPartyContainsSpeciesWithPlayerID" => {
            let wanted = state.events.var_get(0x8004)?;
            Ok(Some(u16::from(state.party.iter().any(|m| species_or_egg(m) == wanted && m.ot_id == state.trainer_id))))
        }
        // SampleResortGorgeousMonAndReward (field_specials.c 679-689): a wish and its reward when there is none (or it was spent), and
        // the wished kind's name in gStringVar1 either way.
        "SampleResortGorgeousMonAndReward" => {
            let requested = state.events.var_get(VAR_RESORT_GORGEOUS_REQUESTED_MON)?;
            if requested == 0 || requested == 0xFFFF {
                let species = sample_mon(state);
                let reward = sample_reward(data, state)?;
                state.events.var_set(VAR_RESORT_GORGEOUS_REQUESTED_MON, species)?;
                state.events.var_set(VAR_RESORT_GORGEOUS_REWARD, reward)?;
                state.events.var_set(VAR_RESORT_GORGEOUS_STEP_COUNTER, 0)?;
            }
            strings[0] = data.species_label(state.events.var_get(VAR_RESORT_GORGEOUS_REQUESTED_MON)?);
            Ok(None)
        }
        // SetPostgameFlags (save_location.c 105-111): the champion save-warp flag, and nothing else the game has.
        "SetPostgameFlags" => {
            state.champion_save_warp = true;
            Ok(None)
        }
        _ => Err(format!("sevii_story: no special {name}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::OtId;

    fn game() -> (Data, State) {
        let data = Data::source();
        let mut state = State::new(&data, 42, 1234);
        let rattata = data.ids["SPECIES_RATTATA"];
        let mon = Pokemon::create(&data, &mut state.rng, rattata, 5, 31, Some(0), OtId::Player, state.trainer_id).unwrap();
        state.party.push(mon);
        (data, state)
    }

    // ---- the story as the runner plays it (part D of the 0.23.0 design) ----

    use crate::core::Rules;
    use crate::field::{Data as Scripts, Host, Request, Step, Vm};

    const FLAG_LEARNED_YES_NAH_CHANSEY: u16 = 0x2D8;
    const FLAG_UNLOCKED_ROCKET_WAREHOUSE: u16 = 0x2D6;
    const FLAG_DEFEATED_ROCKETS_IN_WAREHOUSE: u16 = 0x2D5;
    const FLAG_RECOVERED_SAPPHIRE: u16 = 0x2DC;
    const FLAG_GOT_RUBY: u16 = 0x2DD;
    const FLAG_SYS_CAN_LINK_WITH_RS: u16 = 0x844;
    const FLAG_SYS_SEVII_MAP_4567: u16 = 0x846;
    const FLAG_HIDE_CERULEAN_CAVE_GUARD: u16 = 0x05C;
    const FLAG_HIDE_LORELEI_IN_HER_HOUSE: u16 = 0x08C;
    const VAR_CELIO: u16 = 0x4076;
    const VAR_MT_EMBER_EXTERIOR: u16 = 0x407F;
    const CELIO: &str = "OneIsland_PokemonCenter_1F_EventScript_Celio";
    /// TRAINER_TEAM_ROCKET_GRUNT_43 and 44, and the Warehouse's GRUNT_42, 47, 48, ADMIN, ADMIN_2 and GIDEON (constants/opponents.h).
    const GRUNT_43: u16 = 537;
    const GRUNT_44: u16 = 538;
    const WAREHOUSE: [u16; 6] = [516, 541, 542, 543, 544, 545];

    /// What one script showed the player and asked of the field.
    #[derive(Default)]
    struct Tally {
        text: Vec<u32>,
        trainers: Vec<u16>,
        metatiles: Vec<(u16, u16)>,
        specials: Vec<String>,
        wild: Option<(u16, u8, u16)>,
        warps: usize,
        strings: [String; 3],
    }
    impl Tally {
        fn said(&self, field: &Scripts, label: &str) -> bool {
            self.text.contains(&field.label(label).unwrap())
        }
        fn asked(&self, special: &str) -> usize {
            self.specials.iter().filter(|n| *n == special).count()
        }
    }

    /// The script at `label` run to its end as the field runs it: the YES/NO questions answered by `answers` (then NO), every trainer
    /// beaten at once (the flag set as the field sets it after the battle), the specials the field answers answered as it answers them
    /// (the National POKeDEX, the player facing north, standing at x 25), and the rest let through.
    fn run(field: &Scripts, core: &Data, state: &mut State, label: &str, answers: &[bool]) -> Tally {
        let mut vm = Vm::start(field, label).unwrap();
        let (mut t, mut asked) = (Tally::default(), 0);
        for _ in 0..8192 {
            match vm.run(field, core, state, 64).unwrap() {
                Step::End => {
                    t.strings = vm.strings.clone();
                    return t;
                }
                Step::Host(Host::Message(a)) => t.text.push(a),
                Step::Host(Host::Choice(Request::YesNo { .. })) => {
                    state.events.var_set(0x800d, u16::from(answers.get(asked).copied().unwrap_or(false))).unwrap();
                    asked += 1;
                }
                Step::Host(Host::TrainerBattle { trainer, .. }) => {
                    t.trainers.push(trainer);
                    state.events.flag_set(crate::vs_seeker::TRAINER_FLAGS_START + trainer);
                }
                Step::Host(Host::SetMetatile { x, y, .. }) => t.metatiles.push((x, y)),
                Step::Host(Host::PlayerXy { x, y }) => {
                    state.events.var_set(x, 25).unwrap();
                    state.events.var_set(y, 12).unwrap();
                }
                Step::Host(Host::DoWildBattle) => t.wild = vm.wild,
                Step::Host(Host::Warp { .. }) => t.warps += 1,
                Step::Host(Host::Special { name, destination }) => {
                    let answer = match name.as_str() {
                        "IsNationalPokedexEnabled" => u16::from(state.national_pokedex_enabled()),
                        "GetPlayerFacingDirection" => 2,
                        // The field answers 0 (field_screen.rs "GetQuestLogState"): no Quest Log is playing.
                        "GetQuestLogState" => 0,
                        // The band the field answers: 6 is friendship 255, anything lower is a lesser band.
                        "GetLeadMonFriendship" => if state.party.first().is_some_and(|m| m.friendship == 255) { 6 } else { 1 },
                        _ => 0,
                    };
                    // goto_if_questlog is a plain `special GetQuestLogState`: the answer goes to VAR_RESULT as the field writes it.
                    if let Some(dest) = destination.or((name == "GetQuestLogState").then_some(0x800d)) {
                        state.events.var_set(dest, answer).unwrap();
                    }
                    t.specials.push(name);
                }
                _ => {}
            }
        }
        panic!("{label} did not end");
    }

    fn holds(core: &Data, state: &State, item: &str) -> bool {
        state.bag.has(core, core.ids[item], 1)
    }

    /// SV-1 to SV-7 through the script runner, under both presets: from the TRI-PASS in the bag, CELIO's request (behind the National
    /// POKeDEX), the Mt. Ember grunts and the password scene, the RUBY, the RAINBOW PASS that takes its and the TRI-PASS's place and opens
    /// islands 4 to 7, the Dotted Hole's thief, the Five Isle Meadow door, the Rocket Warehouse's six trainers, GIDEON's SAPPHIRE and
    /// CELIO's machine: the Hoenn link with the champion save-warp flag and ONE InitRoamer, and CELIO's last two states. The flags, the
    /// scene variables and the passes are checked at each step.
    #[test]
    fn the_story_runs_from_the_tri_pass_to_the_hoenn_link() {
        let (field, core) = (Scripts::source(), Data::source());
        for rules in [Rules::firered(), Rules::modern()] {
            let mut state = State::new(&core, 42, 1234);
            state.rules = Some(rules);
            let mut roamers = 0;
            // The seed: CELIO's first scene gave the TRI-PASS and the Bill scene is done (scene 3); the player faces north.
            let tri_pass = core.ids["ITEM_TRI_PASS"];
            assert!(state.bag.add(&core, &mut state.events, tri_pass, 1));
            state.events.var_set(VAR_CELIO, 3).unwrap();
            state.events.var_set(0x800c, 2).unwrap();
            // Without the National POKeDEX he is still working on his machine; nothing is asked of the player; the cave is shut.
            let t = run(&field, &core, &mut state, CELIO, &[]);
            assert!(t.said(&field, "OneIsland_PokemonCenter_1F_Text_CelioImModifyingMyNetworkMachine"));
            assert_eq!((state.events.var_get(VAR_CELIO).unwrap(), state.events.var_get(VAR_MT_EMBER_EXTERIOR).unwrap()), (3, 0));
            assert!(run(&field, &core, &mut state, "MtEmber_Exterior_OnLoad", &[]).metatiles.is_empty(), "the cave is shut");
            // SV-2: with it he asks for a RUBY: his scene is 4 and Mt. Ember's 1.
            state.enable_national_pokedex().unwrap();
            let t = run(&field, &core, &mut state, CELIO, &[]);
            assert!(t.said(&field, "OneIsland_PokemonCenter_1F_Text_NeedsSpecialGemstone"));
            assert_eq!((state.events.var_get(VAR_CELIO).unwrap(), state.events.var_get(VAR_MT_EMBER_EXTERIOR).unwrap()), (4, 1));
            let t = run(&field, &core, &mut state, CELIO, &[]);
            assert!(t.said(&field, "OneIsland_PokemonCenter_1F_Text_TryingToFindGem"), "asked again he waits");
            // SV-3: the cave is open; the password scene; the two grunts, one and then the other; then they are gone.
            assert_eq!(run(&field, &core, &mut state, "MtEmber_Exterior_OnLoad", &[]).metatiles, vec![(42, 39)]);
            run(&field, &core, &mut state, "MtEmber_Exterior_EventScript_RocketPasswordScene", &[]);
            assert_eq!(state.events.var_get(VAR_MT_EMBER_EXTERIOR).unwrap(), 2);
            let t = run(&field, &core, &mut state, "MtEmber_Exterior_EventScript_Grunt1", &[]);
            assert_eq!(t.trainers, vec![GRUNT_43]);
            assert!(!t.said(&field, "MtEmber_Exterior_Text_WellRegroupDontStepInsideThere"), "one is left");
            let t = run(&field, &core, &mut state, "MtEmber_Exterior_EventScript_Grunt2", &[]);
            assert_eq!(t.trainers, vec![GRUNT_44]);
            assert!(t.said(&field, "MtEmber_Exterior_Text_WellRegroupDontStepInsideThere"));
            // The RUBY lies at the bottom of the path; picking it up is the one way to have it.
            assert!(!holds(&core, &state, "ITEM_RUBY"));
            run(&field, &core, &mut state, "MtEmber_RubyPath_B5F_EventScript_Ruby", &[]);
            assert!(holds(&core, &state, "ITEM_RUBY") && state.events.flag_get(FLAG_GOT_RUBY));
            // SV-5: CELIO puts it in his machine (the RUBY's metatile), asks the favour (YES), and swaps the passes. Islands 4 to 7 open.
            let t = run(&field, &core, &mut state, CELIO, &[true]);
            assert!(t.metatiles.contains(&(13, 4)));
            assert!(t.said(&field, "OneIsland_PokemonCenter_1F_Text_PassLetYouGetToAllIslands"));
            assert!(holds(&core, &state, "ITEM_RAINBOW_PASS") && !holds(&core, &state, "ITEM_RUBY") && !holds(&core, &state, "ITEM_TRI_PASS"));
            assert_eq!(state.events.var_get(VAR_CELIO).unwrap(), 5);
            assert!(state.events.flag_get(FLAG_SYS_SEVII_MAP_4567));
            assert!(!state.events.flag_get(FLAG_SYS_CAN_LINK_WITH_RS), "no link yet");
            // SV-4: the Meadow's door wants the password, which only the thief of the Sapphire Room says.
            let t = run(&field, &core, &mut state, "FiveIsland_Meadow_EventScript_WarehouseDoor", &[]);
            assert!(t.said(&field, "FiveIsland_Meadow_Text_EnteredPasswordAnotherNeeded") && !state.events.flag_get(FLAG_UNLOCKED_ROCKET_WAREHOUSE));
            let t = run(&field, &core, &mut state, "SixIsland_DottedHole_SapphireRoom_EventScript_Sapphire", &[]);
            assert_eq!(t.asked("ShakeScreen"), 1, "the thief lands with a shake");
            assert!(t.said(&field, "SixIsland_DottedHole_SapphireRoom_Text_SellToTeamRocketTellPassword"));
            assert!(state.events.flag_get(FLAG_LEARNED_YES_NAH_CHANSEY) && !holds(&core, &state, "ITEM_SAPPHIRE"), "the thief has it");
            run(&field, &core, &mut state, "FiveIsland_Meadow_EventScript_WarehouseDoor", &[]);
            assert!(state.events.flag_get(FLAG_UNLOCKED_ROCKET_WAREHOUSE));
            // The Warehouse: the cage is shut until the Rockets are beaten; the six trainers; then GIDEON gives the SAPPHIRE back.
            let t = run(&field, &core, &mut state, "FiveIsland_RocketWarehouse_EventScript_Cage", &[]);
            assert!(t.said(&field, "FiveIsland_RocketWarehouse_Text_ManyMonsLockedInPen"));
            let mut fought = Vec::new();
            for script in ["Grunt1", "Grunt2", "Grunt3", "Admin1", "Admin2"] {
                let t = run(&field, &core, &mut state, &format!("FiveIsland_RocketWarehouse_EventScript_{script}"), &[]);
                fought.extend(t.trainers);
                if script == "Admin1" {
                    assert!(t.metatiles.contains(&(26, 20)) && t.metatiles.contains(&(27, 20)), "the arrows come back on");
                }
            }
            assert_eq!(fought, WAREHOUSE[..5].to_vec());
            assert!(state.events.flag_get(FLAG_DEFEATED_ROCKETS_IN_WAREHOUSE));
            let t = run(&field, &core, &mut state, "FiveIsland_RocketWarehouse_EventScript_Cage", &[]);
            assert!(t.said(&field, "FiveIsland_RocketWarehouse_Text_PenUnlockedMonsFled"));
            assert!(!state.events.flag_get(FLAG_RECOVERED_SAPPHIRE));
            let t = run(&field, &core, &mut state, "FiveIsland_RocketWarehouse_EventScript_Gideon", &[]);
            assert_eq!(t.trainers, vec![WAREHOUSE[5]]);
            assert!(state.events.flag_get(FLAG_RECOVERED_SAPPHIRE) && holds(&core, &state, "ITEM_SAPPHIRE"));
            // SV-5, SV-6, SV-7: CELIO puts the SAPPHIRE in; the machine goes on; the link: the champion save-warp flag, the flags of the
            // Cerulean guard and Lorelei's house, scene 6, and the roamer called once.
            assert!(!state.champion_save_warp);
            let t = run(&field, &core, &mut state, CELIO, &[]);
            roamers += t.asked("InitRoamer");
            assert!(t.metatiles.contains(&(16, 4)) && t.metatiles.contains(&(14, 4)) && t.metatiles.contains(&(15, 4)), "the Sapphire and the two screens");
            assert!(!holds(&core, &state, "ITEM_SAPPHIRE"));
            assert!(state.champion_save_warp);
            assert_eq!(state.events.var_get(VAR_CELIO).unwrap(), 6);
            for flag in [FLAG_SYS_CAN_LINK_WITH_RS, FLAG_HIDE_CERULEAN_CAVE_GUARD, FLAG_HIDE_LORELEI_IN_HER_HOUSE] {
                assert!(state.events.flag_get(flag), "flag {flag:#x}");
            }
            // He wishes the player luck; leaving and coming back makes it scene 7, where he tells a fact of Bill's; the machine stays on.
            let t = run(&field, &core, &mut state, CELIO, &[]);
            roamers += t.asked("InitRoamer");
            assert!(t.said(&field, "OneIsland_PokemonCenter_1F_Text_WishYouBestOfLuck"));
            run(&field, &core, &mut state, "OneIsland_PokemonCenter_1F_OnTransition", &[]);
            assert_eq!(state.events.var_get(VAR_CELIO).unwrap(), 7);
            let t = run(&field, &core, &mut state, "OneIsland_PokemonCenter_1F_OnLoad", &[]);
            assert!(t.metatiles.contains(&(13, 4)) && t.metatiles.contains(&(16, 4)), "the machine as the link left it");
            let t = run(&field, &core, &mut state, CELIO, &[]);
            roamers += t.asked("InitRoamer");
            assert!(t.said(&field, "OneIsland_PokemonCenter_1F_Text_CelioHearingRumorsAboutYou"));
            assert_eq!(roamers, 1, "InitRoamer is called once, by the link");
        }
    }

    /// SV-8, LOSTELLE: the girl in the Berry Forest is rescued from the wild HYPNO at level 30 under both presets, thanks the player with
    /// an IAPAPA BERRY, calls him "Big guy" and goes home: her flags and the Game Corner's scene are FireRed's.
    #[test]
    fn a_girl_is_answered_and_called_as_one_and_an_old_save_is_the_boy_s() {
        let core = Data::source();
        let mut state = State::new(&core, 42, 1234);
        let written = serde_json::to_value(&state).unwrap();
        assert!(written.get("girl").is_none(), "a boy's save is written as before");
        let old: State = serde_json::from_value(written).unwrap();
        assert_eq!((old.girl, old.gender_answer()), (false, 0));
        state.girl = true;
        let back: State = serde_json::from_value(serde_json::to_value(&state).unwrap()).unwrap();
        assert_eq!((back.girl, back.gender_answer()), (true, 1));
        let mut strings: [String; 3] = Default::default();
        special("BufferBigGuyOrBigGirlString", &core, &mut state, &mut strings).unwrap();
        assert_eq!(strings[0], "Big girl", "strings.c gText_BigGirl");
    }

    #[test]
    fn lostelle_is_rescued_from_the_wild_hypno_level_30_under_both_presets() {
        let (field, core) = (Scripts::source(), Data::source());
        for rules in [Rules::firered(), Rules::modern()] {
            let mut state = State::new(&core, 42, 1234);
            state.rules = Some(rules);
            // The hidden state a new game starts with: she is in the forest, not at the Game Corner.
            state.events.flag_set(0x075);
            let t = run(&field, &core, &mut state, "ThreeIsland_BerryForest_EventScript_Lostelle", &[]);
            assert_eq!(t.wild, Some((core.ids["SPECIES_HYPNO"], 30, 0)));
            assert!(t.said(&field, "ThreeIsland_BerryForest_Text_HelpScaryPokemon") && t.said(&field, "ThreeIsland_BerryForest_Text_ThankYouHaveThis"));
            assert_eq!(t.strings[0], "Big guy", "BufferBigGuyOrBigGirlString: RED is a boy");
            assert!(holds(&core, &state, "ITEM_IAPAPA_BERRY"));
            assert_eq!(t.warps, 1, "home to the Game Corner");
            assert!(state.events.flag_get(0x2A3) && state.events.flag_get(0x07A) && !state.events.flag_get(0x075), "rescued, gone from the forest, at the Game Corner");
            assert_eq!(state.events.var_get(0x4079).unwrap(), 2);
        }
    }

    /// SV-8, SELPHY: the scene in the Lost Cave (her battle, the flags that move her home), the walk home in Resort Gorgeous, and her
    /// wish in the house: a seen kind with a reward; the steps that tire her; the kind shown at last, the butler's reward in the bag and
    /// the wish done (FLAG_TEMP_2 for this visit). Under both presets.
    #[test]
    fn selphy_is_found_walked_home_and_makes_her_wish() {
        let (field, core) = (Scripts::source(), Data::source());
        for rules in [Rules::firered(), Rules::modern()] {
            let mut state = State::new(&core, 42, 1234);
            state.rules = Some(rules);
            state.events.var_set(0x800c, 2).unwrap();
            // The hidden state: she is in the cave, not at the Resort, and not yet in her house.
            for hidden in [0x094, 0x095] {
                state.events.flag_set(hidden);
            }
            let t = run(&field, &core, &mut state, "FiveIsland_LostCave_Room10_EventScript_FindSelphyScene", &[]);
            assert_eq!(t.trainers, vec![606], "TRAINER_LADY_SELPHY");
            assert!(t.said(&field, "FiveIsland_LostCave_Room10_Text_MayIAskYouToTakeMeHome") && t.warps == 1);
            assert!(state.events.flag_get(0x093) && !state.events.flag_get(0x094), "out of the cave, at the Resort");
            assert_eq!((state.events.var_get(0x4083).unwrap(), state.events.var_get(0x4084).unwrap()), (1, 1));
            run(&field, &core, &mut state, "FiveIsland_ResortGorgeous_EventScript_SelphyReturnHomeScene", &[]);
            assert_eq!(state.events.var_get(0x4084).unwrap(), 2);
            assert!(!state.events.flag_get(0x095), "she is in her house");
            // Her wish: the one kind the player has seen.
            let pikachu = core.ids["SPECIES_PIKACHU"];
            state.pokedex.set_seen(pikachu, 0).unwrap();
            let selphy = "FiveIsland_ResortGorgeous_House_EventScript_Selphy";
            let t = run(&field, &core, &mut state, selphy, &[]);
            assert!(t.said(&field, "FiveIsland_ResortGorgeous_House_Text_PleaseHearMyWish") && t.said(&field, "FiveIsland_ResortGorgeous_House_Text_WishToSeeMonPlease"));
            assert_eq!(t.strings[0], core.species_label(pikachu));
            assert_eq!(state.events.var_get(VAR_RESORT_GORGEOUS_REQUESTED_MON).unwrap(), pikachu);
            // She is tired of waiting after 250 steps and asks again.
            for _ in 0..WISH_STEPS {
                resort_step(&mut state).unwrap();
            }
            assert_eq!(state.events.var_get(VAR_RESORT_GORGEOUS_REQUESTED_MON).unwrap(), 0xFFFF);
            let t = run(&field, &core, &mut state, selphy, &[]);
            assert!(t.said(&field, "FiveIsland_ResortGorgeous_House_Text_OhImTiredOfWaiting"));
            assert_eq!(state.events.var_get(VAR_RESORT_GORGEOUS_REQUESTED_MON).unwrap(), pikachu);
            // The player brings it: the butler's reward comes, the wish is done.
            let mon = Pokemon::create(&core, &mut state.rng, pikachu, 5, 31, Some(0), crate::core::OtId::Player, state.trainer_id).unwrap();
            state.party.push(mon);
            let reward = state.events.var_get(VAR_RESORT_GORGEOUS_REWARD).unwrap();
            let t = run(&field, &core, &mut state, selphy, &[]);
            assert!(t.said(&field, "FiveIsland_ResortGorgeous_House_Text_MonYouCaughtForMeThankYou"));
            assert!(state.bag.has(&core, reward, 1), "the reward {reward}");
            assert_eq!(state.events.var_get(VAR_RESORT_GORGEOUS_REQUESTED_MON).unwrap(), 0);
            assert!(state.events.flag_get(2), "SHOWN_REQUESTED_MON (FLAG_TEMP_2)");
            let t = run(&field, &core, &mut state, selphy, &[]);
            assert!(t.said(&field, "FiveIsland_ResortGorgeous_House_Text_SelphyWishYouBestOfLuck"));
        }
    }

    /// SV-9: the Egg Gentleman gives the TOGEPI egg to a player whose lead POKeMON is at the highest friendship, once: an egg in the team,
    /// level 5, his own; with a full team he says so and gives it on the next visit; once given he only talks.
    #[test]
    fn the_egg_gentleman_gives_the_togepi_egg_once() {
        let (field, core) = (Scripts::source(), Data::source());
        let man = "FiveIsland_WaterLabyrinth_EventScript_EggGentleman";
        for rules in [Rules::firered(), Rules::modern()] {
            let mut state = State::new(&core, 42, 1234);
            state.rules = Some(rules);
            let rattata = core.ids["SPECIES_RATTATA"];
            let mut mon = Pokemon::create(&core, &mut state.rng, rattata, 5, 31, Some(0), crate::core::OtId::Player, state.trainer_id).unwrap();
            mon.friendship = 100;
            state.party.push(mon);
            let t = run(&field, &core, &mut state, man, &[]);
            assert!(t.said(&field, "FiveIsland_WaterLabyrinth_Text_HmmISeeIsee") && state.party.len() == 1, "a lead that is not fond of the player gets nothing");
            state.party[0].friendship = 255;
            let t = run(&field, &core, &mut state, man, &[]);
            assert!(t.said(&field, "FiveIsland_WaterLabyrinth_Text_ReceivedEggFromMan"));
            assert_eq!(state.party.len(), 2);
            let egg = &state.party[1];
            assert!(egg.is_egg && egg.species == core.ids["SPECIES_TOGEPI"] && egg.level == 5 && egg.ot_id == state.trainer_id);
            assert!(state.events.flag_get(0x2DA), "FLAG_GOT_TOGEPI_EGG");
            run(&field, &core, &mut state, man, &[]);
            assert_eq!(state.party.len(), 2, "once");
        }
    }

    /// SV-1: the scene items are key items of the game's data: in the KEY ITEMS pocket, the player cannot toss them, FireRed's names,
    /// and each is the one item of its number (the TOWN MAP too).
    #[test]
    fn the_scene_items_are_key_items() {
        let data = Data::source();
        for (name, english) in [("ITEM_RUBY", "RUBY"), ("ITEM_SAPPHIRE", "SAPPHIRE"), ("ITEM_TRI_PASS", "TRI-PASS"), ("ITEM_RAINBOW_PASS", "RAINBOW PASS"), ("ITEM_TOWN_MAP", "TOWN MAP")] {
            let id = data.ids[name];
            assert_eq!(data.pocket(id), Some(1), "{name}: KEY ITEMS");
            assert_eq!(data.items[&id].fields["english"], english);
            assert_eq!(data.items[&id].fields["importance"], 1, "{name}: not to be tossed");
        }
        let mut state = State::new(&data, 42, 1234);
        for name in ["ITEM_RUBY", "ITEM_SAPPHIRE", "ITEM_TRI_PASS", "ITEM_RAINBOW_PASS"] {
            let id = data.ids[name];
            assert!(state.bag.add(&data, &mut state.events, id, 1), "{name} fits");
            assert!(state.bag.has(&data, id, 1));
        }
    }

    /// SV-6: SetPostgameFlags sets the champion save-warp flag and nothing else; a save from before it loads with the flag off.
    #[test]
    fn the_postgame_flags_set_the_champion_save_warp_and_only_that() {
        let (data, mut state) = game();
        let mut strings: [String; 3] = Default::default();
        let before = serde_json::to_value(&state).unwrap();
        assert!(!state.champion_save_warp && before.get("champion_save_warp").is_none(), "off, and not written while off");
        assert_eq!(special("SetPostgameFlags", &data, &mut state, &mut strings).unwrap(), None);
        assert!(state.champion_save_warp);
        let mut after = serde_json::to_value(&state).unwrap();
        assert_eq!(after["champion_save_warp"], true);
        after.as_object_mut().unwrap().remove("champion_save_warp");
        assert_eq!(after, before, "nothing else changed");
    }

    /// SV-8: Selphy's wish. A kind the player has seen is asked for, with its reward (a LUXURY BALL or a deluxe one); its name is in
    /// gStringVar1; asked again while it waits the same kind stays; 250 steps spend it (0xFFFF) and the next ask draws another.
    #[test]
    fn selphy_asks_for_a_seen_kind_and_tires_of_waiting_after_250_steps() {
        let (data, mut state) = game();
        let mut strings: [String; 3] = Default::default();
        let seen = [data.ids["SPECIES_PIKACHU"], data.ids["SPECIES_ZUBAT"], data.ids["SPECIES_TREECKO"]];
        for s in seen {
            state.pokedex.set_seen(s, 0).unwrap();
        }
        special("SampleResortGorgeousMonAndReward", &data, &mut state, &mut strings).unwrap();
        let wished = state.events.var_get(VAR_RESORT_GORGEOUS_REQUESTED_MON).unwrap();
        assert!(seen.contains(&wished), "a seen kind: {wished}");
        assert_eq!(strings[0], data.species_label(wished));
        let reward = state.events.var_get(VAR_RESORT_GORGEOUS_REWARD).unwrap();
        let allowed: Vec<u16> = std::iter::once("ITEM_LUXURY_BALL").chain(DELUXE_REWARDS).map(|n| data.ids[n]).collect();
        assert!(allowed.contains(&reward), "{reward}");
        special("SampleResortGorgeousMonAndReward", &data, &mut state, &mut strings).unwrap();
        assert_eq!(state.events.var_get(VAR_RESORT_GORGEOUS_REQUESTED_MON).unwrap(), wished, "the wish stands");
        for _ in 0..WISH_STEPS - 1 {
            resort_step(&mut state).unwrap();
        }
        assert_eq!(state.events.var_get(VAR_RESORT_GORGEOUS_REQUESTED_MON).unwrap(), wished, "249 steps: still waiting");
        resort_step(&mut state).unwrap();
        assert_eq!(state.events.var_get(VAR_RESORT_GORGEOUS_REQUESTED_MON).unwrap(), 0xFFFF, "the 250th spends it");
        assert_eq!(state.events.var_get(VAR_RESORT_GORGEOUS_STEP_COUNTER).unwrap(), 0);
        // With no wish the steps count for nothing.
        state.events.var_set(VAR_RESORT_GORGEOUS_REQUESTED_MON, 0).unwrap();
        resort_step(&mut state).unwrap();
        assert_eq!(state.events.var_get(VAR_RESORT_GORGEOUS_STEP_COUNTER).unwrap(), 0);
    }

    /// SV-9: giveegg makes a level 5 TOGEPI egg that cannot battle and is the player's own; an egg is not its kind to the party checks.
    #[test]
    fn the_gift_egg_is_an_egg_in_the_team_with_the_players_id() {
        let (data, mut state) = game();
        let togepi = data.ids["SPECIES_TOGEPI"];
        assert_eq!(give_egg(&data, &mut state, togepi).unwrap(), 0, "to the team");
        let egg = state.party.last().unwrap();
        assert!(egg.is_egg && egg.species == togepi && egg.level == 5 && egg.hp == 0 && egg.ot_id == state.trainer_id);
        assert_eq!(egg.poke_ball, data.ids["ITEM_POKE_BALL"]);
        assert!(!state.pokedex.seen(togepi), "an egg is not registered");
        let mut strings: [String; 3] = Default::default();
        state.events.var_set(0x8004, togepi).unwrap();
        assert_eq!(special("DoesPlayerPartyContainSpecies", &data, &mut state, &mut strings).unwrap(), Some(0), "an egg is SPECIES_EGG");
        assert_eq!(special("PlayerPartyContainsSpeciesWithPlayerID", &data, &mut state, &mut strings).unwrap(), Some(0));
        state.party.last_mut().unwrap().is_egg = false;
        assert_eq!(special("DoesPlayerPartyContainSpecies", &data, &mut state, &mut strings).unwrap(), Some(1));
        assert_eq!(special("PlayerPartyContainsSpeciesWithPlayerID", &data, &mut state, &mut strings).unwrap(), Some(1));
        state.party.last_mut().unwrap().ot_id ^= 1;
        assert_eq!(special("PlayerPartyContainsSpeciesWithPlayerID", &data, &mut state, &mut strings).unwrap(), Some(0), "somebody else's TOGEPI");
        // A full team sends it to a box.
        while state.party.len() < 6 {
            let mon = Pokemon::create(&data, &mut state.rng, data.ids["SPECIES_RATTATA"], 5, 31, Some(0), OtId::Player, state.trainer_id).unwrap();
            state.party.push(mon);
        }
        assert_eq!(give_egg(&data, &mut state, togepi).unwrap(), 1, "to a box");
    }
}
