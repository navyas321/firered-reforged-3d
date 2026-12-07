//! D-583 (owner 12-07): every field move's scene has a real effect, not only the Pokemon moving. This is the rule, with no window: for each of
//! the seven, which bursts play at which frame of the scene (field_move.rs: it comes out over `OUT`, attacks from `ATTACK_AT`, the effect is
//! released at `RELEASE`, it goes back at `BACK_AT`), and where each burst's particles are at any moment. The field draws them
//! (field_fx_draw.rs): a particle is a small piece with a colour, a size and an opacity, nothing else.
use crate::field_move::{ATTACK_AT, BACK_AT, CUT, FLASH, FLY, RELEASE, ROCK_SMASH, STRENGTH, SURF, WATERFALL};

/// What a burst throws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// CUT: a slash arc of pale light across the tree.
    Slash,
    /// CUT: leaves and twigs thrown out as the tree goes.
    Leaf,
    /// ROCK SMASH: grey chunks thrown up and out.
    Chunk,
    /// ROCK SMASH, STRENGTH, FLY: a ring of dust puffs along the ground.
    Dust,
    /// STRENGTH: the ground's thump (the camera shakes; no particles).
    Thump,
    /// SURF: a splash ring and drops on entry.
    Splash,
    /// WATERFALL: spray thrown up and out along the climb.
    Spray,
    /// FLASH: a white bloom that fades into the lit cave.
    Bloom,
    /// FLY: a gust of dust and feathers on take-off and landing.
    Gust,
}

/// One burst: the frame of the scene it starts at, what it throws and how many pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Burst {
    pub at: u32,
    pub kind: Kind,
    pub count: u32,
}

const fn b(at: u32, kind: Kind, count: u32) -> Burst {
    Burst { at, kind, count }
}

const CUT_FX: [Burst; 2] = [b(ATTACK_AT, Kind::Slash, 7), b(ATTACK_AT + 6, Kind::Leaf, 22)];
const ROCK_FX: [Burst; 2] = [b(ATTACK_AT + 4, Kind::Chunk, 16), b(ATTACK_AT + 4, Kind::Dust, 10)];
const STRENGTH_FX: [Burst; 3] = [b(ATTACK_AT, Kind::Dust, 10), b(ATTACK_AT + 8, Kind::Thump, 1), b(RELEASE, Kind::Dust, 8)];
const SURF_FX: [Burst; 2] = [b(ATTACK_AT, Kind::Splash, 18), b(RELEASE, Kind::Splash, 14)];
const WATERFALL_FX: [Burst; 4] = [b(ATTACK_AT, Kind::Spray, 16), b(ATTACK_AT + 12, Kind::Spray, 16), b(RELEASE, Kind::Spray, 16), b(RELEASE + 12, Kind::Spray, 16)];
const FLASH_FX: [Burst; 1] = [b(RELEASE, Kind::Bloom, 1)];
const FLY_FX: [Burst; 2] = [b(ATTACK_AT, Kind::Gust, 14), b(ATTACK_AT + 10, Kind::Gust, 14)];

/// The bursts of field move `k` (the index into FIELD_MOVES); none for a move that is not one of the seven.
pub fn effect(k: usize) -> &'static [Burst] {
    match k {
        CUT => &CUT_FX,
        ROCK_SMASH => &ROCK_FX,
        STRENGTH => &STRENGTH_FX,
        SURF => &SURF_FX,
        WATERFALL => &WATERFALL_FX,
        FLASH => &FLASH_FX,
        FLY => &FLY_FX,
        _ => &[],
    }
}

/// A particle at a moment: where it is from the burst's centre (tiles), how big (tiles), how opaque, and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub offset: [f32; 3],
    pub size: f32,
    pub alpha: f32,
    pub colour: [f32; 3],
}

/// How long a burst's pieces live (seconds).
pub fn life(kind: Kind) -> f32 {
    match kind {
        Kind::Slash => 0.28,
        Kind::Leaf => 0.9,
        Kind::Chunk => 0.8,
        Kind::Dust => 0.7,
        Kind::Thump => 0.35,
        Kind::Splash => 0.7,
        Kind::Spray => 0.8,
        Kind::Bloom => 1.1,
        Kind::Gust => 0.8,
    }
}

/// A stateless dice: the same piece and number always give the same value in [0, 1).
fn dice(k: u32, n: u32) -> f32 {
    let mut x = k.wrapping_mul(0x9E37_79B1) ^ n.wrapping_mul(0x85EB_CA6B).wrapping_add(0x1234_5678);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x & 0xFFFF) as f32 / 65536.
}

/// Piece `k` of a burst of `count` of `kind` `age` seconds after the burst began, or None when it is not alive then.
pub fn piece(kind: Kind, k: u32, count: u32, age: f32) -> Option<Piece> {
    let life = life(kind);
    if !(0. ..=life).contains(&age) || kind == Kind::Thump {
        return None;
    }
    let u = age / life;
    let (a, c, d) = (dice(k, 1), dice(k, 2), dice(k, 3));
    let turn = std::f32::consts::TAU * (k as f32 + a * 0.5) / count.max(1) as f32;
    let (dx, dz) = (turn.cos(), turn.sin());
    let fade = 1. - u * u;
    Some(match kind {
        // A fan of thin light strokes sweeping from upper left to lower right across the tree.
        Kind::Slash => {
            let sweep = (k as f32 / count.max(2) as f32 - 0.5) * 1.6;
            let t = u * 1.4 - 0.2;
            Piece { offset: [sweep + t * 0.9, 0.9 - t * 0.9 - (k % 3) as f32 * 0.07, 0.15], size: 0.09 * (1. - u * 0.5), alpha: (1. - u).clamp(0., 1.), colour: [0.95, 1., 0.85] }
        }
        Kind::Leaf => {
            let sp = 1.2 + c * 1.4;
            Piece { offset: [dx * sp * age + (a - 0.5) * 0.3, 0.7 + 1.6 * age * (0.6 + c) - 2.4 * age * age, dz * sp * age], size: 0.07 + 0.04 * a, alpha: fade, colour: if k % 3 == 0 { [0.45, 0.30, 0.15] } else { [0.30 + 0.2 * a, 0.65 + 0.2 * c, 0.2] } }
        }
        Kind::Chunk => {
            let sp = 1.0 + c * 1.6;
            Piece { offset: [dx * sp * age, 0.3 + (2.6 + a) * age - 6. * age * age, dz * sp * age], size: 0.08 + 0.09 * a, alpha: if u < 0.85 { 1. } else { (1. - u) / 0.15 }, colour: [0.52 + 0.1 * c, 0.5 + 0.08 * c, 0.46] }
        }
        Kind::Dust => {
            let r = 0.15 + 1.1 * u.sqrt() * (0.7 + 0.5 * c);
            Piece { offset: [dx * r, 0.12 + 0.35 * u, dz * r], size: 0.16 + 0.22 * u, alpha: 0.7 * fade, colour: [0.80, 0.74, 0.62] }
        }
        Kind::Thump => return None,
        Kind::Splash => {
            // The first drops are the ring running out along the water; later ones are the drops thrown up and falling back.
            if k % 2 == 0 {
                let r = 0.2 + 1.3 * u;
                Piece { offset: [dx * r, 0.05, dz * r], size: 0.1, alpha: 0.9 * (1. - u), colour: [0.85, 0.95, 1.] }
            } else {
                Piece { offset: [dx * 0.5 * age, (2.2 + a) * age - 6. * age * age, dz * 0.5 * age], size: 0.06 + 0.04 * c, alpha: fade, colour: [0.75, 0.9, 1.] }
            }
        }
        Kind::Spray => {
            let sp = 0.5 + c * 1.1;
            Piece { offset: [dx * sp * age, 0.1 + (2.0 + a * 1.2) * age - 4.5 * age * age, dz * sp * age], size: 0.07 + 0.05 * a, alpha: 0.9 * fade, colour: [0.9, 0.97, 1.] }
        }
        // One big soft sphere of white that grows and fades.
        Kind::Bloom => Piece { offset: [0., 0.8, 0.], size: 1.2 + 6. * u.sqrt(), alpha: 0.85 * (1. - u).powi(2), colour: [1., 1., 0.95] },
        Kind::Gust => {
            let r = 0.2 + 1.8 * u.sqrt() * (0.6 + 0.6 * c);
            Piece { offset: [dx * r, 0.15 + 0.5 * u + a * 0.2, dz * r], size: 0.12 + 0.16 * u, alpha: 0.75 * fade, colour: if k % 4 == 0 { [0.95, 0.95, 0.98] } else { [0.82, 0.76, 0.64] } }
        }
    })
}

/// The camera's shake at `frames` into the scene, in tiles (the thump of STRENGTH: a few quick dips that die away); 0 for any other move.
pub fn shake(k: usize, frames: u32) -> f32 {
    let Some(thump) = effect(k).iter().find(|b| b.kind == Kind::Thump) else { return 0. };
    let t = frames.saturating_sub(thump.at) as f32 / 60.;
    if !(0. ..=life(Kind::Thump)).contains(&t) {
        return 0.;
    }
    0.09 * (1. - t / life(Kind::Thump)) * (t * 70.).sin()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field_move::{TECHNIQUES, FIELD_MOVES};

    /// Every one of the seven field moves has a real effect: bursts that play inside the scene (from the attack to the Pokemon's going
    /// back), the kinds the owner named for each, pieces alive while the burst plays and gone at the end of their life, and the thump that
    /// shakes the camera for STRENGTH alone.
    #[test]
    fn every_field_move_has_its_own_effect_inside_its_scene() {
        let named: [(usize, &[Kind]); 7] = [
            (CUT, &[Kind::Slash, Kind::Leaf]),
            (ROCK_SMASH, &[Kind::Chunk, Kind::Dust]),
            (STRENGTH, &[Kind::Dust, Kind::Thump]),
            (SURF, &[Kind::Splash]),
            (WATERFALL, &[Kind::Spray]),
            (FLASH, &[Kind::Bloom]),
            (FLY, &[Kind::Gust]),
        ];
        assert_eq!(named.len(), TECHNIQUES.len());
        for (k, kinds) in named {
            let bursts = effect(k);
            assert!(!bursts.is_empty(), "{}: no effect", FIELD_MOVES[k].1);
            for kind in kinds {
                assert!(bursts.iter().any(|b| b.kind == *kind), "{}: no {kind:?}", FIELD_MOVES[k].1);
            }
            for burst in bursts {
                assert!(burst.at >= ATTACK_AT && burst.at < BACK_AT + 24, "{}: a burst at frame {} is outside the scene", FIELD_MOVES[k].1, burst.at);
                if burst.kind == Kind::Thump {
                    continue;
                }
                let alive = |age: f32| (0..burst.count).filter(|i| piece(burst.kind, *i, burst.count, age).is_some()).count();
                assert!(alive(life(burst.kind) * 0.3) as u32 >= burst.count.min(1), "{}: {:?} shows nothing", FIELD_MOVES[k].1, burst.kind);
                assert_eq!(alive(life(burst.kind) + 0.01), 0, "{:?} leaves pieces behind", burst.kind);
                for i in 0..burst.count {
                    for step in 0..=20 {
                        if let Some(p) = piece(burst.kind, i, burst.count, life(burst.kind) * step as f32 / 20.) {
                            assert!((0. ..=1.).contains(&p.alpha) && p.size > 0. && p.offset.iter().all(|v| v.is_finite()), "{:?}: {p:?}", burst.kind);
                        }
                    }
                }
            }
            let shakes = (0..BACK_AT + 24).any(|f| shake(k, f) != 0.);
            assert_eq!(shakes, k == STRENGTH, "{}: only STRENGTH's thump shakes the camera", FIELD_MOVES[k].1);
            assert_eq!(shake(k, 0), 0.);
        }
        assert!(effect(99).is_empty());
    }
}
