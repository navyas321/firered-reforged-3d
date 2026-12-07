//! Imported scene hierarchies keep skin joints, materials and authored clips intact.
use super::*;
use super::battle_director;
use firered_native_prototype::show::AttackClass;
use bevy::camera::{RenderTarget, visibility::RenderLayers};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::render::render_resource::TextureFormat;
use bevy::scene::SceneInstanceReady;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Duration;

// tools/split_hot_files.py: the parts of this file (a part is a whole group of its items; nothing else changed).
#[path = "models_part1.rs"]
mod models_part1;
#[allow(unused_imports)]
pub(crate) use models_part1::*;
#[path = "models_part2.rs"]
mod models_part2;
#[allow(unused_imports)]
pub(crate) use models_part2::*;
#[path = "models_part3.rs"]
mod models_part3;
#[allow(unused_imports)]
pub(crate) use models_part3::*;
#[path = "models_part4.rs"]
mod models_part4;
#[allow(unused_imports)]
pub(crate) use models_part4::*;

#[cfg(test)]
#[path = "models_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "models_shiny_key_tests.rs"]
mod shiny_key_tests;

#[cfg(test)]
#[path = "models_attack_clip_tests.rs"]
mod attack_clip_tests;

#[cfg(test)]
#[path = "models_mount_draw_tests.rs"]
mod mount_draw_tests;
