//! A Pokemon let out of its ball plays Let's Go's own landing (ba01_landC01 / ba01_land01) as the ball opens (card send-out-landing).

use super::{Beat, BoxMon, Player};

#[test]
fn a_send_out_asks_for_the_landing_from_the_ball_s_opening_to_its_end_and_not_before() {
    let mon = BoxMon { side: 1, name: "RAICHU".into(), species: "raichu".into(), level: 25, hp: 60, max: 60, status: 0, form: None };
    let mut p = Player::default();
    p.begin(vec![Beat::SendOut(mon.clone(), 4), Beat::Choose, Beat::SendOut(mon, 4), Beat::Choose]);
    let mut seen = Vec::new();
    for _ in 0..4000 {
        p.step(1. / 60., p.waiting_for_button(), false);
        seen.push((p.landing[1], p.inside[1]));
        if p.choosing() {
            break;
        }
    }
    assert!(seen.iter().any(|s| s.0), "it lands");
    assert!(seen.iter().all(|s| !s.0 || s.1 < 1.), "never while still in the ball: {seen:?}");
    let first = seen.iter().position(|s| s.0).unwrap();
    assert!(first > 0, "not from the send-out's start, the ball is still in the hand");
}
