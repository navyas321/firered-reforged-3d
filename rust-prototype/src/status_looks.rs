//! The status conditions' animations and the trapped turn's, as rows of the same parts a move wears (ML-13).
//!
//! FireRed gives each status condition (gBattleAnims_StatusConditions) and each trapped turn (General_TurnTrap, by the trapping move)
//! its own animation script. `status-looks.json` (tools/gen_status_looks.py, read from those scripts) holds each one's parts; the
//! screen tasks (shakes, colour washes) are `data/move-screen-tasks.json`'s, under the same id. A look of one of these ids plays on the
//! one Pokemon it is for, which is both the user and the target of the row.
use crate::move_looks::Row;
use std::collections::HashMap;
use std::sync::OnceLock;

const FILE: &str = include_str!("../status-looks.json");

/// The id of a trapped turn's look for the move that trapped (AnimTask_GetTrappedMoveAnimId: FIRE SPIN, WHIRLPOOL, CLAMP and SAND
/// TOMB have their own; every other, WRAP and BIND, plays the tendrils).
pub fn trap_id(move_id: &str) -> &'static str {
    match move_id {
        "MOVE_FIRE_SPIN" => "B_ANIM_TURN_TRAP_FIRE_SPIN",
        "MOVE_WHIRLPOOL" => "B_ANIM_TURN_TRAP_WHIRLPOOL",
        "MOVE_CLAMP" => "B_ANIM_TURN_TRAP_CLAMP",
        "MOVE_SAND_TOMB" => "B_ANIM_TURN_TRAP_SAND_TOMB",
        _ => "B_ANIM_TURN_TRAP_BIND",
    }
}

fn rows() -> &'static HashMap<String, Row> {
    static ROWS: OnceLock<HashMap<String, Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let doc: serde_json::Value = serde_json::from_str(FILE).expect("status-looks.json");
        let rows: HashMap<String, Row> = serde_json::from_value(doc["rows"].clone()).expect("status-looks.json's rows");
        for (id, r) in &rows {
            crate::move_looks::check_pieces(id, &r.parts).expect("status-looks.json's parts are in time");
        }
        rows
    })
}

/// The row of a status look's id (`B_ANIM_STATUS_BRN`, `B_ANIM_TURN_TRAP_FIRE_SPIN` ...).
pub fn row(id: &str) -> Option<Row> {
    rows().get(id).cloned()
}

/// Every row (for the kit's warm-up).
pub fn all() -> Vec<Row> {
    rows().values().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every status condition FireRed animates, and the five trapped turns, have a row that plays for a moment of its own, in the
    /// kit's own parts; WRAP and BIND play the tendrils and the four with their own play theirs.
    #[test]
    fn every_status_and_every_trapped_turn_has_a_row() {
        for id in [
            "B_ANIM_STATUS_FRZ", "B_ANIM_STATUS_PSN", "B_ANIM_STATUS_BRN", "B_ANIM_STATUS_SLP", "B_ANIM_STATUS_PRZ", "B_ANIM_STATUS_INFATUATION",
            "B_ANIM_STATUS_CONFUSION", "B_ANIM_STATUS_CURSED", "B_ANIM_STATUS_NIGHTMARE",
        ] {
            let r = row(id).unwrap_or_else(|| panic!("{id}"));
            assert!(r.length >= 30, "{id} is a moment long");
            assert!(crate::move_tasks::turn_count(id) == 1, "{id} has its screen tasks");
            // Only FireRed's poison shows no sprite (a shake and a purple cycle).
            assert_eq!(r.parts.is_empty(), id == "B_ANIM_STATUS_PSN", "{id}");
        }
        for m in ["MOVE_WRAP", "MOVE_BIND", "MOVE_FIRE_SPIN", "MOVE_WHIRLPOOL", "MOVE_CLAMP", "MOVE_SAND_TOMB"] {
            let id = trap_id(m);
            let r = row(id).unwrap_or_else(|| panic!("{m} {id}"));
            assert!(!r.parts.is_empty() && crate::move_tasks::turn_count(id) == 1, "{id}");
        }
        assert_eq!(trap_id("MOVE_WRAP"), trap_id("MOVE_BIND"));
        assert_ne!(trap_id("MOVE_WRAP"), trap_id("MOVE_FIRE_SPIN"));
    }
}
