use super::*;

/// The arena's sand patches stayed bright in a darkened field: blended like the veil, they were sorted after it (BUG-5e1a7bec).
#[test]
fn a_blended_ground_layer_is_drawn_before_what_darkens_the_field_and_keeps_its_depth() {
    // the veil's sort bias is none; a view's points are within a few hundred metres of one another
    for priority in 0..=3 {
        let bias = soil_bias(1, AlphaMode::Blend) + priority as f32;
        assert!(bias <= -500., "{bias}");
        assert_eq!(own_offset(bias as i32), 0, "no polygon offset pushes the layer under its ground");
    }
    assert_eq!(soil_bias(1, AlphaMode::Opaque), 0.);
    assert_eq!(soil_bias(0, AlphaMode::Blend), 0.);
    assert_eq!([own_offset(-64), own_offset(8), own_offset(3)], [-64, 8, 3], "water, foam and priorities as they were");
}
