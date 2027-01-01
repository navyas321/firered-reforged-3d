//! Let's Go's environment effects in the made world (torches, mists, drips, a fountain's jet): a zone file names where they stand
//! (`effects`, FORM.md) and `effects.json` holds each one's emitters, in the made moves' own form, so the moves' particle player
//! plays them: going on for as long as the zone is drawn.

use crate::made_move::{Anchor, Made, Sprite, Stood, Water};
use crate::Cell;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

/// Frames a second of Let's Go's particle numbers, as its moves' are played.
const RATE: f32 = 60.;

/// Which of an effect's emitters are drawn: all, those whose particles never die, or those whose do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Part {
    #[default]
    All,
    Standing,
    Flowing,
}

/// One effect of a zone: which, where on the ground of the drawn place, its turn about y (radians) and its size.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub name: String,
    pub at: [f32; 3],
    pub turn: f32,
    pub scale: [f32; 3],
    pub part: Part,
    /// Seconds a zone's own effect is ahead of the world's clock: its copies would else throw the same particles at the same moment.
    pub later: f32,
    /// A Diamond fall's own water, which its cards are held to (the row's `water`).
    pub water: Option<Water>,
    /// World cells a second this placement moves along: what it has thrown stays where it was born (the SEAGALLOP's wake). Zero: it
    /// stands, or what it threw goes with it.
    pub going: [f32; 3],
}

/// The effects `zones/<zone>.json` places, the zone lying `offset` cells from the one that is drawn. One that carries a condition mark
/// is left out: what sets it is not read.
pub fn placed(folder: &Path, zone: &str, offset: Cell) -> Vec<Placed> {
    // (parsed once and kept: the ahead work has read it, so the frame of a crossing does not)
    let Ok(zone) = crate::world_zone::kept_json(&folder.join("zones").join(format!("{zone}.json"))) else { return Vec::new() };
    let three = |v: &Value| serde_json::from_value::<[f32; 3]>(v.clone()).ok();
    zone["effects"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e.get("when").is_none())
        .filter_map(|e| {
            let at = three(&e["at"])?;
            Some(Placed {
                name: e["name"].as_str()?.to_owned(),
                at: crate::world_zone::placed([at[0] + offset.0 as f32, at[1], at[2] + offset.1 as f32]),
                turn: (e["turn"].as_f64().unwrap_or(0.) as f32).to_radians(),
                scale: three(&e["scale"]).unwrap_or([1.; 3]),
                part: Part::All,
                // (by its place in its own zone, so that nothing jumps when another zone becomes the drawn one)
                later: (at[0] * 7.31 + at[1] * 1.7 + at[2] * 3.17).rem_euclid(8.),
                water: water_of(&e["water"], offset),
                going: [0.; 3],
            })
        })
        .collect()
}

/// The cells of `zones/<zone>.json` where a rock stands (`rocks`), where the zone is drawn.
pub fn rocks(folder: &Path, zone: &str, offset: Cell) -> Vec<Cell> {
    let Ok(zone) = crate::world_zone::kept_json(&folder.join("zones").join(format!("{zone}.json"))) else { return Vec::new() };
    zone["rocks"].as_array().into_iter().flatten().filter_map(|c| serde_json::from_value::<Cell>(c.clone()).ok()).map(|c| c.offset(offset)).collect()
}

/// A row's `water` (made_effects.py) where its zone is drawn; none where it says none.
fn water_of(water: &Value, offset: Cell) -> Option<Water> {
    let list = |key: &str| water[key].as_array()?.iter().map(|v| v.as_f64().map(|v| v as f32)).collect::<Option<Vec<_>>>();
    let (&[f0, f1], &[p0, p1], &[north, foot, south]) = (list("fall")?.as_slice(), list("pool")?.as_slice(), list("z")?.as_slice()) else { return None };
    let x = |v: f32| crate::world_zone::placed([v + offset.0 as f32, 0., 0.])[0];
    let z = |v: f32| crate::world_zone::placed([0., 0., v + offset.1 as f32])[2];
    let (level, high) = (water["level"].as_f64()? as f32, water["high"].as_f64()? as f32);
    Some([[x(f0), x(f1), x(p0), x(p1)], [z(north), z(foot), z(south), 0.], [level, high, 1., 0.]])
}

/// Each effect to draw with the seconds it is played at: a zone's own go on with the world's clock `secs`, those a scene plays start at
/// 0 with their scene, `age` seconds old (BUG-5e1a7bb5: a part that fires once had long died by the time the S.S. ANNE left).
pub fn timed<'a>(zone: impl Iterator<Item = &'a Placed>, scene: impl Iterator<Item = &'a Placed>, secs: f32, age: f32) -> impl Iterator<Item = (&'a Placed, f32)> {
    zone.map(move |p| (p, secs + p.later)).chain(scene.map(move |p| (p, age)))
}

/// `effects.json`: a player for each effect it can read, by name. Each is a move of one particle step that has no end.
pub fn parse(text: &str) -> HashMap<String, Made> {
    read(text).0
}

/// `parse`, and by name each effect of the file that would never be seen, with why.
pub fn read(text: &str) -> (HashMap<String, Made>, Vec<(String, String)>) {
    let (mut players, mut unread) = (HashMap::new(), Vec::new());
    let file = match serde_json::from_str::<Value>(text) {
        Ok(file) => file,
        Err(e) => return (players, vec![("effects.json".to_owned(), e.to_string())]),
    };
    // (Brilliant Diamond's weathers say their own count of frames a second)
    let rate = file["rate"].as_f64().unwrap_or(f64::from(RATE));
    for (name, effect) in file["effects"].as_object().into_iter().flatten() {
        let mut effect = effect.clone();
        if name == crate::ss_anne_scene::WAKE_EFFECT {
            crate::ss_anne_scene::rows_drawn(&mut effect["emitters"]);
        }
        let made = json!({"format": 1, "move": {"rate": rate, "end": 1e9, "steps": [{"at": 0, "to": 1e9, "do": "particle", "handle": 1, "file": name}]},
            "files": {name.as_str(): effect["emitters"]}});
        match Made::parse(&made.to_string()) {
            Ok(player) => {
                // (a particle that lives no frame, or has no picture, is never drawn)
                if !player.files.values().flatten().any(|e| e.life > 0. && e.picture.is_some()) {
                    unread.push((name.clone(), "no emitter has both a particle's life and a picture".to_owned()));
                }
                players.insert(name.clone(), player);
            }
            Err(e) => unread.push((name.clone(), e)),
        }
    }
    (players, unread)
}

/// A way turned about y as the zone's pieces are.
fn turned([x, y, z]: [f32; 3], turn: f32) -> [f32; 3] {
    let (s, c) = turn.sin_cos();
    [x * c + z * s, y, z * c - x * s]
}

/// The particles of one placed effect `secs` after it was first drawn.
pub fn sprites(made: &Made, secs: f32, place: &Placed) -> Vec<Sprite> {
    let stand = |p: [f32; 3]| {
        let way = turned(std::array::from_fn(|a| p[a] * place.scale[a]), place.turn);
        std::array::from_fn(|a| place.at[a] + way[a])
    };
    // (its own speed in its own place's metres a frame, as `stand` turns it back)
    let way = turned(place.going, -place.turn);
    let left = Stood::default().left(std::array::from_fn(|a| way[a] / place.scale[a] / made.rate));
    let mut out = made.sprites_stood(secs * made.rate, &left, |_, _| Anchor { pos: [0.; 3], yaw: 0. });
    out.retain(|s| match place.part {
        Part::All => true,
        part => made.files[&s.file][s.emitter].endless == (part == Part::Standing),
    });
    for s in &mut out {
        s.pos = stand(s.pos);
        // A mesh is a shape in the world: it takes the row's three scales. A card faces the eye and takes one.
        if made.files[&s.file][s.emitter].mesh.is_some() {
            (s.size, s.deep) = ([s.size[0] * place.scale[0], s.size[1] * place.scale[1]], s.deep * place.scale[2]);
        } else {
            s.size = s.size.map(|v| v * place.scale[0]);
            s.water = place.water;      // the foam and the mist; the sheet and the lip are shapes of their own
        }
        s.turn += place.turn;
        s.along = s.along.map(|way| turned(way, place.turn));
        s.turn3 = s.turn3.map(|[x, y, z]| [x, y + place.turn, z]);
        s.strip.iter_mut().for_each(|(at, _)| *at = stand(*at));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The crossing's frame reads no zone file the ahead work has read: a file unchanged by its length and time is taken from what is kept.
    #[test]
    fn a_zone_file_read_once_is_not_read_again_while_it_stays() {
        let dir = crate::TestPath::new(format!("effects-kept-{}", crate::test_run_id()));
        std::fs::create_dir_all(dir.join("zones")).unwrap();
        let file = dir.join("zones").join("a.json");
        let says = |name: &str| format!(r#"{{"effects":[{{"name":"{name}","at":[0,0,0]}}]}}"#);
        std::fs::write(&file, says("aa")).unwrap();
        let when = std::fs::metadata(&file).unwrap().modified().unwrap();
        assert_eq!(placed(&dir, "a", Cell::default())[0].name, "aa");
        std::fs::write(&file, says("bb")).unwrap();
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(when).unwrap();
        assert_eq!(placed(&dir, "a", Cell::default())[0].name, "aa");
    }

    /// A zone's rock cells are read where the zone is drawn.
    #[test]
    fn a_zone_s_rock_cells_are_read_where_the_zone_is_drawn() {
        let dir = crate::TestPath::new(format!("effects-rocks-{}", crate::test_run_id()));
        std::fs::create_dir_all(dir.join("zones")).unwrap();
        std::fs::write(dir.join("zones/a.json"), r#"{"rocks":[[15,20],[18,21]]}"#).unwrap();
        std::fs::write(dir.join("zones/b.json"), r#"{}"#).unwrap();
        assert_eq!(rocks(&dir, "a", Cell(0, 0)), [Cell(15, 20), Cell(18, 21)]);
        assert_eq!(rocks(&dir, "a", Cell(10, -5)), [Cell(25, 15), Cell(28, 16)]);
        assert!(rocks(&dir, "b", Cell(0, 0)).is_empty() && rocks(&dir, "none", Cell(0, 0)).is_empty());
    }

    fn folder(zone: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("world-effects-{}-{zone}", std::process::id()));
        std::fs::create_dir_all(dir.join("zones")).expect("folder");
        std::fs::write(
            dir.join("zones/made.json"),
            r#"{"effects":[{"name":"a","file":"made.ptcl","at":[2,1,3],"turn":90,"scale":[2,2,2]},{"name":"b","file":"made.ptcl","at":[0,0,0],"turn":0,"scale":[1,1,1],"when":"00000000000000ff"}]}"#,
        )
        .expect("file");
        dir
    }

    /// BUG-5e1a7c7d: the crossing draws her water's flowing rows alone; her own scene keeps the two sheets along her hull.
    #[test]
    fn the_crossings_wake_draws_none_of_her_standing_sheets() {
        let row = |name: &str, endless: bool| {
            format!(r#"{{"name":"{name}","delay":0,"duration":{},"count":1,"every":30,"life":100,"size":[100,100,100],"endless":{endless},"picture":{{"file":"pictures/p.png","across":1,"down":1,"frames":1}}}}"#, if endless { 1 } else { 600 })
        };
        let made = parse(&format!(r#"{{"effects":{{"{}":{{"emitters":[{},{},{},{}]}}}}}}"#, crate::ss_anne_scene::WAKE_EFFECT, row("water_back", false), row("teri_R", true), row("teri_L", true), row("teri_Back", true)));
        let ship = [-4000., 0., 4000.];
        let drawn = |p: &Placed, secs: f32| sprites(&made[&p.name], secs, p).into_iter().map(|s| made[&p.name].files[&s.file][s.emitter].endless).collect::<Vec<_>>();
        for secs in [0., 1., 2.] {
            let crossing: Vec<bool> = crate::seagallop::wake(ship, 0., 0.).iter().flat_map(|p| drawn(p, secs)).collect();
            assert!(!crossing.is_empty() && crossing.iter().all(|stands| !stands), "at {secs}: {crossing:?}");
        }
    }

    /// The mask her sheets' program multiplies in (BUG-5e1a7bb5): born half round, a card lays its half turned third picture as it is
    /// stored, so its first row, nothing, is at the card's upper edge.
    #[test]
    fn a_card_born_half_round_lays_its_half_turned_third_picture_with_nothing_at_its_upper_edge() {
        let one = r#"{"file":"pictures/p.png","across":1,"down":1,"frames":1,"second":{"file":"pictures/q.png","across":1,"down":1,"frames":1},"third":{"file":"pictures/m.png","across":1,"down":1,"frames":1}}"#;
        let row = format!(
            r#"{{"name":"teri_Back","delay":0,"duration":1,"count":1,"every":30,"life":100,"size":[880,500,200],"draw":"own","rotation":3.1416,"path":[[0,2120,-60,0]],"tilt":[0.6632,1.5708,0],"plane":[0.6632,1.5708,0],"endless":true,"places":[{{"slide":[0.01,0]}},{{"slide":[0,0.01]}},{{"turn":[0,3.1416,0]}}],"picture":{one}}}"#
        );
        let made = parse(&format!(r#"{{"effects":{{"a":{{"emitters":[{row}]}}}}}}"#));
        let place = Placed { name: "a".into(), at: [0.; 3], turn: 0., scale: [1.; 3], part: Part::All, later: 0., water: None, going: [0.; 3] };
        let card = sprites(&made["a"], 0.1, &place).remove(0);
        let (_, turns) = card.apart.expect("the mask");
        assert!((turns[2] - 3.1416).abs() < 1e-3, "{turns:?}");
        // (z, then x, then y, as above; the picture's v = 0 is at the card's +y)
        let [ax, ay, az] = card.turn3.unwrap_or([0., 0., card.turn]);
        let (s, c) = az.sin_cos();
        let [x, y] = [-card.size[1] / 2. * s, card.size[1] / 2. * c];
        let (s, c) = ax.sin_cos();
        let [y, z] = [y * c, y * s];
        let (s, c) = ay.sin_cos();
        let corner = [x * c + z * s, y, z * c - x * s];
        assert!(corner[1] < 0., "the corner where the picture's first row lies is below the card's middle: {corner:?}");
    }

    /// The leaving ship's three sheets as the maker writes them: each card stands in its emitter's plane, whose turn is said by
    /// `plane` alone (BUG-5e1a7bb5; said again as its own turn at birth it was laid twice and the stern's stood upright).
    #[test]
    fn a_card_in_its_emitters_plane_stands_turned_once_and_low() {
        let row = |name: &str, size: &str, at: &str, plane: &str| {
            format!(
                r#"{{"name":"{name}","delay":0,"duration":1,"count":1,"every":30,"life":100,"size":{size},"draw":"own","rotation":3.1416,"path":[[0,{at}]],"tilt":{plane},"plane":{plane},"endless":true,"picture":{{"file":"pictures/p.png","across":1,"down":1,"frames":1}}}}"#
            )
        };
        let made = parse(&format!(
            r#"{{"effects":{{"a":{{"emitters":[{},{},{}]}}}}}}"#,
            row("teri_R", "[2100,500,200]", "1050,-60,-380", "[-0.6109,0,0]"),
            row("teri_L", "[2100,500,200]", "1050,-60,380", "[0.6109,0,0]"),
            row("teri_Back", "[880,500,200]", "2120,-60,0", "[0.6632,1.5708,0]"),
        ));
        let place = Placed { name: "a".into(), at: [0.; 3], turn: 0., scale: [1.; 3], part: Part::All, later: 0., water: None, going: [0.; 3] };
        let out = sprites(&made["a"], 0.1, &place);
        assert_eq!(out.len(), 3);
        for card in &out {
            // (the order the player turns a card in: z, then x, then y)
            let turned = |[x, y, z]: [f32; 3]| {
                let [ax, ay, az] = card.turn3.unwrap_or([0., 0., card.turn]);
                let (s, c) = az.sin_cos();
                let [x, y] = [x * c - y * s, x * s + y * c];
                let (s, c) = ax.sin_cos();
                let [y, z] = [y * c - z * s, y * s + z * c];
                let (s, c) = ay.sin_cos();
                [x * c + z * s, y, z * c - x * s]
            };
            let [wide, high] = card.size;
            for [u, v] in [[1., 1.], [1., -1.], [-1., 1.], [-1., -1.]] {
                let corner = turned([u * wide / 2., v * high / 2., 0.]);
                assert!(corner[1] <= 2.06, "no corner stands higher than the file's lean lets it: {corner:?} of emitter {}", card.emitter);
            }
            if card.emitter == 2 {
                let long = turned([1., 0., 0.]);
                assert!(long[1].abs() < 0.01 && long[2].abs() > 0.99, "the stern's sheet lies level across her: {long:?}");
            }
        }
    }

    /// BUG-5e1a7bb5: a scene's placement that begins later than its scene is not drawn before then.
    #[test]
    fn a_scene_s_placement_begins_as_much_later_as_it_says() {
        let made = parse(r#"{"effects":{"a":{"emitters":[{"delay":0,"duration":600,"every":5,"count":1,"life":100,"size":[50,50,50],"picture":{"file":"pictures/p.png","across":1,"down":1,"frames":1}}]}}}"#);
        let water = Placed { name: "a".into(), at: [0.; 3], turn: 0., scale: [1.; 3], part: Part::All, later: -50. / 60., water: None, going: [0.; 3] };
        let drawn = |age: f32| timed(std::iter::empty(), std::iter::once(&water), 9., age).map(|(p, secs)| sprites(&made["a"], secs, p).len()).sum::<usize>();
        assert_eq!(drawn(0.8), 0);
        assert!(drawn(1.5) > 0);
    }

    fn torch() -> HashMap<String, Made> {
        parse(
            r#"{"effects":{"a":{"emitters":[{"delay":0,"duration":10,"every":10,"count":1,"life":10,"loop":true,"size":[50,50,50],"radius":[0,0,0],
                "position_random":0,"speed":0,"push":0,"direction":[0,1,0],"follows":true,
                "picture":{"file":"pictures/p.png","across":1,"down":1,"frames":1}}]}},"pictures":{},"not_made":[]}"#,
        )
    }

    /// Icefall Cave's fall: its foot is one effect in each cell of the row, and the four threw the same drops at the same moment,
    /// four like marks in a row on the foam. Let's Go's copies each throw their own.
    #[test]
    fn two_copies_of_one_effect_throw_their_own_particles() {
        let dir = folder("copies");
        std::fs::write(dir.join("zones/two.json"), r#"{"effects":[{"name":"a","at":[0,0,0]},{"name":"a","at":[1,0,0]}]}"#).expect("file");
        let made = parse(
            r#"{"effects":{"a":{"emitters":[{"delay":0,"duration":10,"every":10,"count":1,"life":10,"loop":true,"size":[50,50,50],"position_random":1,
                "picture":{"file":"pictures/p.png","across":1,"down":1,"frames":1}}]}}}"#,
        );
        let drawn = |offset: Cell| {
            let two = placed(&dir, "two", offset);
            timed(two.iter(), [].into_iter(), 60., 0.)
                .map(|(p, secs)| {
                    let at = sprites(&made["a"], secs, p)[0].pos;
                    std::array::from_fn::<i32, 3, _>(|i| ((at[i] - p.at[i]) * 1000.).round() as i32)
                })
                .collect::<Vec<_>>()
        };
        let here = drawn(Cell(0, 0));
        assert_ne!(here[0], here[1], "like drops side by side");
        assert_eq!(drawn(Cell(7, 3)), here, "the same drops when the zone beside is the one drawn: nothing jumps at a crossing");
        std::fs::remove_dir_all(&dir).expect("gone");
    }

    #[test]
    fn a_fall_s_row_hands_its_water_to_its_cards() {
        let row = |water: Value| json!({ "name": "fall", "file": "bd", "at": [7.0, 0.15, 3.5], "water": water });
        let water = json!({ "fall": [6, 8], "pool": [5, 8], "z": [4.0, 5, 7], "level": 0.0, "high": 1.0 });
        let dir = std::env::temp_dir().join(format!("world-effects-{}-water", std::process::id()));
        std::fs::create_dir_all(dir.join("zones")).unwrap();
        std::fs::write(dir.join("zones").join("w.json"), json!({ "effects": [row(water), row(Value::Null)] }).to_string()).unwrap();
        let found = placed(&dir, "w", Cell(10, 20));
        let at = |x: f32, z: f32| crate::world_zone::placed([x + 10., 0., z + 20.]);
        let (x0, x1, p0, p1) = (at(6., 0.)[0], at(8., 0.)[0], at(5., 0.)[0], at(8., 0.)[0]);
        let (north, foot, south) = (at(0., 4.)[2], at(0., 5.)[2], at(0., 7.)[2]);
        assert_eq!(found[0].water, Some([[x0, x1, p0, p1], [north, foot, south, 0.], [0., 1., 1., 0.]]));
        assert_eq!(found[1].water, None);
        let made = parse(&json!({ "effects": { "fall": { "emitters": [{ "delay": 0, "duration": 10, "every": 10, "count": 1, "life": 60, "loop": true, "size": [50, 50, 50], "radius": [0, 0, 0], "position_random": 0, "speed": 0, "push": 0, "direction": [0, 1, 0], "follows": true,
            "picture": { "file": "p.png", "across": 1, "down": 1, "frames": 1 } }] } } }).to_string());
        let held: Vec<_> = sprites(&made["fall"], 1., &found[0]).iter().map(|s| s.water).collect();
        assert!(!held.is_empty() && held.iter().all(|w| *w == found[0].water));
        assert!(sprites(&made["fall"], 1., &found[1]).iter().all(|s| s.water.is_none()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_zone_places_its_effects_where_its_file_says_and_leaves_out_the_conditional_ones() {
        let dir = folder("places");
        let found = placed(&dir, "made", Cell(10, 20));
        std::fs::remove_dir_all(&dir).expect("gone");
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].name.as_str(), found[0].at, found[0].scale), ("a", crate::world_zone::placed([12., 1., 23.]), [2.; 3]));
        assert!((found[0].turn - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert!(placed(&dir, "none", Cell(0, 0)).is_empty());
    }

    #[test]
    fn an_effect_goes_on_and_stands_where_it_was_placed_at_its_size() {
        let made = torch();
        let place = Placed { name: "a".into(), at: [5., 2., 7.], turn: 0., scale: [2.; 3], part: Part::All, later: 0., water: None, going: [0.; 3] };
        // An hour on it still burns: one particle every ten frames that lives ten.
        for secs in [0.05, 1., 3600.] {
            let out = sprites(&made["a"], secs, &place);
            assert_eq!(out.len(), 1, "at {secs}");
            assert_eq!(out[0].pos, [5., 2., 7.]);
            assert!((out[0].size[0] - 1.).abs() < 1e-4, "50 centimetres at twice the size");
        }
    }

    /// The S.S. ANNE's side water fires once and lives under two seconds: at her leaving it is drawn, however long the world has run.
    #[test]
    fn a_scenes_effect_that_fires_once_is_drawn_at_the_start_of_its_scene() {
        let made = parse(
            r#"{"effects":{"a":{"emitters":[{"delay":0,"duration":10,"every":1000,"count":1,"life":100,"size":[1,1,1],"radius":[0,0,0],
                "picture":{"file":"pictures/p.png","across":1,"down":1,"frames":1}}]}}}"#,
        );
        let place = Placed { name: "a".into(), at: [0.; 3], turn: 0., scale: [1.; 3], part: Part::All, later: 0., water: None, going: [0.; 3] };
        let drawn = |zone: bool| {
            let (mine, scene) = if zone { (Some(&place), None) } else { (None, Some(&place)) };
            timed(mine.into_iter(), scene.into_iter(), 600., 0.05).map(|(p, secs)| sprites(&made["a"], secs, p).len()).sum::<usize>()
        };
        assert_eq!(drawn(false), 1, "at the start of its scene");
        assert_eq!(drawn(true), 0, "a zone's own goes on with the world's clock, where it has long died");
    }

    /// An effect drawn by part: what stands (a particle that never dies) and what flows apart, and the whole with both.
    #[test]
    fn a_scene_draws_an_effects_standing_parts_and_its_flowing_parts_apart() {
        let made = parse(
            r#"{"effects":{"a":{"emitters":[
                {"count":1,"duration":1,"every":30,"life":100,"size":[1,1,1],"endless":true,"picture":{"file":"pictures/p.png","across":1,"down":1,"frames":1}},
                {"count":1,"duration":1,"every":30,"life":100,"size":[1,1,1],"picture":{"file":"pictures/p.png","across":1,"down":1,"frames":1}}]}}}"#,
        );
        let drawn = |part: Part| {
            let place = Placed { name: "a".into(), at: [0.; 3], turn: 0., scale: [1.; 3], part, later: 0., water: None, going: [0.; 3] };
            sprites(&made["a"], 0.05, &place).iter().map(|s| s.emitter).collect::<Vec<_>>()
        };
        assert_eq!((drawn(Part::Standing), drawn(Part::Flowing), drawn(Part::All)), (vec![0], vec![1], vec![0, 1]));
    }

    /// Brilliant Diamond counts its frames thirty a second and says so in its file; a file that says nothing is Let's Go's sixty.
    #[test]
    fn a_standing_effect_plays_at_its_files_rate() {
        let made = parse(r#"{"rate":30,"effects":{"a":{"emitters":[{"count":1,"every":1000,"duration":1,"life":60,"size":[1,1,1]}]}}}"#);
        let place = Placed { name: "a".into(), at: [0.; 3], turn: 0., scale: [1.; 3], part: Part::All, later: 0., water: None, going: [0.; 3] };
        assert_eq!(sprites(&made["a"], 1.5, &place).len(), 1, "half way through its two seconds");
        assert!(sprites(&made["a"], 2.1, &place).is_empty(), "and gone after them");
    }

    #[test]
    fn a_mesh_takes_the_rows_three_scales_and_a_card_its_first() {
        let (made, _) = read(
            r#"{"effects":{"a":{"emitters":[
                {"set":"a","name":"column","delay":0,"duration":10,"every":10,"count":1,"life":10,"loop":true,"size":[50,52,50],"radius":[0,0,0],
                 "colour":[[0,1,1,1]],"alpha":[[0,1]],"picture":{"file":"pictures/p.png","across":1,"down":1,"frames":1},
                 "mesh":{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}},
                {"set":"a","name":"card","delay":0,"duration":10,"every":10,"count":1,"life":10,"loop":true,"size":[50,52,50],"radius":[0,0,0],
                 "colour":[[0,1,1,1]],"alpha":[[0,1]],"picture":{"file":"pictures/p.png","across":1,"down":1,"frames":1}}]}},"not_made":[]}"#,
        );
        let place = Placed { name: "a".into(), at: [0.; 3], turn: 0., scale: [0.8, 1., 0.8], part: Part::All, later: 0., water: None, going: [0.; 3] };
        let out = sprites(&made["a"], 0.05, &place);
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        let mesh = out.iter().find(|s| s.emitter == 0).expect("the column");
        assert!(close(mesh.size[0], 0.4) && close(mesh.size[1], 0.52) && close(mesh.deep, 0.4), "{:?} {}", mesh.size, mesh.deep);
        let card = out.iter().find(|s| s.emitter == 1).expect("the card");
        assert!(close(card.size[0], 0.4) && close(card.size[1], 0.416), "{:?}", card.size);
    }

    /// The fountain's froth with its own numbers: at its own place, the top of the water column, it rises over the rim.
    #[test]
    fn the_froth_at_its_own_place_stands_high_over_the_basin() {
        let (made, _) = read(
            r#"{"effects":{"a":{"emitters":[{"set":"a","name":"froth","delay":0,"duration":1,"every":1,"count":2,"life":46,"loop":true,"size":[80,65,80],"radius":[11,0,11],"shape":"disc",
                "speed":1,"push":5,"direction":[0,1,0],"fall":[0,-0.3,0],"path":[[0,0,121,0]],
                "grow":[[0,0.38,0.38,0.38],[0.3,1.2,1.2,1.2],[1,1.78,1.78,1.78]],"colour":[[0,1,1,1]],"alpha":[[0,1]],
                "picture":{"file":"pictures/p.png","across":1,"down":1,"frames":1}}]}},"not_made":[]}"#,
        );
        let place = Placed { name: "a".into(), at: [0., 0.25, 0.], turn: 0., scale: [0.8, 1., 0.8], part: Part::All, later: 0., water: None, going: [0.; 3] };
        let top = (0..120).flat_map(|f| sprites(&made["a"], f as f32 / 30., &place)).map(|s| s.pos[1] + s.size[1] / 2.).fold(0., f32::max);
        assert!((2.0..=2.3).contains(&top), "{top}");
    }

    /// An effect dropped is named: one whose form does not read, one with nothing that could be drawn (the maker once wrote pictures
    /// alone, with no particle's life, and every torch was silently missing), and a file that does not read at all.
    #[test]
    fn an_effect_that_would_never_be_seen_is_named() {
        let (made, unread) = read(
            r#"{"effects":{
                "seen":{"emitters":[{"set":"a","name":"n","delay":0,"duration":4,"every":4,"count":1,"life":30,"loop":true,"unread":["starting half turn"],
                    "picture":{"file":"pictures/p.png","across":1,"down":1,"frames":1}}]},
                "pictures_alone":{"emitters":[{"set":"a","name":"n","slots":[{"picture":"p","file":"p"}]}]},
                "bad":{"emitters":[{"life":"long"}]}},"not_made":[]}"#,
        );
        assert!(made.contains_key("seen"));
        let mut names: Vec<&str> = unread.iter().map(|(name, why)| { assert!(!why.is_empty()); name.as_str() }).collect();
        names.sort();
        assert_eq!(names, ["bad", "pictures_alone"]);
        assert_eq!(read("{").1.first().map(|u| u.0.as_str()), Some("effects.json"));
    }

    /// The made world's own file, where `FR3D_WORLD_ZONES` names a made world: every effect a zone places is in it and can be seen.
    #[test]
    fn every_effect_the_made_world_places_can_be_seen() {
        let Some(folder) = std::env::var_os("FR3D_WORLD_ZONES").map(std::path::PathBuf::from) else { return };
        let (made, unread) = read(&std::fs::read_to_string(folder.join("effects.json")).expect("effects.json"));
        assert!(unread.is_empty(), "{unread:?}");
        let mut missing: Vec<String> = std::fs::read_dir(folder.join("zones"))
            .expect("zones")
            .filter_map(|f| f.ok()?.path().file_stem()?.to_str().map(str::to_owned))
            .flat_map(|zone| placed(&folder, &zone, Cell(0, 0)))
            .map(|p| p.name)
            .filter(|name| !made.contains_key(name))
            .collect();
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "placed and not in effects.json: {missing:?}");
    }

    #[test]
    fn a_table_that_does_not_read_gives_no_effect() {
        assert!(parse("{").is_empty());
        assert!(parse(r#"{"effects":{"a":{"emitters":3}}}"#).is_empty());
    }

    /// BUG-5e1a7c7d: what a moving placement throws stays on the sea where it was born, so it opens out behind (the whole effect was
    /// carried along: closed ovals round and behind the ship). Born ten times as often, or her speed leaves them a screen apart.
    #[test]
    fn what_a_moving_placement_throws_stays_where_it_was_born() {
        let made = parse(r#"{"effects":{"a":{"emitters":[{"count":1,"duration":30,"every":30,"life":100,"size":[10,10,10],"follows":true,"loop":true,"picture":{"file":"pictures/p.png","across":1,"down":1,"frames":1}}]}}}"#);
        let still = Placed { name: "a".into(), at: [5., 0., 2.], turn: std::f32::consts::PI, scale: [0.5; 3], part: Part::Flowing, later: 0., water: None, going: [0.; 3] };
        let going = Placed { going: [6., 0., 0.], ..still.clone() };
        let at = |p: &Placed| {
            let mut x: Vec<f32> = sprites(&made["a"], 1.5, p).iter().map(|s| (s.pos[0] * 1000.).round() / 1000.).collect();
            x.sort_by(f32::total_cmp);
            x
        };
        assert!(at(&still).iter().all(|x| *x == 5.), "carried: {:?}", at(&still));
        let left = at(&going);
        assert!(left.len() >= 7 * at(&still).len(), "born more often: {} of {}", left.len(), at(&still).len());
        assert!((left.last().unwrap() - 5.).abs() < 0.2, "the youngest at the place: {left:?}");
        // (born up to 100 frames ago, at 60 a second, 6 cells a second)
        assert!(*left.first().unwrap() > -5.1 && *left.first().unwrap() <= -4., "the oldest where she was then: {left:?}");
        assert!(left.windows(2).all(|w| w[1] - w[0] < 0.7), "{left:?}");
    }
}
