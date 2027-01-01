//! Who sits stays on his seat (BUG-5e1a7c80): ROUTE 12's girl, one who wanders in FireRed, walked a step off her stool and sat on the air.
use super::*;

#[test]
fn a_sitter_who_wanders_in_fire_red_stands_still() {
    let person = |id: u16, movement: u8| serde_json::json!({"local_id": id, "at": [id, 0], "elevation": 3, "flag": 0, "movement": movement, "graphics": "", "script": "S", "trainer_type": 0, "trainer_sight": 0});
    let mut map: actors::Map = serde_json::from_value(serde_json::json!({"number": [0, 0], "script": "S", "objects": [person(1, 2), person(2, 2), person(3, 9)], "coords": []})).expect("a map");
    turn(&mut map, None, &HashMap::new(), &["npc:1".to_string(), "npc:3".to_string()]);
    assert_eq!(map.objects.iter().map(|o| o.movement).collect::<Vec<_>>(), [0x08, 2, 9]);
}
