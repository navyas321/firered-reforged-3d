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
        _ => 4,
    }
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
        _ => 0,
    }
}

/// How many frames the lift's ride lasts (AnimateElevator: Task_ElevatorShake toggles every third frame, sElevatorAnimationDuration
/// toggles for the floors travelled, at most 8) between the floor the player was on (VAR_0x8005) and the one he chose (VAR_0x8006).
pub fn ride_frames(from: u16, to: u16) -> u32 {
    const DURATION: [u32; 9] = [8, 16, 24, 32, 38, 46, 53, 56, 57];
    let floors = usize::from(from.abs_diff(to)).min(8);
    DURATION[floors] * 3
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
