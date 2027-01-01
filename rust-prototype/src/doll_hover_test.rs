//! BUG-5e1a7c31: LORELEI's two bird dolls hung over the bookcase: a flyer's idle holds it off the ground its model stands on.
use super::{table, Row};

#[test]
fn a_flyer_s_doll_is_set_down_by_the_lowest_point_of_its_idle() {
    let t = table();
    let key = |graphics| t.row(graphics).and_then(Row::key).expect("a Pokemon's row");
    for (graphics, low) in [("OBJ_EVENT_GFX_PIDGEOT", 0.662), ("OBJ_EVENT_GFX_FEAROW", 0.847)] {
        let drop = t.doll_drop(key(graphics), 0.12);
        assert!((drop - low * 0.12).abs() < 1e-4, "{graphics}: {drop}");
    }
    assert_eq!(t.doll_drop(key("OBJ_EVENT_GFX_NIDORAN_F"), 0.5), 0., "one that stands is left where it is");
}
