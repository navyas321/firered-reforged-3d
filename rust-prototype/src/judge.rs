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

/// The most an IV can be (31, the JUDGE's Best).
pub const IV_LIMIT: u8 = 31;

/// What the SKILLS chart draws (JE-3a, D-1003): the IVs out of 31 while the JUDGE words are shown, the EVs out of 252 otherwise. The
/// words are IVs, so a chart of EVs beside them would contradict them on one screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chart {
    Ev,
    Iv,
}

impl Chart {
    /// The chart for the page: the IVs while the JUDGE is shown, else the EVs.
    pub fn of(judge_shown: bool) -> Chart {
        if judge_shown { Chart::Iv } else { Chart::Ev }
    }
    /// The small label on the chart saying which it draws.
    pub fn label(self) -> &'static str {
        match self {
            Chart::Ev => "EV",
            Chart::Iv => "IV",
        }
    }
    /// What a spoke at its limit holds: 252 EVs or 31 IVs.
    pub fn limit(self) -> u8 {
        match self {
            Chart::Ev => EV_LIMIT,
            Chart::Iv => IV_LIMIT,
        }
    }
    /// The six values the chart draws, in a Pokemon's stat order.
    pub fn values(self, ivs: [u8; 6], evs: [u8; 6]) -> [u8; 6] {
        match self {
            Chart::Ev => evs,
            Chart::Iv => ivs,
        }
    }
}

/// One spoke of the chart (JE-3, JE-3a): the stat, how far out it reaches (its value of the chart's limit), where it points, and
/// whether the stat is at its limit (the sparkle).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spoke {
    /// The stat's place in a Pokemon's EVs and IVs.
    pub stat: usize,
    /// The stat's EVs or IVs, as the chart draws them.
    pub evs: u8,
    /// 0 to 1: the value of the limit.
    pub reach: f32,
    /// Radians clockwise from straight up.
    pub angle: f32,
    pub at_limit: bool,
}

/// The six spokes of a Pokemon's EVs, in the order they stand round the chart.
pub fn spokes(evs: [u8; 6]) -> [Spoke; 6] {
    spokes_of(evs, EV_LIMIT)
}

/// The six spokes of six values out of `limit` (the EVs of 252 or the IVs of 31), in the order they stand round the chart.
pub fn spokes_of(values: [u8; 6], limit: u8) -> [Spoke; 6] {
    let mut out = [Spoke { stat: 0, evs: 0, reach: 0., angle: 0., at_limit: false }; 6];
    for (k, spoke) in out.iter_mut().enumerate() {
        let stat = CHART_ORDER[k];
        let own = values[stat];
        *spoke = Spoke {
            stat,
            evs: own,
            reach: f32::from(own.min(limit)) / f32::from(limit),
            angle: std::f32::consts::TAU * k as f32 / 6.,
            at_limit: own >= limit,
        };
    }
    out
}

/// The least a spoke reaches when its stat has no EVs, of the ring's radius: the fill is then still a shape you can see.
pub const MIN_REACH: f32 = 0.08;

/// The fill of the chart: six triangles from the centre through each pair of neighbouring spoke tips, all wound the one way
/// (clockwise on a screen whose y runs down), whatever the EVs are: a stat with none reaches `MIN_REACH`, one at the limit the ring.
pub fn fill(evs: [u8; 6], radius: f32) -> [[(f32, f32); 3]; 6] {
    fill_of(evs, EV_LIMIT, radius)
}

/// `fill` for six values out of `limit`.
pub fn fill_of(values: [u8; 6], limit: u8, radius: f32) -> [[(f32, f32); 3]; 6] {
    let s = spokes_of(values, limit);
    let tip = |k: usize| point(s[k].angle, s[k].reach.max(MIN_REACH) * radius);
    let mut out = [[(0., 0.); 3]; 6];
    for (k, t) in out.iter_mut().enumerate() {
        *t = [(0., 0.), tip(k), tip((k + 1) % 6)];
    }
    out
}

/// Twice the signed area of a triangle: positive one way round, negative the other, zero when it has collapsed.
pub fn area2(t: &[(f32, f32); 3]) -> f32 {
    (t[1].0 - t[0].0) * (t[2].1 - t[0].1) - (t[2].0 - t[0].0) * (t[1].1 - t[0].1)
}

/// A triangle as rows `step` tall: each row's left edge, its top and its width, read in the middle of the row. The UI has no polygon,
/// so the fill is these rows laid side by side; the rows of two triangles that share an edge meet on it.
pub fn strips(t: &[(f32, f32); 3], step: f32) -> Vec<(f32, f32, f32)> {
    let top = t.iter().map(|p| p.1).fold(f32::MAX, f32::min);
    let bottom = t.iter().map(|p| p.1).fold(f32::MIN, f32::max);
    let mut rows = Vec::new();
    let mut y = top;
    while y < bottom {
        let at = (y + step / 2.).min(bottom - 1e-3);
        let mut xs = Vec::with_capacity(2);
        for k in 0..3 {
            let (p, q) = (t[k], t[(k + 1) % 3]);
            if (p.1 <= at && at < q.1) || (q.1 <= at && at < p.1) {
                xs.push(p.0 + (at - p.1) * (q.0 - p.0) / (q.1 - p.1));
            }
        }
        if let [a, b] = xs[..] {
            let (lo, hi) = (a.min(b), a.max(b));
            if hi > lo {
                rows.push((lo, y, hi - lo));
            }
        }
        y += step;
    }
    rows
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

    /// JE-3a (D-1003): while the JUDGE words are shown the chart's six values are the IVs out of 31 and the sparkle marks a 31; with the JUDGE
    /// off they are the EVs out of 252, JE-3's chart unchanged; the label names which.
    #[test]
    fn the_chart_draws_the_ivs_under_the_judge_and_the_evs_without_it() {
        let ivs = [31, 0, 15, 31, 30, 1];
        let evs = [252, 4, 0, 252, 100, 8];
        let on = Chart::of(true);
        let off = Chart::of(false);
        assert_eq!((on, off), (Chart::Iv, Chart::Ev));
        assert_eq!(on.values(ivs, evs), ivs);
        assert_eq!(off.values(ivs, evs), evs);
        assert_eq!((on.label(), off.label()), ("IV", "EV"));
        assert_eq!((on.limit(), off.limit()), (31, 252));
        // Each spoke's value is the stat's own, in the order round the chart; the sparkle is a 31 for the IVs and a 252 for the EVs.
        let iv_spokes = spokes_of(on.values(ivs, evs), on.limit());
        let ev_spokes = spokes_of(off.values(ivs, evs), off.limit());
        for k in 0..6 {
            assert_eq!(iv_spokes[k].evs, ivs[CHART_ORDER[k]], "IV spoke {k}");
            assert_eq!(iv_spokes[k].at_limit, ivs[CHART_ORDER[k]] == 31, "IV sparkle {k}");
            assert_eq!(ev_spokes[k].evs, evs[CHART_ORDER[k]], "EV spoke {k}");
            assert_eq!(ev_spokes[k].at_limit, evs[CHART_ORDER[k]] == 252, "EV sparkle {k}");
        }
        assert_eq!(iv_spokes.iter().filter(|s| s.at_limit).count(), 2, "a 30 is not a 31");
        assert_eq!(iv_spokes[0].reach, 1.0);
        assert_eq!(iv_spokes[1].reach, 0.0);
        // The EV chart is the one JE-3 drew: `spokes` and `fill` are the EV chart.
        assert_eq!(spokes(evs), ev_spokes);
        assert_eq!(fill(evs, 100.), fill_of(evs, EV_LIMIT, 100.));
    }

    /// The fill is the whole polygon: six triangles from the centre, every one wound the same way and none collapsed, for any EVs (none,
    /// some, all at the limit, one alone), and the rows that draw them cover the polygon's area.
    #[test]
    fn the_fill_is_six_triangles_wound_one_way_for_any_evs() {
        let radius = 110.;
        let sets: [[u8; 6]; 7] = [[0; 6], [252; 6], [252, 0, 0, 0, 0, 0], [0, 0, 0, 0, 0, 252], [4, 252, 0, 8, 0, 252], [1, 1, 1, 1, 1, 1], [200, 10, 0, 90, 252, 3]];
        for evs in sets {
            let tris = fill(evs, radius);
            assert_eq!(tris.len(), 6);
            let sign = area2(&tris[0]).signum();
            let mut total = 0.;
            for t in &tris {
                assert_eq!(t[0], (0., 0.), "every triangle starts at the centre");
                assert!(area2(t).abs() > 1., "{evs:?}: a triangle collapsed: {t:?}");
                assert_eq!(area2(t).signum(), sign, "{evs:?}: one winding");
                total += area2(t).abs() / 2.;
                let rows: f32 = strips(t, 1.).iter().map(|(_, _, w)| w).sum();
                assert!((rows - area2(t).abs() / 2.).abs() <= area2(t).abs() / 2. * 0.05 + 2., "{evs:?}: the rows cover the triangle ({rows})");
            }
            assert!(total > 100., "{evs:?}: the polygon is visible");
        }
        // Nothing but the limit: the ring's own hexagon (six sides each as long as the radius).
        let tris = fill([252; 6], radius);
        assert!((area2(&tris[0]).abs() / 2. - radius * radius * 3f32.sqrt() / 4.).abs() < 1.);
    }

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
