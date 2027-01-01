//! The SEAGALLOP ferry (seagallop.c, data/scripts/seagallop.inc): the answers of its specials and where each sailing lands. The scripts
//! are FireRed's own (`EventScript_SetSail`: a pause, a fade to black, `special DoSeagallopFerryScene`, `waitstate`); the ferry's scene
//! is the water scrolling for 140 frames under its sound, then the screen fades out and the player is set down at the destination.
//! The ferry's picture is drawn by ferry_scene.rs.
//!
//! The destinations the game has are Vermilion City, Cinnabar Island and the harbours of the seven Sevii Islands, of Navel Rock and of
//! Birth Island. Navel Rock and Birth Island are offered by Vermilion's sailor as FireRed's own script has it: only with the ship's flag
//! (FLAG_ENABLE_SHIP_NAVEL_ROCK, FLAG_ENABLE_SHIP_BIRTH_ISLAND) and the MYSTIC TICKET or AURORA TICKET in the bag, which the game's tickets
//! (0.21.0) hand out; until then the sailor never offers them.

/// The origin and destination numbers (include/constants/seagallop.h): VAR_0x8004 and VAR_0x8006.
pub const VERMILION_CITY: u16 = 0;
pub const ONE_ISLAND: u16 = 1;
pub const TWO_ISLAND: u16 = 2;
pub const THREE_ISLAND: u16 = 3;
pub const FOUR_ISLAND: u16 = 4;
pub const FIVE_ISLAND: u16 = 5;
pub const SIX_ISLAND: u16 = 6;
pub const SEVEN_ISLAND: u16 = 7;
pub const CINNABAR_ISLAND: u16 = 8;
pub const NAVEL_ROCK: u16 = 9;
pub const BIRTH_ISLAND: u16 = 10;

/// The frames the ferry's water scrolls before the screen fades out (Task_Seagallop_1: `++task->data[1] == 140`).
pub const FERRY_FRAMES: u32 = 140;

/// The screen fades from black over this many frames as the scene opens, and to black over the same many as it ends (the palette
/// fades: BeginNormalPaletteFade 0 to 16, and WarpFadeOutScreen); the fade out is added to the 140 frames of the crossing.
pub const FADE_FRAMES: u32 = 16;
/// The scene's frames in all: the crossing's 140 and the fade out.
pub const TOTAL_FRAMES: u32 = FERRY_FRAMES + FADE_FRAMES;
/// How far the water scrolls each frame (ChangeBgX 0x600 in 8.8: 6 pixels) and the boat moves (data[0] 48 a frame, x2 = data[1] >> 4: 3 pixels).
pub const WATER_PX: i32 = 6;
pub const FERRY_PX: i32 = 3;
/// The ferry's last frame on the screen (it is destroyed at |x2| over 300 pixels) and the screen's width, in GBA pixels.
pub const FERRY_LAST_FRAME: u32 = 100;
pub const SCREEN_PX: i32 = 240;
/// A wake lives its three pictures (0x14, 0x14, 0x0f frames) and one is made every 5th frame of the ferry's.
pub const WAKE_LIFE: u32 = 55;
pub const WAKE_EVERY: u32 = 5;

/// sTravelDirectionMatrix (seagallop.c): bit `destination` of the row of `origin` is set for a sailing east.
const TRAVEL_EAST: [u16; 11] = [0x6fe, 0x6fc, 0x6f8, 0x6f0, 0x6e0, 0x4c0, 0x400, 0x440, 0x7ff, 0x6e0, 0x000];

/// GetDirectionOfTravel: whether the boat sails east (the water scrolls to the left of the picture, the boat's bow to the right).
pub fn eastbound(origin: u16, destination: u16) -> bool {
    TRAVEL_EAST.get(usize::from(origin)).map_or(true, |row| destination < 16 && (row >> destination) & 1 == 1)
}

/// Where the ferry's middle is on the 240-pixel screen at frame `frame` of the crossing (1 is the first): it starts at the edge it comes
/// from and moves 3 pixels a frame (SpriteCB_Ferry); none before the first frame and after its last (it is destroyed).
pub fn ferry_x(east: bool, frame: u32) -> Option<i32> {
    if frame == 0 || frame > FERRY_LAST_FRAME {
        return None;
    }
    let moved = FERRY_PX * frame as i32;
    Some(if east { moved } else { SCREEN_PX - moved })
}

/// How far the water has scrolled at frame `frame`, in pixels: to the right (positive) for a boat sailing east, so the sea passes the
/// other way (ScrollBG).
pub fn water_scroll(east: bool, frame: u32) -> i32 {
    WATER_PX * frame as i32 * if east { 1 } else { -1 }
}

/// The wakes alive at frame `frame`: where each was made (the ferry's middle then) and its age in frames, oldest first. One is made on the
/// ferry's first frame and each 5th after (SpriteCB_Ferry: `data[2] % 5 == 0`), and lives 55 frames.
pub fn wakes(east: bool, frame: u32) -> Vec<(i32, u32)> {
    (1..=FERRY_LAST_FRAME).step_by(WAKE_EVERY as usize).filter(|made| *made <= frame && frame - made < WAKE_LIFE).filter_map(|made| ferry_x(east, made).map(|x| (x, frame - made))).collect()
}

/// The ship model's length is eight tiles and the ferry's four: the size the ferry is drawn at.
pub const SHIP_SCALE: f32 = 0.5;

/// The crossing's sea: its half size in cells about the middle. It is as wide as the screen and the whole of the way the sea passes.
pub const SEA_HALF: [i32; 2] = [90, 30];

/// The cells of the crossing's sea, for the harbours' own made water.
pub fn sea_cells() -> Vec<(i32, i32)> {
    let [w, d] = SEA_HALF;
    (-d..d).flat_map(|z| (-w..w).map(move |x| (x, z))).collect()
}

/// Where the sea lies along the course at frame `frame`: it passes the other way to the boat, never jumping back.
pub fn sea_slide(east: bool, frame: u32) -> f32 {
    let course = if east { 1. } else { -1. };
    -course * WATER_PX as f32 * frame as f32 / 16.
}

/// Where the eye is along the course at frame `frame`: the sea lies still and the eye and the boat go, the sea passing as
/// [`sea_slide`] says (its water reads its picture by its place in the world: a sheet that slid kept its picture still, BUG-5e1a7c7d).
pub fn eye_along(east: bool, frame: u32) -> f32 {
    -sea_slide(east, frame)
}

/// Where the boat is along the course: the eye's place and the ferry's own on the screen.
pub fn boat_along(east: bool, frame: u32) -> Option<f32> {
    ferry_x(east, frame).map(|x| (x - SCREEN_PX / 2) as f32 / 16. + eye_along(east, frame))
}

/// The water the ferry throws: Let's Go's own of the S.S. ANNE, its churned water and soft rings, at the ferry's size, turned as she is
/// (`turn`, a turn about the upright; 0 is bow west), on the sea at height `sea`. Her two standing sheets are not thrown: cards made to
/// be seen low from the quay, a white rectangle and a white line from this eye (BUG-5e1a7c7d).
pub fn wake(ship: [f32; 3], turn: f32, sea: f32) -> [crate::world_effects::Placed; 1] {
    [crate::ss_anne_scene::wake_effect(ship, turn, sea)].map(|mut p| {
        p.at = [ship[0] + (p.at[0] - ship[0]) * SHIP_SCALE, sea + (p.at[1] - sea) * SHIP_SCALE, ship[2] + (p.at[2] - ship[2]) * SHIP_SCALE];
        p.scale = [SHIP_SCALE; 3];
        // (her own speed over the still sea, the way her bow points: what she throws stays there)
        let speed = (boat_along(false, 1).unwrap_or_default() - boat_along(false, 2).unwrap_or_default()) * 60.;
        p.going = [-turn.cos() * speed, 0., turn.sin() * speed];
        p
    })
}

/// How wide the torn foam round her hull lies, cells.
pub const FOAM_WIDE: f32 = 0.33;
/// Her waterline as the model has it at the ferry's size (`thing_liner` cut at height 0): the bow's point, then the half width at
/// each x going aft to her flat stern.
const BOW: f32 = -1.705;
const WATERLINE: [[f32; 2]; 12] = [[-1.41, 0.29], [-1.11, 0.415], [-0.81, 0.515], [-0.52, 0.56], [-0.22, 0.555], [0.08, 0.56], [0.37, 0.56],
    [0.67, 0.56], [0.97, 0.56], [1.27, 0.56], [1.56, 0.555], [1.86, 0.555]];

/// The strip of foam round her hull in her own place (bow west), facing up: pairs of a point on her waterline and one
/// `FOAM_WIDE` outward, with the harbour strip's picture coordinates (0.69 a cell along; 0.85 at the hull, 0.15 outward).
pub fn hull_foam() -> (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let mut line = vec![[BOW, 0.]];
    line.extend(WATERLINE);
    line.extend(WATERLINE.iter().rev().map(|&[x, z]| [x, -z]));
    let n = line.len();
    // The outward way of the edge from point `i`.
    let edge = |i: usize| {
        let (a, b) = (line[i % n], line[(i + 1) % n]);
        let (x, z) = (b[0] - a[0], b[1] - a[1]);
        let long = x.hypot(z);
        [-z / long, x / long]
    };
    let (mut pos, mut uv, mut idx, mut along) = (Vec::new(), Vec::new(), Vec::new(), 0.);
    for k in 0..=n {
        let (p, before, after) = (line[k % n], edge(k + n - 1), edge(k));
        if k > 0 {
            along += (p[0] - line[k - 1][0]).hypot(p[1] - line[k - 1][1]);
        }
        let wide = FOAM_WIDE / (1. + before[0] * after[0] + before[1] * after[1]);
        pos.push([p[0], 0., p[1]]);
        pos.push([p[0] + (before[0] + after[0]) * wide, 0., p[1] + (before[1] + after[1]) * wide]);
        uv.push([along * 0.69, 0.85]);
        uv.push([along * 0.69, 0.15]);
    }
    for k in 0..n as u32 {
        let i = 2 * k;
        idx.extend([i, i + 3, i + 2, i, i + 1, i + 3]);
    }
    (pos, uv, idx)
}

/// How black the screen is at frame `frame` of the scene: from black as it opens, to black over the last frames.
pub fn blackness(frame: u32) -> f32 {
    let opening = 1. - frame as f32 / FADE_FRAMES as f32;
    let closing = frame.saturating_sub(FERRY_FRAMES) as f32 / FADE_FRAMES as f32;
    opening.max(closing).clamp(0., 1.)
}

/// "All aboard SEAGALLOP HI-SPEED ##": the boat's number (GetSeagallopNumber), by where it sails from and to.
pub fn number(origin: u16, destination: u16) -> u16 {
    let either = |n: u16| origin == n || destination == n;
    if either(CINNABAR_ISLAND) {
        return 1;
    }
    if either(VERMILION_CITY) {
        return 7;
    }
    if either(NAVEL_ROCK) {
        return 10;
    }
    if either(BIRTH_ISLAND) {
        return 12;
    }
    let among = |n: u16, set: &[u16]| set.contains(&n);
    if among(origin, &[ONE_ISLAND, TWO_ISLAND, THREE_ISLAND]) && among(destination, &[ONE_ISLAND, TWO_ISLAND, THREE_ISLAND]) {
        return 2;
    }
    if among(origin, &[FOUR_ISLAND, FIVE_ISLAND]) && among(destination, &[FOUR_ISLAND, FIVE_ISLAND]) {
        return 3;
    }
    if among(origin, &[SIX_ISLAND, SEVEN_ISLAND]) && among(destination, &[SIX_ISLAND, SEVEN_ISLAND]) {
        return 5;
    }
    6
}

/// The own script that sets the player down at a destination (own-scenes.json: a `warp` to sSeag's map and cell, by FireRed's own group
/// and number), none for a place the game does not have.
pub fn arrival_script(destination: u16) -> Option<&'static str> {
    match destination {
        VERMILION_CITY => Some("OwnScene_Seagallop_ToVermilion"),
        ONE_ISLAND => Some("OwnScene_Seagallop_ToOneIsland"),
        TWO_ISLAND => Some("OwnScene_Seagallop_ToTwoIsland"),
        THREE_ISLAND => Some("OwnScene_Seagallop_ToThreeIsland"),
        FOUR_ISLAND => Some("OwnScene_Seagallop_ToFourIsland"),
        FIVE_ISLAND => Some("OwnScene_Seagallop_ToFiveIsland"),
        SIX_ISLAND => Some("OwnScene_Seagallop_ToSixIsland"),
        SEVEN_ISLAND => Some("OwnScene_Seagallop_ToSevenIsland"),
        CINNABAR_ISLAND => Some("OwnScene_Seagallop_ToCinnabar"),
        NAVEL_ROCK => Some("OwnScene_Seagallop_ToNavelRock"),
        BIRTH_ISLAND => Some("OwnScene_Seagallop_ToBirthIsland"),
        _ => None,
    }
}

/// The RAINBOW PASS's destination list (script_menu.c DrawSeagallopDestinationMenu): the rows of `page` (0 or 1) for a boat that sails
/// from `origin`, the last two always OTHER and EXIT. Page 0 offers the first four of VERMILION to FOUR ISLAND but the origin, page 1
/// the islands from FIVE (or FOUR for a boat from FIVE ISLAND on) to SEVEN ISLAND. Also the window's top row (0 or 2).
pub fn destination_rows(origin: u16, page: u16) -> (Vec<String>, u8) {
    const NAMES: [&str; 8] = ["VERMILION", "ONE ISLAND", "TWO ISLAND", "THREE ISLAND", "FOUR ISLAND", "FIVE ISLAND", "SIX ISLAND", "SEVEN ISLAND"];
    let (mut destination, items, top) = if page == 1 { (if origin < FIVE_ISLAND { FIVE_ISLAND } else { FOUR_ISLAND }, 3, 2) } else { (VERMILION_CITY, 4, 0) };
    let mut rows = Vec::new();
    while rows.len() < items {
        if destination != origin {
            rows.push(NAMES[usize::from(destination)].to_string());
        }
        destination += 1;
        if destination == SEVEN_ISLAND + 1 {
            destination = VERMILION_CITY;
        }
    }
    rows.push("OTHER".into());
    rows.push("EXIT".into());
    (rows, top)
}

/// SEAGALLOP_MORE (constants/seagallop.h): the OTHER row's answer.
pub const MORE: u16 = 254;
/// SCR_MENU_CANCEL: B, and the EXIT row.
pub const CANCEL: u16 = 127;

/// GetSelectedSeagallopDestination: the place the row `result` of the menu on `page` (for a boat from `origin`) names.
pub fn selected_destination(origin: u16, page: u16, result: u16) -> u16 {
    if result == CANCEL {
        return CANCEL;
    }
    if page == 1 {
        return match result {
            3 => MORE,
            4 => CANCEL,
            0 => if origin > FOUR_ISLAND { FOUR_ISLAND } else { FIVE_ISLAND },
            1 => if origin > FIVE_ISLAND { FIVE_ISLAND } else { SIX_ISLAND },
            2 => if origin > SIX_ISLAND { SIX_ISLAND } else { SEVEN_ISLAND },
            _ => VERMILION_CITY,
        };
    }
    match result {
        4 => MORE,
        5 => CANCEL,
        r if r >= origin => r + 1,
        r => r,
    }
}

/// IsPlayerLeftOfVermilionSailor: the player stands in Vermilion City west of the pier (x under 24).
pub fn left_of_vermilion_sailor(map: &str, x: i32) -> bool {
    map == "vermilion" && x < 24
}

#[cfg(test)]
mod tests {
    use super::*;

    /// seagallop.c GetSeagallopNumber: Cinnabar's boat is 1, Vermilion's 7, the three islands' own 2.
    #[test]
    fn the_boats_are_numbered_as_firered_numbers_them() {
        assert_eq!(number(CINNABAR_ISLAND, ONE_ISLAND), 1);
        assert_eq!(number(ONE_ISLAND, CINNABAR_ISLAND), 1);
        assert_eq!(number(VERMILION_CITY, TWO_ISLAND), 7);
        assert_eq!(number(THREE_ISLAND, VERMILION_CITY), 7);
        assert_eq!(number(ONE_ISLAND, THREE_ISLAND), 2);
        assert_eq!(number(TWO_ISLAND, ONE_ISLAND), 2);
        assert_eq!(number(FOUR_ISLAND, FIVE_ISLAND), 3);
        assert_eq!(number(SIX_ISLAND, SEVEN_ISLAND), 5);
        assert_eq!(number(VERMILION_CITY, NAVEL_ROCK), 7, "Vermilion is checked before Navel Rock");
        assert_eq!(number(ONE_ISLAND, FIVE_ISLAND), 6);
    }

    /// The places the game has each have their arrival; the ones it does not have, none.
    #[test]
    fn the_places_the_game_has_have_their_arrival() {
        for n in [VERMILION_CITY, ONE_ISLAND, TWO_ISLAND, THREE_ISLAND, FOUR_ISLAND, FIVE_ISLAND, SIX_ISLAND, SEVEN_ISLAND, CINNABAR_ISLAND, NAVEL_ROCK, BIRTH_ISLAND] {
            assert!(arrival_script(n).is_some(), "{n}");
        }
        assert_eq!(arrival_script(11), None);
        assert!(left_of_vermilion_sailor("vermilion", 23) && !left_of_vermilion_sailor("vermilion", 24) && !left_of_vermilion_sailor("pallet", 3));
    }

    /// The directions, the ferry's course and its wakes are FireRed's own.
    #[test]
    fn the_ferry_sails_the_way_firered_has_it_sail() {
        assert!(eastbound(CINNABAR_ISLAND, ONE_ISLAND) && eastbound(VERMILION_CITY, ONE_ISLAND) && eastbound(ONE_ISLAND, TWO_ISLAND));
        assert!(!eastbound(ONE_ISLAND, CINNABAR_ISLAND) && !eastbound(ONE_ISLAND, VERMILION_CITY) && !eastbound(TWO_ISLAND, ONE_ISLAND));
        assert!(eastbound(11, 0), "an origin past the table sails east");
        assert_eq!((ferry_x(true, 0), ferry_x(true, 1), ferry_x(true, 100), ferry_x(true, 101)), (None, Some(3), Some(300), None));
        assert_eq!((ferry_x(false, 1), ferry_x(false, 100)), (Some(237), Some(-60)));
        assert_eq!((water_scroll(true, 10), water_scroll(false, 10)), (60, -60));
        assert_eq!(wakes(true, 1), [(3, 0)]);
        assert_eq!(wakes(true, 6), [(3, 5), (18, 0)]);
        assert_eq!(wakes(true, 56), [(18, 50), (33, 45), (48, 40), (63, 35), (78, 30), (93, 25), (108, 20), (123, 15), (138, 10), (153, 5), (168, 0)]);
        assert!(wakes(true, 140).iter().all(|(_, age)| *age < WAKE_LIFE));
        assert_eq!((blackness(0), blackness(FADE_FRAMES), blackness(FERRY_FRAMES), blackness(TOTAL_FRAMES)), (1., 0., 0., 1.));
    }

    /// The RAINBOW PASS's list and its answers (DrawSeagallopDestinationMenu and GetSelectedSeagallopDestination), from every harbour.
    #[test]
    fn the_destination_menu_lists_the_other_places_and_answers_with_them() {
        for origin in [VERMILION_CITY, ONE_ISLAND, TWO_ISLAND, THREE_ISLAND, FOUR_ISLAND, FIVE_ISLAND, SIX_ISLAND, SEVEN_ISLAND] {
            for page in [0, 1] {
                let (rows, top) = destination_rows(origin, page);
                assert_eq!(top, if page == 1 { 2 } else { 0 });
                assert_eq!(rows.len(), if page == 1 { 5 } else { 6 });
                assert_eq!(&rows[rows.len() - 2..], ["OTHER", "EXIT"]);
                let mut named = Vec::new();
                for (i, row) in rows[..rows.len() - 2].iter().enumerate() {
                    let place = selected_destination(origin, page, i as u16);
                    assert_ne!(place, origin, "never the harbour it sails from");
                    named.push(place);
                    let name = ["VERMILION", "ONE ISLAND", "TWO ISLAND", "THREE ISLAND", "FOUR ISLAND", "FIVE ISLAND", "SIX ISLAND", "SEVEN ISLAND"][usize::from(place)];
                    assert_eq!(row, name, "origin {origin} page {page} row {i}");
                }
                let more = rows.len() as u16 - 2;
                assert_eq!((selected_destination(origin, page, more), selected_destination(origin, page, more + 1), selected_destination(origin, page, CANCEL)), (MORE, CANCEL, CANCEL));
            }
        }
        assert_eq!(destination_rows(VERMILION_CITY, 0).0[..4], ["ONE ISLAND", "TWO ISLAND", "THREE ISLAND", "FOUR ISLAND"]);
        assert_eq!(destination_rows(THREE_ISLAND, 0).0[..4], ["VERMILION", "ONE ISLAND", "TWO ISLAND", "FOUR ISLAND"]);
        assert_eq!(destination_rows(FIVE_ISLAND, 1).0[..3], ["FOUR ISLAND", "SIX ISLAND", "SEVEN ISLAND"]);
    }

    /// BUG-5e1a7c7d: the crossing's sea was a flat pale sheet and its wake a chain of white discs. The sea is the harbours' own made water
    /// (no sheet of ours to repeat), laid wide enough to pass under the boat for the whole scene at FireRed's 6 pixels a frame.
    #[test]
    fn the_sea_passes_the_other_way_to_the_boat_and_never_runs_out() {
        let cells = sea_cells();
        let half = SEA_HALF[0] as f32;
        assert_eq!(cells.len(), (4 * SEA_HALF[0] * SEA_HALF[1]) as usize);
        for east in [true, false] {
            let course = if east { 1. } else { -1. };
            for frame in 1..TOTAL_FRAMES {
                let step = (sea_slide(east, frame + 1) - sea_slide(east, frame)) * course;
                assert!((step + WATER_PX as f32 / 16.).abs() < 1e-4, "frame {frame}: {step}");
                // the screen is at most ten tiles to each side of the middle
                assert!(half - sea_slide(east, frame).abs() > 10., "the sheet stays over the screen at {frame}");
            }
        }
    }

    /// BUG-5e1a7c7d: the harbour's water reads its picture by its place in the world, so the sheet lies still and the eye and the boat go:
    /// on the screen nothing changes place, and the eye never reaches the sheet's end.
    #[test]
    fn the_sea_lies_still_and_the_picture_is_the_same() {
        for east in [true, false] {
            for frame in 1..TOTAL_FRAMES {
                let eye = eye_along(east, frame);
                assert!((eye + sea_slide(east, frame)).abs() < 1e-4, "frame {frame}: {eye}");
                assert_eq!(boat_along(east, frame).is_some(), ferry_x(east, frame).is_some());
                if let (Some(boat), Some(x)) = (boat_along(east, frame), ferry_x(east, frame)) {
                    assert!((boat - eye - (x - SCREEN_PX / 2) as f32 / 16.).abs() < 1e-4, "frame {frame}: {boat} {eye}");
                }
                assert!(eye.abs() + 7.5 < SEA_HALF[0] as f32, "frame {frame}: the sheet runs out");
            }
        }
    }

    /// BUG-5e1a7c7d: her standing sheets, made to be seen low from the quay, were a white rectangle and a white line from the
    /// crossing's high eye.
    #[test]
    fn the_crossings_wake_holds_nothing_that_stands() {
        for turn in [0., std::f32::consts::PI] {
            let placed = wake([-4000., 0., 4000.], turn, 0.);
            assert!(!placed.is_empty() && placed.iter().all(|p| p.part == crate::world_effects::Part::Flowing), "{placed:?}");
        }
    }

    /// The wake is Let's Go's water of the S.S. ANNE at the ferry's size: the flowing effect of hers, its places and size halved, turned
    /// as the ferry is. (Not her standing one: it was the thing seen wrong on the crossing, BUG-5e1a7c7d.)
    #[test]
    fn the_wake_is_the_ships_own_water_at_the_ferrys_size() {
        let ship = [-4000., 0., 4000.];
        for turn in [0., std::f32::consts::PI] {
            let full = [crate::ss_anne_scene::wake_effect(ship, turn, 0.)];
            for (half, full) in wake(ship, turn, 0.).iter().zip(&full) {
                assert_eq!((&half.name, half.turn, half.part, half.scale), (&full.name, turn, full.part, [SHIP_SCALE; 3]));
                for a in 0..3 {
                    assert!((half.at[a] - ship[a] - (full.at[a] - ship[a]) * SHIP_SCALE).abs() < 1e-3, "{a}: {:?} {:?}", half.at, full.at);
                }
            }
        }
    }

    /// BUG-5e1a7c7d: her wake is left on the sea: its placement says her own speed over it, the way her bow points.
    #[test]
    fn the_wake_goes_at_the_boat_s_own_speed() {
        for (east, turn) in [(false, 0f32), (true, std::f32::consts::PI)] {
            let speed = (boat_along(east, 41).unwrap() - boat_along(east, 40).unwrap()) * 60.;
            let going = wake([3., 0., 0.], turn, 0.)[0].going;
            assert!((going[0] - speed).abs() < 0.01 && going[1] == 0. && going[2].abs() < 0.01, "east {east}: {going:?} against {speed}");
        }
    }

    /// BUG-5e1a7c7d step 3: torn foam lies all round her at the waterline, as the harbour's own strip lies on a quay: the
    /// picture's 0.85 against the hull, its 0.15 a third of a cell out, 0.69 of it to a cell along.
    #[test]
    fn a_strip_of_foam_lies_all_round_her_hull() {
        let (pos, uv, idx) = hull_foam();
        assert!(pos.len() == uv.len() && pos.len() % 2 == 0 && idx.len() == (pos.len() - 2) * 3);
        for (k, pair) in pos.chunks(2).enumerate() {
            let (inner, outer) = (pair[0], pair[1]);
            assert!(inner[1] == 0. && outer[1] == 0. && (uv[2 * k][1], uv[2 * k + 1][1]) == (0.85, 0.15));
            let out = (outer[0] - inner[0]).hypot(outer[2] - inner[2]);
            assert!(out >= FOAM_WIDE - 1e-4 && out <= FOAM_WIDE * 1.5, "at {k}: {out}");
            assert!(outer[2].abs() >= inner[2].abs() - 1e-4 && inner[2].abs() <= 0.57, "outward, on her waterline: {pair:?}");
        }
        // (closed: the last pair is the first again, its picture gone on)
        let n = pos.len();
        assert!(pos[n - 2] == pos[0] && pos[n - 1] == pos[1] && uv[n - 2][0] > 5.);
        let (bow, stern) = (pos.iter().map(|p| p[0]).fold(0., f32::min), pos.iter().map(|p| p[0]).fold(0., f32::max));
        assert!(bow < -1.9 && stern > 2.1, "past her bow and her stern: {bow} to {stern}");
        for t in idx.chunks(3) {
            let [a, b, c] = [pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]];
            assert!((b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]) > 0., "facing up: {a:?} {b:?} {c:?}");
        }
    }

}
