//! The JUDGE and the EV chart (0.18.0, design 0.18.0-shiny-size-aura-judge-pokerus.md JE-1 to JE-3; STATS ST-1, ST-6). Both are
//! Modern's: FireRed never shows an IV or an EV (pokemon_summary_screen.c prints the stats and the nature's name only), so
//! under FireRed original neither exists (`Rules::modern_extras`). Rules only; the Summary draws them (pokemon_screen.rs).
//!
//! The JUDGE is Let's Go's: one word per stat by its IV. The ranges are the ones every source gives (31, 30, 26-29, 16-25, 1-15, 0)
//! and the words are ST-1's. It is OAK's aide in the Route 11 gate who unlocks it (field.rs, the line after the ITEMFINDER's).

/// ST-3: the most one stat can hold of EVs under Modern (FireRed's own limit is 255, pokemon.h MAX_PER_STAT_EVS).
pub const EV_LIMIT: u8 = 252;

/// The word for an IV (ST-1): 31 Best, 30 Fantastic, 26 to 29 Very good, 16 to 25 Pretty good, 1 to 15 Decent, 0 No good.
pub fn word(iv: u8) -> &'static str {
    match iv {
        31.. => "Best",
        30 => "Fantastic",
        26..=29 => "Very good",
        16..=25 => "Pretty good",
        1..=15 => "Decent",
        0 => "No good",
    }
}

/// The SKILLS page's label of each stat, in FireRed's own order of the stats in a Pokemon (HP, Attack, Defense, Speed, Sp. Atk,
/// Sp. Def): where its IV and its EVs are.
pub const STAT_LABELS: [&str; 6] = ["HP", "ATTACK", "DEFENSE", "SPEED", "SP. ATK", "SP. DEF"];

/// The place of the stat a SKILLS label names in a Pokemon's IVs and EVs (None for EXP. POINTS and the like).
pub fn stat_of_label(label: &str) -> Option<usize> {
    STAT_LABELS.iter().position(|l| *l == label)
}

/// The six words of a Pokemon, one per stat in FireRed's order.
pub fn words(ivs: [u8; 6]) -> [&'static str; 6] {
    ivs.map(word)
}

/// Whether the JUDGE button shows (JE-1, JE-2): Modern's rules and OAK's aide in the Route 11 gate has given it.
pub fn unlocked(state: &crate::core::State) -> bool {
    state.rules().modern_extras() && state.events.flag_get(crate::game_flags::id(crate::game_flags::JUDGE_FROM_OAKS_AIDE))
}

/// The aide's line after FireRed's own (JE-2), as a raw script text: its pages are the game's own words.
pub const AIDE_LINE: &str = "Oh, and one more thing!\\pI can show you how good each stat of\\na POKéMON really is.\\pOpen its SKILLS page and press the\\nJUDGE button.";

/// The chart's label of each stat (by its place in a Pokemon's EVs).
pub const CHART_LABELS: [&str; 6] = ["HP", "ATK", "DEF", "SPE", "SPA", "SPD"];

/// The chart's spokes in the order they stand round it, clockwise from the top: HP, Attack, Defense, Speed, Sp. Def, Sp. Atk (the
/// stat's place in a Pokemon's EVs).
pub const CHART_ORDER: [usize; 6] = [0, 1, 2, 3, 5, 4];

/// One spoke of the EV chart (JE-3): the stat, how far out it reaches (its EVs of the 252), where it points, and whether the stat
/// is at its limit (the sparkle).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spoke {
    /// The stat's place in a Pokemon's EVs.
    pub stat: usize,
    pub evs: u8,
    /// 0 to 1: the EVs of the limit.
    pub reach: f32,
    /// Radians clockwise from straight up.
    pub angle: f32,
    pub at_limit: bool,
}

/// The six spokes of a Pokemon's EVs, in the order they stand round the chart.
pub fn spokes(evs: [u8; 6]) -> [Spoke; 6] {
    let mut out = [Spoke { stat: 0, evs: 0, reach: 0., angle: 0., at_limit: false }; 6];
    for (k, spoke) in out.iter_mut().enumerate() {
        let stat = CHART_ORDER[k];
        let own = evs[stat];
        *spoke = Spoke {
            stat,
            evs: own,
            reach: f32::from(own.min(EV_LIMIT)) / f32::from(EV_LIMIT),
            angle: std::f32::consts::TAU * k as f32 / 6.,
            at_limit: own >= EV_LIMIT,
        };
    }
    out
}

/// Where a point `distance` from the centre along `angle` lies, in screen units: x to the right, y down.
pub fn point(angle: f32, distance: f32) -> (f32, f32) {
    (distance * angle.sin(), -distance * angle.cos())
}

/// A bar of thickness `thick` drawn from one point to another: where its middle is, how long it is, and the way it turns
/// (radians, clockwise on a screen whose y runs down, from pointing right): a node `length` wide laid at the middle and turned by
/// that angle draws the line.
pub fn bar(from: (f32, f32), to: (f32, f32)) -> ((f32, f32), f32, f32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    (((from.0 + to.0) / 2., (from.1 + to.1) / 2.), dx.hypot(dy), dy.atan2(dx))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bar from the centre to a spoke's tip is as long as the spoke and turns the way it points.
    #[test]
    fn a_bar_lies_between_its_two_points() {
        let tip = point(spokes([252, 0, 0, 0, 0, 0])[0].angle, 40.);
        let (mid, length, turn) = bar((0., 0.), tip);
        assert!((length - 40.).abs() < 1e-3 && (mid.1 + 20.).abs() < 1e-3 && mid.0.abs() < 1e-3, "up: {mid:?} {length}");
        assert!((turn + std::f32::consts::FRAC_PI_2).abs() < 1e-3, "pointing up is a quarter turn back from right: {turn}");
        let (_, length, turn) = bar((0., 0.), (3., 4.));
        assert!((length - 5.).abs() < 1e-5 && (turn - 4f32.atan2(3.)).abs() < 1e-6);
    }

    /// JE-8: the words for IVs 0, 15 and 31, and the edges of every range (ST-1).
    #[test]
    fn the_judge_names_each_iv_range() {
        assert_eq!([0, 1, 15, 16, 25, 26, 29, 30, 31].map(word), ["No good", "Decent", "Decent", "Pretty good", "Pretty good", "Very good", "Very good", "Fantastic", "Best"]);
        assert_eq!(words([0, 15, 31, 30, 16, 26]), ["No good", "Decent", "Best", "Fantastic", "Pretty good", "Very good"]);
    }

    #[test]
    fn a_skills_label_finds_its_stat() {
        assert_eq!(STAT_LABELS.map(stat_of_label), [Some(0), Some(1), Some(2), Some(3), Some(4), Some(5)]);
        assert_eq!(stat_of_label("EXP. POINTS"), None);
    }

    /// JE-3: each spoke reaches its EVs out of 252; a stat at the limit sparkles; the six stand evenly round the top.
    #[test]
    fn the_chart_reaches_each_stats_evs_out_of_the_limit() {
        let s = spokes([252, 126, 0, 255, 1, 252]);
        assert_eq!(s.map(|x| x.stat), CHART_ORDER);
        assert_eq!(s.map(|x| x.at_limit), [true, false, false, true, true, false]);
        // HP at the top is full; Attack is half; Defense empty; Speed (255: a save of FireRed's own rule) is full and at its limit.
        assert_eq!((s[0].reach, s[1].reach, s[2].reach, s[3].reach), (1., 0.5, 0., 1.));
        let at_limit: Vec<usize> = s.iter().filter(|x| x.at_limit).map(|x| x.stat).collect();
        assert_eq!(at_limit, vec![0, 3, 5]);
        let (x, y) = point(s[0].angle, 100.);
        assert!(x.abs() < 1e-3 && (y + 100.).abs() < 1e-3, "the first spoke points straight up");
        let (x, y) = point(s[3].angle, 100.);
        assert!(x.abs() < 1e-3 && (y - 100.).abs() < 1e-3, "the fourth points straight down");
    }
}
