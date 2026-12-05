//! The size records (0.17.0, stretch 5): FireRed's src/pokemon_size_record.c, which the fishing guru's brother in Route 12's house uses for
//! MAGIKARP (and the same code for HERACROSS). A Pokemon's size is worked out from its personality and its IVs and the kind's height; the
//! man keeps the biggest one shown to him in a variable (VAR_MAGIKARP_SIZE_RECORD, VAR_HERACROSS_SIZE_RECORD), as the hash, and says its length
//! in inches (UNITS_IMPERIAL is defined in include/config.h). ONE function does every case: [`compare`] is CompareMonSize, [`describe`]
//! is GetMonSizeRecordInfo.
use crate::core::{Data, Pokemon};

/// What `CompareMonSize` leaves in VAR_RESULT.
pub const NOT_CHOSEN: u16 = 0;
pub const NOT_THE_KIND: u16 = 1;
pub const SMALLER: u16 = 2;
pub const NEW_RECORD: u16 = 3;
pub const SAME: u16 = 4;

/// sBigMonSizeTable: (the first length of the band, its step, the hash the band starts at).
const BIG_MON_SIZE_TABLE: [(u64, u64, u64); 16] = [
    (290, 1, 0),
    (300, 1, 10),
    (400, 2, 110),
    (500, 4, 310),
    (600, 20, 710),
    (700, 50, 2710),
    (800, 100, 7710),
    (900, 150, 17710),
    (1000, 150, 32710),
    (1100, 100, 47710),
    (1200, 50, 57710),
    (1300, 20, 62710),
    (1400, 5, 64710),
    (1500, 2, 65210),
    (1600, 1, 65410),
    (1700, 1, 65510),
];

/// The two records the game's specials name: (the kind's id name, the variable that holds the record), by the special's name.
pub fn record_of(special: &str) -> Option<(&'static str, u16)> {
    if special.contains("Magikarp") {
        Some(("SPECIES_MAGIKARP", 0x4040))
    } else if special.contains("Heracross") {
        Some(("SPECIES_HERACROSS", 0x403D))
    } else {
        None
    }
}

/// GetMonSizeHash: the personality's two bytes mixed with the IVs (the IVs are in the order of the kind's stats: HP, Attack, Defense,
/// Speed, Special Attack, Special Defense; each is its low four bits, as FireRed reads them).
pub fn size_hash(mon: &Pokemon) -> u16 {
    let iv = |i: usize| u32::from(mon.ivs[i]) & 0xF;
    let (hp, attack, defense, speed, sp_attack, sp_defense) = (iv(0), iv(1), iv(2), iv(3), iv(4), iv(5));
    let hibyte = ((attack ^ defense) * hp) ^ (mon.personality & 0xFF);
    let lobyte = ((sp_attack ^ sp_defense) * speed) ^ ((mon.personality & 0xFFFF) >> 8);
    ((hibyte << 8) + lobyte) as u16
}

/// TranslateBigMonSizeTableIndex.
fn band(hash: u16) -> usize {
    (1..15).find(|&i| u64::from(hash) < BIG_MON_SIZE_TABLE[i].2).map_or(15, |i| i - 1)
}

/// GetMonSize: the size for a hash, in tenths of a centimetre, from the kind's height in decimetres.
pub fn size(height_dm: u16, hash: u16) -> u32 {
    let (first, step, start) = BIG_MON_SIZE_TABLE[band(hash)];
    let length = first + (u64::from(hash) - start) / step;
    (u64::from(height_dm) * length / 10) as u32
}

/// FormatMonSizeRecord with UNITS_IMPERIAL: the size in inches with one decimal ("10.2").
pub fn format(size: u32) -> String {
    let inches = size * 100 / 254;
    format!("{}.{}", inches / 10, inches % 10)
}

/// GetMonSizeRecordInfo: the record's length, as the man says it.
pub fn describe(data: &Data, species: u16, record: u16) -> String {
    format(size(data.kind_row(species, 0).map_or(0, |s| s.height_dm), record))
}

/// CompareMonSize for the party slot `slot` (VAR_RESULT of the chooser: PARTY_SIZE or more is "none chosen"). Returns the answer, the
/// record to keep (the new hash when the answer is NEW_RECORD) and the two lengths the man says: the old record's and the one shown.
pub fn compare(data: &Data, party: &[Pokemon], slot: u16, species: u16, record: u16) -> (u16, u16, String, String) {
    let none = (String::new(), String::new());
    let Some(mon) = (slot < 6).then(|| party.get(usize::from(slot))).flatten() else { return (NOT_CHOSEN, record, none.0, none.1) };
    // The game has no eggs, so the kind is the only reason for FireRed's answer 1.
    if mon.species != species {
        return (NOT_THE_KIND, record, none.0, none.1);
    }
    let height = data.kind_row(species, 0).map_or(0, |s| s.height_dm);
    let hash = size_hash(mon);
    let (new_size, old_size) = (size(height, hash), size(height, record));
    let (old, new) = (format(old_size), format(new_size));
    if new_size == old_size {
        (SAME, record, old, new)
    } else if new_size < old_size {
        (SMALLER, record, old, new)
    } else {
        (NEW_RECORD, hash, old, new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bands' own arithmetic from pokemon_size_record.c: hash 0 is the first band's first length, a hash on a band's start is that
    /// band's first length, and the last hash is the top band's length plus its distance (65535 - 65510 = 25 more).
    #[test]
    fn the_size_of_a_hash_follows_the_bands() {
        // A 9 dm kind (MAGIKARP): 9 x 290 / 10 = 261 tenths of a centimetre = 26.1 cm = 10.2 in (261 x 100 / 254 = 102).
        assert_eq!(size(9, 0), 261);
        assert_eq!(format(size(9, 0)), "10.2");
        // 110 starts the 400 band (step 2): 9 x 400 / 10 = 360; a hash 7 above it adds 3 to the length.
        assert_eq!(size(9, 110), 360);
        assert_eq!(size(9, 117), 9 * 403 / 10);
        // The top: 1700 + 25 = 1725 -> 9 x 1725 / 10 = 1552 -> 1552 x 100 / 254 = 611.
        assert_eq!(size(9, 65535), 1552);
        assert_eq!(format(size(9, 65535)), "61.1");
    }
}
