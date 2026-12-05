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

/// How many Zs are rising at once, and how long one takes to rise and fade (seconds).
pub const ZS: usize = 3;
pub const Z_SECONDS: f32 = 3.6;

/// The `n`th Z at `t` seconds: how far through its rise it is (0 to 1), its clearness and its size as a share of the model's height.
/// It comes in softly, holds, and fades out as it reaches the top; the Zs are spread evenly through one rise.
pub fn z_at(t: f32, n: usize) -> (f32, f32, f32) {
    let rise = (t / Z_SECONDS + n as f32 / ZS as f32).rem_euclid(1.0);
    let alpha = (rise / 0.15).min(1.0) * ((1.0 - rise) / 0.35).min(1.0);
    (rise, alpha.clamp(0.0, 1.0), 0.14 + 0.12 * rise)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_sleep_counter_is_asleep() {
        assert!(asleep(1) && asleep(7));
        assert!(!asleep(0) && !asleep(1 << 3) && !asleep(1 << 5));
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
