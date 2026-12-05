//! 0.18.0 part B, wild Pokemon's size and aura (design 0.18.0 SZ-1 to SZ-8), as pure numbers (no renderer): the height scalar a
//! Pokemon is made with, the five classes Let's Go names, the factor a scalar draws and weighs by, the experience a size is worth, and
//! the aura of the largest and the smallest with the sparks that rise from it. The stage and the field only draw what these give.
//!
//! Let's Go's own odds, scale and aura drawing are not known (facts 2.3, 2.4), so the curve and the factors here are the design's own and
//! each sits in ONE place (`roll`, `factor`, `Class::exp_times`), a later helper may replace them from Let's Go's files there.

/// The height scalar of a Pokemon nothing rolled for (a save from before it, a trainer's, a gift): the middle of the AV class.
pub const AVERAGE: u8 = 128;

/// Serde's default for a save from before the scalar: average.
pub fn average() -> u8 {
    AVERAGE
}
/// Serde's skip: an average scalar is not written, so every save of a Pokemon nothing rolled for is as it was.
pub fn is_average(size: &u8) -> bool {
    *size == AVERAGE
}

/// SZ-2: the five classes as Let's Go names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Xs,
    S,
    Av,
    L,
    Xl,
}

impl Class {
    /// XS 0-15, S 16-47, AV 48-207, L 208-239, XL 240-255.
    pub fn of(size: u8) -> Class {
        match size {
            0..=15 => Class::Xs,
            16..=47 => Class::S,
            48..=207 => Class::Av,
            208..=239 => Class::L,
            240..=255 => Class::Xl,
        }
    }
    /// The word the Summary shows beside the height and weight: nothing for AV (SZ-3).
    pub fn word(self) -> Option<&'static str> {
        match self {
            Class::Xs => Some("XS"),
            Class::S => Some("S"),
            Class::Av => None,
            Class::L => Some("L"),
            Class::Xl => Some("XL"),
        }
    }
    /// SZ-5: the experience a wild Pokemon of the class is worth, as numerator and denominator: 1.5 times for S and L, 4 times for XS and
    /// XL (Serebii's capture page, facts 2.3), the same for AV.
    pub fn exp_times(self) -> (u32, u32) {
        match self {
            Class::Av => (1, 1),
            Class::S | Class::L => (3, 2),
            Class::Xs | Class::Xl => (4, 1),
        }
    }
}

/// SZ-5: the experience a defeat or a catch of a wild Pokemon of `size` gives, from the `base` the kind and level give (rounded down).
pub fn exp_for(base: u32, size: u8) -> u32 {
    let (n, d) = Class::of(size).exp_times();
    base.saturating_mul(n) / d
}

/// SZ-3: how much larger or smaller than X57's drawn size (and than its height and weight) a Pokemon of `size` is: 0.80 at 0 to 1.20 at 255,
/// linear. The average scalar is drawn at exactly X57's size, so a Pokemon nothing rolled for is as it always was.
pub fn factor(size: u8) -> f32 {
    permille(size) as f32 / 1000.
}

/// `factor` in thousandths, whole numbers for the height and weight a page writes.
fn permille(size: u8) -> u32 {
    if size == AVERAGE { 1000 } else { 800 + (400 * u32::from(size) + 127) / 255 }
}

/// A height (decimetres) or weight (hectograms) of the kind, as it is for a Pokemon of `size` (rounded to the nearest, at least 1 for a
/// kind that has any).
pub fn scaled(value: u32, size: u8) -> u32 {
    if value == 0 { 0 } else { ((value.saturating_mul(permille(size)) + 500) / 1000).max(1) }
}

/// One step of a 32-bit mixing function (Chris Wellons' "lowbias32"): the same input always gives the same output, any change in the
/// input changes about half the output bits.
fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// SZ-1: a wild Pokemon's height scalar: two dice, 0 to 128 and 0 to 127, added, so the middle is common and the ends are rare (XS and XL
/// come to about 1 in 120 each, S and L about 1 in 16). The dice are read from the Pokemon's own personality and original trainer number
/// (a mixing function, so they are not the nature's or the shiny value's bits) and not from the game's random numbers: making a wild Pokemon
/// takes nothing from the battle's sequence, so FireRed original's draws and every seeded test are as they were.
pub fn roll(personality: u32, ot_id: u32) -> u8 {
    let h = mix(personality ^ mix(ot_id ^ 0x5bd1_e995));
    let (a, b) = (mix(h) % 129, mix(h ^ 0x9e37_79b9) % 128);
    (a + b) as u8
}

/// SZ-4: an aura's colour: red for the largest, blue for the smallest (facts 2.4: red larger, blue smaller).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aura {
    Red,
    Blue,
}

impl Aura {
    /// The colour of its shell, halo and sparks (linear-ish sRGB, bright, to be drawn with light added).
    pub fn rgb(self) -> [f32; 3] {
        match self {
            Aura::Red => [1., 0.22, 0.18],
            Aura::Blue => [0.25, 0.55, 1.],
        }
    }
    /// A paler tint of the same colour for the sparks.
    pub fn spark_rgb(self) -> [f32; 3] {
        let [r, g, b] = self.rgb();
        [r + (1. - r) * 0.45, g + (1. - g) * 0.45, b + (1. - b) * 0.45]
    }
}

/// The aura a Pokemon of `size` carries in the grass: XL red, XS blue, none for the rest (SZ-4).
pub fn aura_of(size: u8) -> Option<Aura> {
    match Class::of(size) {
        Class::Xl => Some(Aura::Red),
        Class::Xs => Some(Aura::Blue),
        _ => None,
    }
}

/// Sparks rising round an aura at once.
pub const SPARKS: usize = 6;
/// Seconds one spark takes to rise from the feet past the head.
pub const SPARK_LIFE_SECS: f32 = 2.6;

/// One rising spark at a moment: its place from the Pokemon's feet in the Pokemon's own heights (x and z across the ground, y up),
/// its size in heights and its opacity (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spark {
    pub offset: [f32; 3],
    pub size: f32,
    pub alpha: f32,
}

/// The sparks at time `t` seconds: each lives `SPARK_LIFE_SECS`, starting a sixth of a life after the one before, winding slowly round the
/// Pokemon as it rises, fading in and out. `phase` (the Pokemon's own number) puts two auras' sparks at different moments.
pub fn sparks(t: f32, phase: u32) -> [Spark; SPARKS] {
    let shift = (phase % 997) as f32 / 997.;
    std::array::from_fn(|k| {
        let life = (t / SPARK_LIFE_SECS + k as f32 / SPARKS as f32 + shift).rem_euclid(1.);
        let angle = (k as f32 / SPARKS as f32 + shift) * std::f32::consts::TAU + life * 2.2;
        let radius = 0.4 + 0.06 * (life * std::f32::consts::TAU).sin();
        Spark {
            offset: [angle.cos() * radius, 0.05 + 1.05 * life, angle.sin() * radius],
            size: 0.1 * (1. - 0.45 * life),
            alpha: (life * std::f32::consts::PI).sin().powf(0.7),
        }
    })
}

/// How far the shell round the Pokemon breathes at time `t`: 0.94 to 1.06 times its size, a slow pulse.
pub fn breathe(t: f32, phase: u32) -> f32 {
    1. + 0.06 * (t * 1.6 + phase as f32 * 0.7).sin()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SZ-2 and SZ-3: the classes' edges are the design's, the drawn factor runs 0.80 to 1.20 and the average is exactly 1.
    #[test]
    fn the_classes_and_the_factor_are_the_designs() {
        let edges = [(0, Class::Xs), (15, Class::Xs), (16, Class::S), (47, Class::S), (48, Class::Av), (207, Class::Av), (208, Class::L), (239, Class::L), (240, Class::Xl), (255, Class::Xl)];
        for (size, class) in edges {
            assert_eq!(Class::of(size), class, "scalar {size}");
        }
        assert_eq!((factor(0), factor(255), factor(AVERAGE)), (0.8, 1.2, 1.));
        assert!((factor(250) - 1.192).abs() < 1e-3, "the scalar 250 of SZ-8 is drawn 1.19 times");
        let all: Vec<f32> = (0..=255u8).map(factor).collect();
        assert!(all.windows(2).all(|w| w[1] >= w[0]), "a larger scalar is never a smaller Pokemon");
        // A page's height and weight scale the same way, and a whole number of tenths stays whole.
        assert_eq!((scaled(10, 255), scaled(10, 0), scaled(10, AVERAGE), scaled(9999, AVERAGE)), (12, 8, 10, 9999));
        assert_eq!(scaled(0, 255), 0);
    }

    /// SZ-1: the roll is the same for the same Pokemon, reaches both ends and keeps them rare: most are AV, an XS or XL is under 2 in a hundred.
    #[test]
    fn the_roll_keeps_the_ends_rare() {
        assert_eq!(roll(0x1234_5678, 7), roll(0x1234_5678, 7));
        let mut counts = [0u32; 5];
        let total = 50_000u32;
        for i in 0..total {
            let class = Class::of(roll(i.wrapping_mul(2_654_435_761), 0xBEEF));
            counts[class as usize] += 1;
        }
        let [xs, s, av, l, xl] = counts;
        assert!(xs > 0 && xl > 0, "both ends happen");
        assert!(xs * 50 < total && xl * 50 < total, "XS {xs} and XL {xl} are rare");
        assert!(av * 10 > total * 8, "AV {av} is the common one");
        assert!(s > xs && l > xl, "S {s} and L {l} are likelier than the ends");
    }

    /// SZ-5: S and L give 1.5 times, XS and XL 4 times, AV the plain experience.
    #[test]
    fn experience_by_class() {
        assert_eq!((exp_for(100, AVERAGE), exp_for(100, 30), exp_for(100, 220), exp_for(100, 5), exp_for(100, 250)), (100, 150, 150, 400, 400));
        assert_eq!(exp_for(31, 30), 46, "rounded down");
    }

    /// SZ-4: XL red, XS blue, the rest none; the sparks stay near the Pokemon, rise from its feet past its head and fade at both ends.
    #[test]
    fn the_aura_is_red_for_the_largest_and_blue_for_the_smallest() {
        assert_eq!((aura_of(250), aura_of(3), aura_of(30), aura_of(220), aura_of(AVERAGE)), (Some(Aura::Red), Some(Aura::Blue), None, None, None));
        for i in 0..200 {
            for spark in sparks(i as f32 * 0.07, 11) {
                assert!(spark.offset[1] >= 0. && spark.offset[1] <= 1.2, "{spark:?}");
                assert!(spark.offset[0].hypot(spark.offset[2]) < 0.5, "{spark:?}");
                assert!((0. ..=1.).contains(&spark.alpha) && spark.size > 0., "{spark:?}");
            }
        }
        assert!(breathe(0.3, 5) > 0.93 && breathe(0.3, 5) < 1.07);
    }
}
