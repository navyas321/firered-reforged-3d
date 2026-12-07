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

mod part1;
#[allow(unused_imports)]
pub(crate) use part1::*;
mod part2;
#[allow(unused_imports)]
pub(crate) use part2::*;
mod part3;
#[allow(unused_imports)]
pub(crate) use part3::*;
mod part4;
#[allow(unused_imports)]
pub(crate) use part4::*;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod shiny_key_tests;

#[cfg(test)]
mod attack_clip_tests;
