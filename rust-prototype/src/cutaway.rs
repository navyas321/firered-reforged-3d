//! The camera's fade of what hides RED (S-12), and C41 of the playtest list (owner 12-05, receipts 12-06 #9): the cutaway of a building took
//! the roof and wall off a house beside RED (Route 5's gate) and showed its empty inside. The rule, one for the field shader
//! (shaders/letsgo_field.wgsl, `F_BUILDING`) and for this table test:
//!
//! - a piece is faded only where it lies between the eye and RED's head along the line from one to the other (`between`), within a
//!   strip round that line (`radius`), and above the ground line 1.2 under his head (`above`);
//! - a building's piece (the importer's `building` extra) uses a strip 0.45 of the scenery's and never thins past 60 percent: it is seen
//!   through, never opened, and a house beside him (off the line) is not touched at all;
//! - the camera-lens clearing of a bush or a crown (level with the eye) does not apply to a building: a house is never cleared whole, but for the eave
//!   under a raised camera (BUG-d9bee3db), which is cleared at the lens.
//! Indoors the fade is off (letsgo_material::fade: strength 0), so a house RED is inside is never opened by it.
//! - BUG-3d7a0fff: a person or Pokemon, the sky, and water and its waves are never faded (`fades`).

/// The scenery's strip round the line from the eye to the head (letsgo_material.rs FADE_RADIUS).
pub const FADE_RADIUS: f32 = 1.7;
/// How much of a building's strip the scenery's is (the shader's 0.45).
pub const BUILDING_STRIP: f32 = 0.45;
/// The most a piece thins: scenery, and a building (the shader's 0.85 and 0.6).
pub const SCENERY_MOST: f32 = 0.85;
pub const BUILDING_MOST: f32 = 0.6;

/// The building he has just come out of (`lens_building`) is taken whole where it stands between the eye and him: within this many cells of
/// the line to him on the ground, at any height, up to 0.9 of the way (BUG-45096817: at Viridian Forest's gate the house near the eye was
/// cleared and its dark doorway panel, 3.6 from the eye, stood loose before him as one black slab).
pub const LENS_HALF_WIDTH: f32 = 2.0;

/// How far aside of the line to him an eave under a raised camera is cleared (the shader's 2.5).
pub const EAVE_ASIDE: f32 = 2.5;

/// The kinds of piece the fade never takes (the importer's material kinds, gf2glb.KIND_*; the shader's KIND_WATER, KIND_WAVE, KIND_SKY and
/// KIND_CHAR, KIND_FIRE): water (5) and its waves (6), the sky (7), a person or Pokemon (8) and a fire Pokemon's flame (9: part of the Pokemon, it follows 8). BUG-3d7a0fff: RED surfs on the water and is drawn on
/// the ground under it, with his carrier, so the water lay in the band above his waist (`amount`'s `above`): the dither cut a soft-edged
/// square hole round him in it, about three tiles wide (the strip round the line to his head), down to the dark bed under it: at Route
/// 23 (10, 95), where that ground is 1.38 under the water. FireRed's surf blob shows nothing of the kind.
pub const UNFADED_KINDS: [u32; 5] = [5, 6, 7, 8, 9];

/// Whether a piece of this material kind can be faded at all.
pub fn fades(kind: u32) -> bool {
    !UNFADED_KINDS.contains(&kind)
}

/// Whether a piece of this material kind is faded, given whether it is flat ground or paving (a road, a pavement, a lawn: the importer's
/// kinds `ground` and `paving`, the shader's `F_FLAT`).
pub fn fades_piece(kind: u32, flat: bool) -> bool {
    fades(kind) && !flat
}

/// The dark inside of a way cut into a building's wall (`dark_inside`, scene_ground.dark_pocket): a plain glTF material too, which the fade never
/// reached: the building's wall thinned and the black box behind it stayed whole beside RED (route10-black-panel, the Power Plant's west side). It
/// takes the same field material and thins with its wall.
pub fn made_dark(material: &str) -> bool {
    material == "dark_inside"
}

/// A made roof one walks under (vermilion-awning-hides-red, BUG-1dde2cdc: FireRed's covered way to the S.S. ANNE; the importer names its materials `roof` or
/// `roof_*`). It is a plain glTF material, which the fade never reached: the striped awning stood whole between the camera and RED. It takes the made rock's
/// field material (letsgo_material::fade_made_rock) and thins as any other thing on the line to his head.
pub fn made_roof(material: &str) -> bool {
    material == "roof" || material.starts_with("roof_") || material.starts_with("hall_")      // hall_*: the made harbour hall (BUG-28d7231e)
}

/// Whether a flat ground or paving piece at height `piece_y` is spared by the fade: only while it lies at or under RED's head. A road or a lawn he walks on is
/// below his head, so the fade never smears it (Saffron Connection); the grass top of a ledge or a cliff's lip lies ABOVE his head when the camera is
/// high and he stands in a recess under it (Mt. Ember's outside, a Sevii cave mouth), and spared it hid him whole.
pub fn flat_spared(flat: bool, piece_y: f32, head_y: f32) -> bool {
    flat && piece_y <= head_y - 0.6
}

/// Whether a piece the importer marks `building` takes the house's strip and its 0.6 cap. Only under an open sky: in a map closed over (`fade_most` 1, a cave) the
/// marked pieces are a cave's gate, the arch of rock at its mouth (`cavegate01_*`, Diglett's Cave's two ends), and it thins like the rock round it, not as a house
/// that is seen through and never opened; it hid RED whole at (6, 3) (`scenery_most` is `letsgo_material::fade_most`'s answer).
pub fn house_strip(building: bool, scenery_most: f32) -> bool {
    building && scenery_most < 1.
}

/// Made rock (the caves' and islands' walls) gives way only where it stands in front of RED as the camera sees him: a cone from the eye
/// ROCK_HALF wide either side at him, from ROCK_ABOVE over the line to his head to ROCK_BODY under it. Not by the round FADE_RADIUS:
/// the walls of the blocks beside him thinned to dithered slabs with nothing to hide (Altering Cave).
pub const ROCK_HALF: f32 = 0.5;
pub const ROCK_ABOVE: f32 = 0.15;
pub const ROCK_BODY: f32 = 0.9;
pub fn rock_amount(eye: [f32; 3], head: [f32; 3], p: [f32; 3], strength: f32, most: f32) -> f32 {
    let line = [head[0] - eye[0], head[1] - eye[1], head[2] - eye[2]];
    let rel = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
    let t = (rel[0] * line[0] + rel[1] * line[1] + rel[2] * line[2]) / (line[0] * line[0] + line[1] * line[1] + line[2] * line[2]).max(1e-4);
    let c = t.clamp(0., 1.);
    let aside = (rel[0] * line[2] - rel[2] * line[0]).abs() / (line[0] * line[0] + line[2] * line[2]).max(1e-4).sqrt();
    let y = eye[1] + line[1] * c;
    let gap = (p[1] - (y + ROCK_ABOVE * c)).max((y - ROCK_BODY * c) - p[1]).max(0.);
    let r = (ROCK_HALF * c).max(0.01);
    let above = smoothstep(head[1] - 1.2, head[1] - 0.6, p[1]);
    let between = smoothstep(0.02, 0.1, t) * (1. - smoothstep(0.85, 0.95, t));
    strength * above * (1. - smoothstep(0.8 * r, r, aside.hypot(gap))) * between * most
}

fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// People and items within view that the fade also opens a line to, and how far from RED they may stand (tiles).
pub const OTHERS_MOST: usize = 12;
pub const OTHERS_WITHIN: f32 = 7.0;

/// FireRed's camera looks down, so a house hides nobody; ours looks from the south. What stands between the camera and a person, a trainer or an item ball near RED
/// gives way as it does for RED: of the points to look at (`heads`, one a person or item), the `OTHERS_MOST` nearest to `red` within `OTHERS_WITHIN` on the ground.
pub fn others(red: [f32; 3], heads: &[[f32; 3]]) -> Vec<[f32; 3]> {
    let far = |h: &[f32; 3]| (h[0] - red[0]).hypot(h[2] - red[2]);
    let mut near: Vec<[f32; 3]> = heads.iter().copied().filter(|h| far(h) <= OTHERS_WITHIN).collect();
    near.sort_by(|a, b| far(a).total_cmp(&far(b)));
    near.truncate(OTHERS_MOST);
    near
}

/// `amount` with the lines to `others` beside RED's (the shader's loop): the most any line takes.
pub fn amount_all(eye: [f32; 3], head: [f32; 3], others: &[[f32; 3]], p: [f32; 3], strength: f32, building: bool, leaves: bool) -> f32 {
    others.iter().fold(amount(eye, head, p, strength, building, leaves), |most, o| most.max(amount(eye, *o, p, strength, building, false)))
}

/// lost-cave-ladder (BUG-77727ac2): while RED stands on a ladder's cell, the part of the cell between him and the camera, above the floor,
/// gives way: seen from the side the ladder stands on, its rails were drawn over his legs (FireRed draws him over the ladder). Asked by the
/// shader only on such a cell (`FadeParams::f.z`), never of flat ground.
pub fn ladder_in_the_way(eye: [f32; 3], head: [f32; 3], p: [f32; 3]) -> bool {
    let (dx, dz) = (p[0] - head[0], p[2] - head[2]);
    dx.abs() < 0.6 && dz.abs() < 0.6 && p[1] > head[1] - 1.1 && dx * (eye[0] - head[0]) + dz * (eye[2] - head[2]) > 0.
}

/// What share of a piece at `p` the fade takes (0 to 1, the shader's `amount` before the dither), for the camera at `eye`, RED's head
/// at `head` and the fade's `strength` (0 indoors); `building`: the piece belongs to a building; `leaves`: it is a tree, hedge or plant (the importer's `foliage` mark, D-862).
pub fn amount(eye: [f32; 3], head: [f32; 3], p: [f32; 3], strength: f32, building: bool, leaves: bool) -> f32 {
    amount_with(eye, head, p, strength, building, leaves, false)
}

/// `amount`, with D-1146 (BUG-5f1eae2c): `lens_building` is set only while the eye is inside the building the player has just come out of
/// (below its roof): that building's pieces near the eye are then cleared as leaves are (whole within 1.6 of the eye, none from 3.2), so the
/// camera behind him is not inside its roof. A house he walks past never has it (C41).
pub fn amount_with(eye: [f32; 3], head: [f32; 3], p: [f32; 3], strength: f32, building: bool, leaves: bool, lens_building: bool) -> f32 {
    let line = [head[0] - eye[0], head[1] - eye[1], head[2] - eye[2]];
    let rel = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let t = dot(rel, line) / dot(line, line).max(1e-4);
    let c = t.clamp(0., 1.);
    let off = ((p[0] - eye[0] - line[0] * c).powi(2) + (p[1] - eye[1] - line[1] * c).powi(2) + (p[2] - eye[2] - line[2] * c).powi(2)).sqrt();
    let above = smoothstep(head[1] - 1.2, head[1] - 0.6, p[1]);
    let radius = if building { FADE_RADIUS * BUILDING_STRIP } else { FADE_RADIUS };
    let most = if building { BUILDING_MOST } else { SCENERY_MOST };
    let near = 1. - smoothstep(0.6 * radius, radius, off);
    let between = smoothstep(0.02, 0.1, t) * (1. - smoothstep(0.85, 0.95, t));
    let mut amount = strength * above * near * between * most;
    // Level with or above the camera and close to it (a bush over the lens, the camera in a crown): cleared whole, never a building.
    // D-862 (#828): leaves are cleared so at any height, a hedge row below the eye included.
    if (p[1] > eye[1] - 0.5 || leaves) && (!building || lens_building) {
        let from_eye = (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2]).sqrt();
        amount = amount.max(strength * (1. - smoothstep(1.6, 3.2, from_eye)));
    }
    // BUG-d9bee3db: a roof's eave under a raised camera (above his head, a metre or more below the eye, on his side of him): cleared at the lens, within
    // EAVE_ASIDE of the line. At the camera's usual height there is no such piece.
    // BUG-079e801d: with the camera high over him, a roof right under the lens too (Celadon's Gym south of the fountain: 0.4 under the eye).
    let roof_top = if eye[1] - head[1] > 3.0 { eye[1] - 0.2 } else { eye[1] - 1.0 };
    if building && p[1] > head[1] + 1.2 && p[1] < roof_top {
        let flat = (line[0] * line[0] + line[2] * line[2]).max(1e-4);
        let along = (rel[0] * line[0] + rel[2] * line[2]) / flat;
        let aside = (rel[0] * line[2] - rel[2] * line[0]).abs() / flat.sqrt();
        if along > 0. && along < 1.05 && aside <= EAVE_ASIDE {
            let from_eye = (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2]).sqrt();
            amount = amount.max(strength * (1. - smoothstep(3.0, 3.8, from_eye)));
        }
    }
    if building && lens_building {
        let flat = line[0] * line[0] + line[2] * line[2];
        let along = (rel[0] * line[0] + rel[2] * line[2]) / flat.max(1e-4);
        let aside = (rel[0] * line[2] - rel[2] * line[0]).abs() / flat.max(1e-4).sqrt();
        if along > 0. && along < 0.9 && aside <= LENS_HALF_WIDTH {
            amount = amount.max(strength);
        }
    }
    amount
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_ways_dark_inside_is_one_the_fade_reaches() {
        assert!(made_dark("dark_inside") && !made_dark("dark_wood") && !made_dark("roof"));
    }

    #[test]
    fn a_made_roof_one_walks_under_is_one_the_fade_reaches() {
        for roof in ["roof", "roof_white", "roof_blue", "roof_front_white", "hall_wall", "hall_steel"] {
            assert!(made_roof(roof), "{roof}");
        }
        for other in ["post", "white", "blue", "counter", "house_roof", ""] {
            assert!(!made_roof(other), "{other:?}");
        }
        // Vermilion (23, 33): the awning two rows south of RED, on the line from the camera to his head, gives way.
        let (eye, head) = ([23.0, 4.06, 36.6], [23.0, 1.4, 33.0]);
        assert!(amount(eye, head, [23.0, 2.4, 34.5], 1., false, false) > 0.3);
    }

    #[test]
    fn on_a_ladders_cell_what_stands_between_him_and_the_camera_gives_way() {
        // RED on (5, 5), head 1.15 over the floor; the camera north of him looking south; the ladder's rails on the north half of his cell.
        let (eye, head) = ([5., 3.0, 0.8], [5., 1.15, 5.]);
        for rail in [[4.6, 0.2, 4.75], [5.4, 1.0, 4.5], [5., 0.6, 4.95]] {
            assert!(super::ladder_in_the_way(eye, head, rail), "{rail:?}");
        }
        // Behind him, in the shaft under the floor, and on the next cell: untouched.
        for other in [[5., 0.6, 5.3], [5., -0.3, 4.75], [6., 0.6, 4.75], [5., 0.6, 4.2]] {
            assert!(!super::ladder_in_the_way(eye, head, other), "{other:?}");
        }
        // The camera south of him: the same rails stand behind him.
        assert!(!super::ladder_in_the_way([5., 3.0, 9.2], head, [5., 0.6, 4.75]));
    }

    use super::*;

    /// BUG-f9134e5a: a cave gate stands whole (the importer cuts nothing of it); what of it lies between the camera and RED on the way out's cell gives way, and
    /// only then. A made gate in the cave: lintel, roof and back over and behind him as the camera south of him sees it, two jambs a cell to each side.
    #[test]
    fn a_whole_cave_gate_gives_way_only_between_the_camera_and_red() {
        let red = |z: f32| ([10., 1.15, z], [10., 3.45, z + 3.9]);      // head on the cell, the eye behind and above him
        let on_line = |eye: [f32; 3], head: [f32; 3], t: f32| [0, 1, 2].map(|i| eye[i] + (head[i] - eye[i]) * t);
        let (head, eye) = red(10.);
        // a cave: the gate's pieces thin as rock does (`house_strip` is false under no sky)
        assert!(!house_strip(true, 1.));
        for t in [0.45, 0.6, 0.75] {
            let p = on_line(eye, head, t);
            assert!(amount(eye, head, p, 1., false, false) > 0.8, "the lintel and roof on the line to his head give way: {p:?}");
        }
        for jamb in [[8.2, 1.2, 10.4], [11.8, 1.2, 10.4]] {
            assert_eq!(amount(eye, head, jamb, 1., false, false), 0., "a jamb beside him stands");
        }
        // he has walked on into the room: the same lintel stands whole
        let (away, far) = red(5.);
        assert_eq!(amount(far, away, on_line(eye, head, 0.6), 1., false, false), 0.);
    }

    // RED's head at the origin of the street, the camera behind and above him (south, looking north).
    const HEAD: [f32; 3] = [10., 1.15, 10.];
    const EYE: [f32; 3] = [10., 3.2, 14.];

    /// BUG-3d7a0fff: RED surfing at Route 23 (10, 95) is drawn on the ground 1.38 under the water (1.37; the water's surface 2.75). The water
    /// between the camera and him lies in the band the fade takes (a full share of it, by `amount`), so only its kind keeps it whole: water
    /// and waves are never faded, nor the sky or a person; ground, trees and buildings still are. The shader names the same kinds.
    #[test]
    fn water_is_never_faded_so_a_surfer_has_no_hole_round_him() {
        let (eye, head) = ([10., 4.3436, 99.2], [10., 1.37 + 1.15, 95.]);
        let water = [10., 2.75, 97.];
        assert!(amount(eye, head, water, 1., false, false) > 0.8, "the rule by place alone would take the water: {}", amount(eye, head, water, 1., false, false));
        // The flame (kind 9, a fire Pokemon's tail) is part of the Pokemon: it follows kind 8, so a follower's flame is never thinned while its body is not.
        for kind in [5, 6, 7, 8, 9] {
            assert!(!fades(kind), "kind {kind} is never faded");
        }
        for kind in [0, 1, 2, 3, 4, 10] {
            assert!(fades(kind), "kind {kind} is faded as before");
        }
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let line = shader.lines().skip_while(|l| !l.contains("// S-12: scenery on the line")).find(|l| l.trim_start().starts_with("if (fade_data.a.w > 0.0")).expect("the S-12 test");
        for (name, kind) in [("KIND_WATER", 5), ("KIND_WAVE", 6), ("KIND_SKY", 7), ("KIND_CHAR", 8), ("KIND_FIRE", 9)] {
            assert!(line.contains(&format!("lg.kind != {name}")), "the shader leaves {name} unfaded: {line}");
            assert!(shader.contains(&format!("const {name}: u32 = {kind}u;")), "{name} is {kind}");
        }
        assert_eq!(line.matches("lg.kind != ").count(), UNFADED_KINDS.len(), "and no other kind: {line}");
    }

    /// The fade spares flat ground and paving: a road or a lawn between the camera and RED rarely hides him, and thinned it reads as a
    /// see-through smeared sheet (Saffron Connection at the game's own camera, saffron-default-46-19). A wall, roof, tree or prop on the line is
    /// faded as before.
    #[test]
    fn flat_ground_and_paving_on_the_camera_line_are_not_faded_but_a_wall_is() {
        for kind in [0, 1, 2, 3, 4, 10] {
            assert!(!fades_piece(kind, true), "kind {kind}: a flat ground or paving piece is never faded");
            assert!(fades_piece(kind, false), "kind {kind}: anything else is faded as before");
        }
        for kind in [5, 6, 7, 8, 9] {
            assert!(!fades_piece(kind, false) && !fades_piece(kind, true), "kind {kind} is never faded");
        }
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let line = shader.lines().skip_while(|l| !l.contains("// S-12: scenery on the line")).find(|l| l.trim_start().starts_with("if (fade_data.a.w > 0.0")).expect("the S-12 test");
        assert!(line.contains("(lg.flags & F_FLAT) == 0u"), "the shader leaves a flat ground or paving piece unfaded: {line}");
    }

    /// Mt. Ember's outside (39, 21), the numbers read from the made files: the ground RED walks on is 3.0, his head 4.15, the camera 4.5 above him and nearly over him
    /// (eye 8.68), and the grass top of the plateau that stands over him lies at 5.83 to 5.95: 1.7 over his head, on the line from the eye to him. A flat piece that
    /// high is no road he walks on: it is faded like any other; the ground under his head (1.15 under it) and a step up of half a tile are spared as before.
    #[test]
    fn a_flat_ledge_top_above_his_head_fades_and_a_road_under_it_is_spared() {
        let (eye, head) = ([39., 8.68, 21.78], [39., 4.15, 21.]);
        let sheet = [39., 5.9, 21.3];      // on the line: at y 5.9 it is 61 percent of the way from the eye to him
        assert!(flat_spared(true, 3.0, head[1]) && flat_spared(true, 3.5, head[1]), "the ground he walks on and a step half a tile up stay spared");
        assert!(!flat_spared(true, sheet[1], head[1]), "a flat sheet 1.7 over his head is not spared");
        assert!(amount(eye, head, sheet, 1., false, false) > 0.5, "and the rule by place takes it: {}", amount(eye, head, sheet, 1., false, false));
        assert!(!flat_spared(false, 0.3, head[1]), "a piece that is not flat was never spared");
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let line = shader.lines().skip_while(|l| !l.contains("// S-12: scenery on the line")).find(|l| l.trim_start().starts_with("if (fade_data.a.w > 0.0")).expect("the S-12 test");
        assert!(line.contains("(lg.flags & F_FLAT) == 0u || in.world_position.y > fade_data.b.y - 0.6"), "the shader spares flat ground only under his waist: {line}");
    }

    /// BUG cave-wall-slabs (Altering Cave, RED on an open row): the walls of the blocks beside him thinned to dithered slabs although
    /// nothing stood between him and the camera. Made rock gives way only where it stands in front of him as the camera sees him.
    #[test]
    fn made_rock_gives_way_only_where_it_stands_between_the_camera_and_red() {
        let (eye, head) = ([14.3, 2.7, 6.0], [10.0, 1.15, 6.0]);
        let line_y = |x: f32| eye[1] + (head[1] - eye[1]) * (eye[0] - x) / (eye[0] - head[0]);
        for z in [5.5, 6.5] {
            for i in 0..=45 {
                for j in 0..=20 {
                    let p = [9.5 + i as f32 * 0.1, j as f32 * 0.1, z];
                    assert_eq!(rock_amount(eye, head, p, 1.0, SCENERY_MOST), 0.0, "a wall beside him stays whole at {p:?}");
                }
            }
        }
        // a cliff's face across the line, and a wall's flat top on it, open
        assert_eq!(rock_amount(eye, head, [11.5, line_y(11.5), 6.0], 1.0, SCENERY_MOST), SCENERY_MOST, "a cliff in front of him");
        assert_eq!(rock_amount(eye, head, [11.5, line_y(11.5) - 0.3, 6.0], 1.0, SCENERY_MOST), SCENERY_MOST, "in front of his body");
        let x = eye[0] - (eye[0] - head[0]) * (2.0 - eye[1]) / (head[1] - eye[1]);
        assert_eq!(rock_amount(eye, head, [x, 2.0, 6.0], 1.0, SCENERY_MOST), SCENERY_MOST, "the top that hides him");
        assert_eq!(rock_amount(eye, head, [9.0, 1.0, 6.0], 1.0, SCENERY_MOST), 0.0, "behind him");
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains("let rock = (lg.flags & F_PLAIN) != 0u;") && shader.contains(&format!("let r = max({ROCK_HALF:?} * c, 0.01);")), "the shader holds the same rule");
    }

    /// A point of a house roof/wall a given way along and off the line.
    fn on_line(t: f32, side: f32, y: f32) -> [f32; 3] {
        [EYE[0] + (HEAD[0] - EYE[0]) * t + side, y, EYE[2] + (HEAD[2] - EYE[2]) * t]
    }

    /// The cutaway takes only what hides RED and never opens a house he is not in: a house beside him, behind him or behind the camera
    /// is not touched; one in his way is seen through (never past 60 percent); the scenery's own tree in the way thins more; a house's
    /// piece level with the eye is not cleared whole as a bush is; indoors (strength 0) nothing is taken.
    #[test]
    fn the_doorway_panel_of_the_house_he_just_left_goes_whole_with_the_rest_of_it() {
        // BUG-45096817, door-viridian_forest-gate (the tour's camera): the gate's dark inside panel (x 27.6 to 30.4, y 0.3 to 2.0, z 63).
        let (eye, head) = ([29., 3.0287, 66.2002], [29., 1.153, 62.]);
        for x in [27.6, 29., 30.4] {
            for y in [0.3, 1.15, 2.0] {
                let a = amount_with(eye, head, [x, y, 63.], 1., true, false, true);
                assert!(a >= 1., "the panel at ({x}, {y}) is taken whole: {a}");
            }
        }
        // Only the house he has just left: a house he walks past is seen through as before; what stands behind him or far aside stays.
        assert!(amount_with(eye, head, [30.4, 0.3, 63.], 1., true, false, false) < 0.01);
        assert!(amount_with(eye, head, [29., 1., 61.], 1., true, false, true) < 0.01, "behind him");
        assert!(amount_with(eye, head, [26., 1., 63.], 1., true, false, true) < 0.01, "the gate's side wall");
        assert!(amount_with(eye, head, [29., 1., 63.], 0., true, false, true) < 0.01, "indoors the fade is off");
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        assert!(shader.contains("aside <= 2.0") && shader.contains("along < 0.9"), "the shader takes the same strip");
    }

    /// BUG-d9bee3db: Saffron (43, 40), the camera raised over the roof behind him (eye 5.3): saffron_32's eave (y 3.2 to 3.5, z 40.0 to 41.9) lay across the
    /// picture as a yellow beam, only a soft circle of it thinned.
    #[test]
    fn a_roofs_eave_under_a_raised_camera_is_cleared_at_the_lens() {
        let (eye, head) = ([43.0, 5.3, 42.0], [43.0, 1.15, 40.0]);
        let at = |x: f32, y: f32, z: f32| amount(eye, head, [x, y, z], 1., true, false);
        for p in [(43.0, 3.4, 41.0), (44.5, 3.4, 41.2), (41.5, 3.5, 41.0), (43.0, 3.2, 40.8), (43.0, 3.2, 40.1)] {
            assert!(at(p.0, p.1, p.2) > 0.9, "the eave at {p:?} is cleared: {}", at(p.0, p.1, p.2));
        }
        assert!(at(47.0, 3.4, 41.0) < 0.01, "a roof four cells aside stays");
        assert!(at(43.0, 3.4, 38.0) <= BUILDING_MOST, "behind him the house is not opened");
        assert!(at(43.0, 0.5, 41.0) < 0.05, "the wall's foot stays");
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        assert!(shader.contains("under < eye.y - 1.0"), "the shader holds the same rule");
    }

    /// BUG-079e801d: Celadon (13, 22), the Gym south of the fountain: its roof (y 2.4 to 4.2, z 26.2 to 30.3) lies just under the lens at the game's own camera
    /// (eye 4.62), and only the soft strip of it on the line was thinned: half a faded roof over half the view.
    #[test]
    fn a_roof_just_under_the_high_camera_is_cleared_at_the_lens() {
        let (eye, head) = ([13.0, 4.62, 28.07], [13.0, 1.15, 22.0]);
        let at = |x: f32, y: f32, z: f32| amount(eye, head, [x, y, z], 1., true, false);
        for p in [(13.0, 4.0, 27.0), (11.5, 4.1, 27.0), (14.2, 3.8, 26.5), (13.0, 2.6, 26.2)] {
            assert!(at(p.0, p.1, p.2) > 0.9, "the roof at {p:?} is cleared: {}", at(p.0, p.1, p.2));
        }
        assert!(at(17.0, 4.0, 27.0) < 0.01, "a roof four cells aside stays");
        assert!(at(13.0, 0.5, 26.2) < 0.05, "the wall's foot stays");
        let shader = include_str!("../shaders/letsgo_field.wgsl");
        assert!(shader.contains("eye.y - head.y > 3.0"), "the shader holds the same rule");
    }

    #[test]
    fn a_building_thins_only_where_it_hides_red_and_never_opens() {
        let roof = |t: f32, side: f32| amount(EYE, HEAD, on_line(t, side, 2.6), 1., true, false);
        // In his way: thinned, but see-through, not open.
        let hiding = roof(0.5, 0.);
        assert!(hiding > 0.3 && hiding <= BUILDING_MOST + 1e-4, "{hiding}");
        // Beside him: a house a tile and a half off the line is not touched (the Route 5 gate's roof and wall).
        assert_eq!(roof(0.5, 1.5), 0., "a house beside RED stays whole");
        assert!(roof(0.5, 0.9) < hiding * 0.4, "the strip's edge thins little: {}", roof(0.5, 0.9));
        // Behind him (past his head) and between the camera and nothing (at the eye): not touched.
        assert_eq!(roof(1.1, 0.), 0., "behind RED");
        assert_eq!(amount(EYE, HEAD, EYE, 1., true, false), 0., "at the camera's own place");
        // (a roof piece 0.6 under the eye on the line is 0.06 of the way to him: the ramp is half up there, so it thins, rightly)
        assert!(roof(0.0, 0.) > 0. && roof(0.0, 0.) < BUILDING_MOST, "just under the lens on the line: partly thinned");
        // A wall's foot at the ground (the fade starts 1.2 under his head) is nearly untouched.
        assert!(amount(EYE, HEAD, on_line(0.5, 0., 0.0), 1., true, false) < 0.05);
        assert_eq!(amount(EYE, HEAD, on_line(0.5, 0., -0.5), 1., true, false), 0.);
        // A tree on the same line thins more than a house (the old rule: up to 0.85) and has the wider strip.
        let tree = amount(EYE, HEAD, on_line(0.5, 0., 2.6), 1., false, false);
        assert!(tree > hiding && tree <= SCENERY_MOST + 1e-4);
        assert!(amount(EYE, HEAD, on_line(0.5, 1.2, 2.6), 1., false, false) > 0.1, "a tree a tile off the line still thins");
        // A piece level with the camera, close to it: a bush is cleared whole, a house is not.
        let near_eye = [EYE[0] + 1.5, EYE[1], EYE[2]];
        assert!(amount(EYE, HEAD, near_eye, 1., false, false) > 0.9);
        assert_eq!(amount(EYE, HEAD, near_eye, 1., true, false), 0., "a building is never cleared whole");
        // D-1146: the building he has just come out of, with the eye inside it, is cleared near the eye as leaves are; a leaf's answer is the same.
        assert!(amount_with(EYE, HEAD, near_eye, 1., true, false, true) > 0.99, "the came-out building's piece at the lens is cleared whole");
        assert!(amount_with(EYE, HEAD, on_line(0.5, 0., 2.6), 1., true, false, false) <= BUILDING_MOST, "without the flag a building thins at most 0.6");
        assert!(amount_with(EYE, HEAD, [EYE[0], EYE[1], EYE[2] - 4.], 1., true, false, true) < 0.01, "4 m from the eye it stays");
        assert_eq!(amount_with(EYE, HEAD, near_eye, 1., false, true, true), amount(EYE, HEAD, near_eye, 1., false, true), "leaves are unchanged by the flag");
        // Indoors the fade is off.
        assert_eq!(amount(EYE, HEAD, on_line(0.5, 0., 2.6), 0., true, false), 0.);
    }

    /// Diglett's Cave north entrance (6, 3), read from the made files: RED stands in the pit (floor -0.12, head 1.03) and the cave gate (`cavegate01_*`, marked
    /// `building`) stands south of him, x 1.8 to 6.2, z 3.6 to 7.5, up to 2.64: on the line from a camera behind him. In a cave the sky is closed, so the rock round it
    /// thins whole; the gate took a house's narrow strip and its 0.6 cap and lay over him.
    #[test]
    fn a_cave_gate_thins_like_the_rock_round_it_and_a_house_under_the_sky_does_not() {
        let (head, eye) = ([6., 1.03, 3.], [6., 3.2, 7.]);
        // A gate piece half way along the line and 0.8 beside it (the gate's east end is 0.2 past RED's column): outside a house's strip (0.77), inside the rock's (1.7).
        let on = [head[0] + 0.5 * (eye[0] - head[0]) + 0.8, head[1] + 0.5 * (eye[1] - head[1]), head[2] + 0.5 * (eye[2] - head[2])];
        let piece = |most: f32| amount(eye, head, on, 1., house_strip(true, most), false);
        assert!(house_strip(true, 0.85), "a house under the open sky keeps its strip and its 0.6");
        assert!(!house_strip(true, 1.), "a map closed over has no house: its marked pieces are a cave's gate");
        assert!(!house_strip(false, 0.85));
        assert!(piece(1.) > 0.5, "the gate 0.8 beside the line thins in a cave: {}", piece(1.));
        assert_eq!(piece(0.85), 0., "under the sky the same piece 0.8 beside the line is a house beside him: whole");
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        let line = shader.lines().find(|l| l.contains("let house = ")).expect("the shader names the house rule");
        assert!(line.contains("building && fade_data.f.x < 1.0"), "the shader keeps a house's strip and cap only under an open sky: {line}");
    }

    /// D-862 (#828): leaves (a hedge row, a plant: the importer's `foliage` mark) in front of the lens are cleared whole at any height, a
    /// row BELOW the eye included; other scenery below the eye there is only thinned by the line rule; leaves far from the eye are untouched; indoors the fade is off.
    #[test]
    fn leaves_are_cleared_at_the_lens_below_the_eye_and_other_scenery_is_not() {
        let hedge = [EYE[0] + 1.0, EYE[1] - 1.2, EYE[2]];
        assert!(amount(EYE, HEAD, hedge, 1., false, true) > 0.99, "a hedge row at the lens is cleared whole");
        assert!(amount(EYE, HEAD, hedge, 1., false, false) < 0.5, "a low thing there only thins by the line rule, never whole");
        let far = [EYE[0] + 4.0, EYE[1] - 1.2, EYE[2]];
        assert_eq!(amount(EYE, HEAD, far, 1., false, true), 0., "leaves 4 m from the eye stay");
        assert_eq!(amount(EYE, HEAD, hedge, 0., false, true), 0., "indoors the fade is off");
    }

    /// An object of an outdoor map as world.json holds it (the raw file: a load drops the ones FireRed hides behind a flag).
    fn object(map: &str, script: &str) -> [f32; 3] {
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(crate::game_data("world.json")).unwrap()).unwrap();
        let m = raw["maps"].as_array().unwrap().iter().find(|m| m["id"] == map).unwrap().clone();
        let npc = m["npcs"].as_array().unwrap().iter().find(|n| n["script"] == script).unwrap_or_else(|| panic!("{map}: no {script}")).clone();
        [npc["at"][0].as_f64().unwrap() as f32, 1.15, npc["at"][1].as_f64().unwrap() as f32]
    }

    /// Cerulean's Rocket grunt stands behind the burgled house and Route 16's SNORLAX behind a tree of the row south: RED four tiles to the side of each, the game's
    /// camera (4.6 long, 0.42 up, from the south). What stands on the line to them, one row south of them, is not on RED's line and stayed; now it gives way.
    #[test]
    fn what_hides_cerulean_s_grunt_and_route_16_s_snorlax_gives_way_as_for_red() {
        for (map, script, building) in [("cerulean", "CeruleanCity_EventScript_Grunt", true), ("route16", "Route16_EventScript_Snorlax", false)] {
            let them = object(map, script);
            let red = [them[0] - 4., 1.15, them[2]];
            let eye = [red[0], red[1] + 4.6 * 0.42f32.sin(), red[2] + 4.6 * 0.42f32.cos()];
            // three quarters of the way from the eye to their head: a roof or a crown about a row south of them
            let between = [0, 1, 2].map(|k| eye[k] + (them[k] - eye[k]) * 0.75);
            assert!(between[2] > them[2] + 0.5, "{map}: it stands south of them: {between:?}");
            assert!(amount(eye, red, between, 1., building, false) < 0.05, "{map}: RED's own line leaves it");
            let near = others(red, &[them]);
            assert_eq!(near, vec![them], "{map}");
            let gone = amount_all(eye, red, &near, between, 1., building, false);
            let most = if building { BUILDING_MOST } else { SCENERY_MOST };
            assert!(gone > 0.3 && gone <= most + 1e-4, "{map}: it gives way as for RED, never past {most}: {gone}");
            // a piece past them, to the north, is left, and indoors (strength 0) nothing is taken
            let behind = [them[0], 1.6, them[2] - 1.5];
            assert_eq!(amount_all(eye, red, &near, behind, 1., building, false), amount(eye, red, behind, 1., building, false), "{map}");
            assert_eq!(amount_all(eye, red, &near, between, 0., building, false), 0., "{map}");
        }
    }

    #[test]
    fn all_in_view_are_looked_at_and_the_shader_looks_at_as_many() {
        let red = [10., 1.15, 10.];
        let heads: Vec<[f32; 3]> = [6., 1., 3., 2., 5., 20.].iter().map(|d| [10. + d, 1.15, 10.]).collect();
        assert_eq!(others(red, &heads).iter().map(|h| h[0] - 10.).collect::<Vec<_>>(), vec![1., 2., 3., 5., 6.]);
        // BUG-a5b2d00c: the most people any outdoor map has within 7 cells of a walked cell is 11 (Three Island): none is left out
        let crowd: Vec<[f32; 3]> = (0..11).map(|i| [10. + 0.6 * i as f32, 1.15, 10.]).collect();
        assert_eq!(others(red, &crowd).len(), 11);
        assert!(others(red, &[[10., 1.15, 18.]]).is_empty());
        let shader = include_str!("../shaders/letsgo_field.wgsl").replace("\r\n", "\n");
        assert!(shader.contains(&format!("others: array<vec4<f32>, {OTHERS_MOST}>")) && shader.contains(&format!("i < {OTHERS_MOST}u")));
        let lowered = include_str!("../shaders/letsgo_lowered.wgsl").replace("\r\n", "\n");
        assert!(lowered.contains(&format!("others: array<vec4<f32>, {OTHERS_MOST}>")) && lowered.contains(&format!("i < {OTHERS_MOST}u")), "both shaders look at as many as the Rust list holds");
    }
}

/// A made zone is one model: what hides RED on it gives way inside one round window about him.
pub const WINDOW_RADIUS: f32 = 1.5;

/// How far the fade thins the point `p` of a made zone, 0 to 1, as the camera at `eye` sees RED's `head`.
pub fn window(eye: [f32; 3], head: [f32; 3], p: [f32; 3]) -> f32 {
    // The ground about his feet and under them hides nothing.
    if p[1] <= head[1] - 1.0 {
        return 0.;
    }
    let line = [head[0] - eye[0], head[1] - eye[1], head[2] - eye[2]];
    let rel = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
    let long = (line[0] * line[0] + line[1] * line[1] + line[2] * line[2]).sqrt().max(1e-4);
    let along = (rel[0] * line[0] + rel[1] * line[1] + rel[2] * line[2]) / long;
    if along <= 0. || along >= long - 0.4 {
        return 0.;
    }
    let square = rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2] - along * along;
    // How far from him it is in the picture, in tiles at his distance.
    let aside = square.max(0.).sqrt() * long / along;
    let t = ((aside - 0.85 * WINDOW_RADIUS) / (0.15 * WINDOW_RADIUS)).clamp(0., 1.);
    1. - t * t * (3. - 2. * t)
}

#[cfg(test)]
mod window_tests {
    use super::*;

    /// BUG-5b16e644: a building of one model faded in a ragged half. Everything of it that lies over RED in the picture gives way alike,
    /// however far before him it stands; what is beside the window, behind him or the ground under him stays whole.
    #[test]
    fn a_made_zone_gives_way_in_one_even_round_window_about_the_player() {
        let (eye, head) = ([0., 9., 9.], [0., 1.15, 0.]);
        // A point on the screen `aside` tiles from his head, `part` of the way from the eye to him.
        let at = |part: f32, aside: f32| [aside * part, 9. + (1.15 - 9.) * part, 9. - 9. * part];
        for part in [0.35, 0.6, 0.85] {
            assert_eq!((window(eye, head, at(part, 0.)), window(eye, head, at(part, 1.2))), (1., 1.), "inside the window, {part} of the way");
            assert_eq!(window(eye, head, at(part, 1.6)), 0., "outside it, {part} of the way");
        }
        assert_eq!(window(eye, head, at(1.2, 0.)), 0., "behind him");
        assert_eq!(window(eye, head, [0., 0.05, 1.]), 0., "the ground before his feet");
    }
}
