//! A sitter whose loop holds the waist aside of the model's axis is taken back by it, turned as he faces (BUG-5e1a7c80).
use super::{hips_off, model_from_entry};

#[test]
fn the_waist_s_own_shift_turns_with_the_sitter_and_is_read_from_the_manifest() {
    let near = |a: (f32, f32), b: (f32, f32)| assert!((a.0 - b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5, "{a:?} {b:?}");
    // 0.1 to the model's -x and 0.2 behind it: the shift that puts the waist back over the feet's point
    near(hips_off([-0.1, -0.2], (0, 1)), (0.1, 0.2));      // facing south, the model's own way
    near(hips_off([-0.1, -0.2], (0, -1)), (-0.1, -0.2));
    near(hips_off([-0.1, -0.2], (1, 0)), (0.2, -0.1));
    near(hips_off([-0.1, -0.2], (-1, 0)), (-0.2, 0.1));
    let made = model_from_entry(&serde_json::json!({"key": "s", "file": "models/s/s.glb", "sit_waist_aside_m": [-0.095, -0.209], "scale": 2.0}));
    near((made.sit_waist_aside_m[0], made.sit_waist_aside_m[1]), (-0.19, -0.418));
    assert_eq!(model_from_entry(&serde_json::json!({"key": "s", "file": "models/s/s.glb"})).sit_waist_aside_m, [0., 0.]);
}
