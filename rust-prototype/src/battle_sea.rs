//! Battles at sea on the real water (reports/battle-at-sea-design-1225.md, way C; the owner's yes, D-1823), its steps 1 and 2: who swims, who
//! stays over the water and who stands on a raft, how high each stands, how big a raft is and the raft's one made shape. No battle reads
//! this yet: the sea row and the drawing are the design's later steps.

/// FireRed's type numbers (include/constants/pokemon.h).
pub const FLYING: u8 = 2;
pub const WATER: u8 = 11;
/// A model this far above the ground in any of its three measured stances is in the air.
const AIRBORNE_M: f32 = 0.2;
/// The share of a swimmer's height under the water.
const SWIM_SINK: f32 = 0.4;
/// The share of its height an unmeasured kind over the water is lifted by.
const UNMEASURED_LIFT: f32 = 0.3;
/// A raft's deck over the water, and the raft's thickness under its deck.
pub const DECK_M: f32 = 0.12;
pub const RAFT_THICK_M: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Footing {
    Swims,
    Over,
    Raft,
}

/// What the sorting reads of a kind: FireRed's facts and its model's measures.
#[derive(Clone, Copy, Debug, Default)]
pub struct Kind {
    pub types: [u8; 2],
    pub levitates: bool,
    /// FireRed lets it learn SURF (HM03).
    pub learns_surf: bool,
    /// How high its own idle, field idle and walk are above the ground, metres; 0 where the model was not measured.
    pub float_m: f32,
    pub field_low_m: f32,
    pub walk_low_m: f32,
    /// The model is Let's Go's, whose heights were measured.
    pub measured: bool,
}

/// The first of the design's five lines that fits.
pub fn footing(kind: &Kind) -> Footing {
    if kind.types.contains(&WATER) {
        Footing::Swims
    } else if (kind.types.contains(&FLYING) || kind.levitates) && !kind.measured {
        Footing::Over
    } else if kind.learns_surf && kind.float_m < AIRBORNE_M {
        Footing::Swims
    } else if [kind.float_m, kind.field_low_m, kind.walk_low_m].iter().any(|h| *h >= AIRBORNE_M) {
        Footing::Over
    } else {
        Footing::Raft
    }
}

/// Where a battler's root is, for water at `surface`: `height_m` its drawn height, `bed_m` how far under the surface the bed is where the
/// game knows it, `rider` a model with Let's Go's water-riding idle (LAPRAS and GYARADOS: made with the water line at the root).
pub fn root_y(kind: &Kind, surface: f32, height_m: f32, bed_m: Option<f32>, rider: bool) -> f32 {
    match footing(kind) {
        Footing::Swims if rider => surface,
        Footing::Swims => {
            let sink = bed_m.map_or(SWIM_SINK * height_m, |bed| (SWIM_SINK * height_m).min(bed));
            surface - sink - kind.float_m
        }
        Footing::Over if kind.measured => surface,
        Footing::Over => surface + UNMEASURED_LIFT * height_m,
        Footing::Raft => surface + DECK_M,
    }
}

/// The raft's radius: the model's own turn radius, else 0.45 of its height, held between 0.6 and 2.0 m.
pub fn raft_radius(turn_radius_m: Option<f32>, height_m: f32) -> f32 {
    turn_radius_m.unwrap_or(0.45 * height_m).clamp(0.6, 2.0)
}

/// Where a thing that lies on the ground lies at sea (a mark, the caught ball): just over the water.
pub fn lies_y(surface: f32) -> f32 {
    surface + 0.02
}

/// The raft of radius 1 with its deck at its origin, as plain triangles (this crate has no renderer): the deck's disc and its edge down to
/// the water. One is made into a mesh, shared, and scaled in x and z by `raft_radius`. Positions, normals, indices.
pub fn raft_shape() -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>) {
    const STEPS: u32 = 24;
    let rim: Vec<(f32, f32)> = (0..STEPS).map(|i| (i as f32 / STEPS as f32 * std::f32::consts::TAU).sin_cos()).collect();
    let (mut at, mut normal, mut index) = (vec![[0.0, 0.0, 0.0]], vec![[0.0, 1.0, 0.0]], Vec::new());
    // the deck: the middle and the rim
    for &(s, c) in &rim {
        at.push([c, 0.0, s]);
        normal.push([0.0, 1.0, 0.0]);
    }
    for i in 0..STEPS {
        index.extend([0, 1 + (i + 1) % STEPS, 1 + i]);
    }
    // the edge: the rim again, twice, with its own normals
    let side = at.len() as u32;
    for &(s, c) in &rim {
        at.extend([[c, 0.0, s], [c, -RAFT_THICK_M, s]]);
        normal.extend([[c, 0.0, s], [c, 0.0, s]]);
    }
    for i in 0..STEPS {
        let (a, b) = (side + 2 * i, side + 2 * ((i + 1) % STEPS));
        index.extend([a, b, a + 1, b, b + 1, a + 1]);
    }
    (at, normal, index)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORMAL: u8 = 0;
    const POISON: u8 = 3;
    const GHOST: u8 = 7;
    const ELECTRIC: u8 = 13;
    const DRAGON: u8 = 16;

    fn kind(types: [u8; 2]) -> Kind {
        Kind { types, measured: true, ..Default::default() }
    }

    #[test]
    fn each_kind_swims_stays_over_or_takes_a_raft_by_the_first_line_that_fits() {
        // SQUIRTLE: water. SNORLAX: learns SURF, on the ground. CHARIZARD: learns no SURF, its idle hovers 0.24 m.
        assert_eq!(footing(&kind([WATER, WATER])), Footing::Swims);
        assert_eq!(footing(&Kind { learns_surf: true, ..kind([NORMAL, NORMAL]) }), Footing::Swims);
        assert_eq!(footing(&Kind { float_m: 0.24, ..kind([10, FLYING]) }), Footing::Over);
        // PIDGEY: its battle idle stands, its field idle flies.
        assert_eq!(footing(&Kind { field_low_m: 0.89, walk_low_m: 1.01, ..kind([NORMAL, FLYING]) }), Footing::Over);
        // CROBAT (not measured, flying), and a LEVITATE kind not measured.
        assert_eq!(footing(&Kind { measured: false, ..kind([POISON, FLYING]) }), Footing::Over);
        assert_eq!(footing(&Kind { levitates: true, measured: false, ..kind([GHOST, POISON]) }), Footing::Over);
        // DODRIO and GENGAR: flying or LEVITATE, but their Let's Go models never leave the ground. PIKACHU: a walker.
        assert_eq!(footing(&kind([NORMAL, FLYING])), Footing::Raft);
        assert_eq!(footing(&Kind { levitates: true, ..kind([GHOST, POISON]) }), Footing::Raft);
        assert_eq!(footing(&kind([ELECTRIC, ELECTRIC])), Footing::Raft);
        // DRAGONAIR learns SURF and does not float; a SURF learner whose idle floats goes over the water.
        assert_eq!(footing(&Kind { learns_surf: true, ..kind([DRAGON, DRAGON]) }), Footing::Swims);
        assert_eq!(footing(&Kind { learns_surf: true, float_m: 0.3, ..kind([DRAGON, DRAGON]) }), Footing::Over);
    }

    #[test]
    fn each_stands_at_the_design_s_heights() {
        let swimmer = kind([WATER, WATER]);
        let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-5, "{a} {b}");
        near(root_y(&swimmer, 0.0, 1.0, None, false), -0.40);
        near(root_y(&swimmer, 0.0, 1.0, Some(0.30), false), -0.30);
        // LAPRAS and GYARADOS ride: the water line is at the root, whatever their idle floats.
        near(root_y(&Kind { float_m: 0.5, ..swimmer }, 0.0, 2.5, None, true), 0.0);
        // a water kind whose idle floats is lowered by its float first
        near(root_y(&Kind { float_m: 0.3, ..swimmer }, 0.0, 1.0, None, false), -0.70);
        // GASTLY floats by itself; an unmeasured flier is lifted 3 tenths
        near(root_y(&Kind { float_m: 0.70, ..kind([GHOST, POISON]) }, 0.0, 1.3, None, false), 0.0);
        near(root_y(&Kind { measured: false, ..kind([NORMAL, FLYING]) }, 0.0, 1.0, None, false), 0.30);
        near(root_y(&kind([ELECTRIC, ELECTRIC]), -0.5, 0.4, None, false), -0.38);
    }

    #[test]
    fn what_lies_on_the_ground_lies_on_the_water() {
        assert!((lies_y(-0.50) + 0.48).abs() < 1e-6);
    }

    #[test]
    fn a_raft_is_as_wide_as_its_owner_turns() {
        assert_eq!(raft_radius(None, 0.4), 0.6);
        assert_eq!(raft_radius(Some(1.49), 8.8), 1.49);
        assert_eq!(raft_radius(Some(2.69), 1.7), 2.0);
        let (at, normal, index) = raft_shape();
        let top = at.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        let low = at.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let wide = at.iter().map(|p| p[0].hypot(p[2])).fold(0.0, f32::max);
        assert_eq!((at.len(), normal.len(), index.len()), (73, 73, 216));
        assert!(index.iter().all(|i| (*i as usize) < at.len()));
        // every triangle faces the way its corners' normals say (the deck up, the edge out)
        for t in index.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| at[i as usize]);
            let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
            let face = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let n = normal[t[0] as usize];
            assert!(face[0] * n[0] + face[1] * n[1] + face[2] * n[2] > 0.0, "{t:?} {face:?} {n:?}");
        }
        assert!(top.abs() < 1e-5 && (low + RAFT_THICK_M).abs() < 1e-5 && (wide - 1.0).abs() < 1e-5, "{top} {low} {wide}");
    }
}
