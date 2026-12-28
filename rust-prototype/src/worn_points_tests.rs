//! A wearing mesh takes its point's alpha before the wear, as its program does (BUG-5e1a7ba6).

#[test]
fn a_wearing_mesh_takes_its_points_alpha_before_the_wear() {
    assert_eq!(super::worn_alpha(0.6, 0.5, 0.4, 1., 1., true), 0.0);
    assert!((super::worn_alpha(0.6, 0.5, 0.4, 1., 1., false) - 0.1).abs() < 1e-6);
    assert!(super::WGSL.contains("t.a * in.color.a - p.first.a"));
}
