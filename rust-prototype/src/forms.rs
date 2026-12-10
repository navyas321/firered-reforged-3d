//! Other versions of a Pokemon (design FORMS-regional-and-other-versions.md, FV-1 to FV-11): the 18 Alolan forms Let's Go has.
//! A Pokemon carries its kind (`species`, FireRed's number, so its name, Pokedex number, cry and evolution line stay the
//! kind's) and a `form` (0 the Kanto form, 1 the Alolan one; absent in a save means 0, FV-11). The data of a form (its base
//! stats, types, two abilities, level-up list, height and weight) is a row of THIS table, read from Modern's table
//! (data/modern.json `alolan_forms`, tools/import_modern.py from the pinned Showdown data, FV-5, FV-6a); no row is added to
//! `Data::species`, so every place that does not ask for a form still sees the Kanto kind. The ONE place that turns
//! (kind, form) into data is `Data::kind_row`; a form's battle key is the kind's with `_alola` after it
//! (`Forms::key`), the same key the models and portraits are found by.
use crate::core::{Data, Species};
use std::collections::HashMap;

/// The Kanto form: what a Pokemon is without a form.
pub const KANTO: u8 = 0;
/// The Alolan form.
pub const ALOLAN: u8 = 1;
/// What follows the kind's key in an Alolan form's key ("rattata_alola"): the one place it is spelled.
pub const ALOLAN_SUFFIX: &str = "_alola";

/// A form key reduced to its Kanto kind's (`rattata_alola` -> `rattata`); any other key as it is. FireRed has no picture of an Alolan form, so a look with
/// no model of it is drawn as its kind's (billboard.rs), as `models::Catalog::entry` does for the model.
pub fn kanto_key(key: &str) -> &str {
    key.strip_suffix(ALOLAN_SUFFIX).unwrap_or(key)
}
/// The number a form's row is kept under (never a species number of FireRed's: those end at 439).
const ROW_BASE: u16 = 1000;

/// One form of one kind.
pub struct Row {
    /// The kind it is a form of (FireRed's species number).
    pub kind: u16,
    pub form: u8,
    /// Its battle key and model key: the kind's key and `_alola` ("rattata_alola").
    pub key: String,
    /// Its data, as a kind's row is (`Data::kind_row`).
    pub species: Species,
    /// Its types under FireRed's rules (no FAIRY: Alolan NINETALES is ICE alone, FV-4) and under Modern's.
    pub types_firered: [u8; 2],
    pub types_modern: [u8; 2],
}

#[derive(Default)]
pub struct Forms {
    rows: HashMap<u16, Row>,
    by_form: HashMap<(u16, u8), u16>,
}

impl Forms {
    /// The row of `kind`'s `form`: None for the Kanto form and for a kind with no such form.
    pub fn row(&self, kind: u16, form: u8) -> Option<&Row> {
        self.rows.get(self.by_form.get(&(kind, form))?)
    }
    /// Whether `kind` has `form` (the Kanto form every kind has).
    pub fn has(&self, kind: u16, form: u8) -> bool {
        form == KANTO || self.by_form.contains_key(&(kind, form))
    }
    /// Every form row, by kind then form: the 18 Alolan forms.
    pub fn all(&self) -> Vec<&Row> {
        let mut rows: Vec<&Row> = self.rows.values().collect();
        rows.sort_by_key(|r| (r.kind, r.form));
        rows
    }
    /// The forms `kind` has besides the Kanto one.
    pub fn of_kind(&self, kind: u16) -> Vec<u8> {
        let mut forms: Vec<u8> = self.by_form.keys().filter(|(k, _)| *k == kind).map(|(_, f)| *f).collect();
        forms.sort_unstable();
        forms
    }
    /// FV-4: the types the forms read follow the rules (`Data::use_modern_numbers`): the newest games' with FAIRY, or FireRed's
    /// without. The form's stats are the one table's under both.
    pub fn follow_rules(&mut self, modern: bool) {
        for row in self.rows.values_mut() {
            let t = if modern { row.types_modern } else { row.types_firered };
            row.species.fields.insert("types".into(), format!("{{{}, {}}}", t[0], t[1]));
        }
    }
    /// A form row by its battle key ("rattata_alola").
    pub fn by_key(&self, key: &str) -> Option<&Row> {
        self.rows.values().find(|r| r.key == key)
    }
}

/// FireRed's way of writing each form's chip beside the name (FV-11).
pub fn chip(form: u8) -> Option<&'static str> {
    (form == ALOLAN).then_some("ALOLAN")
}

/// The name of a form's kind with the form's word for the Summary and the Pokedex ("ALOLAN RATTATA"): FireRed has no
/// word for a form (FV-11), so the kind's own name stays and the chip says the rest.
pub fn full_name(kind_name: &str, form: u8) -> String {
    match chip(form) {
        Some(c) => format!("{c} {kind_name}"),
        None => kind_name.to_string(),
    }
}

/// The ten abilities FireRed does not have that the Alolan forms (and MELMETAL) hold, each with its line in FireRed's style (FV-6d):
/// the simulator's name (data/abilities.ts) and the one line of description. The number is the simulator's own
/// (modern.json `added_abilities`, above FireRed's 77), never written here.
const ABILITY_LINES: [(&str, &str); 10] = [
    ("Gluttony", "Eats a held BERRY early."),
    ("Surge Surfer", "Doubles SPEED on Electric Terrain."),
    ("Snow Cloak", "Raises evasion in a hailstorm."),
    ("Tangling Hair", "Contact lowers the foe's SPEED."),
    ("Technician", "Powers up weak moves."),
    ("Fur Coat", "Doubles DEFENSE."),
    ("Poison Touch", "May poison on contact."),
    ("Frisk", "Checks the foe's held item."),
    ("Cursed Body", "May disable a move that hits."),
    // MELMETAL's (0.25.0, D-540).
    ("Iron Fist", "Powers up punching moves."),
];

/// The names and lines of the added abilities the forms hold join the text tables at their numbers (FV-6d, FV-6f: the
/// Summary shows them as any other ability). A number the table has no line for keeps no text (the Mega kinds' abilities
/// come with their own piece).
fn add_ability_text(data: &mut Data) -> Result<(), String> {
    let added = crate::battle::modern_table()["added_abilities"].as_object().ok_or("no added abilities in Modern's table")?;
    for (sid, row) in added {
        let name = row["name"].as_str().ok_or_else(|| format!("{sid}: no name"))?;
        let number = row["num"].as_u64().ok_or_else(|| format!("{sid}: no number"))? as usize;
        let Some((_, line)) = ABILITY_LINES.iter().find(|(n, _)| *n == name) else { continue };
        if data.text.ability_names.len() <= number {
            data.text.ability_names.resize(number + 1, String::new());
        }
        if data.text.ability_descriptions.len() <= number {
            data.text.ability_descriptions.resize(number + 1, String::new());
        }
        data.text.ability_names[number] = name.to_uppercase();
        data.text.ability_descriptions[number] = (*line).to_string();
    }
    Ok(())
}

/// The ability number of a simulator name: FireRed's own (by the name in its table), else an added one's.
pub(crate) fn ability_number(data: &Data, name: &str) -> Option<u8> {
    // FireRed's names run words together (LIGHTNINGROD): compare without spaces.
    let squash = |s: &str| s.replace(' ', "").to_ascii_uppercase();
    let own = data.text.ability_names.iter().position(|n| squash(n) == squash(name)).filter(|n| (1..78).contains(n));
    let added = || {
        crate::battle::modern_table()["added_abilities"].as_object()?.values().find(|a| a["name"].as_str() == Some(name))?["num"].as_u64().map(|n| n as usize)
    };
    own.or_else(added).and_then(|n| u8::try_from(n).ok())
}

/// FV-3: the ten traders Let's Go has, in the order of the level its own list gives the Pokemon they hand over (RATTATA 12 to
/// EXEGGUTOR 46: the file's records, `script_event_data/field_trade_data.bin`), each with the name of its original trainer.
/// A trader asks for the Kanto form of the kind and gives its Alolan form, at the level of the Pokemon it is given (FireRed's own
/// in-game trade, trade_scene.c). FireRed has nine trades (numbers 0 to 8): these are numbers 9 to 18, in this order; the
/// Pokemon Centers that hold them are own-scenes.json's.
pub const TRADERS: [(&str, &str); 10] = [
    ("SPECIES_RATTATA", "KALANI"),
    ("SPECIES_GEODUDE", "MAKANA"),
    ("SPECIES_DIGLETT", "LEILANI"),
    ("SPECIES_SANDSHREW", "KEOLA"),
    ("SPECIES_VULPIX", "NALANI"),
    ("SPECIES_RAICHU", "KAI"),
    ("SPECIES_MAROWAK", "MALIA"),
    ("SPECIES_MEOWTH", "KANOA"),
    ("SPECIES_GRIMER", "HOKU"),
    ("SPECIES_EXEGGUTOR", "LANI"),
];

/// The traders' rows join FireRed's in-game trades after its nine (`Data::in_game_trades`), so the one trade flow serves them.
fn add_trades(data: &mut Data) -> Result<(), String> {
    let first = data.in_game_trades.len();
    for (k, (kind_name, ot)) in TRADERS.iter().enumerate() {
        let kind = *data.ids.get(*kind_name).ok_or_else(|| format!("{kind_name}: no such kind"))?;
        if !data.forms.has(kind, ALOLAN) || data.forms.row(kind, ALOLAN).is_none() {
            return Err(format!("{kind_name}: no Alolan form to trade"));
        }
        // FV-6b: its ability is the one its own value picks, as any received Pokemon's is.
        let personality = 0x1A2B_3C00 + 0x0101 * (k as u32 + 1);
        data.in_game_trades.push(crate::core::InGameTrade {
            key: format!("INGAME_TRADE_ALOLAN_{}", kind_name.trim_start_matches("SPECIES_")),
            nickname: data.species_label(kind),
            species: kind,
            ivs: [31, 31, 20, 20, 20, 20],
            ability_num: (personality & 1) as u8,
            ot_id: 3000 + k as u32,
            conditions: [0; 5],
            personality,
            held_item: 0,
            mail_num: 255,
            ot_name: (*ot).to_string(),
            ot_female: false,
            sheen: 0,
            requested_species: kind,
            form: ALOLAN,
            requested_form: KANTO,
        });
    }
    debug_assert_eq!(data.in_game_trades.len(), first + TRADERS.len());
    Ok(())
}

/// Reads the forms from Modern's table into the data: one row each (FV-1, FV-5, FV-6). Err names a row that does not hold
/// together (a kind, ability or move the game lacks).
pub fn add_to(data: &mut Data) -> Result<(), String> {
    add_ability_text(data)?;
    let table = crate::battle::modern_table()["alolan_forms"].as_object().ok_or("no Alolan forms in Modern's table")?;
    let mut keys: Vec<(&String, u64)> = table.iter().map(|(k, v)| (k, v["num"].as_u64().unwrap_or(0))).collect();
    keys.sort_by_key(|(k, n)| (*n, (*k).clone()));
    let mut forms = Forms::default();
    for (index, (constant, _)) in keys.into_iter().enumerate() {
        let row = &table[constant];
        let kind_name = row["base_species"].as_str().ok_or_else(|| format!("{constant}: no kind"))?;
        let kind = *data.ids.get(kind_name).ok_or_else(|| format!("{constant}: the game has no {kind_name}"))?;
        let base = data.species.get(&kind).ok_or_else(|| format!("{constant}: no data for {kind_name}"))?;
        let stat = |i: usize| row["base_stats"][i].as_u64().map(|v| v as u16).ok_or_else(|| format!("{constant}: base stat {i}"));
        let base_stats = [stat(0)?, stat(1)?, stat(2)?, stat(3)?, stat(4)?, stat(5)?];
        let types = |k: &str| -> Result<[u8; 2], String> {
            let t = &row[k];
            Ok([t[0].as_u64().ok_or_else(|| format!("{constant}: {k}"))? as u8, t[1].as_u64().ok_or_else(|| format!("{constant}: {k}"))? as u8])
        };
        let (types_modern, types_firered) = (types("types")?, types("types_firered")?);
        let mut abilities = [0u8; 2];
        let names = row["abilities"].as_array().ok_or_else(|| format!("{constant}: no abilities"))?;
        for (slot, name) in names.iter().take(2).enumerate() {
            let name = name.as_str().ok_or_else(|| format!("{constant}: an ability with no name"))?;
            abilities[slot] = ability_number(data, name).ok_or_else(|| format!("{constant}: no ability number for {name}"))?;
        }
        let mut learnset = Vec::new();
        for entry in row["letsgo_level_up"].as_array().ok_or_else(|| format!("{constant}: no level-up list"))? {
            let level = entry[0].as_u64().ok_or_else(|| format!("{constant}: a level-up row with no level"))? as u16;
            let mv = entry[1].as_str().ok_or_else(|| format!("{constant}: a level-up row with no move"))?;
            learnset.push([level, *data.ids.get(mv).ok_or_else(|| format!("{constant}: {mv} has no number"))?]);
        }
        let mut fields = base.fields.clone();
        for (key, value) in ["baseHP", "baseAttack", "baseDefense", "baseSpeed", "baseSpAttack", "baseSpDefense"].iter().zip(base_stats) {
            fields.insert((*key).to_string(), value.to_string());
        }
        fields.insert("types".into(), format!("{{{}, {}}}", types_firered[0], types_firered[1]));
        fields.insert("abilities".into(), format!("{{{}, {}}}", abilities[0], abilities[1]));
        let species = Species {
            base: base_stats,
            growth: base.growth,
            friendship: base.friendship,
            abilities,
            learnset,
            fields,
            dex: row["num"].as_u64().ok_or_else(|| format!("{constant}: no number"))? as u16,
            height_dm: row["height_dm"].as_u64().unwrap_or(0) as u16,
            weight_hg: row["weight_hg"].as_u64().unwrap_or(0) as u16,
            // FV-7: a form evolves by its kind's method into the same form of the next kind (Pokemon::evolve).
            evolutions: base.evolutions.clone(),
        };
        let id = ROW_BASE + index as u16;
        let key = format!("{}{ALOLAN_SUFFIX}", crate::battle::kind_key_of(kind_name.trim_start_matches("SPECIES_")));
        forms.by_form.insert((kind, ALOLAN), id);
        forms.rows.insert(id, Row { kind, form: ALOLAN, key, species, types_firered, types_modern });
    }
    // The machines and tutors of a form are its kind's: FireRed's tables are by kind, and a Pokemon asks them by its kind.
    data.forms = forms;
    add_trades(data)
}

impl Data {
    /// THE place a (kind, form) becomes data: the form's row, else the kind's own.
    pub fn kind_row(&self, kind: u16, form: u8) -> Option<&Species> {
        match self.forms.row(kind, form) {
            Some(row) => Some(&row.species),
            None => self.species.get(&kind),
        }
    }
    /// A kind's level-up list under the rules this data follows, for its form (`level_up_moves` for the Kanto form).
    pub fn level_up_moves_of(&self, kind: u16, form: u8) -> &[[u16; 2]] {
        match self.forms.row(kind, form) {
            Some(row) => &row.species.learnset,
            None => self.level_up_moves(kind),
        }
    }
    /// `species_has_type` for a kind's form.
    pub fn kind_has_type(&self, kind: u16, form: u8, wanted: u8) -> Result<bool, String> {
        match self.form_types(kind, form) {
            Some(types) => Ok(types.contains(&wanted)),
            None => self.species_has_type(kind, wanted),
        }
    }
    /// The types of a form under the rules this data follows (`use_modern_numbers`): Modern's with the newest games' FAIRY,
    /// FireRed's without (FV-4).
    pub fn form_types(&self, kind: u16, form: u8) -> Option<[u8; 2]> {
        self.forms.row(kind, form).map(|r| if self.modern_numbers { r.types_modern } else { r.types_firered })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alolan_key_reduces_to_its_kanto_kind_and_no_other_key_changes() {
        let d = data();
        for row in d.forms.all() {
            assert_eq!(kanto_key(&row.key), row.key.strip_suffix(ALOLAN_SUFFIX).unwrap(), "{}", row.key);
            assert!(!kanto_key(&row.key).ends_with(ALOLAN_SUFFIX));
        }
        for key in ["rattata", "unown_b", "castform_rainy", "deoxys_attack", "charizard_mega_x"] {
            assert_eq!(kanto_key(key), key);
        }
    }

    fn data() -> Data {
        Data::source()
    }

    /// FV-1, FV-5: 18 forms, each with Let's Go's base stats and types as the pinned table holds them, two abilities that are
    /// none of its Kanto form's (the table's own rows: DIGLETT keeps SAND VEIL, MEOWTH keeps PICKUP; FV-6), and a level-up list.
    #[test]
    fn the_18_forms_hold_the_tables_stats_types_and_abilities() {
        let d = data();
        assert_eq!(d.forms.all().len(), 18);
        for row in d.forms.all() {
            let kanto = &d.species[&row.kind];
            // RATTATA's Alolan form has its Kanto form's stats exactly; the types of every form differ (DARK for it).
            assert!(row.species.base != kanto.base || row.species.fields["types"] != kanto.fields["types"], "{}: stats or types of the form", row.key);
            assert!(!row.species.learnset.is_empty() && row.species.learnset.iter().all(|[_, m]| d.moves.contains_key(m)), "{}", row.key);
            assert!(row.species.abilities[0] != 0, "{}", row.key);
            assert_ne!(row.species.abilities, kanto.abilities, "{}: the Alolan abilities, never the Kanto form's pair (FV-6)", row.key);
        }
        let by = |k: &str| d.forms.by_key(k).unwrap();
        let name = |n: u8| d.text.ability_names[usize::from(n)].clone();
        let pair = |k: &str| by(k).species.abilities.map(name);
        assert_eq!(pair("rattata_alola"), ["GLUTTONY", "HUSTLE"]);
        assert_eq!(pair("diglett_alola"), ["SAND VEIL", "TANGLING HAIR"]);
        assert_eq!(pair("meowth_alola"), ["PICKUP", "TECHNICIAN"]);
        assert_eq!(pair("raichu_alola")[0], "SURGE SURFER");
        assert_eq!(by("raichu_alola").species.abilities[1], 0, "a form with one regular ability has that one (FV-6b)");
        assert_eq!(by("ninetales_alola").types_modern, [15, 18], "ICE and FAIRY");
        assert_eq!(by("ninetales_alola").types_firered, [15, 15], "ICE alone without the FAIRY type (FV-4)");
        assert_eq!(by("exeggutor_alola").species.height_dm, 109);
    }

    /// FV-6d: every added ability the forms hold has its name and line in the text tables, at the simulator's number.
    #[test]
    fn every_form_ability_has_a_name_and_a_line() {
        let d = data();
        for row in d.forms.all() {
            for a in row.species.abilities.into_iter().filter(|a| *a != 0) {
                let n = &d.text.ability_names[usize::from(a)];
                let line = &d.text.ability_descriptions[usize::from(a)];
                assert!(!n.is_empty() && !line.is_empty() && n == &n.to_uppercase(), "{}: ability {a}", row.key);
            }
        }
    }

    /// FV-11: the Kanto form is every Pokemon's without a form, and a kind with no Alolan form has none.
    #[test]
    fn a_kind_without_a_form_is_the_kanto_kind() {
        let d = data();
        let pikachu = d.ids["SPECIES_PIKACHU"];
        assert!(d.forms.has(pikachu, KANTO) && !d.forms.has(pikachu, ALOLAN));
        assert_eq!(d.kind_row(pikachu, ALOLAN).map(|s| s.base), d.species.get(&pikachu).map(|s| s.base), "a form the kind lacks is the kind's own row");
        let rattata = d.ids["SPECIES_RATTATA"];
        assert_eq!(d.forms.of_kind(rattata), vec![ALOLAN]);
        assert_eq!(d.kind_row(rattata, ALOLAN).unwrap().dex, 19);
    }
}
