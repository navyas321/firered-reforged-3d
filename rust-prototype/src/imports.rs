//! The game's one line about the player's own game files (BL-2928 step A3, design
//! SETUP-what-to-add-again.md 3.4, S-3 and D-58): once per version, and only when an import made by an
//! older version is still waiting after the update (Setup adds again by itself what it can).
use std::path::Path;

/// The recipe table Setup writes its notes against (installer/recipes.json).
const RECIPES: &str = include_str!("../../installer/recipes.json");

/// What each import group is at on this PC ("firered=3, letsgo=7": the recipe number in each folder's import.json), for a crash-log entry;
/// "none" when no import has been made.
pub(super) fn recipes_on_disk(assets: &Path) -> String {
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

    /// The notes Setup writes, as `assets` holds them: every group at the recipe `have(group)` says.
    fn write_notes(dir: &std::path::Path, table: &serde_json::Value, have: &dyn Fn(&str, u64) -> u64) {
        let mut by_folder: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for r in table["recipes"].as_array().unwrap() {
            let (group, folder, current) = (r["group"].as_str().unwrap(), r["folder"].as_str().unwrap(), r["recipe"].as_u64().unwrap());
            let folder = folder.strip_prefix("assets/").unwrap_or(folder).to_string();
            by_folder.entry(folder).or_default().push(format!(r#"{{"group":"{group}","recipe":{}}}"#, have(group, current)));
        }
        for (folder, notes) in by_folder {
            std::fs::create_dir_all(dir.join(&folder)).unwrap();
            std::fs::write(dir.join(&folder).join("import.json"), format!("[{}]", notes.join(","))).unwrap();
        }
    }

    /// The line an import at `have` of one group is still missing, from the recipe table itself (its gains after `have`, in recipe order, the
    /// last one after "and"), so a merged recipe cannot break this test: the expected text is built from the same table, not written out.
    fn expected(table: &serde_json::Value, group: &str, have: u64) -> Option<String> {
        let r = table["recipes"].as_array().unwrap().iter().find(|r| r["group"] == group).unwrap();
        let mut gains: Vec<(u64, String)> = r["gains"].as_object().into_iter().flatten().filter_map(|(n, g)| Some((n.parse().ok()?, g.as_str()?.to_string()))).filter(|(n, _)| *n > have).collect();
        gains.sort();
        let gains: Vec<String> = gains.into_iter().map(|(_, g)| g).collect();
        let joined = match gains.as_slice() {
            [] => return None,
            [one] => one.clone(),
            [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
        };
        Some(format!("This version can add {joined} from your own game files: open FireRed Reforged 3D Setup from the Start menu."))
    }

    #[test]
    fn the_line_names_what_an_older_import_is_still_missing() {
        let table: serde_json::Value = serde_json::from_str(RECIPES).unwrap();
        let dir = std::env::temp_dir().join(format!("fr3d-imports-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Nothing added at all: no line.
        assert_eq!(still_missing(&dir), None);
        // Current imports: no line.
        write_notes(&dir, &table, &|_, current| current);
        assert_eq!(still_missing(&dir), None);
        // Each group alone, behind by one recipe, by half and from its first: the line is the table's gains after that recipe.
        for r in table["recipes"].as_array().unwrap() {
            let (group, current) = (r["group"].as_str().unwrap(), r["recipe"].as_u64().unwrap());
            for have in [current - 1, (1 + current) / 2, 1] {
                write_notes(&dir, &table, &|g, c| if g == group { have } else { c });
                assert_eq!(still_missing(&dir), expected(&table, group, have), "{group} from recipe {have}");
            }
        }
        // A newer version's import: no line for it.
        write_notes(&dir, &table, &|_, current| current + 1);
        assert_eq!(still_missing(&dir), None);
        // Two groups behind: the lines join, the line says what it adds once.
        write_notes(&dir, &table, &|g, c| if g == "letsgo_scenery" || g == "firered_music" { c - 1 } else { c });
        let both = still_missing(&dir).expect("two groups are behind");
        for g in ["letsgo_scenery", "firered_music"] {
            let line = expected(&table, g, table["recipes"].as_array().unwrap().iter().find(|r| r["group"] == g).unwrap()["recipe"].as_u64().unwrap() - 1).unwrap();
            let gain = line.trim_start_matches("This version can add ").split(" from your own game files").next().unwrap().to_string();
            assert!(both.contains(&gain), "{g}'s gain is in {both}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
