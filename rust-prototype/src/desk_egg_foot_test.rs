//! BUG-5e1a7c79: one clean foot under the egg's case. The desk model has a game console under it (`bm_switch01_01`, 0.04 high); its
//! tray's violet corners stood out of the round gold foot on three sides.
use super::*;
use super::tests::parts;

/// The console's own outline (x, z in the game's coordinates), read from the room's model.
const CONSOLE: [[f32; 2]; 13] = [[4.400, 22.027], [4.488, 21.871], [4.512, 21.849], [4.529, 21.844], [4.561, 21.851], [5.018, 22.115],
    [5.044, 22.156], [5.037, 22.189], [4.956, 22.329], [4.915, 22.356], [4.883, 22.349], [4.426, 22.085], [4.400, 22.044]];

/// Whether the triangle lies over or under the point, seen from above.
fn over(at: Vec2, t: &[Vec3; 3]) -> bool {
    let [a, b, c] = t.map(|p| Vec2::new(p.x, p.z));
    let side = |p: Vec2, q: Vec2| (q - p).perp_dot(at - p);
    let (x, y, z) = (side(a, b), side(b, c), side(c, a));
    (b - a).perp_dot(c - a).abs() > 1e-8 && ((x >= 0. && y >= 0. && z >= 0.) || (x <= 0. && y <= 0. && z <= 0.))
}

#[test]
fn the_console_lies_whole_inside_the_gold_foot_and_nothing_violet_stands_out_of_it() {
    let gold = Color::srgb(0.99, 0.78, 0.10);
    let violet = Color::srgb(0.47, 0.43, 0.60);
    let all = parts();
    // The foot: the gold that stays low.
    let foot: Vec<&(StandardMaterial, Vec<Vec3>, Vec<[Vec3; 3]>)> = all.iter().filter(|p| p.0.base_color == gold && p.1.iter().all(|v| v.y <= 0.1)).collect();
    let covered = |at: Vec2| foot.iter().flat_map(|p| p.2.iter()).any(|t| over(at, t));
    let here = Vec2::from(CASE_AT);
    for at in CONSOLE.map(Vec2::from) {
        assert!(covered(at - here), "the console's {at} shows past the foot");
    }
    for p in all.iter().filter(|p| p.0.base_color == violet) {
        for v in &p.1 {
            assert!(covered(Vec2::new(v.x, v.z)), "violet stands out of the foot at {v}");
        }
    }
    for v in foot.iter().flat_map(|p| p.1.iter()) {
        let (x, z) = (v.x + CASE_AT[0], v.z + CASE_AT[1]);
        assert!(x <= DESK_BOX[1] && z >= 21.80 && z <= DESK_BOX[3], "off the desk or into the dock: {x} {z}");
        assert!(x > SCREEN_BOX[1], "over the monitor or keyboard: {x}");
    }
}
