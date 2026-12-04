//! The ITEMFINDER in the field (BL-3258 R-9): the game's side of `firered_native_prototype::itemfinder`, which holds FireRed's search.
//! USE on the ITEMFINDER in the BAG, or SELECT with it registered, starts it here (itemfinder.c ItemUseOnFieldCB_Itemfinder):
//!
//! - nothing within range: the line "...Nope! There's no response." and RED is free again;
//! - an item around: RED is held, SE_ITEMFINDER sounds every 25 frames (four times near, twice far), then "Huh? The ITEMFINDER's
//!   responding! There's an item buried around here!" is said (the pages wait for a press);
//! - an item underfoot: three dings, "Oh! The ITEMFINDER's shaking wildly! ..." and then FireRed's own script
//!   EventScript_ItemfinderDigUpUnderfootItem digs it up (the item, its fanfare and its flag are the script's).
//!
//! FireRed shows the direction as arrows flying out of RED (graphics/itemfinder/spr_tiles.4bpp, not imported): here RED turns to face
//! the way the arrow would fly, which is the same cue.
use super::*;
use firered_native_prototype::itemfinder as rules;

#[derive(Resource, Default)]
pub(super) struct ItemfinderScene {
    /// USE was pressed: the search is made from where RED stands when [`drive`] next runs.
    asked: bool,
    start: Option<rules::Response>,
    active: Option<Active>,
}

struct Active {
    response: rules::Response,
    acc: f32,
    timer: u32,
    dings_left: u8,
    stage: Stage,
}

#[derive(PartialEq, Eq)]
enum Stage {
    Dings,
    /// The shaking line is up; when it has been read the script digs the item up.
    Reading,
}

impl ItemfinderScene {
    pub fn busy(&self) -> bool {
        self.asked || self.start.is_some() || self.active.is_some()
    }
    /// Starts the search (USE on the ITEMFINDER, or SELECT with it registered).
    pub fn begin(&mut self) {
        if !self.busy() {
            self.asked = true;
        }
    }
}

pub(super) fn drive(
    mut scene: ResMut<ItemfinderScene>,
    mut s: ResMut<Simulation>,
    session: Res<persistence::Session>,
    field: Res<field_screen::Field>,
    battle: Res<battle_screen::Screen>,
    time: Res<Time>,
) {
    let scene = &mut *scene;
    if std::mem::take(&mut scene.asked) {
        let state = &session.state;
        scene.start = Some(rules::search(&s.world, &field.actor_data, &s.game.map, s.game.position, &|f| state.events.flag_get(f)));
    }
    if let Some(response) = scene.start.take() {
        if scene.active.is_none() && !battle.active {
            match response {
                rules::Response::None => {
                    s.game.dialogue = Some((String::new(), vec![rules::NO_RESPONSE.to_string()], 0));
                }
                rules::Response::Near { dx, dy, dings } => {
                    s.game.script_locked = true;
                    if let Some(d) = rules::toward(dx, dy) {
                        s.game.facing = d;
                    }
                    scene.active = Some(Active { response, acc: 0., timer: 0, dings_left: dings, stage: Stage::Dings });
                }
                rules::Response::Underfoot(_) => {
                    s.game.script_locked = true;
                    scene.active = Some(Active { response, acc: 0., timer: 0, dings_left: 3, stage: Stage::Dings });
                }
            }
        }
        return;
    }
    let Some(a) = scene.active.as_mut() else { return };
    if battle.active {
        scene.active = None;
        s.game.script_locked = false;
        return;
    }
    if a.stage == Stage::Reading {
        // The line has been read: the script takes over (the hidden item's variables are set where the script starts).
        if s.game.dialogue.is_none() {
            if let rules::Response::Underfoot(h) = &a.response {
                s.game.pending_hidden = Some(h.clone());
                s.game.pending_script = Some(("EventScript_ItemfinderDigUpUnderfootItem".into(), String::new()));
                s.game.script_locked = true;
            }
            scene.active = None;
        }
        return;
    }
    a.acc += time.delta_secs() * 60.;
    // Each pass is one game frame (60 a second): a ding at every 25th, the line when none are left.
    while a.acc >= 1. && a.stage == Stage::Dings {
        a.acc -= 1.;
        if a.timer % rules::DING_FRAMES == 0 {
            if a.dings_left == 0 {
                let lines: Vec<String> = match &a.response {
                    rules::Response::Underfoot(_) => rules::SHAKING.iter().map(|l| l.to_string()).collect(),
                    _ => rules::RESPONDING.iter().map(|l| l.to_string()).collect(),
                };
                s.game.dialogue = Some((String::new(), lines, 0));
                s.game.script_locked = false;
                if matches!(a.response, rules::Response::Underfoot(_)) {
                    a.stage = Stage::Reading;
                } else {
                    scene.active = None;
                    return;
                }
            } else {
                super::sound_device::ask("item.itemfinder");
                a.dings_left -= 1;
            }
        }
        a.timer += 1;
    }
}
