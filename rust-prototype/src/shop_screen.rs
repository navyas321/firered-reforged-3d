//! The shop's screen (0.10.0 S-6; BL-2964 E3, E-3; the menu parts of BL-2961): what a clerk's `pokemart` opens.
//! BUY, SELL, SEE YA!; the list, how many, the question, FireRed's lines. The rules are `firered_native_prototype::
//! shops` (Shop); this file turns keys, a controller's buttons (they arrive as the same keys, gamepad.rs) and the
//! mouse into its presses and keeps the money box counting. Drawn by shop_draw.rs. The world stands still while it is
//! open, and the clerk's script goes on when it closes.
//!
//! A, Space or Enter chooses; B, Shift, Backspace or Esc goes back; up and down move (and change how many, by one);
//! left and right change how many by ten, or the pocket in SELL; Q and E (LB and RB) change the pocket.
use super::persistence;
use bevy::prelude::*;
use firered_native_prototype::shops::{Press, Shop, Shops};

/// What a mouse can point at.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hit {
    /// A row of the list, by its place in the whole list.
    Row(usize),
    /// BUY, SELL or SEE YA!.
    Button(usize),
}

/// The money box counts to a new amount over this long (BL-2964 E-10).
pub(super) const COUNT_SECONDS: f32 = 0.5;

#[derive(Resource)]
pub(super) struct ShopScreen {
    pub shops: Shops,
    pub shop: Shop,
    /// The amount the money box shows now, on its way to the player's money.
    pub shown_money: f32,
    /// Where it was when this count began, and where it counts to.
    from: f32,
    target: f32,
    /// Seconds into the count.
    count: f32,
    /// Whether the mouse had the camera when the shop opened, to give it back.
    was_captured: Option<bool>,
}

impl ShopScreen {
    pub fn new(shops: Shops) -> Self {
        Self { shops, shop: Shop::default(), shown_money: 0., from: 0., target: 0., count: COUNT_SECONDS, was_captured: None }
    }
    /// The script's `pokemart` command: opens the shop on this mart's list.
    pub fn open(&mut self, session: &persistence::Session, label: &str) -> Result<(), String> {
        let stock = self.shops.stock(label, &session.data)?;
        self.shop.open_with(&session.data, &self.shops, stock);
        self.shown_money = session.state.money as f32;
        (self.from, self.target, self.count) = (self.shown_money, self.shown_money, COUNT_SECONDS);
        Ok(())
    }
    pub fn blocks_field(&self) -> bool {
        self.shop.blocks_field()
    }
    /// The amount the box shows, a whole number.
    pub fn shown(&self) -> u32 {
        self.shown_money.round().max(0.) as u32
    }
    /// The money box counts toward the player's money (BL-2964 E-10): half a second from where it stood when the
    /// amount changed.
    pub fn tick(&mut self, money: u32, delta: f32) {
        let target = money as f32;
        if (target - self.target).abs() > 0.5 {
            self.target = target;
            self.from = self.shown_money;
            self.count = 0.;
        }
        self.count = (self.count + delta).min(COUNT_SECONDS);
        self.shown_money = self.from + (self.target - self.from) * (self.count / COUNT_SECONDS);
    }
    /// The mouse points at something: the highlight moves there, as the keys would move it.
    fn point(&mut self, hit: Hit, state: &firered_native_prototype::core::State) {
        use firered_native_prototype::shops::Mode;
        let shop = &mut self.shop;
        match (hit, &shop.mode) {
            (Hit::Button(i), Mode::Menu) => shop.menu_cursor = i,
            (Hit::Row(i), Mode::Buy) => shop.buy_cursor = i.min(shop.stock.len()),
            (Hit::Row(i), Mode::Sell) => {
                let len = shop.sell_items(state, shop.pocket).len();
                let p = shop.pocket;
                shop.sell_cursors[p] = i.min(len.saturating_sub(1));
            }
            _ => {}
        }
    }
}

/// The keys the shop reads (the same table as the Bag's; a controller sends them, gamepad.rs).
pub(super) fn presses(keys: &ButtonInput<KeyCode>) -> Option<Press> {
    let table = [
        (KeyCode::ArrowUp, Press::Up),
        (KeyCode::KeyW, Press::Up),
        (KeyCode::ArrowDown, Press::Down),
        (KeyCode::KeyS, Press::Down),
        (KeyCode::ArrowLeft, Press::Left),
        (KeyCode::KeyA, Press::Left),
        (KeyCode::ArrowRight, Press::Right),
        (KeyCode::KeyD, Press::Right),
        (KeyCode::Space, Press::Confirm),
        (KeyCode::Enter, Press::Confirm),
        (KeyCode::ShiftLeft, Press::Back),
        (KeyCode::Backspace, Press::Back),
        (KeyCode::Escape, Press::Back),
        (KeyCode::KeyQ, Press::PrevTab),
        (KeyCode::KeyE, Press::NextTab),
    ];
    table.into_iter().find(|(key, _)| keys.just_pressed(*key)).map(|(_, press)| press)
}

/// Before the field's update: the money box counts, the keys press, and the mouse points. The mouse is free while the
/// shop is open and goes back to the camera as it was.
#[allow(clippy::too_many_arguments)]
pub(super) fn controls(
    mut screen: ResMut<ShopScreen>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    time: Res<Time<Real>>,
    mut session: ResMut<persistence::Session>,
    mut prefs: ResMut<super::Preferences>,
    mut cursor: Single<&mut bevy::window::CursorOptions, With<bevy::window::PrimaryWindow>>,
    mut moved: MessageReader<bevy::window::CursorMoved>,
    hits: Query<(&Interaction, &Hit), Changed<Interaction>>,
    answers: Query<(&Interaction, &super::ui_parts::DialogAnswer), Changed<Interaction>>,
) {
    screen.shop.just_closed = false;
    let moving = moved.read().count() > 0;
    if !screen.shop.open {
        if let Some(was) = screen.was_captured.take() {
            prefs.captured = was;
        }
        return;
    }
    if screen.was_captured.is_none() {
        screen.was_captured = Some(prefs.captured);
    }
    prefs.captured = false;
    cursor.visible = true;
    cursor.grab_mode = bevy::window::CursorGrabMode::None;
    let persistence::Session { data, state, .. } = &mut *session;
    screen.tick(state.money, time.delta_secs());
    // The mouse: pointing moves the highlight, a left click is A, a right click is B.
    let mut press = presses(&keys);
    for (interaction, hit) in &hits {
        if *interaction == Interaction::None || (*interaction == Interaction::Hovered && !moving) {
            continue;
        }
        screen.point(*hit, state);
        if *interaction == Interaction::Pressed && press.is_none() {
            press = Some(Press::Confirm);
        }
    }
    for (interaction, answer) in &answers {
        if *interaction == Interaction::None || (*interaction == Interaction::Hovered && !moving) {
            continue;
        }
        use firered_native_prototype::shops::Mode;
        match &mut screen.shop.mode {
            Mode::BuyConfirm { yes, .. } | Mode::SellConfirm { yes, .. } => *yes = answer.0,
            _ => {}
        }
        if *interaction == Interaction::Pressed && press.is_none() {
            press = Some(Press::Confirm);
        }
    }
    if buttons.just_pressed(MouseButton::Right) && press.is_none() {
        press = Some(Press::Back);
    }
    if let Some(press) = press {
        let ShopScreen { shops, shop, .. } = &mut *screen;
        shop.press(press, shops, data, state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The money box counts over half a second to a new amount, and stays where it is when nothing changes.
    #[test]
    fn the_money_box_counts_over_half_a_second() {
        let mut s = ShopScreen::new(Shops::default());
        s.tick(3000, 0.0);
        s.tick(3000, 1.0);
        assert_eq!(s.shown(), 3000);
        s.tick(2100, 0.25);
        let half = s.shown();
        assert!(half < 3000 && half > 2100, "{half}");
        s.tick(2100, 0.25);
        assert_eq!(s.shown(), 2100);
        // It stays there, and counts up again for a sale.
        s.tick(2100, 1.0);
        assert_eq!(s.shown(), 2100);
        s.tick(2400, 0.0);
        s.tick(2400, 0.5);
        assert_eq!(s.shown(), 2400);
    }
}
