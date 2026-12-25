//! A Pokemon asleep in battle looks asleep (0.17.2): its eyes shut, a resting motion, and Let's Go's own Z rising over it. Pure numbers
//! here (no renderer); `models.rs` draws them.
//!
//! What Let's Go's files give (checked over the 151 packs): the eye clip `eye01` steps each eye material's colour translate through the
//! eight cells of its eye sheet, and the cell held at frames 20 to 29 is the closed lid in every sheet looked at (tools/letsgo/eye_steps.py
//! writes the difference as `eye_closed` into the eye material's extras); `kw21_sleepA` (19 kinds) and `kw20_drowseA` (79 kinds) are the
//! resting motions the packs hold, none for a battler, so a kind with neither idles slowly; the Z is the picture of the status effect
//! `es001_nemuri` (tools/letsgo/import_letsgo_pokemon.py writes it as models/sleep_z.png).

/// FireRed's sleep status: the three bits of the counter (battle.rs SLEEP).
pub fn asleep(status: u32) -> bool {
    status & 0x7 != 0
}

/// The speed a kind with no resting motion idles at while it sleeps.
pub const SLOW_IDLE: f32 = 0.35;

/// The plain blink (2.0.0): an awake Pokemon shuts its eyes, by the same closed step, this long (seconds) ...
pub const BLINK_SECONDS: f32 = 0.1;
/// ... once in every stretch of this many seconds, at a place in its first half drawn from `seed`: so 2 to 6 seconds lie between two blinks
/// and no two Pokemon keep time.
pub const BLINK_EVERY: f32 = 4.;

/// Whether a Pokemon of `seed` has its eyes shut for a blink at `t` seconds.
pub fn blinking(t: f32, seed: u64) -> bool {
    blink_since(t, seed).is_some()
}

/// How far into a blink a Pokemon of `seed` is at `t` seconds; None between two blinks.
pub fn blink_since(t: f32, seed: u64) -> Option<f32> {
    let turn = (t / BLINK_EVERY).floor();
    // splitmix64 of the seed and the stretch: a number in 0..1.
    let mut x = seed.wrapping_add((turn as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    let at = ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32;
    let since = t - (turn + at * 0.5) * BLINK_EVERY;
    (0. ..BLINK_SECONDS).contains(&since).then_some(since)
}

/// How many Zs are rising at once, and how long one takes to rise and fade (seconds).
pub const ZS: usize = 3;
pub const Z_SECONDS: f32 = 3.6;

/// The `n`th Z at `t` seconds: how far through its rise it is (0 to 1), its clearness and its size as a share of the model's height.
/// It comes in softly, holds, and fades out as it reaches the top; the Zs are spread evenly through one rise.
pub fn z_at(t: f32, n: usize) -> (f32, f32, f32) {
    let rise = (t / Z_SECONDS + n as f32 / ZS as f32).rem_euclid(1.0);
    let alpha = (rise / 0.15).min(1.0) * ((1.0 - rise) / 0.35).min(1.0);
    (rise, alpha.clamp(0.0, 1.0), 0.2 + 0.1 * rise)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_sleep_counter_is_asleep() {
        assert!(asleep(1) && asleep(7));
        assert!(!asleep(0) && !asleep(1 << 3) && !asleep(1 << 5));
    }

    /// The times a Pokemon of `seed` begins to blink in the first `secs` seconds, looked at 60 times a second.
    fn blinks(seed: u64, secs: u32) -> Vec<f32> {
        let shut = |f: u32| blinking(f as f32 / 60., seed);
        (0..secs * 60).filter(|&f| shut(f) && (f == 0 || !shut(f - 1))).map(|f| f as f32 / 60.).collect()
    }

    #[test]
    fn a_blink_is_short_comes_every_two_to_six_seconds_and_no_two_keep_time() {
        for seed in [1u64, 2, 77, u64::MAX] {
            let times = blinks(seed, 400);
            let gaps: Vec<f32> = times.windows(2).map(|w| w[1] - w[0]).collect();
            assert!(gaps.len() > 90 && gaps.iter().all(|g| (1.95..6.05).contains(g)), "{seed}: {gaps:?}");
            assert!(gaps.iter().any(|g| *g < 3.) && gaps.iter().any(|g| *g > 5.), "at random, not at a beat: {seed}");
            let shut = (0..400 * 60).filter(|&f| blinking(f as f32 / 60., seed)).count() as f32 / times.len() as f32;
            assert!((5.0..7.0).contains(&shut), "about a tenth of a second shut: {shut} frames");
        }
        assert_ne!(blinks(1, 60), blinks(2, 60));
    }

    #[test]
    fn the_zs_are_spread_through_one_rise_and_fade_at_both_ends() {
        let rises: Vec<f32> = (0..ZS).map(|n| z_at(0.0, n).0).collect();
        assert!(rises.windows(2).all(|w| w[1] < w[0] || (w[0] - w[1]).abs() > 0.3), "{rises:?}");
        for n in 0..ZS {
            for k in 0..100 {
                let (rise, alpha, size) = z_at(k as f32 * 0.1, n);
                assert!((0.0..=1.0).contains(&rise) && (0.0..=1.0).contains(&alpha) && size > 0.0);
            }
        }
        assert!(z_at(0.0, 0).1 < 0.05, "a Z begins clear");
        assert!(z_at(Z_SECONDS * 0.99, 0).1 < 0.1, "and ends clear");
    }
}
