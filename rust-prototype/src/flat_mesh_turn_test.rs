//! A flat mesh born by chance about z is laid, then turned Y, Z, X (BUG-5e1a7c94: SKY ATTACK's rings never tipped over 30 degrees).
//! The second reader's figures, by the vertex program of ew143's ring run with known angles.
use super::*;

#[test]
fn a_flat_mesh_turned_about_x_and_z_tips_as_the_program_has_it() {
    let thirty = std::f32::consts::FRAC_PI_6;
    for y in [0.0_f32, 1.0, 2.5] {
        let made = Made::parse(&format!(
            r#"{{"format":1,"move":{{"rate":30,"end":60,"steps":[{{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}}]}},"files":{{"f":[
            {{"count":1,"every":100,"duration":1,"life":60,"size":[50,50,50],"draw":"flat","turn3":[[{thirty},0],[{y},0],[{thirty},0.000001]],
              "mesh":{{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}}}}]}}}}"#
        ))
        .expect("the made-up move reads");
        let s = made.sprites(5., |_, _| Anchor { pos: [0.; 3], yaw: 0. }).remove(0);
        // (the mesh lies in its own x and y: its z is the ring's upright once laid)
        let up = tilted([0., 0., 1.], s.turn3.expect("born turned"));
        assert!((up[0].abs() - 0.5).abs() < 1e-3 && (up[1] - 0.75).abs() < 1e-3 && (up[2] - 0.433).abs() < 1e-3, "y {y}: {up:?}");
    }
}
