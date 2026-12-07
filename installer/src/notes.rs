//! What each import made (BL-2928 step A1, design SETUP-what-to-add-again.md 3.1-3.2).
//!
//! Every group of imported files gets a note beside it (`import.json` in its folder, a list because
//! the people and the Pokémon share `assets/models`): the group, its recipe number, the Setup version
//! that made it, the date, the name, size and fingerprint of the file it came from (never the file,
//! never a key) and the counts. Comparing a note with the recipe table gives the group's state.
use std::path::{Path, PathBuf};

/// The current recipe of every group, shared with the game (recipes.json beside this crate).
pub const RECIPES_JSON: &str = include_str!("../recipes.json");

#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    pub group: String,
    pub folder: String,
    pub from: String,
    pub recipe: u32,
    /// The import scripts that make this group and nothing else, in the order they run.
    pub stages: Vec<String>,
    /// The groups whose files this group's scripts read: when one of them is made, this one is made too.
    pub needs: Vec<String>,
    /// One plain line per recipe number above 1: what that recipe added.
    pub changes: Vec<(u32, String)>,
    /// Per recipe number above 1: what adding the files again gets ("all 151 Pokémon").
    pub gains: Vec<(u32, String)>,
}

pub fn recipes() -> Vec<Recipe> {
    let v: serde_json::Value = serde_json::from_str(RECIPES_JSON).expect("recipes.json");
    v["recipes"]
        .as_array()
        .into_iter()
        .flatten()
        // A group with "enabled": false is only described (`optional_row`): never made, never given a note.
        .filter(|r| r["enabled"].as_bool().unwrap_or(true))
        .map(|r| {
            let mut r = Recipe {
            group: r["group"].as_str().unwrap_or_default().into(),
            folder: r["folder"].as_str().unwrap_or_default().into(),
            from: r["from"].as_str().unwrap_or_default().into(),
            recipe: r["recipe"].as_u64().unwrap_or(1) as u32,
            stages: r["stages"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect(),
            needs: r["needs"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect(),
            changes: r["changes"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.parse().ok()?, v.as_str()?.to_string())))
                .collect(),
            gains: r["gains"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.parse().ok()?, v.as_str()?.to_string())))
                .collect(),
            };
            // The table's keys come back in text order ("10" before "2"): the recipes are in number order.
            r.changes.sort_by_key(|(n, _)| *n);
            r.gains.sort_by_key(|(n, _)| *n);
            r
        })
        .collect()
}

/// The row Setup shows for a group that is switched off in recipes.json: the file it takes, what it will add and what the
/// player sees without it (the owner's rule, road item 9: every extra game is optional and says what it adds).
#[derive(Clone, Debug, PartialEq)]
pub struct OptionalRow {
    pub takes: String,
    pub adds: String,
    pub without: String,
}

pub fn optional_row(group: &str) -> Option<OptionalRow> {
    let v: serde_json::Value = serde_json::from_str(RECIPES_JSON).ok()?;
    let r = v["recipes"].as_array()?.iter().find(|r| r["group"] == group && r["enabled"] == false)?;
    Some(OptionalRow { takes: r["takes"].as_str()?.into(), adds: r["adds"].as_str()?.into(), without: r["without"].as_str()?.into() })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub name: String,
    pub size: u64,
    pub fingerprint: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub group: String,
    pub recipe: u32,
    pub version: String,
    pub date: String,
    pub sources: Vec<Source>,
    pub counts: String,
}

/// SHA-1 of the size and the first and last MiB: tells "the same file" from "a different file"
/// without reading a 4 GB game.
pub fn fingerprint(path: &Path) -> std::io::Result<Source> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path)?;
    let size = f.metadata()?.len();
    let mut h = sha1_smol::Sha1::new();
    h.update(&size.to_le_bytes());
    let mut buf = vec![0u8; 1 << 20];
    let n = f.read(&mut buf)?;
    h.update(&buf[..n]);
    if size > (2 << 20) {
        f.seek(SeekFrom::End(-(1 << 20)))?;
        let n = f.read(&mut buf)?;
        h.update(&buf[..n]);
    }
    Ok(Source {
        name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        size,
        fingerprint: h.digest().to_string(),
    })
}

fn note_json(n: &Note) -> serde_json::Value {
    serde_json::json!({
        "group": n.group, "recipe": n.recipe, "version": n.version, "date": n.date, "counts": n.counts,
        "sources": n.sources.iter().map(|s| serde_json::json!({"name": s.name, "size": s.size, "fingerprint": s.fingerprint})).collect::<Vec<_>>(),
    })
}

fn note_from(v: &serde_json::Value) -> Option<Note> {
    Some(Note {
        group: v["group"].as_str()?.into(),
        recipe: v["recipe"].as_u64()? as u32,
        version: v["version"].as_str().unwrap_or_default().into(),
        date: v["date"].as_str().unwrap_or_default().into(),
        counts: v["counts"].as_str().unwrap_or_default().into(),
        sources: v["sources"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| {
                Some(Source {
                    name: s["name"].as_str()?.into(),
                    size: s["size"].as_u64().unwrap_or(0),
                    fingerprint: s["fingerprint"].as_str().unwrap_or_default().into(),
                })
            })
            .collect(),
    })
}

fn note_path(dir: &Path, folder: &str) -> PathBuf {
    dir.join(folder).join("import.json")
}

/// Every note in the install folder.
pub fn read(dir: &Path) -> Vec<Note> {
    let mut folders: Vec<String> = recipes().into_iter().map(|r| r.folder).collect();
    // Groups that share a folder are not always side by side in the table: each folder read once.
    folders.sort();
    folders.dedup();
    let mut out = Vec::new();
    for folder in folders {
        let Ok(text) = std::fs::read_to_string(note_path(dir, &folder)) else { continue };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        out.extend(v.as_array().into_iter().flatten().filter_map(note_from));
    }
    out
}

/// Writes (or replaces) the notes for these groups, keeping the other groups' notes in a shared folder.
pub fn write(dir: &Path, notes: &[Note]) -> std::io::Result<()> {
    let table = recipes();
    for note in notes {
        let Some(r) = table.iter().find(|r| r.group == note.group) else { continue };
        let path = note_path(dir, &r.folder);
        let mut list: Vec<Note> = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .map(|v| v.as_array().into_iter().flatten().filter_map(note_from).collect())
            .unwrap_or_default();
        list.retain(|n| n.group != note.group);
        list.push(note.clone());
        let text = serde_json::to_string_pretty(&list.iter().map(note_json).collect::<Vec<_>>()).unwrap_or_default();
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &path)?;
    }
    Ok(())
}

/// A note for `group` at its current recipe.
pub fn note(group: &str, sources: Vec<Source>, counts: &str) -> Note {
    let recipe = recipes().into_iter().find(|r| r.group == group).map_or(1, |r| r.recipe);
    Note {
        group: group.into(),
        recipe,
        version: env!("CARGO_PKG_VERSION").into(),
        date: today(),
        sources,
        counts: counts.into(),
    }
}

/// Today's date as YYYY-MM-DD (UTC), from the system clock.
fn today() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as i64;
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    NotAdded,
    UpToDate,
    /// What the newer recipes add, in plain words.
    CanBeImproved(Vec<String>),
    MadeByNewer,
}

impl State {
    pub fn name(&self) -> &'static str {
        match self {
            State::NotAdded => "not added",
            State::UpToDate => "up to date",
            State::CanBeImproved(_) => "can be improved",
            State::MadeByNewer => "made by a newer version",
        }
    }
}

/// The recipe an install without notes (0.2.0) has, worked out from its files; None when the group
/// is not there at all.
fn inferred(dir: &Path, r: &Recipe) -> Option<u32> {
    let folder = dir.join(&r.folder);
    let has_files = std::fs::read_dir(&folder).is_ok_and(|mut d| d.next().is_some());
    // The rooms (0.9.0) came after the rest of the Let's Go import: an install that has Let's Go's scenery but no
    // rooms has them at recipe 0, so an update makes them from the remembered files.
    if r.group == "letsgo_rooms" && !has_files {
        let scenery = std::fs::read_dir(dir.join("assets/letsgo")).is_ok_and(|d| d.flatten().any(|e| e.file_name() != "rooms"));
        return scenery.then_some(0);
    }
    if !has_files {
        return None;
    }
    match r.group.as_str() {
        // 0.2.0 imported two tracks (field themes); recipe 2 added battle and victory music.
        "firered_music" => {
            let tracks = std::fs::read_dir(&folder).map_or(0, |d| d.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "ogg" || x == "wav")).count());
            Some(if tracks <= 2 {
                1
            } else if tracks <= 6 {
                2
            } else {
                // U1: every map's own song.
                3
            })
        }
        // 0.2.0 imported five Pokémon; recipe 2 imports all 151.
        "letsgo_pokemon" => {
            let list = std::fs::read_to_string(folder.join("slice-models.json")).unwrap_or_default();
            let pokemon = serde_json::from_str::<serde_json::Value>(&list)
                .ok()
                .and_then(|v| v.as_array().map(|a| a.iter().filter(|e| e.get("dex").is_some()).count()))
                .unwrap_or(0);
            Some(if pokemon >= 100 { 2 } else { 1 })
        }
        "letsgo_people" => std::fs::read_to_string(folder.join("slice-models.json")).is_ok().then_some(1),
        _ => Some(1),
    }
}

/// The state of every group in the install folder: its note against the recipe table, or what its
/// files show when it has no note.
pub fn status(dir: &Path) -> Vec<(Recipe, State, u32)> {
    let notes = read(dir);
    recipes()
        .into_iter()
        .map(|r| {
            let have = notes.iter().find(|n| n.group == r.group).map(|n| n.recipe).or_else(|| inferred(dir, &r));
            let state = match have {
                None => State::NotAdded,
                Some(h) if h == r.recipe => State::UpToDate,
                Some(h) if h > r.recipe => State::MadeByNewer,
                Some(h) => State::CanBeImproved(r.changes.iter().filter(|(n, _)| *n > h).map(|(_, t)| t.clone()).collect()),
            };
            let recipe = have.unwrap_or(0);
            (r, state, recipe)
        })
        .collect()
}

/// The groups an import from `from` ("FireRed", "Let's Go") has to make, given the files it is handed (D-424, the
/// owner 2026-12-01: an update that was handed the same files made all of Let's Go again, 16 minutes for nothing).
/// One rule for every case: a group is left alone when its note says it was made by the current recipe (or a newer
/// one) from these same files; every other group is made: not added yet, made by an older recipe, made from other
/// files, or without a note. `again`: the player asked for the whole import once more (a file chosen in the window,
/// or `--again`), so every group is made.
pub fn to_make(dir: &Path, from: &str, sources: &[Source], again: bool) -> Vec<Recipe> {
    let notes = read(dir);
    // The same files: the same sizes and fingerprints, whatever they are called now and in whatever order.
    let key = |list: &[Source]| {
        let mut k: Vec<(u64, String)> = list.iter().map(|s| (s.size, s.fingerprint.clone())).collect();
        k.sort();
        k
    };
    let given = key(sources);
    let all: Vec<Recipe> = recipes().into_iter().filter(|r| r.from == from).collect();
    let mut make: Vec<bool> = all
        .iter()
        .map(|r| again || !notes.iter().any(|n| n.group == r.group && n.recipe >= r.recipe && !n.sources.is_empty() && key(&n.sources) == given))
        .collect();
    // A group that reads what another makes is made with it (`needs`), however long the chain.
    loop {
        let more: Vec<usize> = (0..all.len())
            .filter(|&i| !make[i] && all[i].needs.iter().any(|n| all.iter().zip(&make).any(|(r, made)| *made && &r.group == n)))
            .collect();
        if more.is_empty() {
            break;
        }
        for i in more {
            make[i] = true;
        }
    }
    all.into_iter().zip(make).filter_map(|(r, made)| made.then_some(r)).collect()
}

/// The import scripts for these groups, in the order `all` runs them (the order one whole import uses).
pub fn stages_of<'a>(groups: &[Recipe], all: &[&'a str]) -> Vec<&'a str> {
    all.iter().copied().filter(|s| groups.iter().any(|g| g.stages.iter().any(|x| x == s))).collect()
}

/// What Setup's row for one source ("FireRed", "Let's Go") says when an import from it was made by an
/// older version, or None when nothing from it can be improved (BL-2928, the A2 slice of decision D-45).
/// One sentence: "Added by an older version. Choose your files again to get all 151 Pokémon." Several
/// gains are joined with "and". A group made by a newer version is never stale (design S-5).
pub fn stale_line(states: &[(Recipe, State, u32)], from: &str) -> Option<String> {
    let gains: Vec<String> = states
        .iter()
        .filter(|(r, _, _)| r.from == from)
        .filter_map(|(r, s, have)| match s {
            State::CanBeImproved(lines) => Some(if r.gains.is_empty() {
                lines.clone()
            } else {
                r.gains.iter().filter(|(n, _)| n > have).map(|(_, g)| g.clone()).collect()
            }),
            _ => None,
        })
        .flatten()
        .collect();
    let joined = match gains.as_slice() {
        [] => return None,
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    };
    Some(format!("Added by an older version. Choose your files again to get {joined}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D-45: the row line for an older import, by source; current and newer imports have none.
    #[test]
    fn an_older_import_gets_one_plain_line() {
        let r = |group: &str, from: &str, recipe: u32, gain: &str| Recipe {
            group: group.into(),
            folder: String::new(),
            from: from.into(),
            recipe,
            stages: Vec::new(),
            needs: Vec::new(),
            changes: vec![(recipe, gain.into())],
            gains: vec![(recipe, gain.into())],
        };
        let pokemon = r("letsgo_pokemon", "Let's Go", 2, "all 151 Pokémon");
        let music = r("firered_music", "FireRed", 2, "the missing music");
        let scenery = r("letsgo_scenery", "Let's Go", 1, "");
        let old = State::CanBeImproved(vec!["All 151 Pokémon, not 5".into()]);
        let states = vec![
            (pokemon.clone(), old.clone(), 1),
            (music.clone(), State::UpToDate, 2),
            (scenery.clone(), State::UpToDate, 1),
        ];
        assert_eq!(stale_line(&states, "Let's Go").as_deref(), Some("Added by an older version. Choose your files again to get all 151 Pokémon."));
        assert_eq!(stale_line(&states, "FireRed"), None);
        // Two gains from one source are joined with "and".
        let sprites = r("firered_battle", "FireRed", 2, "the new battle sprites");
        let both = vec![(music.clone(), State::CanBeImproved(vec![]), 1), (sprites, State::CanBeImproved(vec![]), 1)];
        assert_eq!(
            stale_line(&both, "FireRed").as_deref(),
            Some("Added by an older version. Choose your files again to get the missing music and the new battle sprites.")
        );
        // Made by a newer version, or not added: never stale.
        assert_eq!(stale_line(&[(pokemon.clone(), State::MadeByNewer, 3)], "Let's Go"), None);
        assert_eq!(stale_line(&[(pokemon, State::NotAdded, 0)], "Let's Go"), None);
        // The shipped table has a gain for every change, so no row falls back to the list wording.
        for r in recipes() {
            for (n, _) in &r.changes {
                assert!(r.gains.iter().any(|(g, _)| g == n), "{} recipe {n} has no gain", r.group);
            }
        }
    }

    #[test]
    fn notes_round_trip_and_status_follows_the_recipe_table() {
        let dir = std::env::temp_dir().join(format!("fr3d-notes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for f in ["assets/models", "assets/music", "assets/letsgo", "assets/battle"] {
            std::fs::create_dir_all(dir.join(f)).unwrap();
        }
        // Nothing imported yet.
        assert!(status(&dir).iter().all(|(_, s, _)| *s == State::NotAdded));
        // A 0.2.0 install: five Pokémon and two music tracks, no notes.
        std::fs::write(dir.join("assets/models/slice-models.json"), r#"[{"key":"red"},{"key":"pidgey","dex":16},{"key":"rattata","dex":19}]"#).unwrap();
        for t in ["a.ogg", "b.ogg"] {
            std::fs::write(dir.join("assets/music").join(t), b"x").unwrap();
        }
        let st = status(&dir);
        let of = |g: &str| st.iter().find(|(r, _, _)| r.group == g).map(|(_, s, _)| s.clone()).unwrap();
        assert_eq!(of("letsgo_pokemon"), State::CanBeImproved(vec!["All 151 Pokémon, not 5".into(), "Bulbasaur's eyes".into(), "The other Pokémon's eyes".into(), "GASTLY's and MEOWTH's eyes, and the right animations for nineteen Pokémon".into(), "MEOWTH's eyes both open, as they should be".into(), "Pokémon that walk with their feet on the ground, one step after another, instead of gliding".into(), "Pokémon in their true shape (Pikachu is no longer squashed) with all their own attack motions and the riding motions of every Pokémon Let's Go lets you ride".into(), "Flames drawn whole, not in holes: Charmander's, Charmeleon's and Charizard's tails, Ponyta's and Rapidash's manes, Magmar and Moltres".into(), "The 15 Mega Evolutions Let's Go has (Venusaur, Charizard X and Y, Blastoise, Beedrill, Pidgeot, Alakazam, Slowbro, Gengar, Kangaskhan, Pinsir, Gyarados, Aerodactyl, Mewtwo X and Y) with their battle motions, their shiny colours and the stats, types, height and weight Let's Go lists for them, and the 18 Alolan forms (Rattata to Marowak) the same way, each beside its Kanto form".into(), "The gas of GASTLY, KOFFING and WEEZING, drawn as a see-through haze round them".into(), "Every Pokémon's shiny colours, for the rare ones you meet".into(), "Pokémon walk with their feet planted only while they are on the ground going back, so they slide less".into(), "Pokémon eyes drawn whole in the shade too, not a dark hole (NIDORAN♂'s eye)".into()]));
        assert_eq!(of("firered_music"), State::CanBeImproved(vec!["Battle and victory music".into(), "Every town's and route's own music".into(), "Music that repeats without a gap".into(), "FireRed's sound effects, fanfares and every Pokémon's cry".into(), "The music FireRed plays when you catch a Pokémon".into(), "The music of NEW GAME's opening and the songs trainers play when they spot you (your game's music is made again, about twenty seconds)".into(), "The songs the scenes play: the rival's themes, OAK's song and the others the story asks for".into(), "The song you hear while you ride".into(), "The songs of Silph Co. and Cinnabar Island, and of the fight with a legendary Pokémon".into(), "The songs of One, Two and Three Island, Kindle Road and Mt. Ember".into(), "The songs of Route 23, Victory Road, the Indigo Plateau and the Pokémon League, and of the credits".into(), "The song of the fight with MEWTWO".into(), "Sound effects that repeat in FireRed keep sounding until they stop (the beep that warns you when a Pokémon is low on HP)".into()]));
        // Its people are recipe 1's: the update offers recipe 2's eyes (MR-8) and recipe 3's Let's Go model of
        // everyone (BL-3109, PM-11).
        assert_eq!(of("letsgo_people"), State::CanBeImproved(vec!["The player's and everyone's eyes as they should be".into(), "Everyone FireRed places drawn by Let's Go's own model of them: Mom, the nurses, the clerks, every trainer and the townspeople".into(), "The real balls: Let's Go's own POKé BALL, GREAT BALL, ULTRA BALL, MASTER BALL and PREMIER BALL in battle".into(), "Trainers stand ready in a battle, throw their POKé BALL to send a Pokémon out and slump when they lose, as in Let's Go".into(), "People you talk to stand still, face you and talk with Let's Go's own talking move while their line is on the screen; everyone keeps their true shape wherever clothes or hands move".into(), "The people and the things FireRed places made again: Let's Go's own fossil and amber and the Pewter Museum's two fossil exhibits, and nothing that is not a person drawn as one; and RED's riding motions on every Pokémon Let's Go lets you ride".into(), "RED on a bicycle: Let's Go's own bicycle from its Bike Shop, with RED riding it when he has no Pokemon to ride, its wheels and pedals turning as he goes".into(), "People walk with their feet planted only while they are on the ground going back, so they slide less".into()]));
        // The rooms came after the rest of Let's Go (0.9.0): an install with Let's Go's scenery and no rooms has them at
        // recipe 0, so an update makes them; one with no Let's Go import has none to add.
        std::fs::write(dir.join("assets/letsgo/scenery.json"), b"{}").unwrap();
        assert_eq!(of_after(&dir, "letsgo_rooms"), State::CanBeImproved(vec!["Four rooms built to FireRed's plan with Let's Go's own furniture, floor and walls: your house's two floors, a house in Viridian City and Viridian City's Pokémon Center".into(), "Six more rooms with Let's Go's furniture, floor and walls (your rival's house, Viridian City's school, Pewter City's two houses, Route 2's house and the Route 22 gate), and your first four put right: the PC with its screen, floor cushions on the floor, a low TV, plants against their wall, a mat as wide as its door".into(), "Three more rooms with Let's Go's furniture, floor and walls: Pewter City's Gym (a sand floor and its two statues whole) and the Marts of Viridian City and Pewter City (Let's Go's own shelves). A way up keeps its full height, and the ten rooms you already have keep their look".into(), "Seven more rooms with Let's Go's furniture, floor and walls: the Museum's upper floor, the three Route 2 gates and the upper floors of the Pokémon Centers. A piece goes with what it stands on, and a way up stays clear; the thirteen rooms you already have keep their look".into(), "Professor Oak's lab with Let's Go's furniture, floor and walls, its bookcases whole; the twenty rooms you already have keep their look".into(), "Viridian City's Gym with Let's Go's floor, walls and arrows (its tiles, not stripes); the twenty-one rooms you already have keep their look".into(), "Pewter City's Museum ground floor with Let's Go's counter, shelves, fossil cases and stairs, and the ground-floor Pokémon Centers' PC drawn as a real computer; the rooms you already have keep their look".into(), "Things lying on furniture rest on its real surface: the Pokémon Center's balls sit on the healing machine's tray while it heals, and Professor Oak's balls and POKéDEXes lie on his table and desk; the rooms you already have keep their look".into(), "Cerulean City's rooms with Let's Go's furniture on FireRed's floor plans: the Pokémon Center, the Mart, Misty's Gym with its pool and walkways, the Bike Shop and the five houses (the burgled one with its broken wall); the rooms you already have keep their look".into(), "Professor Oak's lab without the pile of books that hung in the air above his desk; the other rooms you already have keep their look".into(), "Let's Go's own Sea Cottage (Bill's house on Route 25) with its two machines and cable, lit and opening as the scene runs; the rooms you already have keep their look".into(), "Vermilion City's rooms and the S.S. ANNE with Let's Go's furniture on FireRed's floor plans: the Pokémon Center, the Mart, the Gym (its beams and cans where FireRed has them), the Fan Club and three houses, the gates of Routes 5, 6 and 11, the Day Care, the Underground entrances and tunnel, and all of the ship's cabins, corridors, kitchen, deck and captain's office; the rooms you already have keep their look".into(), "the S.S. ANNE's deck as one whole scene and its cabins' walls with their wood frames, the Pokemon Tower's seven floors and the Rocket Hideout's four; the rooms you already have keep their look".into(), "the Indigo Plateau's Pokémon Center (both floors), the Elite Four's four rooms, the Champion's room and the Hall of Fame; the rooms you already have keep their look".into(), "the Pokemon Tower's seven floors and the Rocket Hideout's four floors drawn in Let's Go's own rooms (gravestones one by one, the vents), where they had kept FireRed's look; the rooms you already have keep their look".into(), "every Pokémon Center with Cerulean's healing machine and PC terminal (Let's Go's own) at FireRed's cells, the balls resting in the tray, and every Mart's counter running unbroken around the clerk; the rooms you already have keep their look".into(), "no invisible walls in rooms: a cell that blocks you is never open floor (the Pewter Museum's reception counter and every counter, desk or computer a room draws shorter than FireRed's), the Pewter Museum's stairs are real, lit stairs from the floor up, and every door's mat is as wide as its door and lies on the floor; the rooms you already have keep their look elsewhere".into(), "Saffron City's rooms (Silph Co. on all eleven floors, the Dojo, the Copycat's house, the Fan Club and the houses), Lavender Town's, Fuchsia City's and Cinnabar Island's rooms (the lab and the Pokémon Mansion's four floors), Celadon City's (the department store and its roof, the Game Corner, the condominiums and their roof, the hotel and the restaurant), the Safari Zone's office and the gates of Routes 7, 8, 12, 15, 16 and 18, with Let's Go's furniture on FireRed's floor plans; the rooms you already have keep their look".into()]));
        std::fs::remove_file(dir.join("assets/letsgo/scenery.json")).unwrap();
        assert_eq!(of_after(&dir, "letsgo_rooms"), State::NotAdded);
        // An import at the current recipe writes notes; two groups share assets/models.
        let src = Source { name: "game.nsp".into(), size: 7, fingerprint: "abc".into() };
        write(&dir, &[note("letsgo_pokemon", vec![src.clone()], "151 of 151 Pokémon"), note("letsgo_people", vec![src], "11 people")]).unwrap();
        let notes = read(&dir);
        assert_eq!(notes.iter().filter(|n| n.group.starts_with("letsgo_p")).count(), 2);
        assert_eq!(of_after(&dir, "letsgo_pokemon"), State::UpToDate);
        assert_eq!(of_after(&dir, "letsgo_people"), State::UpToDate);
        // A note from a newer version is left alone.
        let mut newer = note("letsgo_pokemon", vec![], "");
        newer.recipe = 99;
        write(&dir, &[newer]).unwrap();
        assert_eq!(of_after(&dir, "letsgo_pokemon"), State::MadeByNewer);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// D-424: an import makes only the groups that are not current for the files it is handed.
    #[test]
    fn an_import_makes_only_what_is_not_current_for_its_files() {
        let dir = std::env::temp_dir().join(format!("fr3d-make-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let game = Source { name: "game.nsp".into(), size: 7, fingerprint: "abc".into() };
        let update = Source { name: "update.nsp".into(), size: 3, fingerprint: "def".into() };
        let both = vec![game.clone(), update.clone()];
        let names = |v: Vec<Recipe>| v.into_iter().map(|r| r.group).collect::<Vec<_>>();
        let all = ["letsgo_scenery", "letsgo_people", "letsgo_rooms", "letsgo_pokemon", "letsgo_effects", "letsgo_items"];
        // Nothing added yet: everything from that source, and nothing from the other.
        assert_eq!(names(to_make(&dir, "Let's Go", &both, false)), all);
        assert_eq!(names(to_make(&dir, "FireRed", &[game.clone()], false)), ["firered_battle", "firered_music"]);
        // All five made by the current recipe from these files: nothing, also when the files are renamed or
        // handed in the other order.
        write(&dir, &all.map(|g| note(g, both.clone(), ""))).unwrap();
        assert!(to_make(&dir, "Let's Go", &both, false).is_empty());
        let renamed = vec![Source { name: "u.nsp".into(), ..update.clone() }, Source { name: "g.nsp".into(), ..game.clone() }];
        assert!(to_make(&dir, "Let's Go", &renamed, false).is_empty());
        // The player asked for it again: everything.
        assert_eq!(names(to_make(&dir, "Let's Go", &both, true)), all);
        // One group made by an older recipe: that group alone.
        let mut rooms = note("letsgo_rooms", both.clone(), "");
        rooms.recipe -= 1;
        write(&dir, &[rooms]).unwrap();
        assert_eq!(names(to_make(&dir, "Let's Go", &both, false)), ["letsgo_rooms"]);
        // Other files (here: without the update): everything from that source.
        assert_eq!(names(to_make(&dir, "Let's Go", &[game.clone()], false)), all);
        // A group made by a newer version from these files is left alone; one whose note names no file is made.
        let mut newer = note("letsgo_rooms", both.clone(), "");
        newer.recipe += 5;
        write(&dir, &[newer, note("letsgo_people", vec![], "")]).unwrap();
        assert_eq!(names(to_make(&dir, "Let's Go", &both, false)), ["letsgo_people"]);
        // The people's script reads what the scenery makes (`needs`): the scenery made again makes the people
        // again; the people alone do not make the scenery, and neither touches the rooms or the Pokémon.
        write(&dir, &all.map(|g| note(g, both.clone(), ""))).unwrap();
        let mut scenery = note("letsgo_scenery", both.clone(), "");
        scenery.recipe -= 1;
        write(&dir, &[scenery]).unwrap();
        assert_eq!(names(to_make(&dir, "Let's Go", &both, false)), ["letsgo_scenery", "letsgo_people"]);
        // A real file, from its fingerprint to its note and back: the import that made it finds nothing to make.
        let file = dir.join("firered.gba");
        std::fs::write(&file, vec![7u8; 4096]).unwrap();
        let rom = vec![fingerprint(&file).unwrap()];
        assert_eq!(to_make(&dir, "FireRed", &rom, false).len(), 3);
        write(&dir, &[note("firered_battle", rom.clone(), ""), note("firered_music", rom.clone(), ""), note("firered_items", rom.clone(), "")]).unwrap();
        assert!(to_make(&dir, "FireRed", &[fingerprint(&file).unwrap()], false).is_empty());
        // The music made by an older recipe: its two scripts, and not the battle pictures'.
        let mut music = note("firered_music", rom.clone(), "");
        music.recipe -= 1;
        write(&dir, &[music, note("firered_battle", rom.clone(), ""), note("firered_items", rom.clone(), "")]).unwrap();
        assert_eq!(stages_of(&to_make(&dir, "FireRed", &rom, false), &crate::install::FIRERED_STAGES), ["import_music.py", "import_sound.py"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A group's `needs` names groups of its own source: a misspelt name, or one of the other source, would be
    /// passed over without a word and the group would not be made with the one it reads.
    #[test]
    fn a_group_needs_only_groups_of_its_own_source() {
        let table = recipes();
        for r in &table {
            for n in &r.needs {
                assert!(table.iter().any(|o| &o.group == n && o.from == r.from && o.group != r.group), "{} needs {n}, which is no other {} group", r.group, r.from);
            }
        }
        assert_eq!(table.iter().find(|r| r.group == "letsgo_people").map(|r| r.needs.clone()), Some(vec!["letsgo_scenery".to_string()]));
    }

    /// Every import script belongs to exactly one group, and the groups of a source name all of its scripts: a
    /// script in no group would never run again, one in two groups would be run for the wrong reason.
    #[test]
    fn every_import_script_belongs_to_exactly_one_group() {
        let table = recipes();
        for (from, all) in [("FireRed", &crate::install::FIRERED_STAGES[..]), ("Let's Go", &crate::install::LETSGO_SCRIPTS[..])] {
            let named: Vec<&String> = table.iter().filter(|r| r.from == from).flat_map(|r| &r.stages).collect();
            for script in all {
                assert_eq!(named.iter().filter(|s| s.as_str() == *script).count(), 1, "{script} must be in exactly one {from} group");
            }
            assert_eq!(named.len(), all.len(), "a {from} group names a script the import does not run");
            assert_eq!(stages_of(&table.iter().filter(|r| r.from == from).cloned().collect::<Vec<_>>(), all), all.to_vec());
        }
        let rooms: Vec<Recipe> = table.iter().filter(|r| r.group == "letsgo_rooms").cloned().collect();
        assert_eq!(stages_of(&rooms, &crate::install::LETSGO_SCRIPTS), ["import_letsgo_rooms.py"]);
        // The move effects (ML-14) read only the RomFS: their group is made alone, and nothing else is made for it.
        let effects: Vec<Recipe> = table.iter().filter(|r| r.group == "letsgo_effects").cloned().collect();
        assert_eq!(stages_of(&effects, &crate::install::LETSGO_SCRIPTS), ["import_letsgo_effects.py"]);
        assert_eq!(effects[0].folder, "assets/letsgo_effects");
        assert!(effects[0].needs.is_empty());
    }

    /// 0.18.0: the Brilliant Diamond importer is in the recipe table but switched off. Setup describes it and never makes it, and
    /// the README says the same words (road item 9).
    #[test]
    fn a_recipe_that_is_off_is_described_and_never_made() {
        assert!(recipes().iter().all(|r| r.group != "bdsp_pokemon" && r.from != "Brilliant Diamond"));
        let row = optional_row("bdsp_pokemon").expect("the Brilliant Diamond row");
        assert!(row.takes.contains(".nsp") && !row.adds.is_empty() && !row.without.is_empty());
        assert_eq!(optional_row("letsgo_pokemon"), None, "a group that is on has no optional row");
        assert_eq!(optional_row("nothing"), None);
        let readme = include_str!("../../README.md");
        for text in [&row.takes, &row.adds, &row.without] {
            assert!(readme.contains(text.as_str()), "the README must say: {text}");
        }
    }

    fn of_after(dir: &Path, g: &str) -> State {
        status(dir).into_iter().find(|(r, _, _)| r.group == g).map(|(_, s, _)| s).unwrap()
    }

    #[test]
    fn fingerprint_tells_files_apart_without_reading_them_whole() {
        let dir = std::env::temp_dir().join(format!("fr3d-fp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a.bin"), dir.join("b.bin"));
        std::fs::write(&a, vec![1u8; 3 << 20]).unwrap();
        let mut other = vec![1u8; 3 << 20];
        *other.last_mut().unwrap() = 2;
        std::fs::write(&b, other).unwrap();
        assert_ne!(fingerprint(&a).unwrap().fingerprint, fingerprint(&b).unwrap().fingerprint);
        assert_eq!(fingerprint(&a).unwrap(), fingerprint(&a).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
