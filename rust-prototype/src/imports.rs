//! The game's one line about the player's own game files (BL-2928 step A3, design
//! SETUP-what-to-add-again.md 3.4, S-3 and D-58): once per version, and only when an import made by an
//! older version is still waiting after the update (Setup adds again by itself what it can).
use std::path::Path;

/// The recipe table Setup writes its notes against (installer/recipes.json).
const RECIPES: &str = include_str!("../../installer/recipes.json");

/// The line, or None when every import Setup's notes describe is current (or nothing was ever added).
pub(super) fn still_missing(assets: &Path) -> Option<String> {
    let table: serde_json::Value = serde_json::from_str(RECIPES).ok()?;
    let mut gains: Vec<String> = Vec::new();
    for r in table["recipes"].as_array()? {
        let (Some(group), Some(folder), Some(current)) = (r["group"].as_str(), r["folder"].as_str(), r["recipe"].as_u64()) else { continue };
        let folder = folder.strip_prefix("assets/").unwrap_or(folder);
        let Ok(text) = std::fs::read_to_string(assets.join(folder).join("import.json")) else { continue };
        let notes: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        let Some(have) = notes.as_array().into_iter().flatten().find(|n| n["group"] == group).and_then(|n| n["recipe"].as_u64()) else { continue };
        if have >= current {
            continue;
        }
        // In recipe-number order ("10" comes before "2" as text).
        let mut numbered: Vec<(u64, &str)> = r["gains"].as_object().into_iter().flatten().filter_map(|(n, g)| Some((n.parse::<u64>().ok()?, g.as_str()?))).collect();
        numbered.sort_by_key(|(n, _)| *n);
        for (n, g) in numbered {
            if n > have && !gains.iter().any(|x| x == g) {
                gains.push(g.to_string());
            }
        }
    }
    let joined = match gains.as_slice() {
        [] => return None,
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    };
    Some(format!("This version can add {joined} from your own game files: open FireRed Reforged 3D Setup from the Start menu."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_names_what_an_older_import_is_still_missing() {
        let dir = std::env::temp_dir().join(format!("fr3d-imports-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for f in ["music", "battle", "models", "letsgo"] {
            std::fs::create_dir_all(dir.join(f)).unwrap();
        }
        // Nothing added at all: no line.
        assert_eq!(still_missing(&dir), None);
        // Current imports: no line.
        std::fs::write(dir.join("music/import.json"), r#"[{"group":"firered_music","recipe":14}]"#).unwrap();
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":9},{"group":"letsgo_pokemon","recipe":15}]"#).unwrap();
        assert_eq!(still_missing(&dir), None);
        // People from recipe 7: recipe 8 gains RED riding Let's Go's own bicycle (0.13.0 R7).
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":7},{"group":"letsgo_pokemon","recipe":15}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add RED riding Let's Go's own bicycle and people whose feet slide less as they walk from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        // People from recipe 6 (0.10.4): recipe 7 gains Let's Go's own fossil and amber (0.10.5, BL-3184).
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":6},{"group":"letsgo_pokemon","recipe":15}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's own fossil and amber, things drawn as what they are, and RED's riding motions, RED riding Let's Go's own bicycle and people whose feet slide less as they walk from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        // People from recipe 5 (0.10.3): recipe 6 gains the talking move (0.10.4).
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":5},{"group":"letsgo_pokemon","recipe":15}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add people who talk with Let's Go's own talking move in their true shape, Let's Go's own fossil and amber, things drawn as what they are, and RED's riding motions, RED riding Let's Go's own bicycle and people whose feet slide less as they walk from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        // People from recipe 4: recipe 5 gains the trainers that throw their balls in battle (BL-3231, BL-3189).
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":4},{"group":"letsgo_pokemon","recipe":15}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add trainers that throw their balls in battle, people who talk with Let's Go's own talking move in their true shape, Let's Go's own fossil and amber, things drawn as what they are, and RED's riding motions, RED riding Let's Go's own bicycle and people whose feet slide less as they walk from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        // People from recipe 3 (0.10.0): recipe 4 gains the real balls (POKé BALL, GREAT BALL, ULTRA BALL, MASTER BALL and PREMIER BALL) (0.11.0 W-2).
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":3},{"group":"letsgo_pokemon","recipe":15}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add the real balls (POKé BALL, GREAT BALL, ULTRA BALL, MASTER BALL and PREMIER BALL), trainers that throw their balls in battle, people who talk with Let's Go's own talking move in their true shape, Let's Go's own fossil and amber, things drawn as what they are, and RED's riding motions, RED riding Let's Go's own bicycle and people whose feet slide less as they walk from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        // Older people. Recipe 2 (the hotfix, 0.7.5: the eyes, MR-8) gains Let's Go's model of everyone FireRed
        // places (recipe 3, BL-3109) and the ball; recipe 1 (0.7.4) gains all three.
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":2},{"group":"letsgo_pokemon","recipe":15}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's models of every person, the real balls (POKé BALL, GREAT BALL, ULTRA BALL, MASTER BALL and PREMIER BALL), trainers that throw their balls in battle, people who talk with Let's Go's own talking move in their true shape, Let's Go's own fossil and amber, things drawn as what they are, and RED's riding motions, RED riding Let's Go's own bicycle and people whose feet slide less as they walk from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":1},{"group":"letsgo_pokemon","recipe":15}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add the right eyes for the player and everyone else, Let's Go's models of every person, the real balls (POKé BALL, GREAT BALL, ULTRA BALL, MASTER BALL and PREMIER BALL), trainers that throw their balls in battle, people who talk with Let's Go's own talking move in their true shape, Let's Go's own fossil and amber, things drawn as what they are, and RED's riding motions, RED riding Let's Go's own bicycle and people whose feet slide less as they walk from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        // Recipe 9 (0.17.2): people whose feet slide less; recipe 13: the same for the Pokémon.
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":8},{"group":"letsgo_pokemon","recipe":15}]"#).unwrap();
        assert_eq!(still_missing(&dir).as_deref(), Some("This version can add people whose feet slide less as they walk from your own game files: open FireRed Reforged 3D Setup from the Start menu."));
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":9},{"group":"letsgo_pokemon","recipe":12}]"#).unwrap();
        assert_eq!(still_missing(&dir).as_deref(), Some("This version can add Pokémon feet that slide less as they walk and Pokémon eyes drawn whole in the shade (NIDORAN♂'s eye was a dark hole) from your own game files: open FireRed Reforged 3D Setup from the Start menu."));
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":9},{"group":"letsgo_pokemon","recipe":15}]"#).unwrap();
        // Pokémon from recipe 6 (0.10.2): recipe 7 gains the walk with the feet on the ground (BL-3183).
        // Pokémon from recipe 9 (0.15.0): recipe 10 gains the 15 Mega Evolutions and the 18 Alolan forms (0.16.0).
        // Pokémon from recipe 10 (0.16.0): recipe 11 gains the gas of GASTLY, KOFFING and WEEZING.
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":9},{"group":"letsgo_pokemon","recipe":10}]"#).unwrap();
        assert_eq!(still_missing(&dir).as_deref(), Some("This version can add The gas of GASTLY, KOFFING and WEEZING, drawn as a see-through haze round them, the shiny colours of every Pokémon, Pokémon feet that slide less as they walk and Pokémon eyes drawn whole in the shade (NIDORAN♂'s eye was a dark hole) from your own game files: open FireRed Reforged 3D Setup from the Start menu."));
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":9},{"group":"letsgo_pokemon","recipe":9}]"#).unwrap();
        assert_eq!(still_missing(&dir).as_deref(), Some("This version can add the 15 Mega Evolutions and the 18 Alolan forms with their motions and shiny colours, The gas of GASTLY, KOFFING and WEEZING, drawn as a see-through haze round them, the shiny colours of every Pokémon, Pokémon feet that slide less as they walk and Pokémon eyes drawn whole in the shade (NIDORAN♂'s eye was a dark hole) from your own game files: open FireRed Reforged 3D Setup from the Start menu."));
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":9},{"group":"letsgo_pokemon","recipe":6}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Pokémon that walk with their feet on the ground, Pokémon in their true shape with all their own attack motions and riding motions, flames drawn whole (Charmander's tail and the other fire Pokémon), the 15 Mega Evolutions and the 18 Alolan forms with their motions and shiny colours, The gas of GASTLY, KOFFING and WEEZING, drawn as a see-through haze round them, the shiny colours of every Pokémon, Pokémon feet that slide less as they walk and Pokémon eyes drawn whole in the shade (NIDORAN♂'s eye was a dark hole) from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":9},{"group":"letsgo_pokemon","recipe":15}]"#).unwrap();
        // Older music: recipe 4 gains the repeat without a gap (BL-3051), recipe 5 FireRed's sounds and cries (W-3),
        // recipe 6 the music of a catch (BL-3203).
        std::fs::write(dir.join("music/import.json"), r#"[{"group":"firered_music","recipe":3}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add music that repeats without a gap, FireRed's sounds, fanfares and every Pokémon's cry, the music of a catch, the music of the opening and the songs trainers play when they spot you, the music of the scenes, the music of riding, the music of Silph Co., Cinnabar Island and the fight with a legendary Pokémon, the music of the Sevii Islands, the music of Victory Road, the Pokémon League and the credits, the music of the fight with MEWTWO and sound effects that repeat (the low-HP beep) from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("music/import.json"), r#"[{"group":"firered_music","recipe":5}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add the music of a catch, the music of the opening and the songs trainers play when they spot you, the music of the scenes, the music of riding, the music of Silph Co., Cinnabar Island and the fight with a legendary Pokémon, the music of the Sevii Islands, the music of Victory Road, the Pokémon League and the credits, the music of the fight with MEWTWO and sound effects that repeat (the low-HP beep) from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("music/import.json"), r#"[{"group":"firered_music","recipe":4}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add FireRed's sounds, fanfares and every Pokémon's cry, the music of a catch, the music of the opening and the songs trainers play when they spot you, the music of the scenes, the music of riding, the music of Silph Co., Cinnabar Island and the fight with a legendary Pokémon, the music of the Sevii Islands, the music of Victory Road, the Pokémon League and the credits, the music of the fight with MEWTWO and sound effects that repeat (the low-HP beep) from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        // Recipe 7 (BL-3250): the music of NEW GAME's opening.
        std::fs::write(dir.join("music/import.json"), r#"[{"group":"firered_music","recipe":6}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add the music of the opening and the songs trainers play when they spot you, the music of the scenes, the music of riding, the music of Silph Co., Cinnabar Island and the fight with a legendary Pokémon, the music of the Sevii Islands, the music of Victory Road, the Pokémon League and the credits, the music of the fight with MEWTWO and sound effects that repeat (the low-HP beep) from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        // Older Pokemon too: joined with "and".
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":9},{"group":"letsgo_pokemon","recipe":1}]"#).unwrap();
        assert!(still_missing(&dir).unwrap().contains("all 151 Pokémon, Bulbasaur's eyes, the other Pokémon's eyes, GASTLY's and MEOWTH's eyes and the right animations for nineteen Pokémon, MEOWTH's eyes as they should be, Pokémon that walk with their feet on the ground, Pokémon in their true shape with all their own attack motions"), "{:?}", still_missing(&dir));
        // Pokemon from recipe 4 (0.7.4): recipe 5 gains GASTLY's and MEOWTH's eyes (EY-10) and the clips found by name (BL-3124).
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":9},{"group":"letsgo_pokemon","recipe":4}]"#).unwrap();
        let line = still_missing(&dir).unwrap();
        assert!(line.contains("GASTLY's and MEOWTH's eyes and the right animations for nineteen Pokémon") && !line.contains("Bulbasaur"), "{line}");
        // Pokemon from recipe 5 (0.7.6): its Setup left the fine-tune table out (BL-3135), so recipe 6 gains MEOWTH's eyes.
        std::fs::write(dir.join("music/import.json"), r#"[{"group":"firered_music","recipe":14}]"#).unwrap();
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":9},{"group":"letsgo_pokemon","recipe":5}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add MEOWTH's eyes as they should be, Pokémon that walk with their feet on the ground, Pokémon in their true shape with all their own attack motions and riding motions, flames drawn whole (Charmander's tail and the other fire Pokémon), the 15 Mega Evolutions and the 18 Alolan forms with their motions and shiny colours, The gas of GASTLY, KOFFING and WEEZING, drawn as a see-through haze round them, the shiny colours of every Pokémon, Pokémon feet that slide less as they walk and Pokémon eyes drawn whole in the shade (NIDORAN♂'s eye was a dark hole) from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        // Let's Go scenery from recipe 2 (0.7.3): recipe 3 stands Pallet Town's buildings on their doors and joins it to
        // Route 1 (BL-3101 to BL-3104); recipe 4 (0.10.x) adds Route 22 and Route 4, recipe 5 Viridian Forest and Route 3, recipe 6 Viridian City, recipe 7 Pewter City, recipe 8 Route 2, recipe 9 Route 2's gates and the Museum, recipe 10 Viridian City's lamp posts and level ground, recipe 11 signs standing on the ground, recipe 12 the ground's flowers in their own shapes, recipe 13 Mt. Moon's first two floors, recipe 14 Cerulean City, recipe 16 Route 24 and Route 25 (15 is Mt. Moon's B2F, in 0.13.0), recipe 17 Diglett's Cave, recipe 19 Mt. Moon's deepest floor (B2F), recipe 20 Vermilion City with Routes 5, 6 and 11, recipe 21 Diglett's Cave's south entrance, recipe 22 no invisible walls; from recipe 22, nothing.
        std::fs::write(dir.join("models/import.json"), r#"[{"group":"letsgo_people","recipe":9},{"group":"letsgo_pokemon","recipe":15}]"#).unwrap();
        std::fs::write(dir.join("music/import.json"), r#"[{"group":"firered_music","recipe":14}]"#).unwrap();
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":2}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add doors where you walk in, and Pallet Town and Route 1 joined as one, Let's Go's scenery on Route 22 and Route 4, Let's Go's scenery on Viridian Forest and Route 3, Let's Go's scenery on Viridian City, Let's Go's scenery on Pewter City, Let's Go's scenery on Route 2, doors that work everywhere, Viridian City's lamp posts on the ground and level ground without striped steps, signs standing on the ground, flowers drawn as flowers where flat green squares lay, Let's Go's Mt. Moon, Let's Go's scenery on Cerulean City, Let's Go's scenery on Route 24 and Route 25, Let's Go's Diglett's Cave, Let's Go's Mt. Moon B2F, Let's Go's scenery on Vermilion City, Route 5, Route 6 and Route 11, Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":3}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's scenery on Route 22 and Route 4, Let's Go's scenery on Viridian Forest and Route 3, Let's Go's scenery on Viridian City, Let's Go's scenery on Pewter City, Let's Go's scenery on Route 2, doors that work everywhere, Viridian City's lamp posts on the ground and level ground without striped steps, signs standing on the ground, flowers drawn as flowers where flat green squares lay, Let's Go's Mt. Moon, Let's Go's scenery on Cerulean City, Let's Go's scenery on Route 24 and Route 25, Let's Go's Diglett's Cave, Let's Go's Mt. Moon B2F, Let's Go's scenery on Vermilion City, Route 5, Route 6 and Route 11, Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":4}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's scenery on Viridian Forest and Route 3, Let's Go's scenery on Viridian City, Let's Go's scenery on Pewter City, Let's Go's scenery on Route 2, doors that work everywhere, Viridian City's lamp posts on the ground and level ground without striped steps, signs standing on the ground, flowers drawn as flowers where flat green squares lay, Let's Go's Mt. Moon, Let's Go's scenery on Cerulean City, Let's Go's scenery on Route 24 and Route 25, Let's Go's Diglett's Cave, Let's Go's Mt. Moon B2F, Let's Go's scenery on Vermilion City, Route 5, Route 6 and Route 11, Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":5}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's scenery on Viridian City, Let's Go's scenery on Pewter City, Let's Go's scenery on Route 2, doors that work everywhere, Viridian City's lamp posts on the ground and level ground without striped steps, signs standing on the ground, flowers drawn as flowers where flat green squares lay, Let's Go's Mt. Moon, Let's Go's scenery on Cerulean City, Let's Go's scenery on Route 24 and Route 25, Let's Go's Diglett's Cave, Let's Go's Mt. Moon B2F, Let's Go's scenery on Vermilion City, Route 5, Route 6 and Route 11, Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":6}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's scenery on Pewter City, Let's Go's scenery on Route 2, doors that work everywhere, Viridian City's lamp posts on the ground and level ground without striped steps, signs standing on the ground, flowers drawn as flowers where flat green squares lay, Let's Go's Mt. Moon, Let's Go's scenery on Cerulean City, Let's Go's scenery on Route 24 and Route 25, Let's Go's Diglett's Cave, Let's Go's Mt. Moon B2F, Let's Go's scenery on Vermilion City, Route 5, Route 6 and Route 11, Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":7}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's scenery on Route 2, doors that work everywhere, Viridian City's lamp posts on the ground and level ground without striped steps, signs standing on the ground, flowers drawn as flowers where flat green squares lay, Let's Go's Mt. Moon, Let's Go's scenery on Cerulean City, Let's Go's scenery on Route 24 and Route 25, Let's Go's Diglett's Cave, Let's Go's Mt. Moon B2F, Let's Go's scenery on Vermilion City, Route 5, Route 6 and Route 11, Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":8}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add doors that work everywhere, Viridian City's lamp posts on the ground and level ground without striped steps, signs standing on the ground, flowers drawn as flowers where flat green squares lay, Let's Go's Mt. Moon, Let's Go's scenery on Cerulean City, Let's Go's scenery on Route 24 and Route 25, Let's Go's Diglett's Cave, Let's Go's Mt. Moon B2F, Let's Go's scenery on Vermilion City, Route 5, Route 6 and Route 11, Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":9}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Viridian City's lamp posts on the ground and level ground without striped steps, signs standing on the ground, flowers drawn as flowers where flat green squares lay, Let's Go's Mt. Moon, Let's Go's scenery on Cerulean City, Let's Go's scenery on Route 24 and Route 25, Let's Go's Diglett's Cave, Let's Go's Mt. Moon B2F, Let's Go's scenery on Vermilion City, Route 5, Route 6 and Route 11, Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":10}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add signs standing on the ground, flowers drawn as flowers where flat green squares lay, Let's Go's Mt. Moon, Let's Go's scenery on Cerulean City, Let's Go's scenery on Route 24 and Route 25, Let's Go's Diglett's Cave, Let's Go's Mt. Moon B2F, Let's Go's scenery on Vermilion City, Route 5, Route 6 and Route 11, Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":11}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add flowers drawn as flowers where flat green squares lay, Let's Go's Mt. Moon, Let's Go's scenery on Cerulean City, Let's Go's scenery on Route 24 and Route 25, Let's Go's Diglett's Cave, Let's Go's Mt. Moon B2F, Let's Go's scenery on Vermilion City, Route 5, Route 6 and Route 11, Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":12}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's Mt. Moon, Let's Go's scenery on Cerulean City, Let's Go's scenery on Route 24 and Route 25, Let's Go's Diglett's Cave, Let's Go's Mt. Moon B2F, Let's Go's scenery on Vermilion City, Route 5, Route 6 and Route 11, Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":13}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's scenery on Cerulean City, Let's Go's scenery on Route 24 and Route 25, Let's Go's Diglett's Cave, Let's Go's Mt. Moon B2F, Let's Go's scenery on Vermilion City, Route 5, Route 6 and Route 11, Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":14}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's scenery on Route 24 and Route 25, Let's Go's Diglett's Cave, Let's Go's Mt. Moon B2F, Let's Go's scenery on Vermilion City, Route 5, Route 6 and Route 11, Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":16}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's Diglett's Cave, Let's Go's Mt. Moon B2F, Let's Go's scenery on Vermilion City, Route 5, Route 6 and Route 11, Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":17}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's Mt. Moon B2F, Let's Go's scenery on Vermilion City, Route 5, Route 6 and Route 11, Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":19}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's scenery on Vermilion City, Route 5, Route 6 and Route 11, Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":20}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's Diglett's Cave south entrance, every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":21}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add every blocked tile outdoors showing what blocks it, so no invisible walls, Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":22}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's own numbers for the wild Pokémon seen in the grass, Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":23}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's scenery on Celadon City, Lavender Town, Fuchsia City, Routes 7 to 10 and 12 to 18 and Rock Tunnel's two floors, Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":24}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Let's Go's scenery on Route 23, the Indigo Plateau and Victory Road's three floors, the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":25}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add the S.S. ANNE's dock outdoors and ground in each area's own colour, the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":27}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add the S.S. ANNE's dock walkway on its own planks, Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":28}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Route 17 (the Cycling Road): where Let's Go's ground ends beside the lane, the ground the game draws continues level across the slope with the road beside it, Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":29}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Nugget Bridge on Route 24 drawn as one bridge, not two decks side by side, Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":30}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add Pokémon Centers and houses with their doors on the right cells, BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":31}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add BILL's Sea Cottage as Let's Go's own cottage, not a Poké Mart, houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":32}]"#).unwrap();
        assert_eq!(
            still_missing(&dir).as_deref(),
            Some("This version can add houses and other buildings thinning only where they hide Red, never opening up, the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu.")
        );
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":33}]"#).unwrap();
        assert_eq!(still_missing(&dir).as_deref(), Some("This version can add the Underground Path's huts and the Saffron gatehouses as buildings of their own and one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu."));
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":37}]"#).unwrap();
        assert_eq!(still_missing(&dir).as_deref(), Some("This version can add one S.S. ANNE at the dock, and she is the one that sails from your own game files: open FireRed Reforged 3D Setup from the Start menu."));
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":38}]"#).unwrap();
        assert_eq!(still_missing(&dir), None);
        std::fs::write(dir.join("letsgo/import.json"), r#"[{"group":"letsgo_scenery","recipe":2}]"#).unwrap();
        // A newer version's import: no line for it.
        std::fs::write(dir.join("music/import.json"), r#"[{"group":"firered_music","recipe":14}]"#).unwrap();
        assert!(!still_missing(&dir).unwrap().contains("music"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
