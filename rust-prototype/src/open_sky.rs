//! Whether a room stands under the sky.

use crate::{Cell, Map, Warp, LANE};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use crate::floor_geom::{Rect, Side};
use crate::cell_kinds::*;
use crate::stair_lanes::*;
use crate::furniture_plan::*;

/// A room under the sky (rooms.json `roof`: the roofs, which FireRed's map type calls indoors): the sky stands round it, lit as out of doors.
pub fn under_sky(map: &Map) -> bool {
    room(map).is_some_and(|r| r.roof)
}
