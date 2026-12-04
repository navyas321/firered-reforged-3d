//! The Game Corner's slot machines (src/slot_machine.c): the machines' lucky draw is here; the reels come with the machines.

/// sSlotMachineIndices (field_specials.c 365-386): GetRandomSlotMachineId's table; machine 0 is the commonest.
pub const MACHINE_INDICES: [u8; 22] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 5];
