//! Mega Evolution (design MEGA-evolution.md, step G2): the Mega Stones and the Key Stone as items, the change in a battle,
//! and what it keeps (MG-1 to MG-9, MG-11, MG-13, MG-15).
//!
//! The rule is one place. Which Pokemon can (`Battle::mega_form_for`), who does this turn (`Battle::mega_step`, called
//! where a turn's choices are known and before the first move: Showdown's megaEvo action, order 104 in sim/battle-queue.ts,
//! so before every move and after a switch, and the new Speed counts in the same turn), what changes (`Mon::mega_apply`),
//! and how a Pokemon that went out and came in again is Mega still (`come_back`). The form's numbers are Modern's table
//! (data/modern.json `mega_forms`, made by tools/import_modern.py from the pinned simulator's pokedex rows, the 15 Mega
//! Evolutions Let's Go has); the models are the importer's (`<kind>_mega`, tools/letsgo/import_letsgo_pokemon.py).
//!
//! References for every rule here: FireRed has no Mega Evolution, so Showdown's pinned source is the authority
//! (sim/battle-actions.ts canMegaEvo / runMegaEvo, 1927-1975; sim/battle-queue.ts 184-186 and 212-228;
//! data/items.ts charizarditex onTakeItem) and battler's test set (battler/tests, `mega_evolution`) the checklist.
use crate::battle::{self, Battle, Data, Mon};
use crate::show::ShowEvent;
use serde::Serialize;
use std::sync::OnceLock;

/// The Key Stone's item constant (a key item, MG-3).
pub const KEY_STONE: &str = "ITEM_KEY_STONE";
/// The Key Stone's number in the game's item table; the stones follow it in `KEYS` order (saves hold these numbers, so
/// a form added later takes a new number after the last and never moves one).
pub const KEY_STONE_ITEM: u16 = 400;
/// What a Mega Stone costs at the Indigo Plateau's seller (MG-12); the KEY STONE has no price. Half of it is what a shop would pay.
pub const STONE_PRICE: u32 = 3000;

/// The 15 Mega Evolutions of Let's Go, in the order that numbers their stones (KEY_STONE_ITEM + 1 + place).
pub const KEYS: [&str; 15] = [
    "venusaur_mega", "charizard_mega_x", "charizard_mega_y", "blastoise_mega", "beedrill_mega", "pidgeot_mega",
    "alakazam_mega", "slowbro_mega", "gengar_mega", "kangaskhan_mega", "pinsir_mega", "gyarados_mega", "aerodactyl_mega",
    "mewtwo_mega_x", "mewtwo_mega_y",
];

/// One Mega Evolution: its own key (the model's, `charizard_mega_x`), the kind it comes from, the stone that makes it and
/// its numbers (HP never changes, MG-6).
#[derive(Clone, Debug)]
pub struct Form {
    pub key: String,
    /// The kind's own key (`charizard`), as `Mon::kind_key` gives it.
    pub kind_key: String,
    pub stone: String,
    pub stone_name: String,
    pub types: [u8; 2],
    /// HP, Attack, Defense, Speed, Sp. Atk, Sp. Def.
    pub base: [u16; 6],
    /// The ability's name as the simulator writes it ("Tough Claws").
    pub ability: String,
    pub height_m: f32,
    pub weight_kg: f32,
    /// What follows "MEGA <KIND>" in the form's name ("" or "X").
    pub suffix: String,
}

impl Form {
    /// The name the two lines say (MG-11): "MEGA CHARIZARD X".
    pub fn shown_name(&self, kind_name: &str) -> String {
        let mega = format!("MEGA {}", kind_name.to_uppercase());
        if self.suffix.is_empty() { mega } else { format!("{mega} {}", self.suffix) }
    }
    /// The weight in hectograms, as the battle data's species rows hold it (LOW KICK's table).
    pub fn weight_hg(&self) -> u64 {
        (self.weight_kg * 10.0).round() as u64
    }
}

/// Every form, in `KEYS` order, from Modern's table.
pub fn forms() -> &'static [Form] {
    static FORMS: OnceLock<Vec<Form>> = OnceLock::new();
    FORMS.get_or_init(|| {
        let table = &battle::modern_table()["mega_forms"];
        KEYS.iter()
            .filter_map(|key| {
                let row = table.get(*key)?;
                let types = row["types"].as_array()?;
                let base = row["base_stats"].as_array()?;
                let forme = row["forme"].as_str()?;
                Some(Form {
                    key: (*key).to_string(),
                    kind_key: row["kind"].as_str()?.trim_start_matches("SPECIES_").to_lowercase(), // kind-key-source: Modern's table names it, no Pokemon name goes through here
                    stone: row["stone"].as_str()?.to_string(),
                    stone_name: row["stone_name"].as_str()?.to_string(),
                    types: [types[0].as_u64()? as u8, types[1].as_u64()? as u8],
                    base: std::array::from_fn(|i| base[i].as_u64().unwrap_or(0) as u16),
                    ability: row["ability"].as_str()?.to_string(),
                    height_m: row["height_m"].as_f64()? as f32,
                    weight_kg: row["weight_kg"].as_f64()? as f32,
                    suffix: forme.strip_prefix("Mega").unwrap_or("").trim_start_matches('-').to_string(),
                })
            })
            .collect()
    })
}

/// A form by its key.
pub fn form_named(key: &str) -> Option<&'static Form> {
    forms().iter().find(|f| f.key == key)
}

/// The form a Pokemon of `kind_key` makes holding `item` (an ITEM_ id): MG-9, the stone decides (Charizard and Mewtwo have two).
pub fn form_for(kind_key: &str, item: &str) -> Option<&'static Form> {
    forms().iter().find(|f| f.kind_key == kind_key && f.stone == item)
}

/// A Mega Stone's constant ("ITEM_VENUSAURITE"), or None for any other item.
pub fn is_stone(item: &str) -> bool {
    forms().iter().any(|f| f.stone == item)
}

/// MG-8 (data/items.ts: every stone's onTakeItem is `!item.megaStone[source.baseSpecies.baseSpecies]`): the Pokemon holds the
/// stone of its own kind, so THIEF, COVET, KNOCK OFF and TRICK leave it; the same stone on another kind is an ordinary held item.
pub fn item_locked(m: &Mon) -> bool {
    m.held_item.as_deref().is_some_and(|item| form_for(&m.kind_key(), item).is_some())
}

/// The weight, in hectograms, a Mega Evolution has (MG-6); None for a Pokemon that is not Mega.
pub fn weight_hg(m: &Mon) -> Option<u64> {
    form_named(m.mega.as_deref()?).map(Form::weight_hg)
}

/// The rows the game's item table gains (core::Data::source): the KEY STONE in the KEY ITEMS pocket and the 15 stones in
/// ITEMS, each with a number above FireRed's last (374), its name and a line written for this game (FireRed's style:
/// three lines, 36 characters at most; no game's text). Nothing else about them: held, a stone has no FireRed hold effect
/// (the rule above reads the item itself).
pub fn add_items(data: &mut crate::core::Data) -> Result<(), String> {
    let rows: Vec<(u16, String, String, String, bool)> = std::iter::once((
        KEY_STONE_ITEM,
        KEY_STONE.to_string(),
        "KEY STONE".to_string(),
        "A key item. Its owner can make a\\nholder of its own stone MEGA\\nEVOLVE once in a battle.".to_string(),
        true,
    ))
    .chain(forms().iter().enumerate().map(|(i, f)| {
        let kind = f.kind_key.to_uppercase();
        let line = format!("A stone for {kind} to hold.\\nWith the KEY STONE, it can MEGA\\nEVOLVE in a battle.");
        (KEY_STONE_ITEM + 1 + i as u16, f.stone.clone(), f.stone_name.clone(), line, false)
    }))
    .collect();
    for (number, constant, name, line, key) in rows {
        if let Some(taken) = data.items.get(&number) {
            return Err(format!("{constant}: number {number} is {:?}'s", taken.fields.get("itemId")));
        }
        if data.ids.insert(constant.clone(), number).is_some() {
            return Err(format!("{constant}: already a constant"));
        }
        let row = serde_json::json!({
            "pocket": if key { "POCKET_KEY_ITEMS" } else { "POCKET_ITEMS" },
            "english": name, "itemId": constant, "price": if key { 0 } else { STONE_PRICE }, "holdEffect": "HOLD_EFFECT_NONE", "holdEffectParam": 0,
            "description_english": line, "importance": u8::from(key), "registrability": 0,
            "type": "ITEM_TYPE_BAG_MENU", "fieldUseFunc": "FieldUseFunc_OakStopsYou", "battleUsage": 0,
            "battleUseFunc": "NULL", "secondaryId": 0,
        });
        data.items.insert(number, serde_json::from_value(row).map_err(|e| format!("{constant}: {e}"))?);
    }
    Ok(())
}

/// What the battle keeps of a Pokemon that Mega Evolved (MG-5): which Pokemon of the party it was (its personality and
/// kind), the form, and what the change made, so a Pokemon sent out again is Mega again at once.
#[derive(Clone, Debug, Serialize)]
pub struct Record {
    pub personality: u32,
    pub species: String,
    pub form: String,
    pub stats: [u16; 6],
    pub types: [u8; 2],
    pub ability: u8,
}

/// A battle's Mega Evolution state, one per side (0 the player's, 1 the other side's).
#[derive(Clone, Debug, Default, Serialize)]
pub struct MegaState {
    /// MG-1: the Mega Evolution rules row (on in Modern, off in FireRed original). Off: nobody Mega Evolves and stones do nothing.
    pub rule: bool,
    /// The side has a Key Stone: the player's, from the bag; the other side's, given by the trainer logic (MG-13b: when the
    /// player has one and the trainer has a Pokemon holding its stone). A wild Pokemon never has one.
    pub key_stone: [bool; 2],
    /// MG-5: the side has Mega Evolved in this battle (one Mega Evolution per trainer per battle).
    pub used: [bool; 2],
    /// The player pressed MEGA EVOLUTION for this turn's move (MG-4); cleared with the turn.
    pub choice: [bool; 2],
    /// Who Mega Evolved on each side, for a Pokemon that goes out and comes in again.
    pub evolved: [Option<Record>; 2],
    /// The names the two lines say: the trainer of each side ("RED"; the other side's trainer's name).
    pub trainer: [String; 2],
}

/// The suffix a form's shiny model's key has (`charizard_mega_x_shiny`): the model catalog holds the manifest's `shiny_file` under it.
pub const SHINY: &str = "_shiny";

impl Mon {
    /// SH-1: core's one shiny test (FireRed's IsShinyOtIdPersonality under the rules' odds) on this battler's own ids.
    pub fn is_shiny(&self) -> bool {
        crate::core::is_shiny(self.ot_id, self.personality)
    }
    /// The model key the Pokemon wears beyond its kind's own: its Mega Evolution's (`charizard_mega_x`), else a shiny Pokemon's
    /// own kind (`pikachu`): each with the shiny suffix when it is shiny (SH-3), None for a Pokemon that is neither.
    pub fn form_key(&self) -> Option<String> {
        let shiny = self.is_shiny();
        let key = match (&self.mega, self.castform) {
            (Some(key), _) => key.clone(),
            (None, look @ 1..=3) => crate::fr_forms::castform::Look::from_number(look).key().to_string(),
            // FireRed's own forms (fr_forms): an UNOWN's letter, DEOXYS's ATTACK Forme. A missing model falls back to the kind's.
            (None, _) if self.species.eq_ignore_ascii_case("unown") => crate::fr_forms::unown::key(crate::fr_forms::unown::letter(self.personality)),
            (None, _) if self.species.eq_ignore_ascii_case("deoxys") => crate::fr_forms::deoxys::KEY.to_string(),
            (None, _) if shiny => self.kind_key(),
            (None, _) => return None,
        };
        Some(if shiny { format!("{key}{SHINY}") } else { key })
    }
    /// The key its model is drawn with in a battle, without the shiny suffix: the form's (FireRed's DEOXYS is `deoxys_attack`, an UNOWN's letter
    /// `unown_c`, a Mega's, CASTFORM's look) else the kind's own. What the Brilliant Diamond kinds check (`--battle-looks-kind`) looks for.
    pub fn model_key(&self) -> String {
        let key = self.form_key().unwrap_or_else(|| self.kind_key());
        key.strip_suffix(SHINY).map_or(key.clone(), str::to_string)
    }
    /// The key of FireRed's picture this battler stands as when its look has no model (battle_stage::battle_boards, billboard::battle_file;
    /// the shiny colours are the picture's own pair): FireRed's own forms by their keys (CASTFORM's look, an UNOWN's letter, DEOXYS's ATTACK
    /// Forme), as tools/import_battle_art.py's forms_art names their pictures; else its kind's. A Mega Evolution is its kind's: FireRed has no
    /// picture of one.
    pub fn picture_key(&self) -> String {
        match (&self.mega, self.form_key()) {
            (None, Some(key)) => key.strip_suffix(SHINY).map_or(key.clone(), str::to_string),
            _ => self.kind_key(),
        }
    }
    /// MG-6 (Showdown formeChange, sim/pokemon.ts 1449): the stats other than HP from the form's base stats with the Pokemon's
    /// own IVs, EVs, level and nature; the types; the ability (by its number in the game's table); HP, its current value,
    /// level, moves, PP, status and stat stages stay. Returns the Record the battle keeps.
    pub fn mega_apply(&mut self, form: &Form, natures: &[[i16; 5]], ability: u8) -> Record {
        for i in 1..6 {
            let n = (2 * form.base[i] + self.ivs[i] + self.evs[i] / 4) * self.level / 100;
            let modifier = natures.get((self.personality % 25) as usize).map_or(0, |n| n[i - 1]);
            self.stats[i] = ((n + 5) as i32 * (100 + 10 * i32::from(modifier)) / 100) as u16;
        }
        self.types = form.types;
        self.ability = ability;
        self.poison_immune = ability == 17 || form.types.contains(&3) || form.types.contains(&8);
        self.mega = Some(form.key.clone());
        Record { personality: self.personality, species: self.species.clone(), form: form.key.clone(), stats: self.stats, types: self.types, ability }
    }
}

/// An ability's number in the engine's table by the simulator's name ("Tough Claws" is ABILITY_TOUGH_CLAWS).
fn ability_number(name: &str) -> Result<u8, String> {
    let all = crate::engine::active().ok_or("The battle data could not be loaded.")?;
    let id = format!("ABILITY_{}", name.to_uppercase().replace([' ', '-'], "_"));
    all.abilities.iter().position(|a| *a == id).map(|n| n as u8).ok_or_else(|| format!("{name}: not an ability of the battle data"))
}

/// MG-5 at the place every coming in goes through (`Battle::enter`): the Pokemon that Mega Evolved is Mega again, with the
/// numbers its change made. Nothing is said and shown: it is not a new Mega Evolution.
pub fn come_back(b: &mut Battle, side: usize) {
    let Some(record) = b.mega.evolved[battle::side_of(side)].clone() else { return };
    let m = &mut b.mons[side];
    if m.mega.is_some() || m.hp == 0 || m.personality != record.personality || m.species != record.species {
        return;
    }
    m.stats[1..].copy_from_slice(&record.stats[1..]);
    (m.types, m.ability, m.mega) = (record.types, record.ability, Some(record.form));
    m.poison_immune = m.ability == 17 || m.types.contains(&3) || m.types.contains(&8);
}

impl Battle {
    /// MG-1: the rules row, given by the field as a battle starts (a test sets it as it needs).
    pub fn set_mega_rule(&mut self, on: bool) {
        self.mega.rule = on;
    }
    /// The Key Stone of the player's side (its bag has one), given by the field as a battle starts.
    pub fn set_key_stone(&mut self, side: usize, has: bool) {
        self.mega.key_stone[battle::side_of(side)] = has;
    }
    /// 0.17.0 (MG-13): the other side is a trainer whose team holds a stone (mega_teams): it has a Key Stone, and its name is the one
    /// the two lines say ("GIOVANNI's KANGASKHANITE is reacting to GIOVANNI's KEY STONE!").
    pub fn set_mega_opponent(&mut self, name: &str) {
        self.mega.key_stone[1] = true;
        self.mega.trainer[1] = name.to_string();
    }
    /// Whether the other side has a Key Stone (a trainer of mega_teams).
    pub fn mega_opponent_has_key_stone(&self) -> bool {
        self.mega.key_stone[1]
    }
    /// The Mega Evolution this side's Pokemon in battle can make now (MG-4): the rule is on, the side has a Key Stone and has
    /// not Mega Evolved in this battle (MG-5), the Pokemon stands, is not Mega already and holds the stone of its own kind
    /// (MG-9: that stone decides the form). Wild Pokemon never do (MG-13e). A double battle is not on the rule yet.
    pub fn mega_form_for(&self, side: usize) -> Option<&'static Form> {
        let s = battle::side_of(side);
        let m = self.mons.get(side)?;
        let allowed = self.mega.rule && self.mega.key_stone[s] && !self.mega.used[s] && !self.double && !(s == 1 && self.is_wild);
        if !allowed || m.hp == 0 || m.mega.is_some() || self.winner.is_some() {
            return None;
        }
        form_for(&m.kind_key(), m.held_item.as_deref()?)
    }
    /// The player's MEGA EVOLUTION button (MG-4): the form the Pokemon in battle would take, shown while it is on offer.
    pub fn mega_offer(&self) -> Option<&'static Form> {
        self.mega_form_for(0)
    }
    /// The button's state: pressing it lights it, choosing a move confirms (MG-4); pressing it again puts it out.
    pub fn mega_choose(&mut self, on: bool) {
        self.mega.choice[0] = on && self.mega_offer().is_some();
    }
    /// The start of a turn (MG-4, sim/battle-queue.ts megaEvo order 104): the sides that Mega Evolve this turn, the player's
    /// when the button is lit, the trainer's when its Pokemon holds its stone (MG-13e: on the first turn it is out), the
    /// quicker first (a tie by a draw), each with its scene. The new Speed counts in the same turn (the caller reads it after).
    /// "Quicker" is the action speed every action of the turn is ordered by (battle-queue.ts 275 getActionSpeed, battle.ts 2714,
    /// pokemon.ts 662-670): the speed with TAILWIND, then TRICK ROOM's (10000 - speed) % 8192, so under TRICK ROOM the slower side goes first.
    pub fn mega_step(&mut self, data: &Data) -> Result<(), String> {
        let ready = |b: &Battle, side: usize| b.mega_form_for(side).is_some() && (side == 1 || b.mega.choice[0]);
        let mut order: Vec<usize> = (0..2).filter(|&s| ready(self, s)).collect();
        self.mega.choice = [false; 2];
        if order.len() == 2 {
            let weather = if self.mons.iter().any(|m| m.hp != 0 && matches!(m.ability, 13 | 77)) { 0 } else { self.weather };
            let speed = |b: &Battle, s: usize| b.action_speed(battle::strike_speed(&b.mons[s], weather, None, b.random_turn, b.modern_status, b.tailwind_on(s)));
            let (s0, s1) = (speed(self, 0), speed(self, 1));
            let second_first = if s0 == s1 { self.rng.next() & 1 != 0 } else { s1 > s0 };
            if second_first {
                order.reverse();
            }
        }
        for side in order {
            self.mega_evolve(side, data)?;
        }
        Ok(())
    }
    /// runMegaEvo (sim/battle-actions.ts 1956): the two lines of MG-11 with the scene between them, the change, then the new
    /// ability's own start (Showdown formeChange sets the ability and runs its Start: TRACE traces, DROUGHT brings the sun).
    pub fn mega_evolve(&mut self, side: usize, data: &Data) -> Result<(), String> {
        let Some(form) = self.mega_form_for(side) else { return Ok(()) };
        let s = battle::side_of(side);
        let ability = ability_number(&form.ability)?;
        let who = self.name_with_prefix(side);
        let trainer = if self.mega.trainer[s].is_empty() {
            if s == 0 { self.owner.as_ref().map_or(crate::core::DEFAULT_PLAYER_NAME.to_string(), |(_, n)| n.clone()) } else { "the TRAINER".to_string() }
        } else {
            self.mega.trainer[s].clone()
        };
        let all = crate::engine::active().ok_or("The battle data could not be loaded.")?;
        let stone = self.mons[side].held_item_name.to_uppercase();
        let stone = if stone.is_empty() { form.stone_name.clone() } else { stone };
        let react = crate::engine::text_of(all, "STRINGID_MODERN_MEGA_REACT", &[("{B_ATK_NAME_WITH_PREFIX}", &who), ("{B_BUFF1}", &stone), ("{B_BUFF2}", &trainer)])
            .ok_or("the line STRINGID_MODERN_MEGA_REACT is not in the added lines")?;
        self.say(react, Some("STRINGID_MODERN_MEGA_REACT"));
        // The scene between the two lines: the stones glow, the sphere, the new model (director and stage).
        self.show(ShowEvent::MegaEvolve { side: side as u8, key: form.key.clone(), shiny: self.mons[side].is_shiny() });
        let record = self.mons[side].mega_apply(form, &data.natures, ability);
        // formeChange runs setSpecies, which sets weighthg from the new form (sim/pokemon.ts): AUTOTOMIZE's loss is gone.
        self.autotomized[side] = 0;
        self.mega.evolved[s] = Some(record);
        self.mega.used[s] = true;
        let kind = self.mons[side].species.clone();
        let done = crate::engine::text_of(all, "STRINGID_MODERN_MEGA_DONE", &[("{B_ATK_NAME_WITH_PREFIX}", &who), ("{B_BUFF1}", &form.shown_name(&kind))])
            .ok_or("the line STRINGID_MODERN_MEGA_DONE is not in the added lines")?;
        self.say(done, Some("STRINGID_MODERN_MEGA_DONE"));
        crate::engine::start_ability(self, all, side)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> (Data, &'static crate::battle_data::BattleData) {
        crate::engine::set_modern(true);
        (Data::source(), crate::engine::active().expect("the battle data"))
    }
    /// A battler of `kind` at `level` (IVs 31, no EVs, a neutral nature), holding `stone` when given, with the named moves.
    fn mon(d: &Data, all: &crate::battle_data::BattleData, kind: &str, level: u16, stone: Option<&str>, moves: &[&str]) -> Mon {
        let index = d.species.iter().position(|s| s.name == kind).unwrap_or_else(|| panic!("{kind}"));
        let mut m = Mon::create_at_level(d, index, level, [31; 6], [0; 6], 0).unwrap();
        m.moves = moves.iter().map(|s| s.to_string()).collect();
        m.pp = moves.iter().map(|s| all.moves[*s].pp as u8).collect();
        if let Some(stone) = stone {
            m.held_item = Some(stone.to_string());
            m.held_item_name = stone.trim_start_matches("ITEM_").replace('_', " ");
        }
        m
    }
    /// A trainer's battle under the Mega Evolution rule, the player with a Key Stone.
    fn fight(a: Mon, b: Mon) -> Battle {
        let (d, _) = data();
        let mut battle = Battle::new(&d, 3);
        battle.is_wild = false;
        battle.flags = 3;
        battle.mons[0] = a;
        battle.mons[1] = b;
        battle.mega.rule = true;
        battle.mega.key_stone[0] = true;
        battle
    }
    fn said(b: &Battle) -> Vec<String> {
        b.show_events().iter().filter_map(|e| if let ShowEvent::Line { text, .. } = e { Some(text.clone()) } else { None }).collect()
    }

    /// MG-2, MG-3: the 15 forms are Let's Go's, each with its own stone and the stone's item row in the Bag's tables; every form
    /// is its kind's base stats plus 100 (the games' own rule for a Mega Evolution), HP the same.
    #[test]
    fn the_fifteen_forms_and_their_stones_are_the_games() {
        assert_eq!(forms().len(), 15);
        let core = crate::core::Data::source();
        let key = core.ids[KEY_STONE];
        assert_eq!((key, core.items[&key].pocket.as_str()), (KEY_STONE_ITEM, "POCKET_KEY_ITEMS"));
        for (i, f) in forms().iter().enumerate() {
            let kind_name = f.kind_key.to_uppercase();
            let base = battle::modern_base(&kind_name).unwrap_or_else(|| panic!("{kind_name}"));
            assert_eq!(f.base[0], base[0], "{}: HP never changes", f.key);
            assert_eq!(f.base.iter().sum::<u16>(), base.iter().sum::<u16>() + 100, "{}", f.key);
            let stone = core.ids[&f.stone];
            assert_eq!((stone, core.items[&stone].pocket.as_str()), (KEY_STONE_ITEM + 1 + i as u16, "POCKET_ITEMS"), "{}", f.key);
            assert_eq!(core.items[&stone].fields["english"], f.stone_name.as_str());
        }
        // MG-9: the stone decides Charizard's and Mewtwo's.
        assert_eq!(form_for("charizard", "ITEM_CHARIZARDITE_X").unwrap().key, "charizard_mega_x");
        assert_eq!(form_for("charizard", "ITEM_CHARIZARDITE_Y").unwrap().key, "charizard_mega_y");
        assert_eq!(form_for("mewtwo", "ITEM_MEWTWONITE_Y").unwrap().key, "mewtwo_mega_y");
        assert!(form_for("pidgey", "ITEM_CHARIZARDITE_X").is_none(), "a wrong kind's stone is an ordinary item");
        assert!(form_for("charizard", "ITEM_VENUSAURITE").is_none());
    }

    /// MG-4, MG-6, MG-11 (Showdown runMegaEvo / formeChange): the button's turn: both lines in order with the scene between,
    /// types, ability and stats of the form (a level 50, perfect-IV, neutral CHARIZARD X: 150 ATTACK, 131 DEFENSE, 120 SPEED, as
    /// the simulator's calculator gives), HP, level, moves and PP unchanged, the party Pokemon never touched.
    #[test]
    fn the_button_evolves_before_the_move_and_changes_what_mg6_says() {
        let (d, all) = data();
        let zard = mon(&d, all, "Charizard", 50, Some("ITEM_CHARIZARDITE_X"), &["MOVE_SCRATCH"]);
        let before = (zard.stats, zard.hp, zard.level, zard.moves.clone(), zard.pp.clone());
        let mut b = fight(zard, mon(&d, all, "Venusaur", 50, None, &["MOVE_SPLASH"]));
        assert_eq!(b.mega_offer().map(|f| f.key.as_str()), Some("charizard_mega_x"));
        b.mega_choose(true);
        b.play(&d, 0).unwrap();
        let m = &b.mons[0];
        assert_eq!(m.mega.as_deref(), Some("charizard_mega_x"));
        assert_eq!((m.types, m.stats[0], m.hp.min(1), m.level, &m.moves), ([10, 16], before.0[0], 1, before.2, &before.3));
        assert_eq!([m.stats[1], m.stats[2], m.stats[3]], [150, 131, 120]);
        assert_eq!(all.abilities[usize::from(m.ability)], "ABILITY_TOUGH_CLAWS");
        let events = b.show_events();
        let at = |f: &dyn Fn(&ShowEvent) -> bool| events.iter().position(|e| f(e)).unwrap_or_else(|| panic!("{events:#?}"));
        let react = at(&|e| matches!(e, ShowEvent::Line { id: Some(id), .. } if id == "STRINGID_MODERN_MEGA_REACT"));
        let scene = at(&|e| matches!(e, ShowEvent::MegaEvolve { side: 0, key, .. } if key == "charizard_mega_x"));
        let done = at(&|e| matches!(e, ShowEvent::Line { id: Some(id), .. } if id == "STRINGID_MODERN_MEGA_DONE"));
        let used = at(&|e| matches!(e, ShowEvent::Line { text, .. } if text.contains("used SCRATCH")));
        assert!(react < scene && scene < done && done < used, "{events:#?}");
        assert!(said(&b)[react].contains("CHARIZARDITE X is reacting to RED's KEY STONE") || said(&b)[react].contains("KEY STONE!"), "{:?}", said(&b));
        assert!(said(&b).iter().any(|l| l == "CHARIZARD has Mega Evolved into MEGA CHARIZARD X!"), "{:?}", said(&b));
        // MG-5: once pressed it is spent for the battle.
        assert!(b.mega_offer().is_none() && b.mega.used[0]);
    }

    /// 0.24.0 (MG-9): a MEWTWO holding MEWTWONITE X Mega Evolves into MEGA MEWTWO X (PSYCHIC and FIGHTING, STEADFAST) and holding
    /// MEWTWONITE Y into MEGA MEWTWO Y (PSYCHIC, INSOMNIA): the numbers of the pinned data for a level 50, perfect-IV, neutral MEWTWO
    /// (ATTACK, DEFENSE, SPEED: 210, 120, 150 and 170, 90, 160), HP unchanged.
    #[test]
    fn mewtwo_holding_each_stone_mega_evolves_into_its_own_form() {
        let (d, all) = data();
        for (stone, key, shown, types, stats, ability) in [
            ("ITEM_MEWTWONITE_X", "mewtwo_mega_x", "MEGA MEWTWO X", [14u8, 1], [210u16, 120, 150], "ABILITY_STEADFAST"),
            ("ITEM_MEWTWONITE_Y", "mewtwo_mega_y", "MEGA MEWTWO Y", [14, 14], [170, 90, 160], "ABILITY_INSOMNIA"),
        ] {
            let mewtwo = mon(&d, all, "Mewtwo", 50, Some(stone), &["MOVE_SCRATCH"]);
            let hp = mewtwo.stats[0];
            let mut b = fight(mewtwo, mon(&d, all, "Venusaur", 50, None, &["MOVE_SPLASH"]));
            assert_eq!(b.mega_offer().map(|f| f.key.as_str()), Some(key), "{stone}");
            b.mega_choose(true);
            b.play(&d, 0).unwrap();
            let m = &b.mons[0];
            assert_eq!(m.mega.as_deref(), Some(key));
            assert_eq!((m.types, m.stats[0]), (types, hp), "{key}");
            assert_eq!([m.stats[1], m.stats[2], m.stats[3]], stats, "{key}");
            assert_eq!(all.abilities[usize::from(m.ability)], ability, "{key}");
            assert!(said(&b).iter().any(|l| l == &format!("MEWTWO has Mega Evolved into {shown}!")), "{:?}", said(&b));
        }
        // The other stone's form is never reached: Y's stone on a MEWTWO is not X's form and a non-MEWTWO's stone is an ordinary item.
        assert_eq!(form_for("mewtwo", "ITEM_MEWTWONITE_X").unwrap().key, "mewtwo_mega_x");
        assert!(form_for("mewtwo", "ITEM_CHARIZARDITE_X").is_none() && form_for("charizard", "ITEM_MEWTWONITE_X").is_none());
    }

    /// MG-4 (Showdown battle-queue.ts: Mega Evolution is order 104, before every move, and the Pokemon's new Speed counts in the
    /// same turn): a BEEDRILL that is slower than a level 50 PIDGEOT moves first in the turn it Mega Evolves, and last in the
    /// same turn without the button.
    #[test]
    fn the_new_speed_counts_in_the_same_turn() {
        let (d, all) = data();
        let run = |press: bool| {
            let mut b = fight(mon(&d, all, "Beedrill", 50, Some("ITEM_BEEDRILLITE"), &["MOVE_TACKLE"]), mon(&d, all, "Pidgeot", 50, None, &["MOVE_TACKLE"]));
            (b.mons[0].stats[3], b.mons[1].stats[3]) = (95, 105);
            b.mega_choose(press);
            b.play(&d, 0).unwrap();
            b.used.first().map(|u| u.1).unwrap()
        };
        assert_eq!(run(true), 0, "the Mega Evolved BEEDRILL (SPEED 150) moves first");
        assert_eq!(run(false), 1, "the same BEEDRILL (SPEED 95) moves second");
    }

    /// MG-4 with TAILWIND and TRICK ROOM: when both sides Mega Evolve, the order is the action speed's (pokemon.ts 662-670). A BEEDRILL at
    /// SPEED 95 and the foe's PIDGEOT at 105, both holding their stones:
    /// - no room: 105 against 95, PIDGEOT first;
    /// - TRICK ROOM: (10000 - 95) % 8192 = 1713 against (10000 - 105) % 8192 = 1703, BEEDRILL first;
    /// - TAILWIND on the player's side: BEEDRILL's 95 x 2 = 190 (modify(95, 8192/4096)) against 105, BEEDRILL first;
    /// - TAILWIND and TRICK ROOM: (10000 - 190) % 8192 = 1618 against 1703, PIDGEOT first.
    #[test]
    fn both_sides_mega_evolve_in_the_order_of_the_action_speed() {
        let (d, all) = data();
        let run = |trick_room: bool, tailwind: bool| {
            let mut b = fight(mon(&d, all, "Beedrill", 50, Some("ITEM_BEEDRILLITE"), &["MOVE_TACKLE"]), mon(&d, all, "Pidgeot", 50, Some("ITEM_PIDGEOTITE"), &["MOVE_TACKLE"]));
            b.mega.key_stone[1] = true;
            (b.mons[0].stats[3], b.mons[1].stats[3]) = (95, 105);
            b.trick_room_turns = if trick_room { 5 } else { 0 };
            b.tailwind_turns[0] = if tailwind { 4 } else { 0 };
            b.mega_choose(true);
            b.play(&d, 0).unwrap();
            b.show_events().iter().filter_map(|e| if let ShowEvent::MegaEvolve { side, .. } = e { Some(*side) } else { None }).collect::<Vec<u8>>()
        };
        assert_eq!(run(false, false), [1, 0]);
        assert_eq!(run(true, false), [0, 1]);
        assert_eq!(run(false, true), [0, 1]);
        assert_eq!(run(true, true), [1, 0]);
    }

    /// MG-5: one Mega Evolution per trainer per battle; it lasts through a switch out and in, and the Pokemon that comes back is
    /// Mega with the same numbers; a second Pokemon holding its stone gets no prompt; the party Pokemon's own stats stay.
    #[test]
    fn one_per_battle_and_it_lasts_through_a_switch() {
        let (d, all) = data();
        let mut b = fight(mon(&d, all, "Pinsir", 40, Some("ITEM_PINSIRITE"), &["MOVE_TACKLE"]), mon(&d, all, "Rattata", 40, None, &["MOVE_SPLASH"]));
        let ordinary = b.mons[0].clone();
        b.came_in[0] = Some(ordinary.clone());
        b.mega_choose(true);
        b.play(&d, 0).unwrap();
        let evolved = b.mons[0].clone();
        assert_eq!(evolved.mega.as_deref(), Some("pinsir_mega"));
        // Out, a Pokemon that holds its stone too comes in: no prompt (the trainer has spent it).
        let second = mon(&d, all, "Venusaur", 40, Some("ITEM_VENUSAURITE"), &["MOVE_TACKLE"]);
        let left = b.mons[0].left_field(b.came_in[0].as_ref().unwrap());
        assert!(left.mega.is_none(), "what goes back to the party is its own kind");
        b.enter(0, second);
        assert!(b.mega_offer().is_none());
        // And back in: Mega again, with what its change made, with nothing said.
        let lines = b.log.len();
        b.enter(0, left);
        let back = &b.mons[0];
        assert_eq!((back.mega.as_deref(), back.types, back.ability, back.stats[1..].to_vec()), (Some("pinsir_mega"), evolved.types, evolved.ability, evolved.stats[1..].to_vec()));
        assert_ne!(back.stats[1], ordinary.stats[1]);
        assert_eq!(b.log.len(), lines);
        // The party Pokemon's own record takes none of it.
        let core = crate::core::Data::source();
        let mut rng = crate::core::Rng { state: 1, calls: 0 };
        let mut party = crate::core::Pokemon::create(&core, &mut rng, 127, 40, 31, Some(0), crate::core::OtId::Player, 1).unwrap();
        let own = party.stats;
        b.mons[0].sync_to_pokemon(&mut party);
        assert_eq!(party.stats, own);
    }

    /// MG-8 (data/items.ts: onTakeItem is false for a stone held by its own kind): THIEF, COVET and KNOCK OFF leave it, and
    /// TRICK fails; the same stone on another kind is an ordinary item and is taken.
    #[test]
    fn a_stone_stays_with_its_own_kind() {
        let (d, all) = data();
        let rolls = || battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("crit".to_string(), serde_json::json!(false)), ("damage".to_string(), serde_json::json!("high"))]));
        for (mv, kind) in [("MOVE_THIEF", "Venusaur"), ("MOVE_COVET", "Venusaur"), ("MOVE_KNOCK_OFF", "Venusaur"), ("MOVE_THIEF", "Pidgey"), ("MOVE_KNOCK_OFF", "Pidgey")] {
            let mut b = fight(mon(&d, all, "Rattata", 30, None, &[mv]), mon(&d, all, kind, 30, Some("ITEM_VENUSAURITE"), &["MOVE_SPLASH"]));
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            rolls();
            crate::engine::run_move(&mut b, all, 0, 0).unwrap();
            let _ = battle::untell();
            let kept = b.mons[1].held_item.is_some();
            assert_eq!(kept, kind == "Venusaur", "{mv} on {kind}: {:?}", said(&b));
        }
        let mut b = fight(mon(&d, all, "Rattata", 30, Some("ITEM_BLACK_BELT"), &["MOVE_TRICK"]), mon(&d, all, "Venusaur", 30, Some("ITEM_VENUSAURITE"), &["MOVE_SPLASH"]));
        rolls();
        crate::engine::run_move(&mut b, all, 0, 0).unwrap();
        let _ = battle::untell();
        assert_eq!((b.mons[0].held_item.as_deref(), b.mons[1].held_item.as_deref()), (Some("ITEM_BLACK_BELT"), Some("ITEM_VENUSAURITE")));
    }

    /// MG-1, MG-13e: with the rule off nobody Mega Evolves and the stones do nothing; a trainer's Pokemon Mega Evolves on its
    /// first turn out when its side has the Key Stone (MG-13b is the field's: it gives the stone); a wild one never does.
    #[test]
    fn the_rule_the_trainers_and_the_wild() {
        let (d, all) = data();
        let build = || fight(mon(&d, all, "Rattata", 40, None, &["MOVE_TACKLE"]), mon(&d, all, "Gengar", 40, Some("ITEM_GENGARITE"), &["MOVE_SPLASH"]));
        let mut off = build();
        off.mega.rule = false;
        off.mega.key_stone[1] = true;
        off.mega_choose(true);
        off.play(&d, 0).unwrap();
        assert!(off.mons[1].mega.is_none() && off.mega_offer().is_none() && !off.mega.used[1]);
        let mut on = build();
        on.mega.key_stone[1] = true;
        on.play(&d, 0).unwrap();
        assert_eq!(on.mons[1].mega.as_deref(), Some("gengar_mega"));
        assert!(said(&on).iter().any(|l| l.contains("Foe GENGAR has Mega Evolved into MEGA GENGAR!")), "{:?}", said(&on));
        let mut without = build();
        without.play(&d, 0).unwrap();
        assert!(without.mons[1].mega.is_none(), "no Key Stone on that side");
        let mut wild = build();
        (wild.is_wild, wild.mega.key_stone[1]) = (true, true);
        wild.play(&d, 0).unwrap();
        assert!(wild.mons[1].mega.is_none(), "wild Pokemon never Mega Evolve");
    }

    /// MG-6: a Mega Evolution weighs what its form weighs (LOW KICK reads it) and keeps its stat stages and status.
    #[test]
    fn the_form_keeps_stages_and_status_and_takes_its_weight() {
        let (d, all) = data();
        let mut b = fight(mon(&d, all, "Blastoise", 50, Some("ITEM_BLASTOISINITE"), &["MOVE_TACKLE"]), mon(&d, all, "Rattata", 50, None, &["MOVE_SPLASH"]));
        b.mons[0].stages[0] = 8;
        b.mons[0].status = 1 << 4;
        assert_eq!(weight_hg(&b.mons[0]), None);
        b.mega_choose(true);
        b.play(&d, 0).unwrap();
        assert_eq!((b.mons[0].stages[0], weight_hg(&b.mons[0])), (8, Some(1011)));
        assert_ne!(b.mons[0].status & (1 << 4), 0);
    }

    /// battle-152-plus-pictures-census: the picture a battler with no model stands as is its look's: an UNOWN's letter (GetUnownLetterByPersonality),
    /// CASTFORM's weather look, DEOXYS's ATTACK Forme; a shiny one keeps the key (the picture's shiny pair is chosen by `billboard`); a Mega
    /// Evolution and any other kind are their kind's.
    #[test]
    fn a_battlers_picture_is_its_looks() {
        let (d, all) = data();
        let mut unown = mon(&d, all, "Unown", 20, None, &["MOVE_HIDDEN_POWER"]);
        (unown.ot_id, unown.personality) = (0xFFFF_0000, 1); // letter B (the low two bits); not shiny (0xFFFF ^ 1 is 8 or more)
        assert_eq!(unown.picture_key(), "unown_b");
        unown.personality = 0x0001_0203; // the joined bits 01 10 11 = 27: "?"
        assert_eq!(unown.picture_key(), "unown_question");
        let mut castform = mon(&d, all, "Castform", 20, None, &["MOVE_TACKLE"]);
        castform.ot_id = 0xFFFF_0000;
        assert_eq!(castform.picture_key(), "castform");
        castform.castform = 2;
        assert_eq!(castform.picture_key(), "castform_rainy");
        (castform.ot_id, castform.personality) = (0, 0); // shiny
        assert!(castform.is_shiny());
        assert_eq!(castform.picture_key(), "castform_rainy");
        let deoxys = mon(&d, all, "Deoxys", 20, None, &["MOVE_TACKLE"]);
        assert_eq!(deoxys.picture_key(), "deoxys_attack");
        let mut zard = mon(&d, all, "Charizard", 50, Some("ITEM_CHARIZARDITE_X"), &["MOVE_SCRATCH"]);
        assert_eq!(zard.picture_key(), "charizard");
        zard.mega = Some("charizard_mega_x".into());
        assert_eq!(zard.picture_key(), "charizard");
    }

    /// D-1170: the kinds check asks for the key the game draws a kind with: DEOXYS is FireRed's ATTACK Forme, an UNOWN has its letter's, any other
    /// kind its own, and a shiny's key is the plain one (the shiny suffix is a colour, not another model).
    #[test]
    fn the_key_a_model_is_looked_up_by_is_the_form_s_never_the_shiny_suffix() {
        let (d, all) = data();
        let deoxys = mon(&d, all, "Deoxys", 20, None, &["MOVE_TACKLE"]);
        assert_eq!(deoxys.kind_key(), "deoxys");
        assert_eq!(deoxys.model_key(), "deoxys_attack");
        let mut unown = mon(&d, all, "Unown", 20, None, &["MOVE_HIDDEN_POWER"]);
        (unown.ot_id, unown.personality) = (0xFFFF_0000, 2);
        assert_eq!(unown.model_key(), "unown_c");
        let mut pidgey = mon(&d, all, "Pidgey", 5, None, &["MOVE_TACKLE"]);
        (pidgey.ot_id, pidgey.personality) = (0xFFFF_0000, 0);
        assert_eq!(pidgey.model_key(), "pidgey");
        (pidgey.ot_id, pidgey.personality) = (0, 0);
        assert!(pidgey.is_shiny());
        assert_eq!(pidgey.model_key(), "pidgey");
    }
}
