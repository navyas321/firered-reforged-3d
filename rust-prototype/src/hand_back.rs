//! One rule for every hand-back between screens (0.10.0 S-7, the reader's point on #159): a screen that takes over from
//! another does not read the key press that closed the other one in the same frame. Without it, one A press ends a
//! message on the POKéMON screen and also opens the BAG's actions, or closes the BAG and also acts on the start menu.
//!
//! A screen that closes by a key (or hands back to the one beneath it) calls `HandBack::by_key`; a screen that may take
//! over reads `HandBack::keys_used` at the start of its keys and reads none while it is true. The flag lasts one frame
//! (`new_frame` runs first in the screens' chain).
use bevy::prelude::*;

#[derive(Resource, Default, Debug)]
pub(super) struct HandBack {
    closed: bool,
}

impl HandBack {
    /// A screen closed, or gave back to another, by a key this frame.
    pub fn by_key(&mut self) {
        self.closed = true;
    }
    /// A key was already spent this frame on a hand-back: the screen taking over reads none.
    pub fn keys_used(&self) -> bool {
        self.closed
    }
}

/// First in the chain of the screens' systems: a new frame, nothing spent.
pub(super) fn new_frame(mut hand: ResMut<HandBack>) {
    hand.closed = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A toy screen: open or not, and what A did on it last.
    #[derive(Resource, Default)]
    struct Toy {
        a_open: bool,
        b_open: bool,
        c_open: bool,
        acted_b: u32,
        acted_c: u32,
    }

    /// Pair 1: screen A closes on a key and gives back to B (as the POKéMON screen gives back to the BAG).
    fn a_gives_back_to_b(keys: Res<ButtonInput<KeyCode>>, mut toy: ResMut<Toy>, mut hand: ResMut<HandBack>) {
        if toy.a_open && keys.just_pressed(KeyCode::Space) {
            toy.a_open = false;
            hand.by_key();
        }
    }
    /// B takes over from A: it acts on A only when A did not just spend the key; and it hands back to C on Enter.
    fn b_takes_over(keys: Res<ButtonInput<KeyCode>>, mut toy: ResMut<Toy>, mut hand: ResMut<HandBack>) {
        if !toy.b_open || hand.keys_used() {
            return;
        }
        if keys.just_pressed(KeyCode::Space) {
            toy.acted_b += 1;
        }
        if keys.just_pressed(KeyCode::Enter) {
            toy.b_open = false;
            hand.by_key();
        }
    }
    /// Pair 2: C takes over from B (as the start menu takes over from the BAG).
    fn c_takes_over(keys: Res<ButtonInput<KeyCode>>, mut toy: ResMut<Toy>, hand: Res<HandBack>) {
        if !toy.c_open || hand.keys_used() {
            return;
        }
        if keys.just_pressed(KeyCode::Enter) {
            toy.acted_c += 1;
        }
    }

    fn app() -> App {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<HandBack>()
            .init_resource::<Toy>()
            .add_systems(Update, (new_frame, a_gives_back_to_b, b_takes_over, c_takes_over).chain());
        app
    }
    fn frame(app: &mut App, press: Option<KeyCode>) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.clear();
        if let Some(k) = press {
            keys.release(k);
            keys.press(k);
        }
        app.update();
    }

    #[test]
    fn a_screen_taking_over_does_not_read_the_key_that_closed_the_other_in_the_same_frame() {
        let mut app = app();
        {
            let mut toy = app.world_mut().resource_mut::<Toy>();
            toy.a_open = true;
            toy.b_open = true;
            toy.c_open = true;
        }
        // Pair 1, A to B: the one Space closes A and is not also read by B...
        frame(&mut app, Some(KeyCode::Space));
        let toy = app.world().resource::<Toy>();
        assert_eq!((toy.a_open, toy.acted_b), (false, 0), "B read the key that closed A");
        // ... and the next Space is B's own.
        frame(&mut app, Some(KeyCode::Space));
        assert_eq!(app.world().resource::<Toy>().acted_b, 1);
        // Pair 2, B to C: the one Enter closes B and is not also read by C; the next is C's.
        frame(&mut app, Some(KeyCode::Enter));
        let toy = app.world().resource::<Toy>();
        assert_eq!((toy.b_open, toy.acted_c), (false, 0), "C read the key that closed B");
        frame(&mut app, Some(KeyCode::Enter));
        assert_eq!(app.world().resource::<Toy>().acted_c, 1);
    }

    #[test]
    fn the_flag_lasts_one_frame() {
        let mut app = app();
        app.world_mut().resource_mut::<HandBack>().by_key();
        frame(&mut app, None);
        assert!(!app.world().resource::<HandBack>().keys_used());
    }
}
