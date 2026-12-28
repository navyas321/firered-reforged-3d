//! A mesh's picture lies where its file's set says, whole (reports/stat-rise-design-1228.md, BUG-5e1a7ba6).
use super::*;

fn lone(emitter: &str) -> Made {
    Made::parse(&format!(
        r#"{{"format":1,"move":{{"rate":30,"end":100,"steps":[{{"at":0,"to":50,"do":"particle","handle":1,"file":"f"}},
          {{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}}]}},"files":{{"f":[{emitter}]}}}}"#
    ))
    .expect("the made-up move reads")
}

const MESH: &str = r#""mesh":{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]},"life":40,"size":[1,1,1]"#;

fn sprites(m: &Made, frame: f32) -> Vec<Sprite> {
    m.sprites(frame, |_, _| Anchor { pos: [0.; 3], yaw: 0. })
}

#[test]
fn a_clamped_mesh_pictures_place_is_not_folded() {
    let m = lone(&format!(
        r#"{{{MESH},"count":1,"slide":[[1,1,0,0.01]],"slide_at":[[0,-0.7]],"picture":{{"file":"p.png","across":1,"down":1,"frames":1,"wrap":[["clamp","clamp"]]}}}}"#
    ));
    let lie = sprites(&m, 10.).remove(0).lie.expect("a lie");
    assert!((lie[0][3] + 0.6).abs() < 1e-3, "{lie:?}");
}

#[test]
fn each_particle_of_a_mesh_takes_its_own_chance_place() {
    let m = lone(&format!(
        r#"{{{MESH},"count":2,"slide":[[1,1,0,0.03],[4,1,0,0.03]],"slide_chance":[[0,0],[0,1]],"picture":{{"file":"p.png","across":1,"down":1,"frames":1,"second":{{"file":"q.png","across":1,"down":1,"frames":1}},"wrap":[["repeat","repeat"],["mirror","mirror"]]}}}}"#
    ));
    let of = sprites(&m, 10.);
    let [a, b] = [of[0].lie.expect("a lie"), of[1].lie.expect("a lie")];
    assert!((a[1][3] - b[1][3]).abs() > 0.01 && a[0][3] == b[0][3], "{a:?} {b:?}");
}

#[test]
fn a_still_mesh_with_a_start_is_laid_from_it() {
    let m = lone(&format!(r#"{{{MESH},"count":1,"slide_at":[[0,0.6]],"picture":{{"file":"p.png","across":1,"down":1,"frames":1,"wrap":[["clamp","clamp"]]}}}}"#));
    let lie = sprites(&m, 10.).remove(0).lie.expect("a lie");
    assert_eq!(lie[0], [1., 1., 0., 0.6]);
}
