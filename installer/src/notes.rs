//! What each import made (BL-2928 step A1, design SETUP-what-to-add-again.md 3.1-3.2; rows: SETUP-BY-AREA 2.1 and R4).
//!
//! Every group of imported files gets a note beside it (`import.json` in its folder, a list because
//! the people and the Pokémon share `assets/models`): the group, the rows of the recipe table it holds
//! (and the frozen recipe number older versions read), the Setup version that made it, the date, the
//! name, size and fingerprint of the file it came from (never the file, never a key) and the counts.
//! Comparing a note's rows with the table's gives the group's state.
use std::path::{Path, PathBuf};

/// The rows of every group, the same table the game embeds: the join of installer/recipes made by this crate's build.rs (D-1039), in no commit.
pub const RECIPES_JSON: &str = include_str!(concat!(env!("OUT_DIR"), "/recipes.json"));

/// One change to what a group's import makes. Its id is the board piece's id, so two branches never pick the
/// same one; the rows that were recipe numbers are `<group>-<n>` and carry the number in `was`.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    /// The recipe number this row was, for the rows made from the numbers; None for every row added since.
    pub was: Option<u32>,
    /// What the change touches: map ids, "kit", "battle", "spawns", or "all".
    pub areas: Vec<String>,
    /// One plain line: what the row added.
    pub changes: Option<String>,
    /// What adding the files again gets ("all 151 Pokémon").
    pub gains: Option<String>,
    /// SETUP-MAP-CACHE: the change is in a function that already ran for the maps it names (every row written from 1.3.2 on, by the recipe join): a map
    /// whose key stands is not made again for it. A row before that is a floor: its maps are made again.
    pub keyed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    pub group: String,
    pub folder: String,
    pub from: String,
    /// The last recipe number, frozen: written into notes so an older version still reads them. Never compared
    /// by this version beyond the rows that carry a number (`Row::was`).
    pub recipe: u32,
    /// The import scripts that make this group and nothing else, in the order they run.
    pub stages: Vec<String>,
    /// The groups whose files this group's scripts read: when one of them is made, this one is made too.
    pub needs: Vec<String>,
    /// Every change to what the import makes, oldest first.
    pub rows: Vec<Row>,
    /// Set by `to_make` for a group it makes only because the table has rows its note lacks, every one of them naming the areas
    /// it touches: the areas to make again (maps, sorted, no repeats). None: the whole group is made.
    pub areas: Option<Vec<String>>,
    /// Set with `areas`: of those maps, the ones named only by keyed rows (SETUP-MAP-CACHE). The importer may skip them when their key stands.
    pub keyed_areas: Vec<String>,
}

impl Recipe {
    /// The rows of the table this note lacks, in the table's order.
    pub fn missing(&self, note: &Note) -> Vec<Row> {
        self.rows.iter().filter(|row| !note.holds(row)).cloned().collect()
    }

    /// The note holds a row this table lacks (a number past the last one, or an id the table does not list):
    /// it was made by a newer version.
    pub fn lacks_a_row_of(&self, note: &Note) -> bool {
        let last = self.rows.iter().filter_map(|r| r.was).max().unwrap_or(0);
        note.recipe > last.max(self.recipe) || note.rows.iter().any(|id| !self.rows.iter().any(|r| &r.id == id))
    }
}

pub fn recipes() -> Vec<Recipe> {
    recipes_of(RECIPES_JSON)
}

/// The groups of a recipe table's text that are switched on.
pub fn recipes_of(text: &str) -> Vec<Recipe> {
    let v: serde_json::Value = serde_json::from_str(text).expect("recipes.json");
    let words = |v: &serde_json::Value| -> Vec<String> {
        match v {
            serde_json::Value::String(s) => vec![s.clone()],
            _ => v.as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect(),
        }
    };
    v["recipes"]
        .as_array()
        .into_iter()
        .flatten()
        // A group with "enabled": false is only described (`optional_row`): never made, never given a note.
        .filter(|r| r["enabled"].as_bool().unwrap_or(true))
        .map(|r| Recipe {
            group: r["group"].as_str().unwrap_or_default().into(),
            folder: r["folder"].as_str().unwrap_or_default().into(),
            from: r["from"].as_str().unwrap_or_default().into(),
            recipe: r["recipe"].as_u64().unwrap_or(1) as u32,
            stages: words(&r["stages"]),
            needs: words(&r["needs"]),
            rows: r["rows"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|row| {
                    Some(Row {
                        id: row["id"].as_str()?.into(),
                        was: row["was"].as_u64().map(|n| n as u32),
                        areas: words(&row["areas"]),
                        changes: row["changes"].as_str().map(String::from),
                        gains: row["gains"].as_str().map(String::from),
                        keyed: row["keyed"].as_bool().unwrap_or(false),
                    })
                })
                .collect(),
            areas: None,
            keyed_areas: Vec::new(),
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
    // A group that says what it takes, adds and is without (the optional extra games: Brilliant Diamond, on since 0.20.0).
    let r = v["recipes"].as_array()?.iter().find(|r| r["group"] == group && r["takes"].is_string())?;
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
    /// The frozen recipe number (older versions read it). A note with recipe R holds every row with `was` up to R.
    pub recipe: u32,
    /// The ids of the rows this import was made by.
    pub rows: Vec<String>,
    pub version: String,
    pub date: String,
    pub sources: Vec<Source>,
    pub counts: String,
    /// The areas (maps, or rooms) the import could not finish: each one's own rule stopped (stop-named-not-fatal). The note does not say them up to date: the next
    /// update makes them again, alone, and the group is `Damaged` until then.
    pub stopped: Vec<String>,
}

/// SHA-1 of the size and the first and last MiB: tells "the same file" from "a different file"
/// without reading a 4 GB game.
pub fn fingerprint(path: &Path) -> std::io::Result<Source> {
    fingerprint_counted(path, &std::sync::atomic::AtomicU64::new(0))
}

/// `fingerprint`, with the bytes counted in `come` as they arrive.
pub fn fingerprint_counted(path: &Path, come: &std::sync::atomic::AtomicU64) -> std::io::Result<Source> {
    use std::io::{Seek, SeekFrom};
    let mut f = std::fs::File::open(path)?;
    let size = f.metadata()?.len();
    let mut h = sha1_smol::Sha1::new();
    h.update(&size.to_le_bytes());
    let mut buf = vec![0u8; 1 << 20];
    let n = crate::watched::fill(&mut f, &mut buf, come)?;
    h.update(&buf[..n]);
    if size > (2 << 20) {
        f.seek(SeekFrom::End(-(1 << 20)))?;
        let n = crate::watched::fill(&mut f, &mut buf, come)?;
        h.update(&buf[..n]);
    }
    Ok(Source {
        name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        size,
        fingerprint: h.digest().to_string(),
    })
}

impl Note {
    /// The import this note describes was made with this row.
    pub fn holds(&self, row: &Row) -> bool {
        row.was.is_some_and(|n| n <= self.recipe) || self.rows.iter().any(|id| id == &row.id)
    }

    /// A note that says a recipe number alone, as the versions before the rows wrote it (and as an install without
    /// notes is read from its files).
    pub fn numbered(group: &str, recipe: u32) -> Note {
        Note { group: group.into(), recipe, rows: Vec::new(), version: String::new(), date: String::new(), sources: Vec::new(), counts: String::new(), stopped: Vec::new() }
    }

    /// This note as a version before the rows wrote it at `recipe`: the number alone, the rest kept.
    #[cfg(test)]
    pub fn made_before_rows(mut self, recipe: u32) -> Note {
        self.recipe = recipe;
        self.rows.clear();
        self
    }
}

fn note_json(n: &Note) -> serde_json::Value {
    serde_json::json!({
        "group": n.group, "recipe": n.recipe, "rows": n.rows, "version": n.version, "date": n.date, "counts": n.counts, "stopped": n.stopped,
        "sources": n.sources.iter().map(|s| serde_json::json!({"name": s.name, "size": s.size, "fingerprint": s.fingerprint})).collect::<Vec<_>>(),
    })
}

/// A note needs only its group's name: one without a number or without rows is still that group's note (it
/// holds what it names, so the group is made again), never a note to drop.
fn note_from(v: &serde_json::Value) -> Option<Note> {
    Some(Note {
        group: v["group"].as_str()?.into(),
        recipe: v["recipe"].as_u64().unwrap_or(0) as u32,
        rows: v["rows"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect(),
        version: v["version"].as_str().unwrap_or_default().into(),
        date: v["date"].as_str().unwrap_or_default().into(),
        counts: v["counts"].as_str().unwrap_or_default().into(),
        stopped: v["stopped"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect(),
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
    read_of(&recipes(), dir)
}

fn read_of(table: &[Recipe], dir: &Path) -> Vec<Note> {
    let mut folders: Vec<String> = table.iter().map(|r| r.folder.clone()).collect();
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

/// Writes (or replaces) the notes for these groups, keeping the other groups' notes in a shared folder as they
/// are in the file: a note this version cannot read whole (no number, fields it does not know) is another group's
/// to keep, never rewritten and never dropped.
pub fn write(dir: &Path, notes: &[Note]) -> std::io::Result<()> {
    let table = recipes();
    for note in notes {
        let Some(r) = table.iter().find(|r| r.group == note.group) else { continue };
        let path = note_path(dir, &r.folder);
        let mut list: Vec<serde_json::Value> = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        list.retain(|v| v["group"].as_str() != Some(note.group.as_str()));
        list.push(note_json(note));
        let text = serde_json::to_string_pretty(&list).unwrap_or_default();
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &path)?;
    }
    Ok(())
}

/// A note for `group` made by every row the table has for it.
pub fn note(group: &str, sources: Vec<Source>, counts: &str) -> Note {
    let r = recipes().into_iter().find(|r| r.group == group);
    Note {
        group: group.into(),
        recipe: r.as_ref().map_or(1, |r| r.recipe),
        rows: r.map(|r| r.rows.into_iter().map(|row| row.id).collect()).unwrap_or_default(),
        version: env!("CARGO_PKG_VERSION").into(),
        date: today(),
        sources,
        counts: counts.into(),
        stopped: Vec::new(),
    }
}

/// `n` with the areas that stopped in this import (`now`) and those an earlier note left stopped that this import did not make again (`areas`: the areas
/// it was made for; None: the whole group, so an earlier note's are all made again). The next update makes the areas of the note's `stopped` again.
pub fn with_stopped(mut n: Note, old: &[Note], areas: Option<&[String]>, now: Vec<String>) -> Note {
    let mut stopped: Vec<String> = match (old.iter().find(|o| o.group == n.group), areas) {
        (Some(o), Some(made)) => o.stopped.iter().filter(|a| !made.contains(a)).cloned().collect(),
        _ => Vec::new(),
    };
    stopped.extend(now);
    stopped.sort();
    stopped.dedup();
    n.stopped = stopped;
    n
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
    /// The rows the import lacks, in the table's order.
    CanBeImproved(Vec<Row>),
    MadeByNewer,
    /// The note says it was made and is current, but files its own manifest names are not there (an install that lost some, a Setup that did not finish):
    /// the group is made again.
    Damaged,
}

impl State {
    /// What the rows the import lacks add, in plain words.
    pub fn adds(&self) -> Vec<String> {
        match self {
            State::CanBeImproved(rows) => rows.iter().filter_map(|r| r.changes.clone()).collect(),
            _ => Vec::new(),
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            State::NotAdded => "not added",
            State::UpToDate => "up to date",
            State::CanBeImproved(_) => "can be improved",
            State::MadeByNewer => "made by a newer version",
            State::Damaged => "files missing",
        }
    }
}

/// The recipe an install without notes (0.2.0) has, worked out from its files; None when the group
/// is not there at all.
/// Groups the table added to a source after its first import, each with the group whose files show the install has that source: an
/// install with those files and none of this group's has it at recipe 0, so an update makes it from the remembered files (as the
/// rooms, in `inferred`). 0.19.0's item pictures (D-592): Let's Go's with its people (the five balls the game draws are the people's
/// models), FireRed's with its music (FireRed's first group).
const ADDED_LATER: [(&str, &str); 2] = [("letsgo_items", "letsgo_people"), ("firered_items", "firered_music")];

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
        // A group added to its source later than the install was made: at recipe 0 when the source is there (ADDED_LATER).
        let with = ADDED_LATER.iter().find(|(g, _)| *g == r.group).and_then(|(_, w)| recipes().into_iter().find(|x| x.group == *w));
        return with.filter(|w| std::fs::read_dir(dir.join(&w.folder)).is_ok_and(|mut d| d.next().is_some())).map(|_| 0);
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

/// Whether the group's files are not all there although its note says it was made: a file its manifest names is not on disk.
/// The Let's Go scenery's manifest (`assets/letsgo/scenery.json`) names scene files and the height file of a map whose ground the
/// game draws itself (the same rule the game draws by, rust-prototype models.rs `entry_left_out`, so what Setup repairs is what the
/// game's start-up line says is missing); the rooms' (`assets/letsgo/rooms/rooms.json`) names each room's scene, rail and
/// textures; the models' (`assets/models/slice-models.json`) names each model's file and its shiny file, the Pokémon's
/// being the entries with a `dex`, the people's and things' the rest. The item pictures' listings (`assets/letsgo_items/items.json`,
/// `assets/items/icons/icons.json`) name each picture (the balls the game draws from models are the people's), and a listing that is
/// gone or cannot be read is itself missing: the game's rule (rust-prototype item_picture.rs `Listings`), where such a picture is blank.
fn files_missing(dir: &Path, r: &Recipe) -> bool {
    let assets = dir.join("assets");
    let manifest = |name: &str| std::fs::read_to_string(assets.join(name)).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    let gone = |p: Option<&str>| p.is_some_and(|p| !assets.join(p).is_file());
    match r.group.as_str() {
        "letsgo_scenery" => manifest("letsgo/scenery.json").is_some_and(|m| {
            m.as_object().into_iter().flatten().any(|(_, e)| {
                let scenes = e["scenes"].as_array().into_iter().flatten().any(|s| gone(s["path"].as_str()));
                let ground = e["ground"].as_str() == Some("firered") && !e["heights"].as_str().is_some_and(|p| assets.join(p).is_file());
                scenes || ground
            })
        }),
        "letsgo_rooms" => manifest("letsgo/rooms/rooms.json").is_some_and(|m| {
            m["rooms"].as_object().into_iter().flatten().any(|(_, room)| {
                let mut paths = vec![room["scene"]["path"].as_str(), room["scene"]["rail"]["path"].as_str(), room["scene"]["rail_cap"]["path"].as_str()];
                paths.extend(room.as_object().into_iter().flatten().map(|(_, part)| part["texture"].as_str()));
                paths.into_iter().any(|p| gone(p))
            })
        }),
        // Brilliant Diamond's models sit in the same folder and manifest, which Let's Go's Pokémon replace when they are made again: none of
        // its entries left, or a file of one gone, is a group to make again.
        "bdsp_pokemon" => manifest("models/slice-models.json").is_none_or(|m| {
            let bd: Vec<&serde_json::Value> = m.as_array().into_iter().flatten().filter(|e| e["source"] == "bdsp").collect();
            bd.is_empty() || bd.iter().any(|e| gone(e["file"].as_str()) || gone(e["shiny_file"].as_str()))
        }),
        "letsgo_items" => !manifest("letsgo_items/items.json").is_some_and(|m| {
            let view = &m["ball_view"];
            let balls = view["balls"].as_object();
            let view_whole = view["rotation"].as_array().is_some_and(|r| r.len() == 4 && r.iter().all(|x| x.is_number()))
                && view["fov"].is_number()
                && view["fill"].is_number()
                && balls.is_some_and(|b| b.values().all(|v| v.is_string()));
            view_whole
                && m["items"].as_object().is_some_and(|items| {
                    items.iter().all(|(key, e)| e["file"].as_str().is_some_and(|f| balls.is_some_and(|b| b.contains_key(key)) || assets.join(f).is_file()))
                })
        }),
        "firered_items" => !manifest("items/icons/icons.json")
            .is_some_and(|m| m["items"].as_object().is_some_and(|items| items.keys().all(|key| assets.join(format!("items/icons/{key}.png")).is_file()))),
        // The people's group also misses a ball model the item listing draws (its view's `balls`) when the models' catalog has no row for
        // it, or is gone or cannot be read (the game's rule: item_balls.rs `missing_models` names the catalog then).
        "letsgo_pokemon" | "letsgo_people" => match manifest("models/slice-models.json") {
            None => {
                r.group == "letsgo_people"
                    && manifest("letsgo_items/items.json").is_some_and(|items| items["ball_view"]["balls"].as_object().is_some_and(|b| !b.is_empty()))
            }
            Some(m) => {
                let pokemon = r.group == "letsgo_pokemon";
                let rows: Vec<&serde_json::Value> = m.as_array().into_iter().flatten().collect();
                let files_gone = rows.iter().filter(|e| e.get("dex").is_some() == pokemon && e["source"] != "bdsp").any(|e| gone(e["file"].as_str()) || gone(e["shiny_file"].as_str()));
                let ball_without_row = !pokemon
                    && manifest("letsgo_items/items.json").is_some_and(|items| {
                        items["ball_view"]["balls"].as_object().into_iter().flatten().any(|(_, key)| !rows.iter().any(|e| e["key"] == *key))
                    });
                files_gone || ball_without_row
            }
        },
        _ => false,
    }
}

/// The state of every group in the install folder: its note's rows against the table's, or what its
/// files show when it has no note. The number is the note's (frozen) recipe number, 0 without one.
pub fn status(dir: &Path) -> Vec<(Recipe, State, u32)> {
    status_of(recipes(), dir)
}

fn status_of(table: Vec<Recipe>, dir: &Path) -> Vec<(Recipe, State, u32)> {
    let notes = read_of(&table, dir);
    table
        .into_iter()
        .map(|r| {
            // An install without a note holds the rows up to the number its files show.
            let have = notes.iter().find(|n| n.group == r.group).cloned().or_else(|| inferred(dir, &r).map(|n| Note::numbered(&r.group, n)));
            let state = match &have {
                None => State::NotAdded,
                Some(n) if r.lacks_a_row_of(n) => State::MadeByNewer,
                Some(n) => match r.missing(n) {
                    rows if rows.is_empty() && (files_missing(dir, &r) || !n.stopped.is_empty()) => State::Damaged,      // areas that stopped are not up to date
                    rows if rows.is_empty() => State::UpToDate,
                    rows => State::CanBeImproved(rows),
                },
            };
            let recipe = have.map_or(0, |n| n.recipe);
            (r, state, recipe)
        })
        .collect()
}

/// The groups an import from `from` ("FireRed", "Let's Go") has to make, given the files it is handed (D-424, the
/// owner 2026-12-01: an update that was handed the same files made all of Let's Go again, 16 minutes for nothing).
/// One rule for every case: a group is left alone when its note holds every row the table has for it (a newer
/// version's note holds more) and was made from these same files; every other group is made: not added yet, the
/// table has a row its note lacks, made from other files, or without a note. `again`: the player asked for the whole import once more (a file chosen in the window,
/// or `--again`), so every group is made.
pub fn to_make(dir: &Path, from: &str, sources: &[Source], again: bool) -> Vec<Recipe> {
    to_make_of(recipes(), dir, from, sources, again)
}

fn to_make_of(table: Vec<Recipe>, dir: &Path, from: &str, sources: &[Source], again: bool) -> Vec<Recipe> {
    let notes = read_of(&table, dir);
    // The same files: the same sizes and fingerprints, whatever they are called now and in whatever order.
    let key = |list: &[Source]| {
        let mut k: Vec<(u64, String)> = list.iter().map(|s| (s.size, s.fingerprint.clone())).collect();
        k.sort();
        k
    };
    let given = key(sources);
    let all: Vec<Recipe> = table.into_iter().filter(|r| r.from == from).collect();
    let mut make: Vec<bool> = all
        .iter()
        .map(|r| again || files_missing(dir, r) || notes.iter().any(|n| n.group == r.group && !n.stopped.is_empty() && !n.sources.is_empty() && key(&n.sources) == given) || !notes.iter().any(|n| n.group == r.group && r.missing(n).is_empty() && !n.sources.is_empty() && key(&n.sources) == given))
        .collect();
    // A group that reads what another makes is made with it (`needs`), however long the chain: unless the other is made for some of its areas
    // only (SETUP-BY-AREA), whose files change in those areas alone. The people read only the kit's piece list, so a scenery row that names maps
    // does not make them (SETUP-SPEED-REVIEW 10); a row that names the kit, or all, makes the scenery whole and the people with it.
    let by_area: Vec<bool> = all.iter().zip(&make).map(|(r, m)| *m && areas_to_make(r, &notes, dir, &given, again, &key).is_some_and(|areas| !areas.iter().any(|a| a == "kit"))).collect();
    loop {
        let more: Vec<usize> = (0..all.len())
            .filter(|&i| !make[i] && all[i].needs.iter().any(|n| all.iter().zip(&make).zip(&by_area).any(|((r, made), by)| *made && !*by && &r.group == n)))
            .collect();
        if more.is_empty() {
            break;
        }
        for i in more {
            make[i] = true;
        }
    }
    // A group made only for rows its note lacks, all naming areas, is made for those areas alone (SETUP-BY-AREA): the other areas keep
    // what the game has. A group pulled in by `needs`, or made for any other reason, is made whole.
    let mut made: Vec<Recipe> = Vec::new();
    for (mut r, m) in all.into_iter().zip(make) {
        if m {
            r.areas = areas_to_make(&r, &notes, dir, &given, again, &key);
            if r.areas.is_some() {
                r.keyed_areas = keyed_areas_of(&r, &notes, &given, &key);
            }
            made.push(r);
        }
    }
    made
}

/// The groups whose import can be made for some of its areas, with the manifest (under the game's `assets`) whose other entries are kept:
/// the scenery's field importer takes the maps to make (`FR3D_LETSGO_FIELD_MAPS`) and makes a map as a whole run does (design section 5,
/// R1); the rooms importer takes the rooms to make (`FR3D_LETSGO_ROOMS`, rooms.json's room names) and makes a room as a whole run does,
/// each room in a process of its own (D-1108). The other groups' scripts make their whole group.
/// Brilliant Diamond's Pokémon (review of D-1291, proposal 4): a row names kinds by their national number ("282"), and only those are made again,
/// over the game's models list, whose other entries are kept (the importer's `--kinds`). A row that changes nothing already installed names "none".
const AREA_GROUPS: [(&str, &str); 3] = [("letsgo_scenery", "letsgo/scenery.json"), ("letsgo_rooms", "letsgo/rooms/rooms.json"), ("bdsp_pokemon", "models/slice-models.json")];
/// What a row's `areas` says when the rows the install lacks change nothing in the files it already holds (only what a new install makes).
pub const NO_AREAS: &str = "none";
/// What a Brilliant Diamond row names when its change is written on the models already made (their numbers measured again, no game file opened):
/// Setup runs the refresh for it and makes no kind again. Kept in the areas `to_make` returns, after the kinds.
pub const REFRESH_AREAS: &str = "numbers";
/// What a row's `areas` may name besides maps: the scenery's other stages, which this version makes whole.
pub const STAGE_AREAS: [&str; 3] = ["kit", "battle", "spawns"];

/// SETUP-MAP-CACHE: of the areas the rows the note lacks name, the ones every such row that names them wrote keyed (sorted, no repeats). A map named by
/// a row that is not keyed is not here: that row is a floor, and the map is made again.
fn keyed_areas_of(r: &Recipe, notes: &[Note], given: &[(u64, String)], key: &dyn Fn(&[Source]) -> Vec<(u64, String)>) -> Vec<String> {
    let Some(note) = notes.iter().find(|n| n.group == r.group && !n.sources.is_empty() && key(&n.sources) == given) else { return Vec::new() };
    let missing = r.missing(note);
    let mut keyed: Vec<String> = missing.iter().filter(|row| row.keyed).flat_map(|row| row.areas.iter().cloned()).collect();
    keyed.retain(|a| !missing.iter().any(|row| !row.keyed && row.areas.contains(a)));
    keyed.sort();
    keyed.dedup();
    keyed
}

/// The areas a group is made for, or None for the whole group: the note exists, was made from these same files, no file of it is missing,
/// the player did not ask for it all again, the note holds no row the table lacks, and every row the note lacks names its areas (never "all",
/// never a stage of another group; the scenery's own stages are named in its areas and made whole beside its maps).
fn areas_to_make(r: &Recipe, notes: &[Note], dir: &Path, given: &[(u64, String)], again: bool, key: &dyn Fn(&[Source]) -> Vec<(u64, String)>) -> Option<Vec<String>> {
    let Some(&(_, listing)) = AREA_GROUPS.iter().find(|(group, _)| *group == r.group) else { return None };
    if again || files_missing(dir, r) {
        return None;
    }
    // The importer makes some areas over the game's manifest and keeps the entries of the rest: a manifest that is gone or cannot be read
    // leaves it nothing to keep, so the whole group is made (the same rule the item pictures' listings follow).
    let manifest = std::fs::read_to_string(dir.join("assets").join(listing)).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    if !manifest.is_some_and(|m| m.is_object() || (r.group == "bdsp_pokemon" && m.is_array())) {
        return None;
    }
    let note = notes.iter().find(|n| n.group == r.group && !n.sources.is_empty() && key(&n.sources) == given)?;
    if r.lacks_a_row_of(note) {
        return None;
    }
    let missing = r.missing(note);
    if missing.is_empty() && note.stopped.is_empty() {
        return None;
    }
    // The areas a past run could not finish are made again with the rows' (alone, when no row is lacking).
    let mut areas: Vec<String> = note.stopped.clone();
    for row in &missing {
        if row.areas.len() == 1 && row.areas[0] == NO_AREAS {
            continue;
        }
        if r.group == "bdsp_pokemon" && row.areas.len() == 1 && row.areas[0] == REFRESH_AREAS {
            areas.push(REFRESH_AREAS.to_string());
            continue;
        }
        // Brilliant Diamond's areas are kinds: whole numbers; anything else makes the whole group.
        if r.group == "bdsp_pokemon" && row.areas.iter().any(|a| a.is_empty() || !a.bytes().all(|b| b.is_ascii_digit())) {
            return None;
        }
        // setup-remake-named: the scenery's stages a row names (kit, battle, spawns) are made whole beside the maps it names, never the whole scenery for them
        // (1.3.1's tufts row named "battle" and remade all 156 maps): the stage names stay in the areas, `letsgo_plan` runs their scripts.
        let stages_ok = r.group == "letsgo_scenery";
        if row.areas.is_empty() || row.areas.iter().any(|a| a == "all" || (!stages_ok && STAGE_AREAS.contains(&a.as_str()))) {
            return None;
        }
        areas.extend(row.areas.iter().cloned());
    }
    areas.sort();
    areas.dedup();
    Some(areas)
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
        .filter_map(|(r, s, _)| match s {
            // The gains of the rows the import lacks; a group whose rows name no gain at all lists what they add.
            State::CanBeImproved(rows) if r.rows.iter().any(|row| row.gains.is_some()) => Some(rows.iter().filter_map(|row| row.gains.clone()).filter(|g| !g.is_empty()).collect::<Vec<_>>()),
            State::CanBeImproved(_) => Some(s.adds()),
            State::Damaged => Some(vec![format!("the {} files this install is missing", match r.group.as_str() {
                "letsgo_scenery" => "scenery",
                "letsgo_rooms" => "room",
                "letsgo_pokemon" => "Pokémon",
                "letsgo_people" => "people",
                "bdsp_pokemon" => "Brilliant Diamond Pokémon",
                "letsgo_items" | "firered_items" => "item picture",
                _ => "game",
            })]),
            _ => None,
        })
        .flatten()
        // Many rows name the same gain; a player reads it once, where it first comes.
        .fold(Vec::new(), |mut said, gain| {
            if !said.contains(&gain) {
                said.push(gain);
            }
            said
        });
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
            rows: vec![Row { id: format!("{group}-{recipe}"), was: Some(recipe), areas: vec!["all".into()], changes: Some(gain.into()), gains: Some(gain.into()), keyed: false }],
            areas: None,
            keyed_areas: Vec::new(),
        };
        let pokemon = r("letsgo_pokemon", "Let's Go", 2, "all 151 Pokémon");
        let music = r("firered_music", "FireRed", 2, "the missing music");
        let scenery = r("letsgo_scenery", "Let's Go", 1, "");
        let old = State::CanBeImproved(pokemon.rows.clone());
        let states = vec![
            (pokemon.clone(), old.clone(), 1),
            (music.clone(), State::UpToDate, 2),
            (scenery.clone(), State::UpToDate, 1),
        ];
        assert_eq!(stale_line(&states, "Let's Go").as_deref(), Some("Added by an older version. Choose your files again to get all 151 Pokémon."));
        assert_eq!(stale_line(&states, "FireRed"), None);
        // Two gains from one source are joined with "and".
        let sprites = r("firered_battle", "FireRed", 2, "the new battle sprites");
        let both = vec![(music.clone(), State::CanBeImproved(music.rows.clone()), 1), (sprites.clone(), State::CanBeImproved(sprites.rows.clone()), 1)];
        assert_eq!(
            stale_line(&both, "FireRed").as_deref(),
            Some("Added by an older version. Choose your files again to get the missing music and the new battle sprites.")
        );
        // Made by a newer version, or not added: never stale.
        assert_eq!(stale_line(&[(pokemon.clone(), State::MadeByNewer, 3)], "Let's Go"), None);
        assert_eq!(stale_line(&[(pokemon, State::NotAdded, 0)], "Let's Go"), None);
        // The shipped table has a gain for every change, so no row falls back to the list wording.
        for r in recipes() {
            for row in &r.rows {
                assert!(row.changes.is_none() || row.gains.is_some(), "{} row {} has no gain", r.group, row.id);
            }
        }
    }

    #[test]
    fn a_gain_many_rows_name_is_said_once() {
        let row = |id: &str, gain: &str| Row { id: id.into(), was: None, areas: vec!["all".into()], changes: Some(id.into()), gains: Some(gain.into()), keyed: false };
        let rows = vec![row("a", "smoother ground"), row("b", "cleaner caves"), row("c", "smoother ground")];
        let scenery = Recipe { rows: rows.clone(), ..recipes().iter().find(|r| r.group == "letsgo_scenery").unwrap().clone() };
        assert_eq!(
            stale_line(&[(scenery, State::CanBeImproved(rows), 1)], "Let's Go").as_deref(),
            Some("Added by an older version. Choose your files again to get smoother ground and cleaner caves.")
        );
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
        let of = |g: &str| st.iter().find(|(r, _, _)| r.group == g).map(|(_, s, _)| s.adds()).unwrap();
        assert_eq!(of("letsgo_pokemon"), Vec::<String>::from(["All 151 Pokémon, not 5".into(), "Bulbasaur's eyes".into(), "The other Pokémon's eyes".into(), "GASTLY's and MEOWTH's eyes, and the right animations for nineteen Pokémon".into(), "MEOWTH's eyes both open, as they should be".into(), "Pokémon that walk with their feet on the ground, one step after another, instead of gliding".into(), "Pokémon in their true shape (Pikachu is no longer squashed) with all their own attack motions and the riding motions of every Pokémon Let's Go lets you ride".into(), "Flames drawn whole, not in holes: Charmander's, Charmeleon's and Charizard's tails, Ponyta's and Rapidash's manes, Magmar and Moltres".into(), "The 15 Mega Evolutions Let's Go has (Venusaur, Charizard X and Y, Blastoise, Beedrill, Pidgeot, Alakazam, Slowbro, Gengar, Kangaskhan, Pinsir, Gyarados, Aerodactyl, Mewtwo X and Y) with their battle motions, their shiny colours and the stats, types, height and weight Let's Go lists for them, and the 18 Alolan forms (Rattata to Marowak) the same way, each beside its Kanto form".into(), "The gas of GASTLY, KOFFING and WEEZING, drawn as a see-through haze round them".into(), "Every Pokémon's shiny colours, for the rare ones you meet".into(), "Pokémon walk with their feet planted only while they are on the ground going back, so they slide less".into(), "Pokémon eyes drawn whole in the shade too, not a dark hole (NIDORAN♂'s eye)".into(), "sleeping Pokémon in battle that look asleep".into(), "Pokémon models no longer hold a second, unused copy of most of their pictures".into(), "Every Pokémon picture comes with its smaller sizes already made, so the game no longer keeps a full-size copy of each one in memory while it makes them".into(), "Setup now measures, for each Let's Go Pokémon, the lowest of FireRed's two paces (walking and running) at which the clip the game plays for it is held below its true speed and its feet slide over six centimetres a step, and writes it down. A Pokémon that follows you hops on its standing pose at that pace and above, as the ones with no walking clip already do; below it, it plays its clip as before.".into(), "A Mega Pokémon whose feet never come near the ground (PIDGEOT's Mega flies 1.6 metres up, AERODACTYL's Mega 1.25) was given a walking stride from a foot in the air, so its wings beat at three times speed as it walked. Setup now gives such a model no stride, so it keeps its recorded speed like the other fliers.".into(), "Flames in their real shape: Charmander's tail and the other fire Pokémon (Charmeleon, Charizard and its Megas, Ponyta, Rapidash, Alolan Marowak, Magmar, Moltres). Let's Go draws a flame through a mask mesh and fills it with the core's pictures; Setup used to draw the bare core shell, a flat shard, and now makes the flame as Let's Go draws it.".into()]));
        // A new row of the music group (the songs mixed as FireRed does, 1.3.2) adds its words here.
        assert_eq!(of("firered_music"), Vec::<String>::from(["Battle and victory music".into(), "Every town's and route's own music".into(), "Music that repeats without a gap".into(), "FireRed's sound effects, fanfares and every Pokémon's cry".into(), "The music FireRed plays when you catch a Pokémon".into(), "The music of NEW GAME's opening and the songs trainers play when they spot you (your game's music is made again, about twenty seconds)".into(), "The songs the scenes play: the rival's themes, OAK's song and the others the story asks for".into(), "The song you hear while you ride".into(), "The songs of Silph Co. and Cinnabar Island, and of the fight with a legendary Pokémon".into(), "The songs of One, Two and Three Island, Kindle Road and Mt. Ember".into(), "The songs of Route 23, Victory Road, the Indigo Plateau and the Pokémon League, and of the credits".into(), "The song of the fight with MEWTWO".into(), "Sound effects that repeat in FireRed keep sounding until they stop (the beep that warns you when a Pokémon is low on HP)".into(), "The songs of the fights with a Gym Leader, an Elite Four member and the Champion, and the song after beating a Gym Leader or the Champion".into(), "Setup now also makes four songs FireRed has that it did not: the title screen's, the Hall of Fame's, DEOXYS's battle song and the school's in Sevault Canyon.".into(), "Every song is mixed the way FireRed's own sound engine mixes it: the instruments at the sound chip's own rate and grain, only five of them at a time, the square and noise voices clean, the wave voice stepped, and the loudness of the cartridge".into(), "Setup now also makes the song the Teachy TV plays over its list of lessons.".into()]));
        // Its people are recipe 1's: the update offers recipe 2's eyes (MR-8) and recipe 3's Let's Go model of
        // everyone (BL-3109, PM-11).
        // The words of the people group's rows are listed here: a new row (the seven balls in their own colours, 1.3.2) adds its words.
        assert_eq!(of("letsgo_people"), Vec::<String>::from(["The player's and everyone's eyes as they should be".into(), "Everyone FireRed places drawn by Let's Go's own model of them: Mom, the nurses, the clerks, every trainer and the townspeople".into(), "The real balls: Let's Go's own POKé BALL, GREAT BALL, ULTRA BALL, MASTER BALL and PREMIER BALL in battle".into(), "Trainers stand ready in a battle, throw their POKé BALL to send a Pokémon out and slump when they lose, as in Let's Go".into(), "People you talk to stand still, face you and talk with Let's Go's own talking move while their line is on the screen; everyone keeps their true shape wherever clothes or hands move".into(), "The people and the things FireRed places made again: Let's Go's own fossil and amber and the Pewter Museum's two fossil exhibits, and nothing that is not a person drawn as one; and RED's riding motions on every Pokémon Let's Go lets you ride".into(), "RED on a bicycle: Let's Go's own bicycle from its Bike Shop, with RED riding it when he has no Pokemon to ride, its wheels and pedals turning as he goes".into(), "People walk with their feet planted only while they are on the ground going back, so they slide less".into(), "People's models no longer hold a second, unused copy of most of their pictures".into(), "Every picture of a person comes with its smaller sizes already made, so the game no longer keeps a full-size copy of each one in memory while it makes them".into(), "The Scientist class's own model (Let's Go's researcher) is made: a trainer of a class Let's Go models itself is drawn as that class, on the map and in its battle, not as the person FireRed lends it".into(), "The seven Poke Balls Let's Go has no model of (SAFARI, NET, DIVE, NEST, REPEAT, TIMER, LUXURY) are made from the nearest Let's Go ball with FireRed's own colours on the ball's picture, each different from the others".into(), "A scientist placed on a map is drawn as Let's Go's own researcher (the model the Scientist trainer class already wears), no longer as the lab townsman".into()]));
        // The item pictures came in 0.19.0 (ADDED_LATER): this install has Let's Go's people and FireRed's music, so an update makes
        // both item groups, every row.
        for g in ["letsgo_items", "firered_items"] {
            let r = recipes().into_iter().find(|r| r.group == g).unwrap();
            assert_eq!(of_after(&dir, g), State::CanBeImproved(r.rows.clone()), "{g}");
        }
        // The rooms came after the rest of Let's Go (0.9.0): an install with Let's Go's scenery and no rooms has them at
        // recipe 0, so an update makes them; one with no Let's Go import has none to add.
        std::fs::write(dir.join("assets/letsgo/scenery.json"), b"{}").unwrap();
        // The rooms are at recipe 0: every change of the table is offered, in the table's order (built from the table, so a recipe another branch adds does not break this).
        let rooms = recipes().into_iter().find(|r| r.group == "letsgo_rooms").unwrap();
        assert_eq!(of_after(&dir, "letsgo_rooms"), State::CanBeImproved(rooms.rows.clone()));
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

    /// The item groups' listings as their importers write them, whole and listing nothing: what an install whose notes say the item groups
    /// were made has beside them (without them those groups are damaged, `files_missing`).
    fn whole_item_listings(dir: &Path) {
        for (file, text) in [
            ("assets/letsgo_items/items.json", r#"{"size": 128, "items": {}, "ball_view": {"rotation": [-0.043625, 0.0, 0.0, 0.999048], "fov": 0.475326, "fill": 0.5625, "balls": {}}}"#),
            ("assets/items/icons/icons.json", r#"{"size": 96, "items": {}}"#),
        ] {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), text).unwrap();
        }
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
        assert_eq!(names(to_make(&dir, "FireRed", &[game.clone()], false)), ["firered_battle", "firered_music", "firered_items"]);
        // All five made by the current recipe from these files: nothing, also when the files are renamed or
        // handed in the other order.
        write(&dir, &all.map(|g| note(g, both.clone(), ""))).unwrap();
        whole_item_listings(&dir);
        assert!(to_make(&dir, "Let's Go", &both, false).is_empty());
        let renamed = vec![Source { name: "u.nsp".into(), ..update.clone() }, Source { name: "g.nsp".into(), ..game.clone() }];
        assert!(to_make(&dir, "Let's Go", &renamed, false).is_empty());
        // The player asked for it again: everything.
        assert_eq!(names(to_make(&dir, "Let's Go", &both, true)), all);
        // One group made by an older recipe: that group alone.
        write(&dir, &[older("letsgo_rooms", &both)]).unwrap();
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
        write(&dir, &[older("letsgo_scenery", &both)]).unwrap();
        assert_eq!(names(to_make(&dir, "Let's Go", &both, false)), ["letsgo_scenery", "letsgo_people"]);
        // A real file, from its fingerprint to its note and back: the import that made it finds nothing to make.
        let file = dir.join("firered.gba");
        std::fs::write(&file, vec![7u8; 4096]).unwrap();
        let rom = vec![fingerprint(&file).unwrap()];
        assert_eq!(to_make(&dir, "FireRed", &rom, false).len(), 3);
        write(&dir, &[note("firered_battle", rom.clone(), ""), note("firered_music", rom.clone(), ""), note("firered_items", rom.clone(), "")]).unwrap();
        assert!(to_make(&dir, "FireRed", &[fingerprint(&file).unwrap()], false).is_empty());
        // The music made by an older recipe: its two scripts, and not the battle pictures'.
        write(&dir, &[older("firered_music", &rom), note("firered_battle", rom.clone(), ""), note("firered_items", rom.clone(), "")]).unwrap();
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

    /// 0.20.0: the Brilliant Diamond importer is switched on: made from its own files ("Brilliant Diamond", stage bdsp_import.py), and its row
    /// still says what it takes, adds and is without, the README the same words (road item 9). A switched-off group is never made.
    #[test]
    fn brilliant_diamonds_models_gone_from_the_shared_manifest_are_files_missing() {
        let dir = std::env::temp_dir().join(format!("fr3d-bd-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let models = dir.join("assets/models");
        std::fs::create_dir_all(models.join("bd0152")).unwrap();
        let bd = recipes().into_iter().find(|r| r.group == "bdsp_pokemon").unwrap();
        let lg = recipes().into_iter().find(|r| r.group == "letsgo_pokemon").unwrap();
        let write = |text: &str| std::fs::write(models.join("slice-models.json"), text).unwrap();
        // Let's Go's Pokémon made again: the manifest holds only theirs, so Brilliant Diamond's group is missing its files.
        write(r#"[{"key": "red", "file": "models/red/red.glb"}]"#);
        assert!(files_missing(&dir, &bd));
        std::fs::write(models.join("bd0152/bd0152.glb"), b"glb").unwrap();
        write(r#"[{"key": "chikorita", "file": "models/bd0152/bd0152.glb", "dex": 152, "source": "bdsp"}]"#);
        assert!(!files_missing(&dir, &bd), "its entry and file are there");
        assert!(!files_missing(&dir, &lg), "Let's Go's check leaves Brilliant Diamond's entries out");
        std::fs::remove_file(models.join("bd0152/bd0152.glb")).unwrap();
        assert!(files_missing(&dir, &bd) && !files_missing(&dir, &lg), "a file of one gone is Brilliant Diamond's to make again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_brilliant_diamond_recipe_is_on_and_described() {
        let bd: Vec<_> = recipes().into_iter().filter(|r| r.group == "bdsp_pokemon").collect();
        assert_eq!(bd.len(), 1);
        assert_eq!((bd[0].from.as_str(), bd[0].stages.clone()), ("Brilliant Diamond", vec!["bdsp_import.py".to_string()]));
        assert!(recipes_of(r#"{"recipes": [{"group": "x", "enabled": false, "rows": []}]}"#).is_empty(), "a group that is off is never made");
        let row = optional_row("bdsp_pokemon").expect("the Brilliant Diamond row");
        assert!(row.takes.contains(".nsp") && !row.adds.is_empty() && !row.without.is_empty());
        assert_eq!(optional_row("letsgo_pokemon"), None, "a group that says nothing of what it takes has no such row");
        assert_eq!(optional_row("nothing"), None);
        let readme = include_str!("../../README.md");
        for text in [&row.takes, &row.adds, &row.without] {
            assert!(readme.contains(text.as_str()), "the README must say: {text}");
        }
    }

    /// A group whose note says it is current but whose manifest names files that are gone is made again (the flat-world repair): through the files an
    /// install holds, Setup's status says so, its plan lists the scenery (and the people that read it), and once the file is back nothing is made.
    #[test]
    fn a_current_group_with_a_scene_file_gone_is_made_again() {
        let dir = std::env::temp_dir().join(format!("fr3d-damaged-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let both = [Source { name: "game.nsp".into(), size: 7, fingerprint: "abc".into() }, Source { name: "update.nsp".into(), size: 3, fingerprint: "def".into() }];
        let sources = r#"[{"name":"game.nsp","size":7,"fingerprint":"abc"},{"name":"update.nsp","size":3,"fingerprint":"def"}]"#;
        let mut by_folder: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for r in recipes().iter().filter(|r| r.from == "Let's Go") {
            let rows: Vec<String> = r.rows.iter().map(|row| format!("\"{}\"", row.id)).collect();
            by_folder.entry(r.folder.clone()).or_default().push(format!(r#"{{"group":"{}","recipe":{},"version":"0.18.1","date":"2026-12-07","counts":"","rows":[{}],"sources":{sources}}}"#, r.group, r.recipe, rows.join(",")));
        }
        for (folder, notes) in by_folder {
            std::fs::create_dir_all(dir.join(&folder)).unwrap();
            std::fs::write(dir.join(&folder).join("import.json"), format!("[{}]", notes.join(","))).unwrap();
        }
        std::fs::write(dir.join("assets/letsgo/a_0.glb"), b"glb").unwrap();
        std::fs::write(dir.join("assets/letsgo/scenery.json"), r#"{"a": {"scenes": [{"path": "letsgo/a_0.glb"}]}}"#).unwrap();
        whole_item_listings(&dir);
        let names = |v: Vec<Recipe>| v.into_iter().map(|r| r.group).collect::<Vec<_>>();
        let scenery = |dir: &Path| status(dir).into_iter().find(|(r, _, _)| r.group == "letsgo_scenery").map(|(_, s, _)| s).unwrap();
        assert!(to_make(&dir, "Let's Go", &both, false).is_empty() && scenery(&dir) == State::UpToDate, "every file is there: nothing to make");
        std::fs::remove_file(dir.join("assets/letsgo/a_0.glb")).unwrap();
        assert_eq!(scenery(&dir), State::Damaged);
        assert!(names(to_make(&dir, "Let's Go", &both, false)).contains(&"letsgo_scenery".to_string()), "the plan lists the scenery");
        assert!(stale_line(&status(&dir), "Let's Go").is_some_and(|l| l.contains("scenery files")));
        std::fs::write(dir.join("assets/letsgo/a_0.glb"), b"glb").unwrap();
        assert!(to_make(&dir, "Let's Go", &both, false).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The rooms, the Pokémon and the people hold up to the same rule as the scenery: a note that says made, a manifest that names a file
    /// that is not there, and the group is made again; each group by its own manifest (the models' file holds both the Pokémon, with a `dex`,
    /// and the people).
    #[test]
    fn a_group_whose_manifest_names_a_missing_file_is_made_again() {
        let dir = std::env::temp_dir().join(format!("fr3d-files-all-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let both = [Source { name: "game.nsp".into(), size: 7, fingerprint: "abc".into() }];
        let sources = r#"[{"name":"game.nsp","size":7,"fingerprint":"abc"}]"#;
        let mut by_folder: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for r in recipes().iter().filter(|r| r.from == "Let's Go") {
            let rows = r.rows.iter().map(|x| format!("\"{}\"", x.id)).collect::<Vec<_>>().join(",");
            by_folder.entry(r.folder.clone()).or_default().push(format!(r#"{{"group":"{}","rows":[{rows}],"version":"0.18.1","date":"2026-12-07","counts":"","sources":{sources}}}"#, r.group));
        }
        for (folder, notes) in by_folder {
            std::fs::create_dir_all(dir.join(&folder)).unwrap();
            std::fs::write(dir.join(&folder).join("import.json"), format!("[{}]", notes.join(","))).unwrap();
        }
        let put = |name: &str, text: &str| {
            std::fs::create_dir_all(dir.join("assets").join(name).parent().unwrap()).unwrap();
            std::fs::write(dir.join("assets").join(name), text).unwrap();
        };
        put("letsgo/rooms/rooms.json", r#"{"rooms": {"a": {"scene": {"path": "letsgo/rooms/a.glb"}}, "b": {"floor": {"texture": "letsgo/rooms/b.png"}}}}"#);
        put("models/slice-models.json", r#"[{"key": "pika", "file": "models/pika.glb", "dex": 25, "shiny_file": "models/pika_s.glb"}, {"key": "red", "file": "models/red.glb"}]"#);
        let all_files = ["letsgo/rooms/a.glb", "letsgo/rooms/b.png", "models/pika.glb", "models/pika_s.glb", "models/red.glb"];
        for f in all_files {
            put(f, "x");
        }
        let states = |dir: &Path| status(dir).into_iter().filter(|(r, _, _)| r.from == "Let's Go").map(|(r, s, _)| (r.group, s)).collect::<Vec<_>>();
        let damaged = |dir: &Path| states(dir).into_iter().filter(|(_, s)| *s == State::Damaged).map(|(g, _)| g).collect::<Vec<_>>();
        assert!(!damaged(&dir).iter().any(|g| ["letsgo_rooms", "letsgo_pokemon", "letsgo_people"].contains(&g.as_str())), "every file is there: none is damaged");
        for (gone, group) in [("letsgo/rooms/a.glb", "letsgo_rooms"), ("letsgo/rooms/b.png", "letsgo_rooms"), ("models/pika.glb", "letsgo_pokemon"), ("models/pika_s.glb", "letsgo_pokemon"), ("models/red.glb", "letsgo_people")] {
            std::fs::remove_file(dir.join("assets").join(gone)).unwrap();
            let d = damaged(&dir);
            assert_eq!(d.iter().filter(|g| ["letsgo_rooms", "letsgo_pokemon", "letsgo_people"].contains(&g.as_str())).collect::<Vec<_>>(), [&group.to_string()], "{gone}");
            assert!(to_make(&dir, "Let's Go", &both, false).iter().any(|r| r.group == group), "{gone}: the plan lists {group}");
            put(gone, "x");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The item pictures hold up to the same rule (D-592, #705): a note that says made and a listing that names a picture that is not
    /// there, or a listing that is gone or cannot be read, and the group is made again. A ball's own Let's Go icon is not needed (the game
    /// draws the ball from its model, which the people's group makes).
    #[test]
    fn an_item_group_whose_listing_or_picture_is_gone_is_made_again() {
        let dir = std::env::temp_dir().join(format!("fr3d-files-items-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let both = [Source { name: "game.nsp".into(), size: 7, fingerprint: "abc".into() }];
        let sources = r#"[{"name":"game.nsp","size":7,"fingerprint":"abc"}]"#;
        for r in recipes().iter().filter(|r| r.group == "letsgo_items" || r.group == "firered_items") {
            let rows = r.rows.iter().map(|x| format!("\"{}\"", x.id)).collect::<Vec<_>>().join(",");
            std::fs::create_dir_all(dir.join(&r.folder)).unwrap();
            std::fs::write(dir.join(&r.folder).join("import.json"), format!(r#"[{{"group":"{}","rows":[{rows}],"version":"0.19.0","date":"2026-12-08","counts":"","sources":{sources}}}]"#, r.group)).unwrap();
        }
        let put = |name: &str, text: &str| {
            std::fs::create_dir_all(dir.join("assets").join(name).parent().unwrap()).unwrap();
            std::fs::write(dir.join("assets").join(name), text).unwrap();
        };
        let lg = r#"{"size": 128, "items": {"potion": {"file": "letsgo_items/potion.png"}, "poke_ball": {"file": "letsgo_items/poke_ball.png"}}, "ball_view": {"rotation": [-0.043625, 0.0, 0.0, 0.999048], "fov": 0.475326, "fill": 0.5625, "balls": {"poke_ball": "ball_poke"}}}"#;
        let fr = r#"{"size": 96, "items": {"antidote": {"item": "ITEM_ANTIDOTE"}}}"#;
        put("letsgo_items/items.json", lg);
        put("letsgo_items/potion.png", "x");
        put("items/icons/icons.json", fr);
        put("items/icons/antidote.png", "x");
        let damaged = |dir: &Path| {
            let mut d: Vec<String> = status(dir).into_iter().filter(|(r, s, _)| *s == State::Damaged && r.group.ends_with("_items")).map(|(r, _, _)| r.group).collect();
            d.sort();
            d
        };
        assert!(damaged(&dir).is_empty(), "every listed picture is there (the ball's own icon is not needed): none is damaged");
        for (gone, group) in [("letsgo_items/potion.png", "letsgo_items"), ("items/icons/antidote.png", "firered_items"), ("letsgo_items/items.json", "letsgo_items"), ("items/icons/icons.json", "firered_items")] {
            let text = std::fs::read_to_string(dir.join("assets").join(gone)).unwrap();
            std::fs::remove_file(dir.join("assets").join(gone)).unwrap();
            assert_eq!(damaged(&dir), [group], "{gone}");
            let from = if group == "letsgo_items" { "Let's Go" } else { "FireRed" };
            assert!(to_make(&dir, from, &both, false).iter().any(|r| r.group == group), "{gone}: the plan lists {group}");
            put(gone, &text);
        }
        // A listing that cannot be read, or one without Let's Go's view of the balls.
        for (listing, bad, group) in [("letsgo_items/items.json", "{", "letsgo_items"), ("letsgo_items/items.json", r#"{"items": {}}"#, "letsgo_items"), ("items/icons/icons.json", "[]", "firered_items")] {
            let text = std::fs::read_to_string(dir.join("assets").join(listing)).unwrap();
            put(listing, bad);
            assert_eq!(damaged(&dir), [group], "{listing}: {bad}");
            put(listing, &text);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The balls the item listing draws are Let's Go people's models (item_balls.rs `missing_models`): a people group whose catalog has
    /// no row for one, or whose catalog is gone or cannot be read while the listing draws balls, is Damaged and the plan makes it again;
    /// the Pokemon's group (the same catalog's rows with a `dex`) is not touched by the balls.
    #[test]
    fn a_people_group_whose_catalog_lacks_a_drawn_ball_is_made_again() {
        let dir = std::env::temp_dir().join(format!("fr3d-files-balls-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let both = [Source { name: "game.nsp".into(), size: 7, fingerprint: "abc".into() }];
        let sources = r#"[{"name":"game.nsp","size":7,"fingerprint":"abc"}]"#;
        for r in recipes().iter().filter(|r| ["letsgo_people", "letsgo_pokemon", "letsgo_items"].contains(&r.group.as_str())) {
            let rows = r.rows.iter().map(|x| format!("\"{}\"", x.id)).collect::<Vec<_>>().join(",");
            std::fs::create_dir_all(dir.join(&r.folder)).unwrap();
            let path = dir.join(&r.folder).join("import.json");
            let mut notes: Vec<serde_json::Value> = std::fs::read_to_string(&path).ok().map(|t| serde_json::from_str(&t).unwrap()).unwrap_or_default();
            notes.push(serde_json::from_str(&format!(r#"{{"group":"{}","rows":[{rows}],"version":"0.19.0","date":"2026-12-08","counts":"","sources":{sources}}}"#, r.group)).unwrap());
            std::fs::write(&path, serde_json::to_string(&notes).unwrap()).unwrap();
        }
        let put = |name: &str, text: &str| {
            std::fs::create_dir_all(dir.join("assets").join(name).parent().unwrap()).unwrap();
            std::fs::write(dir.join("assets").join(name), text).unwrap();
        };
        put("letsgo_items/items.json", r#"{"size": 128, "items": {"poke_ball": {"file": "letsgo_items/poke_ball.png"}}, "ball_view": {"rotation": [-0.043625, 0.0, 0.0, 0.999048], "fov": 0.475326, "fill": 0.5625, "balls": {"poke_ball": "ball_poke"}}}"#);
        put("models/ball_poke/ball_poke.glb", "x");
        put("models/bulbasaur/bulbasaur.glb", "x");
        let whole = r#"[{"key": "ball_poke", "file": "models/ball_poke/ball_poke.glb"}, {"key": "bulbasaur", "dex": 1, "file": "models/bulbasaur/bulbasaur.glb"}]"#;
        let damaged = |dir: &Path| {
            let mut d: Vec<String> = status(dir).into_iter().filter(|(r, s, _)| *s == State::Damaged && r.group.starts_with("letsgo_")).map(|(r, _, _)| r.group).collect();
            d.sort();
            d
        };
        put("models/slice-models.json", whole);
        assert!(damaged(&dir).is_empty(), "every model and the ball's row are there: {:?}", damaged(&dir));
        for (catalog, why) in [(Some(r#"[{"key": "bulbasaur", "dex": 1, "file": "models/bulbasaur/bulbasaur.glb"}]"#), "no row for ball_poke"), (Some("[{"), "not Setup's JSON"), (None, "gone")] {
            match catalog {
                Some(text) => put("models/slice-models.json", text),
                None => std::fs::remove_file(dir.join("assets/models/slice-models.json")).unwrap(),
            }
            assert_eq!(damaged(&dir), ["letsgo_people"], "{why}");
            assert!(to_make(&dir, "Let's Go", &both, false).iter().any(|r| r.group == "letsgo_people"), "{why}: the plan lists letsgo_people");
            put("models/slice-models.json", whole);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SETUP-MAP-CACHE: of the maps the missing scenery rows name, the ones named only by keyed rows are the keyed areas; a map any row that is not keyed names is a floor.
    #[test]
    fn the_scenery_keyed_areas_are_the_maps_only_keyed_rows_name() {
        let dir = std::env::temp_dir().join(format!("fr3d-keyed-areas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("assets/letsgo")).unwrap();
        std::fs::write(dir.join("assets/letsgo/scenery.json"), r#"{"pewter":{"scenes":[],"ground":"letsgo"}}"#).unwrap();
        let src = [Source { name: "lg.rom".into(), size: 8, fingerprint: "abc".into() }];
        let table = |extra: &[serde_json::Value]| {
            let mut v: serde_json::Value = serde_json::from_str(RECIPES_JSON).unwrap();
            let g = v["recipes"].as_array_mut().unwrap().iter_mut().find(|r| r["group"] == "letsgo_scenery").unwrap();
            for row in extra {
                g["rows"].as_array_mut().unwrap().push(row.clone());
            }
            recipes_of(&v.to_string())
        };
        write(&dir, &[note("letsgo_scenery", src.to_vec(), "")]).unwrap();
        let keyed = |extra: &[serde_json::Value]| to_make_of(table(extra), &dir, "Let's Go", &src, false).into_iter().find(|r| r.group == "letsgo_scenery").map(|r| (r.areas, r.keyed_areas));
        let row = |id: &str, areas: &[&str], keyed: Option<bool>| {
            let mut r = serde_json::json!({"id": id, "areas": areas, "changes": id, "gains": id});
            if let Some(k) = keyed {
                r["keyed"] = serde_json::json!(k);
            }
            r
        };
        let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(keyed(&[row("a", &["route24", "pewter"], Some(true))]), Some((Some(names(&["pewter", "route24"])), names(&["pewter", "route24"]))), "keyed rows: every map they name is keyed");
        assert_eq!(keyed(&[row("a", &["route24", "pewter"], None)]), Some((Some(names(&["pewter", "route24"])), vec![])), "a row with no word is a floor");
        assert_eq!(
            keyed(&[row("old", &["pewter"], Some(false)), row("new", &["pewter", "route24"], Some(true))]),
            Some((Some(names(&["pewter", "route24"])), names(&["route24"]))),
            "pewter is named by a row that is not keyed too: made again; route24 only by a keyed one"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The shipped table with one more row at the end of `group`'s rows, as a pull request adds one.
    /// Brilliant Diamond's Pokémon by kind (review of D-1291, proposals 4 and 8): a row that names kinds makes those kinds only; the row that says the import
    /// no longer makes what nothing uses ("none") makes nothing for an install that lacks it, yet the note then holds it; Let's Go's Pokémon being
    /// made again is no reason for Brilliant Diamond's to be (to_make for "Brilliant Diamond" takes nothing of Let's Go's).
    #[test]
    fn brilliant_diamond_is_made_for_the_kinds_a_row_names_and_for_none_when_a_row_changes_nothing_installed() {
        let dir = std::env::temp_dir().join(format!("fr3d-bd-areas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("assets/models/bd0152")).unwrap();
        std::fs::write(dir.join("assets/models/bd0152/bd0152.glb"), b"m").unwrap();
        std::fs::write(dir.join("assets/models/bd0152/bd0152_shiny.glb"), b"s").unwrap();
        std::fs::write(
            dir.join("assets/models/slice-models.json"),
            r#"[{"key":"chikorita","source":"bdsp","file":"models/bd0152/bd0152.glb","shiny_file":"models/bd0152/bd0152_shiny.glb"}]"#,
        )
        .unwrap();
        let src = [Source { name: "bd.nsp".into(), size: 8, fingerprint: "abc".into() }];
        let table = |extra: &[serde_json::Value]| {
            let mut v: serde_json::Value = serde_json::from_str(RECIPES_JSON).unwrap();
            let g = v["recipes"].as_array_mut().unwrap().iter_mut().find(|r| r["group"] == "bdsp_pokemon").unwrap();
            for row in extra {
                g["rows"].as_array_mut().unwrap().push(row.clone());
            }
            recipes_of(&v.to_string())
        };
        let areas = |t: Vec<Recipe>, again: bool| to_make_of(t, &dir, "Brilliant Diamond", &src, again).into_iter().find(|r| r.group == "bdsp_pokemon").map(|r| r.areas);
        let none_row = "bd-unused-parts-not-made";
        let row = |id: &str, areas: serde_json::Value| serde_json::json!({"id": id, "areas": areas, "changes": id, "gains": id});
        // An install made before the row: its note holds every other row.
        let mut old = note("bdsp_pokemon", src.to_vec(), "");
        assert!(old.rows.iter().any(|r| r == none_row), "the table has the row that says what is no longer made");
        old.rows.retain(|r| r != none_row);
        write(&dir, &[old]).unwrap();
        let current = table(&[]);
        // No kind at all: the group is "made" for none (Setup skips the importer and only notes the row), and says no gain to choose files again for.
        assert_eq!(areas(current.clone(), false), Some(Some(vec![])), "installed Brilliant Diamond models are not made again for it");
        assert_eq!(stale_line(&status_of(current.clone(), &dir), "Brilliant Diamond"), None);
        // A row that names "numbers": written on the models already made; kept in the areas beside the kinds, never a reason to make a kind.
        assert_eq!(areas(table(&[row("fix-numbers", serde_json::json!("numbers"))]), false), Some(Some(vec!["numbers".to_string()])));
        assert_eq!(areas(table(&[row("fix-numbers", serde_json::json!(["numbers"])), row("fix-kind", serde_json::json!(["282"]))]), false), Some(Some(vec!["282".to_string(), "numbers".to_string()])));
        // A row naming kinds: those kinds only, sorted, once; with the none row beside it the same.
        assert_eq!(areas(table(&[row("fix-two", serde_json::json!(["351", "282"])), row("fix-three", serde_json::json!(["282"]))]), false), Some(Some(vec!["282".to_string(), "351".to_string()])));
        // A row for all, a word that is no kind, or no areas: the whole group. The player asked for it again: the whole group.
        assert_eq!(areas(table(&[row("fix-all", serde_json::json!("all"))]), false), Some(None));
        assert_eq!(areas(table(&[row("fix-word", serde_json::json!(["kit"]))]), false), Some(None), "Brilliant Diamond: a stage word is no kind, the whole group");
        assert_eq!(areas(table(&[row("fix-none-named", serde_json::json!([]))]), false), Some(None));
        assert_eq!(areas(current.clone(), true), Some(None));
        // The models list gone, or a model file gone: the whole group.
        std::fs::remove_file(dir.join("assets/models/bd0152/bd0152_shiny.glb")).unwrap();
        assert_eq!(areas(current.clone(), false), Some(None), "a file of an entry gone: whole");
        std::fs::write(dir.join("assets/models/bd0152/bd0152_shiny.glb"), b"s").unwrap();
        // Written once the row is noted, nothing is made at all.
        write(&dir, &[note("bdsp_pokemon", src.to_vec(), "")]).unwrap();
        assert_eq!(areas(current, false), None, "the note holds every row: nothing to make");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn table_with_a_row(group: &str, id: &str, gain: &str) -> Vec<Recipe> {
        let mut v: serde_json::Value = serde_json::from_str(RECIPES_JSON).unwrap();
        let g = v["recipes"].as_array_mut().unwrap().iter_mut().find(|r| r["group"] == group).unwrap();
        g["rows"].as_array_mut().unwrap().push(serde_json::json!({"id": id, "areas": ["route24"], "changes": gain, "gains": gain}));
        recipes_of(&v.to_string())
    }

    /// Rows instead of numbers (SETUP-BY-AREA 2.1, R4), through the files an install holds: the notes a version before
    /// the rows wrote (the last number, no rows), read against a table that has since gained one row.
    #[test]
    fn a_new_row_makes_its_group_and_an_unknown_row_is_a_newer_versions() {
        let dir = std::env::temp_dir().join(format!("fr3d-rows-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let both = [Source { name: "game.nsp".into(), size: 7, fingerprint: "abc".into() }, Source { name: "update.nsp".into(), size: 3, fingerprint: "def".into() }];
        let sources = r#"[{"name":"game.nsp","size":7,"fingerprint":"abc"},{"name":"update.nsp","size":3,"fingerprint":"def"}]"#;
        // Every Let's Go group's note as the last version before the rows wrote it: its last number, its files, no rows.
        let old_notes = |dir: &Path, groups: &dyn Fn(&Recipe) -> bool| {
            let mut by_folder: std::collections::BTreeMap<String, Vec<String>> = Default::default();
            for r in recipes().iter().filter(|r| r.from == "Let's Go" && groups(r)) {
                by_folder.entry(r.folder.clone()).or_default().push(format!(r#"{{"group":"{}","recipe":{},"version":"0.18.1","date":"2026-12-07","counts":"","sources":{sources}}}"#, r.group, r.recipe));
            }
            for (folder, notes) in by_folder {
                std::fs::create_dir_all(dir.join(&folder)).unwrap();
                std::fs::write(dir.join(&folder).join("import.json"), format!("[{}]", notes.join(","))).unwrap();
            }
        };
        let names = |v: Vec<Recipe>| v.into_iter().map(|r| r.group).collect::<Vec<_>>();
        // An install at 0.18.1, every note at its last number: the groups that gained a row since (a row with no number) are made, with
        // the groups that read them; the scenery's first such row is `setup-couplings`, and the people follow it.
        old_notes(&dir, &|_| true);
        let since: Vec<String> = recipes().into_iter().filter(|r| r.from == "Let's Go" && r.rows.iter().any(|row| row.was.is_none())).map(|r| r.group).collect();
        let made = names(to_make(&dir, "Let's Go", &both, false));
        assert!(since.iter().all(|g| made.contains(g)), "{made:?} must hold {since:?}");
        assert!(made.contains(&"letsgo_scenery".to_string()) && made.contains(&"letsgo_people".to_string()), "{made:?}");
        // From here: every group current. Where the number alone says so, the old note; where rows were added since, this version's.
        for f in ["assets/models", "assets/letsgo", "assets/letsgo/rooms", "assets/letsgo_effects"] {
            let _ = std::fs::remove_file(dir.join(f).join("import.json"));
        }
        old_notes(&dir, &|r| r.rows.iter().all(|row| row.was.is_some()));
        let newer: Vec<Note> = recipes().iter().filter(|r| r.from == "Let's Go" && r.rows.iter().any(|row| row.was.is_none())).map(|r| note(&r.group, both.to_vec(), "")).collect();
        write(&dir, &newer).unwrap();
        whole_item_listings(&dir);
        assert!(!recipes().iter().find(|r| r.group == "letsgo_rooms").unwrap().rows.iter().any(|row| row.id == "look-route-24-ledges"), "this test adds a rooms row the table does not have yet");
        let state = |table: Vec<Recipe>, g: &str| status_of(table, &dir).into_iter().find(|(r, _, _)| r.group == g).map(|(_, s, _)| s).unwrap();
        // The table those notes were made by: every number became a row the note holds, so nothing is made.
        assert!(to_make(&dir, "Let's Go", &both, false).is_empty());
        assert!(status(&dir).iter().filter(|(r, _, _)| r.from == "Let's Go").all(|(_, s, _)| *s == State::UpToDate));
        // One new row for the rooms (its id a board piece's, no number): the rooms are made, and nothing else.
        let table = table_with_a_row("letsgo_rooms", "look-route-24-ledges", "Route 24's ledges");
        assert_eq!(names(to_make_of(table.clone(), &dir, "Let's Go", &both, false)), ["letsgo_rooms"]);
        let lacks = state(table.clone(), "letsgo_rooms");
        assert!(matches!(&lacks, State::CanBeImproved(rows) if rows.len() == 1 && rows[0].id == "look-route-24-ledges" && rows[0].was.is_none() && rows[0].areas == ["route24"]), "{lacks:?}");
        assert_eq!(stale_line(&status_of(table.clone(), &dir), "Let's Go").as_deref(), Some("Added by an older version. Choose your files again to get Route 24's ledges."));
        // A row for the scenery makes the people too (`needs`), as a raised number did.
        let scenery = table_with_a_row("letsgo_scenery", "look-route-24-ledges", "Route 24's ledges");
        assert_eq!(names(to_make_of(scenery.clone(), &dir, "Let's Go", &both, false)), ["letsgo_scenery", "letsgo_people"]);
        std::fs::create_dir_all(dir.join("assets/letsgo")).unwrap();
        let manifest = dir.join("assets/letsgo/scenery.json");
        std::fs::write(&manifest, b"{}").unwrap();
        // SETUP-BY-AREA: a scenery made only for rows that name their areas is made for those areas alone; the people it pulls in, and a
        // group whose scripts make the whole group (the rooms), are made whole.
        let by_area = |rows: &[(&str, serde_json::Value)]| {
            let mut v: serde_json::Value = serde_json::from_str(RECIPES_JSON).unwrap();
            let g = v["recipes"].as_array_mut().unwrap().iter_mut().find(|r| r["group"] == "letsgo_scenery").unwrap();
            for (id, areas) in rows {
                g["rows"].as_array_mut().unwrap().push(serde_json::json!({"id": id, "areas": areas, "gains": id}));
            }
            recipes_of(&v.to_string())
        };
        let areas_of = |table: Vec<Recipe>, group: &str| to_make_of(table, &dir, "Let's Go", &both, false).into_iter().find(|r| r.group == group).map(|r| r.areas);
        assert_eq!(areas_of(scenery.clone(), "letsgo_scenery"), Some(Some(vec!["route24".to_string()])));
        // The importer keeps the entries of the maps it does not make: a manifest that is gone or cannot be read leaves it none, so the whole group is made.
        std::fs::remove_file(&manifest).unwrap();
        assert_eq!(areas_of(scenery.clone(), "letsgo_scenery"), Some(None), "no scenery.json: the whole group");
        std::fs::write(&manifest, b"[").unwrap();
        assert_eq!(areas_of(scenery.clone(), "letsgo_scenery"), Some(None), "a scenery.json that cannot be read: the whole group");
        std::fs::write(&manifest, b"{}").unwrap();
        assert_eq!(areas_of(by_area(&[("row-a", serde_json::json!(["route3", "route24"])), ("row-b", serde_json::json!(["pewter", "route24"]))]), "letsgo_scenery"), Some(Some(vec!["pewter".to_string(), "route24".to_string(), "route3".to_string()])), "the areas of every missing row, sorted, once each");
        assert_eq!(areas_of(by_area(&[("row-a", serde_json::json!(["route3"])), ("row-b", serde_json::json!("all"))]), "letsgo_scenery"), Some(None), "one row for all areas: the whole group");
        assert_eq!(areas_of(by_area(&[("row-a", serde_json::json!(["route3", "kit"]))]), "letsgo_scenery"), Some(Some(vec!["kit".to_string(), "route3".to_string()])), "setup-remake-named: a row that names a stage of the scenery makes that stage whole and its maps by area, not the whole scenery");
        // SETUP-SPEED-REVIEW 10: the people read only the kit's piece list, so a scenery made for some maps pulls them in no more; a scenery made whole (a row that names the kit, all) still does.
        assert_eq!(areas_of(by_area(&[("row-a", serde_json::json!(["route3"]))]), "letsgo_people"), None, "a scenery row that names maps does not make the people");
        assert_eq!(areas_of(by_area(&[("row-a", serde_json::json!(["route3", "kit"]))]), "letsgo_people"), Some(None), "a scenery row that names the kit makes the people whole");
        assert_eq!(areas_of(by_area(&[("row-a", serde_json::json!("all"))]), "letsgo_people"), Some(None), "a scenery row for all areas makes the people whole");
        // D-1108: the rooms the same way, over their own manifest (rooms/rooms.json): none, or one that cannot be read, makes them whole.
        assert_eq!(areas_of(table.clone(), "letsgo_rooms"), Some(None), "no rooms.json: the rooms whole");
        let rooms_manifest = dir.join("assets/letsgo/rooms/rooms.json");
        std::fs::create_dir_all(rooms_manifest.parent().unwrap()).unwrap();
        std::fs::write(&rooms_manifest, b"[").unwrap();
        assert_eq!(areas_of(table.clone(), "letsgo_rooms"), Some(None), "a rooms.json that cannot be read: the rooms whole");
        std::fs::write(&rooms_manifest, br#"{"rooms": {}}"#).unwrap();
        assert_eq!(areas_of(table.clone(), "letsgo_rooms"), Some(Some(vec!["route24".to_string()])), "the rooms its one missing row names (the importer makes every room for a name it does not know)");
        std::fs::remove_file(&rooms_manifest).unwrap();
        assert_eq!(to_make_of(by_area(&[("row-a", serde_json::json!(["route3"]))]), &dir, "Let's Go", &both, true).iter().map(|r| r.areas.clone()).collect::<Vec<_>>(), vec![None; 6], "the player asked for it all again: every group whole");
        let other = [Source { name: "game.nsp".into(), size: 8, fingerprint: "abc".into() }, Source { name: "update.nsp".into(), size: 3, fingerprint: "def".into() }];
        assert_eq!(to_make_of(by_area(&[("row-a", serde_json::json!(["route3"]))]), &dir, "Let's Go", &other, false).iter().find(|r| r.group == "letsgo_scenery").unwrap().areas, None, "other game files: the whole group");
        // Two rows from two branches: the order they were merged in does not matter, and a note that holds one lacks the other.
        let mut one = note("letsgo_rooms", both.to_vec(), "");
        one.rows.push("look-route-24-ledges".into());
        write(&dir, &[one]).unwrap();
        assert!(to_make_of(table.clone(), &dir, "Let's Go", &both, false).is_empty());
        assert_eq!(state(table.clone(), "letsgo_rooms"), State::UpToDate);
        // That note holds a row the shipped table lacks: made by a newer version, and left alone.
        assert_eq!(of_after(&dir, "letsgo_rooms"), State::MadeByNewer);
        assert!(to_make(&dir, "Let's Go", &both, false).is_empty());
        assert_eq!(stale_line(&status(&dir), "Let's Go"), None);
        // The note this version writes says the frozen number (older versions read it) and every row by its id.
        let text = std::fs::read_to_string(dir.join("assets/letsgo/rooms/import.json")).unwrap();
        let rooms = recipes().into_iter().find(|r| r.group == "letsgo_rooms").unwrap();
        let written: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(written[0]["recipe"], rooms.recipe);
        assert_eq!(written[0]["rows"].as_array().unwrap().len(), rooms.rows.len() + 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The people and the Pokémon share assets/models/import.json. Writing one group's note keeps the other's as
    /// it is in the file, also when this version cannot read it whole (no number; a field it does not know): before,
    /// such a note was dropped on the next write and its group was made again or taken for never added.
    #[test]
    fn a_shared_folder_write_keeps_the_other_groups_note() {
        let dir = std::env::temp_dir().join(format!("fr3d-shared-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("assets/models")).unwrap();
        let path = dir.join("assets/models/import.json");
        let people = r#"{"group":"letsgo_people","rows":["letsgo_people-1","from-a-later-setup"],"made":{"key":"k1"},"sources":[{"name":"game.nsp","size":7,"fingerprint":"abc"}]}"#;
        std::fs::write(&path, format!("[{people}]")).unwrap();
        // Read: a note without the number is still its group's note.
        let notes = read(&dir);
        assert_eq!(notes.len(), 1);
        assert_eq!((notes[0].group.as_str(), notes[0].recipe, notes[0].rows.len()), ("letsgo_people", 0, 2));
        // Write the Pokémon's note beside it: the people's note is there, byte for byte what it said.
        let src = Source { name: "game.nsp".into(), size: 7, fingerprint: "abc".into() };
        write(&dir, &[note("letsgo_pokemon", vec![src.clone()], "151 of 151 Pokémon")]).unwrap();
        let list: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let kept = list.as_array().unwrap().iter().find(|n| n["group"] == "letsgo_people").expect("the people's note is kept");
        assert_eq!(kept, &serde_json::from_str::<serde_json::Value>(people).unwrap());
        assert_eq!(read(&dir).iter().map(|n| n.group.as_str()).collect::<Vec<_>>(), ["letsgo_people", "letsgo_pokemon"]);
        // The other way round, and a second write of the same group replaces its own note only.
        write(&dir, &[note("letsgo_pokemon", vec![src], "again")]).unwrap();
        let list: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(list.as_array().unwrap().len(), 2);
        assert_eq!(list[0], serde_json::from_str::<serde_json::Value>(people).unwrap());
        assert_eq!(list[1]["counts"], "again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The table itself: a row's id is unique in the whole table, a row is `<group>-<n>` exactly when it was the
    /// number n, the numbers are every one up to the frozen `recipe` with no gap, and every row says what it touches.
    #[test]
    fn row_ids_are_unique_and_the_numbers_are_frozen_whole() {
        let table: serde_json::Value = serde_json::from_str(RECIPES_JSON).unwrap();
        // The numbers as they stood when rows replaced them (0.18.1): a number raised or lowered here changes what every
        // note on a player's disk holds. A change to an import is a new row, never a number.
        let frozen: Vec<(String, u64)> = table["recipes"].as_array().unwrap().iter().map(|r| (r["group"].as_str().unwrap().to_string(), r["recipe"].as_u64().unwrap())).collect();
        let expected = [("firered_battle", 7), ("firered_music", 14), ("letsgo_scenery", 46), ("letsgo_people", 9), ("letsgo_rooms", 21), ("letsgo_pokemon", 16), ("letsgo_effects", 2), ("letsgo_items", 1), ("firered_items", 1), ("bdsp_pokemon", 1)];
        assert_eq!(frozen, expected.map(|(g, n)| (g.to_string(), n)), "the recipe numbers are frozen");
        let mut seen = std::collections::BTreeSet::new();
        for r in table["recipes"].as_array().unwrap() {
            let (group, recipe) = (r["group"].as_str().unwrap(), r["recipe"].as_u64().unwrap());
            assert!(r.get("changes").is_none() && r.get("gains").is_none(), "{group}: what a change adds is said in its row");
            let rows = r["rows"].as_array().unwrap();
            let numbers: Vec<u64> = rows.iter().filter_map(|row| row["was"].as_u64()).collect();
            assert_eq!(numbers, (1..=recipe).collect::<Vec<_>>(), "{group}: one row for every number up to the frozen one, in order");
            for row in rows {
                let id = row["id"].as_str().unwrap();
                assert!(seen.insert(id.to_string()), "row id {id} is in the table twice");
                match row["was"].as_u64() {
                    Some(n) => assert_eq!(id, format!("{group}-{n}")),
                    None => assert!(!id.starts_with(&format!("{group}-")) || id[group.len() + 1..].parse::<u64>().is_err(), "{id}: a new row's id is its board piece's, never a number"),
                }
                assert!(row["areas"] == "all" || row["areas"] == NO_AREAS || row["areas"] == REFRESH_AREAS || row["areas"].as_array().is_some_and(|a| !a.is_empty() && a.iter().all(|x| x.is_string())), "{id}: areas is \"all\", \"none\", \"numbers\" or a list of names");
            }
        }
    }

    /// stop-named-not-fatal: a note that names stopped areas is not up to date: its group is made again, for those areas alone, until they are made whole.
    #[test]
    fn areas_that_stopped_are_made_again_alone_and_the_note_is_not_up_to_date() {
        let dir = std::env::temp_dir().join(format!("fr3d-stopped-note-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let src = vec![Source { name: "a".into(), size: 1, fingerprint: "f".into() }];
        let whole = note("letsgo_scenery", src.clone(), "");
        let stopped = with_stopped(whole.clone(), &[], None, vec!["route12".into(), "pewter".into(), "route12".into()]);
        assert_eq!(stopped.stopped, vec!["pewter".to_string(), "route12".to_string()]);
        write(&dir, &[stopped.clone()]).unwrap();
        assert_eq!(read(&dir).into_iter().find(|n| n.group == "letsgo_scenery").unwrap().stopped, stopped.stopped, "the note keeps them");
        let table = recipes();
        let r = table.iter().find(|r| r.group == "letsgo_scenery").unwrap();
        assert!(r.missing(&stopped).is_empty(), "no row is lacking: only the stopped areas make the group again");
        let again = to_make_of(table.clone(), &dir, "Let's Go", &src, false);
        let g = again.iter().find(|g| g.group == "letsgo_scenery").expect("a group with stopped areas is made again");
        assert_eq!(status_of(table.clone(), &dir).into_iter().find(|(r, _, _)| r.group == "letsgo_scenery").unwrap().1, State::Damaged);
        // whole when it cannot be made by area (its manifest is not there): the areas are only a narrowing of what is made
        assert!(g.areas.is_none() || g.areas == Some(vec!["pewter".to_string(), "route12".to_string()]));
        // a later run that made pewter again leaves route12 stopped; a whole run starts the list over
        let next = with_stopped(whole.clone(), &[stopped.clone()], Some(&["pewter".to_string()]), vec![]);
        assert_eq!(next.stopped, vec!["route12".to_string()]);
        assert!(with_stopped(whole, &[stopped], None, vec![]).stopped.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The note an older version wrote for `group`: the number before the last, and no rows.
    fn older(group: &str, sources: &[Source]) -> Note {
        let n = note(group, sources.to_vec(), "");
        let before = n.recipe - 1;
        n.made_before_rows(before)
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

    /// A row made for a version up to the one published is in that release already: an install at that version is never made it again. For a
    /// version in this table, the rows that name that version or an older one are exactly the ones that release has (the tag v1.2.1's 160). A row
    /// added since names a later version (the next release's). A VERSION with no entry here asserts nothing about the count, so nothing fails at a
    /// release cut: whoever wants the guard for a version adds its entry.
    #[test]
    fn no_row_added_since_the_published_version_names_that_version_or_an_older_one() {
        const PUBLISHED_ROWS: [(&str, usize); 1] = [("1.2.1", 160)];
        let key = |v: &str| -> Vec<u32> { v.split('.').map(|p| p.parse().unwrap()).collect() };
        let version = key(env!("CARGO_PKG_VERSION"));
        let mut older = Vec::new();
        for group in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("recipes")).unwrap().flatten().filter(|d| d.path().is_dir()) {
            for row in std::fs::read_dir(group.path()).unwrap().flatten() {
                let name = row.file_name().to_string_lossy().to_string();
                if name.starts_with('_') || !name.ends_with(".json") {
                    continue;
                }
                let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(row.path()).unwrap()).unwrap();
                if let Some(at) = v["at"].as_str() {
                    if key(at) <= version {
                        older.push(name);
                    }
                }
            }
        }
        older.sort();
        if let Some((_, count)) = PUBLISHED_ROWS.iter().find(|(v, _)| *v == env!("CARGO_PKG_VERSION")) {
            assert_eq!(older.len(), *count, "rows made for {} or older, beyond the published release's: {older:?}", env!("CARGO_PKG_VERSION"));
        }
    }
}
