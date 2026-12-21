//! The quest log's sentences (data/text/quest_log.h of the pinned decomp), one function for each kind of event a scene's lines are made of. Each takes what
//! the event stored (names already looked up) and gives the text as FireRed's box shows it, with its own line breaks. The recorder (quest_log.rs) keeps
//! the sentence, not the event: a playback only reads it.

pub const PREVIOUSLY: &str = "Previously on your quest\u{2026}";

pub fn switched_party(player: &str, a: &str, b: &str) -> String {
    format!("{player} switched the POK\u{e9}MON\n{a} with {b}.")
}

pub fn took_held_item(mon: &str, item: &str) -> String {
    format!("Took the item {item} from\n{mon}.")
}

pub fn swapped_held_items(mon: &str, took: &str, gave: &str) -> String {
    format!("Took the item {took} from\n{mon} and gave it the item\n{gave} to hold.")
}

pub fn gave_held_item(mon: &str, item: &str) -> String {
    format!("Made {mon} hold the item\n{item}.")
}

pub fn used_item(player: &str, item: &str) -> String {
    format!("{player} used the\n{item}.")
}

pub fn used_key_item(item: &str) -> String {
    format!("Used the item {item}, which was\nin the KEY ITEMS POCKET.")
}

pub fn learned_tm(mon: &str, mov: &str) -> String {
    format!("{mon} learned the move\n{mov} from a TM.")
}

pub fn learned_hm(mon: &str, mov: &str) -> String {
    format!("{mon} securely learned the move\n{mov} using an HM.")
}

pub fn healed_at_center() -> String {
    "POK\u{e9}MON were fully restored\nat a POK\u{e9}MON CENTER.".to_string()
}

pub fn departed(place: &str, by: &str) -> String {
    format!("Departed {place}\nin {by} for the next\ndestination.")
}

pub fn defeated_wild(player: &str, mon: &str, map: &str) -> String {
    format!("{player} managed to defeat the POK\u{e9}MON\n{mon} in {map}.")
}

pub fn caught_wild(player: &str, mon: &str, map: &str) -> String {
    format!("{player} managed to catch the POK\u{e9}MON\n{mon} in {map}.")
}

pub fn battled_trainer(trainer: &str, won: bool) -> String {
    format!("Met and battled {trainer}.\nThe match ended in a {}.", if won { "win" } else { "loss" })
}

pub fn bought_one(map: &str, item: &str) -> String {
    format!("Went to the POK\u{e9}MON MART in\n{map} and bought one \n{item}.")
}

pub fn bought_several(map: &str, item: &str, yen: u32) -> String {
    format!("Went to the POK\u{e9}MON MART in\n{map} and spent \u{a5}{yen} for\nitems including {item}(s).")
}

pub fn sold_items(map: &str, item: &str, yen: u32) -> String {
    format!("Sold items including {item} at\nthe POK\u{e9}MON MART in {map},\nworth \u{a5}{yen}.")
}

pub fn stored_item_in_pc(item: &str) -> String {
    format!("Removed the item {item} from\nthe BAG's ITEMS POCKET and stored it\non the PC.")
}

pub fn withdrew_item_from_pc(player: &str, item: &str) -> String {
    format!("{player} withdrew the item {item}\nfrom the PC.")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sentences equal the decomp's own strings: read from the pinned reference where it is present (a build without it checks the pieces below).
    #[test]
    fn the_sentences_are_the_decomps() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(text) = ["reference/pokefirered", "../reference/pokefirered"].iter().find_map(|d| std::fs::read_to_string(root.join(d).join("src/data/text/quest_log.h")).ok()) else {
            return;
        };
        let line = |name: &str| -> String {
            let l = text.lines().find(|l| l.contains(&format!("{name}[]"))).unwrap_or_else(|| panic!("{name}"));
            let body = &l[l.find("_(\"").unwrap() + 3..l.rfind("\")").unwrap()];
            body.replace("\\n", "\n").replace("{PLAYER}", "RED").replace("{STR_VAR_1}", "A").replace("{STR_VAR_2}", "B").replace("{STR_VAR_3}", "C")
                .replace("{DYNAMIC 0x00}", "A").replace("{DYNAMIC 0x01}", "B").replace("{DYNAMIC 0x02}", "C").replace("{DYNAMIC 0x03}", "D").replace("{DYNAMIC 0x05}", "RED")
        };
        assert_eq!(switched_party("RED", "A", "B"), line("gText_QuestLog_SwitchMon1WithMon2"));
        assert_eq!(took_held_item("A", "B"), line("gText_QuestLog_TookHeldItemFromMon").replace("item B from\nA", "item B from\nA"));
        assert_eq!(swapped_held_items("A", "B", "C"), line("gText_QuestLog_SwappedHeldItemsOnMon"));
        assert_eq!(gave_held_item("A", "B"), line("gText_QuestLog_GaveMonHeldItem"));
        assert_eq!(used_item("RED", "A"), line("gText_QuestLog_UsedTheItem"));
        assert_eq!(used_key_item("A"), line("gText_QuestLog_UsedTheKeyItem"));
        assert_eq!(learned_tm("A", "B"), line("gText_QuestLog_MonLearnedMoveFromTM"));
        assert_eq!(learned_hm("A", "B"), line("gText_QuestLog_MonLearnedMoveFromHM"));
        assert_eq!(healed_at_center(), line("gText_QuestLog_MonsWereFullyRestoredAtCenter"));
        assert_eq!(departed("B", "A"), line("gText_QuestLog_DepartedPlaceInTownForNextDestination"));
        assert_eq!(defeated_wild("RED", "B", "A"), line("gText_QuestLog_DefeatedWildMon"));
        assert_eq!(caught_wild("RED", "D", "A"), line("gText_QuestLog_CaughtWildMon"));
        assert_eq!(stored_item_in_pc("A"), line("gText_QuestLog_StoredItemInPC"));
        assert_eq!(withdrew_item_from_pc("RED", "A"), line("gText_QuestLog_WithdrewItemFromPC"));
        assert_eq!(bought_one("A", "B"), line("gText_QuestLog_BoughtItem"));
    }

    #[test]
    fn a_battle_ends_in_a_win_or_a_loss() {
        assert_eq!(battled_trainer("BUG CATCHER", true), "Met and battled BUG CATCHER.\nThe match ended in a win.");
        assert!(battled_trainer("BUG CATCHER", false).ends_with("a loss."));
        assert_eq!(bought_several("VIRIDIAN CITY", "POTION", 1200), "Went to the POK\u{e9}MON MART in\nVIRIDIAN CITY and spent \u{a5}1200 for\nitems including POTION(s).");
    }
}
