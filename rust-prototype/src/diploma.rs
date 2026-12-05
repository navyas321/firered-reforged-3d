//! The diploma (diploma.c DiplomaPrintText, strings.c 963-967): the game designer of the CELADON CONDOMINIUMS gives it once the Kanto
//! POKeDEX is complete (HasAllKantoMons, the script's own test); the screen's text is "KANTO" unless HasAllMons, the National dex's
//! test, holds, and then it is "NATIONAL" (diploma.c 137 and 262 test HasAllMons, never the National Dex flag).

/// The three lines of the document: the player's name, the sentence naming the dex, and the maker.
pub fn pages(player: &str, all_mons: bool) -> Vec<String> {
    let kind = if all_mons { "NATIONAL" } else { "KANTO" };
    vec![
        format!("PLAYER: {player}"),
        format!("This document is issued in\nrecognition of your magnificent\nachievement - the completion of\nthe {kind} POK\u{e9}DEX."),
        "GAME FREAK".to_string(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// strings.c 963-967, word for word; the dex named is the one HasAllMons says (not the National Dex being switched on).
    #[test]
    fn the_diploma_names_the_dex_hasallmons_says() {
        let kanto = pages("RED", false);
        assert_eq!(kanto[0], "PLAYER: RED");
        assert_eq!(kanto[1], "This document is issued in\nrecognition of your magnificent\nachievement - the completion of\nthe KANTO POKéDEX.");
        assert_eq!(kanto[2], "GAME FREAK");
        assert!(pages("RED", true)[1].ends_with("the NATIONAL POKéDEX."));
        // HasAllMons: all but MEW, LUGIA, HO-OH, CELEBI, JIRACHI, DEOXYS; the National Dex on with 151 of them is still KANTO.
        let all = |missing: &[u16]| crate::field::has_all_mons(|n| !missing.contains(&n));
        assert!(all(&[151, 249, 250, 251, 385, 386]) && !all(&[25]) && !all(&[386, 152]));
        assert!(!crate::field::has_all_mons(|n| n <= 151));
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/reference/pokefirered/src/strings.c")).unwrap_or_default();
        if !text.is_empty() {
            // The C source writes its line breaks as the two characters backslash and n.
            assert!(text.replace("\\n", "\n").contains("the completion of\nthe {DYNAMIC 0x01} POKéDEX."), "the source's own sentence");
        }
    }

    /// The Kanto test is every kind of the Kanto dex but MEW (pokedex.c 110-121).
    #[test]
    fn the_designer_tests_kanto_without_mew() {
        assert!(crate::field::has_all_kanto_mons(|n| n <= 150));
        assert!(!crate::field::has_all_kanto_mons(|n| n <= 149));
        assert!(crate::field::has_all_kanto_mons(|n| (1..=151).contains(&n)));
    }
}
