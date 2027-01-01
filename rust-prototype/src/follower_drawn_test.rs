//! A follower stands where its leader is drawn, and a model's timed side swing keeps one facing (BUG-5e1a7c98: BONEMERANG's
//! rings flew alone while the bone swung out past them, and the bone came back on the side it went out).
use super::*;

/// The user at the origin facing +z, the foe 4 m on facing back; a size is asked as node `SIZE`.
fn anchor(who: usize, node: u32) -> Anchor {
    match (who, node) {
        (_, n) if n & SIZE != 0 => Anchor { pos: [0., 2., 0.], yaw: 0. },
        (1, _) => Anchor { pos: [0., 0., 4.], yaw: std::f32::consts::PI },
        _ => Anchor { pos: [0.; 3], yaw: 0. },
    }
}

fn made(model: &str, steps: &str, follow: &str) -> Made {
    Made::parse(&format!(
        r#"{{"format":1,"move":{{"rate":30,"end":100,"steps":[
        {{"at":0,"to":100,"do":"model","handle":19,"file":"m"{model}}},
        {{"at":0,"to":0,"do":"model_place","handle":19,"who":0,"node":2,"pos":[0,0,0]}},
        {{"at":0,"to":100,"do":"particle","handle":1,"file":"f"}},
        {{"at":0,"to":100,"do":"particle_follow_model","handle":1,"model":19,"on_pos":1,"offset":[0,0,0]{follow}}}{steps}]}},
      "files":{{"f":[{{"count":1,"every":100,"duration":1,"life":100,"size":[50,50,50],"follows":true}}]}},"models":{{"m":"m.glb"}}}}"#
    ))
    .expect("the made-up move reads")
}

fn both(m: &Made, frame: f32) -> ([f32; 3], [f32; 3]) {
    (m.models(frame, anchor)[0].pos, m.sprites(frame, anchor).remove(0).pos)
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 1e-3)
}

#[test]
fn a_follower_goes_with_its_leader_s_shake() {
    let m = made("", r#",{"at":0,"to":100,"do":"model_shake","handle":19,"srate":100,"erate":100,"axis":0}"#, "");
    let (model, ring) = both(&m, 0.);
    assert!(near(model, [1., 0., 0.]) && near(ring, model), "the bone at {model:?}, its ring at {ring:?}");
}

#[test]
fn a_follower_stands_by_a_leader_sized_by_the_foe() {
    // the foe 2 m, the model 1 m of its own and drawn as tall as the foe: its way from the place's point is doubled, a point of it too
    let m = made(r#","of_body":1.0,"tall":1.0"#, "", r#","point":[[0,50,0]]"#);
    let moved = made(r#","of_body":1.0,"tall":1.0"#, r#",{"at":0,"to":0,"do":"model_place","handle":19,"who":0,"node":2,"pos":[0,0,100]}"#, "");
    let (model, ring) = both(&moved, 10.);
    assert!(near(model, [0., 0., 2.]) && near(ring, model), "the model at {model:?}, its ring at {ring:?}");
    let (model, ring) = both(&m, 10.);
    assert!(near(ring, [model[0], model[1] + 1., model[2]]), "a point half a metre up the model, drawn twice as large: {ring:?} over {model:?}");
}

/// A READING (second reader, by Let's Go's strip: out at the right, back at the left over the user): the swing is sideways of the
/// foe's facing all along, whoever the model's last place was told by.
#[test]
fn a_timed_side_swing_keeps_the_foe_s_facing_and_a_jitter_its_own() {
    let swing = |phase: &str, axis: u32| made("", &format!(r#",{{"at":0,"to":100,"do":"model_shake","handle":19,"srate":100,"erate":100,"axis":{axis}{phase}}}"#), "");
    let (model, ring) = both(&swing(r#","sdec":0,"edec":0.5"#, 0), 50.);
    assert!(near(model, [-1., 0., 0.]) && near(ring, model), "out, the user's place told last: {model:?}, {ring:?}");
    let (model, _) = both(&swing("", 2), 0.);
    assert!(near(model, [1., 0., 0.]), "an x jitter of no phase, in its place's facing: {model:?}");
}
