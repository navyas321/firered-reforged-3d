//! The local id of every object that can stand on a map: one table. No two objects of one map share a number (a script, a layer's "npc:N"
//! and the save all name an object by it), and what this game adds takes its number from its own rows. FireRed's own stay under 100
//! (the camera is 127, the player 255); a script names an object by one byte (actors.rs `command`), so what a script takes away or
//! moves has a number under 255.
use std::ops::RangeInclusive;

/// FireRed's own objects (the highest one a map has is 29).
pub const FIRERED: RangeInclusive<u16> = 1..=99;
/// This game's people and things (own-scenes.json).
pub const OWN: [RangeInclusive<u16>; 3] = [200..=299, 452..=739, 742..=799];
/// The Master Trainers, 300 and the kind (own-scenes.json MASTER_ and SHOWME_): they carry a speech bubble (MT-6).
pub const MASTERS: [RangeInclusive<u16>; 2] = [300..=451, 740..=741];
/// The cut trees the made world's layer adds (CUT's script removes one by its number: under 255; a map has 16 at most).
pub const TREES: RangeInclusive<u16> = 100..=126;

pub fn is_master(local_id: u16) -> bool {
    MASTERS.iter().any(|row| row.contains(&local_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_do_not_overlap() {
        let rows: Vec<RangeInclusive<u16>> = [FIRERED, TREES].into_iter().chain(OWN).chain(MASTERS).collect();
        for (i, a) in rows.iter().enumerate() {
            for b in &rows[i + 1..] {
                assert!(a.end() < b.start() || b.end() < a.start(), "{a:?} and {b:?}");
            }
        }
    }

    /// MT-6: the speech bubble is the Master Trainers' alone; it went by "300 and up", so an added tree carried one (BUG-5e1a7b4b).
    #[test]
    fn only_a_master_trainer_s_number_carries_the_bubble() {
        let bubbles = |ids: &[u16]| ids.iter().filter(|&&id| is_master(id)).count();
        assert_eq!(bubbles(&[300, 301, 451, 740, 741]), 5);
        assert_eq!(bubbles(&[1, 99, 100, 126, 127, 199, 200, 255, 299, 452, 739, 742, 799]), 0);
        assert_eq!((1..=899).filter(|&id| is_master(id)).count(), 154);
    }

    /// CUT's script names the tree by one byte: a number over 255 came out as another's and the tree stayed (Fixer 5's read, 12-25).
    #[test]
    fn a_tree_s_number_is_one_a_script_can_say() {
        assert!(TREES.into_iter().all(|id| u16::from(id as u8) == id && id != 127 && id != 255));
    }

    #[test]
    fn no_two_objects_of_a_map_share_a_number_and_each_is_in_its_row() {
        let theirs = crate::actors::Data::file_source();
        for (map, m) in &theirs.maps {
            assert!(m.objects.iter().all(|o| FIRERED.contains(&o.local_id)), "{map}: a number of FireRed's is outside its row");
        }
        for p in crate::own_scenes::file().people.iter().filter(|p| p.built) {
            let master = p.id.starts_with("MASTER_0") || p.id.starts_with("MASTER_1") || p.id.starts_with("SHOWME_");
            assert_eq!(is_master(p.local_id), master, "{} has number {}", p.id, p.local_id);
            assert!(master || OWN.iter().any(|row| row.contains(&p.local_id)), "{} has number {}", p.id, p.local_id);
        }
        for (map, m) in &crate::actors::Data::source().maps {
            let mut ids: Vec<u16> = m.objects.iter().map(|o| o.local_id).collect();
            ids.sort_unstable();
            assert!(ids.windows(2).all(|w| w[0] != w[1]), "{map}: {ids:?}");
        }
    }
}
