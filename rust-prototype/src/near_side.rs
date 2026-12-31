//! The wall the maker adds to a room (BUG-5e1a7c5d, D-2187, design/fourth-wall-design-1230.md): a room or cave of Let's Go's is a box
//! open to the south, and the maker stands a fourth wall there. The owner, 12-31: "Stay solid." A room's own walls are drawn from every
//! turn of the camera, RED hidden behind one or not. The one side those rooms never had is taken away for an eye that stands behind it,
//! so that the resting view is as it was, and drawn when the camera is turned so that it is the far side. Nothing thins, nothing is
//! see-through and nothing follows RED. The shader holds the same rule (letsgo_field.wgsl).

/// The name's ending by which the game knows the fourth wall (the maker's: FORM.md).
pub const FOURTH: &str = "_fourthwall";

/// Whether a point of a face is drawn for `eye`; `fourth`: a point of the fourth wall, whatever of which lies behind a camera that
/// looks north.
pub fn drawn(eye: [f32; 3], point: [f32; 3], fourth: bool) -> bool {
    !fourth || eye[2] <= point[2]
}

#[cfg(test)]
#[path = "near_side_tests.rs"]
mod tests;
