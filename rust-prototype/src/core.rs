//! Source-port foundation. New behaviour UNVERIFIED against original C.
//! Semantic native storage; not GBA encrypted BoxPokemon or .sav compatibility.
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path};

#[derive(Deserialize)]
pub struct Species {
    pub base: [u16; 6],
    pub growth: usize,
    pub friendship: u8,
    pub abilities: [u8; 2],
    pub learnset: Vec<[u16; 2]>,
    pub fields: HashMap<String, String>,
    /// National Pokédex number (0 where the data has none).
    #[serde(default)]
    pub dex: u16,
    /// Height in decimetres and weight in hectograms (pokedex_entries.h).
    #[serde(default)]
    pub height_dm: u16,
    #[serde(default)]
    pub weight_hg: u16,
    /// FireRed's evolutions (evolution.h): method, its level or item, target kind (BL-3010).
    #[serde(default)]
    pub evolutions: Vec<(String, u16, u16)>,
}
/// IsOtherTrainer (pokemon.c 5974-5990), THE test of "not the player's": the original trainer's number differs from the player's,
/// or (the same number) its name does. A Pokemon with no name of its own (`ot_name` None) carries the player's.
pub fn is_other_trainer(ot_id: u32, ot_name: Option<&str>, trainer_id: u32, player_name: &str) -> bool {
    ot_id != trainer_id || ot_name.is_some_and(|name| name != player_name)
}
/// SHINY_ODDS (include/constants/pokemon.h 185): a Pokemon is shiny when its shiny value is under this, of 65,536: 1 in 8,192.
pub const SHINY_ODDS: u32 = 8;
/// SH-1: today's games' odds under the MODERN preset (`Rules::shiny_odds`): 16 of 65,536, 1 in 4,096.
pub const SHINY_ODDS_MODERN: u32 = 16;
/// The odds this game's rules say, kept where every shiny test reads them (the one function `is_shiny`); the session sets it
/// from the save's rules each frame (`set_shiny_odds`). FireRed's until a game says otherwise.
static SHINY_ODDS_NOW: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(SHINY_ODDS);
/// The rules' shiny odds, set by the session (SH-1).
pub fn set_shiny_odds(odds: u32) {
    SHINY_ODDS_NOW.store(odds, std::sync::atomic::Ordering::Relaxed);
}
/// GET_SHINY_VALUE (include/pokemon.h 282): the trainer id's two halves and the personality's two halves, exclusive-or'd.
pub fn shiny_value(ot_id: u32, personality: u32) -> u32 {
    (ot_id >> 16) ^ (ot_id & 0xFFFF) ^ (personality >> 16) ^ (personality & 0xFFFF)
}
/// IsShinyOtIdPersonality (pokemon.c 6062) under `odds`.
pub fn is_shiny_under(ot_id: u32, personality: u32, odds: u32) -> bool {
    shiny_value(ot_id, personality) < odds
}
/// SH-1, THE shiny test every part of the game uses (battle, field, team, Summary): FireRed's under the rules' odds.
pub fn is_shiny(ot_id: u32, personality: u32) -> bool {
    is_shiny_under(ot_id, personality, SHINY_ODDS_NOW.load(std::sync::atomic::Ordering::Relaxed))
}
/// One row of FireRed's in-game trade table (src/data/ingame_trades.h, struct InGameTrade in trade_scene.c), FireRed's side of every
/// conditional (tools/import_core.py), by the trade's number (constants/trade.h INGAME_TRADE_*). Species and item are core ids.
/// `conditions` (the contest conditions in C's order COOL, BEAUTY, CUTE, SMART, TOUGH), `sheen` and `mail_num` are the file's own;
/// the game has no contests, so nothing reads those; `mail_num` picks the mail the Pokemon holds (`mail::in_game_trade_mail`).
#[derive(Clone, Debug, Deserialize)]
pub struct InGameTrade {
    pub key: String,
    pub nickname: String,
    pub species: u16,
    pub ivs: [u8; 6],
    pub ability_num: u8,
    pub ot_id: u32,
    pub conditions: [u8; 5],
    pub personality: u32,
    pub held_item: u16,
    pub mail_num: u8,
    pub ot_name: String,
    pub ot_female: bool,
    pub sheen: u8,
    pub requested_species: u16,
    /// FV-3: the form the row gives (0, the Kanto form, for all nine of FireRed's) and the form it asks for. An Alolan
    /// trader (forms.rs) asks for the Kanto form of a kind and gives its Alolan one.
    #[serde(default)]
    pub form: u8,
    #[serde(default)]
    pub requested_form: u8,
}
/// PlayTrainerEncounterMusic's switch (battle_setup.c), as imported: the song of each kind of encounter music.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct EncounterSongs {
    pub kinds: HashMap<String, u16>,
    pub default: u16,
}

/// A FireRed trainer (trainers.h, trainer_parties.h; BL-2951): class and name as the battle text shows
/// them, single or double battle, the prize's base, and the party: kind, level, IV (0-255), held item,
/// moves (empty: the kind's default level-up moves).
#[derive(Clone, Debug, Deserialize)]
pub struct Trainer {
    pub key: String,
    /// FireRed's trainerPic (TRAINER_PIC_BUG_CATCHER): the picture that draws the trainer in a battle.
    #[serde(default)]
    pub pic: String,
    pub cls: String,
    pub name: String,
    pub double: bool,
    pub female: bool,
    pub money: u16,
    /// FireRed's encounterMusic_gender kind (TRAINER_ENCOUNTER_MUSIC_MALE): which song he plays when he spots the player.
    #[serde(default)]
    pub encounter: String,
    pub party: Vec<(u16, u8, u8, u16, Vec<u16>)>,
    /// FireRed's `.items` (trainers.h): what the trainer may use in a battle (TA-13); data made before this field has none.
    #[serde(default)]
    pub items: Vec<u16>,
}
/// What a trainer's class makes of his battle's music (pokemon.c GetBattleBGM and battle_main.c's win music, both by trainerClass): the Champion's own
/// song, the Gym Leaders' and the Elite Four's, or the ordinary trainer's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FoeRank {
    #[default]
    Ordinary,
    Leader,
    EliteFour,
    Champion,
}
impl Trainer {
    /// The rank of the trainer's class, read from the class the imported data holds (`cls`, FireRed's trainer_class_names.h: LEADER, ELITE FOUR, CHAMPION).
    pub fn rank(&self) -> FoeRank {
        match self.cls.as_str() {
            "LEADER" => FoeRank::Leader,
            "ELITE FOUR" => FoeRank::EliteFour,
            "CHAMPION" => FoeRank::Champion,
            _ => FoeRank::Ordinary,
        }
    }
    /// GetTrainerMoneyToGive: the class's base times the last Pokémon's level times 4, twice that in a
    /// double battle.
    pub fn prize(&self) -> u32 {
        let last = self.party.last().map_or(0, |m| u32::from(m.1));
        u32::from(self.money) * last * 4 * if self.double { 2 } else { 1 }
    }
    /// The battle text's name for the trainer, {B_TRAINER1_CLASS} {B_TRAINER1_NAME} ("BUG CATCHER RICK"). A RIVAL or
    /// CHAMPION class is named by the player's rival (`rival`, State::rival_name), not by its own data
    /// (battle_message.c 2077-2081: PLACEHOLDER_ID_RIVAL): "RIVAL BLUE".
    pub fn label(&self, rival: &str) -> String {
        let name = if matches!(self.cls.as_str(), "RIVAL" | "CHAMPION") { rival } else { self.name.as_str() };
        format!("{} {}", self.cls, name)
    }
    /// The party's personalities as CreateNPCTrainerParty makes them: 0x88 (0x78 for a female trainer)
    /// plus, shifted left 8, a hash of the trainer's name and every kind's name so far, in FireRed's
    /// character codes.
    pub fn personalities(&self, kind_name: impl Fn(u16) -> String) -> Vec<u32> {
        let mut hash: u32 = self.name.chars().map(gba_char).sum();
        self.party
            .iter()
            .map(|m| {
                hash += kind_name(m.0).chars().map(gba_char).sum::<u32>();
                (if self.female { 0x78 } else { 0x88 }) + (hash << 8)
            })
            .collect()
    }
}
/// FireRed's character code for a character of a name (charmap.txt): letters, digits, space and the
/// marks names use.
pub fn gba_char(c: char) -> u32 {
    match c {
        ' ' => 0x00,
        'é' => 0x1B,
        '0'..='9' => 0xA1 + (c as u32 - '0' as u32),
        '!' => 0xAB,
        '?' => 0xAC,
        '.' => 0xAD,
        '-' => 0xAE,
        '\'' => 0xB4,
        '♂' => 0xB5,
        '♀' => 0xB6,
        'A'..='Z' => 0xBB + (c as u32 - 'A' as u32),
        'a'..='z' => 0xD5 + (c as u32 - 'a' as u32),
        _ => 0,
    }
}
#[derive(Deserialize)]
pub struct Move {
    pub pp: u8,
    pub fields: HashMap<String, String>,
}
#[derive(Deserialize)]
pub struct Item {
    pub pocket: String,
    #[serde(flatten)]
    pub fields: HashMap<String, serde_json::Value>,
}
#[derive(Deserialize)]
pub struct Data {
    pub revision: String,
    pub species: HashMap<u16, Species>,
    pub moves: HashMap<u16, Move>,
    pub items: HashMap<u16, Item>,
    pub ids: HashMap<String, u16>,
    pub natures: Vec<[i16; 5]>,
    pub experience: Vec<Vec<u32>>,
    /// The words of the summary and learning screens (BL-2978), from the decompilation's text.
    #[serde(default)]
    pub text: Text,
    /// FireRed's item effect table (gItemEffectTable, item_effects.h) by item: the bytes of each row, as
    /// PokemonUseItemEffects reads them. An item with no row has no effect (`item_use`).
    #[serde(default)]
    pub item_effects: HashMap<u16, Vec<u8>>,
    /// Which TMs and HMs a kind can learn (sTMHMLearnsets, tmhm_learnsets.h): a bit per machine, the first 32 in the first
    /// word. A kind with no bit has no entry.
    #[serde(default)]
    pub tmhm_learnsets: HashMap<u16, [u32; 2]>,
    /// Which move tutors a kind can learn from (sTutorLearnsets, tutor_learnsets.h): a bit per tutor number (the order of `tutor_moves`).
    /// A kind with no bit has no entry.
    #[serde(default)]
    pub tutor_learnsets: HashMap<u16, u16>,
    /// The move each tutor number teaches (sTutorMoves, tutor_learnsets.h): MEGA PUNCH 0, SWORDS DANCE 1 ... SUBSTITUTE 14.
    #[serde(default)]
    pub tutor_moves: Vec<u16>,
    /// FireRed's trainers by trainer number (BL-2951).
    #[serde(default)]
    pub trainers: HashMap<String, Trainer>,
    /// The VS SEEKER's table (vs_seeker.c sRematches, VS-6): 221 rows of six trainer numbers, SKIP (0xFFFF) or 0 for none.
    #[serde(default)]
    pub rematches: Vec<[u16; 6]>,
    /// PlayTrainerEncounterMusic's switch (battle_setup.c): the song of each kind of encounter music, and the default.
    #[serde(default)]
    pub encounter_songs: EncounterSongs,
    /// The moves of TM01 to HM08 in item order (sTMHMMoves, data/party_menu.h 1197).
    #[serde(default)]
    pub tm_moves: Vec<u16>,
    /// FireRed's in-game trades, by trade number (sInGameTrades): what each asks and gives.
    #[serde(default)]
    pub in_game_trades: Vec<InGameTrade>,
    /// gSpeciesNames (species_names.h) by species: the names FireRed's own texts say ("MR. MIME").
    #[serde(default)]
    pub species_labels: HashMap<u16, String>,
    /// The FAME CHECKER's sixteen people, their facts and the scripts that unlock them (fame_checker.rs; tools/import_fame.py).
    #[serde(default)]
    pub fame: crate::fame_checker::FameData,
    /// Every list a script asks (script_menu.c's multichoice sets and field_specials.c's ListMenu lists), rows as FireRed's
    /// build shows them: tools/import_core.py, choice_list.rs.
    #[serde(default)]
    pub choice_lists: crate::choice_list::Lists,
    /// The egg moves of every kind and the egg's colours (breeding.rs; tools/import_core.py).
    #[serde(default)]
    pub breeding: crate::breeding::Tables,
    /// E-2 and E-2b (D-308 point 2, D-360): the kinds' base stats and types and the moves' type, power and accuracy
    /// are Modern's (`use_modern_numbers`); FireRed's own are kept here meanwhile, to go back to.
    #[serde(skip)]
    pub modern_numbers: bool,
    #[serde(skip)]
    firered_species: HashMap<u16, ([u16; 6], Option<String>)>,
    #[serde(skip)]
    firered_moves: HashMap<u16, Vec<(String, Option<String>)>>,
    /// MP-1: FireRed's base PP of each move whose PP Modern's numbers changed, to go back to.
    #[serde(skip)]
    firered_pp: HashMap<u16, u8>,
    /// MA-W (MM-13): the newest games' level-up lists for the kinds numbered 1 to 386 (D-1277) (added_moves::add_to), read under MODERN
    /// BATTLES only (`level_up_moves`).
    #[serde(skip)]
    pub modern_learnsets: HashMap<u16, Vec<[u16; 2]>>,
    /// FV-1: the Alolan forms (forms.rs), by kind and form: their base stats, types, abilities and level-up lists.
    #[serde(skip)]
    pub forms: crate::forms::Forms,
}
/// FireRed's names and descriptions: moves by id (as a string key, as JSON keeps them), abilities and
/// natures by index.
#[derive(Deserialize, Default)]
pub struct Text {
    #[serde(default)]
    pub move_names: HashMap<String, String>,
    #[serde(default)]
    pub move_descriptions: HashMap<String, String>,
    #[serde(default)]
    pub ability_names: Vec<String>,
    #[serde(default)]
    pub ability_descriptions: Vec<String>,
    #[serde(default)]
    pub nature_names: Vec<String>,
    /// The Pokédex's category and FireRed's entry text, by National Pokédex number (BL-2981).
    #[serde(default)]
    pub dex_categories: HashMap<String, String>,
    #[serde(default)]
    pub dex_descriptions: HashMap<String, String>,
    /// FireRed's words for using an item (party_menu.c, battle_message.c), raw as written (`item_use::words`).
    #[serde(default)]
    pub item_words: HashMap<String, String>,
    /// bufferstdstring's words (gStdStringPtrs, script_menu.c 574), by STDSTRING_ number, FireRed's own.
    #[serde(default)]
    pub std_strings: Vec<String>,
}
impl Text {
    pub fn move_name(&self, id: u16) -> Option<&str> {
        self.move_names.get(&id.to_string()).map(String::as_str)
    }
    pub fn move_description(&self, id: u16) -> Option<&str> {
        self.move_descriptions.get(&id.to_string()).map(String::as_str)
    }
}
impl Data {
    /// A kind's name as FireRed's texts say it (gSpeciesNames, species_names.h: "MR. MIME", "FARFETCH'D", "NIDORAN" with its sign):
    /// the ONE table every place that shows a kind's name reads. A kind the table has no row for: its id's own name.
    pub fn species_label(&self, species: u16) -> String {
        self.species_labels.get(&species).cloned().unwrap_or_else(|| self.species_id_name(species))
    }
    /// A kind's name from its id ("SPECIES_NIDORAN_F" -> "NIDORAN F"): a key and a spelling for what is not shown, never a shown name.
    pub fn species_id_name(&self, species: u16) -> String {
        self.ids
            .iter()
            .find(|(k, v)| **v == species && k.starts_with("SPECIES_"))
            .map_or_else(|| format!("#{species}"), |(k, _)| k.trim_start_matches("SPECIES_").replace('_', " "))
    }
    /// CanMonLearnTMHM (pokemon.c 5722): whether the kind can learn machine `tm` (0 is TM01, 50 is HM01).
    pub fn can_learn_tmhm(&self, species: u16, tm: usize) -> bool {
        let Some(words) = self.tmhm_learnsets.get(&species) else { return false };
        tm < 64 && words[tm / 32] & (1 << (tm % 32)) != 0
    }
    /// CanLearnTutorMove (party_menu.c 1907): whether the kind can learn the move of tutor number `tutor` (0 is MEGA PUNCH, 9 SOFTBOILED;
    /// 15 to 17 are Cape Brink's, FireRed's own three kinds: see `can_learn_tutor_as`).
    pub fn can_learn_tutor(&self, species: u16, tutor: usize) -> bool {
        self.can_learn_tutor_as(species, tutor, false)
    }
    /// CanLearnTutorMove with the Cape Brink tutor's lines by preset (SV-16, SV-17): `ultimate_finals` is `Rules::ultimate_finals`; FireRed's
    /// own is FRENZY PLANT for VENUSAUR, BLAST BURN for CHARIZARD, HYDRO CANNON for BLASTOISE (party_menu.c 1907-1930), Modern's all nine finals.
    pub fn can_learn_tutor_as(&self, species: u16, tutor: usize, ultimate_finals: bool) -> bool {
        if (MOVETUTOR_FRENZY_PLANT..=MOVETUTOR_HYDRO_CANNON).contains(&tutor) {
            return self.cape_brink_tutor_of(species, ultimate_finals) == Some(tutor);
        }
        self.tutor_learnsets.get(&species).is_some_and(|bits| tutor < 16 && bits & (1 << tutor) != 0)
    }
    /// Which Cape Brink tutor number (15 FRENZY PLANT, 16 BLAST BURN, 17 HYDRO CANNON) teaches the kind: FireRed's three (the sCapeBrinkCompatibleSpecies of
    /// field_specials.c 2213-2217), or under Modern the grass, fire and water starters' finals of all three regions (SV-17).
    pub fn cape_brink_tutor_of(&self, species: u16, ultimate_finals: bool) -> Option<usize> {
        let lines: &[&[&str]; 3] = if ultimate_finals { &BRINK_MODERN } else { &BRINK_FIRERED };
        lines.iter().position(|kinds| kinds.iter().any(|k| self.ids.get(*k) == Some(&species))).map(|i| MOVETUTOR_FRENZY_PLANT + i)
    }
    /// GetTutorMove (party_menu.c 1895): the move tutor number `tutor` teaches (15 to 17: Cape Brink's three).
    pub fn tutor_move(&self, tutor: usize) -> Option<u16> {
        match tutor {
            MOVETUTOR_FRENZY_PLANT => self.ids.get("MOVE_FRENZY_PLANT").copied(),
            MOVETUTOR_BLAST_BURN => self.ids.get("MOVE_BLAST_BURN").copied(),
            MOVETUTOR_HYDRO_CANNON => self.ids.get("MOVE_HYDRO_CANNON").copied(),
            _ => self.tutor_moves.get(tutor).copied(),
        }
    }
    /// ItemIdToBattleMoveId (party_menu.c 4717) for a TM or HM: its move; None for any other item.
    pub fn tm_hm_move(&self, item: u16) -> Option<u16> {
        let first = *self.ids.get("ITEM_TM01")?;
        item.checked_sub(first).and_then(|i| self.tm_moves.get(usize::from(i)).copied())
    }
    /// CalculatePPWithBonus (pokemon.c): the maximum PP of `move_id` in move slot `slot` with its PP UPs, by the base PP
    /// of these numbers (the rules'); 0 for no move.
    pub fn max_pp(&self, move_id: u16, pp_bonuses: u8, slot: usize) -> u8 {
        let base = self.moves.get(&move_id).map_or(0, |m| u16::from(m.pp));
        let ups = u16::from((pp_bonuses >> (2 * slot)) & 3);
        (base + base * 20 * ups / 100) as u8
    }
    /// The song a trainer plays when he spots the player (battle_setup.c PlayTrainerEncounterMusic): the song of his kind of
    /// encounter music, FireRed's default for a kind the switch does not name. None for a trainer the data does not hold.
    pub fn encounter_song(&self, trainer: u16) -> Option<u16> {
        let t = self.trainers.get(&trainer.to_string())?;
        Some(self.encounter_songs.kinds.get(&t.encounter).copied().unwrap_or(self.encounter_songs.default))
    }
    pub fn source() -> Self {
        let mut data: Self = serde_json::from_str(&crate::made(include_str!(concat!(env!("FR3D_DATA_DIR"), "/core.json")))).expect("pinned core tables");
        // MA-W: the moves Modern adds, numbered above FireRed's 354, and Let's Go's learn lists.
        crate::added_moves::add_to(&mut data).expect("Modern's added moves");
        // MG-3: the KEY STONE and the 15 Mega Stones.
        crate::mega::add_items(&mut data).expect("the Mega Stones");
        // FV-1: the Alolan forms and their traders, after the moves their level-up lists name.
        crate::forms::add_to(&mut data).expect("The Alolan forms");
        // 0.16.0: the LINKING CORD (added_items.rs).
        crate::added_items::add_to(&mut data).expect("the added items");
        // 0.17.x (PX-4): the Game Corner's prize list with PINSIR beside SCYTHER.
        crate::added_items::add_prize_list(&mut data).expect("the prize list");
        // 0.25.0 (D-540): MELTAN and MELMETAL, kinds of their own past FireRed's 439 (added_species.rs).
        crate::added_species::add_to(&mut data).expect("MELTAN and MELMETAL");
        // 0.25.0 (MT-3): the 145 Master Trainers' battle rows (master_trainers.rs), after the moves and kinds they name.
        crate::master_trainers::add_to(&mut data).expect("the Master Trainers");
        data
    }
    /// MA-W (MM-13): a kind's level-up list under the rules this data follows (`modern_numbers`, the save's MODERN
    /// BATTLES row, Session::follow_rules): under MODERN BATTLES a kind numbered 1 to 386 learns by the newest games' list it has
    /// (D-457, D-1277); otherwise FireRed's own list, unchanged. In the list's order, by level.
    pub fn level_up_moves(&self, species: u16) -> &[[u16; 2]] {
        if self.modern_numbers {
            if let Some(list) = self.modern_learnsets.get(&species) {
                return list;
            }
        }
        self.species.get(&species).map_or(&[], |s| s.learnset.as_slice())
    }
    /// E-2 and E-2b (D-308 point 2, D-360): Modern's numbers from Modern's table, or FireRed's, as a game's rules say:
    /// every kind's base stats and types (battle::modern_base, modern_kind_types), every move's type, power and
    /// accuracy (battle::modern_numbers; a power its effect works out stays FireRed's, as in Data::with_modern_numbers).
    /// So the stats a Pokemon is given (Pokemon::recalculate), the Summary and the moves screen are the rules' own. PP
    /// stays FireRed's here (MP-1, PP following the rules, is 0.8.1's). A kind or move Modern's table does not hold
    /// (FireRed's placeholders between CELEBI and TREECKO, the egg) keeps FireRed's.
    pub fn use_modern_numbers(&mut self, modern: bool) {
        if modern == self.modern_numbers {
            return;
        }
        if modern {
            let names: HashMap<u16, &str> = self.ids.iter().filter_map(|(k, v)| k.strip_prefix("SPECIES_").map(|n| (*v, n))).collect();
            for (id, species) in &mut self.species {
                let Some(name) = names.get(id) else { continue };
                let (Some(base), Some(types)) = (crate::battle::modern_base(name), crate::battle::modern_kind_types(name)) else { continue };
                self.firered_species.insert(*id, (species.base, species.fields.get("types").cloned()));
                species.base = base;
                species.fields.insert("types".into(), format!("{{{}, {}}}", types[0], types[1]));
            }
            let moves: HashMap<u16, &str> = self.ids.iter().filter(|(k, _)| k.starts_with("MOVE_")).map(|(k, v)| (*v, k.as_str())).collect();
            for (id, mv) in &mut self.moves {
                let Some((power, accuracy, pp, move_type, _)) = moves.get(id).filter(|k| **k != "MOVE_NONE").and_then(|k| crate::battle::modern_numbers(k)) else { continue };
                let keys = ["type", "power", "accuracy", "pp"];
                self.firered_moves.insert(*id, keys.iter().map(|k| (k.to_string(), mv.fields.get(*k).cloned())).collect());
                let firered_power = mv.fields.get("power").and_then(|v| v.trim().parse::<u16>().ok()).unwrap_or(0);
                let power = if power == 0 && firered_power != 0 { firered_power } else { power };
                mv.fields.insert("power".into(), power.to_string());
                mv.fields.insert("accuracy".into(), accuracy.to_string());
                // MP-1: the move's PP is the rules' (the table's, as Data::with_modern_numbers gives the battle).
                self.firered_pp.insert(*id, mv.pp);
                mv.pp = pp;
                mv.fields.insert("pp".into(), pp.to_string());
                if let Some(t) = move_type {
                    mv.fields.insert("type".into(), t.to_string());
                }
            }
        } else {
            for (id, (base, types)) in self.firered_species.drain() {
                if let Some(species) = self.species.get_mut(&id) {
                    species.base = base;
                    match types {
                        Some(t) => species.fields.insert("types".into(), t),
                        None => species.fields.remove("types"),
                    };
                }
            }
            for (id, pp) in self.firered_pp.drain() {
                if let Some(mv) = self.moves.get_mut(&id) {
                    mv.pp = pp;
                }
            }
            for (id, fields) in self.firered_moves.drain() {
                if let Some(mv) = self.moves.get_mut(&id) {
                    for (k, v) in fields {
                        match v {
                            Some(v) => mv.fields.insert(k, v),
                            None => mv.fields.remove(&k),
                        };
                    }
                }
            }
        }
        self.forms.follow_rules(modern);
        self.modern_numbers = modern;
    }
    /// GiveBoxMonInitialMoveset (pokemon.c): the moves a Pokemon of this kind gets when made at this level, the
    /// kind's level-up moves up to it in the source's order, each once, the oldest pushed out past four. Used for a
    /// trainer's Pokemon with no moves of its own (CreateNPCTrainerParty, E-1c point 2), as Pokemon::create uses it.
    pub fn initial_moves(&self, species: u16, level: u8) -> [u16; 4] {
        self.initial_moves_where(species, level, |_| true)
    }
    /// The same over the moves `open` lets through (E-1c point 6, D-364): a Pokemon whose FireRed moves include one
    /// the battles cannot run yet knows the last four OPEN moves of its level-up list.
    pub fn initial_moves_where(&self, species: u16, level: u8, open: impl Fn(u16) -> bool) -> [u16; 4] {
        let mut moves = [0u16; 4];
        for &[learn_level, move_id] in self.level_up_moves(species) {
            if learn_level > u16::from(level) {
                break;
            }
            if moves.contains(&move_id) || !open(move_id) {
                continue;
            }
            match moves.iter().position(|&m| m == 0) {
                Some(slot) => moves[slot] = move_id,
                None => {
                    moves.rotate_left(1);
                    moves[3] = move_id;
                }
            }
        }
        moves
    }
    /// The kind a Pokémon of this kind and level evolves into by level now (FireRed's EVO_LEVEL, the only
    /// method 0.6.0 acts on; design 0.6.0-growing-team section 3).
    pub fn level_evolution(&self, species: u16, level: u8) -> Option<u16> {
        self.species
            .get(&species)?
            .evolutions
            .iter()
            .find(|(method, at, _)| method == "EVO_LEVEL" && u16::from(level) >= *at)
            .map(|(_, _, into)| *into)
    }
    /// GetEvolutionTargetSpecies(mon, EVO_MODE_NORMAL) for the methods built (level): none while it holds an item with
    /// HOLD_EFFECT_PREVENT_EVOLVE, the EVERSTONE (pokemon.c 5044-5045; D-275), else level_evolution.
    pub fn evolution_target(&self, mon: &Pokemon) -> Option<u16> {
        let everstone = self
            .items
            .get(&mon.held_item)
            .and_then(|i| i.fields.get("holdEffect"))
            .and_then(serde_json::Value::as_str)
            == Some("HOLD_EFFECT_PREVENT_EVOLVE");
        if everstone { None } else { self.level_evolution(mon.species, mon.level) }
    }
    /// GetEvolutionTargetSpecies(mon, EVO_MODE_NORMAL) as the game plays it now (pokemon.c 5028-5107), with the clock of `world`: the level
    /// methods, the friendship, stats, personality and BEAUTY ones, and the two the original has commented out, EVO_FRIENDSHIP_DAY and
    /// EVO_FRIENDSHIP_NIGHT (5061-5077; FireRed has no clock to ask). Those two read `world.hour`: day is the sun being up (`daynight::is_day`),
    /// night the rest; all need a friendship of 220. As in FireRed the last method that fits wins (evolution_rules.rs), an EVERSTONE holder
    /// never evolves, and a kind past the first 151 waits for the National POKeDEX (pokemon.c 5128; D-149), so Eevee does not become Espeon or
    /// Umbreon before it.
    pub fn evolution_target_in(&self, mon: &Pokemon, world: EvoWorld) -> Option<u16> {
        crate::evolution_rules::target(self, mon, world.hour).filter(|into| !crate::item_use::evolution_gated(self, *into, world.national))
    }
    /// The kind a level-up (and friendship, stats, personality and BEAUTY with it) evolves `mon` into now, all the methods of
    /// GetEvolutionTargetSpecies EVO_MODE_NORMAL (evolution_rules.rs), with no National POKeDEX gate (the caller asks `item_use::evolution_gated`).
    /// `hour` is the game clock's hour; None leaves out the day-and-night ones.
    pub fn evolution_target_at(&self, mon: &Pokemon, hour: Option<f32>) -> Option<u16> {
        crate::evolution_rules::target(self, mon, hour)
    }
    pub fn trainer(&self, number: u16) -> Option<&Trainer> {
        self.trainers.get(&number.to_string())
    }
    pub fn id(&self, name: &str) -> Result<u16, String> {
        self.ids
            .get(name)
            .copied()
            .ok_or_else(|| format!("Unsupported source ID: {name}"))
    }
    pub fn pocket(&self, id: u16) -> Option<usize> {
        match self.items.get(&id)?.pocket.as_str() {
            "POCKET_ITEMS" => Some(0),
            "POCKET_KEY_ITEMS" => Some(1),
            "POCKET_POKE_BALLS" => Some(2),
            "POCKET_TM_CASE" => Some(3),
            "POCKET_BERRY_POUCH" => Some(4),
            _ => None,
        }
    }
    pub fn species_has_type(&self, species: u16, wanted: u8) -> Result<bool, String> {
        let types = self
            .species
            .get(&species)
            .and_then(|entry| entry.fields.get("types"))
            .ok_or_else(|| format!("Missing source types for species {species}"))?;
        types
            .trim_matches(['{', '}'])
            .split(',')
            .map(|value| {
                value
                    .trim()
                    .parse::<u8>()
                    .map_err(|_| format!("Invalid source types for species {species}"))
            })
            .try_fold(false, |found, value| Ok(found || value? == wanted))
    }
}
/// The friendship an evolution by friendship asks (pokemon.c 5058: `friendship >= 220`).
pub const FRIENDSHIP_EVOLVES: u8 = 220;

/// What an evolution reads beyond the Pokémon: whether the National POKéDEX is on and the hour the rules go by (TD-12, TD-13).
#[derive(Clone, Copy, Debug)]
pub struct EvoWorld {
    pub national: bool,
    /// The hour the rules go by; None where FireRed original has no hour (ALWAYS DAY without Modern): its time-of-day methods never fit.
    pub hour: Option<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rng {
    pub state: u32,
    pub calls: u64,
}
impl Rng {
    /// random.c, Random32 macro in random.h: low half is drawn first.
    pub fn next16(&mut self) -> u16 {
        self.state = self.state.wrapping_mul(1103515245).wrapping_add(24691);
        self.calls = self.calls.wrapping_add(1);
        (self.state >> 16) as u16
    }
    pub fn next32(&mut self) -> u32 {
        u32::from(self.next16()) | (u32::from(self.next16()) << 16)
    }
}
pub enum OtId {
    Player,
    Preset(u32),
    RandomNoShiny,
}
fn default_poke_ball() -> u16 {
    4
}
/// A place to warp to: the map and the cell.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EscapeWarp {
    pub map: String,
    pub cell: [i32; 2],
}

/// PC_ITEMS_COUNT (include/constants/global.h): the PC's item slots.
pub const PC_ITEMS_COUNT: usize = 30;
/// ITEM_POTION's number (include/constants/items.h).
pub const ITEM_POTION_ID: u16 = 13;
/// NewGameInitPCItems (player_pc.c 112-120): a new game's PC holds one POTION. A save made before the PC's item storage worked has
/// no such list and loads with this one: the player never could have taken it, so FireRed's start state is right for him.
pub fn starting_pc_items() -> Vec<Slot> {
    let mut slots = vec![Slot::default(); PC_ITEMS_COUNT];
    slots[0] = Slot { item: ITEM_POTION_ID, quantity: 1 };
    slots
}
fn default_respawn() -> u16 {
    1
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pokemon {
    pub species: u16,
    pub personality: u32,
    pub ot_id: u32,
    pub experience: u32,
    pub level: u8,
    pub ivs: [u8; 6],
    pub evs: [u8; 6],
    pub stats: [u16; 6],
    pub hp: u16,
    pub moves: [u16; 4],
    pub pp: [u8; 4],
    pub pp_bonuses: u8,
    pub friendship: u8,
    pub ability_num: u8,
    pub held_item: u16,
    pub status: u32,
    #[serde(default = "default_poke_ball")]
    pub poke_ball: u16,
    /// The player's name for it (save format 2, BL-2917; nothing sets or shows it yet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nickname: Option<String>,
    /// The original trainer's name when it is not the player: a Pokemon from an in-game trade (trade_scene.c
    /// CreateInGameTradePokemonInternal sets MON_DATA_OT_NAME). None for every Pokemon the player caught, was given or bought;
    /// it is then the player's own. Optional in the save: absent for them, so the save format number is unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ot_name: Option<String>,
    /// MON_DATA_OT_GENDER: its original trainer is a girl (CreateBoxMon and GiveMonToPlayer set the player's, an in-game trade
    /// its row's). Nothing on screen shows it, as in FireRed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ot_female: bool,
    /// The slot of the mail it holds in `State::mails` (MON_DATA_MAIL; None is FireRed's 0xFF): 0 to 5 while it holds a MAIL item. Absent in
    /// an older save and for every Pokemon that holds no mail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mail: Option<u8>,
    /// Level-up moves the battles can't run yet, as `[move, level due]` in the order they were due
    /// (BL-2967, D-57): offered once a version runs them (`learn.rs`). Optional in the save: absent when
    /// empty, so the save format number is unchanged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owed_moves: Vec<[u16; 2]>,
    /// Moves it forgot to learn another (from 0.6.0 on): REMEMBER MOVES offers them again (BL-3012).
    /// Optional in the save: absent when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forgotten: Vec<u16>,
    /// FV-11: its form (forms.rs: 0 the Kanto form, 1 the Alolan one), which with `species` is the kind its data is read
    /// from (`Data::kind_row`). Optional in the save: absent for a Kanto form, so every older save loads unchanged and the
    /// save format number is unchanged.
    #[serde(default, skip_serializing_if = "is_kanto")]
    pub form: u8,
    /// MON_DATA_MET_LOCATION (pokemon.c 1817, CreateBoxMon: GetCurrentRegionMapSectionId): the map section it was met in, by name
    /// (MAPSEC_ROUTE_1). A friendship gain is one more in that place (UPDATE_FRIENDSHIP_FROM_ITEM, AdjustFriendship). Absent in a save
    /// made before it was kept: no place, so no extra.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub met_place: Option<String>,
    /// SZ-1: its height scalar, 0 to 255 (size.rs: XS, S, AV, L, XL). A wild Pokemon rolls it when it is made under the rules'
    /// WILD POKeMON'S SIZE AND AURA; every other Pokemon is average. Optional in the save: absent for average, so every older save
    /// loads unchanged and the save format number is unchanged.
    #[serde(default = "crate::size::average", skip_serializing_if = "crate::size::is_average")]
    pub size: u8,
    /// MON_DATA_POKERUS (pokemon.h 40-42, substruct 3): the low four bits are the days left, the high four the strain; any
    /// non-zero byte means it has had POKeRUS (pokerus.rs). Absent in a save made before 0.18.0: 0, as FireRed's own Pokemon have it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pokerus: u8,
    /// FOLLOWING POKEMON (follower.rs, FP-2): this is the Pokemon the player chose to walk with him. The save keeps it by the Pokemon
    /// itself, never by its place in the team, so reordering the team changes nothing. At most one has it; a Pokemon that goes to a box
    /// no longer has it. Absent in a save made before it: nobody follows.
    #[serde(default, skip_serializing_if = "is_false")]
    pub follows: bool,
    /// The contest conditions COOL, BEAUTY, CUTE, SMART, TOUGH (MON_DATA_COOL..), in C's order. Nothing raises them (the game has no contests,
    /// Pokeblocks or Poffins); an in-game trade's Pokemon brings its own row's, and the BEAUTY evolution reads `conditions[1]`
    /// (evolution_rules::beauty). Optional in the save: absent when all 0, so the save format number is unchanged.
    #[serde(default, skip_serializing_if = "no_conditions")]
    pub conditions: [u8; 5],
    /// MON_DATA_IS_EGG (BR-2): an egg, with its remaining egg cycles in `friendship` as FireRed keeps them (daycare.c SetInitialEggData). An egg
    /// has no HP and cannot battle; every question "is it an egg" reads this field. Optional in the save: absent for every Pokemon
    /// that is not an egg, so every older save loads unchanged.
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_egg: bool,
}
fn is_false(b: &bool) -> bool {
    !*b
}
fn no_conditions(c: &[u8; 5]) -> bool {
    *c == [0; 5]
}
fn is_kanto(form: &u8) -> bool {
    *form == 0
}
fn is_zero(n: &u8) -> bool {
    *n == 0
}
fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}
/// GetCurrentRegionMapSectionId (region_map.c): the map section the player stands in, which the field keeps up to date as FireRed's
/// global is (town_map.rs section_of). Pokemon made and friendship changes read it.
#[cfg(not(test))]
static REGION_SECTION: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
// Tests run side by side on their own threads: each has its own place, so one that moves the player does not move another's.
#[cfg(test)]
thread_local! {
    static REGION_SECTION: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}
/// The field says where the player stands now.
pub fn set_region_section(section: Option<&str>) {
    #[cfg(not(test))]
    {
        let mut now = REGION_SECTION.lock().unwrap_or_else(|e| e.into_inner());
        if now.as_deref() != section {
            *now = section.map(str::to_string);
        }
    }
    #[cfg(test)]
    REGION_SECTION.with(|now| *now.borrow_mut() = section.map(str::to_string));
}
/// The map section the player stands in (None before the field has said).
pub fn region_section() -> Option<String> {
    #[cfg(not(test))]
    {
        REGION_SECTION.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    #[cfg(test)]
    REGION_SECTION.with(|now| now.borrow().clone())
}
/// The events of pokemon.c's AdjustFriendship (include/constants/pokemon.h 215-224), whose numbers are sFriendshipEventDeltas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FriendshipEvent {
    GrowLevel,
    Vitamin,
    BattleItem,
    LeagueBattle,
    LearnTmhm,
    Walking,
    Massage,
    FaintSmall,
    FaintOutsideBattle,
    FaintLarge,
}
impl FriendshipEvent {
    /// sFriendshipEventDeltas (pokemon.c 1618-1630): the change for a friendship below 100, 100 to 199, and 200 and over.
    pub fn deltas(self) -> [i16; 3] {
        match self {
            Self::GrowLevel | Self::Vitamin => [5, 3, 2],
            Self::BattleItem | Self::LearnTmhm => [1, 1, 0],
            Self::LeagueBattle => [3, 2, 1],
            Self::Walking => [1, 1, 1],
            Self::Massage => [3, 3, 3],
            Self::FaintSmall => [-1, -1, -1],
            Self::FaintOutsideBattle | Self::FaintLarge => [-5, -5, -10],
        }
    }
}
/// A SOOTHE BELL's half again (HOLD_EFFECT_FRIENDSHIP_UP; pokemon.c 5484-5486 and the item macro 3982): a gain x1.5 rounded
/// down, a loss as it is. The one place the bell changes a friendship change.
pub fn soothe_bell_delta(delta: i16, bell: bool) -> i16 {
    if delta > 0 && bell { 150 * delta / 100 } else { delta }
}
/// SwapMonMoveSlots / SwapBoxMonMoveSlots (pokemon_summary_screen.c 3680): two of the four slots trade their move, their PP and their two PP
/// UP bits, so a move keeps the PP it has and the PP UPs it was given. The same slot, or a slot past the four, changes nothing.
pub fn swap_move_slots(moves: &mut [u16; 4], pp: &mut [u8; 4], pp_bonuses: &mut u8, a: usize, b: usize) -> bool {
    if a == b || a > 3 || b > 3 {
        return false;
    }
    moves.swap(a, b);
    pp.swap(a, b);
    let (ua, ub) = ((*pp_bonuses >> (2 * a)) & 3, (*pp_bonuses >> (2 * b)) & 3);
    *pp_bonuses &= !((3 << (2 * a)) | (3 << (2 * b)));
    *pp_bonuses |= (ua << (2 * b)) | (ub << (2 * a));
    true
}

impl Pokemon {
    /// Swaps the moves in slots `a` and `b` with their PP and PP UPs (`swap_move_slots`); false when nothing changed.
    pub fn swap_moves(&mut self, a: usize, b: usize) -> bool {
        swap_move_slots(&mut self.moves, &mut self.pp, &mut self.pp_bonuses, a, b)
    }
    /// Puts `moves` in the four slots, each with its full PP by its slot's PP UPs (CalculatePPWithBonus, as
    /// SetMonMoveSlot gives a move its PP); an empty slot has none. A place that writes a Pokemon's moves whole takes
    /// this, so no move keeps the PP of the move that was there before.
    pub fn set_moves(&mut self, data: &Data, moves: [u16; 4]) {
        self.moves = moves;
        for (slot, &m) in moves.iter().enumerate() {
            self.pp[slot] = data.max_pp(m, self.pp_bonuses, slot);
        }
    }
    /// AdjustFriendship (pokemon.c 5440-5506) for `event`: the band's number from the table, then `add_friendship`.
    /// (The events that need a condition, WALKING's coin and the LEAGUE BATTLE's trainer, are the caller's to check first.)
    pub fn adjust_friendship(&mut self, data: &Data, event: FriendshipEvent) {
        // pokemon.c 5458: an egg is left alone; its friendship is its cycles left.
        if self.is_egg {
            return;
        }
        let band = if self.friendship >= 200 { 2 } else if self.friendship >= 100 { 1 } else { 0 };
        self.add_friendship(data, event.deltas()[band]);
    }
    /// A friendship change as pokemon.c applies it, for an event's number or an item's own (UPDATE_FRIENDSHIP_FROM_ITEM):
    /// a SOOTHE BELL's half again, a LUXURY BALL's one more on a gain, one more on a gain in the place it was met, between 0 and 255.
    pub fn add_friendship(&mut self, data: &Data, delta: i16) {
        let bell = data.items.get(&self.held_item).and_then(|i| i.fields.get("holdEffect")).and_then(serde_json::Value::as_str) == Some("HOLD_EFFECT_FRIENDSHIP_UP");
        let delta = soothe_bell_delta(delta, bell);
        let mut friendship = i16::from(self.friendship) + delta;
        if delta > 0 && data.ids.get("ITEM_LUXURY_BALL") == Some(&self.poke_ball) {
            friendship += 1;
        }
        // GetMonData(MON_DATA_MET_LOCATION) == GetCurrentRegionMapSectionId(): met where the player stands now.
        if delta > 0 && self.met_place.is_some() && self.met_place == region_section() {
            friendship += 1;
        }
        self.friendship = friendship.clamp(0, 255) as u8;
    }
    /// SetMonData(MON_DATA_FRIENDSHIP) (pokemon.c): the number set outright, not changed by an event. FireRed does it where the field holds
    /// something else or a fixed start: an egg keeps its cycles in it (CreateEgg, daycare.c 1101, 1128; one fewer each 256 steps, daycare.c
    /// 1168-1172), a hatched Pokemon starts at 120 (daycare.c 1631), a Trainer Tower record gives the Pokemon its recorded number. The one
    /// place such a number is written; every change of a living Pokemon's friendship goes through `adjust_friendship` or `add_friendship`.
    pub fn set_friendship(&mut self, value: u8) {
        self.friendship = value; // friendship-source
    }
    /// Evolves into `into` (BL-3010): the kind changes, stats are worked out again and HP rises by the gain
    /// (recalculate, as FireRed's CalculateMonStats); a nickname is kept, and one that is only the old
    /// kind's name goes so the new kind's name shows (N-13); the Pokédex sees and catches the new kind.
    pub fn evolve(&mut self, data: &Data, into: u16, pokedex: &mut Pokedex, kind_name: impl Fn(u16) -> String) -> Result<(), String> {
        let old = kind_name(self.species);
        if self.nickname.as_ref().is_some_and(|n| n.eq_ignore_ascii_case(&old)) {
            self.nickname = None;
        }
        self.species = into;
        // FV-7: it keeps its form when the kind it becomes has it (an Alolan RATTATA is an Alolan RATICATE).
        if !data.forms.has(into, self.form) {
            self.form = 0;
        }
        self.recalculate(data)?;
        pokedex.set_form_seen(into, self.form);
        pokedex.set_caught(into, self.personality)
    }
    /// Core subset of CreateBoxMon/CreateMon; met/OT text metadata deferred.
    pub fn create(
        data: &Data,
        rng: &mut Rng,
        species: u16,
        level: u8,
        fixed_iv: u8,
        personality: Option<u32>,
        ot: OtId,
        player_id: u32,
    ) -> Result<Self, String> {
        Self::create_form(data, rng, species, 0, level, fixed_iv, personality, ot, player_id)
    }
    /// `create` for a kind's `form` (FV-1): its stats, ability pair and level-up list are the form's.
    pub fn create_form(
        data: &Data,
        rng: &mut Rng,
        species: u16,
        form: u8,
        level: u8,
        fixed_iv: u8,
        personality: Option<u32>,
        ot: OtId,
        player_id: u32,
    ) -> Result<Self, String> {
        let info = data.kind_row(species, form).ok_or("Unsupported species")?;
        if !(1..=100).contains(&level) {
            return Err("Level outside 1..100".into());
        }
        let personality = personality.unwrap_or_else(|| rng.next32());
        let ot_id = match ot {
            OtId::Player => player_id,
            OtId::Preset(id) => id,
            OtId::RandomNoShiny => loop {
                let id = rng.next32();
                // Never shiny under either rule (FireRed's 8 or the Modern preset's 16), so a preset change cannot make it one.
                if shiny_value(id, personality) >= SHINY_ODDS_MODERN {
                    break id;
                }
            },
        };
        let mut ivs = [fixed_iv; 6];
        if fixed_iv >= 32 {
            for chunk in ivs.chunks_mut(3) {
                let value = rng.next16();
                for (i, iv) in chunk.iter_mut().enumerate() {
                    *iv = ((value >> (5 * i)) & 31) as u8;
                }
            }
        }
        let mut mon = Self {
            species,
            personality,
            ot_id,
            experience: data.experience[info.growth][level as usize],
            level,
            ivs,
            evs: [0; 6],
            stats: [0; 6],
            hp: 0,
            moves: [0; 4],
            pp: [0; 4],
            pp_bonuses: 0,
            friendship: info.friendship,
            ability_num: if info.abilities[1] != 0 {
                (personality & 1) as u8
            } else {
                0
            },
            held_item: 0,
            status: 0,
            poke_ball: data.ids.get("ITEM_POKE_BALL").copied().unwrap_or(4),
            nickname: None,
            ot_name: None,
            ot_female: false,
            mail: None,
            owed_moves: Vec::new(),
            forgotten: Vec::new(),
            form,
            met_place: region_section(),
            size: crate::size::AVERAGE,
            pokerus: 0,
            follows: false,
            conditions: [0; 5],
            is_egg: false,
        };
        // GiveBoxMonInitialMoveset/GiveMoveToBoxMon, retaining source order (the rules' list: level_up_moves).
        for &[learn_level, move_id] in data.level_up_moves_of(species, form) {
            if learn_level > u16::from(level) {
                break;
            }
            if mon.moves.contains(&move_id) {
                continue;
            }
            let slot = if let Some(slot) = mon.moves.iter().position(|&m| m == 0) {
                slot
            } else {
                mon.moves.rotate_left(1);
                mon.pp.rotate_left(1);
                3
            };
            mon.moves[slot] = move_id;
            mon.pp[slot] = data.moves.get(&move_id).ok_or("Missing move")?.pp;
        }
        mon.recalculate(data)?;
        Ok(mon)
    }
    /// IsMonShiny (pokemon.c 6055): `is_shiny` of its OT id and personality.
    pub fn is_shiny(&self) -> bool {
        is_shiny(self.ot_id, self.personality)
    }
    /// IsTradedMon (pokemon.c 5965): its original trainer is not the player (`is_other_trainer`).
    pub fn is_other_trainer(&self, trainer_id: u32, player_name: &str) -> bool {
        is_other_trainer(self.ot_id, self.ot_name.as_deref(), trainer_id, player_name)
    }
    /// The name of its original trainer as the Summary shows it: its own, else the player's.
    pub fn ot_name_or<'a>(&'a self, player_name: &'a str) -> &'a str {
        self.ot_name.as_deref().unwrap_or(player_name)
    }
    /// CreateInGameTradePokemonInternal (trade_scene.c 2456): in-game trade `index`'s Pokemon at `level` (the level of the one
    /// the player sends): CreateMon with the row's personality and OT ID and random IVs, then the row's IVs, nickname, OT name,
    /// ability and held item, the stats worked out again (CalculateMonStats) and the Pokemon at full HP. Its friendship is
    /// 70, as TradeMons (trade_scene.c 1073) makes it when it becomes the player's.
    pub fn from_in_game_trade(data: &Data, rng: &mut Rng, index: usize, level: u8, player_id: u32) -> Result<Self, String> {
        let row = data.in_game_trades.get(index).ok_or("There is no such in-game trade")?;
        let mut mon = Self::create_form(data, rng, row.species, row.form, level, 32, Some(row.personality), OtId::Preset(row.ot_id), player_id)?;
        mon.ivs = row.ivs;
        mon.nickname = Some(row.nickname.clone());
        mon.ot_name = Some(row.ot_name.clone());
        mon.ot_female = row.ot_female;
        mon.ability_num = row.ability_num;
        mon.held_item = row.held_item;
        mon.recalculate(data)?;
        mon.hp = mon.stats[0];
        // TradeMons (1071-1075) sets the friendship of what a trade brings to 70; nothing changes it between here and the swap.
        Ok(Self { friendship: 70, ..mon })
    }
    /// pokemon.c:MonRestorePP/BoxMonRestorePP.
    pub fn restore_pp(&mut self, data: &Data) -> Result<(), String> {
        for i in 0..4 {
            if self.moves[i] != 0 {
                let base = u16::from(
                    data.moves
                        .get(&self.moves[i])
                        .ok_or("Unsupported move for PP restore")?
                        .pp,
                );
                let ups = u16::from((self.pp_bonuses >> (2 * i)) & 3);
                self.pp[i] = (base + base * 20 * ups / 100) as u8;
            }
        }
        Ok(())
    }
    /// The stats this Pokemon would have at `level` (the same nature, IVs and EVs): what the level-up window shows before and after each
    /// level gained (Cmd_drawlvlupbox, party_menu.c DisplayLevelUpStatsPg1). Its own level and stats are not changed.
    pub fn stats_at_level(&self, data: &Data, level: u8) -> Result<[u16; 6], String> {
        let info = data.species.get(&self.species).ok_or("Unsupported species")?;
        let mut copy = self.clone();
        copy.experience = data.experience[info.growth][usize::from(level.clamp(1, 100))];
        copy.recalculate(data)?;
        Ok(copy.stats)
    }
    /// CalculateMonStats/GetLevelFromMonExp, including Shedinja and HP wrap bug.
    pub fn recalculate(&mut self, data: &Data) -> Result<(), String> {
        let info = data.kind_row(self.species, self.form).ok_or("Unsupported species")?;
        let table = &data.experience[info.growth];
        self.level = (1..=100)
            .take_while(|&n| table[n] <= self.experience)
            .last()
            .unwrap_or(0) as u8;
        let old_hp = i32::from(self.stats[0]);
        for i in 0..6 {
            let n =
                (2 * u32::from(info.base[i]) + u32::from(self.ivs[i]) + u32::from(self.evs[i]) / 4)
                    * u32::from(self.level)
                    / 100;
            self.stats[i] = if i == 0 {
                (n + u32::from(self.level) + 10) as u16
            } else {
                ((n + 5) as i32
                    * (100 + 10 * i32::from(data.natures[(self.personality % 25) as usize][i - 1]))
                    / 100) as u16
            };
        }
        if self.species == data.id("SPECIES_SHEDINJA")? {
            self.stats[0] = 1;
            if self.hp != 0 || old_hp == 0 {
                self.hp = 1;
            }
        } else if self.hp == 0 && old_hp == 0 {
            self.hp = self.stats[0];
        } else if self.hp != 0 {
            // Source explicitly documents this bug; do not clamp to one.
            self.hp = (i32::from(self.hp) + i32::from(self.stats[0]) - old_hp) as u16;
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoxPokemon {
    pub species: u16,
    pub personality: u32,
    pub ot_id: u32,
    pub experience: u32,
    pub ivs: [u8; 6],
    pub evs: [u8; 6],
    pub moves: [u16; 4],
    pub pp: [u8; 4],
    pub pp_bonuses: u8,
    pub friendship: u8,
    pub ability_num: u8,
    pub held_item: u16,
    #[serde(default = "default_poke_ball")]
    pub poke_ball: u16,
    /// The player's name for it (save format 2, BL-2917; nothing sets or shows it yet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nickname: Option<String>,
    /// As on `Pokemon`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ot_name: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ot_female: bool,
    /// As on `Pokemon`: kept while it is in the PC.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owed_moves: Vec<[u16; 2]>,
    /// As on `Pokemon`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forgotten: Vec<u16>,
    /// As on `Pokemon`: its form (FV-11), kept in the PC.
    #[serde(default, skip_serializing_if = "is_kanto")]
    pub form: u8,
    /// As on `Pokemon`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub met_place: Option<String>,
    /// As on `Pokemon`: its height scalar (SZ-1), kept in the PC.
    #[serde(default = "crate::size::average", skip_serializing_if = "crate::size::is_average")]
    pub size: u8,
    /// As on `Pokemon`: it keeps it in the PC (its days do not count there).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pokerus: u8,
    #[serde(default, skip_serializing_if = "no_conditions")]
    pub conditions: [u8; 5],
    /// HP and status kept through a box when the boxes keep a Pokémon's condition (design N-4; FireRed's
    /// own PC keeps neither). Optional in the save: absent for FireRed's way and for older saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<(u16, u32)>,
    /// As on `Pokemon`: an egg stays an egg in the PC.
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_egg: bool,
}
impl BoxPokemon {
    /// Swaps the moves in slots `a` and `b` with their PP and PP UPs (`swap_move_slots`); false when nothing changed.
    pub fn swap_moves(&mut self, a: usize, b: usize) -> bool {
        swap_move_slots(&mut self.moves, &mut self.pp, &mut self.pp_bonuses, a, b)
    }
    /// IsMonShiny for a Pokemon in a box.
    pub fn is_shiny(&self) -> bool {
        is_shiny(self.ot_id, self.personality)
    }
    /// Out of a box (FireRed's withdraw): stats worked out again from its experience; full HP and no status
    /// as in FireRed, or the HP and status it went in with when they were kept (N-4).
    pub fn into_pokemon(self, data: &Data) -> Result<Pokemon, String> {
        let mut mon = Pokemon {
            species: self.species,
            personality: self.personality,
            ot_id: self.ot_id,
            experience: self.experience,
            level: 0,
            ivs: self.ivs,
            evs: self.evs,
            stats: [0; 6],
            hp: 0,
            moves: self.moves,
            pp: self.pp,
            pp_bonuses: self.pp_bonuses,
            friendship: self.friendship,
            ability_num: self.ability_num,
            held_item: self.held_item,
            status: 0,
            poke_ball: self.poke_ball,
            nickname: self.nickname,
            ot_name: self.ot_name,
            ot_female: self.ot_female,
            mail: None,
            owed_moves: self.owed_moves,
            forgotten: self.forgotten,
            form: self.form,
            met_place: self.met_place,
            size: self.size,
            pokerus: self.pokerus,
            follows: false,
            conditions: self.conditions,
            is_egg: self.is_egg,
        };
        mon.recalculate(data)?;
        if let Some((hp, status)) = self.kept {
            mon.hp = hp.min(mon.stats[0]);
            mon.status = status;
        }
        // An egg has no HP (BR-2): recalculate fills the HP of a Pokemon that has none, so it is taken away again.
        if mon.is_egg {
            mon.hp = 0;
        }
        Ok(mon)
    }
}
/// Where RELEASE takes a Pokémon from: a party slot, or a place (box, slot) of a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseAt {
    Party(usize),
    Box(usize, usize),
}
/// Why a box action is refused (FireRed's lines, `boxes_line`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxRefusal {
    /// The last Pokémon that can fight would leave the party.
    LastFighter,
    /// RELEASE of an EGG ("You can't release an EGG.").
    Egg,
    /// RELEASE of a Pokémon holding MAIL ("Please remove the MAIL.").
    Mail,
    /// A Pokémon holding MAIL going into a box (Task_PrintCantStoreMail: "MAIL can't be stored!"): a box has no place for the message.
    MailStore,
    /// RELEASE of the last Pokémon that knows SURF or DIVE: FireRed lets it go and gives it back.
    HmUser,
    PartyFull,
    BoxFull,
    Empty,
}
impl From<Pokemon> for BoxPokemon {
    fn from(mon: Pokemon) -> Self {
        Self {
            species: mon.species,
            personality: mon.personality,
            ot_id: mon.ot_id,
            experience: mon.experience,
            ivs: mon.ivs,
            evs: mon.evs,
            moves: mon.moves,
            pp: mon.pp,
            pp_bonuses: mon.pp_bonuses,
            friendship: mon.friendship,
            ability_num: mon.ability_num,
            held_item: mon.held_item,
            poke_ball: mon.poke_ball,
            nickname: mon.nickname,
            ot_name: mon.ot_name,
            ot_female: mon.ot_female,
            owed_moves: mon.owed_moves,
            forgotten: mon.forgotten,
            form: mon.form,
            met_place: mon.met_place,
            size: mon.size,
            pokerus: mon.pokerus,
            conditions: mon.conditions,
            kept: None,
            is_egg: mon.is_egg,
        }
    }
}
pub const TOTAL_BOXES_COUNT: usize = 14;
pub const IN_BOX_COUNT: usize = 30;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PokemonStorage {
    pub current_box: u8,
    pub boxes: Vec<Vec<Option<BoxPokemon>>>,
    pub names: Vec<String>,
    pub wallpapers: Vec<u8>,
}
impl PokemonStorage {
    /// The box's own name, the one every line that names a box reads (bufferboxname, the catch line, the BOXES
    /// screen): FireRed's default (firered_box_name) or the name the player gave.
    pub fn name(&self, box_id: usize) -> &str {
        self.names.get(box_id).map_or("", String::as_str)
    }
    /// A box never renamed holds FireRed's name (firered_box_name). A save from before this rule holds this game's old
    /// default, "Box n", for such a box: it becomes FireRed's. A name the player gave is kept.
    pub fn firered_box_names(&mut self) {
        for (i, name) in self.names.iter_mut().enumerate() {
            if *name == format!("Box {}", i + 1) { // box-name-source: this game's old default, to be replaced
                *name = firered_box_name(i + 1);
            }
        }
    }
}
impl Default for PokemonStorage {
    /// pokemon_storage_system_menu.c:ResetPokemonStorageSystem.
    fn default() -> Self {
        Self {
            current_box: 0,
            boxes: (0..TOTAL_BOXES_COUNT)
                .map(|_| vec![None; IN_BOX_COUNT])
                .collect(),
            names: (1..=TOTAL_BOXES_COUNT)
                .map(firered_box_name)
                .collect(),
            wallpapers: (0..TOTAL_BOXES_COUNT)
                .map(|box_id| (box_id % 4) as u8)
                .collect(),
        }
    }
}
/// VAR_PC_BOX_TO_SEND_MON and FLAG_SHOWN_BOX_WAS_FULL_MESSAGE (constants/vars.h, flags.h): the box a Pokemon was last
/// sent to, and whether "the box was full" has been said for it.
pub const VAR_PC_BOX_TO_SEND_MON: u16 = 0x4037;
pub const FLAG_SHOWN_BOX_WAS_FULL_MESSAGE: u16 = 0x843;
/// FLAG_SYS_NOT_SOMEONES_PC (flags.h 1386: SYS_FLAGS + 0x34): set once Bill's PC is the one the player uses.
pub const FLAG_SYS_NOT_SOMEONES_PC: u16 = 0x834;
/// Daisy's gift as FireRed's own script gives it (PalletTown_RivalsHouse_EventScript_GiveTownMap: the item, "received the TOWN MAP from DAISY", the
/// scene variable at 2), run when the player leaves Route 1 without the map (`State::daisy_gift_due`).
pub const DAISY_GIFT_SCRIPT: &str = "PalletTown_RivalsHouse_EventScript_GiveTownMap";
/// The map id of Route 1.
pub const ROUTE_1: &str = "route1";
/// FLAG_SYS_POKEDEX_GET (flags.h): set by OAK's scene after the PARCEL is delivered.
pub const FLAG_SYS_POKEDEX_GET: u16 = 0x829;
/// FLAG_SYS_B_DASH (flags.h 1381: SYS_FLAGS + 0x2F): the RUNNING SHOES are the player's; PewterCity_EventScript_AideGiveRunningShoes sets it
/// (PewterCity/scripts.inc 722) and field_player_avatar.c 516 lets the B button run only while it is set.
pub const FLAG_SYS_B_DASH: u16 = 0x82F;
/// VAR_MAP_SCENE_PEWTER_CITY (vars.h 160): 0 before BROCK is beaten, 1 once he is (PewterCity_Gym/scripts.inc 16; the three coord events of the
/// aide's scene at (46,21..23) fire on 1), 2 after the aide's scene (scripts.inc 723).
pub const VAR_MAP_SCENE_PEWTER_CITY: u16 = 0x406C;
/// FLAG_HIDE_PEWTER_CITY_RUNNING_SHOES_GUY (flags.h 162): the aide is hidden while it is set; BROCK's win clears it (PewterCity_Gym/scripts.inc 18).
pub const FLAG_HIDE_PEWTER_CITY_RUNNING_SHOES_GUY: u16 = 0x092;

/// ResetPokemonStorageSystem (pokemon_storage_system_menu.c 415-416): a box is named gText_Box ("BOX", strings.c 684)
/// and its number, BOX1 to BOX14.
pub fn firered_box_name(number: usize) -> String {
    format!("BOX{number}") // box-name-source: FireRed's default name
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GiveMonResult {
    Party,
    Pc { box_id: u8, box_position: u8 },
    Full,
}
const DEX_FLAG_BYTES: usize = 52;
/// The most bytes a flag vector grows to: the National numbers past the 386 (MELTAN 808 and MELMETAL 809, added_species.rs) are kept in
/// bytes beyond FireRed's 52, made when the first of them is seen, so a save from before them keeps its 52.
const DEX_MAX_BYTES: usize = 128;
// pokemon.c:sSpeciesToNationalPokedexNum for the non-linear Hoenn species IDs
// 277..=411. Kanto/Johto IDs 1..=251 already equal their National Dex numbers.
const HOENN_NATIONAL_DEX: [u16; 135] = [
    252, 253, 254, 255, 256, 257, 258, 259, 260, 261, 262, 263, 264, 265, 266, 267, 268, 269, 270,
    271, 272, 273, 274, 275, 290, 291, 292, 276, 277, 285, 286, 327, 278, 279, 283, 284, 320, 321,
    300, 301, 352, 343, 344, 299, 324, 302, 339, 340, 370, 341, 342, 349, 350, 318, 319, 328, 329,
    330, 296, 297, 309, 310, 322, 323, 363, 364, 365, 331, 332, 361, 362, 337, 338, 298, 325, 326,
    311, 312, 303, 307, 308, 333, 334, 360, 355, 356, 315, 287, 288, 289, 316, 317, 357, 293, 294,
    295, 366, 367, 368, 359, 353, 354, 336, 335, 369, 304, 305, 306, 351, 313, 314, 345, 346, 347,
    348, 280, 281, 282, 371, 372, 373, 374, 375, 376, 377, 378, 379, 382, 383, 384, 380, 381, 385,
    386, 358,
];
pub fn species_to_national_dex(species: u16) -> Option<u16> {
    match species {
        1..=251 => Some(species),
        // The unused legacy Unown species retain the source's trailing dex slots.
        252..=276 => Some(species + 135),
        277..=411 => Some(HOENN_NATIONAL_DEX[usize::from(species - 277)]),
        // 0.25.0 (D-540): MELTAN and MELMETAL, the game's own numbers past FireRed's 439 (added_species.rs).
        crate::added_species::MELTAN => Some(808),
        crate::added_species::MELMETAL => Some(809),
        _ => None,
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pokedex {
    seen: Vec<u8>,
    owned: Vec<u8>,
    pub national_enabled: bool,
    pub unown_personality: u32,
    pub spinda_personality: u32,
    /// The forms' keys seen (`charizard_mega_x`): a form is a look on its kind's page, never a number of its own (MG-14, FV-8). A
    /// save from before the forms has none.
    #[serde(default)]
    pub looks: Vec<String>,
    /// FV-8: the forms seen besides the Kanto form, as (kind, form), in the order they were first seen. Optional in the
    /// save: absent when none, so every older save loads unchanged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    forms_seen: Vec<(u16, u8)>,
}
impl Default for Pokedex {
    fn default() -> Self {
        Self {
            seen: vec![0; DEX_FLAG_BYTES],
            owned: vec![0; DEX_FLAG_BYTES],
            national_enabled: false,
            unown_personality: 0,
            spinda_personality: 0,
            looks: Vec::new(),
            forms_seen: Vec::new(),
        }
    }
}
impl Pokedex {
    /// A form is seen (a Mega Evolution in the player's own battle, or fought).
    pub fn see_look(&mut self, key: &str) {
        if !self.has_look(key) {
            self.looks.push(key.to_string());
        }
    }
    /// Whether the form `key` has been seen.
    pub fn has_look(&self, key: &str) -> bool {
        self.looks.iter().any(|k| k == key)
    }
    fn flag(flags: &[u8], national: u16) -> bool {
        let index = usize::from(national.saturating_sub(1));
        flags
            .get(index / 8)
            .is_some_and(|byte| byte & (1 << (index & 7)) != 0)
    }
    fn set(flags: &mut Vec<u8>, national: u16) {
        let index = usize::from(national.saturating_sub(1));
        if index / 8 >= flags.len() && index / 8 < DEX_MAX_BYTES {
            flags.resize(index / 8 + 1, 0);
        }
        if let Some(byte) = flags.get_mut(index / 8) {
            *byte |= 1 << (index & 7);
        }
    }
    pub fn seen(&self, species: u16) -> bool {
        species_to_national_dex(species).is_some_and(|n| Self::flag(&self.seen, n))
    }
    /// GetSetPokedexFlag(national, FLAG_GET_CAUGHT) (pokedex.c): caught, by National POKeDEX number.
    pub fn caught_national(&self, national: u16) -> bool {
        Self::flag(&self.owned, national)
    }
    pub fn caught(&self, species: u16) -> bool {
        species_to_national_dex(species)
            .is_some_and(|n| Self::flag(&self.seen, n) && Self::flag(&self.owned, n))
    }
    /// pokemon.c:HandleSetPokedexFlag. The native save keeps one semantic seen
    /// vector rather than the original's two anticheat replicas.
    pub fn set_seen(&mut self, species: u16, personality: u32) -> Result<(), String> {
        let national = species_to_national_dex(species)
            .ok_or_else(|| format!("Unsupported species {species} for Pokédex"))?;
        if !Self::flag(&self.seen, national) {
            Self::set(&mut self.seen, national);
            if national == 201 {
                self.unown_personality = personality;
            } else if national == 327 {
                self.spinda_personality = personality;
            }
        }
        Ok(())
    }
    pub fn set_caught(&mut self, species: u16, personality: u32) -> Result<(), String> {
        self.set_seen(species, personality)?;
        let national = species_to_national_dex(species).unwrap();
        Self::set(&mut self.owned, national);
        Ok(())
    }
    /// FV-8: a form of `species` has been seen (the Kanto form needs no record: the kind's own flag says it).
    pub fn set_form_seen(&mut self, species: u16, form: u8) {
        if form != 0 && !self.forms_seen.contains(&(species, form)) {
            self.forms_seen.push((species, form));
        }
    }
    /// FV-8: the forms of `species` seen besides the Kanto form, in the order seen.
    pub fn forms_seen(&self, species: u16) -> Vec<u8> {
        self.forms_seen.iter().filter(|(k, _)| *k == species).map(|(_, f)| *f).collect()
    }
    pub fn count(&self, caught: bool, national: bool) -> u16 {
        let end = if national { 386 } else { 151 };
        (1..=end)
            .filter(|&number| {
                Self::flag(&self.seen, number) && (!caught || Self::flag(&self.owned, number))
            })
            .count() as u16
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Slot {
    pub item: u16,
    pub quantity: u16,
}
impl Slot {
    /// The slot holds an item with a count: the one test every list of a BAG's or the PC's slots is built by.
    pub fn holds(&self) -> bool {
        self.item != 0 && self.quantity > 0
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bag {
    pub pockets: Vec<Vec<Slot>>,
    /// When each item was got and last used, and each pocket's sort (the BAG's X): kept in the save, empty in an older one.
    #[serde(default)]
    pub meta: BagMeta,
    /// NO BAG LIMIT (the Modern rows): a full pocket grows by a slot instead of refusing the item. Not saved; the
    /// session sets it from the rule each frame (`State::follow_bag_rule`).
    #[serde(skip)]
    pub unlimited: bool,
}
/// The BAG's own notes beside the slots (the slots' order is the player's own and is the pockets' order): a counter that ticks at every
/// item got or used, the tick of each item's last get and last use, and the sort each pocket shows (0 your order, 1 recently got, 2 last
/// used, 3 name, 4 type). An older save has none: every item is as old as the others and the order is the player's.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BagMeta {
    pub clock: u64,
    pub got: std::collections::BTreeMap<u16, u64>,
    pub used: std::collections::BTreeMap<u16, u64>,
    pub sort: [u8; 5],
}
/// The sorts a pocket cycles through, and their names in the panel's header.
pub const BAG_SORTS: [&str; 5] = ["YOUR ORDER", "RECENTLY GOT", "LAST USED", "NAME", "TYPE"];
impl Default for Bag {
    fn default() -> Self {
        Self {
            meta: BagMeta::default(),
            pockets: [42, 30, 13, 58, 43]
                .iter()
                .map(|&n| vec![Slot::default(); n])
                .collect(),
            unlimited: false,
        }
    }
}
impl Bag {
    /// item.c: only the first matching stack counts, even for malformed saves.
    pub fn has(&self, data: &Data, item: u16, count: u16) -> bool {
        data.pocket(item)
            .and_then(|p| self.pockets[p].iter().find(|s| s.item == item))
            .is_some_and(|s| s.quantity >= count)
    }
    pub fn has_space(&self, data: &Data, item: u16, count: u16) -> bool {
        let Some(p) = data.pocket(item) else {
            return false;
        };
        if let Some(s) = self.pockets[p].iter().find(|s| s.item == item) {
            return u32::from(s.quantity) + u32::from(count) <= 999;
        }
        self.unlimited || self.pockets[p].iter().any(|s| s.item == 0)
    }
    /// An empty slot of pocket `p`; under NO BAG LIMIT a full pocket grows by one.
    fn free_slot(&mut self, p: usize) -> Option<&mut Slot> {
        if self.unlimited && !self.pockets[p].iter().any(|s| s.item == 0) {
            self.pockets[p].push(Slot::default());
        }
        self.pockets[p].iter_mut().find(|s| s.item == 0)
    }
    /// AddBagItem: container insertion occurs before checking destination space.
    pub fn add(&mut self, data: &Data, events: &mut Events, item: u16, count: u16) -> bool {
        let Some(p) = data.pocket(item) else {
            return false;
        };
        if let Some(s) = self.pockets[p].iter_mut().find(|s| s.item == item) {
            if u32::from(s.quantity) + u32::from(count) > 999 {
                return false;
            }
            s.quantity += count;
            self.stamp_got(item);
            return true;
        }
        let container = if p == 3 {
            Some("ITEM_TM_CASE")
        } else if p == 4 {
            Some("ITEM_BERRY_POUCH")
        } else {
            None
        };
        if let Some(name) = container {
            let id = data.ids[name];
            if !self.has(data, id, 1) {
                let Some(s) = self.free_slot(1) else {
                    return false;
                };
                *s = Slot {
                    item: id,
                    quantity: 1,
                };
                if p == 4 {
                    events.flag_set(0x847);
                }
            }
        }
        if item == data.ids["ITEM_BERRY_POUCH"] {
            events.flag_set(0x847);
        }
        let Some(s) = self.free_slot(p) else {
            return false;
        };
        *s = Slot {
            item,
            quantity: count,
        };
        self.stamp_got(item);
        true
    }
    fn stamp_got(&mut self, item: u16) {
        self.meta.clock += 1;
        self.meta.got.insert(item, self.meta.clock);
    }
    /// SELECT's move in the BAG (item_menu.c's move mode): the `from`th held item of a pocket goes to the `to`th place among the held ones, the
    /// ones between shifting by one; the pocket's empty slots stay where they were. False for a place that is not there.
    pub fn move_held(&mut self, pocket: usize, from: usize, to: usize) -> bool {
        let Some(slots) = self.pockets.get_mut(pocket) else { return false };
        let at: Vec<usize> = (0..slots.len()).filter(|&i| slots[i].holds()).collect();
        if from >= at.len() || to >= at.len() {
            return false;
        }
        let mut held: Vec<Slot> = at.iter().map(|&i| slots[i].clone()).collect();
        let one = held.remove(from);
        held.insert(to, one);
        for (i, slot) in at.into_iter().zip(held) {
            slots[i] = slot;
        }
        true
    }
    pub fn remove(&mut self, data: &Data, item: u16, count: u16) -> bool {
        if item == 0 {
            return false;
        }
        let Some(p) = data.pocket(item) else {
            return false;
        };
        let Some(s) = self.pockets[p].iter_mut().find(|s| s.item == item) else {
            return false;
        };
        if s.quantity < count {
            return false;
        }
        s.quantity -= count;
        if s.quantity == 0 {
            s.item = 0;
        }
        self.meta.clock += 1;
        self.meta.used.insert(item, self.meta.clock);
        true
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Events {
    pub flags: Vec<u8>,
    pub vars: Vec<u16>,
    #[serde(skip)]
    pub special_flags: [u8; 16],
    #[serde(skip)]
    pub special_vars: [u16; 21],
}
impl Default for Events {
    fn default() -> Self {
        Self {
            flags: vec![0; 0x900 / 8],
            vars: vec![0; 256],
            special_flags: [0; 16],
            special_vars: [0; 21],
        }
    }
}
impl Events {
    /// ClearTempFieldEventData (event_data.c 49-58), exactly: the temporary flags (0x00 to 0x1F, TEMP_FLAGS_SIZE bytes from
    /// TEMP_FLAGS_START), the temporary variables (0x4000 to 0x400F) and the five system flags it names: the white and black
    /// flutes, STRENGTH in use, the special wild battle and the informed-of-a-local-wireless-player mark. FireRed calls it at every
    /// map load (overworld.c 762 and 797); this game at every map change and when a save is loaded (`State::map_loaded`).
    pub fn clear_temp(&mut self) {
        for byte in self.flags.iter_mut().take(TEMP_FLAGS / 8) {
            *byte = 0;
        }
        for var in self.vars.iter_mut().take(TEMP_VARS) {
            *var = 0;
        }
        for flag in [0x803, 0x804, 0x805, 0x807, 0x842] {
            self.flag_clear(flag);
        }
    }
    /// wild_encounter.c:UpdateRepelCounter. Return true requests RepelWoreOff.
    /// Union Room and quest-log playback suppress both decrement and script.
    pub fn update_repel_counter(
        &mut self,
        union_room: bool,
        quest_log_playback: bool,
    ) -> Result<bool, String> {
        if union_room || quest_log_playback {
            return Ok(false);
        }
        let steps = self.var_get(0x4020)?;
        if steps == 0 {
            return Ok(false);
        }
        self.var_set(0x4020, steps - 1)?;
        Ok(steps == 1)
    }

    // event_data.c, quest-log stopped path; invalid GBA addresses fail safely.
    fn flag_byte_mut(&mut self, id: u16) -> Option<&mut u8> {
        if id == 0 {
            None
        } else if id < 0x4000 {
            self.flags.get_mut(usize::from(id) / 8)
        } else {
            self.special_flags.get_mut(usize::from(id - 0x4000) / 8)
        }
    }
    pub fn flag_get(&self, id: u16) -> bool {
        if id == 0 {
            return false;
        }
        let byte = if id < 0x4000 {
            self.flags.get(usize::from(id) / 8)
        } else {
            self.special_flags.get(usize::from(id - 0x4000) / 8)
        };
        byte.is_some_and(|b| b & (1 << (id & 7)) != 0)
    }
    pub fn flag_set(&mut self, id: u16) -> bool {
        if let Some(b) = self.flag_byte_mut(id) {
            *b |= 1 << (id & 7);
        }
        false
    }
    pub fn flag_clear(&mut self, id: u16) -> bool {
        if let Some(b) = self.flag_byte_mut(id) {
            *b &= !(1 << (id & 7));
        }
        false
    }
    pub fn var_get(&self, id: u16) -> Result<u16, String> {
        if id < 0x4000 {
            return Ok(id);
        }
        let value = if id < 0x8000 {
            self.vars.get(usize::from(id - 0x4000))
        } else {
            self.special_vars.get(usize::from(id - 0x8000))
        };
        value
            .copied()
            .ok_or_else(|| format!("Unsupported variable {id:#x}"))
    }
    pub fn var_set(&mut self, id: u16, value: u16) -> Result<bool, String> {
        if id < 0x4000 {
            return Ok(false);
        }
        let slot = if id < 0x8000 {
            self.vars.get_mut(usize::from(id - 0x4000))
        } else {
            self.special_vars.get_mut(usize::from(id - 0x8000))
        };
        *slot.ok_or("Unsupported variable")? = value;
        Ok(true)
    }
}
/// MAX_BERRY_POWDER (berry_powder.c 13): the most POWDER a player holds.
pub const MAX_BERRY_POWDER: u32 = 99999;
/// MAX_COINS (constants/coins.h): the COIN CASE holds up to 9999.
pub const MAX_COINS: u16 = 9999;
/// NUM_TEMP_FLAGS and NUM_TEMP_VARS (event_data.c 11-14; constants/flags.h 10-, vars.h 7-): flags 0x00 to 0x1F, vars 0x4000 to 0x400F.
const TEMP_FLAGS: usize = 0x20;
const TEMP_VARS: usize = 0x10;
/// How many teams the HALL OF FAME keeps (HALL_OF_FAME_MAX_TEAMS).
pub const HOF_RECORDS: usize = 50;
/// A team that entered the HALL OF FAME: the Pokemon as they were, and the time played.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HofRecord {
    pub play_seconds: u64,
    pub team: Vec<Pokemon>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub version: u32,
    pub revision: String,
    pub rng: Rng,
    pub trainer_id: u32,
    pub money: u32,
    pub party: Vec<Pokemon>,
    #[serde(default)]
    pub storage: PokemonStorage,
    #[serde(default)]
    pub pokedex: Pokedex,
    pub bag: Bag,
    pub events: Events,
    pub map: String,
    pub position: [i32; 2],
    /// Seconds played (the start menu's chip and the Trainer Card; BL-2977). Optional in the save: an
    /// older save loads with 0, and the save format number is unchanged.
    #[serde(default)]
    pub play_seconds: u64,
    /// The game's time of day in seconds since midnight (daynight.rs, TD-4): a new game starts at ten in the morning; a save made
    /// before the day and night cycle (save format 2) loads at ten too.
    #[serde(default = "crate::daynight::new_game_time")]
    pub day_time: u32,
    #[serde(default = "default_respawn")]
    pub respawn: u16,
    /// FireRed's escape warp (see lib.rs Game::escape_warp). Absent in a save made before it: None, and the ESCAPE ROPE
    /// then takes the player to the last healing place (escape::destination).
    #[serde(default)]
    pub escape_warp: Option<EscapeWarp>,
    /// FireRed's dynamic warp (see lib.rs Game::dynamic_warp): where a lift's doors lead. Absent in an older save: None.
    #[serde(default)]
    pub dynamic_warp: Option<EscapeWarp>,
    /// The moves Pokemon passed in a version that taught none (0.4.0) are owed (learn::catch_up). Absent
    /// in older saves, so the catch-up runs once when one loads; a new game starts with it done.
    #[serde(default)]
    pub moves_caught_up: bool,
    /// The wild kinds met in battle on each map, by map and species id: the Pokédex's "Found here" page
    /// lists only these (BL-2910, M-9). Absent in older saves, so it starts empty there.
    #[serde(default)]
    pub met_here: std::collections::BTreeMap<String, Vec<u16>>,
    /// The outdoor maps the player has stood on, by map id (flight.rs, FL-8: the sky opens over a map he has walked). Absent in an
    /// older save: it starts empty there, and FireRed's own visited marks of its towns count besides.
    #[serde(default)]
    pub stood_on: std::collections::BTreeSet<String>,
    /// The HALL OF FAME's records (hall_of_fame.c, EnterHallOfFame): each team that entered it, the newest last, at most `HOF_RECORDS` (FireRed keeps
    /// 50). Absent in a save made before 0.21.0 (the game could not be cleared): empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hall_of_fame: Vec<HofRecord>,
    /// The field's weather a script has put in force on this map (`setweather` then `doweather`, scrcmd.c 685-703), until the player leaves it:
    /// weather.rs reads it. Saved, as FireRed saves it (gSaveBlock1Ptr->weather, which ResumePausedWeather puts back in force when the save is
    /// loaded, field_weather_util.c 47-52). Absent in an older save: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather: Option<u16>,
    /// The map `weather` was put in force on: leaving it ends the script's weather (the next map's header is the saved weather again,
    /// SetSavedWeatherFromCurrMapHeader), and a save loaded on it keeps it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub weather_map: String,
    /// What `setweather` has told the game (SetSavedWeather) and `doweather` has not yet put into force (SetNextWeather(GetSavedWeather())). Not saved.
    #[serde(skip)]
    pub weather_next: Option<u16>,
    /// The rules this game is played by (BL-2989 G1; RULES-modern-mechanics.md 2a). Absent in a save made
    /// before 0.6.0: it moves to Modern when loaded (with a one-time line).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<Rules>,
    /// The REPEL kind used last (REPEL AGAIN asks "use another?" for it when it wears off). 0: none yet.
    #[serde(default, skip_serializing_if = "is_zero_item")]
    pub last_repel: u16,
    /// How this game is played: always Story now. A save made before 0.10.0 has none, and a save made in the old Free play
    /// mode says Free; both are turned into a Story save when loaded (`persistence::to_story`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub play: Option<Play>,
    /// Y-6 (0.10.0 S-3): the player's and the rival's names, chosen in Oak's welcome. A save without them says
    /// FireRed's defaults, RED and BLUE (player_name, rival_name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rival_name: Option<String>,
    /// 2.0.0: the player chose GIRL in Oak's welcome. A save without it is the boy's.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub girl: bool,
    /// sPCBoxToSendMon (field_specials.c 50): the box a Pokemon was last sent to, kept as SendMonToPC starts (not saved,
    /// as FireRed keeps it in EWRAM).
    #[serde(skip)]
    pub pc_box_to_send_mon: u8,
    /// RM-4 (0.22.0): FireRed's roamers (roamer.rs): the one roaming now with its place, how many have started, the player's last
    /// three maps. Absent in a save made before it: none has started.
    #[serde(default)]
    pub roamers: crate::roamer::Roamers,
    /// 0.24.0 (Modern, Hoenn linked): LATIAS and LATIOS roaming the Sevii Islands, the same record as `roamers` on the islands' own sets
    /// (roamer.rs `lati_map_changed`). Absent in a save made before it: none has started.
    #[serde(default)]
    pub lati: crate::roamer::Roamers,
    /// 0.25.0 (MT-7, MT-9): the Master Trainers won, the day of each and the title the Trainer Card shows (master_trainers.rs).
    #[serde(default, skip_serializing_if = "crate::master_trainers::Book::is_empty")]
    pub masters: crate::master_trainers::Book,
    /// MP-1: the PP its Pokemon hold are counted by Modern's base PP (true) or FireRed's (false: every save made before
    /// MP-1, whatever its rules). Session::follow_rules brings them to the rules' (State::keep_pp_spent).
    #[serde(default)]
    pub pp_modern: bool,
    /// The team's stats were worked out from Modern's base stats (true) or FireRed's (false: every save made before this field, whatever its rules; a Modern
    /// one is worked out again, which changes nothing it already had). Session::follow_rules brings them to the rules' on loading, even when the data's
    /// numbers already are the rules' (CalculateMonStats, as FireRed does when a Pokemon is loaded). A save made before this field has None: its team is worked
    /// out once, whichever numbers it was made under.
    #[serde(default)]
    pub stats_modern: Option<bool>,
    /// CH-5, CH-6: the ball the battle's ball button throws, the one last chosen by stepping left and right on the
    /// battle's row or by a throw from the BAG's POKe BALLS pocket (an item number; the POKe BALL in a save made before it).
    #[serde(default = "default_poke_ball")]
    pub selected_ball: u16,
    /// The PC's item storage (FireRed's pcItems, 30 slots): the bedroom PC's POTION to start with (`starting_pc_items`).
    #[serde(default = "starting_pc_items")]
    pub pc_items: Vec<Slot>,
    /// gSaveBlock1.savedMusic (overworld.c): the song a script saved (savebgm, playbgm with save) that every map load plays instead
    /// of the map's own. 0: none. Absent in an older save, which reads as none.
    #[serde(default)]
    pub saved_music: u16,
    /// gSaveBlock1Ptr->registeredItem (item_menu.c): the key item the BAG's REGISTER put on SELECT; 0 none. Absent in an older save.
    #[serde(default)]
    pub registered_item: u16,
    /// D-565: the second to fourth items on SELECT (the BAG's REGISTER fills up to `REGISTER_SLOTS`, the first in `registered_item`, FireRed's own
    /// field, so a save from before and FireRed's own meaning of it are kept). Absent in an older save: none.
    #[serde(default)]
    pub registered_more: Vec<u16>,
    /// gSaveBlock1Ptr->coins (coins.c; the Game Corner's COINS). Absent in a save made before the Game Corner: 0 coins.
    #[serde(default)]
    pub coins: u16,
    /// gSaveBlock2Ptr->berryCrush.berryPowderAmount (berry_powder.c; kept plain, FireRed XORs it with the save's key). BERRY CRUSH is the only
    /// way to earn it and needs two players, so it stays what it was: 0. Absent in an older save.
    #[serde(default)]
    pub berry_powder: u32,
    /// gSaveBlock1Ptr->easyChatProfile (easy_chat.c): the four words of the profile the Mystery Event Club's woman asks for, as FireRed saves them
    /// (`group << 9 | index`). Empty while none was made: FireRed's default words then (I AM A POKéMON FRIEND). Absent in an older save: empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub easy_chat_profile: Vec<u16>,
    /// gSaveBlock1Ptr->mysteryGift.questionnaireWords (mystery_gift.c 82-85): the four words of the Viridian Mart's questionnaire, written by
    /// OK (CommitECWords) and shown again on the next visit. Empty while none was given: four empty places (InitQuestionnaireWords). Absent
    /// in an older save: empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub easy_chat_questionnaire: Vec<u16>,
    /// gSaveBlock1Ptr->mail (global.h 798): the sixteen mails, 0 to 5 the party's and 6 to 15 the PC's MAILBOX (`mail.rs`). Empty until a MAIL
    /// is first given (a save with no mail is the save it always was), and absent in an older save.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mails: Vec<crate::mail::Mail>,
    /// gNumSafariBalls (safari_zone.c): the SAFARI BALLs left in the Safari Zone game; 0 outside it. Absent in an older save: 0, and
    /// with FLAG_SYS_SAFARI_MODE not set either, the player is not in the Safari Zone.
    #[serde(default)]
    pub safari_balls: u8,
    /// gSafariZoneStepCounter (safari_zone.c): the steps left of the Safari Zone game (600 at the start). Absent in an older save: 0.
    #[serde(default)]
    pub safari_steps: u16,
    /// The VS SEEKER's battery, offer count and marks (vs_seeker.rs; FireRed's trainerRematchStepCounter and trainerRematches). Absent in an
    /// older save: empty, FireRed's new-game state.
    #[serde(default)]
    pub vs_seeker: crate::vs_seeker::Saved,
    /// gSaveBlock1Ptr->fameChecker (fame_checker.rs): what the FAME CHECKER holds of each of sixteen people. Absent in a save made
    /// before the FAME CHECKER was built: `fame_checker::catch_up_save` gives it what the save's story flags say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fame_checker: Option<crate::fame_checker::FameChecker>,
    /// gSaveBlock1Ptr->towerChallengeId and trainerTower[4] (trainer_tower.rs; 0.22.0 TT-5, TT-6): the Trainer Tower's mode in play and
    /// each mode's record. Absent in a save made before it, and left out of one that has not entered the Tower.
    #[serde(default, skip_serializing_if = "crate::trainer_tower::Tower::is_new")]
    pub tower: crate::trainer_tower::Tower,
    /// gSaveBlock1Ptr->route5DayCareMon (daycare.c; day_care.rs): the Pokemon left at the Route 5 Day Care, with the steps
    /// the player has walked since. Absent in a save made before it: nothing is left there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route5_day_care: Option<DayCareMon>,
    /// gSaveBlock1Ptr->daycare (daycare.c; breeding.rs, BR-1): Four Island's Day Care, the only one that breeds: two Pokemon, the egg
    /// waiting (its personality, 0 for none) and the step counter of the egg cycles. Absent in a save made before it: empty.
    #[serde(default, skip_serializing_if = "DayCare::is_unused")]
    pub day_care: DayCare,
    /// 0.25.0 MT-4: while a Master Trainer's duel is on, the team as it was (the duel's team is one healed copy). It is saved with the
    /// state, so no save or crash loses the team: a load puts it back (`restore_duel_team`) and the duel is over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duel_team: Option<Vec<Pokemon>>,
    /// GAME_STAT_HATCHED_EGGS (daycare.c AddHatchedMonToParty's scene): the eggs hatched. Absent in a save made before it: none.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub hatched_eggs: u32,
    /// GAME_STAT_ENTERED_HOF (hall_of_fame.c): the times the HALL OF FAME was entered, which goes on past the `HOF_RECORDS` teams kept. Absent in a save
    /// made before it: the records it has (`hall_of_fame_entries`).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub entered_hof: u32,
    /// CHAMPION_SAVEWARP (save_location.c 105-111, SetPostgameFlags; sevii_story.rs): set when Celio links the network to Hoenn (SV-6), the one
    /// effect of FireRed's postgame flags this game has. Absent in a save made before it: off.
    #[serde(default, skip_serializing_if = "is_false")]
    pub champion_save_warp: bool,
    /// The quest log's kept scenes (quest_log.c's `questLog[4]`, quest_log_book.rs): what the recap plays on Continue. Absent in a save made before it, and
    /// for a game that recorded nothing: none.
    #[serde(default, skip_serializing_if = "crate::quest_log_book::QuestLogBook::is_unused")]
    pub quest_log: crate::quest_log_book::QuestLogBook,
    /// The player was carried off (whiteout, Teleport, Dig, an Escape Rope, FLY): the building left is forgotten on the field's next frame.
    #[serde(skip)]
    pub quest_warped: bool,
    /// Item uses waiting to be told to the quest log (RecordEvent_UsedItem: id and words), taken by the field's next frame; never saved.
    #[serde(skip)]
    pub quest_events: Vec<(u16, Vec<u16>)>,
}
/// struct DaycareMon (global.h) of the Route 5 Day Care, without the mail slot (no Pokemon holds mail in this game): the
/// Pokemon as it went in (a box Pokemon: its level and stats are worked out when it comes out) and `steps`, one for every
/// step the player has walked since, each of them one point of experience when it is taken back.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DayCareMon {
    pub mon: BoxPokemon,
    pub steps: u32,
    /// DaycareMon.mail.message (global.h 542): the mail the Pokemon held when it went in (StorePokemonInDaycare: the mail is copied here and taken from the
    /// Pokemon); it is given back with it (TakeSelectedPokemonFromDaycare, GiveMailToMon2). Absent in an older save and for a Pokemon that held none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mail: Option<crate::mail::Mail>,
}

/// struct DayCare (global.h 549-556), Four Island's: `mons` the two slots (each a box Pokemon and the steps walked since it went in),
/// `offspring` the egg waiting for the Day Care Man (offspringPersonality: its personality's low half, 0 for none) and `step_counter` the
/// egg cycles' counter (a u8 that counts every step the player walks, whoever is in the Day Care).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DayCare {
    #[serde(default)]
    pub mons: [Option<DayCareMon>; 2],
    #[serde(default)]
    pub offspring: u16,
    #[serde(default)]
    pub step_counter: u8,
}
impl DayCare {
    /// Nothing in it, no egg waiting and the counter at its start: what a save from before it holds (it is then not written).
    pub fn is_unused(&self) -> bool {
        self.mons.iter().all(Option::is_none) && self.offspring == 0 && self.step_counter == 0
    }
}

/// How a game is played, remembered by the save. Story: FireRed's scripts and the map's scenes run, nothing is given
/// early. `Free` is the old mode that has left the game: it only names what an old save said, and a loaded save never
/// stays one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Play {
    #[default]
    Story,
    Free,
}

/// The rules of a game (BL-2989 G1): each a row in OPTION's RULES group, set together by a preset. 0.6.0
/// has the two that act today; the others arrive with their features (N-12).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    /// Boxes open from the POKéMON screen, and a box keeps a Pokémon's HP, status and PP (N-4). Off: only
    /// the Pokémon Center's PC, which heals FireRed's way.
    pub boxes_from_menu: bool,
    /// REMEMBER MOVES on the Summary (BL-3012).
    pub remember_moves: bool,
    /// MODERN BATTLES (BL-2989 G2; E-2, D-308 point 2): battles under the newest games' rules, all at once: the
    /// physical / special split by the move (the row's first rule), Modern's numbers, types and base stats, and MB-3 to
    /// MB-8 (Battle::set_modern_rules, battle_screen::Screen::follow_rules, Session::follow_rules). Off: FireRed's.
    #[serde(default = "yes")]
    pub split: bool,
    /// AUTOSAVE (the launcher design v2, H-16): on in Modern, off in FireRed original. Missing from a save
    /// made before 0.7.0; `fill_missing` gives it the preset the other rows match.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autosave: Option<bool>,
    /// EXP. SHARE (D-297, RULES ES-1): on, every team Pokemon that did not battle gets half the experience; off,
    /// FireRed's held item. On in Modern, off in FireRed original. Missing from a save made before 0.8.0
    /// (fill_exp_share).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exp_share: Option<bool>,
    /// ABILITIES (BL-3151, AB-1): MODERN (true) gives each ability the form it has in today's games (Showdown's
    /// data/abilities.ts), FIRERED (false) FireRed's own code line for line. On in Modern, off in FireRed original.
    /// Missing from a save made before it: it follows MODERN BATTLES' row (`abilities`), so nothing changes for an
    /// older save until the row is set by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abilities: Option<bool>,
    /// CATCH FORMULA (D-253, CT-6a): ON is MODERN, the newest generation's way of working out a catch; OFF is FIRERED,
    /// FireRed's own. On in Modern, off in FireRed original. Missing from a save made before 0.10.1 (fill_catch_formula).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catch_formula: Option<bool>,
    /// POISON IN THE FIELD (BL-3217): ON is FireRed's rule (field_control_avatar.c UpdatePoisonStepCounter, field_poison.c
    /// DoPoisonFieldEffect: every fifth step a poisoned team Pokemon loses 1 HP, with FireRed's sound and mosaic), OFF is
    /// today's games' (walking never hurts). Off in Modern, on in FireRed original. Missing from a save made before it
    /// (fill_poison_field).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poison_field: Option<bool>,
    /// NICKNAME AFTER A CATCH (CT-3): ON is FireRed's (BattleScript_SuccessBallThrow: "Give a nickname to the captured X?" with YES / NO and the
    /// naming screen, after every catch), OFF is today's games' (a nickname can be given from the Summary at any time). On in FireRed
    /// original, off in Modern. Missing from a save made before it: it follows CATCH FORMULA's row the other way (MODERN's catch, no question).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nickname_catch: Option<bool>,
    /// FREE PREMIER BALL (BL-3276): ON, buying ten POKé BALLS at a time throws in a PREMIER BALL for every ten (today's games'
    /// mart; FireRed's own shop.c adds only what was bought: its `gText_ThrowInPremierBall` is a Japanese line no code uses),
    /// OFF is FireRed's. On in Modern, off in FireRed original. Missing from a save made before it: it follows CATCH FORMULA's row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub premier_bonus: Option<bool>,
    /// TMS KEPT (the Modern rows, RULES-modern-mechanics section 4): ON, a TM teaches its move and stays in the bag (today's games' reusable
    /// TMs); OFF is FireRed's, where it is used up. On in Modern, off in FireRed original. Missing from a save made before it: it follows MODERN BATTLES.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tms_kept: Option<bool>,
    /// NO BAG LIMIT: ON, a pocket takes any number of kinds of item (today's games' bag grows with you); OFF is FireRed's, a pocket of fixed size.
    /// On in Modern, off in FireRed original. Missing from a save made before it: it follows MODERN BATTLES.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bag_unlimited: Option<bool>,
    /// REPEL AGAIN: ON, when a REPEL wears off and another of the same kind is in the bag the game asks "use another?" (today's games'); OFF is
    /// FireRed's, which only says it wore off. On in Modern, off in FireRed original. Missing from a save made before it: it follows MODERN BATTLES.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repel_again: Option<bool>,
    /// MEGA EVOLUTION (MG-1): ON, a Pokemon holding its Mega Stone can Mega Evolve in battle once the player has the KEY STONE
    /// (today's games' rule); OFF, stones do nothing and nobody Mega Evolves, as in FireRed. On in Modern, off in FireRed original.
    /// Missing from a save made before it: it follows MODERN BATTLES' row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mega: Option<bool>,
    /// BADGE STAT BOOSTS (the Modern rows, RULES-modern-mechanics section 4; LEFT-OUT-pieces row 59): ON, FireRed's badge boosts: the player's
    /// Pokemon get a tenth more ATTACK (BOULDERBADGE), DEFENSE (SOULBADGE), SP. ATK and SP. DEF (VOLCANOBADGE) and SPEED (THUNDERBADGE) in
    /// battle; OFF, today's games', where a badge boosts nothing. Off in Modern, on in FireRed original. Missing from a save made before it: it
    /// follows MODERN BATTLES (off with it, on without).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge_boost: Option<bool>,
    /// REGIONAL FORMS (FV-2): ON, the Alolan forms can be met and received (the traders of the Pokemon Centers, forms.rs);
    /// OFF, as in FireRed, none can: a form already owned stays the player's and keeps working. On in Modern, off in FireRed
    /// original. Missing from a save made before it: it follows MODERN BATTLES' row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regional_forms: Option<bool>,
    /// WILD POKeMON'S SIZE AND AURA (0.18.0 SZ-6): ON, a wild Pokemon is made XS, S, AV, L or XL as in Let's Go, drawn larger or smaller,
    /// red- or blue-aura'd in the grass when XL or XS and worth more experience (SZ-1 to SZ-5); OFF, as in FireRed, every wild Pokemon
    /// is average with no aura and no bonus. On in Modern, off in FireRed original. Missing from a save made before it: it follows MODERN
    /// BATTLES' row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wild_size: Option<bool>,
    /// TRAINERS (0.19.0 TA-1): ON is SMART, a trainer chooses by its class's level (design AI-trainers-and-wild-pokemon: BAD MOVE, TRY TO FAINT,
    /// VIABILITY, the two-hit knock-out, a beginner's mistakes); OFF is ORIGINAL, FireRed's scripts exactly. On in Modern, off in FireRed original.
    /// Missing from a save made before it: it follows MODERN BATTLES' row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smart_trainers: Option<bool>,
    /// WILD POKeMON (TA-2, TA-8): ON is SENSIBLE, a wild Pokemon still chooses at random but never a move that cannot work this turn; OFF is
    /// ORIGINAL, FireRed's plain random choice. On in Modern, off in FireRed original. Missing from a save made before it: follows MODERN BATTLES.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sensible_wild: Option<bool>,
    /// EGG NATURE (BR-6, ST-13): ON, an EVERSTONE held by a parent hands its nature to the egg (today's games); OFF, the egg's nature is random, as in FireRed. On in Modern, off in FireRed original. Missing from a save made before it: it follows MODERN BATTLES' row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub egg_nature: Option<bool>,
    /// EGG IVS (BR-6, ST-13): ON, a DESTINY KNOT held by a parent hands five of its IVs to the egg; OFF, FireRed's three, always. On in Modern, off in FireRed original. Missing from a save made before it: it follows MODERN BATTLES' row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub egg_ivs: Option<bool>,
    /// EGG MOVES FROM THE MOTHER (BR-6): ON, the egg's moves are chosen from the mother's egg moves too; OFF, the father's alone, as in FireRed. On in Modern, off in FireRed original. Missing from a save made before it: it follows MODERN BATTLES' row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub egg_mother_moves: Option<bool>,
    /// EGG BALL (BR-6): ON, the egg is in the mother's ball (the non-DITTO parent's with a DITTO; a MASTER BALL becomes a POKE BALL); OFF, always a POKE BALL, as in FireRed. On in Modern, off in FireRed original. Missing from a save made before it: it follows MODERN BATTLES' row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub egg_ball: Option<bool>,
    /// EGG ABILITY (BR-6, HA-15): ON, a hidden ability passes to the egg, 60 in 100 from the mother (or the non-DITTO parent with a DITTO); OFF, none, as in FireRed. On in Modern, off in FireRed original. Missing from a save made before it: it follows MODERN BATTLES' row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub egg_ability: Option<bool>,
    /// EGG CYCLES (BR-6): ON, a FLAME BODY or MAGMA ARMOR in the team halves the steps an egg needs; OFF, no ability does, as in FireRed. On in Modern, off in FireRed original. Missing from a save made before it: it follows MODERN BATTLES' row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub egg_cycles: Option<bool>,
    /// MASTER TRAINERS (0.25.0 MT-1): ON, the Master Trainers of Let's Go (one per kind, a one-Pokemon duel each, a title for each win) stand in
    /// Kanto once the Hall of Fame is entered; OFF, as in FireRed, none. On in Modern, off in FireRed original. Missing from a save made before
    /// it: it follows MODERN BATTLES' row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master_trainers: Option<bool>,
    /// DAY AND NIGHT (TD-1): GAME TIME (the game's own clock, one day to an hour of play), PC CLOCK (the PC's hour) or ALWAYS DAY
    /// (FireRed's: the sun never moves). GAME TIME in Modern, ALWAYS DAY in FireRed original. Missing from a save made before it:
    /// it follows MODERN BATTLES' row (`day_night`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day_night: Option<crate::daynight::DayNight>,
    /// BATTLE SCENES (MO-26, step O2): 0 FULL (every move's look with its big moments: the added camera, the hold, the wind-up and the
    /// aftermath), 1 PLAIN (each look at its own length, nothing added), 2 OFF (no move look at all, FireRed's BATTLE SCENE OFF). FULL in
    /// Modern, PLAIN in FireRed original. Missing from a save made before it: it follows MODERN BATTLES' row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battle_scenes: Option<u8>,
    /// BATTLE CAMERA (BC-24): 0 DYNAMIC (the camera moves slowly round the battle while the game waits, and follows a move), 1 STATIC (it
    /// stands at home and moves only as it always did). DYNAMIC in both presets; missing from an older save: DYNAMIC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battle_camera: Option<u8>,
    /// TEXT SPEED (FireRed's OPTION row): 0 SLOW, 1 MID, 2 FAST, 3 INSTANT. FAST in Modern, MID (FireRed's own default) in FireRed original;
    /// missing from an older settings file or save: that default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_speed: Option<u8>,
}

fn yes() -> bool {
    true
}
fn is_zero_item(n: &u16) -> bool {
    *n == 0
}

/// The Cape Brink tutor's numbers (include/constants/moves.h 380-382) and flags (flags.h 761-764): one lesson of each move, and the flag that ends him.
pub const MOVETUTOR_FRENZY_PLANT: usize = 15;
pub const MOVETUTOR_BLAST_BURN: usize = 16;
pub const MOVETUTOR_HYDRO_CANNON: usize = 17;
pub const FLAG_TUTOR_FRENZY_PLANT: u16 = 0x2DE;
pub const FLAG_TUTOR_BLAST_BURN: u16 = 0x2DF;
pub const FLAG_TUTOR_HYDRO_CANNON: u16 = 0x2E0;
pub const FLAG_LEARNED_ALL_MOVES_AT_CAPE_BRINK: u16 = 0x2E1;
/// sCapeBrinkCompatibleSpecies (field_specials.c 2213-2217), in tutor order (15, 16, 17).
const BRINK_FIRERED: [&[&str]; 3] = [&["SPECIES_VENUSAUR"], &["SPECIES_CHARIZARD"], &["SPECIES_BLASTOISE"]];
/// Modern's (SV-17): the grass, fire and water starters' finals of Kanto, Johto and Hoenn.
const BRINK_MODERN: [&[&str]; 3] = [
    &["SPECIES_VENUSAUR", "SPECIES_MEGANIUM", "SPECIES_SCEPTILE"],
    &["SPECIES_CHARIZARD", "SPECIES_TYPHLOSION", "SPECIES_BLAZIKEN"],
    &["SPECIES_BLASTOISE", "SPECIES_FERALIGATR", "SPECIES_SWAMPERT"],
];
/// Whether a flag is a move tutor's done flag (flags.h: FLAG_TUTOR_DOUBLE_EDGE to _BODY_SLAM, the Cape Brink three and FLAG_LEARNED_ALL_MOVES_AT_CAPE_BRINK).
pub fn is_tutor_flag(id: u16) -> bool {
    (0x2C0..=0x2CE).contains(&id) || (FLAG_TUTOR_FRENZY_PLANT..=FLAG_LEARNED_ALL_MOVES_AT_CAPE_BRINK).contains(&id)
}
/// The flag of a Cape Brink tutor number (any but 15 and 16 is HYDRO CANNON's, as in HasLearnedAllMovesFromCapeBrinkTutor).
pub fn cape_brink_flag(tutor: usize) -> u16 {
    match tutor {
        MOVETUTOR_FRENZY_PLANT => FLAG_TUTOR_FRENZY_PLANT,
        MOVETUTOR_BLAST_BURN => FLAG_TUTOR_BLAST_BURN,
        _ => FLAG_TUTOR_HYDRO_CANNON,
    }
}

/// Which preset the rules match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Modern,
    FireRed,
    Custom,
}

impl Rules {
    pub fn modern() -> Self {
        Self { boxes_from_menu: true, remember_moves: true, split: true, autosave: Some(true), exp_share: Some(true), abilities: Some(true), catch_formula: Some(true), poison_field: Some(false), nickname_catch: Some(false), premier_bonus: Some(true), regional_forms: Some(true), mega: Some(true), egg_nature: Some(true), egg_ivs: Some(true), egg_mother_moves: Some(true), egg_ball: Some(true), egg_ability: Some(true), egg_cycles: Some(true), master_trainers: Some(true), tms_kept: Some(true), bag_unlimited: Some(true), repel_again: Some(true), badge_boost: Some(false), wild_size: Some(true), smart_trainers: Some(true), sensible_wild: Some(true), day_night: Some(crate::daynight::DayNight::GameTime), battle_scenes: Some(0), battle_camera: Some(0), text_speed: Some(2) }
    }
    pub fn firered() -> Self {
        Self { boxes_from_menu: false, remember_moves: false, split: false, autosave: Some(false), exp_share: Some(false), abilities: Some(false), catch_formula: Some(false), poison_field: Some(true), nickname_catch: Some(true), premier_bonus: Some(false), regional_forms: Some(false), mega: Some(false), egg_nature: Some(false), egg_ivs: Some(false), egg_mother_moves: Some(false), egg_ball: Some(false), egg_ability: Some(false), egg_cycles: Some(false), master_trainers: Some(false), tms_kept: Some(false), bag_unlimited: Some(false), repel_again: Some(false), badge_boost: Some(true), wild_size: Some(false), smart_trainers: Some(false), sensible_wild: Some(false), day_night: Some(crate::daynight::DayNight::AlwaysDay), battle_scenes: Some(1), battle_camera: Some(0), text_speed: Some(1) }
    }
    /// NO HMs (FIELD-no-hms.md FH-14, D-179): the field techniques are the player's under Modern (and Custom); under FireRed original the HMs
    /// are FireRed's own (taught, a slot, the Pokemon in the team, the question). It has no row of its own: it follows the preset.
    pub fn no_hms(self) -> bool {
        self.preset() != Preset::FireRed
    }
    /// RUNNING SHOES FROM THE START (the owner's choice, 2026-12-04, split by preset): under Modern (and Custom, as NO HMs) the B button runs from the
    /// first step and FireRed's RUNNING SHOES flag is the player's with it; under FireRed original running is FireRed's: from the aide in Pewter
    /// City. It has no row of its own: it follows the preset.
    pub fn shoes_from_start(self) -> bool {
        self.preset() != Preset::FireRed
    }
    /// SH-1: the shiny odds these rules play by: FireRed original's 8 (1 in 8,192), else (Modern and Custom, as NO HMs) today's 16
    /// (1 in 4,096). It has no row of its own: it follows the preset.
    pub fn shiny_odds(self) -> u32 {
        if self.preset() == Preset::FireRed { SHINY_ODDS } else { SHINY_ODDS_MODERN }
    }
    /// THE JUDGE, THE EV CHART AND POKeRUS (0.18.0 JE-1 to JE-6): Modern's (STATS ST-1, ST-6, ST-12). Under FireRed original IVs and EVs are
    /// never shown and POKeRUS never appears (FireRed's own infection is an empty stub, pokemon.c 5606-5688). Custom has them with
    /// Modern, as NO HMs does. It has no row of its own: it follows the preset.
    pub fn modern_extras(self) -> bool {
        self.preset() != Preset::FireRed
    }
    /// THE TOWN MAP FROM THE MAIN MENU (owner D-1056): under Modern (and Custom, as NO HMs) TOWN MAP is an entry of the main menu once the Town
    /// Map is held, FLY is chosen on it (never on a card that does not know it), and the map is given on leaving Route 1 after OAK's PARCEL is
    /// delivered if it was not asked for at Daisy's. Under FireRed original the Town Map is the bag's item and Daisy's gift only. It has no row
    /// of its own: it follows the preset.
    pub fn town_map_menu(self) -> bool {
        self.preset() != Preset::FireRed
    }
    /// BRAILLE READING (row braille-signs): under Modern (and Custom, as NO HMs) a braille sign shows, under its dots, the words it was written
    /// with, in small letters; under FireRed original only the dots, as FireRed. It has no row of its own: it follows the preset.
    pub fn braille_reading(self) -> bool {
        self.preset() != Preset::FireRed
    }
    /// FOLLOWING POKEMON (design FP, POKEMON-follower-summary-and-moves.md section 4): under Modern (and Custom, as NO HMs) the Pokemon the
    /// player chose walks behind him; under FireRed original nobody follows, as in FireRed. It has no row of its own: it follows the preset.
    pub fn following_pokemon(self) -> bool {
        self.preset() != Preset::FireRed
    }
    /// What FireRed does not have and the owner's rules add beyond Kanto (POKEDEX-every-kind-in-one-game.md PX-5 to PX-11, 0.23.0 SV-11 to SV-14):
    /// the Hoenn visitors, Celio's three starters, the ROOT and CLAW FOSSILs and the two event tickets. Under FireRed original (the cartridge exactly)
    /// none of it is there; it follows the preset, as NO HMs does.
    pub fn beyond_kanto(self) -> bool {
        self.preset() != Preset::FireRed
    }
    /// THE LEGENDS FROM LATER GAMES (POKEDEX-every-kind-in-one-game.md section 5): the places that give REGIROCK, REGICE, REGISTEEL, GROUDON, KYOGRE,
    /// JIRACHI, LATIAS and LATIOS are Modern's (and Custom's, as NO HMs); under FireRed original FireRed's own Pokemon are all there is. It has no
    /// row of its own: it follows the preset.
    pub fn extra_legends(self) -> bool {
        self.preset() != Preset::FireRed
    }
    /// The Cape Brink tutor (SV-16, SV-17): FireRed original keeps FireRed's rule (the LEAD must be VENUSAUR, CHARIZARD or BLASTOISE at friendship 255); under
    /// Modern (and Custom) any of the nine starter finals qualifies and the player picks the Pokemon in the party menu. It follows the preset, as NO HMs does.
    pub fn ultimate_finals(self) -> bool {
        self.preset() != Preset::FireRed
    }
    /// AUTOSAVE's value (on until a save says otherwise).
    pub fn autosave(self) -> bool {
        self.autosave.unwrap_or(true)
    }
    /// EXP. SHARE's value (off until a save says otherwise: FireRed's sharing).
    pub fn exp_share(self) -> bool {
        self.exp_share.unwrap_or(false)
    }
    /// ABILITIES' value (AB-1): the row's own, else what MODERN BATTLES says (a save from before the row).
    pub fn abilities(self) -> bool {
        self.abilities.unwrap_or(self.split)
    }
    /// The rules with ABILITIES written out, for comparing with a preset.
    fn settled(self) -> Self {
        Self { abilities: Some(self.abilities()), poison_field: Some(self.poison_in_field()), nickname_catch: Some(self.nickname_after_catch()), premier_bonus: Some(self.premier_ball_bonus()), regional_forms: Some(self.regional_forms()), mega: Some(self.mega_evolution()), egg_nature: Some(self.egg_nature()), egg_ivs: Some(self.egg_ivs()), egg_mother_moves: Some(self.egg_mother_moves()), egg_ball: Some(self.egg_ball()), egg_ability: Some(self.egg_ability()), egg_cycles: Some(self.egg_cycles()), master_trainers: Some(self.master_trainers()), tms_kept: Some(self.tms_kept()), bag_unlimited: Some(self.bag_unlimited()), repel_again: Some(self.repel_again()), badge_boost: Some(self.badge_boost()), wild_size: Some(self.wild_size()), smart_trainers: Some(self.smart_trainers()), sensible_wild: Some(self.sensible_wild()), day_night: Some(self.day_night()), battle_scenes: Some(self.battle_scenes()), battle_camera: Some(self.battle_camera()), text_speed: Some(self.text_speed()), ..self }
    }
    /// TMS KEPT's value: the row's own, else MODERN BATTLES' (a save from before the row).
    pub fn tms_kept(self) -> bool {
        self.tms_kept.unwrap_or(self.split)
    }
    /// TUTORS AGAIN (no row of its own: MODERN BATTLES' value): every move tutor teaches any number of times, Cape Brink's included. FireRed's tutors
    /// teach once (each script sets its FLAG_TUTOR_* and refuses after it).
    pub fn tutors_again(self) -> bool {
        self.split
    }
    /// NO BAG LIMIT's value: the row's own, else MODERN BATTLES' (a save from before the row).
    pub fn bag_unlimited(self) -> bool {
        self.bag_unlimited.unwrap_or(self.split)
    }
    /// REPEL AGAIN's value: the row's own, else MODERN BATTLES' (a save from before the row).
    pub fn repel_again(self) -> bool {
        self.repel_again.unwrap_or(self.split)
    }
    /// REGIONAL FORMS' value (FV-2): the row's own, else what MODERN BATTLES says (a save from before the row).
    pub fn regional_forms(self) -> bool {
        self.regional_forms.unwrap_or(self.split)
    }
    /// BADGE STAT BOOSTS' value: the row's own, else the reverse of MODERN BATTLES' (a save from before the row: FireRed's boosts without it).
    pub fn badge_boost(self) -> bool {
        self.badge_boost.unwrap_or(!self.split)
    }
    /// DAY AND NIGHT's value: the row's own, else GAME TIME when MODERN BATTLES is on and ALWAYS DAY when it is off (a save from before the row).
    pub fn day_night(self) -> crate::daynight::DayNight {
        self.day_night.unwrap_or(if self.split { crate::daynight::DayNight::GameTime } else { crate::daynight::DayNight::AlwaysDay })
    }
    /// BATTLE SCENES' value (0 FULL, 1 PLAIN, 2 OFF): the row's own, else FULL with MODERN BATTLES and PLAIN without (a save from before the row).
    pub fn battle_scenes(self) -> u8 {
        self.battle_scenes.unwrap_or(if self.split { 0 } else { 1 }).min(2)
    }
    /// BATTLE CAMERA's value (0 DYNAMIC, 1 STATIC): the row's own, else DYNAMIC.
    pub fn battle_camera(self) -> u8 {
        self.battle_camera.unwrap_or(0).min(1)
    }
    /// TEXT SPEED's value (0 SLOW, 1 MID, 2 FAST, 3 INSTANT): the row's own, else FAST with MODERN BATTLES and MID (FireRed's default) without;
    /// a value past the last is MID (GetTextSpeedSetting, talk::setting).
    pub fn text_speed(self) -> u8 {
        crate::talk::setting(self.text_speed.unwrap_or(if self.split { 2 } else { crate::talk::MID_SETTING }))
    }
    /// MEGA EVOLUTION's value: the row's own, else MODERN BATTLES' (a save from before the row).
    pub fn mega_evolution(self) -> bool {
        self.mega.unwrap_or(self.split)
    }
    /// WILD POKeMON'S SIZE AND AURA's value (SZ-6): the row's own, else MODERN BATTLES' (a save from before the row).
    pub fn wild_size(self) -> bool {
        self.wild_size.unwrap_or(self.split)
    }
    /// TRAINERS' value (TA-1): the row's own, else MODERN BATTLES' (a save from before the row).
    pub fn smart_trainers(self) -> bool {
        self.smart_trainers.unwrap_or(self.split)
    }
    /// WILD POKeMON's value (TA-2): the row's own, else MODERN BATTLES' (a save from before the row).
    pub fn sensible_wild(self) -> bool {
        self.sensible_wild.unwrap_or(self.split)
    }
    /// EGG NATURE's value (BR-6): the row's own, else MODERN BATTLES' (a save from before the row).
    pub fn egg_nature(self) -> bool {
        self.egg_nature.unwrap_or(self.split)
    }
    /// EGG IVS' value (BR-6): the row's own, else MODERN BATTLES'.
    pub fn egg_ivs(self) -> bool {
        self.egg_ivs.unwrap_or(self.split)
    }
    /// EGG MOVES FROM THE MOTHER's value (BR-6): the row's own, else MODERN BATTLES'.
    pub fn egg_mother_moves(self) -> bool {
        self.egg_mother_moves.unwrap_or(self.split)
    }
    /// EGG BALL's value (BR-6): the row's own, else MODERN BATTLES'.
    pub fn egg_ball(self) -> bool {
        self.egg_ball.unwrap_or(self.split)
    }
    /// EGG ABILITY's value (BR-6, HA-15): the row's own, else MODERN BATTLES'.
    pub fn egg_ability(self) -> bool {
        self.egg_ability.unwrap_or(self.split)
    }
    /// EGG CYCLES' value (BR-6): the row's own, else MODERN BATTLES'.
    pub fn egg_cycles(self) -> bool {
        self.egg_cycles.unwrap_or(self.split)
    }
    /// MASTER TRAINERS' value (MT-1): the row's own, else MODERN BATTLES' (a save from before the row).
    pub fn master_trainers(self) -> bool {
        self.master_trainers.unwrap_or(self.split)
    }
    /// FREE PREMIER BALL's value: the row's own, else CATCH FORMULA's (a save from before the row).
    pub fn premier_ball_bonus(self) -> bool {
        self.premier_bonus.unwrap_or(self.catch_formula())
    }
    /// NICKNAME AFTER A CATCH's value: the row's own, else the other way from CATCH FORMULA (a save from before the row).
    pub fn nickname_after_catch(self) -> bool {
        self.nickname_catch.unwrap_or(!self.catch_formula())
    }
    /// POISON IN THE FIELD's value: true is FireRed's (on until a save says otherwise: walking hurt before the row).
    pub fn poison_in_field(self) -> bool {
        self.poison_field.unwrap_or(true)
    }
    /// BL-3217: a save from before the row gets it as CATCH FORMULA does: OFF (Modern's) when its other rows are exactly
    /// Modern's (the game says so once), else ON (FireRed original and Custom are not touched: walking hurt as it did).
    pub fn fill_poison_field(&mut self) -> bool {
        if self.poison_field.is_some() {
            return false;
        }
        let modern = Self { poison_field: None, nickname_catch: None, premier_bonus: None, ..self.settled() } == Self { poison_field: None, nickname_catch: None, premier_bonus: None, ..Self::modern() };
        self.poison_field = Some(!modern);
        modern
    }
    /// CATCH FORMULA's value: true is MODERN's (off until a save says otherwise: FireRed's catch).
    pub fn catch_formula(self) -> bool {
        self.catch_formula.unwrap_or(false)
    }
    /// CT-6a: a save from before the row gets it as ES-6 gives EXP. SHARE: ON when its other rows are exactly Modern's
    /// (and the game says so once; the older rows are filled first), else OFF (FireRed original and Custom catch as they did).
    pub fn fill_catch_formula(&mut self) -> bool {
        if self.catch_formula.is_some() {
            return false;
        }
        let modern = Self { catch_formula: None, poison_field: None, nickname_catch: None, premier_bonus: None, ..self.settled() } == Self { catch_formula: None, poison_field: None, nickname_catch: None, premier_bonus: None, ..Self::modern() };
        self.catch_formula = Some(modern);
        modern
    }
    /// ES-6: a save from before the row gets it on its first load: ON when its other rows are exactly Modern's (the
    /// preset follows its new meaning, and the game says so once), else OFF (FireRed original and Custom are not
    /// touched: OFF is how they shared). True when it was set ON.
    pub fn fill_exp_share(&mut self) -> bool {
        if self.exp_share.is_some() {
            return false;
        }
        let modern = Self { catch_formula: None, poison_field: None, nickname_catch: None, premier_bonus: None, ..self.settled() } == Self { exp_share: None, catch_formula: None, poison_field: None, nickname_catch: None, premier_bonus: None, ..Self::modern() };
        self.exp_share = Some(modern);
        modern
    }
    /// A row missing from a save takes the value of the preset its present rows match; Custom takes
    /// Modern's (the launcher design v2, H-16). True when a row was filled in.
    pub fn fill_missing(&mut self) -> bool {
        if self.autosave.is_some() {
            return false;
        }
        let firered = Self { autosave: None, exp_share: self.exp_share, catch_formula: self.catch_formula, poison_field: self.poison_field.or(Some(true)), premier_bonus: Some(self.premier_ball_bonus()), regional_forms: Some(self.regional_forms()), ..Self::firered() };
        self.autosave = Some(self.settled() != firered);
        true
    }
    /// The preset row's value: a preset's name when every row matches it, else Custom.
    pub fn preset(self) -> Preset {
        let me = self.settled();
        if me == Self::modern() {
            Preset::Modern
        } else if me == Self::firered() {
            Preset::FireRed
        } else {
            Preset::Custom
        }
    }
    /// Left or right on the preset row: Modern and FireRed original in turn (Custom is never chosen).
    pub fn next_preset(self) -> Self {
        if self.preset() == Preset::Modern { Self::firered() } else { Self::modern() }
    }
    /// The PRESET row moved one place (BL-3218): it reads MODERN, FIRERED ORIGINAL, CUSTOM in that order. Moving onto MODERN
    /// or FIRERED ORIGINAL sets every rule to it; moving onto CUSTOM, or off either end, changes nothing (CUSTOM is only
    /// ever what the row shows). `dir` 0 (the A button) is `next_preset`.
    pub fn step_preset(self, dir: i32) -> Self {
        if dir == 0 {
            return self.next_preset();
        }
        let at = match self.preset() {
            Preset::Modern => 0,
            Preset::FireRed => 1,
            Preset::Custom => 2,
        };
        match (at + dir.signum()).clamp(0, 2) {
            0 => Self::modern(),
            1 => Self::firered(),
            _ => self,
        }
    }
}
/// fldeff_poison.c Task_FieldPoisonEffect (REVISION 0): what AdjustBgMosaic sets on each frame the task runs, from the
/// one FldEffPoison_Start gives. The state 0 adds 1 up to above 4, state 1 takes 1 down to 0, state 2 destroys the task
/// (it sets nothing): the mosaic register reads 1 2 3 4 5 4 3 2 1 0, a block of that value plus one pixels. None once the
/// task is gone.
pub fn field_poison_mosaic(frame: u32) -> Option<u8> {
    let (mut state, mut level) = (0u8, 0u8);
    for step in 0..=frame {
        match state {
            0 => {
                level += 1;
                if level > 4 {
                    state = 1;
                }
            }
            1 => {
                level -= 1;
                if level == 0 {
                    state = 2;
                }
            }
            _ => return None,
        }
        if step == frame {
            return Some(level);
        }
    }
    None
}
#[derive(Debug, Default, PartialEq, Eq)]
pub struct FieldPoison {
    pub poisoned: usize,
    pub fainted: Vec<usize>,
}
/// The player's and the rival's names when none was chosen (a save from before 0.10.0): FireRed's RED and
/// BLUE. Every shown line reads State::player_name / rival_name, never these words (the names' search test).
pub const DEFAULT_PLAYER_NAME: &str = "RED"; // name-source: FireRed's default player name
pub const DEFAULT_RIVAL_NAME: &str = "BLUE"; // name-source: FireRed's default rival name

/// A screen the player works in of his own, inside a script (the boxes, the item storage, a shop, the naming screen): what it
/// changes of his own things is his work, and an abandoned script does not undo it (`State::keep_players_work`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayersScreen {
    /// The boxes: the party and the boxes.
    Boxes,
    /// The item storage: the BAG and the PC's items.
    ItemStorage,
    /// A shop: the BAG and the money.
    Shop,
    /// The naming screen: the party's names.
    Naming,
}

/// How many items SELECT holds (D-565: FireRed's one, and three more).
pub const REGISTER_SLOTS: usize = 4;

impl State {
    /// `self` is the snapshot taken when a script began (what an abandoned script goes back to); `now` is the game as a screen
    /// of the player's own inside that script has just left it. The things that screen works on are taken into the snapshot,
    /// so going back to it can neither lose the player's work nor undo it twice; everything the script's own commands changed
    /// (flags, vars, people, items it gave or took) still goes back.
    pub fn keep_players_work(&mut self, now: &State, screen: PlayersScreen) {
        match screen {
            PlayersScreen::Boxes => {
                self.party = now.party.clone();
                self.storage = now.storage.clone();
            }
            PlayersScreen::ItemStorage => {
                self.bag = now.bag.clone();
                self.pc_items = now.pc_items.clone();
            }
            PlayersScreen::Shop => {
                self.bag = now.bag.clone();
                self.money = now.money;
            }
            PlayersScreen::Naming => self.party = now.party.clone(),
        }
    }
    /// The RUNNING SHOES are the player's (FLAG_SYS_B_DASH): FireRed's one mark, however they came (the aide's scene or the rules).
    pub fn has_running_shoes(&self) -> bool {
        self.events.flag_get(FLAG_SYS_B_DASH)
    }
    /// Gives the RUNNING SHOES as the rules do (Rules::shoes_from_start): FireRed's flag set, and the aide's scene done without playing:
    /// its scene variable at 2 and the aide hidden, so the three trigger cells of Pewter City never fire and FireRed's text is never
    /// changed. Run whenever the flag is set, so BROCK's win (which sets the variable to 1 and shows the aide) is settled at once;
    /// where FireRed's own scene ran, the variable is already 2 and nothing changes. True when the flag was set just now.
    pub fn give_running_shoes(&mut self) -> bool {
        let new = !self.has_running_shoes();
        self.events.flag_set(FLAG_SYS_B_DASH);
        self.settle_aide_scene();
        new
    }
    /// The rules' side of the RUNNING SHOES, the one rule every frame and every load asks (Session::follow_shoes): not FireRed original's, the
    /// shoes are given; FireRed original's own are only ever FireRed's (the aide sets the flag), and a flag set by either way settles the aide's
    /// scene. True when the shoes were given just now.
    pub fn follow_running_shoes(&mut self) -> bool {
        if self.rules().shoes_from_start() {
            return self.give_running_shoes();
        }
        self.settle_aide_scene();
        false
    }
    /// The Town Map (the key item) is the player's: FireRed's one mark of Daisy's gift, however it came (PalletTown_RivalsHouse_EventScript_GiveTownMap).
    pub fn has_town_map(&self, data: &Data) -> bool {
        data.ids.get("ITEM_TOWN_MAP").is_some_and(|id| self.bag.has(data, *id, 1))
    }
    /// Owner D-1056 (Modern): the player delivered OAK's PARCEL (FLAG_SYS_POKEDEX_GET: OAK's scene gives the POKeDEX with it, as FireRed's
    /// script order has it) and has no Town Map: Daisy's gift is owed on leaving Route 1.
    pub fn daisy_gift_due(&self, data: &Data) -> bool {
        self.rules().town_map_menu() && self.events.flag_get(FLAG_SYS_POKEDEX_GET) && !self.has_town_map(data)
    }
    /// Whether going from map `from` to map `to` is leaving Route 1 with Daisy's gift owed (the step that runs `DAISY_GIFT_SCRIPT`).
    pub fn daisy_gift_on_leaving(&self, data: &Data, from: &str, to: &str) -> bool {
        from == ROUTE_1 && to != ROUTE_1 && self.daisy_gift_due(data)
    }
    /// The player's own switch from Modern to FireRed original (D-557): before the aide's scene point (BROCK not yet beaten, FLAG_BADGE01_GET;
    /// the aide's trigger cells are not live before it) the shoes the rules gave are taken back, so FireRed's scene plays and gives them;
    /// after it they stay. Never run by a load. True when taken back.
    pub fn take_back_rules_shoes(&mut self) -> bool {
        if !self.has_running_shoes() || self.events.flag_get(0x820) {
            return false;
        }
        self.events.flag_clear(FLAG_SYS_B_DASH);
        true
    }
    /// With the flag set the aide has nothing to give (see give_running_shoes).
    pub fn settle_aide_scene(&mut self) {
        if self.has_running_shoes() && self.events.var_get(VAR_MAP_SCENE_PEWTER_CITY) == Ok(1) {
            let _ = self.events.var_set(VAR_MAP_SCENE_PEWTER_CITY, 2);
            self.events.flag_set(FLAG_HIDE_PEWTER_CITY_RUNNING_SHOES_GUY);
        }
    }
    /// CountItemsInPC (item.c 353).
    pub fn pc_count(&self) -> usize {
        self.pc_items.iter().filter(|s| s.holds()).count()
    }
    /// AddPCItem (item.c 385): onto the stack of the same item (up to 999), else the first empty slot.
    pub fn pc_add(&mut self, item: u16, count: u16) -> bool {
        if let Some(s) = self.pc_items.iter_mut().find(|s| s.item == item) {
            if u32::from(s.quantity) + u32::from(count) > 999 {
                return false;
            }
            s.quantity += count;
            return true;
        }
        let Some(s) = self.pc_items.iter_mut().find(|s| s.item == 0) else { return false };
        *s = Slot { item, quantity: count };
        true
    }
    /// CheckPCHasItem (item.c 453): some slot of the PC holds the item with at least `count` of it.
    pub fn pc_has(&self, item: u16, count: u16) -> bool {
        self.pc_items.iter().any(|s| s.item == item && s.quantity >= count)
    }
    /// RemovePCItem (item.c 416).
    pub fn pc_remove(&mut self, item: u16, count: u16) {
        if item == 0 {
            return;
        }
        if let Some(s) = self.pc_items.iter_mut().find(|s| s.item == item) {
            s.quantity = s.quantity.saturating_sub(count);
            if s.quantity == 0 {
                s.item = 0;
            }
        }
    }
    /// ItemPcCompaction (item.c 439): the filled slots first, in their order.
    pub fn pc_compact(&mut self) {
        let (mut full, empty): (Vec<Slot>, Vec<Slot>) = self.pc_items.drain(..).partition(Slot::holds);
        full.extend(empty);
        self.pc_items = full;
    }
    /// A map has been loaded (a warp, a door, a crossing from one area to the next) or a save has: FireRed's
    /// ClearTempFieldEventData (overworld.c 762 and 797), so a temporary flag lives one map visit as the scripts expect.
    pub fn map_loaded(&mut self) {
        self.events.clear_temp();
        // MapResetTrainerRematches (overworld.c 765 and 800): any map load ends an offer of the VS SEEKER.
        crate::vs_seeker::map_loaded(self);
    }
    /// event_data.c:EnableNationalPokedex/IsNationalPokedexEnabled keeps three
    /// redundant markers and requires all of them when reading the state.
    pub fn enable_national_pokedex(&mut self) -> Result<(), String> {
        self.pokedex.national_enabled = true;
        self.events.var_set(0x404e, 0x6258)?;
        self.events.flag_set(0x840);
        Ok(())
    }
    /// What an evolution reads now: the National POKéDEX, and the hour of TD-12/TD-13 (`daynight::rules_hour`: ALWAYS DAY under Modern
    /// follows the PC's clock, so a look setting never closes the Pokédex). `pc` is the PC's time of day in seconds.
    pub fn evo_world(&self, pc: u32) -> EvoWorld {
        let rules = self.rules();
        let (mode, modern) = (rules.day_night(), rules.preset() != Preset::FireRed);
        let none = mode == crate::daynight::DayNight::AlwaysDay && !modern;
        EvoWorld { national: self.national_pokedex_enabled(), hour: (!none).then(|| crate::daynight::rules_hour(mode, modern, self.day_time, pc)) }
    }
    /// The kind the Pokémon in a party slot evolves into now (after a level), by every rule above: the one question the evolution scene asks.
    pub fn evolves_into(&self, data: &Data, mon: &Pokemon, pc: u32) -> Option<u16> {
        data.evolution_target_in(mon, self.evo_world(pc))
    }
    /// AL-4a, AL-4b: the MYSTICTICKET and the AURORATICKET come into the Bag with the Hall of Fame, under both presets (FireRed gave them by
    /// MYSTERY GIFT, which the game has not). Each only if the Bag has none; a full pocket gives nothing and it is tried again at the next
    /// Hall of Fame. Returns how many were given.
    pub fn give_event_tickets(&mut self, data: &Data) -> u16 {
        let mut given = 0;
        // BUG-96db4d66: with each ticket come its ship's flag and its received flag, as FireRed's own gift sets them (post_battle_event_funcs.c 55-63);
        // without FLAG_ENABLE_SHIP_NAVEL_ROCK and _BIRTH_ISLAND Vermilion's sailor never offered the two islands. constants/flags.h: FLAG_ENABLE_SHIP_NAVEL_ROCK
        // (SYS_FLAGS 0x800 + 0x4A) and FLAG_RECEIVED_MYSTIC_TICKET 0x2A8; _BIRTH_ISLAND (+0x4B) and FLAG_RECEIVED_AURORA_TICKET 0x2A7.
        for (name, ship, received) in [("ITEM_MYSTIC_TICKET", 0x84A, 0x2A8), ("ITEM_AURORA_TICKET", 0x84B, 0x2A7)] {
            let Some(item) = data.ids.get(name).copied() else { continue };
            if !self.bag.has(data, item, 1) && self.bag.add(data, &mut self.events, item, 1) {
                self.events.flag_set(ship);
                self.events.flag_set(received);
                given += 1;
            }
        }
        given
    }
    /// A Bag that already holds a ticket has its ship's flag and received flag: a save made from v0.17.0 to v0.20.6 was given the ticket (the Hall of
    /// Fame) with no flag at all, and `give_event_tickets` sets them only when it ADDS the ticket. Run when a save is loaded; a ticket not held changes nothing.
    pub fn repair_event_ticket_flags(&mut self, data: &Data) {
        for (name, ship, received) in [("ITEM_MYSTIC_TICKET", 0x84A, 0x2A8), ("ITEM_AURORA_TICKET", 0x84B, 0x2A7)] {
            if data.ids.get(name).is_some_and(|item| self.bag.has(data, *item, 1)) {
                self.events.flag_set(ship);
                self.events.flag_set(received);
            }
        }
    }
    /// BUG-96db4d66: FLAG_ENABLE_SHIP_NAVEL_ROCK and _BIRTH_ISLAND with FLAG_RECEIVED_MYSTIC_TICKET and _AURORA_TICKET, as FireRed's own gift sets them
    /// (post_battle_event_funcs.c 55-63): Vermilion's sailor offers the two islands only with the ship's flag and the ticket.
    pub fn set_event_ticket_flags(&mut self) {
        // constants/flags.h: FLAG_ENABLE_SHIP_NAVEL_ROCK (SYS_FLAGS 0x800 + 0x4A), _BIRTH_ISLAND (+0x4B), FLAG_RECEIVED_AURORA_TICKET 0x2A7, _MYSTIC_TICKET 0x2A8.
        for flag in [0x84A, 0x84B, 0x2A7, 0x2A8] {
            self.events.flag_set(flag);
        }
    }
    pub fn national_pokedex_enabled(&self) -> bool {
        self.pokedex.national_enabled
            && self.events.var_get(0x404e) == Ok(0x6258)
            && self.events.flag_get(0x840)
    }
    /// money.c: cap includes the original unsigned-overflow check.
    /// Cmd_pickup (battle_script_commands.c 9261-9287), at the end of a battle the player won
    /// (BattleScript_PayDayMoneyAndPickUpItems): each party Pokemon whose ability is PICKUP, holding nothing, finds an
    /// item one time in ten (Random() % 10, drawn only for those), by Random() % 100 in sPickupItems (772-790). The
    /// ability is the species' second when the ability number is not 0, else its first (MEOWTH's second is none). No line.
    pub fn pickup(&mut self, data: &Data) {
        const ITEMS: [(&str, u32); 16] = [
            ("ITEM_ORAN_BERRY", 15), ("ITEM_CHERI_BERRY", 25), ("ITEM_CHESTO_BERRY", 35), ("ITEM_PECHA_BERRY", 45),
            ("ITEM_RAWST_BERRY", 55), ("ITEM_ASPEAR_BERRY", 65), ("ITEM_PERSIM_BERRY", 75), ("ITEM_TM10", 80),
            ("ITEM_PP_UP", 85), ("ITEM_RARE_CANDY", 90), ("ITEM_NUGGET", 95), ("ITEM_SPELON_BERRY", 96),
            ("ITEM_PAMTRE_BERRY", 97), ("ITEM_WATMEL_BERRY", 98), ("ITEM_DURIN_BERRY", 99), ("ITEM_BELUE_BERRY", 1),
        ];
        for i in 0..self.party.len() {
            let (species, held, num) = (self.party[i].species, self.party[i].held_item, self.party[i].ability_num);
            let abilities = data.kind_row(species, self.party[i].form).map_or([0, 0], |s| s.abilities);
            let ability = if num != 0 { abilities[1] } else { abilities[0] };
            if ability != 53 || species == 0 || held != 0 || self.rng.next16() % 10 != 0 {
                continue;
            }
            let random = u32::from(self.rng.next16() % 100);
            let j = ITEMS.iter().take(15).position(|(_, chance)| *chance > random).unwrap_or(15);
            if let Some(&item) = data.ids.get(ITEMS[j].0) {
                self.party[i].held_item = item;
            }
        }
    }
    pub fn add_money(&mut self, amount: u32) {
        let sum = self.money.wrapping_add(amount);
        self.money = if sum > 999999 || sum < self.money {
            999999
        } else {
            sum
        };
    }
    pub fn remove_money(&mut self, amount: u32) {
        self.money = self.money.saturating_sub(amount);
    }
    /// AddCoins (coins.c 21-37): FALSE, and nothing added, when the case already holds MAX_COINS; else the amount is added
    /// and the total stops at MAX_COINS. The sum is a 16 bit one as FireRed's `coins += toAdd` is (its overflow check compares
    /// ints, so it never sees a wrap): no script adds enough for it to matter.
    pub fn add_coins(&mut self, amount: u16) -> bool {
        if self.coins >= MAX_COINS {
            return false;
        }
        self.coins = self.coins.wrapping_add(amount).min(MAX_COINS);
        true
    }
    /// Script_HasEnoughBerryPowder (berry_powder.c 40-46): whether the POWDER held is at least `cost` (the script's VAR_0x8004).
    pub fn has_berry_powder(&self, cost: u32) -> bool {
        self.berry_powder >= cost
    }
    /// Script_TakeBerryPowder (berry_powder.c 77-88): FALSE and nothing taken when the POWDER held is less than `cost`.
    pub fn take_berry_powder(&mut self, cost: u32) -> bool {
        if !self.has_berry_powder(cost) {
            return false;
        }
        self.berry_powder -= cost;
        true
    }
    /// GiveBerryPowder (berry_powder.c 48-62): FALSE, the total stopping at MAX_BERRY_POWDER, when it would pass it.
    pub fn give_berry_powder(&mut self, amount: u32) -> bool {
        let total = self.berry_powder.saturating_add(amount);
        self.berry_powder = total.min(MAX_BERRY_POWDER);
        total <= MAX_BERRY_POWDER
    }
    /// RemoveCoins (coins.c 39-47): TRUE and the coins taken when the case holds at least that many; else FALSE and no change.
    pub fn remove_coins(&mut self, amount: u16) -> bool {
        if self.coins >= amount {
            self.coins -= amount;
            true
        } else {
            false
        }
    }
    /// field_specials.c RunMassageCooldownStepCounter, run on every step the player takes (field_control_avatar.c
    /// :220): Daisy's grooming cooldown (VAR_MASSAGE_COOLDOWN_STEP_COUNTER, 0x4025) counts up to 500.
    pub fn massage_step(&mut self) -> Result<(), String> {
        let count = self.events.var_get(0x4025)?;
        if count < 500 {
            self.events.var_set(0x4025, count + 1)?;
        }
        Ok(())
    }
    /// field_control_avatar.c UpdateHappinessStepCounter (676-701), run on every step: VAR_HAPPINESS_STEP_COUNTER (0x4021) counts to 128; on
    /// the 128th step each Pokemon of the team has an even chance (`Random() & 1` clear) of FRIENDSHIP_EVENT_WALKING.
    pub fn happiness_step(&mut self, data: &Data) -> Result<(), String> {
        let counter = (self.events.var_get(0x4021)? + 1) % 128;
        self.events.var_set(0x4021, counter)?;
        if counter != 0 {
            return Ok(());
        }
        for i in 0..self.party.len() {
            if self.rng.next16() & 1 == 0 {
                self.party[i].adjust_friendship(data, FriendshipEvent::Walking);
            }
        }
        Ok(())
    }
    /// POISON IN THE FIELD (BL-3217): whether a step the player walks is counted for field poison at all: only under the rule (FireRed original), and never
    /// on a forced-movement tile (the field asks this before `field_poison_step`).
    pub fn field_poison_on(&self, forced: bool) -> bool {
        self.rules().poison_in_field() && !forced
    }
    /// field_control_avatar.c:UpdatePoisonStepCounter and
    /// field_poison.c:DoPoisonFieldEffect/FaintFromFieldPoison. The caller
    /// supplies the map-type exclusion because map headers remain importer-owned.
    pub fn field_poison_step(&mut self, data: &Data, secret_base: bool) -> Result<FieldPoison, String> {
        if secret_base {
            return Ok(FieldPoison::default());
        }
        let counter = (self.events.var_get(0x4022)? + 1) % 5;
        self.events.var_set(0x4022, counter)?;
        if counter != 0 {
            return Ok(FieldPoison::default());
        }
        let mut result = FieldPoison::default();
        for (index, mon) in self.party.iter_mut().enumerate() {
            // GetAilmentFromStatus checks regular and toxic poison first.
            if mon.status & ((1 << 3) | (1 << 7)) == 0 {
                continue;
            }
            mon.hp = mon.hp.saturating_sub(1);
            result.poisoned += 1;
            if mon.hp == 0 {
                // FRIENDSHIP_EVENT_FAINT_OUTSIDE_BATTLE ({-5, -5, -10}): the one rule.
                mon.adjust_friendship(data, FriendshipEvent::FaintOutsideBattle);
                mon.status = 0;
                result.fainted.push(index);
            }
        }
        Ok(result)
    }
    /// overworld.c:ComputeWhiteOutMoneyLoss.
    pub fn whiteout_money_loss(&self) -> u32 {
        const MULTIPLIERS: [u32; 9] = [2, 4, 6, 9, 12, 16, 20, 25, 30];
        // constants/flags.h: FLAG_BADGE01_GET through FLAG_BADGE08_GET.
        let badges = (0x820..=0x827)
            .filter(|&flag| self.events.flag_get(flag))
            .count();
        let top_level = self.party.iter().map(|mon| mon.level).max().unwrap_or(0);
        (u32::from(top_level) * 4 * MULTIPLIERS[badges]).min(self.money)
    }
    /// overworld.c:DoWhiteOut regular party/money path. The host performs the
    /// source heal-location warp after confirming that map is imported.
    pub fn whiteout(&mut self, data: &Data) -> Result<u32, String> {
        // DoWhiteOut first runs EventScript_ResetEliteFourEnd (BUG-5a83dd2c): a player who loses in the League fights all four again.
        self.reset_elite_four();
        let loss = self.whiteout_money_loss();
        self.remove_money(loss);
        self.heal_party(data)?;
        self.reset_state_after_whiting_out();
        Ok(loss)
    }
    /// data/scripts/hall_of_fame.inc EventScript_ResetEliteFour: the Elite Four's and the Champion's defeated flags and the Champion's
    /// trainer flags (TRAINER_CHAMPION_FIRST_* 438-440, _REMATCH_* 739-741; a trainer's flag is 0x500 + its id) are cleared and the
    /// League's scene is back to its start.
    pub fn reset_elite_four(&mut self) {
        // constants/flags.h: FLAG_DEFEATED_LORELEI, _BRUNO, _AGATHA, _LANCE, _CHAMP.
        for flag in 0x4B8..=0x4BC {
            self.events.flag_clear(flag);
        }
        for trainer in (438..=440u16).chain(739..=741) {
            self.events.flag_clear(0x500 + trainer);
        }
        // constants/vars.h: VAR_MAP_SCENE_POKEMON_LEAGUE.
        let _ = self.events.var_set(0x4068, 0);
    }
    /// overworld.c Overworld_ResetStateAfterWhitingOut (the avatar's state is the host's): off the cycling road, the cruise, the Safari
    /// Zone, the used STRENGTH, the light FLASH made, and the quest log's departure; the Route 16 and Safari entrance scenes and
    /// the quest log's entrance back to their start.
    pub fn reset_state_after_whiting_out(&mut self) {
        // constants/flags.h (SYS_FLAGS 0x800): FLAG_SYS_ON_CYCLING_ROAD +0x30, _CRUISE_MODE +0x2, _SAFARI_MODE +0x0, _USE_STRENGTH +0x5, _QL_DEPARTED +0x8.
        for flag in [0x830, 0x802, 0x800, 0x805, 0x808] {
            self.events.flag_clear(flag);
        }
        // constants/vars.h: VAR_MAP_SCENE_ROUTE16, VAR_MAP_SCENE_FUCHSIA_CITY_SAFARI_ZONE_ENTRANCE, VAR_QL_ENTRANCE.
        for var in [0x405E, 0x406E, 0x404D] {
            let _ = self.events.var_set(var, 0);
        }
        crate::flash::reset(self);
    }
    /// script_pokemon_util.c HealPlayerParty and CalculatePPWithBonus.
    pub fn heal_party(&mut self, data: &Data) -> Result<(), String> {
        for mon in &mut self.party {
            // An egg is not healed into a fighter (BR-2).
            if !mon.is_egg {
                mon.hp = mon.stats[0];
            }
            mon.status = 0;
            for i in 0..4 {
                let pp = u16::from(
                    data.moves
                        .get(&mon.moves[i])
                        .ok_or("Unsupported move for healing")?
                        .pp,
                );
                let ups = u16::from((mon.pp_bonuses >> (2 * i)) & 3);
                mon.pp[i] = (pp + pp * 20 * ups / 100) as u8;
            }
        }
        Ok(())
    }
    /// MP-1: each move set of the team and the boxes, with its PP UPs and its PP now.
    fn each_move_set(&mut self, mut f: impl FnMut(&[u16; 4], u8, &mut [u8; 4])) {
        for p in &mut self.party {
            f(&p.moves, p.pp_bonuses, &mut p.pp);
        }
        for b in self.storage.boxes.iter_mut().flatten().flatten() {
            f(&b.moves, b.pp_bonuses, &mut b.pp);
        }
    }
    /// MP-1: the PP each Pokemon has spent on each move, by `data`'s maxima (team first, then the boxes in order).
    pub fn pp_spent(&mut self, data: &Data) -> Vec<[u8; 4]> {
        let mut spent = Vec::new();
        self.each_move_set(|moves, bonuses, pp| spent.push(std::array::from_fn(|i| data.max_pp(moves[i], bonuses, i).saturating_sub(pp[i]))));
        spent
    }
    /// MP-1: the rules' base PP changed (MODERN BATTLES on or off, or a save whose PP were counted under the other rule
    /// set): each Pokemon keeps the PP it had spent, as FireRed's PP UP keeps them when a move's maximum changes
    /// (pokemon.c 4204-4214, PP now raised by the maximum's rise). Its PP now is `data`'s maximum less `spent`, never
    /// below 0, and so never above the maximum in force; switching back gives back at least what it had.
    pub fn keep_pp_spent(&mut self, data: &Data, spent: &[[u8; 4]]) {
        let mut each = spent.iter();
        self.each_move_set(|moves, bonuses, pp| {
            let Some(spent) = each.next() else { return };
            for i in 0..4 {
                if moves[i] != 0 {
                    pp[i] = data.max_pp(moves[i], bonuses, i).saturating_sub(spent[i]);
                }
            }
        });
    }
    /// Partial NewGameInitData foundation: story initialization deferred to VM.
    pub fn new(data: &Data, seed: u32, generated_trainer_id_low: u16) -> Self {
        let mut rng = Rng {
            state: seed,
            calls: 0,
        };
        let trainer_id = (u32::from(rng.next16()) << 16) | u32::from(generated_trainer_id_low);
        Self {
            version: 1,
            revision: data.revision.clone(),
            rng,
            trainer_id,
            money: 3000,
            party: Vec::new(),
            storage: PokemonStorage::default(),
            pokedex: Pokedex::default(),
            bag: Bag::default(),
            events: Events::default(),
            map: "PalletTown_PlayersHouse_2F".into(),
            position: [6, 6],
            play_seconds: 0,
            day_time: crate::daynight::NEW_GAME_AT,
            moves_caught_up: true,
            respawn: default_respawn(),
            escape_warp: None,
            dynamic_warp: None,
            met_here: Default::default(),
            stood_on: Default::default(),
            hall_of_fame: Vec::new(),
            weather: None,
            weather_next: None,
            weather_map: String::new(),
            rules: Some(Rules::modern()),
            last_repel: 0,
            play: None,
            player_name: None,
            rival_name: None,
            girl: false,
            pp_modern: data.modern_numbers,
            stats_modern: Some(data.modern_numbers),
            selected_ball: default_poke_ball(),
            pc_items: starting_pc_items(),
            saved_music: 0,
            registered_item: 0,
            registered_more: Vec::new(),
            coins: 0,
            berry_powder: 0,
            easy_chat_profile: Vec::new(),
            easy_chat_questionnaire: Vec::new(),
            mails: Vec::new(),
            safari_balls: 0,
            safari_steps: 0,
            vs_seeker: Default::default(),
            route5_day_care: None,
            day_care: DayCare::default(),
            hatched_eggs: 0,
            entered_hof: 0,
            champion_save_warp: false,
            // NewGameInitData: ResetFameChecker.
            fame_checker: Some(crate::fame_checker::FameChecker::new()),
            tower: crate::trainer_tower::Tower::default(),
            pc_box_to_send_mon: 0,
            roamers: Default::default(),
            lati: Default::default(),
            masters: Default::default(),
            duel_team: None,
            quest_log: Default::default(),
            quest_warped: false,
            quest_events: Vec::new(),
        }
    }
    /// IsOtherTrainer for one of the player's Pokemon: its original trainer's number or name is not the save's.
    pub fn is_other_trainer(&self, mon: &Pokemon) -> bool {
        mon.is_other_trainer(self.trainer_id, self.player_name())
    }
    /// EnterHallOfFame (hall_of_fame.c): the team (the first six) is recorded with the time played; the oldest of 50 goes.
    /// GAME_STAT_ENTERED_HOF: the stat, or the records a save from before it holds.
    pub fn hall_of_fame_entries(&self) -> u32 {
        self.entered_hof.max(self.hall_of_fame.len() as u32)
    }
    pub fn enter_hall_of_fame(&mut self) {
        self.entered_hof = self.hall_of_fame_entries().saturating_add(1);
        self.hall_of_fame.push(HofRecord { play_seconds: self.play_seconds, team: self.party.iter().take(6).cloned().collect() });
        if self.hall_of_fame.len() > HOF_RECORDS {
            self.hall_of_fame.remove(0);
        }
    }
    /// The player's name for every line that says it ({PLAYER}, {B_PLAYER_NAME}); RED when none was chosen.
    pub fn player_name(&self) -> &str {
        self.player_name.as_deref().unwrap_or(DEFAULT_PLAYER_NAME)
    }
    /// What `checkplayergender` puts in VAR_RESULT: MALE 0, FEMALE 1.
    pub fn gender_answer(&self) -> u16 {
        u16::from(self.girl)
    }
    /// The rival's name ({RIVAL}); BLUE when none was chosen.
    pub fn rival_name(&self) -> &str {
        self.rival_name.as_deref().unwrap_or(DEFAULT_RIVAL_NAME)
    }
    /// CapeBrinkGetMoveToTeachLeadPokemon (field_specials.c 2219-2268): (the tutor number, the party slot, how many moves it knows) of the Pokemon the
    /// tutor offers his move to, or None. FireRed original looks at the lead only; Modern at the first Pokemon of the party that qualifies (the player
    /// then picks in the party menu). Either way: a final of the move's line, friendship exactly 255, and the move's flag not yet set.
    pub fn cape_brink_offer(&self, data: &Data) -> Option<(usize, usize, usize)> {
        let finals = self.rules().ultimate_finals();
        let candidates = if finals { self.party.len() } else { self.party.len().min(1) };
        (0..candidates).find_map(|slot| {
            let mon = &self.party[slot];
            let tutor = data.cape_brink_tutor_of(mon.species, finals)?;
            (mon.friendship == 255 && !self.script_flag(cape_brink_flag(tutor)))
                .then(|| (tutor, slot, mon.moves.iter().filter(|m| **m != 0).count()))
        })
    }
    /// HasLearnedAllMovesFromCapeBrinkTutor (field_specials.c 2269-2290): the move of tutor number `tutor` is taught, its flag is set, and the answer is
    /// whether all three are.
    pub fn cape_brink_taught(&mut self, tutor: usize) -> bool {
        self.events.flag_set(cape_brink_flag(tutor));
        [MOVETUTOR_FRENZY_PLANT, MOVETUTOR_BLAST_BURN, MOVETUTOR_HYDRO_CANNON].iter().all(|t| self.events.flag_get(cape_brink_flag(*t)) && !self.rules().tutors_again())
    }
    /// A flag as the scripts read it: a move tutor's done flag (FLAG_TUTOR_*, flags.h 0x2C0-0x2CE and the Cape Brink three and the one that ends him) reads as
    /// unset where `tutors_again`, so the tutor teaches again; no other flag is touched, and the flag itself is still set as FireRed sets it.
    pub fn script_flag(&self, id: u16) -> bool {
        self.events.flag_get(id) && !(is_tutor_flag(id) && self.rules().tutors_again())
    }
    /// The rules this game is played by (Modern when the save has none yet).
    pub fn rules(&self) -> Rules {
        self.rules.unwrap_or_else(Rules::modern)
    }
    /// NO BAG LIMIT: the bag takes the rule's value (called every frame by the session, and after a rule changes in a test).
    /// The items on SELECT, in the order they were registered (D-565): the one rule every place that reads the registered items asks.
    pub fn registered(&self) -> Vec<u16> {
        std::iter::once(self.registered_item).chain(self.registered_more.iter().copied()).filter(|id| *id != 0).collect()
    }
    /// REGISTER and DESELECT (item_menu.c Task_ItemMenuAction_ToggleSelect, for up to `REGISTER_SLOTS`): an item on SELECT comes off it, any other goes
    /// on it. False when SELECT is full and the item is not on it (nothing changes).
    pub fn toggle_registered(&mut self, id: u16) -> bool {
        let mut now = self.registered();
        if let Some(at) = now.iter().position(|x| *x == id) {
            now.remove(at);
        } else if now.len() < REGISTER_SLOTS {
            now.push(id);
        } else {
            return false;
        }
        self.set_registered(&now);
        true
    }
    /// Takes an item off SELECT (it is no longer in the bag).
    pub fn drop_registered(&mut self, id: u16) {
        let now: Vec<u16> = self.registered().into_iter().filter(|x| *x != id).collect();
        self.set_registered(&now);
    }
    fn set_registered(&mut self, list: &[u16]) {
        self.registered_item = list.first().copied().unwrap_or(0);
        self.registered_more = list.iter().skip(1).copied().collect();
    }
    pub fn follow_bag_rule(&mut self) {
        self.bag.unlimited = self.rules().bag_unlimited();
    }
    /// A wild kind met in battle on this map (once per kind).
    pub fn meet_here(&mut self, map: &str, species: u16) {
        let kinds = self.met_here.entry(map.to_string()).or_default();
        if !kinds.contains(&species) {
            kinds.push(species);
        }
    }
    pub fn met_here(&self, map: &str, species: u16) -> bool {
        self.met_here.get(map).is_some_and(|k| k.contains(&species))
    }
    /// Into a box: FireRed's deposit restores PP and drops HP and status (they come back full on withdraw);
    /// with `keep` (N-4) HP, status and PP stay as they were. Returns the box slot used.
    fn boxed(&self, data: &Data, mut mon: Pokemon, keep: bool) -> Result<BoxPokemon, String> {
        if !keep {
            mon.restore_pp(data)?;
        }
        let (hp, status) = (mon.hp, mon.status);
        let mut b = BoxPokemon::from(mon);
        b.kept = keep.then_some((hp, status));
        Ok(b)
    }
    /// Whether the party still has one that can fight once `leaving` is out and `joining` (its HP) is in.
    fn fighter_left(&self, leaving: usize, joining: Option<u16>) -> bool {
        joining.is_some_and(|hp| hp > 0) || self.party.iter().enumerate().any(|(i, m)| i != leaving && m.hp > 0)
    }
    /// DEPOSIT (BL-3011): the party slot's Pokémon into the first free slot of `box_id`.
    pub fn deposit(&mut self, data: &Data, slot: usize, box_id: usize, keep: bool) -> Result<Result<usize, BoxRefusal>, String> {
        if slot >= self.party.len() {
            return Ok(Err(BoxRefusal::Empty));
        }
        if !self.fighter_left(slot, None) {
            return Ok(Err(BoxRefusal::LastFighter));
        }
        if crate::held_items::is_mail(data, self.party[slot].held_item) {
            return Ok(Err(BoxRefusal::MailStore));
        }
        let Some(free) = self.storage.boxes.get(box_id).and_then(|b| b.iter().position(Option::is_none)) else {
            return Ok(Err(BoxRefusal::BoxFull));
        };
        // All or nothing: the boxed copy is made first, the party loses the Pokemon only once it cannot fail.
        let boxed = self.boxed(data, self.party[slot].clone(), keep)?;
        self.party.remove(slot);
        self.storage.boxes[box_id][free] = Some(boxed);
        Ok(Ok(free))
    }
    /// WITHDRAW: the box slot's Pokémon to the end of the party.
    pub fn withdraw(&mut self, data: &Data, box_id: usize, index: usize, keep: bool) -> Result<Result<usize, BoxRefusal>, String> {
        let _ = keep; // A boxed Pokémon carries whether its condition was kept.
        if self.storage.boxes.get(box_id).and_then(|b| b.get(index)).is_none_or(Option::is_none) {
            return Ok(Err(BoxRefusal::Empty));
        }
        if self.party.len() >= 6 {
            return Ok(Err(BoxRefusal::PartyFull));
        }
        // All or nothing: converted before it leaves the box, so a failure leaves it where it was.
        let mon = self.storage.boxes[box_id][index].clone().expect("checked").into_pokemon(data)?;
        self.storage.boxes[box_id][index] = None;
        self.party.push(mon);
        // A box has no mail slot: a Pokémon that comes out holding a MAIL gets one (mail::settle).
        crate::mail::settle(data, self);
        Ok(Ok(self.party.len() - 1))
    }
    /// What RELEASE checks before it asks (pokemon_storage_system_tasks.c, Task_PokeStorageMain MENU_TEXT_RELEASE): the last Pokémon that can
    /// fight stays (party only), an EGG cannot be released, nor a Pokémon holding MAIL. `None` when the question may be asked.
    pub fn release_refusal(&self, data: &Data, at: ReleaseAt) -> Option<BoxRefusal> {
        let (egg, held) = match at {
            ReleaseAt::Party(slot) => {
                let Some(m) = self.party.get(slot) else { return Some(BoxRefusal::Empty) };
                if !self.fighter_left(slot, None) {
                    return Some(BoxRefusal::LastFighter);
                }
                (m.is_egg, m.held_item)
            }
            ReleaseAt::Box(b, i) => {
                let Some(Some(m)) = self.storage.boxes.get(b).and_then(|bx| bx.get(i)) else { return Some(BoxRefusal::Empty) };
                (m.is_egg, m.held_item)
            }
        };
        if egg {
            return Some(BoxRefusal::Egg);
        }
        if held != 0 && crate::held_items::is_mail(data, held) {
            return Some(BoxRefusal::Mail);
        }
        None
    }
    /// RunCanReleaseMon (pokemon_storage_system_data.c 784): a Pokémon that knows SURF or DIVE may go only when another Pokémon, in the party
    /// or in any box, knows each of them it knows; else FireRed lets it go and gives it back ("Surprise!").
    fn hm_user_left(&self, data: &Data, at: ReleaseAt) -> bool {
        let (surf, dive) = (data.ids.get("MOVE_SURF").copied().unwrap_or(u16::MAX), data.ids.get("MOVE_DIVE").copied().unwrap_or(u16::MAX));
        let knows = |moves: &[u16; 4], id: u16| moves.contains(&id);
        let own = match at {
            ReleaseAt::Party(slot) => self.party.get(slot).map(|m| m.moves),
            ReleaseAt::Box(b, i) => self.storage.boxes.get(b).and_then(|bx| bx.get(i)).and_then(|m| m.as_ref().map(|m| m.moves)),
        };
        let Some(own) = own else { return true };
        let (mut surf_only, mut dive_only) = (knows(&own, surf), knows(&own, dive));
        if !(surf_only || dive_only) {
            return true;
        }
        for (i, m) in self.party.iter().enumerate() {
            if at != ReleaseAt::Party(i) {
                surf_only &= !knows(&m.moves, surf);
                dive_only &= !knows(&m.moves, dive);
            }
        }
        for (b, bx) in self.storage.boxes.iter().enumerate() {
            for (i, m) in bx.iter().enumerate() {
                if let Some(m) = m.as_ref().filter(|_| at != ReleaseAt::Box(b, i)) {
                    surf_only &= !knows(&m.moves, surf);
                    dive_only &= !knows(&m.moves, dive);
                }
            }
        }
        !(surf_only || dive_only)
    }
    /// RELEASE (FireRed's box menu): gone for good unless one of `release_refusal`'s or RunCanReleaseMon's checks says no.
    pub fn release(&mut self, data: &Data, at: ReleaseAt) -> Result<(), BoxRefusal> {
        if let Some(r) = self.release_refusal(data, at) {
            return Err(r);
        }
        if !self.hm_user_left(data, at) {
            return Err(BoxRefusal::HmUser);
        }
        match at {
            ReleaseAt::Party(slot) => {
                self.party.remove(slot);
            }
            ReleaseAt::Box(b, i) => self.storage.boxes[b][i] = None,
        }
        Ok(())
    }
    /// MOVE between a party slot and a box slot: a swap, or a plain deposit into an empty box slot.
    pub fn swap_party_box(&mut self, data: &Data, slot: usize, box_id: usize, index: usize, keep: bool) -> Result<Result<(), BoxRefusal>, String> {
        if slot >= self.party.len() || self.storage.boxes.get(box_id).and_then(|b| b.get(index)).is_none() {
            return Ok(Err(BoxRefusal::Empty));
        }
        let incoming = match self.storage.boxes[box_id][index].clone() {
            Some(b) => Some(b.into_pokemon(data)?),
            None => None,
        };
        if !self.fighter_left(slot, incoming.as_ref().map(|m| m.hp)) {
            return Ok(Err(BoxRefusal::LastFighter));
        }
        if crate::held_items::is_mail(data, self.party[slot].held_item) {
            return Ok(Err(BoxRefusal::MailStore));
        }
        // All or nothing: the boxed copy is made before anything moves.
        let boxed = self.boxed(data, self.party[slot].clone(), keep)?;
        match incoming {
            Some(m) => self.party[slot] = m,
            None => {
                self.party.remove(slot);
            }
        }
        self.storage.boxes[box_id][index] = Some(boxed);
        crate::mail::settle(data, self);
        Ok(Ok(()))
    }
    /// MOVE inside the boxes: a swap of two places, or a plain move into an empty one. The same place is
    /// a no-op (it used to empty the place: the Pokemon was taken out, put back and then overwritten).
    pub fn swap_box_slots(&mut self, from: (usize, usize), to: (usize, usize)) -> Result<(), BoxRefusal> {
        let valid = |(b, i): (usize, usize)| self.storage.boxes.get(b).is_some_and(|b| i < b.len());
        if !valid(from) || !valid(to) {
            return Err(BoxRefusal::Empty);
        }
        if from == to {
            return Ok(());
        }
        let a = self.storage.boxes[from.0][from.1].take();
        let b = std::mem::replace(&mut self.storage.boxes[to.0][to.1], a);
        self.storage.boxes[from.0][from.1] = b;
        Ok(())
    }
    pub fn add_party(&mut self, mon: Pokemon) -> Result<(), String> {
        if self.party.len() >= 6 {
            return Err("Party full; PC transfer not ported".into());
        }
        self.party.push(mon);
        Ok(())
    }
    /// pokemon.c:GiveMonToPlayer/SendMonToPC regular path. SendMonToPC first keeps the box last sent to
    /// (SetPCBoxToSendMon, field_specials.c 1975: GetPCBoxToSendMon answers it).
    pub fn give_mon(&mut self, data: &Data, mut mon: Pokemon) -> Result<GiveMonResult, String> {
        mon.ot_id = self.trainer_id;
        if mon.ot_name.is_none() {
            mon.ot_female = self.girl;
        }
        // Anything that can fail comes before the Pokemon changes hands.
        mon.clone().restore_pp(data)?;
        if self.party.len() < 6 {
            self.party.push(mon);
            return Ok(GiveMonResult::Party);
        }
        let previous_box = self.events.var_get(VAR_PC_BOX_TO_SEND_MON)? as usize;
        self.pc_box_to_send_mon = previous_box as u8;
        let start = usize::from(self.storage.current_box);
        for offset in 0..TOTAL_BOXES_COUNT {
            let box_id = (start + offset) % TOTAL_BOXES_COUNT;
            if let Some(box_position) = self.storage.boxes[box_id].iter().position(Option::is_none)
            {
                mon.restore_pp(data)?;
                self.storage.boxes[box_id][box_position] = Some(mon.into());
                self.events.var_set(0x8010, box_id as u16)?;
                self.events.var_set(0x8011, box_position as u16)?;
                if previous_box != box_id {
                    self.events.flag_clear(FLAG_SHOWN_BOX_WAS_FULL_MESSAGE);
                }
                self.events.var_set(VAR_PC_BOX_TO_SEND_MON, box_id as u16)?;
                return Ok(GiveMonResult::Pc {
                    box_id: box_id as u8,
                    box_position: box_position as u8,
                });
            }
        }
        Ok(GiveMonResult::Full)
    }
    /// FireRed's words for a Pokemon `give_mon` sent to a PC box (Cmd_givecaughtmon, battle_script_commands.c 9617-9638, and the naming
    /// screen's DisplaySentToPCMessage): "{name} was transferred to Someone's PC." (BILL'S PC once Bill is met: FLAG_SYS_NOT_SOMEONES_PC,
    /// 0x834) and "It was placed in BOX "{box}."", or, when it went to another box than the one open and this box's message has not been
    /// shown yet (ShouldShowBoxWasFullMessage: FLAG_SHOWN_BOX_WAS_FULL_MESSAGE, set here, once per destination box), "BOX "{old}" on Someone's
    /// PC was full." and where it went. `strings` is FireRed's battle string table. One page a `\p`.
    pub fn sent_to_pc_pages(&mut self, box_id: u8, name: &str, strings: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
        let show_full = !self.events.flag_get(FLAG_SHOWN_BOX_WAS_FULL_MESSAGE) && self.storage.current_box != box_id;
        if show_full {
            self.events.flag_set(FLAG_SHOWN_BOX_WAS_FULL_MESSAGE);
        }
        let bill = self.events.flag_get(FLAG_SYS_NOT_SOMEONES_PC);
        let id = match (show_full, bill) {
            (false, false) => "STRINGID_PKMNTRANSFERREDSOMEONESPC",
            (false, true) => "STRINGID_PKMNTRANSFERREDBILLSPC",
            (true, false) => "STRINGID_PKMNBOXSOMEONESPCFULL",
            (true, true) => "STRINGID_PKMNBOXBILLSPCFULL",
        };
        let Some(text) = strings(id) else { return Vec::new() };
        let text = text
            .replace("{STR_VAR_1}", self.storage.name(usize::from(box_id)))
            .replace("{STR_VAR_2}", name)
            .replace("{STR_VAR_3}", self.storage.name(usize::from(self.pc_box_to_send_mon)));
        text.split("\\p").map(|page| page.replace("\\n", "\n")).collect()
    }
    pub fn player_and_storage_full(&self) -> bool {
        self.party.len() >= 6
            && self
                .storage
                .boxes
                .iter()
                .all(|slots| slots.iter().all(Option::is_some))
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let pending = path.with_extension("pending");
        std::fs::write(&pending, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&pending, path).map_err(|e| e.to_string())
    }
    pub fn load(data: &Data, path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let mut state: Self = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        state.storage.firered_box_names();
        state.restore_duel_team();
        state.validate(data)?;
        // A Pokémon holding a MAIL with no slot for it (a save from before MAIL) gets one.
        crate::mail::settle(data, &mut state);
        Ok(state)
    }
    /// MT-4: puts the team back when the save was made in a duel (the copy that fought is dropped, nothing of the duel is kept).
    pub fn restore_duel_team(&mut self) {
        if let Some(real) = self.duel_team.take() {
            self.party = real;
        }
    }
    pub fn validate(&self, data: &Data) -> Result<(), String> {
        if self.version != 1
            || self.revision != data.revision
            || self.party.len() > 6
            || usize::from(self.storage.current_box) >= TOTAL_BOXES_COUNT
            || self.storage.boxes.len() != TOTAL_BOXES_COUNT
            || self
                .storage
                .boxes
                .iter()
                .any(|slots| slots.len() != IN_BOX_COUNT)
            || self.storage.names.len() != TOTAL_BOXES_COUNT
            || self.storage.wallpapers.len() != TOTAL_BOXES_COUNT
            || !(DEX_FLAG_BYTES..=DEX_MAX_BYTES).contains(&self.pokedex.seen.len())
            || !(DEX_FLAG_BYTES..=DEX_MAX_BYTES).contains(&self.pokedex.owned.len())
            || self.events.flags.len() != 288
            || self.events.vars.len() != 256
            || self.bag.pockets.len() != 5
            || self.bag.pockets.iter().zip([42, 30, 13, 58, 43]).any(|(slots, n)| slots.len() < n)
            || self.bag.pockets.iter().enumerate().any(|(p, slots)| {
                slots
                    .iter()
                    .any(|s| s.item != 0 && data.pocket(s.item) != Some(p))
            })
            || self.party.iter().any(|m| {
                !data.species.contains_key(&m.species)
                    || !(1..=100).contains(&m.level)
                    || m.ivs.iter().any(|&iv| iv > 31)
                    || m.moves.iter().any(|id| !data.moves.contains_key(id))
            })
            || self.storage.boxes.iter().flatten().flatten().any(|m| {
                !data.species.contains_key(&m.species)
                    || m.ivs.iter().any(|&iv| iv > 31)
                    || m.moves.iter().any(|id| !data.moves.contains_key(id))
            })
        {
            return Err("Unsupported or malformed native save".into());
        }
        // The script's weather in the save (gSaveBlock1Ptr->weather) is one this game draws, or the save is refused, naming it.
        if let Some(kind) = self.weather {
            crate::weather::translate(kind).map_err(|e| format!("the save's weather: {e}"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod repel_tests {
    use super::{
        BoxPokemon, DEX_FLAG_BYTES, DEX_MAX_BYTES, Data, Events, GiveMonResult, IN_BOX_COUNT, OtId, Pokemon, State,
        TOTAL_BOXES_COUNT, species_to_national_dex,
    };

    #[test]
    fn repel_counter_respects_exclusions_and_requests_script_once() {
        let mut events = Events::default();
        events.var_set(0x4020, 2).unwrap();
        assert!(!events.update_repel_counter(true, false).unwrap());
        assert!(!events.update_repel_counter(false, true).unwrap());
        assert_eq!(events.var_get(0x4020).unwrap(), 2);
        assert!(!events.update_repel_counter(false, false).unwrap());
        assert!(events.update_repel_counter(false, false).unwrap());
        assert!(!events.update_repel_counter(false, false).unwrap());
        assert_eq!(events.var_get(0x4020).unwrap(), 0);
    }

    #[test]
    fn imported_species_types_support_battle_context() {
        let data = Data::source();
        assert!(
            data.species_has_type(data.ids["SPECIES_SQUIRTLE"], 11)
                .unwrap()
        );
        assert!(
            data.species_has_type(data.ids["SPECIES_CATERPIE"], 6)
                .unwrap()
        );
        assert!(
            !data
                .species_has_type(data.ids["SPECIES_CHARMANDER"], 11)
                .unwrap()
        );
    }

    #[test]
    fn give_mon_scans_pc_boxes_in_source_order_and_restores_pp() {
        let data = Data::source();
        let mut state = State::new(&data, 42, 1234);
        let species = data.ids["SPECIES_CHARMANDER"];
        let mut mon = Pokemon::create(
            &data,
            &mut state.rng,
            species,
            5,
            31,
            Some(0),
            OtId::Preset(99),
            state.trainer_id,
        )
        .unwrap();
        mon.poke_ball = data.ids["ITEM_ULTRA_BALL"];
        for _ in 0..6 {
            assert_eq!(
                state.give_mon(&data, mon.clone()).unwrap(),
                GiveMonResult::Party
            );
        }
        assert_eq!(state.party[0].ot_id, state.trainer_id);

        state.storage.current_box = 13;
        let filler = BoxPokemon::from(mon.clone());
        state.storage.boxes[13].fill(Some(filler.clone()));
        for position in 0..5 {
            state.storage.boxes[0][position] = Some(filler.clone());
        }
        state.events.var_set(0x4037, 13).unwrap();
        state.events.flag_set(0x843);
        mon.pp[0] = 0;
        assert_eq!(
            state.give_mon(&data, mon).unwrap(),
            GiveMonResult::Pc {
                box_id: 0,
                box_position: 5
            }
        );
        let stored = state.storage.boxes[0][5].as_ref().unwrap();
        assert!(stored.pp[0] > 0);
        assert_eq!(stored.ot_id, state.trainer_id);
        assert_eq!(stored.poke_ball, data.ids["ITEM_ULTRA_BALL"]);
        assert_eq!(state.events.var_get(0x4037).unwrap(), 0);
        assert_eq!(state.events.var_get(0x8010).unwrap(), 0);
        assert_eq!(state.events.var_get(0x8011).unwrap(), 5);
        assert!(!state.events.flag_get(0x843));

        for box_id in 0..TOTAL_BOXES_COUNT {
            for position in 0..IN_BOX_COUNT {
                state.storage.boxes[box_id][position] = Some(filler.clone());
            }
        }
        assert!(state.player_and_storage_full());
        let mut rejected = state.party[0].clone();
        rejected.personality = 77;
        assert_eq!(
            state.give_mon(&data, rejected).unwrap(),
            GiveMonResult::Full
        );
        state.validate(&data).unwrap();
    }

    #[test]
    fn previous_native_saves_gain_default_storage_and_ball_metadata() {
        let data = Data::source();
        let mut state = State::new(&data, 42, 1234);
        let mon = Pokemon::create(
            &data,
            &mut state.rng,
            data.ids["SPECIES_BULBASAUR"],
            5,
            31,
            Some(0),
            OtId::Player,
            state.trainer_id,
        )
        .unwrap();
        state.party.push(mon);
        let mut value = serde_json::to_value(state).unwrap();
        let object = value.as_object_mut().unwrap();
        object.remove("storage");
        object.remove("pokedex");
        object.remove("respawn");
        object["party"].as_array_mut().unwrap()[0]
            .as_object_mut()
            .unwrap()
            .remove("poke_ball");
        let restored: State = serde_json::from_value(value).unwrap();
        assert_eq!(restored.storage.boxes.len(), TOTAL_BOXES_COUNT);
        assert_eq!(restored.party[0].poke_ball, data.ids["ITEM_POKE_BALL"]);
        assert_eq!(restored.pokedex.count(false, true), 0);
        assert_eq!(restored.respawn, 1);
        restored.validate(&data).unwrap();
    }

    #[test]
    fn pokedex_maps_internal_species_and_tracks_seen_caught() {
        assert_eq!(species_to_national_dex(1), Some(1));
        assert_eq!(species_to_national_dex(251), Some(251));
        assert_eq!(species_to_national_dex(252), Some(387));
        assert_eq!(species_to_national_dex(277), Some(252));
        assert_eq!(species_to_national_dex(301), Some(290));
        assert_eq!(species_to_national_dex(410), Some(386));
        assert_eq!(species_to_national_dex(411), Some(358));
        assert_eq!(species_to_national_dex(412), None);
        // 0.25.0: MELTAN and MELMETAL are kept past the 386 and change neither count.
        assert_eq!((species_to_national_dex(440), species_to_national_dex(441)), (Some(808), Some(809)));
        let mut far = super::Pokedex::default();
        far.set_caught(440, 0).unwrap();
        assert!(far.caught(440) && !far.seen(441));
        assert_eq!((far.count(false, true), far.count(true, true)), (0, 0));
        assert!(far.seen.len() > DEX_FLAG_BYTES && far.seen.len() <= DEX_MAX_BYTES);

        let mut dex = super::Pokedex::default();
        dex.set_seen(16, 0).unwrap();
        dex.set_seen(201, 0x1234).unwrap();
        dex.set_caught(308, 0x5678).unwrap();
        assert!(dex.seen(201));
        assert!(!dex.caught(201));
        assert!(dex.seen(308));
        assert!(dex.caught(308));
        assert_eq!(dex.unown_personality, 0x1234);
        assert_eq!(dex.spinda_personality, 0x5678);
        assert_eq!(dex.count(false, false), 1);
        assert_eq!(dex.count(true, false), 0);
        assert_eq!(dex.count(false, true), 3);
        assert_eq!(dex.count(true, true), 1);

        let data = Data::source();
        let mut state = State::new(&data, 42, 1234);
        assert!(!state.national_pokedex_enabled());
        state.enable_national_pokedex().unwrap();
        assert!(state.national_pokedex_enabled());
        state.events.flag_clear(0x840);
        assert!(!state.national_pokedex_enabled());
    }

    /// The Modern rows (RULES-modern-mechanics section 4): TMS NOT USED UP, NO BAG LIMIT and REPEL: USE ANOTHER are on in Modern and off in
    /// FireRed original; a save from before them follows MODERN BATTLES; one moved shows CUSTOM and back shows the preset. NO BAG LIMIT through
    /// the real bag: a full pocket takes one more kind of item with the rule on and refuses it with FireRed's, and a save with a longer pocket loads.
    #[test]
    pub(crate) fn the_modern_item_rows_follow_the_presets_and_the_bag_grows() {
        use crate::core::{Preset, Rules};
        let (m, f) = (Rules::modern(), Rules::firered());
        assert_eq!((m.tms_kept(), m.bag_unlimited(), m.repel_again()), (true, true, true));
        assert_eq!((f.tms_kept(), f.bag_unlimited(), f.repel_again()), (false, false, false));
        for row in [Rules { tms_kept: Some(false), ..m }, Rules { bag_unlimited: Some(false), ..m }, Rules { repel_again: Some(false), ..m }] {
            assert_eq!(row.preset(), Preset::Custom);
        }
        assert_eq!(Rules { tms_kept: Some(true), ..f }.preset(), Preset::Custom);
        // A save from before the rows: they follow MODERN BATTLES, so a Modern save stays Modern and a FireRed one FireRed original.
        let old = |r: Rules| Rules { tms_kept: None, bag_unlimited: None, repel_again: None, ..r };
        assert_eq!((old(m).preset(), old(f).preset()), (Preset::Modern, Preset::FireRed));
        let text = serde_json::to_string(&old(m)).unwrap();
        assert!(!text.contains("tms_kept") && !text.contains("repel_again"), "absent rows are not written");
        assert_eq!(serde_json::from_str::<Rules>(&text).unwrap().tms_kept, None);
        // The bag.
        let data = Data::source();
        let mut state = State::new(&data, 42, 1234);
        let potions: Vec<u16> = data.items.keys().copied().filter(|&i| i != 0 && data.pocket(i) == Some(0)).take(state.bag.pockets[0].len() + 1).collect();
        assert_eq!(potions.len(), 43, "one more kind than the pocket holds places");
        for &item in &potions[..42] {
            let State { bag, events, .. } = &mut state;
            assert!(bag.add(&data, events, item, 1));
        }
        state.rules = Some(f);
        state.follow_bag_rule();
        assert!(!state.bag.has_space(&data, potions[42], 1));
        let State { bag, events, .. } = &mut state;
        assert!(!bag.add(&data, events, potions[42], 1), "FireRed's pocket is full");
        state.rules = Some(m);
        state.follow_bag_rule();
        assert!(state.bag.has_space(&data, potions[42], 1));
        let State { bag, events, .. } = &mut state;
        assert!(bag.add(&data, events, potions[42], 1), "no limit under Modern");
        assert_eq!((state.bag.pockets[0].len(), state.bag.has(&data, potions[42], 1)), (43, true));
        // Saved and loaded: the longer pocket is a whole save.
        let back: State = serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
        assert_eq!(back.bag.pockets[0].len(), 43);
        assert!(!back.bag.unlimited, "the flag is the session's, not saved");
        back.validate(&data).unwrap();
    }

    /// Every event that changes a friendship goes through AdjustFriendship, which leaves an egg alone (pokemon.c 5458): the level up and the faint at a battle's end,
    /// the league battle, a TM, a massage, walking and the faint on the field, whatever the egg's cycles. A hatched Pokemon is changed by the same events.
    #[test]
    fn an_egg_is_left_alone_by_every_friendship_event() {
        use super::FriendshipEvent::*;
        let data = Data::source();
        let mut state = State::new(&data, 42, 1234);
        for cycles in [0u8, 5, 120, 230] {
            for event in [GrowLevel, Vitamin, BattleItem, LeagueBattle, LearnTmhm, Walking, Massage, FaintSmall, FaintOutsideBattle, FaintLarge] {
                let mut egg = Pokemon::create(&data, &mut state.rng, data.ids["SPECIES_PIDGEY"], 5, 15, Some(0x2222), OtId::Player, 1).unwrap();
                egg.is_egg = true;
                egg.set_friendship(cycles);
                egg.adjust_friendship(&data, event);
                assert_eq!(egg.friendship, cycles, "{event:?} at {cycles}");
            }
        }
        let mut mon = Pokemon::create(&data, &mut state.rng, data.ids["SPECIES_PIDGEY"], 5, 15, Some(0x2222), OtId::Player, 1).unwrap();
        mon.set_friendship(0);
        mon.adjust_friendship(&data, GrowLevel);
        assert_eq!(mon.friendship, 5, "a hatched Pokemon is pleased by a level up");
    }

    /// An egg keeps its cycles in its friendship (CreateEgg) and AdjustFriendship leaves an egg alone (pokemon.c 5458: species and not SPECIES_EGG), so the happiness
    /// steps never add a cycle to it; a hatched Pokemon is still pleased by walking.
    #[test]
    fn walking_adds_no_cycle_to_an_egg_and_still_pleases_a_hatched_pokemon() {
        let data = Data::source();
        let mut state = State::new(&data, 42, 1234);
        let mut egg = Pokemon::create(&data, &mut state.rng, data.ids["SPECIES_PIDGEY"], 5, 15, Some(0x2222), OtId::Player, 1).unwrap();
        egg.is_egg = true;
        egg.set_friendship(0);
        let mut mon = Pokemon::create(&data, &mut state.rng, data.ids["SPECIES_CHARMANDER"], 5, 15, Some(0x3333), OtId::Player, 1).unwrap();
        mon.set_friendship(0);
        state.party = vec![egg, mon];
        for _ in 0..128 * 40 {
            state.happiness_step(&data).unwrap();
        }
        assert_eq!(state.party[0].friendship, 0, "the egg's cycles are not changed by walking");
        assert!(state.party[1].friendship > 0, "a hatched Pokemon is pleased");
    }

    #[test]
    fn field_poison_uses_five_step_counter_and_faint_cleanup() {
        let data = Data::source();
        let mut state = State::new(&data, 42, 1234);
        for (hp, friendship, status) in [(2, 199, 1 << 3), (1, 200, 1 << 7), (3, 70, 0)] {
            let mut mon = Pokemon::create(
                &data,
                &mut state.rng,
                data.ids["SPECIES_BULBASAUR"],
                10,
                31,
                Some(0),
                OtId::Player,
                state.trainer_id,
            )
            .unwrap();
            mon.hp = hp;
            mon.friendship = friendship;
            mon.status = status;
            state.party.push(mon);
        }
        for expected in 1..=4 {
            assert_eq!(state.field_poison_step(&data, false).unwrap(), Default::default());
            assert_eq!(state.events.var_get(0x4022).unwrap(), expected);
        }
        let result = state.field_poison_step(&data, false).unwrap();
        assert_eq!(result.poisoned, 2);
        assert_eq!(result.fainted, [1]);
        assert_eq!(state.events.var_get(0x4022).unwrap(), 0);
        assert_eq!(state.party[0].hp, 1);
        assert_eq!(state.party[0].status, 1 << 3);
        assert_eq!(state.party[1].hp, 0);
        assert_eq!(state.party[1].status, 0);
        assert_eq!(state.party[1].friendship, 190);
        assert_eq!(state.party[2].hp, 3);

        state.events.var_set(0x4022, 4).unwrap();
        assert_eq!(state.field_poison_step(&data, true).unwrap(), Default::default());
        assert_eq!(state.events.var_get(0x4022).unwrap(), 4);
    }

    /// D-297 ES-1, ES-6, ES-7: EXP. SHARE is ON in Modern and OFF in FireRed original, a single change shows Custom; a
    /// save from before the row gets ON only when its other rows are exactly Modern's (and says so), else OFF.
    #[test]
    fn the_exp_share_row_by_preset_and_for_older_saves() {
        use super::{Preset, Rules};
        assert!(Rules::modern().exp_share() && !Rules::firered().exp_share());
        assert_eq!(Rules { exp_share: Some(false), ..Rules::modern() }.preset(), Preset::Custom);
        assert_eq!(Rules { exp_share: Some(true), ..Rules::firered() }.preset(), Preset::Custom);
        let mut old_modern = Rules { exp_share: None, ..Rules::modern() };
        assert!(old_modern.fill_exp_share() && old_modern == Rules::modern(), "the old Modern set: ON, said once");
        assert!(!old_modern.fill_exp_share(), "once");
        let mut old_firered = Rules { exp_share: None, ..Rules::firered() };
        assert!(!old_firered.fill_exp_share() && old_firered == Rules::firered());
        let mut old_custom = Rules { split: false, exp_share: None, ..Rules::modern() };
        assert!(!old_custom.fill_exp_share() && !old_custom.exp_share(), "Custom: not touched (OFF, as it shared)");
        // A 0.6.0 save (no AUTOSAVE either) on Modern's rows: both rows filled, both ON.
        let mut v060 = Rules { autosave: None, exp_share: None, ..Rules::modern() };
        assert!(v060.fill_missing() && v060.autosave());
        assert!(v060.fill_exp_share() && v060 == Rules::modern());
    }
    /// AB-1 (BL-3151): ABILITIES is MODERN in Modern and FIRERED in FireRed original, one change shows Custom, and a save
    /// from before the row follows MODERN BATTLES' row (so no older save changes until the row is set by hand, and an old
    /// Modern or FireRed original game still reads as its preset).
    #[test]
    fn the_abilities_row_by_preset_and_for_older_saves() {
        use super::{Preset, Rules};
        assert!(Rules::modern().abilities() && !Rules::firered().abilities());
        assert_eq!(Rules { abilities: Some(false), ..Rules::modern() }.preset(), Preset::Custom);
        assert_eq!(Rules { abilities: Some(true), ..Rules::firered() }.preset(), Preset::Custom);
        // A save without the row: follows the MODERN BATTLES row and still matches its preset.
        let old_modern = Rules { abilities: None, ..Rules::modern() };
        let old_firered = Rules { abilities: None, ..Rules::firered() };
        assert!(old_modern.abilities() && !old_firered.abilities());
        assert_eq!((old_modern.preset(), old_firered.preset()), (Preset::Modern, Preset::FireRed));
        // Its other rows' fill-ins read through the same: the 0.7 and 0.8 saves' (AUTOSAVE, EXP. SHARE) are as before.
        let mut v060 = Rules { autosave: None, exp_share: None, abilities: None, ..Rules::modern() };
        assert!(v060.fill_missing() && v060.fill_exp_share() && v060.preset() == Preset::Modern && v060.exp_share());
        let mut v060_firered = Rules { autosave: None, exp_share: None, abilities: None, ..Rules::firered() };
        assert!(v060_firered.fill_missing() && !v060_firered.fill_exp_share() && !v060_firered.autosave() && !v060_firered.exp_share() && v060_firered.preset() == Preset::FireRed);
        // Written out, the row survives a save and a load; absent, it is not written.
        let text = serde_json::to_string(&Rules { abilities: Some(false), ..Rules::modern() }).unwrap();
        let back: Rules = serde_json::from_str(&text).unwrap();
        assert_eq!(back.abilities, Some(false));
        let absent: Rules = serde_json::from_str(&serde_json::to_string(&old_modern).unwrap()).unwrap();
        assert_eq!(absent.abilities, None);
        // The whole of a 0.10.0 save's rules (no ABILITIES, no CATCH FORMULA) loads.
        let text = r#"{"boxes_from_menu":true,"remember_moves":true,"split":true,"autosave":true,"exp_share":true}"#;
        let mut loaded: Rules = serde_json::from_str(text).unwrap();
        // Its CATCH FORMULA row is filled on load as the row's own test says; ABILITIES stays absent.
        assert!(loaded.fill_catch_formula() && loaded.fill_poison_field());
        assert_eq!((loaded.abilities, loaded.abilities(), loaded.preset()), (None, true, Preset::Modern));
    }
    /// BL-3217: POISON IN THE FIELD is OFF in Modern and ON in FireRed original; one change shows Custom; a save from before
    /// the row gets OFF only when its other rows are exactly Modern's (said once), else ON (walking hurt as it did); and
    /// FireRed's pulse (fldeff_poison.c, REVISION 0) sets the mosaic 1 2 3 4 5 4 3 2 1 0 on ten frames, then is gone.
    #[test]
    fn the_poison_in_the_field_row_by_preset_and_for_older_saves() {
        use super::{field_poison_mosaic, Preset, Rules};
        assert!(!Rules::modern().poison_in_field() && Rules::firered().poison_in_field());
        assert_eq!(Rules { poison_field: Some(true), ..Rules::modern() }.preset(), Preset::Custom);
        assert_eq!(Rules { poison_field: Some(false), ..Rules::firered() }.preset(), Preset::Custom);
        let mut old_modern = Rules { poison_field: None, ..Rules::modern() };
        assert!(old_modern.fill_poison_field() && old_modern == Rules::modern(), "the old Modern set: OFF, said once");
        assert!(!old_modern.fill_poison_field(), "once");
        let mut old_firered = Rules { poison_field: None, ..Rules::firered() };
        assert!(!old_firered.fill_poison_field() && old_firered == Rules::firered());
        let mut old_custom = Rules { split: false, poison_field: None, ..Rules::modern() };
        assert!(!old_custom.fill_poison_field() && old_custom.poison_in_field(), "Custom: not touched (walking hurt)");
        // A 0.10.0 save's rules (no ABILITIES, CATCH FORMULA or POISON IN THE FIELD) on Modern's rows are Modern's all through.
        let text = r#"{"boxes_from_menu":true,"remember_moves":true,"split":true,"autosave":true,"exp_share":true}"#;
        let mut loaded: Rules = serde_json::from_str(text).unwrap();
        assert!(loaded.fill_catch_formula() && loaded.fill_poison_field());
        assert_eq!((loaded.poison_field, loaded.preset()), (Some(false), Preset::Modern));
        // A save from before AUTOSAVE on FireRed's rows stays FireRed original with the row ON.
        let text = r#"{"boxes_from_menu":false,"remember_moves":false,"split":false}"#;
        let mut old: Rules = serde_json::from_str(text).unwrap();
        assert!(old.fill_missing() && !old.fill_exp_share() && !old.fill_catch_formula() && !old.fill_poison_field());
        assert_eq!((old.poison_field, old.preset()), (Some(true), Preset::FireRed));
        let absent: Rules = serde_json::from_str(&serde_json::to_string(&Rules { poison_field: None, ..Rules::modern() }).unwrap()).unwrap();
        assert_eq!(absent.poison_field, None);
        // Task_FieldPoisonEffect: the mosaic on each frame the task runs.
        let frames: Vec<Option<u8>> = (0..11).map(field_poison_mosaic).collect();
        assert_eq!(frames, [Some(1), Some(2), Some(3), Some(4), Some(5), Some(4), Some(3), Some(2), Some(1), Some(0), None]);
    }
    /// BADGE STAT BOOSTS (LEFT-OUT row 59, the fourth Modern row): OFF in Modern (today's games: a badge boosts nothing) and ON in FireRed
    /// original; one change shows Custom; a save from before the row follows MODERN BATTLES, and the row survives a save and a load.
    #[test]
    fn the_badge_stat_boosts_row_by_preset_and_for_older_saves() {
        use super::{Preset, Rules};
        assert!(!Rules::modern().badge_boost() && Rules::firered().badge_boost());
        assert_eq!(Rules { badge_boost: Some(true), ..Rules::modern() }.preset(), Preset::Custom);
        assert_eq!(Rules { badge_boost: Some(false), ..Rules::firered() }.preset(), Preset::Custom);
        let old_modern = Rules { badge_boost: None, ..Rules::modern() };
        let old_firered = Rules { badge_boost: None, ..Rules::firered() };
        assert!(!old_modern.badge_boost() && old_firered.badge_boost());
        assert_eq!((old_modern.preset(), old_firered.preset()), (Preset::Modern, Preset::FireRed));
        let absent: Rules = serde_json::from_str(&serde_json::to_string(&old_modern).unwrap()).unwrap();
        assert_eq!(absent.badge_boost, None, "a missing row is not written");
        let kept: Rules = serde_json::from_str(&serde_json::to_string(&Rules { badge_boost: Some(true), ..Rules::modern() }).unwrap()).unwrap();
        assert_eq!(kept.badge_boost, Some(true));
    }
    /// SZ-6: WILD SIZE AND AURA is ON in Modern and OFF in FireRed original; one change shows Custom; a save from before the row follows
    /// MODERN BATTLES and writes nothing for it. SZ-1: a Pokemon's height scalar is kept through a save and through a box, and an average
    /// one is not written, so a save from before it loads as average.
    #[test]
    fn the_wild_size_row_by_preset_and_the_scalar_in_the_save() {
        use super::{Preset, Rng, Rules};
        assert!(Rules::modern().wild_size() && !Rules::firered().wild_size());
        assert_eq!(Rules { wild_size: Some(false), ..Rules::modern() }.preset(), Preset::Custom);
        assert_eq!(Rules { wild_size: Some(true), ..Rules::firered() }.preset(), Preset::Custom);
        let (old_modern, old_firered) = (Rules { wild_size: None, ..Rules::modern() }, Rules { wild_size: None, ..Rules::firered() });
        assert!(old_modern.wild_size() && !old_firered.wild_size());
        assert_eq!((old_modern.preset(), old_firered.preset()), (Preset::Modern, Preset::FireRed));
        assert!(!serde_json::to_string(&old_modern).unwrap().contains("wild_size"), "a missing row is not written");
        let data = Data::source();
        let mut rng = Rng { state: 3, calls: 0 };
        let mut mon = Pokemon::create(&data, &mut rng, data.ids["SPECIES_PIDGEY"], 10, 15, Some(1), OtId::Player, 1).unwrap();
        assert_eq!(mon.size, crate::size::AVERAGE);
        assert!(!serde_json::to_string(&mon).unwrap().contains("\"size\""), "average is not written");
        mon.size = 250;
        let saved: Pokemon = serde_json::from_str(&serde_json::to_string(&mon).unwrap()).unwrap();
        assert_eq!(saved.size, 250);
        let boxed: BoxPokemon = mon.clone().into();
        assert_eq!(boxed.into_pokemon(&data).unwrap().size, 250, "kept through a box");
        let mut plain = serde_json::to_value(&mon).unwrap();
        plain.as_object_mut().unwrap().remove("size");
        assert_eq!(serde_json::from_value::<Pokemon>(plain).unwrap().size, crate::size::AVERAGE, "a save from before the scalar");
    }
    /// TD-1: DAY AND NIGHT is GAME TIME in Modern and ALWAYS DAY in FireRed original; one change shows Custom; a save from before the
    /// row follows MODERN BATTLES (nothing is written for it), and the row survives a save and a load.
    #[test]
    fn the_day_and_night_row_by_preset_and_for_older_saves() {
        use super::{Preset, Rules};
        use crate::daynight::DayNight;
        assert_eq!((Rules::modern().day_night(), Rules::firered().day_night()), (DayNight::GameTime, DayNight::AlwaysDay));
        assert_eq!(Rules { day_night: Some(DayNight::PcClock), ..Rules::modern() }.preset(), Preset::Custom);
        assert_eq!(Rules { day_night: Some(DayNight::GameTime), ..Rules::firered() }.preset(), Preset::Custom);
        let old_modern = Rules { day_night: None, ..Rules::modern() };
        let old_firered = Rules { day_night: None, ..Rules::firered() };
        assert_eq!((old_modern.day_night(), old_firered.day_night()), (DayNight::GameTime, DayNight::AlwaysDay));
        assert_eq!((old_modern.preset(), old_firered.preset()), (Preset::Modern, Preset::FireRed));
        let absent: Rules = serde_json::from_str(&serde_json::to_string(&old_modern).unwrap()).unwrap();
        assert_eq!(absent.day_night, None, "a missing row is not written");
        let kept: Rules = serde_json::from_str(&serde_json::to_string(&Rules { day_night: Some(DayNight::PcClock), ..Rules::modern() }).unwrap()).unwrap();
        assert_eq!(kept.day_night, Some(DayNight::PcClock));
        // A new game starts at ten in the morning, saved with the state.
        let state: String = serde_json::to_string(&Rules::modern()).unwrap();
        assert!(state.contains("\"day_night\":\"game_time\""), "{state}");
    }
    /// MG-1: MEGA EVOLUTION is ON in Modern and OFF in FireRed original; one change shows Custom; a save from before the row
    /// follows MODERN BATTLES (nothing is written for it), and the row survives a save and a load.
    #[test]
    fn the_mega_evolution_row_by_preset_and_for_older_saves() {
        use super::{Preset, Rules};
        assert!(Rules::modern().mega_evolution() && !Rules::firered().mega_evolution());
        assert_eq!(Rules { mega: Some(false), ..Rules::modern() }.preset(), Preset::Custom);
        assert_eq!(Rules { mega: Some(true), ..Rules::firered() }.preset(), Preset::Custom);
        // A save from before the row: Modern's rows are Modern's all through, FireRed original's are FireRed's.
        let old_modern = Rules { mega: None, ..Rules::modern() };
        let old_firered = Rules { mega: None, ..Rules::firered() };
        assert!(old_modern.mega_evolution() && !old_firered.mega_evolution());
        assert_eq!((old_modern.preset(), old_firered.preset()), (Preset::Modern, Preset::FireRed));
        let custom = Rules { split: false, mega: None, ..Rules::modern() };
        assert!(!custom.mega_evolution(), "it follows MODERN BATTLES");
        let text = r#"{"boxes_from_menu":true,"remember_moves":true,"split":true,"autosave":true,"exp_share":true}"#;
        let loaded: Rules = serde_json::from_str(text).unwrap();
        assert_eq!(loaded.mega, None);
        assert!(loaded.mega_evolution());
        let absent: Rules = serde_json::from_str(&serde_json::to_string(&old_modern).unwrap()).unwrap();
        assert_eq!(absent.mega, None, "a missing row is not written");
        let kept: Rules = serde_json::from_str(&serde_json::to_string(&Rules { mega: Some(false), ..Rules::modern() }).unwrap()).unwrap();
        assert_eq!(kept.mega, Some(false));
    }
    /// BR-5, BR-6: the six egg rows (EGG NATURE, EGG IVS, EGG MOVES FROM THE MOTHER, EGG BALL, EGG ABILITY, EGG CYCLES) are ON in Modern and OFF
    /// in FireRed original, each its own row (one change shows Custom); a save from before them follows MODERN BATTLES and writes nothing for them.
    #[test]
    fn the_egg_rows_by_preset_and_for_older_saves() {
        use super::{Preset, Rules};
        type Row = (fn(Rules) -> bool, fn(&mut Rules, bool));
        let rows: [Row; 6] = [
            (Rules::egg_nature, |r, v| r.egg_nature = Some(v)),
            (Rules::egg_ivs, |r, v| r.egg_ivs = Some(v)),
            (Rules::egg_mother_moves, |r, v| r.egg_mother_moves = Some(v)),
            (Rules::egg_ball, |r, v| r.egg_ball = Some(v)),
            (Rules::egg_ability, |r, v| r.egg_ability = Some(v)),
            (Rules::egg_cycles, |r, v| r.egg_cycles = Some(v)),
        ];
        for (get, set) in rows {
            assert!(get(Rules::modern()) && !get(Rules::firered()));
            let (mut off, mut on) = (Rules::modern(), Rules::firered());
            set(&mut off, false);
            set(&mut on, true);
            assert_eq!((off.preset(), on.preset()), (Preset::Custom, Preset::Custom));
            set(&mut off, true);
            assert_eq!(off.preset(), Preset::Modern);
        }
        // A save from before the rows: the rows follow MODERN BATTLES, so Modern's rows are Modern's all through.
        let mut old = Rules::modern();
        (old.egg_nature, old.egg_ivs, old.egg_mother_moves, old.egg_ball, old.egg_ability, old.egg_cycles) = (None, None, None, None, None, None);
        assert_eq!(old.preset(), Preset::Modern);
        assert!(rows.iter().all(|(get, _)| get(old)));
        let old_firered = Rules { egg_nature: None, egg_ivs: None, egg_mother_moves: None, egg_ball: None, egg_ability: None, egg_cycles: None, ..Rules::firered() };
        assert_eq!(old_firered.preset(), Preset::FireRed);
        let text = r#"{"boxes_from_menu":true,"remember_moves":true,"split":true,"autosave":true,"exp_share":true}"#;
        let loaded: Rules = serde_json::from_str(text).unwrap();
        assert_eq!((loaded.egg_nature, loaded.egg_cycles), (None, None));
        assert!(loaded.egg_ivs());
        let absent = serde_json::to_string(&old).unwrap();
        assert!(!absent.contains("egg_"), "a missing row is not written");
        let kept: Rules = serde_json::from_str(&serde_json::to_string(&Rules { egg_ball: Some(false), ..Rules::modern() }).unwrap()).unwrap();
        assert_eq!(kept.egg_ball, Some(false));
    }
    /// MT-1: MASTER TRAINERS is ON in Modern and OFF in FireRed original; one change shows Custom; a save from before the row follows
    /// MODERN BATTLES (nothing is written for it), and the row survives a save and a load.
    #[test]
    fn the_master_trainers_row_by_preset_and_for_older_saves() {
        use super::{Preset, Rules};
        assert!(Rules::modern().master_trainers() && !Rules::firered().master_trainers());
        assert_eq!(Rules { master_trainers: Some(false), ..Rules::modern() }.preset(), Preset::Custom);
        assert_eq!(Rules { master_trainers: Some(true), ..Rules::firered() }.preset(), Preset::Custom);
        let old_modern = Rules { master_trainers: None, ..Rules::modern() };
        let old_firered = Rules { master_trainers: None, ..Rules::firered() };
        assert!(old_modern.master_trainers() && !old_firered.master_trainers());
        assert_eq!((old_modern.preset(), old_firered.preset()), (Preset::Modern, Preset::FireRed));
        assert!(!Rules { split: false, master_trainers: None, ..Rules::modern() }.master_trainers(), "it follows MODERN BATTLES");
        let loaded: Rules = serde_json::from_str(r#"{"boxes_from_menu":true,"remember_moves":true,"split":true,"autosave":true,"exp_share":true}"#).unwrap();
        assert!(loaded.master_trainers.is_none() && loaded.master_trainers());
        let absent: Rules = serde_json::from_str(&serde_json::to_string(&old_modern).unwrap()).unwrap();
        assert_eq!(absent.master_trainers, None, "a missing row is not written");
        let kept: Rules = serde_json::from_str(&serde_json::to_string(&Rules { master_trainers: Some(false), ..Rules::modern() }).unwrap()).unwrap();
        assert_eq!(kept.master_trainers, Some(false));
    }
    /// CT-6a, CH-9: the CATCH FORMULA row is MODERN in Modern and FIRERED in FireRed original; a save from before it gets
    /// MODERN only when its other rows are exactly Modern's (and says so once), else FIRERED; a row missing is not written.
    #[test]
    fn the_catch_formula_row_by_preset_and_for_older_saves() {
        use super::{Preset, Rules};
        assert!(Rules::modern().catch_formula() && !Rules::firered().catch_formula());
        assert_eq!(Rules { catch_formula: Some(false), ..Rules::modern() }.preset(), Preset::Custom);
        assert_eq!(Rules { catch_formula: Some(true), ..Rules::firered() }.preset(), Preset::Custom);
        let mut old_modern = Rules { catch_formula: None, ..Rules::modern() };
        assert!(old_modern.fill_catch_formula() && old_modern == Rules::modern(), "the old Modern set: MODERN, said once");
        assert!(!old_modern.fill_catch_formula(), "once");
        let mut old_firered = Rules { catch_formula: None, ..Rules::firered() };
        assert!(!old_firered.fill_catch_formula() && old_firered == Rules::firered());
        let mut old_custom = Rules { split: false, catch_formula: None, ..Rules::modern() };
        assert!(!old_custom.fill_catch_formula() && !old_custom.catch_formula(), "Custom: not touched");
        // A save from before 0.8.0 on Modern's rows: every missing row filled, the whole set Modern's.
        let mut v060 = Rules { autosave: None, exp_share: None, catch_formula: None, ..Rules::modern() };
        assert!(v060.fill_missing() && v060.fill_exp_share() && v060.fill_catch_formula() && v060 == Rules::modern());
        let saved = serde_json::to_value(Rules { catch_formula: None, ..Rules::modern() }).unwrap();
        assert!(saved.get("catch_formula").is_none(), "a missing row is not written");
        let loaded: Rules = serde_json::from_value(saved).unwrap();
        assert_eq!(loaded.catch_formula, None);
    }
    /// The COIN CASE's coins are saved, and a save made before the Game Corner (no `coins` in it) loads with none; AddCoins stops at
    /// 9999 and refuses a full case, RemoveCoins refuses more than the case holds.
    #[test]
    fn coins_are_saved_an_older_save_loads_with_none_and_the_case_stops_at_9999() {
        let data = Data::source();
        let mut state = State::new(&data, 1, 2);
        assert_eq!(state.coins, 0);
        assert!(state.add_coins(9990));
        assert!(state.add_coins(50), "room for some: the total stops at the top");
        assert_eq!(state.coins, super::MAX_COINS);
        assert!(!state.add_coins(1), "a full case takes nothing");
        assert!(state.remove_coins(9999) && state.coins == 0);
        assert!(!state.remove_coins(1) && state.coins == 0);
        state.coins = 123;
        let mut json: serde_json::Value = serde_json::to_value(&state).unwrap();
        assert_eq!(json["coins"], 123);
        json.as_object_mut().unwrap().remove("coins");
        let old: State = serde_json::from_value(json).unwrap();
        assert_eq!(old.coins, 0, "an older save has no coins");
    }

    #[test]
    fn whiteout_uses_badges_top_level_money_cap_and_heals() {
        let data = Data::source();
        let mut state = State::new(&data, 42, 1234);
        let mut mon = Pokemon::create(
            &data,
            &mut state.rng,
            data.ids["SPECIES_BULBASAUR"],
            10,
            31,
            Some(0),
            OtId::Player,
            state.trainer_id,
        )
        .unwrap();
        mon.hp = 0;
        mon.status = 1;
        mon.pp = [0; 4];
        state.party.push(mon);
        state.events.flag_set(0x820);
        state.events.flag_set(0x821);
        assert_eq!(state.whiteout_money_loss(), 240);
        assert_eq!(state.whiteout(&data).unwrap(), 240);
        assert_eq!(state.money, 2760);
        assert_eq!(state.party[0].hp, state.party[0].stats[0]);
        assert_eq!(state.party[0].status, 0);
        assert!(state.party[0].pp[0] > 0);

        state.money = 100;
        assert_eq!(state.whiteout_money_loss(), 100);
    }

    /// BUG-5a83dd2c: DoWhiteOut runs EventScript_ResetEliteFourEnd, so a white-out in the League (K20.2 lost to LANCE) leaves the Elite Four to
    /// be fought again: their defeated flags, the Champion's, his trainer flags and the League's scene are cleared, and
    /// Overworld_ResetStateAfterWhitingOut's flags and vars with them. Other flags and vars are not touched.
    #[test]
    fn a_whiteout_resets_the_elite_four_and_the_states_the_game_resets() {
        let data = Data::source();
        let mut state = State::new(&data, 42, 1234);
        let mut mon = Pokemon::create(&data, &mut state.rng, data.ids["SPECIES_BULBASAUR"], 10, 31, Some(0), OtId::Player, state.trainer_id).unwrap();
        mon.hp = 0;
        state.party.push(mon);
        let elite = [0x4B8, 0x4B9, 0x4BA, 0x4BB, 0x4BC, 0x500 + 438, 0x500 + 439, 0x500 + 440, 0x500 + 739, 0x500 + 740, 0x500 + 741];
        let states = [0x830, 0x802, 0x800, 0x805, 0x808, 0x806];
        for flag in elite.iter().chain(&states) {
            state.events.flag_set(*flag);
        }
        for var in [0x4068, 0x405E, 0x406E, 0x404D] {
            state.events.var_set(var, 3).unwrap();
        }
        let keep = [0x4B7, 0x4BD, 0x500 + 437, 0x500 + 438 + 3, 0x820, 0x801];
        for flag in keep {
            state.events.flag_set(flag);
        }
        state.events.var_set(0x4067, 2).unwrap();
        state.whiteout(&data).unwrap();
        for flag in elite.iter().chain(&states) {
            assert!(!state.events.flag_get(*flag), "flag {flag:#x} is cleared by the white-out");
        }
        for var in [0x4068, 0x405E, 0x406E, 0x404D] {
            assert_eq!(state.events.var_get(var).unwrap(), 0, "var {var:#x} is back to its start");
        }
        for flag in keep {
            assert!(state.events.flag_get(flag), "flag {flag:#x} is not the white-out's to clear");
        }
        assert_eq!(state.events.var_get(0x4067).unwrap(), 2);
    }
}

#[cfg(test)]
mod pc_line_tests {
    use super::{Data, FLAG_SHOWN_BOX_WAS_FULL_MESSAGE, FLAG_SYS_NOT_SOMEONES_PC, State};

    /// CT-4 (Cmd_givecaughtmon, naming_screen.c DisplaySentToPCMessage): a Pokemon sent to a PC box is said in FireRed's words: Someone's PC
    /// before Bill is met and BILL'S after (FLAG_SYS_NOT_SOMEONES_PC), the box it was placed in; when it went to another box than the open
    /// one the full box is named too, once for that box.
    #[test]
    fn a_pokemon_sent_to_a_box_is_said_in_firered_s_words() {
        let strings = |id: &str| -> Option<String> {
            Some(
                match id {
                    "STRINGID_PKMNTRANSFERREDSOMEONESPC" => "{STR_VAR_2} was transferred to\\nSomeone's PC.\\pIt was placed in\\nBOX {STR_VAR_1}.",
                    "STRINGID_PKMNTRANSFERREDBILLSPC" => "{STR_VAR_2} was transferred to\\nBILL'S PC.\\pIt was placed in\\nBOX {STR_VAR_1}.",
                    "STRINGID_PKMNBOXSOMEONESPCFULL" => "BOX {STR_VAR_3} on\\nSomeone's PC was full.\\p{STR_VAR_2} was transferred to\\nBOX {STR_VAR_1}.", // box-name-source: FireRed's string with a placeholder
                    "STRINGID_PKMNBOXBILLSPCFULL" => "BOX {STR_VAR_3} on\\nBILL'S PC was full.\\p{STR_VAR_2} was transferred to\\nBOX {STR_VAR_1}.", // box-name-source: FireRed's string with a placeholder
                    _ => return None,
                }
                .to_string(),
            )
        };
        let data = Data::source();
        let mut state = State::new(&data, 42, 1234);
        state.storage.names[0] = "B1".into();
        state.storage.names[1] = "B2".into();
        // The box it went to is the open one: no "full" line; Someone's PC before Bill, BILL'S after.
        let pages = state.sent_to_pc_pages(0, "PIDGEY", &strings);
        assert_eq!(pages, ["PIDGEY was transferred to\nSomeone's PC.", "It was placed in\nBOX B1."]);
        state.events.flag_set(FLAG_SYS_NOT_SOMEONES_PC);
        assert!(state.sent_to_pc_pages(0, "PIDGEY", &strings)[0].contains("BILL'S PC"));
        // Another box than the open one, the first time for it: the box that was full is said, and the flag is set; the second time it is not.
        state.events.flag_clear(FLAG_SHOWN_BOX_WAS_FULL_MESSAGE);
        state.pc_box_to_send_mon = 0;
        let full = state.sent_to_pc_pages(1, "PIDGEY", &strings);
        assert!(full[0].contains("BOX B1 on") && full[0].contains("BILL'S PC was full."), "{full:?}");
        assert!(state.events.flag_get(FLAG_SHOWN_BOX_WAS_FULL_MESSAGE));
        assert!(state.sent_to_pc_pages(1, "PIDGEY", &strings)[0].starts_with("PIDGEY was transferred"), "once for the box");
    }
}

#[cfg(test)]
mod evolution_tests {
    use super::{Data, OtId, Pokemon, Rules, State};

    /// Part 5c (D-275): an EVERSTONE holder does not evolve (GetEvolutionTargetSpecies, pokemon.c 5044-5045).
    #[test]
    fn an_everstone_holder_does_not_evolve() {
        let data = Data::source();
        let mut rng = super::Rng { state: 3, calls: 0 };
        let mut mon = Pokemon::create(&data, &mut rng, data.ids["SPECIES_CHARMANDER"], 16, 31, None, OtId::Player, 1).unwrap();
        assert_eq!(data.evolution_target(&mon), Some(data.ids["SPECIES_CHARMELEON"]));
        mon.held_item = data.ids["ITEM_EVERSTONE"];
        assert_eq!(data.evolution_target(&mon), None, "HOLD_EFFECT_PREVENT_EVOLVE");
        mon.held_item = data.ids["ITEM_LEFTOVERS"];
        assert_eq!(data.evolution_target(&mon), Some(data.ids["SPECIES_CHARMELEON"]));
    }
    /// TD-12, TD-13 (the rule the evolution scene asks, `State::evolves_into`): EEVEE with a friendship of 220 becomes ESPEON by day and UMBREON
    /// by night, and not before the National POKéDEX (D-149); a lower friendship, an EVERSTONE and ALWAYS DAY under FireRed original (no
    /// clock) keep it EEVEE; ALWAYS DAY under Modern follows the PC's clock.
    #[test]
    fn eevee_becomes_espeon_by_day_and_umbreon_by_night_after_the_national_pokedex() {
        use crate::daynight::DayNight;
        let data = Data::source();
        let mut state = State::new(&data, 7, 1);
        let id = |n: &str| data.ids[n];
        let mut mon = Pokemon::create(&data, &mut state.rng, id("SPECIES_EEVEE"), 20, 31, Some(0), OtId::Player, 1).unwrap();
        let (noon, midnight) = (12 * 3600, 0);
        let at = |state: &mut State, mon: &Pokemon, game: u32, pc: u32| {
            state.day_time = game;
            state.evolves_into(&data, mon, pc)
        };
        state.rules = Some(Rules::modern());
        mon.friendship = 220;
        // Before the National POKeDEX: neither, by day or by night.
        assert_eq!((at(&mut state, &mon, noon, 0), at(&mut state, &mon, midnight, 0)), (None, None));
        state.enable_national_pokedex().unwrap();
        assert_eq!(at(&mut state, &mon, noon, 0), Some(id("SPECIES_ESPEON")));
        assert_eq!(at(&mut state, &mon, midnight, 0), Some(id("SPECIES_UMBREON")));
        // The edges of the day: the sun's rising and setting.
        assert_eq!(at(&mut state, &mon, 6 * 3600, 0), Some(id("SPECIES_ESPEON")));
        assert_eq!(at(&mut state, &mon, 19 * 3600 - 1, 0), Some(id("SPECIES_ESPEON")));
        assert_eq!(at(&mut state, &mon, 19 * 3600, 0), Some(id("SPECIES_UMBREON")));
        assert_eq!(at(&mut state, &mon, 6 * 3600 - 1, 0), Some(id("SPECIES_UMBREON")));
        // Friendship 219 is not enough; an EVERSTONE holds it back.
        mon.friendship = 219;
        assert_eq!(at(&mut state, &mon, noon, 0), None);
        mon.friendship = 255;
        mon.held_item = id("ITEM_EVERSTONE");
        assert_eq!(at(&mut state, &mon, noon, 0), None);
        mon.held_item = 0;
        // PC CLOCK: the PC's hour, not the game's.
        let mut rules = Rules::modern();
        rules.day_night = Some(DayNight::PcClock);
        state.rules = Some(rules);
        assert_eq!(at(&mut state, &mon, midnight, 12 * 3600), Some(id("SPECIES_ESPEON")));
        assert_eq!(at(&mut state, &mon, noon, 2 * 3600), Some(id("SPECIES_UMBREON")));
        // ALWAYS DAY under Modern follows the PC's clock (TD-13); under FireRed original there is no hour: nothing.
        rules.day_night = Some(DayNight::AlwaysDay);
        state.rules = Some(rules);
        assert_eq!(at(&mut state, &mon, noon, 2 * 3600), Some(id("SPECIES_UMBREON")));
        state.rules = Some(Rules::firered());
        assert_eq!(at(&mut state, &mon, noon, 12 * 3600), None, "FireRed original has no hour to read");
    }
    /// D-149, PX-5a: the eleven evolutions FireRed stops until the National POKéDEX, each by its own way (friendship, the hour, a stone, a
    /// trade by the LINKING CORD, an item held through one), are refused before it and open after it; the rest of Kanto's are never stopped.
    #[test]
    fn the_eleven_evolutions_open_with_the_national_pokedex_and_only_then() {
        use crate::item_use::{evolution_gated, stone_target, trade_evolution};
        let data = Data::source();
        let id = |n: &str| data.ids[&format!("SPECIES_{n}")];
        let eleven = [
            ("GOLBAT", "CROBAT"), ("CHANSEY", "BLISSEY"), ("EEVEE", "ESPEON"), ("EEVEE", "UMBREON"), ("GLOOM", "BELLOSSOM"),
            ("POLIWHIRL", "POLITOED"), ("SLOWPOKE", "SLOWKING"), ("ONIX", "STEELIX"), ("SCYTHER", "SCIZOR"), ("SEADRA", "KINGDRA"),
            ("PORYGON", "PORYGON2"),
        ];
        let mut state = State::new(&data, 7, 1);
        let mut ways = std::collections::BTreeSet::new();
        for national in [false, true] {
            if national {
                state.enable_national_pokedex().unwrap();
            }
            for (from, into) in eleven {
                let (from, into) = (id(from), id(into));
                let mut mon = Pokemon::create(&data, &mut state.rng, from, 30, 31, Some(0), OtId::Player, 1).unwrap();
                mon.friendship = 255;
                // Every way FireRed's table has of this one evolution, as the game asks for it.
                let table = &data.species[&from].evolutions;
                let mut opens = Vec::new();
                for (method, param, to) in table.iter().filter(|e| e.2 == into) {
                    ways.insert(method.clone());
                    let day = match method.as_str() {
                        "EVO_FRIENDSHIP_NIGHT" => 0,
                        _ => 12 * 3600,
                    };
                    state.day_time = day;
                    opens.push(match method.as_str() {
                        "EVO_FRIENDSHIP" | "EVO_FRIENDSHIP_DAY" | "EVO_FRIENDSHIP_NIGHT" | "EVO_LEVEL" => state.evolves_into(&data, &mon, 0) == Some(*to),
                        "EVO_ITEM" => stone_target(&data, from, *param) == Some(*to) && !evolution_gated(&data, *to, state.national_pokedex_enabled()),
                        "EVO_TRADE" | "EVO_TRADE_ITEM" => {
                            mon.held_item = *param;
                            trade_evolution(&data, &mon) == Some((*to, method == "EVO_TRADE_ITEM")) && !evolution_gated(&data, *to, state.national_pokedex_enabled())
                        }
                        other => panic!("a way the test does not know: {other}"),
                    });
                }
                assert!(!opens.is_empty(), "{from} has a way into {into}");
                assert!(opens.iter().all(|o| *o == national), "{from} to {into} with the National POKéDEX {national}: {opens:?}");
            }
        }
        // The ways seen are the table's: the friendship methods, the hours, the stone and both trades.
        assert!(["EVO_FRIENDSHIP", "EVO_FRIENDSHIP_DAY", "EVO_FRIENDSHIP_NIGHT", "EVO_ITEM", "EVO_TRADE_ITEM"].iter().all(|m| ways.contains(*m)), "{ways:?}");
        // Kanto's own are never stopped, with or without it: EEVEE's three stones, GLOOM's VILEPLUME.
        let fresh = State::new(&data, 7, 1);
        assert!(!evolution_gated(&data, id("VAPOREON"), fresh.national_pokedex_enabled()) && !evolution_gated(&data, id("VILEPLUME"), false));
    }
    /// Every level evolution of the first 151 fires at its level and not one level before (BL-3010).
    #[test]
    fn every_kanto_level_evolution_fires_at_its_level() {
        let data = Data::source();
        let mut checked = 0;
        for (id, kind) in &data.species {
            if !(1..=151).contains(&kind.dex) {
                continue;
            }
            for (method, at, into) in &kind.evolutions {
                if method != "EVO_LEVEL" {
                    continue;
                }
                assert_eq!(data.level_evolution(*id, *at as u8 - 1), None, "kind {id} before level {at}");
                assert_eq!(data.level_evolution(*id, *at as u8), Some(*into), "kind {id} at level {at}");
                checked += 1;
            }
        }
        assert_eq!(checked, 52);
        // Stones and trades are not acted on in 0.6.0 (design 3): Pikachu never evolves by level.
        assert_eq!(data.level_evolution(data.ids["SPECIES_PIKACHU"], 100), None);
    }

    #[test]
    fn evolving_changes_kind_stats_name_and_pokedex() {
        let data = Data::source();
        let mut state = State::new(&data, 7, 1);
        let (caterpie, metapod) = (data.ids["SPECIES_CATERPIE"], data.ids["SPECIES_METAPOD"]);
        let name = |id: u16| data.ids.iter().find(|(k, v)| **v == id && k.starts_with("SPECIES_")).map(|(k, _)| k[8..].to_string()).unwrap();
        let mut mon = Pokemon::create(&data, &mut state.rng, caterpie, 7, 31, Some(0), OtId::Player, state.trainer_id).unwrap();
        mon.hp -= 3;
        let (hp, max) = (mon.hp, mon.stats[0]);
        // A nickname that is only the kind's name follows the kind (N-13).
        mon.nickname = Some("CATERPIE".into());
        mon.evolve(&data, metapod, &mut state.pokedex, name).unwrap();
        assert_eq!(mon.species, metapod);
        assert_eq!(mon.nickname, None);
        assert_eq!(mon.hp, hp + mon.stats[0] - max, "HP rises by the gain");
        assert!(state.pokedex.caught(metapod));
        // A real nickname is kept.
        let mut named = Pokemon::create(&data, &mut state.rng, caterpie, 7, 31, Some(0), OtId::Player, state.trainer_id).unwrap();
        named.nickname = Some("BUGSY".into());
        named.evolve(&data, metapod, &mut state.pokedex, name).unwrap();
        assert_eq!(named.nickname.as_deref(), Some("BUGSY"));
    }
}

#[cfg(test)]
mod box_tests {
    use super::{BoxRefusal, Data, OtId, Pokemon, ReleaseAt, State};

    /// RELEASE's checks (pokemon_storage_system_tasks.c MENU_TEXT_RELEASE, RunCanReleaseMon), one rule for the party and the boxes: an EGG is
    /// refused, MAIL is refused, the last fighter stays, and the last Pokemon that knows SURF or DIVE is "released" and comes back; with another
    /// that knows it (party or box) it goes.
    #[test]
    fn release_follows_runcanreleasemon() {
        let (data, mut s) = team(3);
        let (surf, dive) = (data.ids["MOVE_SURF"], data.ids["MOVE_DIVE"]);
        // An EGG, in the party and in a box.
        s.party[1].is_egg = true;
        assert_eq!(s.release(&data, ReleaseAt::Party(1)), Err(BoxRefusal::Egg));
        s.party[1].is_egg = false;
        let mut egg = s.party[2].clone();
        egg.is_egg = true;
        s.storage.boxes[0][0] = Some(egg.into());
        assert_eq!(s.release(&data, ReleaseAt::Box(0, 0)), Err(BoxRefusal::Egg));
        assert_eq!(s.storage.boxes[0][0].is_some(), true);
        // MAIL.
        s.party[1].held_item = data.ids["ITEM_RETRO_MAIL"];
        assert_eq!(s.release(&data, ReleaseAt::Party(1)), Err(BoxRefusal::Mail));
        s.party[1].held_item = 0;
        let mut mailed = s.party[2].clone();
        mailed.held_item = data.ids["ITEM_RETRO_MAIL"];
        s.storage.boxes[0][1] = Some(mailed.into());
        assert_eq!(s.release(&data, ReleaseAt::Box(0, 1)), Err(BoxRefusal::Mail));
        // The last Pokemon that can fight stays.
        for m in s.party.iter_mut().skip(1) {
            m.hp = 0;
        }
        assert_eq!(s.release(&data, ReleaseAt::Party(0)), Err(BoxRefusal::LastFighter));
        for m in s.party.iter_mut() {
            m.hp = 10;
        }
        // The last that knows SURF comes back; DIVE too; with a second that knows it, it goes.
        s.party[1].moves[0] = surf;
        assert_eq!(s.release(&data, ReleaseAt::Party(1)), Err(BoxRefusal::HmUser));
        assert_eq!(s.party.len(), 3);
        let mut other = s.party[2].clone();
        other.moves[0] = surf;
        s.storage.boxes[1][5] = Some(other.into());
        assert_eq!(s.release(&data, ReleaseAt::Party(1)), Ok(()));
        assert_eq!(s.party.len(), 2);
        s.party[1].moves[1] = dive;
        assert_eq!(s.release(&data, ReleaseAt::Party(1)), Err(BoxRefusal::HmUser), "the box's one knows SURF, not DIVE");
        // A boxed one is the same rule, and a box's own copy does not count for itself.
        assert_eq!(s.release(&data, ReleaseAt::Box(1, 5)), Err(BoxRefusal::HmUser), "now the boxed one is the last that knows SURF");
        s.party[0].moves[0] = surf;
        assert_eq!(s.release(&data, ReleaseAt::Box(1, 5)), Ok(()), "a party member knows SURF too");
        assert!(s.storage.boxes[1][5].is_none());
    }

    fn team(n: usize) -> (Data, State) {
        let data = Data::source();
        let mut state = State::new(&data, 3, 1);
        for _ in 0..n {
            let m = Pokemon::create(&data, &mut state.rng, data.ids["SPECIES_PIDGEY"], 5, 31, None, OtId::Player, state.trainer_id).unwrap();
            state.party.push(m);
        }
        (data, state)
    }

    #[test]
    fn the_last_fighter_never_leaves_the_party() {
        let (data, mut s) = team(2);
        s.party[1].hp = 0;
        assert_eq!(s.deposit(&data, 0, 0, false).unwrap(), Err(BoxRefusal::LastFighter));
        // A fainted one may go.
        assert_eq!(s.deposit(&data, 1, 0, false).unwrap(), Ok(0));
        // Swapping the last fighter for a fainted boxed one (kept condition) is refused too.
        let mut fainted = s.party[0].clone();
        fainted.hp = 0;
        s.storage.boxes[0][1] = Some({
            let mut b = super::BoxPokemon::from(fainted);
            b.kept = Some((0, 0));
            b
        });
        assert_eq!(s.swap_party_box(&data, 0, 0, 1, true).unwrap(), Err(BoxRefusal::LastFighter));
        // A swap for one that can fight is fine.
        assert_eq!(s.swap_party_box(&data, 0, 0, 0, false).unwrap(), Ok(()));
    }

    #[test]
    fn full_party_and_full_box_refuse() {
        let (data, mut s) = team(6);
        s.storage.boxes[0][0] = Some(super::BoxPokemon::from(s.party[0].clone()));
        assert_eq!(s.withdraw(&data, 0, 0, false).unwrap(), Err(BoxRefusal::PartyFull));
        for i in 0..30 {
            s.storage.boxes[1][i] = Some(super::BoxPokemon::from(s.party[0].clone()));
        }
        assert_eq!(s.deposit(&data, 1, 1, false).unwrap(), Err(BoxRefusal::BoxFull));
        assert_eq!(s.withdraw(&data, 2, 0, false).unwrap(), Err(BoxRefusal::Empty));
    }

    /// N-4 both ways: FireRed's PC heals HP and status on withdraw and PP on deposit; kept, they stay.
    #[test]
    fn a_box_heals_in_firered_s_way_and_keeps_condition_otherwise() {
        for keep in [false, true] {
            let (data, mut s) = team(2);
            let max = s.party[1].stats[0];
            s.party[1].hp = 3;
            s.party[1].status = 8;
            s.party[1].pp[0] = 1;
            let at = s.deposit(&data, 1, 0, keep).unwrap().unwrap();
            let pp = s.storage.boxes[0][at].as_ref().unwrap().pp[0];
            let back = s.withdraw(&data, 0, at, keep).unwrap().unwrap();
            let m = &s.party[back];
            if keep {
                assert_eq!((m.hp, m.status, pp), (3, 8, 1));
            } else {
                assert_eq!((m.hp, m.status), (max, 0));
                assert!(pp > 1, "deposit restores PP");
            }
        }
    }

    #[test]
    fn boxes_survive_a_save_round_trip() {
        let (data, mut s) = team(3);
        s.deposit(&data, 2, 4, true).unwrap().unwrap();
        let text = serde_json::to_string(&s).unwrap();
        let back: State = serde_json::from_str(&text).unwrap();
        assert_eq!(back.party.len(), 2);
        assert!(back.storage.boxes[4][0].as_ref().is_some_and(|b| b.kept.is_some()));
    }

    /// FV-11: the form of a Pokemon is kept through a save, in the team and in a box, with the form seen on the POKeDEX page; a Kanto
    /// Pokemon writes no form at all and a save without one (every save of before) loads as the Kanto form; the form's own stats,
    /// ability and moves are the ones it is worked out with again after loading.
    #[test]
    fn a_form_survives_a_save_round_trip_and_an_older_save_loads_as_kanto() {
        let (data, mut s) = team(3);
        let diglett = data.ids["SPECIES_DIGLETT"];
        let mut alolan = Pokemon::create_form(&data, &mut s.rng, diglett, crate::forms::ALOLAN, 20, 31, Some(0x1A2B3C01), OtId::Player, 1).unwrap();
        alolan.ability_num = 1;
        let kanto = Pokemon::create(&data, &mut s.rng, diglett, 20, 31, Some(0x1A2B3C01), OtId::Player, 1).unwrap();
        assert_ne!((alolan.stats, alolan.moves), (kanto.stats, kanto.moves), "the form's own stats and moves");
        s.party = vec![alolan.clone(), kanto];
        s.pokedex.set_form_seen(diglett, crate::forms::ALOLAN);
        s.deposit(&data, 1, 3, true).unwrap().unwrap();
        let text = serde_json::to_string(&s).unwrap();
        let back: State = serde_json::from_str(&text).unwrap();
        assert_eq!((back.party[0].species, back.party[0].form), (diglett, crate::forms::ALOLAN));
        assert_eq!(back.storage.boxes[3][0].as_ref().map(|b| b.form), Some(crate::forms::KANTO), "the Kanto one in the box");
        assert_eq!(back.pokedex.forms_seen(diglett), vec![crate::forms::ALOLAN]);
        let mut again = back.party[0].clone();
        again.recalculate(&data).unwrap();
        assert_eq!((again.stats, data.kind_row(again.species, again.form).map(|r| r.abilities)), (alolan.stats, data.kind_row(diglett, crate::forms::ALOLAN).map(|r| r.abilities)));
        // A Kanto Pokemon writes no `form`; a save of before has none, and loads as the Kanto form.
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert!(value["party"][0].get("form").is_some() && value["storage"]["boxes"][3][0].get("form").is_none(), "only the form that is not Kanto is written");
        let mut old = value.clone();
        old["party"][0].as_object_mut().unwrap().remove("form");
        old["pokedex"].as_object_mut().unwrap().remove("forms_seen");
        let loaded: State = serde_json::from_value(old).unwrap();
        assert_eq!(loaded.party[0].form, crate::forms::KANTO);
        assert!(loaded.pokedex.forms_seen(diglett).is_empty());
    }
}

#[cfg(test)]
mod trainer_tests {
    use super::Data;

    #[test]
    fn trainers_have_firered_s_parties_prizes_and_names() {
        let data = Data::source();
        let rick = data.trainer(102).unwrap();
        assert_eq!(rick.label("BLUE"), "BUG CATCHER RICK");
        assert_eq!(rick.party.iter().map(|m| (m.0, m.1)).collect::<Vec<_>>(), [(data.ids["SPECIES_WEEDLE"], 6), (data.ids["SPECIES_CATERPIE"], 6)]);
        // Bug Catcher: base 3, last level 6: 3 x 6 x 4.
        assert_eq!(rick.prize(), 72);
        // The old one-Pokémon fixtures' prizes come out the same (BL-2951).
        assert_eq!(data.trainer(104).unwrap().prize(), 108);
        assert_eq!(data.trainer(326).unwrap().prize(), 80);
        assert_eq!(data.trainer(326).unwrap().label("BLUE"), "RIVAL BLUE", "FireRed names a RIVAL class by the rival's name");
        assert_eq!(super::gba_char('A'), 0xBB);
        assert_eq!(rick.personalities(|_| "A".into()).len(), 2);
    }
}

#[cfg(test)]
pub(crate) mod rules_tests {
    use super::{Data, Preset, Rules, State};

    /// E-2 (D-308 point 2): Modern's base stats in place of FireRed's for every kind Modern's table holds, and back
    /// to FireRed's exactly; a Pokemon worked out again keeps the damage it had taken (CalculateMonStats).
    #[test]
    fn modern_numbers_and_back() {
        let firered = Data::source();
        let mut data = Data::source();
        let pikachu = data.ids["SPECIES_PIKACHU"];
        data.use_modern_numbers(true);
        assert_eq!(data.species[&pikachu].base, [35, 55, 40, 90, 50, 50]);
        // E-2b: the kinds' types and the moves' numbers are Modern's too (CLEFAIRY FAIRY; TACKLE 40 / 100; FUTURE SIGHT
        // 120 / 100; CHARM FAIRY); MP-1: the PP too (FUTURE SIGHT 15 to 10).
        let (clefairy, tackle, future, charm) = (data.ids["SPECIES_CLEFAIRY"], data.ids["MOVE_TACKLE"], data.ids["MOVE_FUTURE_SIGHT"], data.ids["MOVE_CHARM"]);
        assert_eq!(data.species[&clefairy].fields["types"], "{18, 18}");
        let f = |m: u16, k: &str| data.moves[&m].fields[k].clone();
        assert_eq!((f(tackle, "power"), f(tackle, "accuracy")), ("40".to_string(), "100".to_string()));
        assert_eq!((f(future, "power"), f(future, "accuracy"), data.moves[&future].pp), ("120".to_string(), "100".to_string(), 10));
        assert_eq!(f(future, "pp"), "10");
        // MP-1, every move the table holds: its base PP is the table's; one the table does not hold keeps its own.
        for (id, mv) in &data.moves {
            let name = data.ids.iter().find(|(k, v)| **v == *id && k.starts_with("MOVE_")).map(|(k, _)| k.as_str()).unwrap_or("MOVE_NONE");
            let table = crate::battle::modern_numbers(name).filter(|_| name != "MOVE_NONE");
            assert_eq!(mv.pp, table.map_or(firered.moves[id].pp, |t| t.2), "{name}");
        }
        assert_eq!(f(charm, "type"), "18");
        let changed = data.species.iter().filter(|(id, s)| s.base != firered.species[*id].base).count();
        assert!(changed > 20, "kinds whose base stats Modern changes: {changed}");
        let mut rng = super::Rng { state: 1, calls: 0 };
        let mut mon = super::Pokemon::create(&firered, &mut rng, pikachu, 50, 31, Some(0), super::OtId::Player, 1).unwrap();
        let before = mon.stats;
        mon.hp -= 10;
        mon.recalculate(&data).unwrap();
        assert!(mon.stats[2] > before[2] && mon.stats[5] > before[5] && mon.stats[1] == before[1], "{before:?} -> {:?}", mon.stats);
        assert_eq!(mon.stats[0] - mon.hp, 10, "the damage taken is kept");
        data.use_modern_numbers(false);
        assert!(data.species.iter().all(|(id, s)| s.base == firered.species[id].base && s.fields == firered.species[id].fields));
        assert!(data.moves.iter().all(|(id, m)| m.pp == firered.moves[id].pp && m.fields == firered.moves[id].fields), "every move back to FireRed's exactly");
        mon.recalculate(&data).unwrap();
        assert_eq!(mon.stats, before);
    }

    /// TEXT SPEED: FAST with the modern rules and MID (FireRed's own) with FireRed original; a settings file or save from before the row reads
    /// the preset's value; a value set by hand is kept and shows CUSTOM.
    #[test]
    pub(crate) fn text_speed_is_fast_in_modern_and_mid_in_firered_and_missing_reads_as_the_default() {
        assert_eq!((Rules::modern().text_speed(), Rules::firered().text_speed()), (2, 1));
        let old = |r: Rules| Rules { text_speed: None, ..r };
        assert_eq!((old(Rules::modern()).text_speed(), old(Rules::firered()).text_speed()), (2, 1));
        assert_eq!(old(Rules::modern()).preset(), Preset::Modern);
        assert_eq!(old(Rules::firered()).preset(), Preset::FireRed);
        let json = serde_json::to_string(&old(Rules::firered())).unwrap();
        assert!(!json.contains("text_speed"), "{json}");
        let slow = Rules { text_speed: Some(0), ..Rules::modern() };
        assert_eq!((slow.text_speed(), slow.preset()), (0, Preset::Custom));
        assert_eq!(Rules { text_speed: Some(9), ..Rules::modern() }.text_speed(), 1, "past the last is MID (GetTextSpeedSetting)");
    }

    #[test]
    fn presets_set_every_row_and_one_change_is_custom() {
        assert_eq!(Rules::modern().preset(), Preset::Modern);
        assert_eq!(Rules::firered().preset(), Preset::FireRed);
        let one = Rules { remember_moves: false, ..Rules::modern() };
        assert_eq!(one.preset(), Preset::Custom);
        // Set back by hand: the preset's name again.
        assert_eq!(Rules { remember_moves: true, ..one }.preset(), Preset::Modern);
        assert_eq!(Rules::modern().next_preset(), Rules::firered());
        assert_eq!(one.next_preset(), Rules::modern());
        // BL-3218: the PRESET row in order MODERN, FIRERED ORIGINAL, CUSTOM. Each preset round-trips through the row, a
        // rule changed by hand shows CUSTOM, and moving onto CUSTOM (or off an end) changes no rule.
        let (m, f) = (Rules::modern(), Rules::firered());
        assert_eq!(m.step_preset(1), f);
        assert_eq!(f.step_preset(-1), m);
        assert_eq!(m.step_preset(1).step_preset(-1), m);
        assert_eq!((m.step_preset(-1), f.step_preset(1)), (m, f), "off an end, or onto CUSTOM: nothing changes");
        assert_eq!(one.step_preset(1), one, "CUSTOM has nothing to the right");
        assert_eq!(one.step_preset(-1), f);
        assert_eq!(one.step_preset(0), m);
        assert_eq!(Rules { poison_field: Some(true), ..m }.preset(), Preset::Custom, "one rule off Modern's value shows CUSTOM");
        assert_eq!(Rules { split: true, ..f }.preset(), Preset::Custom);
        // A new game is Modern; a save without rules reads as Modern.
        let data = Data::source();
        let mut state = State::new(&data, 1, 1);
        assert_eq!(state.rules, Some(Rules::modern()));
        state.rules = None;
        let text = serde_json::to_string(&state).unwrap();
        let back: State = serde_json::from_str(&text).unwrap();
        assert_eq!((back.rules, back.rules()), (None, Rules::modern()));
    }
}

#[cfg(test)]
mod pickup_tests {
    use super::*;
    /// D-376, abilities batch 5: PICKUP (battle_script_commands.c 9261-9287). A MEOWTH with ability number 0 holding
    /// nothing finds an item about one time in ten, from sPickupItems; one holding an item, or with ability number 1
    /// (its second ability is none), never does.
    #[test]
    fn pickup_finds_items_one_time_in_ten() {
        let data = Data::source();
        let meowth = data.ids["SPECIES_MEOWTH"];
        let mut state = State::new(&data, 42, 1234);
        let mut mon = Pokemon::create(&data, &mut state.rng, meowth, 20, 31, Some(0), OtId::Player, state.trainer_id).unwrap();
        mon.ability_num = 0;
        mon.held_item = 0;
        let table: Vec<u16> = ["ITEM_ORAN_BERRY", "ITEM_CHERI_BERRY", "ITEM_CHESTO_BERRY", "ITEM_PECHA_BERRY", "ITEM_RAWST_BERRY",
            "ITEM_ASPEAR_BERRY", "ITEM_PERSIM_BERRY", "ITEM_TM10", "ITEM_PP_UP", "ITEM_RARE_CANDY", "ITEM_NUGGET",
            "ITEM_SPELON_BERRY", "ITEM_PAMTRE_BERRY", "ITEM_WATMEL_BERRY", "ITEM_DURIN_BERRY", "ITEM_BELUE_BERRY"]
            .iter().map(|n| data.ids[*n]).collect();
        let mut found = 0;
        for _ in 0..2000 {
            state.party = vec![mon.clone()];
            state.pickup(&data);
            let held = state.party[0].held_item;
            if held != 0 {
                assert!(table.contains(&held), "{held}");
                found += 1;
            }
        }
        assert!((120..=280).contains(&found), "{found}");
        for (num, item) in [(1u8, 0u16), (0, data.ids["ITEM_POTION"])] {
            let mut m = mon.clone();
            (m.ability_num, m.held_item) = (num, item);
            for _ in 0..200 {
                state.party = vec![m.clone()];
                state.pickup(&data);
                assert_eq!(state.party[0].held_item, item);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod friendship_tests {
    use super::*;

    fn mon(data: &Data, friendship: u8) -> Pokemon {
        let mut rng = Rng { state: 3, calls: 0 };
        let mut m = Pokemon::create(data, &mut rng, data.ids["SPECIES_PIDGEY"], 10, 15, Some(1), OtId::Player, 1).unwrap();
        m.friendship = friendship;
        m
    }

    /// A friendship gain is one more where the Pokemon was met (pokemon.c AdjustFriendship: MON_DATA_MET_LOCATION against
    /// GetCurrentRegionMapSectionId); a loss, and a gain anywhere else, are as they were. It is kept through a box.
    #[test]
    fn a_gain_is_one_more_in_the_place_it_was_met() {
        let data = Data::source();
        set_region_section(Some("MAPSEC_ROUTE_1"));
        let mut m = mon(&data, 50);
        assert_eq!(m.met_place.as_deref(), Some("MAPSEC_ROUTE_1"), "made where the player stood");
        m.adjust_friendship(&data, FriendshipEvent::Massage);
        assert_eq!(m.friendship, 54, "3 and the place's 1");
        m.adjust_friendship(&data, FriendshipEvent::FaintLarge);
        assert_eq!(m.friendship, 49, "a loss has no extra");
        let mut boxed: Pokemon = BoxPokemon::from(m).into_pokemon(&data).unwrap();
        set_region_section(Some("MAPSEC_VIRIDIAN_CITY"));
        boxed.adjust_friendship(&data, FriendshipEvent::Massage);
        assert_eq!(boxed.friendship, 52, "elsewhere, only the 3");
        set_region_section(Some("MAPSEC_ROUTE_1"));
        boxed.adjust_friendship(&data, FriendshipEvent::Massage);
        assert_eq!(boxed.friendship, 56, "back where it was met, kept through the box");
    }

    /// AdjustFriendship gives sFriendshipEventDeltas' numbers for every event, in each band (below 100, 100 to 199, 200
    /// and over): the table of pokemon.c 1618-1630, entry by entry.
    #[test]
    fn each_event_gives_firered_s_numbers_per_band() {
        let data = Data::source();
        let table = [
            (FriendshipEvent::GrowLevel, [5, 3, 2]),
            (FriendshipEvent::Vitamin, [5, 3, 2]),
            (FriendshipEvent::BattleItem, [1, 1, 0]),
            (FriendshipEvent::LeagueBattle, [3, 2, 1]),
            (FriendshipEvent::LearnTmhm, [1, 1, 0]),
            (FriendshipEvent::Walking, [1, 1, 1]),
            (FriendshipEvent::Massage, [3, 3, 3]),
            (FriendshipEvent::FaintSmall, [-1, -1, -1]),
            (FriendshipEvent::FaintOutsideBattle, [-5, -5, -10]),
            (FriendshipEvent::FaintLarge, [-5, -5, -10]),
        ];
        for (event, deltas) in table {
            for (band, start) in [(0, 50u8), (1, 150), (2, 220)] {
                let mut m = mon(&data, start);
                m.adjust_friendship(&data, event);
                assert_eq!(i16::from(m.friendship), i16::from(start) + deltas[band], "{event:?}, band {band}");
            }
        }
    }

    /// The SOOTHE BELL and the LUXURY BALL change it in one place: x1.5 rounded down on a gain only, one more on a gain in a
    /// LUXURY BALL; never past 255 or below 0.
    #[test]
    fn the_soothe_bell_and_the_luxury_ball_modify_it_in_one_place() {
        let data = Data::source();
        let mut bell = mon(&data, 50);
        bell.held_item = data.ids["ITEM_SOOTHE_BELL"];
        bell.adjust_friendship(&data, FriendshipEvent::Massage);
        assert_eq!(bell.friendship, 54, "3 x 1.5 = 4");
        bell.adjust_friendship(&data, FriendshipEvent::FaintLarge);
        assert_eq!(bell.friendship, 49, "a loss is as it is");
        let mut luxury = mon(&data, 50);
        luxury.poke_ball = data.ids["ITEM_LUXURY_BALL"];
        luxury.adjust_friendship(&data, FriendshipEvent::Massage);
        assert_eq!(luxury.friendship, 54);
        luxury.adjust_friendship(&data, FriendshipEvent::FaintLarge);
        assert_eq!(luxury.friendship, 49);
        let mut top = mon(&data, 254);
        top.add_friendship(&data, 5);
        assert_eq!(top.friendship, 255);
        let mut low = mon(&data, 2);
        low.add_friendship(&data, -10);
        assert_eq!(low.friendship, 0);
        assert_eq!([3, 5, 2, -5].map(|d| soothe_bell_delta(d, true)), [4, 7, 3, -5]);
    }

    /// IsOtherTrainer (pokemon.c 5974-5990), the one test of "not the player's" (the experience rule, the Summary's OT, the Name Rater's
    /// refusal IsMonOTIDNotPlayers / IsMonOTNameNotPlayers, obedience): another number is another trainer; the same number with another
    /// name is too; a Pokemon with no name of its own carries the player's.
    #[test]
    fn not_the_players_is_the_c_s_test_of_number_and_name() {
        assert!(!is_other_trainer(5, None, 5, "RED"), "one the player caught");
        assert!(!is_other_trainer(5, Some("RED"), 5, "RED"), "same number, same name");
        assert!(is_other_trainer(5, Some("BLUE"), 5, "RED"), "same number, another name");
        assert!(is_other_trainer(6, None, 5, "RED"), "another number");
        assert!(is_other_trainer(1985, Some("REYLEY"), 5, "RED"), "REYLEY's MIMIEN");
    }

    /// No place outside the core rule writes a friendship number: every change goes through `adjust_friendship` (an event's
    /// numbers) or `add_friendship` (an item's own), which hold the SOOTHE BELL, the LUXURY BALL and the limits once.
    /// Searches the game's source, outside its tests, for an assignment to a `.friendship` field. (A `--check`'s starting value
    /// says so on its line.)
    #[test]
    fn no_place_outside_the_core_rule_writes_a_friendship_number() {
        let mut found = Vec::new();
        for entry in ["src", "app-base/src"].iter().flat_map(|d| std::fs::read_dir(d).unwrap()) {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            // The whole file outside its test items, wherever they stand (not only the code before the first one).
            for (n, line) in outside_tests(&text) {
                let line = line.trim();
                if line.starts_with("//") {
                    continue;
                }
                let Some(at) = line.find(".friendship") else { continue };
                let rest = line[at + ".friendship".len()..].trim_start();
                let writes = rest.starts_with("+=") || rest.starts_with("-=") || (rest.starts_with('=') && !rest.starts_with("==") && !rest.starts_with("=>"));
                // A battle Mon's copy of the party's value, set when it is made (`friendship = Some(..)`), is not a change.
                if writes && !rest.contains("Some(") && !line.contains("self.friendship = friendship.clamp(0, 255)") && !line.contains("a check's starting value") && !line.contains("friendship-source") {
                    found.push(format!("{}:{}: {line}", path.display(), n + 1));
                }
            }
        }
        assert!(found.is_empty(), "friendship written outside the core rule: {found:?}");
    }

    /// 0.10.0 (the player names himself): no string literal outside test items holds RED or BLUE as a word; a shown line
    /// takes State::player_name / rival_name. The one source of the defaults is marked name-source (the two consts
    /// above State). FireRed's name lists (the intro's RED, FIRE ...) are the import's data, not source.
    #[test]
    fn no_shown_line_names_the_player_or_the_rival_by_hand() {
        // The game's sources are in the library (src) and the base package (app-base/src).
        let mut found = Vec::new();
        for entry in ["src", "app-base/src"].iter().flat_map(|d| std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(d)).unwrap()) {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for (n, line) in outside_tests(&text) {
                // Allowed: the defaults' one source (name-source), nothing else.
                if line.contains("name-source") || line.trim_start().starts_with("//") {
                    continue;
                }
                // The string literals' contents: every second piece between quotes.
                let named = line.split('"').skip(1).step_by(2).any(|lit| lit.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|w| w == "RED" || w == "BLUE"));
                if named {
                    found.push(format!("{}:{}: {}", path.file_name().unwrap().to_string_lossy(), n + 1, line.trim()));
                }
            }
        }
        assert!(found.is_empty(), "a shown line names RED or BLUE by hand: {found:#?}");
    }

    /// The lines of a source file outside its test items, with their 0-based numbers: an item marked `#[cfg(test)]` (a
    /// `mod tests { .. }`, a test-only `fn`, a `use`) is passed over to its end, wherever it stands in the file.
    pub(crate) fn outside_tests(text: &str) -> Vec<(usize, &str)> {
        let mut out = Vec::new();
        // Inside a test item: its brace depth, and whether its body has opened yet.
        let mut skipping: Option<(i32, bool)> = None;
        // Inside a raw string of a test item: the `#`s that close it. Its braces and quotes are text.
        let mut raw = None;
        for (n, line) in text.lines().enumerate() {
            let Some((depth, opened)) = skipping else {
                if line.trim() == "#[cfg(test)]" {
                    skipping = Some((0, false));
                } else {
                    out.push((n, line));
                }
                continue;
            };
            let depth = depth + braces(line, &mut raw);
            let opened = opened || line.contains('{');
            // A body that closed, or an item with no body (`use ..;`), ends the test item.
            let ended = raw.is_none() && ((opened && depth <= 0) || (!opened && line.trim_end().ends_with(';')));
            skipping = (!ended).then_some((depth, opened));
        }
        out
    }

    /// The braces a line opens less those it closes, outside string and character literals and after no `//`. `raw`: the raw
    /// string open from a line before, by the count of its `#`s, and left so for the next.
    fn braces(line: &str, raw: &mut Option<usize>) -> i32 {
        let chars: Vec<char> = line.chars().collect();
        let (mut depth, mut in_str, mut i) = (0, false, 0);
        while i < chars.len() {
            let c = chars[i];
            if let Some(hashes) = *raw {
                if c == '"' && (1..=hashes).all(|k| chars.get(i + k) == Some(&'#')) {
                    *raw = None;
                    i += hashes;
                }
            } else if !in_str && c == 'r' && (i == 0 || chars[i - 1] == 'b' || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '_'))
                && chars[i + 1..].iter().find(|c| **c != '#') == Some(&'"') {
                let hashes = chars[i + 1..].iter().take_while(|c| **c == '#').count();
                *raw = Some(hashes);
                i += hashes + 1;
            } else if in_str {
                if c == '\\' {
                    i += 1;
                } else if c == '"' {
                    in_str = false;
                }
            } else if c == '"' {
                in_str = true;
            } else if c == '/' && chars.get(i + 1) == Some(&'/') {
                break;
            } else if c == '\'' && chars.get(i + 2) == Some(&'\'') {
                i += 2;
            } else if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
            }
            i += 1;
        }
        depth
    }

    /// The search sees game code after a test item, and none of the test item itself.
    #[test]
    fn the_search_covers_the_whole_file_outside_its_tests() {
        let text = "fn a() {}\n#[cfg(test)]\nfn helper() {\n    let s = \"}\";\n    x.friendship = 1;\n}\nfn b() { y.friendship = 2; }\n#[cfg(test)]\nuse z;\nfn c() {}\n#[cfg(test)]\nmod tests {\n    fn t() { '{'; }\n}\nfn d() {}\n#[cfg(test)]\nmod more {\n    const J: &str = r#\"{\"a\":1,\n        \"b\":[2]}}\"#;\n    fn t() {}\n}\nfn e() {}\n";
        let kept: Vec<&str> = outside_tests(text).into_iter().map(|(_, l)| l).collect();
        assert_eq!(kept, ["fn a() {}", "fn b() { y.friendship = 2; }", "fn c() {}", "fn d() {}", "fn e() {}"]);
    }
}

#[cfg(test)]
mod set_moves_tests {
    use super::*;

    /// Moves written whole take each one's full PP by its slot's PP UPs, an empty slot none: no move keeps the PP of
    /// the move that was there (a TACKLE with GROWL's 40 left over showed 40/35 in the team smoke's TM pictures).
    #[test]
    fn written_moves_have_their_own_full_pp() {
        let data = Data::source();
        let mut state = State::new(&data, 42, 1234);
        let id = |n: &str| data.ids[n];
        let mut mon = Pokemon::create(&data, &mut state.rng, id("SPECIES_BULBASAUR"), 10, 31, Some(0), OtId::Preset(99), state.trainer_id).unwrap();
        mon.set_moves(&data, [id("MOVE_GROWL"), id("MOVE_TACKLE"), 0, 0]);
        mon.pp_bonuses = 0b01 << 2;
        mon.set_moves(&data, [id("MOVE_TACKLE"), id("MOVE_GROWL"), id("MOVE_VINE_WHIP"), 0]);
        let base = |n: &str| data.moves[&id(n)].pp;
        assert_eq!(mon.pp, [base("MOVE_TACKLE"), data.max_pp(id("MOVE_GROWL"), mon.pp_bonuses, 1), base("MOVE_VINE_WHIP"), 0]);
        assert!(mon.pp[1] > base("MOVE_GROWL"), "slot 1's PP UP counts");
    }
}

#[cfg(test)]
mod box_name_tests {
    /// #167: a box's name is made in one place. No source line builds one (a BOX or Box and a number) but the two
    /// marked box-name-source in this file (FireRed's default and the old default replaced on load); every line that
    /// names a box reads PokemonStorage::name.
    #[test]
    fn a_box_s_name_is_made_in_one_place() {
        let quote = char::from(34);
        let patterns = [format!("{quote}bo{}", "x {"), format!("{quote}bo{}", "x{"), format!("to bo{}", "x {")];
        // The game's sources are in the library (src) and the base package (app-base/src).
        let mut found = Vec::new();
        for entry in ["src", "app-base/src"].iter().flat_map(|d| std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(d)).unwrap()) {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for (n, line) in text.lines().enumerate() {
                let lower = line.to_ascii_lowercase();
                if patterns.iter().any(|p| lower.contains(p.as_str())) && !line.contains("box-name-source") {
                    found.push(format!("{}:{}: {}", path.file_name().unwrap().to_string_lossy(), n + 1, line.trim()));
                }
            }
        }
        assert!(found.is_empty(), "a box's name built outside PokemonStorage::name: {found:?}");
        assert_eq!(super::PokemonStorage::default().name(0), "BOX1");
    }
}

#[cfg(test)]
mod players_work_tests {
    use super::*;

    /// An abandoned script goes back to the snapshot from when it began, but what the player did in a screen of his own inside it
    /// is kept: a Pokemon moved to a box stays there, and an item the script gave (its flag not yet set) is not kept.
    #[test]
    fn an_abandoned_script_keeps_the_players_screen_work_and_undoes_the_scripts() {
        let data = Data::source();
        let mut state = State::new(&data, 42, 1234);
        let mon = Pokemon::create(&data, &mut state.rng, data.ids["SPECIES_RATTATA"], 5, 31, Some(0), OtId::Player, state.trainer_id).unwrap();
        state.party.push(mon.clone());
        state.party.push(mon);
        let snapshot = state.clone();
        let mut snapshot_kept = snapshot.clone();
        // The script: gives an item, sets a flag a moment later and, between, opens the boxes: the player moves one to box 1.
        let potion = data.ids["ITEM_POTION"];
        let before = state.bag.pockets[0].iter().filter(|s| s.item == potion).map(|s| s.quantity).sum::<u16>();
        let State { bag, events, .. } = &mut state;
        assert!(bag.add(&data, events, potion, 3));
        let moved = state.party.pop().unwrap();
        state.storage.boxes[0][0] = Some(moved.into());
        state.events.flag_set(0x2a0);
        // The boxes close: his work goes into the snapshot. Then the player is stuck and the script is abandoned.
        snapshot_kept.keep_players_work(&state, PlayersScreen::Boxes);
        let abandoned = snapshot_kept;
        assert_eq!(abandoned.party.len(), 1, "the Pokemon he moved stays moved");
        assert!(abandoned.storage.boxes[0][0].is_some(), "and is in the box");
        assert!(!abandoned.events.flag_get(0x2a0), "what the script did is undone");
        assert_eq!(abandoned.bag.pockets[0].iter().filter(|s| s.item == potion).map(|s| s.quantity).sum::<u16>(), before, "the item the script gave is not kept");
        // Without the keep, the move would have been lost.
        assert_eq!(snapshot.party.len(), 2);
    }

    /// BR-1, BR-2: the Four Island Day Care and the egg flag are in the save with serde defaults. A save made before them has neither and
    /// loads with an empty Day Care and no egg; an empty one and a Pokemon that is no egg write nothing; an egg and a kept Pokemon round-trip.
    #[test]
    fn the_day_care_and_the_egg_flag_are_in_the_save_with_defaults() {
        let data = Data::source();
        let mut state = State::new(&data, 42, 1234);
        let mon = Pokemon::create(&data, &mut state.rng, data.ids["SPECIES_PIDGEY"], 5, 31, Some(0), OtId::Player, state.trainer_id).unwrap();
        state.party.push(mon.clone());
        let saved = serde_json::to_value(&state).unwrap();
        assert!(saved.get("day_care").is_none(), "an empty Day Care writes nothing");
        assert!(saved["party"][0].get("is_egg").is_none(), "a Pokemon that is no egg writes no flag");
        // A save from before them loads empty and no egg.
        let old: State = serde_json::from_value(saved).unwrap();
        assert!(old.day_care.is_unused() && old.day_care.mons.iter().all(Option::is_none) && !old.party[0].is_egg);
        // Two kept, an egg waiting and the counter running: all of it comes back, in the order of the slots.
        let mut egg = mon.clone();
        egg.is_egg = true;
        egg.friendship = 20;
        state.party.push(egg);
        state.day_care.mons = [Some(DayCareMon { mon: BoxPokemon::from(mon.clone()), steps: 7, mail: None }), None];
        state.day_care.mons[1] = Some(DayCareMon { mon: BoxPokemon::from(state.party[1].clone()), steps: 300, mail: None });
        state.day_care.offspring = 0x8123;
        state.day_care.step_counter = 99;
        let back: State = serde_json::from_value(serde_json::to_value(&state).unwrap()).unwrap();
        assert_eq!((back.day_care.offspring, back.day_care.step_counter), (0x8123, 99));
        assert_eq!(back.day_care.mons.iter().map(|m| m.as_ref().map(|m| (m.steps, m.mon.is_egg))).collect::<Vec<_>>(), [Some((7, false)), Some((300, true))]);
        assert!(back.party[1].is_egg && back.party[1].friendship == 20 && !back.party[0].is_egg);
        // An egg in the PC is still an egg, comes out with no HP, and a heal does not make it a fighter.
        let boxed = BoxPokemon::from(back.party[1].clone());
        assert!(boxed.is_egg);
        let out = boxed.into_pokemon(&data).unwrap();
        assert!(out.is_egg && out.hp == 0 && out.stats[0] > 0);
        let mut healed = back.clone();
        healed.party[1].hp = 0;
        healed.heal_party(&data).unwrap();
        assert_eq!((healed.party[0].hp > 0, healed.party[1].hp), (true, 0));
    }

    /// SwapMonMoveSlots (pokemon_summary_screen.c 3680): two slots trade move, PP and PP UP bits, in a party Pokemon and in a boxed one.
    #[test]
    fn swapping_two_move_slots_carries_their_pp_and_pp_ups() {
        let mut moves = [10, 20, 30, 40];
        let mut pp = [35, 12, 0, 25];
        // Slot 0 has one PP UP, slot 1 two, slot 3 three.
        let mut ups = 0b11_00_10_01;
        assert!(swap_move_slots(&mut moves, &mut pp, &mut ups, 0, 1));
        assert_eq!((moves, pp, ups), ([20, 10, 30, 40], [12, 35, 0, 25], 0b11_00_01_10), "move, PP and the two PP UP bits go together");
        assert!(swap_move_slots(&mut moves, &mut pp, &mut ups, 3, 0));
        assert_eq!((moves, pp, ups), ([40, 10, 30, 20], [25, 35, 0, 12], 0b10_00_01_11));
        let before = (moves, pp, ups);
        assert!(!swap_move_slots(&mut moves, &mut pp, &mut ups, 2, 2), "the same slot changes nothing");
        assert!(!swap_move_slots(&mut moves, &mut pp, &mut ups, 1, 4), "a slot past the four changes nothing");
        assert_eq!((moves, pp, ups), before);
        let data = Data::source();
        let mut rng = Rng { state: 5, calls: 0 };
        let mut mon = Pokemon::create(&data, &mut rng, data.ids["SPECIES_PIDGEY"], 20, 31, Some(0), OtId::Player, 1).unwrap();
        mon.moves = [10, 20, 30, 0];
        mon.pp = [3, 9, 1, 0];
        mon.pp_bonuses = 0b01;
        assert!(mon.swap_moves(0, 2));
        assert_eq!((mon.moves, mon.pp, mon.pp_bonuses), ([30, 20, 10, 0], [1, 9, 3, 0], 0b01_00_00));
    }
}

#[cfg(test)]
mod ot_gender_tests {
    use super::*;

    #[test]
    fn a_girl_s_pokemon_are_marked_as_a_girl_s() {
        let data = Data::source();
        for girl in [false, true] {
            let mut state = State::new(&data, 42, 1234);
            state.girl = girl;
            let mon = Pokemon::create(&data, &mut state.rng, data.ids["SPECIES_PIDGEY"], 5, 31, None, OtId::Player, state.trainer_id).unwrap();
            state.give_mon(&data, mon).unwrap();
            assert_eq!(state.party[0].ot_female, girl, "given or caught");
            let boxed: Pokemon = BoxPokemon::from(state.party[0].clone()).into_pokemon(&data).unwrap();
            assert_eq!(boxed.ot_female, girl, "through a box");
        }
    }

    #[test]
    fn a_traded_pokemon_keeps_its_own_trainer_s_gender() {
        let data = Data::source();
        let mut state = State::new(&data, 42, 1234);
        for (i, row) in data.in_game_trades.iter().enumerate() {
            let mon = Pokemon::from_in_game_trade(&data, &mut state.rng, i, 10, state.trainer_id).unwrap();
            assert_eq!(mon.ot_female, row.ot_female, "{}", row.key);
        }
    }
}
