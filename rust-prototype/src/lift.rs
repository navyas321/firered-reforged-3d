//! The lifts (R-4): the Celadon Dept. Store's and the Rocket Hideout's, one mechanism. FireRed's lift has one door pair that
//! leads to the DYNAMIC warp (`Game::dynamic_warp`): the way in sets it to the floor the player came from (Game::arrive),
//! the lift's script sets it to the floor he chose (`setdynamicwarp`), and the doors take him there. The specials that read it are here
//! (field_specials.c GetElevatorFloor, InitElevatorFloorSelectMenuPos, AnimateElevator), one place for the field and the test.
use crate::core::State;

/// VAR_ELEVATOR_FLOOR (include/constants/vars.h).
pub const VAR_ELEVATOR_FLOOR: u16 = 0x403A;
/// FLAG_CAN_USE_ROCKET_HIDEOUT_LIFT (include/constants/flags.h): the LIFT KEY's flag, set by RocketHideout_B4F_EventScript_LiftKey.
pub const FLAG_CAN_USE_ROCKET_HIDEOUT_LIFT: u16 = 0x2A5;
/// The result variable of a `specialvar` with no destination of its own.
const VAR_RESULT: u16 = 0x800D;

/// The floor number GetElevatorFloor puts in VAR_ELEVATOR_FLOOR for the floor the lift stands for (the index into
/// sFloorNamePointers: 0 is B4F, 3 B1F, 4 1F, 8 5F): by the map of the dynamic warp. FireRed's default is 4 (1F).
pub fn floor_number(map: Option<&str>) -> u16 {
    match map {
        Some("rocket_hideout_b1f") => 3,
        Some("rocket_hideout_b2f") => 2,
        Some("rocket_hideout_b4f") => 0,
        Some("celadon_dept_store_1f") => 4,
        Some("celadon_dept_store_2f") => 5,
        Some("celadon_dept_store_3f") => 6,
        Some("celadon_dept_store_4f") => 7,
        Some("celadon_dept_store_5f") => 8,
        // Silph Co.'s lift: 1F is 4 ... 11F is 14 (SilphCo_Elevator's To1F to To11F set VAR_0x8006 and VAR_ELEVATOR_FLOOR so).
        Some(m) => silph_floor(m).map_or(4, |f| 3 + f),
        None => 4,
    }
}

/// The floor (1 to 11) of a Silph Co. map ("silph_co_7f" is 7), none for any other map.
pub fn silph_floor(map: &str) -> Option<u16> {
    let n: u16 = map.strip_prefix("silph_co_")?.strip_suffix('f')?.parse().ok()?;
    (1..=11).contains(&n).then_some(n)
}

/// The floor (1 to 11) of a Silph Co. map ("silph_co_7f" is 7), none for any other map.
pub fn silph_floor(map: &str) -> Option<u16> {
    let n: u16 = map.strip_prefix("silph_co_")?.strip_suffix('f')?.parse().ok()?;
    (1..=11).contains(&n).then_some(n)
}

/// InitElevatorFloorSelectMenuPos's answer: the row of the floor list the cursor starts on (top row is the highest floor), by the
/// map of the dynamic warp. 0 where FireRed's switch has no case.
pub fn menu_row(map: Option<&str>) -> u16 {
    match map {
        Some("rocket_hideout_b1f") => 0,
        Some("rocket_hideout_b2f") => 1,
        Some("rocket_hideout_b4f") => 2,
        Some("celadon_dept_store_5f") => 0,
        Some("celadon_dept_store_4f") => 1,
        Some("celadon_dept_store_3f") => 2,
        Some("celadon_dept_store_2f") => 3,
        Some("celadon_dept_store_1f") => 4,
        // Silph Co.: sElevatorScroll + sElevatorCursorPos is the row, the top row being 11F (1F is scroll 5, cursor 5 = row 10).
        Some(m) => silph_floor(m).map_or(0, |f| 11 - f),
        None => 0,
    }
}

/// How many frames the lift's ride lasts (AnimateElevator: Task_ElevatorShake toggles every third frame, sElevatorAnimationDuration
/// toggles for the floors travelled, at most 8) between the floor the player was on (VAR_0x8005) and the one he chose (VAR_0x8006).
pub fn ride_frames(from: u16, to: u16) -> u32 {
    const DURATION: [u32; 9] = [8, 16, 24, 32, 38, 46, 53, 56, 57];
    let floors = usize::from(from.abs_diff(to)).min(8);
    DURATION[floors] * 3
}

/// The name DrawElevatorCurrentFloorWindow prints for VAR_0x8005 (sFloorNamePointers): B4F to B1F, 1F to 11F, then the rooftop.
pub fn floor_name(index: u16) -> &'static str {
    const NAMES: [&str; 16] = ["B4F", "B3F", "B2F", "B1F", "1F", "2F", "3F", "4F", "5F", "6F", "7F", "8F", "9F", "10F", "11F", "Rooftop"];
    NAMES[usize::from(index).min(NAMES.len() - 1)]
}

/// How many GBA pixels the ride moves the picture up (+1) or down (-1) after `elapsed` frames of it: Task_ElevatorShake counts three
/// frames, then flips its sign (it starts at +1) and calls SetCameraPanning(0, sign); until the first flip nothing has been called, so the
/// picture stands. The first flip gives -1, the next +1, and so on until the ride's last toggle.
pub fn shake_pixels(elapsed: u32) -> i32 {
    match elapsed / 3 {
        0 => 0,
        k if k % 2 == 1 => -1,
        _ => 1,
    }
}

/// The specials the lift's scripts ask that only read or write the game's numbers: GetElevatorFloor and
/// InitElevatorFloorSelectMenuPos, by the map of the dynamic warp. True when `name` was one of them.
pub fn special(name: &str, destination: Option<u16>, dynamic_map: Option<&str>, state: &mut State) -> Result<bool, String> {
    match name {
        "GetElevatorFloor" => {
            state.events.var_set(VAR_ELEVATOR_FLOOR, floor_number(dynamic_map))?;
        }
        "InitElevatorFloorSelectMenuPos" => {
            state.events.var_set(destination.unwrap_or(VAR_RESULT), menu_row(dynamic_map))?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_floor_window_names_and_the_ride_shake_follow_field_specials() {
        assert_eq!((floor_name(0), floor_name(3), floor_name(4), floor_name(8), floor_name(15)), ("B4F", "B1F", "1F", "5F", "Rooftop"));
        // Still for the first three frames, then up/down every third frame (-1, +1, -1 ...).
        let shake: Vec<i32> = (0..13).map(shake_pixels).collect();
        assert_eq!(shake, [0, 0, 0, -1, -1, -1, 1, 1, 1, -1, -1, -1, 1]);
    }
}
