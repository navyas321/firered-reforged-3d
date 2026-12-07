//! Native simulation derived from pinned pret/pokefirered; no renderer or guest runtime.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
pub mod actors;
pub mod escape;
pub mod photo;
pub mod town_map;
pub mod legend;
pub mod mew_truck;
pub mod lift;
pub mod seagallop;
pub mod easy_chat;
pub mod tower_sets;
pub mod trainer_tower;
pub mod spin_marks;
pub mod fishing;
pub mod added_items;
pub mod added_species;
pub mod master_trainers;
pub mod added_moves;
pub mod mega;
pub mod mega_teams;
pub mod shiny;
pub mod crash_log;
pub mod size;
pub mod ai_smart;
pub mod league;
pub mod battle;
pub mod battle_data;
pub mod choice_list;
pub mod doors;
pub mod engine;
pub mod engine_items;
#[cfg(test)]
mod engine_sweep;
pub mod controls_guide;
pub mod breeding;
pub mod sevii_story;
pub mod hatch;
pub mod core;
pub mod evolution_rules;
pub mod day_care;
pub mod daynight;
pub mod encounter;
pub mod field;
pub mod field_fx;
pub mod field_move;
pub mod flash;
pub mod flight;
pub mod strength;
pub mod surf;
pub mod waterfall;
pub mod forms;
pub mod fr_forms;
pub mod free;
pub mod gait;
pub mod fame_checker;
pub mod fan_club;
pub mod game_flags;
pub mod gym_beams;
pub mod held_items;
pub mod intro;
pub mod item_use;
pub mod itemfinder;
pub mod judge;
pub mod learn;
pub mod list_move;
pub mod own_scenes;
pub mod own_words;
pub mod people_models;
pub mod pokerus;
pub mod ma0;
pub mod answers;
pub mod letsgo_dress;
pub mod battle_camera;
pub mod big_moments;
pub mod surface_guard;
pub mod move_looks;
pub mod status_looks;
pub mod move_sounds;
pub mod move_tasks;
pub mod roam;
pub mod cutaway;
pub mod follower;
pub mod roamer;
pub mod shops;
pub mod size_record;
pub mod slot_art;
pub mod slots;
pub mod talk;
pub mod tm_case;
pub mod visitors;
pub mod vs_seeker;
pub mod riding;
pub mod route;
pub mod show;
pub mod sound;
pub mod sound_hooks;
pub mod sound_names;
pub mod heal_scene;
pub mod item_pc;
pub mod pc_menu;
pub mod teleporter_scene;
pub mod ss_anne_scene;
pub mod rooms;
pub mod reach;
pub mod diploma;
pub mod card_stars;
pub mod safari;
#[cfg(test)]
mod water_rule;
pub mod starter;

// tools/split_hot_files.py: the parts of this file (a part is a whole group of its items; nothing else changed).
#[path = "lib_part1.rs"]
mod lib_part1;
#[allow(unused_imports)]
pub use lib_part1::*;
/// FireRed's battle terrain values as the rule ground (BATTLE_TERRAIN_*, include/constants/battle.h 287-296).
#[path = "lib_ground.rs"]
pub mod ground;
#[path = "lib_part2.rs"]
mod lib_part2;
#[allow(unused_imports)]
pub use lib_part2::*;

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
