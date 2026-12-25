//! 0.26.0 step O4 (design MOVES-animation-overhaul.md MO-36 to MO-39): Let's Go's own dress for a look, for a player who has Let's Go.
//!
//! Setup (tools/letsgo/import_letsgo_effects.py, the player's own files, on the player's PC) writes `assets/letsgo_effects/effects.json`, the
//! pictures and the effect models. This module reads that manifest and dresses the rows the game already plays, never makes a look of its own:
//!
//! * PICTURES on the parts: an emitter wears a picture Let's Go's own timeline of the move uses (else one its type's moves use more than
//!   moves in general), named `lg:<stem>` for the kit's materials;
//! * the TIMELINE'S ORDER: the parts of the look start where its timeline's particle files and models start, before the hit in the order
//!   the timeline starts them before its hit, after it in its order after (the row's hit does not move: FireRed's script made it);
//! * EFFECT MODELS: a model of the timeline that Setup made whole is drawn where the timeline shows it;
//! * CAMERAS: where the timeline names a camera the look cuts, at that frame (the shot is ours: the camera's own curves are not read).
//!
//! MO-39: with FireRed alone there is no manifest and no row changes; every row works whole without this. Nothing here reads a game's files
//! but the manifest Setup made; the repository holds none. Pure: no engine, so every rule is a unit test on a made-up manifest.
use crate::move_looks::{Looks, ModelPart, Piece, Place, Row, Shape, Side};
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Effects {
    #[serde(default)]
    pub moves: HashMap<String, MoveFx>,
    #[serde(default)]
    pub particles: HashMap<String, ParticleFx>,
    #[serde(default)]
    pub pictures: HashMap<String, PictureFx>,
    #[serde(default)]
    pub models: HashMap<String, ModelFx>,
    #[serde(default)]
    pub type_materials: HashMap<String, TypeMat>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct MoveFx {
    #[serde(default)]
    pub parts: HashMap<String, PartFx>,
}

/// One timeline of a move (`main` is the move's own).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct PartFx {
    pub first: u32,
    pub last: u32,
    #[serde(default)]
    pub hit: Option<HitFx>,
    #[serde(default)]
    pub particles: Vec<RecordFx>,
    #[serde(default)]
    pub models: Vec<RecordFx>,
    #[serde(default)]
    pub cameras: Vec<CameraFx>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct HitFx {
    pub frame: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct RecordFx {
    pub file: String,
    pub start: u32,
    #[serde(default)]
    pub end: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CameraFx {
    pub frame: u32,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ParticleFx {
    #[serde(default)]
    pub emitters: Vec<EmitterFx>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct EmitterFx {
    #[serde(default)]
    pub slots: Vec<SlotFx>,
    /// The first slot's picture only shifts where the second is read: no card wears it.
    #[serde(default)]
    pub shifts: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct SlotFx {
    #[serde(default)]
    pub picture: String,
    /// The picture's file stem under `pictures/` when Setup made it.
    #[serde(default)]
    pub file: Option<String>,
    /// The cells the slot divides its picture into, across and down (BUG-740ff713), and how Setup knows them: "read" from the slot
    /// (tools/letsgo/lg_particle.py); an older import's "likely" was guessed from the frame table and is not used (a round flash
    /// whose frame table runs to 8 is one picture, not a sheet).
    #[serde(default)]
    pub across: Option<u32>,
    #[serde(default)]
    pub down: Option<u32>,
    #[serde(default)]
    pub layout: Option<String>,
}

impl SlotFx {
    /// The name a row wears this slot's picture by (after `PICTURE_PREFIX`), if Setup made it: its file stem, and for a sheet of cells
    /// (more than one) `@<across>x<down>`, so one cell of it is drawn at a time (`sheet`), never the whole sheet on one square.
    fn worn(&self, fx: &Effects) -> Option<String> {
        let file = self.file.as_ref().filter(|f| fx.pictures.contains_key(*f))?;
        Some(match (self.across, self.down, self.layout.as_deref()) {
            (Some(a), Some(d), Some("read")) if a >= 1 && d >= 1 && a * d > 1 => format!("{file}{SHEET_MARK}{a}x{d}"),
            _ => file.clone(),
        })
    }
}

/// What marks a worn name as a sheet of cells: `<stem>@<across>x<down>`.
pub const SHEET_MARK: char = '@';

/// A worn picture's file stem and its cells across and down (1 x 1: the whole picture), from its name (`SlotFx::worn`).
pub fn sheet(name: &str) -> (&str, (u32, u32)) {
    let cells = |s: &str| {
        let (a, d) = s.split_once('x')?;
        let (a, d) = (a.parse::<u32>().ok()?, d.parse::<u32>().ok()?);
        (a >= 1 && d >= 1).then_some((a, d))
    };
    match name.rsplit_once(SHEET_MARK).and_then(|(stem, s)| cells(s).map(|c| (stem, c))) {
        Some((stem, c)) => (stem, c),
        None => (name, (1, 1)),
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PictureFx {}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ModelFx {
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub complete: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct TypeMat {
    #[serde(default)]
    pub pictures: Vec<String>,
}

/// The kit-material name of a Let's Go picture.
pub const PICTURE_PREFIX: &str = "lg:";
/// The most effect models one look wears (and the ceiling of 16 pieces counts them, MO-32).
const MOST_MODELS: usize = 2;
const MOST_PIECES: usize = 16;

pub fn parse(text: &str) -> Result<Effects, serde_json::Error> {
    serde_json::from_str(text)
}

/// The manifest Setup wrote under the assets folder, None without it (FireRed alone, or Let's Go not added).
pub fn read(assets: &std::path::Path) -> Option<Effects> {
    let text = std::fs::read_to_string(assets.join("letsgo_effects/effects.json")).ok()?;
    parse(&text).ok()
}

/// The timeline's frames on the look's own clock: its first frame at 0.04, its hit where the row's hit is, its last at 0.97.
struct Clock {
    first: f32,
    last: f32,
    hit: Option<(f32, f32)>,
}

impl Clock {
    fn at(&self, frame: u32) -> f32 {
        let f = frame as f32;
        let lerp = |a: f32, b: f32, k: f32| a + (b - a) * k.clamp(0., 1.);
        match self.hit {
            Some((hf, hp)) if hf > self.first && self.last > hf => {
                if f <= hf {
                    lerp(0.04, hp, (f - self.first) / (hf - self.first))
                } else {
                    lerp(hp, 0.97, (f - hf) / (self.last - hf))
                }
            }
            _ => lerp(0.04, 0.97, (f - self.first) / (self.last - self.first).max(1.)),
        }
    }
}

fn stem_of(file: &str) -> &str {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.rsplit_once('.').map_or(name, |(s, _)| s)
}

fn t0_of(p: &Piece) -> f32 {
    match p {
        Piece::Mesh(m) => m.t0,
        Piece::Emitter(e) => e.t0,
    }
}

fn window(p: &mut Piece) -> (&mut f32, &mut f32, f32) {
    match p {
        Piece::Mesh(m) => (&mut m.t0, &mut m.t1, 1.0),
        Piece::Emitter(e) => (&mut e.t0, &mut e.t1, 0.97),
    }
}

impl Effects {
    /// The pictures a move's own timeline uses, in the order its particle files start (each once), those Setup made.
    fn own_pictures(&self, part: &PartFx) -> Vec<String> {
        let mut files: Vec<&RecordFx> = part.particles.iter().collect();
        files.sort_by_key(|r| r.start);
        let mut out: Vec<String> = Vec::new();
        for r in files {
            for e in self.particles.get(&r.file).map(|p| p.emitters.as_slice()).unwrap_or_default() {
                for s in e.slots.iter().skip(usize::from(e.shifts)) {
                    if let Some(name) = s.worn(self) {
                        if !out.contains(&name) {
                            out.push(name);
                        }
                    }
                }
            }
        }
        out
    }

    /// The pictures of a type's material (names), as the files Setup made: the first slot of that name in the manifest, files in name order.
    fn type_pictures(&self, kind: &str) -> Vec<String> {
        let Some(t) = self.type_materials.get(kind) else { return Vec::new() };
        let mut files: Vec<&String> = self.particles.keys().collect();
        files.sort();
        let mut out = Vec::new();
        for name in &t.pictures {
            let found = files.iter().find_map(|f| {
                self.particles[*f].emitters.iter().flat_map(|e| e.slots.iter().skip(usize::from(e.shifts))).find(|s| &s.picture == name).and_then(|s| s.worn(self))
            });
            if let Some(f) = found {
                if !out.contains(&f) {
                    out.push(f);
                }
            }
        }
        out
    }
}

/// The row dressed by Let's Go's timeline of the move, None when it has none (or nothing in it changes the look).
pub fn dress(row: &Row, fx: &Effects) -> Option<Row> {
    let part = fx.moves.get(&row.num.to_string())?.parts.get("main")?;
    let mut out = row.clone();
    // Pictures.
    let mut pool = fx.own_pictures(part);
    // With Let's Go's own pictures of the move, the library's solid pieces (which have none) are left out of a look that has emitters.
    if !pool.is_empty() && out.parts.iter().any(|p| matches!(p, Piece::Emitter(_))) {
        out.parts.retain(|p| !matches!(p, Piece::Mesh(m) if matches!(m.shape, Shape::Streak | Shape::Cylinder | Shape::Sphere | Shape::Cone)));
    }
    if pool.is_empty() {
        pool = fx.type_pictures(&row.kind);
    }
    if !pool.is_empty() {
        let mut k = 0;
        for piece in &mut out.parts {
            if let Piece::Emitter(e) = piece {
                // A stat change's arrows say which way a stat went: they keep their own picture.
                if e.picture.starts_with("arrow_") {
                    continue;
                }
                let worn = &pool[k % pool.len()];
                e.picture = format!("{PICTURE_PREFIX}{worn}");
                // BUG-740ff713: a sheet's cells are its frames (one cell drawn at a time, running through them over the particle's life);
                // a single picture has one.
                let (_, (across, down)) = sheet(worn);
                e.frames = across * down;
                k += 1;
            }
        }
    }
    let hit_frac = (row.hit as f32 / row.length.max(1) as f32).clamp(0.05, 0.95);
    let clock = Clock { first: part.first as f32, last: part.last as f32, hit: part.hit.as_ref().map(|h| (h.frame as f32, hit_frac)) };
    // The timeline's order: before the hit, the parts that start before it take the timeline's starts before its hit, in order; after, after.
    if let Some(hit) = part.hit.as_ref().filter(|h| h.frame > part.first && part.last > h.frame) {
        let mut starts: Vec<u32> = part.particles.iter().chain(part.models.iter()).map(|r| r.start).collect();
        starts.sort_unstable();
        let (before, after): (Vec<u32>, Vec<u32>) = starts.into_iter().partition(|s| *s < hit.frame);
        let mut order: Vec<usize> = (0..out.parts.len()).collect();
        order.sort_by(|a, b| t0_of(&out.parts[*a]).total_cmp(&t0_of(&out.parts[*b])).then(a.cmp(b)));
        for (group, events) in [(true, before), (false, after)] {
            let members: Vec<usize> = order.iter().copied().filter(|i| (t0_of(&out.parts[*i]) < hit_frac - 1e-4) == group).collect();
            if members.is_empty() || events.is_empty() {
                continue;
            }
            for (n, i) in members.iter().enumerate() {
                let start = events[n * events.len() / members.len()];
                let (t0, t1, top) = window(&mut out.parts[*i]);
                let width = (*t1 - *t0).max(0.04);
                let ends_at_hit = group && (*t1 - hit_frac).abs() < 0.02;
                let mut new0 = clock.at(start);
                if group {
                    new0 = new0.min(hit_frac - 0.04);
                } else {
                    new0 = new0.max(hit_frac).min(top - 0.04);
                }
                if ends_at_hit {
                    *t0 = new0.min(*t1 - 0.04).max(0.0);
                } else {
                    *t0 = new0.max(0.0);
                    *t1 = (*t0 + width).min(top);
                }
            }
        }
    }
    // Effect models Setup made whole: shown where the timeline shows them (at the user before its hit, on the target from it).
    for m in &part.models {
        if out.models.len() >= MOST_MODELS || out.parts.len() + out.models.len() >= MOST_PIECES {
            break;
        }
        let Some(model) = fx.models.get(stem_of(&m.file)).filter(|m| m.complete && !m.file.is_empty()) else { continue };
        let t0 = clock.at(m.start);
        let t1 = clock.at(m.end.max(m.start + 1)).max(t0 + 0.06).min(1.0);
        let before = m.start < part.hit.as_ref().map_or(u32::MAX, |h| h.frame);
        let (place, on) = if before { (Place::Start, Side::User) } else { (Place::End, Side::Target) };
        out.models.push(ModelPart { file: format!("letsgo_effects/{}", model.file), t0, t1, from: place, to: place, on, r: 0.5, tint: row.own_colour() });
    }
    // Cameras the timeline names: the look cuts there.
    let mut cuts: Vec<f32> = part.cameras.iter().map(|c| clock.at(c.frame).clamp(0.02, 0.95)).collect();
    cuts.sort_by(f32::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 0.02);
    out.cuts = cuts;
    Some(out)
}

/// Every row Let's Go dresses, by move id.
pub fn dress_all(looks: &Looks, fx: &Effects) -> HashMap<String, Row> {
    looks.moves.iter().filter_map(|(id, r)| dress(r, fx).map(|d| (id.clone(), d))).collect()
}

/// The pictures (worn names, `SlotFx::worn`: a file stem, with its cells for a sheet) and models (paths under the assets folder) the dressed
/// rows ask for: what the game loads at its start (a picture from its stem's file, `sheet`).
pub fn needed(rows: &HashMap<String, Row>) -> (BTreeSet<String>, BTreeSet<String>) {
    files_of(rows.values())
}

/// `needed` for the rows of `moves` alone: what a battle asks for is the moves of those who stand in it.
pub fn needed_of<'a>(rows: &'a HashMap<String, Row>, moves: impl IntoIterator<Item = &'a str>) -> (BTreeSet<String>, BTreeSet<String>) {
    files_of(moves.into_iter().filter_map(|id| rows.get(id)))
}

fn files_of<'a>(rows: impl Iterator<Item = &'a Row>) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut pictures, mut models) = (BTreeSet::new(), BTreeSet::new());
    for r in rows {
        for p in &r.parts {
            if let Piece::Emitter(e) = p {
                if let Some(stem) = e.picture.strip_prefix(PICTURE_PREFIX) {
                    pictures.insert(stem.to_string());
                }
            }
        }
        models.extend(r.models.iter().map(|m| m.file.clone()));
    }
    (pictures, models)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::move_looks::looks;

    /// A made-up manifest for move number `num` with a timeline of two particle files before the hit, one after, a model and a camera.
    fn manifest(num: u32, with_model: bool) -> Effects {
        let text = format!(
            r#"{{"moves": {{"{num}": {{"parts": {{"main": {{"first": 0, "last": 100, "hit": {{"frame": 40}},
              "particles": [{{"file": "a/charge.ptcl", "start": 30, "end": 40}}, {{"file": "a/travel.ptcl", "start": 10, "end": 40}}, {{"file": "a/hit.ptcl", "start": 40, "end": 90}}],
              "models": [{{"file": "m/club/club.gfbmdl", "start": 45, "end": 70}}],
              "cameras": [{{"frame": 20}}]}}}}}}}},
              "particles": {{"a/charge.ptcl": {{"emitters": [{{"slots": [{{"picture": "spark", "file": "p_spark"}}]}}]}},
                            "a/travel.ptcl": {{"emitters": [{{"slots": [{{"picture": "flare", "file": "p_flare"}}]}}]}},
                            "a/hit.ptcl": {{"emitters": [{{"slots": [{{"picture": "star", "file": null}}]}}]}}}},
              "pictures": {{"p_spark": {{}}, "p_flare": {{}}}},
              "models": {{"club": {{"file": "models/club.glb", "complete": {with_model}}}}},
              "type_materials": {{"FIRE": {{"pictures": ["spark"]}}}}}}"#
        );
        parse(&text).expect("the made-up manifest")
    }

    fn a_row() -> Row {
        let mut r = looks().row("MOVE_EMBER").unwrap().clone();
        r.num = 52;
        r
    }

    /// SURF's red-and-black map only shifts where its water is read: it is no picture for a card of ours.
    #[test]
    fn a_map_that_only_shifts_another_picture_is_worn_by_no_card() {
        let fx = parse(r#"{"moves": {}, "particles": {"a/wave.ptcl": {"emitters": [{"shifts": true, "slots": [{"picture": "flow", "file": "p_flow"}, {"picture": "water", "file": "p_water"}]}]}},
            "pictures": {"p_flow": {}, "p_water": {}}}"#).expect("the made-up manifest");
        let part: PartFx = serde_json::from_str(r#"{"first": 0, "last": 1, "particles": [{"file": "a/wave.ptcl", "start": 0, "end": 1}]}"#).expect("its part");
        let own = fx.own_pictures(&part);
        assert!(own.len() == 1 && own[0].ends_with("p_water"), "{own:?}");
    }

    /// reports/game-memory-140.md 4: a battle asks for the files of the moves of those who stand in it, not of every dressed move.
    #[test]
    fn a_battle_asks_only_for_the_files_of_its_moves() {
        let ember = dress(&a_row(), &manifest(52, true)).expect("dressed");
        let mut other = ember.clone();
        for p in &mut other.parts {
            if let Piece::Emitter(e) = p {
                e.picture = format!("{PICTURE_PREFIX}p_other");
            }
        }
        other.models.clear();
        let rows: HashMap<String, Row> = [("MOVE_EMBER".to_string(), ember), ("MOVE_OTHER".to_string(), other)].into();
        let (pictures, models) = needed_of(&rows, ["MOVE_OTHER", "MOVE_NOT_DRESSED"]);
        assert_eq!(pictures.into_iter().collect::<Vec<_>>(), ["p_other"]);
        assert!(models.is_empty(), "the model of a move nobody has is not asked for");
        assert_eq!(needed_of(&rows, ["MOVE_EMBER", "MOVE_OTHER"]), needed(&rows));
    }

    #[test]
    fn without_a_manifest_or_a_timeline_nothing_changes() {
        assert!(dress(&a_row(), &Effects::default()).is_none());
        let mut other = a_row();
        other.num = 999;
        assert!(dress(&other, &manifest(52, true)).is_none());
        // FireRed alone: no rows installed means the file's rows are the ones played, the same ones.
        assert_eq!(looks().playing().count(), looks().moves.len());
    }

    #[test]
    fn emitters_wear_the_pictures_the_moves_own_timeline_uses_in_the_order_it_starts_them() {
        let d = dress(&a_row(), &manifest(52, false)).unwrap();
        let pics: Vec<&str> = d.parts.iter().filter_map(|p| if let Piece::Emitter(e) = p { Some(e.picture.as_str()) } else { None }).collect();
        assert!(!pics.is_empty());
        assert!(pics.iter().all(|p| p.starts_with("lg:")), "{pics:?}");
        // The travel file starts first (frame 10): its picture is the first worn.
        assert_eq!(pics[0], "lg:p_flare");
        if pics.len() > 1 {
            assert_eq!(pics[1], "lg:p_spark");
        }
    }

    /// The library's solid pieces have no picture of Let's Go's: beside Let's Go's own they stand as flat solid columns and balls.
    #[test]
    fn a_move_with_let_s_go_s_own_pictures_has_none_of_the_library_s_solid_pieces() {
        let mut r = looks().row("MOVE_THUNDER_WAVE").unwrap().clone();
        r.num = 52;
        let solid = |r: &Row| r.parts.iter().filter(|p| matches!(p, Piece::Mesh(m) if matches!(m.shape, Shape::Streak | Shape::Cylinder | Shape::Sphere | Shape::Cone))).count();
        assert!(solid(&r) > 0, "the library's look has some");
        let d = dress(&r, &manifest(52, false)).unwrap();
        assert_eq!(solid(&d), 0);
        assert_eq!(d.parts.len(), r.parts.len() - solid(&r), "everything else stays");
    }

    #[test]
    fn a_stat_arrow_keeps_its_own_picture() {
        let mut r = a_row();
        if let Some(Piece::Emitter(e)) = r.parts.iter_mut().find(|p| matches!(p, Piece::Emitter(_))) {
            e.picture = "arrow_up".into();
        }
        let d = dress(&r, &manifest(52, false)).unwrap();
        assert!(d.parts.iter().any(|p| matches!(p, Piece::Emitter(e) if e.picture == "arrow_up")));
    }

    #[test]
    fn the_hit_stays_and_parts_keep_their_side_of_it() {
        let r = a_row();
        let hit = r.hit as f32 / r.length as f32;
        let d = dress(&r, &manifest(52, true)).unwrap();
        assert_eq!((d.hit, d.length), (r.hit, r.length));
        for (a, b) in r.parts.iter().zip(&d.parts) {
            let (mut b, a0, b0) = (b.clone(), t0_of(a), t0_of(b));
            assert_eq!(a0 < hit - 1e-4, b0 < hit - 1e-4, "a part before the hit stays before it, one after stays after ({a0} to {b0}, hit {hit})");
            let (t0, t1, top) = window(&mut b);
            assert!(*t0 >= 0. && *t1 <= top + 1e-4 && *t1 - *t0 >= 0.03, "{t0} {t1}");
        }
        assert_eq!(d.parts.len(), r.parts.len());
    }

    #[test]
    fn a_whole_model_is_drawn_where_the_timeline_shows_it_and_an_unfinished_one_is_not() {
        let d = dress(&a_row(), &manifest(52, true)).unwrap();
        assert_eq!(d.models.len(), 1);
        let m = &d.models[0];
        assert_eq!(m.file, "letsgo_effects/models/club.glb");
        assert!((m.from, m.on) == (Place::End, Side::Target), "it shows after the hit, on the target");
        assert!(m.t0 >= d.hit as f32 / d.length as f32 - 1e-4 && m.t1 > m.t0 && m.t1 <= 1.);
        assert!(dress(&a_row(), &manifest(52, false)).unwrap().models.is_empty());
        assert!(d.parts.len() + d.models.len() <= MOST_PIECES);
    }

    #[test]
    fn a_camera_the_timeline_names_is_a_cut_of_the_look() {
        let d = dress(&a_row(), &manifest(52, false)).unwrap();
        assert_eq!(d.cuts.len(), 1);
        assert!(d.cuts[0] > 0.04 && d.cuts[0] < d.hit as f32 / d.length as f32, "frame 20 of 100 is before the hit at frame 40: {:?}", d.cuts);
        assert!(a_row().cuts.is_empty());
    }

    #[test]
    fn what_the_game_must_load_is_what_the_dressed_rows_ask_for() {
        let fx = manifest(52, true);
        let rows: HashMap<String, Row> = [("MOVE_EMBER".to_string(), dress(&a_row(), &fx).unwrap())].into();
        let (pictures, models) = needed(&rows);
        assert!(pictures.contains("p_flare"));
        assert_eq!(models.into_iter().collect::<Vec<_>>(), ["letsgo_effects/models/club.glb"]);
    }

    /// BUG-740ff713: a sheet of cells (FLAMETHROWER's fire strip, eight flames side by side) is worn one cell at a time: its worn name
    /// carries its cells and the emitter's frames are its cells, never the whole sheet on one square; a single picture is worn whole.
    #[test]
    fn a_sheet_is_worn_one_cell_at_a_time_and_a_single_picture_whole() {
        let mut fx = manifest(52, false);
        // An older import's guess ("likely") is not a sheet: the picture is worn as it was.
        let travel = &mut fx.particles.get_mut("a/travel.ptcl").unwrap().emitters[0].slots[0];
        (travel.across, travel.down, travel.layout) = (Some(2), Some(2), Some("likely".into()));
        let d = dress(&a_row(), &fx).unwrap();
        assert!(d.parts.iter().any(|p| matches!(p, Piece::Emitter(e) if e.picture == "lg:p_flare" && e.frames == 1)));
        let travel = &mut fx.particles.get_mut("a/travel.ptcl").unwrap().emitters[0].slots[0];
        (travel.across, travel.down, travel.layout) = (Some(8), Some(1), Some("read".into()));
        let charge = &mut fx.particles.get_mut("a/charge.ptcl").unwrap().emitters[0].slots[0];
        (charge.across, charge.down, charge.layout) = (Some(1), Some(1), Some("read".into()));
        let d = dress(&a_row(), &fx).unwrap();
        let worn: Vec<(&str, u32)> = d.parts.iter().filter_map(|p| if let Piece::Emitter(e) = p { Some((e.picture.as_str(), e.frames)) } else { None }).collect();
        assert_eq!(worn[0], ("lg:p_flare@8x1", 8), "{worn:?}");
        if worn.len() > 1 {
            assert_eq!(worn[1], ("lg:p_spark", 1), "{worn:?}");
        }
        assert_eq!(sheet("p_flare@8x1"), ("p_flare", (8, 1)));
        assert_eq!(sheet("p_smoke@8x2"), ("p_smoke", (8, 2)));
        assert_eq!(sheet("p_spark"), ("p_spark", (1, 1)));
        assert_eq!(sheet("p_odd@0x2"), ("p_odd@0x2", (1, 1)), "no cell count of 0 is read");
        // The game loads the sheet from its stem's file.
        let rows: HashMap<String, Row> = [("MOVE_EMBER".to_string(), d)].into();
        let (pictures, _) = needed(&rows);
        assert!(pictures.contains("p_flare@8x1") && pictures.iter().all(|p| !sheet(p).0.contains(SHEET_MARK)), "{pictures:?}");
    }

    #[test]
    fn a_type_with_no_picture_of_the_moves_own_takes_its_type_s() {
        let mut fx = manifest(52, false);
        fx.particles.get_mut("a/travel.ptcl").unwrap().emitters[0].slots[0].file = None;
        fx.particles.get_mut("a/charge.ptcl").unwrap().emitters[0].slots[0].file = None;
        let mut r = a_row();
        r.kind = "FIRE".into();
        // Neither the move's own particle files nor (spark, which is only a slot of those) has a picture made: nothing is worn.
        let d = dress(&r, &fx).unwrap();
        assert!(d.parts.iter().all(|p| !matches!(p, Piece::Emitter(e) if e.picture.starts_with("lg:"))));
    }
}
