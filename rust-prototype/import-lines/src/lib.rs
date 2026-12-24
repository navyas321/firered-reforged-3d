//! (The crate fr3d-import-lines: the tables behind the game's start-up lines, small so their tests compile in seconds.)
//! The game's one line about the player's own game files (BL-2928 step A3, design
//! SETUP-what-to-add-again.md 3.4, S-3 and D-58): once per version, and only when an import made by an
//! older version is still waiting after the update (Setup adds again by itself what it can).
use std::path::Path;

/// The table Setup writes its notes against (the join of installer/recipes, made by the build: D-1039): each group's rows, and the frozen recipe
/// number the notes of older versions say (design SETUP-BY-AREA 2.1, R4).
pub const RECIPES: &str = include_str!(concat!(env!("OUT_DIR"), "/recipes.json"));

/// What each import group is at on this PC ("firered=3, letsgo=7": the recipe number in each folder's import.json), for a crash-log entry;
/// "none" when no import has been made.
pub fn recipes_on_disk(assets: &Path) -> String {
    let Some(table) = serde_json::from_str::<serde_json::Value>(RECIPES).ok() else { return "unknown".into() };
    let mut have: Vec<String> = Vec::new();
    for r in table["recipes"].as_array().into_iter().flatten() {
        let (Some(group), Some(folder)) = (r["group"].as_str(), r["folder"].as_str()) else { continue };
        let folder = folder.strip_prefix("assets/").unwrap_or(folder);
        let Ok(text) = std::fs::read_to_string(assets.join(folder).join("import.json")) else { continue };
        let notes: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        if let Some(n) = notes.as_array().into_iter().flatten().find(|n| n["group"] == group).and_then(|n| n["recipe"].as_u64()) {
            have.push(format!("{group}={n}"));
        }
    }
    if have.is_empty() { "none".into() } else { have.join(", ") }
}

/// Whether the install cannot draw a manifest entry: a scene file is not there, or the map's ground is the game's own (drawn from the height map)
/// and its height file is not. The one rule `scenery_from` and the start-up line about a stale install both ask.
pub fn entry_left_out(entry: &serde_json::Value, root: &std::path::Path) -> bool {
    let files_missing = entry["scenes"].as_array().into_iter().flatten().filter_map(|e| e["path"].as_str()).any(|p| !root.join(p).is_file());
    let ground_missing = entry["ground"].as_str() == Some("firered") && !entry["heights"].as_str().is_some_and(|p| root.join(p).is_file());
    files_missing || ground_missing
}

/// The maps the manifest in the assets folder lists that the install cannot draw (none without a manifest: FireRed alone has no Let's Go scenery).
pub fn scenery_left_out(assets: &std::path::Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(assets.join("letsgo/scenery.json")) else { return Vec::new() };
    let Ok(manifest) = serde_json::from_str::<serde_json::Value>(&text) else { return Vec::new() };
    manifest.as_object().into_iter().flatten().filter(|(_, e)| entry_left_out(e, assets)).map(|(m, _)| m.clone()).collect()
}

/// The line when the install lacks files its scenery manifest lists (assets of an older recipe, a Setup that did not finish): those places show
/// FireRed's blocks (models.rs `scenery_from`), and the player is told why. Shown at every start while it is true; None for a whole install or none.
pub fn stale_scenery(assets: &Path) -> Option<String> {
    (!scenery_left_out(assets).is_empty()).then(|| "Part of this install's Let's Go scenery is missing, so some places show plain blocks: open FireRed Reforged 3D Setup from the Start menu to finish it.".to_string())
}

/// The line when FireRed's own part of Setup was never made: every group of installer/recipes.json whose `from` is FireRed (the battle pictures,
/// the music, the item pictures) has no note and an empty or absent folder (Setup's own test for a group with no note, notes.rs `inferred`: an
/// install whose folder holds files has that group). Without them the game starts with no battle sprites, music or item pictures, so the player is
/// told, naming what the groups give (the gains of their rows, joined as `still_missing` joins a missing row's). Shown at every start while it is
/// true. A part made in pieces (one FireRed group there, another not) is the update's business (`still_missing`, `stale_items`), and a Let's Go or
/// other group never made is not named: those files are the player's to add.
pub fn never_made(assets: &Path) -> Option<String> {
    never_made_of(RECIPES, assets)
}

/// The same against any table's text.
fn never_made_of(recipes: &str, assets: &Path) -> Option<String> {
    let table: serde_json::Value = serde_json::from_str(recipes).expect("installer/recipes.json (embedded in the game) is not valid JSON");
    let mut gains: Vec<String> = Vec::new();
    let mut groups = 0;
    for r in table["recipes"].as_array().expect("installer/recipes.json has no \"recipes\" list").iter().filter(|r| r["from"] == "FireRed") {
        let folder = r["folder"].as_str().unwrap_or_else(|| panic!("recipes.json: FireRed group {} has no folder", r["group"]));
        let rows = r["rows"].as_array().unwrap_or_else(|| panic!("recipes.json: FireRed group {} has no rows", r["group"]));
        let folder = assets.join(folder.strip_prefix("assets/").unwrap_or_else(|| panic!("recipes.json: folder {folder} of a FireRed group is not under assets/")));
        // Anything in the folder (a note, a file) means the group was made: whatever is wrong with it is not "never made".
        match std::fs::read_dir(&folder) {
            Ok(mut d) => {
                if d.next().is_some() {
                    return None;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => panic!("cannot read {}: {e}", folder.display()),
        }
        groups += 1;
        for g in rows.iter().filter_map(|row| row["gains"].as_str()) {
            if !gains.iter().any(|x| x == g) {
                gains.push(g.to_string());
            }
        }
    }
    if groups == 0 {
        return None;
    }
    let joined = match gains.as_slice() {
        [] => panic!("recipes.json: the FireRed groups have no row that gains anything"),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    };
    Some(format!("This install never made {joined} from your own FireRed files, so the game has none of them: open FireRed Reforged 3D Setup from the Start menu."))
}

/// The line, or None when every import Setup's notes describe is current (or nothing was ever added).
pub fn still_missing(assets: &Path) -> Option<String> {
    still_missing_of(RECIPES, assets)
}

/// The same against any table's text. An import lacks a row when its note neither lists the row's id nor says a
/// recipe number at or past the number the row was (`was`); the line names the gains of the rows it lacks.
fn still_missing_of(recipes: &str, assets: &Path) -> Option<String> {
    let table: serde_json::Value = serde_json::from_str(recipes).ok()?;
    let mut gains: Vec<String> = Vec::new();
    // The gains by group, in the table's order: a group that adds more than one is read as its own phrase.
    let mut by_group: Vec<Vec<String>> = Vec::new();
    for r in table["recipes"].as_array()? {
        let (Some(group), Some(folder), Some(rows)) = (r["group"].as_str(), r["folder"].as_str(), r["rows"].as_array()) else { continue };
        let folder = folder.strip_prefix("assets/").unwrap_or(folder);
        let noted = |folder: &str, group: &str| {
            let text = std::fs::read_to_string(assets.join(folder).join("import.json")).ok()?;
            serde_json::from_str::<serde_json::Value>(&text).ok()?.as_array()?.iter().find(|n| n["group"] == group).cloned()
        };
        // 2.0.0's made world has no note in an install made before it: with Let's Go's scenery there, it holds none of its rows
        // (Setup's own rule, notes.rs ADDED_LATER).
        let Some(note) = noted(folder, group).or_else(|| (group == "letsgo_world" && noted("letsgo", "letsgo_scenery").is_some()).then(Default::default)) else { continue };
        let have = note["recipe"].as_u64().unwrap_or(0);
        let held: Vec<&str> = note["rows"].as_array().into_iter().flatten().filter_map(|id| id.as_str()).collect();
        // A newer version's import (a number past the last one, or a row this table does not list): no line for it.
        // (A group born after the numbering stopped has no numbered row: its frozen number is its last one, as Setup reads it.)
        let last = rows.iter().filter_map(|row| row["was"].as_u64()).max().unwrap_or(0);
        if have > last.max(r["recipe"].as_u64().unwrap_or(1)) || held.iter().any(|id| !rows.iter().any(|row| row["id"] == *id)) {
            continue;
        }
        // In the table's order, which is the order the rows were added in.
        let mut mine: Vec<String> = Vec::new();
        for row in rows {
            let holds = row["was"].as_u64().is_some_and(|n| n <= have) || row["id"].as_str().is_some_and(|id| held.contains(&id));
            if let (false, Some(g)) = (holds, row["gains"].as_str()) {
                if !gains.iter().any(|x| x == g) {
                    gains.push(g.to_string());
                    mine.push(g.to_string());
                }
            }
        }
        if !mine.is_empty() {
            by_group.push(mine);
        }
    }
    let phrase = |gains: &[String]| match gains {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    };
    // One gain a group: one list ("a, b and c"). A group with several keeps its own "x and y", the groups set apart by a semicolon, so each
    // group's gains read whole and none is said twice.
    let joined = if by_group.iter().all(|g| g.len() == 1) { phrase(&gains) } else { by_group.iter().map(|g| phrase(g)).collect::<Vec<_>>().join("; ") };
    if gains.is_empty() {
        return None;
    }
    Some(format!("This version can add {joined} from your own game files: open FireRed Reforged 3D Setup from the Start menu."))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder under the temp folder that is gone when the test ends, named per process and per use (as the game's TestPath).
    struct TestPath(std::path::PathBuf);
    impl TestPath {
        fn new(name: impl AsRef<str>) -> Self {
            Self(std::env::temp_dir().join(name.as_ref()))
        }
    }
    impl std::ops::Deref for TestPath {
        type Target = std::path::PathBuf;
        fn deref(&self) -> &std::path::PathBuf {
            &self.0
        }
    }
    impl AsRef<std::path::Path> for TestPath {
        fn as_ref(&self) -> &std::path::Path {
            &self.0
        }
    }
    impl Drop for TestPath {
        fn drop(&mut self) {
            if !std::thread::panicking() {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }
    fn test_run_id() -> String {
        static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        format!("{}-{}", std::process::id(), RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }

    /// The notes Setup writes, as `assets` holds them: every group as `note(group, its frozen number)` says it (the note's fields after the group).
    fn write_notes(dir: &std::path::Path, table: &serde_json::Value, note: &dyn Fn(&str, u64) -> String) {
        let mut by_folder: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for r in table["recipes"].as_array().unwrap() {
            let (group, folder, current) = (r["group"].as_str().unwrap(), r["folder"].as_str().unwrap(), r["recipe"].as_u64().unwrap());
            let folder = folder.strip_prefix("assets/").unwrap_or(folder).to_string();
            by_folder.entry(folder).or_default().push(format!(r#"{{"group":"{group}",{}}}"#, note(group, current)));
        }
        for (folder, notes) in by_folder {
            std::fs::create_dir_all(dir.join(&folder)).unwrap();
            std::fs::write(dir.join(&folder).join("import.json"), format!("[{}]", notes.join(","))).unwrap();
        }
    }

    /// A note as the versions before the rows wrote it: the recipe number alone.
    fn numbered(n: u64) -> String {
        format!(r#""recipe":{n}"#)
    }

    /// A note as this version's Setup writes it: the frozen number and every row of the group by its id.
    fn whole(table: &serde_json::Value, group: &str) -> String {
        let r = table["recipes"].as_array().unwrap().iter().find(|r| r["group"] == group).unwrap();
        let ids: Vec<&str> = r["rows"].as_array().unwrap().iter().filter_map(|row| row["id"].as_str()).collect();
        format!(r#""recipe":{},"rows":{}"#, r["recipe"], serde_json::json!(ids))
    }

    /// The line an import at the number `have` of one group is still missing, from the table itself (the gains of its rows after that number, in
    /// the table's order, the last one after "and"), so a merged row cannot break this test: the expected text is built from the same table, not written out.
    fn expected(table: &serde_json::Value, group: &str, have: u64) -> Option<String> {
        let r = table["recipes"].as_array().unwrap().iter().find(|r| r["group"] == group).unwrap();
        let gains: Vec<String> = r["rows"].as_array().unwrap().iter().filter(|row| row["was"].as_u64().is_none_or(|n| n > have)).filter_map(|row| row["gains"].as_str().map(String::from)).collect();
        // A gain two rows share (Lavender's road, fixed in 1.2.1 and again in 1.2.2) is one phrase for the player: once each, in the table's order.
        let gains: Vec<String> = gains.iter().enumerate().filter(|(i, g)| !gains[..*i].contains(g)).map(|(_, g)| g.clone()).collect();
        let joined = match gains.as_slice() {
            [] => return None,
            [one] => one.clone(),
            [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
        };
        Some(format!("This version can add {joined} from your own game files: open FireRed Reforged 3D Setup from the Start menu."))
    }

    /// The line a table's FireRed groups give when none was made: their rows' gains in the table's order, once each, the last after "and".
    fn never_made_expected(table: &serde_json::Value) -> String {
        let mut gains: Vec<String> = Vec::new();
        for r in table["recipes"].as_array().unwrap().iter().filter(|r| r["from"] == "FireRed") {
            for g in r["rows"].as_array().unwrap().iter().filter_map(|row| row["gains"].as_str()) {
                if !gains.iter().any(|x| x == g) {
                    gains.push(g.to_string());
                }
            }
        }
        let (last, rest) = gains.split_last().unwrap();
        format!("This install never made {} and {last} from your own FireRed files, so the game has none of them: open FireRed Reforged 3D Setup from the Start menu.", rest.join(", "))
    }

    /// FireRed's part of Setup never made (every FireRed group without a note and without files) is named, whole; any file or note in a FireRed
    /// group's folder, or the Let's Go groups' absence, is not that.
    #[test]
    fn a_firered_part_never_made_is_named() {
        let table: serde_json::Value = serde_json::from_str(RECIPES).unwrap();
        let folder_of = |group: &str| table["recipes"].as_array().unwrap().iter().find(|r| r["group"] == group).unwrap()["folder"].as_str().unwrap().strip_prefix("assets/").unwrap().to_string();
        let dir = TestPath::new(format!("fr3d-never-made-{}", test_run_id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // The table's FireRed groups are the three the row names, and Let's Go's are not among them.
        let firered: Vec<&str> = table["recipes"].as_array().unwrap().iter().filter(|r| r["from"] == "FireRed").map(|r| r["group"].as_str().unwrap()).collect();
        assert_eq!(firered, ["firered_battle", "firered_music", "firered_items"]);
        // Nothing made at all: the whole line, built from the table.
        assert_eq!(never_made(&dir), Some(never_made_expected(&table)));
        // The folders exist but are empty: the same.
        for g in &firered {
            std::fs::create_dir_all(dir.join(folder_of(g))).unwrap();
        }
        assert_eq!(never_made(&dir), Some(never_made_expected(&table)));
        // Only Let's Go's groups made (their notes and files): FireRed's part is still never made, and the line says nothing of Let's Go.
        write_notes(&dir, &table, &|g, _| whole(&table, g));
        for g in &firered {
            let _ = std::fs::remove_dir_all(dir.join(folder_of(g)));
        }
        assert_eq!(never_made(&dir), Some(never_made_expected(&table)));
        // Every group made (the notes as Setup writes them): no line.
        write_notes(&dir, &table, &|g, _| whole(&table, g));
        assert_eq!(never_made(&dir), None);
        // One FireRed group's folder holds a file and no note (an install from before the notes: Setup counts it made), or a note that cannot be
        // read: not "never made", the other groups' absence does not make the line.
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(folder_of("firered_music"))).unwrap();
        std::fs::write(dir.join(folder_of("firered_music")).join("field.ogg"), b"x").unwrap();
        assert_eq!(never_made(&dir), None, "a folder with a file");
        std::fs::remove_file(dir.join(folder_of("firered_music")).join("field.ogg")).unwrap();
        std::fs::write(dir.join(folder_of("firered_music")).join("import.json"), "not json").unwrap();
        assert_eq!(never_made(&dir), None, "a note that cannot be read");
        // A table with no FireRed group: no line.
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(never_made_of(r#"{"recipes":[]}"#, &dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The joining, against a small table written out: gains in the table's order, once each, the last after "and".
    #[test]
    fn the_never_made_line_joins_gains_once_each() {
        let dir = TestPath::new(format!("fr3d-never-made-join-{}", test_run_id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let table = r#"{"recipes":[
            {"group":"g1","from":"FireRed","folder":"assets/one","rows":[{"gains":"a"},{"gains":"b"},{"id":"no gain"}]},
            {"group":"g2","from":"FireRed","folder":"assets/two","rows":[{"gains":"a"},{"gains":"c"}]},
            {"group":"g3","from":"Let's Go","folder":"assets/three","rows":[{"gains":"z"}]}]}"#;
        assert_eq!(
            never_made_of(table, &dir).as_deref(),
            Some("This install never made a, b and c from your own FireRed files, so the game has none of them: open FireRed Reforged 3D Setup from the Start menu.")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_line_names_what_an_older_import_is_still_missing() {
        let table: serde_json::Value = serde_json::from_str(RECIPES).unwrap();
        let dir = TestPath::new(format!("fr3d-imports-{}", test_run_id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Nothing added at all: no line.
        assert_eq!(still_missing(&dir), None);
        // Current imports: no line.
        write_notes(&dir, &table, &|g, _| whole(&table, g));
        assert_eq!(still_missing(&dir), None);
        // Each group alone, behind by one recipe, by half and from its first: the line is the gains of the table's rows after that number.
        for r in table["recipes"].as_array().unwrap() {
            let (group, current) = (r["group"].as_str().unwrap(), r["recipe"].as_u64().unwrap());
            for have in [current - 1, (1 + current) / 2, 1] {
                write_notes(&dir, &table, &|g, _| if g == group { numbered(have) } else { whole(&table, g) });
                assert_eq!(still_missing(&dir), expected(&table, group, have), "{group} from recipe {have}");
            }
        }
        // A newer version's import: no line for it.
        write_notes(&dir, &table, &|_, current| numbered(current + 1));
        assert_eq!(still_missing(&dir), None);
        // Two groups behind: the lines join, the line says what it adds once.
        write_notes(&dir, &table, &|g, c| if g == "letsgo_scenery" || g == "firered_music" { numbered(c - 1) } else { whole(&table, g) });
        let both = still_missing(&dir).expect("two groups are behind");
        for g in ["letsgo_scenery", "firered_music"] {
            let line = expected(&table, g, table["recipes"].as_array().unwrap().iter().find(|r| r["group"] == g).unwrap()["recipe"].as_u64().unwrap() - 1).unwrap();
            let gain = line.trim_start_matches("This version can add ").split(" from your own game files").next().unwrap().to_string();
            assert!(both.contains(&gain), "{g}'s gain is in {both}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 2.0.0 started without the made world (its files moved, or its stage did not finish): the line names it, though no note does.
    #[test]
    fn the_line_names_the_made_world_an_install_with_lets_go_lacks() {
        let table: serde_json::Value = serde_json::from_str(RECIPES).unwrap();
        let dir = TestPath::new(format!("fr3d-world-line-{}", test_run_id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        write_notes(&dir, &table, &|g, _| whole(&table, g));
        std::fs::remove_file(dir.join("letsgo/world/import.json")).unwrap();
        let line = still_missing(&dir).expect("the world is missing");
        assert!(line.contains("Let's Go's whole Kanto"), "{line}");
        std::fs::remove_file(dir.join("letsgo/import.json")).unwrap();
        assert_eq!(still_missing(&dir), None, "no Let's Go scenery: the world is the player's to add");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Rows instead of numbers (SETUP-BY-AREA 2.1, R4): a row added to the table has no number, so the frozen number in a note cannot say
    /// whether the import has it. The note's own list of row ids does.
    #[test]
    fn a_row_without_a_number_is_missing_until_the_note_lists_it() {
        let shipped: serde_json::Value = serde_json::from_str(RECIPES).unwrap();
        let mut table = shipped.clone();
        let kinds = table["recipes"].as_array_mut().unwrap().iter_mut().find(|r| r["group"] == "letsgo_pokemon").unwrap();
        kinds["rows"].as_array_mut().unwrap().push(serde_json::json!({"id": "look-route-24-ledges", "areas": ["route24"], "gains": "Route 24's ledges"}));
        let text = table.to_string();
        let dir = TestPath::new(format!("fr3d-import-rows-{}", test_run_id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // The premise: the row this test adds is new to the kinds (the shipped kinds may already have rows without a number, D-704).
        let shipped_kinds: Vec<String> = shipped["recipes"].as_array().unwrap().iter().find(|r| r["group"] == "letsgo_pokemon").unwrap()["rows"].as_array().unwrap().iter().filter_map(|row| row["id"].as_str().map(String::from)).collect();
        assert!(!shipped_kinds.iter().any(|id| id == "look-route-24-ledges"), "this test adds a kinds row the shipped table does not have");
        // Every import as this version writes it: current for the shipped table, one row behind for the table with the new row.
        write_notes(&dir, &shipped, &|g, _| whole(&shipped, g));
        assert_eq!(still_missing(&dir), None);
        assert_eq!(still_missing_of(&text, &dir).as_deref(), Some("This version can add Route 24's ledges from your own game files: open FireRed Reforged 3D Setup from the Start menu."));
        // Made again by the Setup that has the row: its note lists the row, and nothing is missing.
        let mut with_row = shipped_kinds.clone();
        with_row.push("look-route-24-ledges".to_string());
        write_notes(&dir, &shipped, &|g, current| if g == "letsgo_pokemon" { format!(r#""recipe":{current},"rows":{}"#, serde_json::json!(with_row)) } else { whole(&shipped, g) });
        assert_eq!(still_missing_of(&text, &dir), None);
        // The same note read by a game whose table lacks that row: a newer version's import, no line.
        assert_eq!(still_missing(&dir), None);
        // A note with no number at all (only the rows it lists) lacks every other row of its group.
        write_notes(&dir, &shipped, &|g, current| if g == "letsgo_effects" { r#""rows":["letsgo_effects-1"]"#.to_string() } else { whole(&shipped, g) });
        assert_eq!(still_missing(&dir), expected(&shipped, "letsgo_effects", 1));
        // An install whose every import is at its last number (0.18.1): the line names what the rows added since would add.
        write_notes(&dir, &shipped, &|_, current| numbered(current));
        let since: Vec<&str> = shipped["recipes"].as_array().unwrap().iter().flat_map(|r| r["rows"].as_array().unwrap()).filter(|row| !row["was"].is_u64()).filter_map(|row| row["gains"].as_str()).collect();
        let line = still_missing(&dir);
        assert_eq!(line.is_some(), !since.is_empty());
        for gain in since {
            assert!(line.as_deref().unwrap().contains(gain), "{gain}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The stale-install line: a manifest naming a scene file the install does not have says Setup needs to run; a whole install, and no manifest
    /// (FireRed alone), say nothing.
    #[test]
    fn an_install_missing_scenery_files_says_so_and_a_whole_one_does_not() {
        let dir = TestPath::new(format!("fr3d-stale-{}", test_run_id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("letsgo")).unwrap();
        assert_eq!(stale_scenery(&dir), None, "no manifest: FireRed alone");
        std::fs::write(dir.join("letsgo/a_0.glb"), b"glb").unwrap();
        std::fs::write(dir.join("letsgo/scenery.json"), r#"{"a": {"scenes": [{"path": "letsgo/a_0.glb"}]}}"#).unwrap();
        assert_eq!(stale_scenery(&dir), None, "every file is there");
        std::fs::write(dir.join("letsgo/scenery.json"), r#"{"a": {"scenes": [{"path": "letsgo/a_0.glb"}]}, "b": {"scenes": [{"path": "letsgo/b_0.glb"}]}}"#).unwrap();
        assert!(stale_scenery(&dir).is_some_and(|l| l.contains("Setup")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
