//! The menus' parts (BL-2961 design section 4; step L1): built once, every menu screen is made only of
//! these. Each part is a spawn function taking its content and state; every colour and size comes from
//! `ui_tokens` (a test keeps literals out of this file). Sizes are at 720p; the HUD scale scales them.
use super::ui_icons::{Icon, Icons};
use super::ui_tokens::{self as t, Accent, Fonts, Type};
use bevy::prelude::*;
use bevy::ui::{RepeatedGridTrack, UiTransform, Val2};
use firered_native_prototype::list_move::{Shape, YES_NO};

/// What every part needs to draw itself.
pub struct Kit<'a> {
    pub fonts: &'a Fonts,
    pub icons: &'a Icons,
    /// Draw with the mock-up's own accent colours (the comparison picture only).
    pub mock: bool,
}

impl Kit<'_> {
    /// A text node in a style and colour.
    pub fn text(&self, style: Type, s: impl Into<String>, colour: Color) -> impl Bundle {
        (Text::new(s.into()), self.fonts.font(style), TextColor(colour))
    }
    /// An accent's selection fill, left to right.
    fn fill(&self, a: Accent) -> BackgroundGradient {
        let (from, to) = if self.mock { (a.ramp().1, a.ramp().2) } else { a.fill() };
        BackgroundGradient::from(LinearGradient::new(t::SELECT_ANGLE.to_radians(), vec![ColorStop::new(from, percent(0.)), ColorStop::new(to, percent(100.))]))
    }
    /// Text on an accent's fill.
    pub fn on_fill(&self, a: Accent) -> Color {
        if self.mock { t::ON_ACCENT } else { a.text() }
    }
}

/// A rounded box's corner radius: half its height (a capsule) or the panel radius.
pub fn round(r: f32) -> BorderRadius {
    BorderRadius::all(px(r))
}

/// A shadow list with the move halo as its last entry (`pulse_move_halos` keeps that entry the one it moves).
fn with_halo(mut base: BoxShadow, alpha: f32) -> BoxShadow {
    base.0.push(ShadowStyle { color: t::move_halo(alpha), x_offset: px(0.), y_offset: px(0.), spread_radius: px(t::MOVE_HALO_SPREAD), blur_radius: px(t::MOVE_HALO_BLUR) });
    base
}

/// The picked-up card and its portrait disc: what `pulse_move_halos` breathes.
#[derive(Component)]
pub struct MoveHalo;

/// The halo's alpha at `secs`: a soft sine between the two ends, never off.
pub fn halo_alpha(secs: f32) -> f32 {
    let (low, high) = t::MOVE_HALO_ALPHA;
    low + (high - low) * (0.5 + 0.5 * (secs / t::MOVE_HALO_SECS * std::f32::consts::TAU).sin())
}

/// The halo's soft pulse: only its colour's alpha changes (the layout never moves).
pub fn pulse_move_halos(time: Res<Time<Real>>, mut halos: Query<&mut BoxShadow, With<MoveHalo>>) {
    let want = t::move_halo(halo_alpha(time.elapsed_secs()));
    for mut s in &mut halos {
        if let Some(last) = s.0.last_mut() {
            if last.color != want {
                last.color = want;
            }
        }
    }
}

fn shadow((y, blur, colour): t::Shadow) -> BoxShadow {
    BoxShadow(vec![ShadowStyle { color: colour, x_offset: px(0.), y_offset: px(y), spread_radius: px(0.), blur_radius: px(blur) }])
}

/// The portrait disc's radial light.
fn disc_light(mid: Color, edge: Color) -> BackgroundGradient {
    BackgroundGradient::from(RadialGradient::new(
        UiPosition::TOP_LEFT.at_percent(t::DISC_LIGHT_AT.0, t::DISC_LIGHT_AT.1),
        RadialGradientShape::FarthestCorner,
        vec![ColorStop::new(t::DISC_LIGHT, percent(0.)), ColorStop::new(mid, percent(t::DISC_MID_STOP)), ColorStop::new(edge, percent(100.))],
    ))
}

/// A picture of `icon`, `size` square.
/// A party icon's first frame (the file holds two, one above the other).
pub fn mon_icon_image(img: Handle<Image>, tint: Color) -> ImageNode {
    ImageNode::new(img).with_color(tint).with_rect(Rect::new(0., 0., t::MON_ICON_FRAME, t::MON_ICON_FRAME))
}
fn icon_image(kit: &Kit, icon: Icon, size: f32, tint: Color) -> impl Bundle {
    (ImageNode::new(kit.icons.get(icon)).with_color(tint), Node { width: px(size), height: px(size), ..default() })
}

/// A node, all but invisible, that uses every kind of drawing the parts use (linear and radial gradients,
/// a shadow, an outline), spawned at start: Bevy prepares each kind's shader the first time it is drawn,
/// over a few frames, so without this the first opening of a menu showed it without its dim and fills.
pub fn warm(c: &mut Commands) {
    c.spawn((
        Node { position_type: PositionType::Absolute, width: px(t::WARM_SIZE), height: px(t::WARM_SIZE), ..default() },
        BackgroundGradient(vec![
            LinearGradient::new(0., vec![ColorStop::new(t::WARM_COLOUR, percent(0.)), ColorStop::new(t::WARM_COLOUR, percent(100.))]).into(),
            RadialGradient::new(UiPosition::CENTER, RadialGradientShape::FarthestCorner, vec![ColorStop::new(t::WARM_COLOUR, percent(0.)), ColorStop::new(t::WARM_COLOUR, percent(100.))]).into(),
        ]),
        BoxShadow(vec![ShadowStyle { color: t::WARM_COLOUR, x_offset: px(0.), y_offset: px(0.), spread_radius: px(0.), blur_radius: px(t::WARM_SIZE) }]),
        Outline::new(px(t::WARM_SIZE), px(0.), t::WARM_COLOUR),
        round(t::WARM_SIZE / 2.),
    ));
    // And one word and one picture, so the text and picture pipelines are also compiled before a screen needs them (title_gate.rs).
    c.spawn((
        Node { position_type: PositionType::Absolute, ..default() },
        Text::new("A"),
        TextColor(t::WARM_COLOUR),
    ));
    c.spawn((Node { position_type: PositionType::Absolute, width: px(t::WARM_SIZE), height: px(t::WARM_SIZE), ..default() }, ImageNode::default().with_color(t::WARM_COLOUR)));
}

// ---- Backdrops ----------------------------------------------------------------------------------------

/// The dimmed game behind the start menu.
pub fn dim(p: &mut ChildSpawnerCommands) {
    p.spawn((
        Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() },
        BackgroundGradient::from(LinearGradient::new(
            t::DIM_ANGLE.to_radians(),
            vec![ColorStop::new(t::DIM_LEFT, percent(0.)), ColorStop::new(t::DIM_MID, percent(55.)), ColorStop::new(t::DIM_RIGHT, percent(100.))],
        )),
    ));
}

/// A full screen's soft backdrop.
pub fn screen_backdrop(p: &mut ChildSpawnerCommands) {
    p.spawn((
        Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() },
        BackgroundGradient::from(LinearGradient::new(
            t::SCREEN_ANGLE.to_radians(),
            vec![ColorStop::new(t::SCREEN_TOP, percent(0.)), ColorStop::new(t::SCREEN_BOTTOM, percent(100.))],
        )),
    ));
}

// ---- Cards --------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardState {
    Normal,
    Selected,
    Fainted,
    /// Fainted, with the cursor on it: greyed, with the selection outline.
    FaintedSelected,
    PickedUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gender {
    Male,
    Female,
}

/// What a disc shows for a Pokemon, in this order of preference (portraits.rs): a picture of its 3D model,
/// FireRed's battle picture (when the player's ROM provided one), or its first letter on a plain disc.
/// `Item` is an item's icon in the big disc.
#[derive(Clone, Debug, PartialEq)]
pub enum Portrait {
    Model(Handle<Image>),
    Battle(Handle<Image>),
    Letter(char),
    Item(Handle<Image>),
    /// A kind's party icon (`<kind>_icon.png`): two frames in the file, the first drawn (0.21.0).
    Icon(Handle<Image>),
}

/// What a party card shows.
#[derive(Clone, Debug)]
pub struct CardInfo {
    pub name: String,
    pub level: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub gender: Option<Gender>,
    /// FireRed's battle-box word: PSN, PAR, SLP, BRN, FRZ, or FNT when fainted.
    pub status: Option<&'static str>,
    pub portrait: Option<Portrait>,
    /// A word in the accent after the chips: FIRST on the one that goes in first (D-40).
    pub tag: Option<&'static str>,
    /// The held item's icon at the picture's lower right (party_menu.c UpdatePartyMonHeldItemSprite).
    pub held: firered_native_prototype::held_items::Mark,
}

/// An egg's card (BR-9): FireRed's party menu shows only "EGG": no level, no HP, no status, no sex, no item, and not the kind's picture.
pub fn egg_card(mut info: CardInfo, icon: Portrait) -> CardInfo {
    info.name = "EGG".into();
    info.level = 0;
    info.hp = 0;
    info.max_hp = 0;
    info.gender = None;
    info.status = None;
    info.held = Default::default();
    info.portrait = Some(icon);
    info
}

/// Whether a card is an egg's (`egg_card`): no level and no HP to show.
fn is_egg_card(info: &CardInfo) -> bool {
    info.max_hp == 0 && info.level == 0
}

/// A status's badge colours: the fill and the edge of FireRed's icon for it (FNT for anything else).
pub fn status_colours(word: &str) -> (Color, Color) {
    match word {
        "PSN" => (t::STATUS_PSN, t::STATUS_PSN_EDGE),
        "PAR" => (t::STATUS_PAR, t::STATUS_PAR_EDGE),
        "SLP" => (t::STATUS_SLP, t::STATUS_SLP_EDGE),
        "BRN" => (t::STATUS_BRN, t::STATUS_BRN_EDGE),
        "FRZ" => (t::STATUS_FRZ, t::STATUS_FRZ_EDGE),
        "PKRS" => (t::STATUS_PKRS, t::STATUS_PKRS_EDGE),
        _ => (t::STATUS_FNT, t::STATUS_FNT_EDGE),
    }
}

/// A status as FireRed's icon draws it (BL-3224): a rounded tag, Let's Go's shape, with FireRed's word in white on
/// FireRed's fill for that status and its lighter edge. It is the one part every place a status shows goes
/// through (the party cards of the POKeMON screen, the start menu and the boxes, the battle boxes). `height` sets
/// its size; its width is the same for every word, so a status coming or going moves nothing beside it.
pub fn status_badge(p: &mut ChildSpawnerCommands, fonts: &Fonts, word: &str, height: f32) {
    let (fill, edge) = status_colours(word);
    p.spawn((
        Node {
            width: px(height * t::BADGE_ASPECT),
            height: px(height),
            flex_shrink: 0.,
            border: UiRect::all(px(height * t::BADGE_EDGE)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(fill),
        BorderColor::all(edge),
        round(height * t::BADGE_RADIUS),
    ))
    .with_child((
        Text::new(word),
        fonts.font(t::Type { bold: true, size: height * t::BADGE_TEXT }),
        TextColor(t::STATUS_LETTERS),
        TextShadow { offset: Vec2::splat(height * t::BADGE_EDGE), color: t::STATUS_LETTERS_SHADOW },
    ));
}

/// HP bar colour by FireRed's thresholds: above half, half to a fifth, below a fifth.
pub fn hp_colours(hp: u16, max: u16) -> (Color, Color) {
    let max = max.max(1);
    if u32::from(hp) * 2 > u32::from(max) {
        (t::HP_OK_TOP, t::HP_OK)
    } else if u32::from(hp) * 5 > u32::from(max) {
        (t::HP_MID_TOP, t::HP_MID)
    } else {
        (t::HP_LOW_TOP, t::HP_LOW)
    }
}

/// An HP bar `width` wide (a flexible one with `None`).
pub fn hp_bar(p: &mut ChildSpawnerCommands, hp: u16, max: u16, width: Option<f32>) {
    let (top, bottom) = hp_colours(hp, max);
    let share = 100. * f32::from(hp) / f32::from(max.max(1));
    p.spawn((
        Node { width: width.map_or(Val::Auto, px), flex_grow: if width.is_none() { 1. } else { 0. }, height: px(t::HP_BAR_H), overflow: Overflow::clip(), ..default() },
        BackgroundColor(t::TRACK),
        round(t::HP_BAR_H / 2.),
    ))
    .with_children(|bar| {
        bar.spawn((
            Node { width: percent(share), height: percent(100.), ..default() },
            BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::new(top, percent(0.)), ColorStop::new(bottom, percent(100.))])),
            round(t::HP_BAR_H / 2.),
        ));
    });
}

/// The experience bar: `share` 0-1 of the way to the next level.
pub fn exp_bar(p: &mut ChildSpawnerCommands, share: f32, width: Option<f32>) {
    p.spawn((
        Node { width: width.map_or(Val::Auto, px), flex_grow: if width.is_none() { 1. } else { 0. }, height: px(t::EXP_BAR_H), overflow: Overflow::clip(), ..default() },
        BackgroundColor(t::TRACK),
        round(t::EXP_BAR_H / 2.),
    ))
    .with_children(|bar| {
        bar.spawn((
            Node { width: percent(100. * share.clamp(0., 1.)), height: percent(100.), ..default() },
            BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::new(t::EXP_TOP, percent(0.)), ColorStop::new(t::SKY, percent(100.))])),
            round(t::EXP_BAR_H / 2.),
        ));
    });
}

/// A small word chip (status, FNT): white or ink on its colour.
pub fn small_chip(p: &mut ChildSpawnerCommands, kit: &Kit, word: &str, colour: Color) {
    p.spawn((
        Node { height: px(t::SMALL_CHIP_H), padding: UiRect::horizontal(px(t::SMALL_CHIP_PAD)), align_items: AlignItems::Center, ..default() },
        BackgroundColor(colour),
        round(t::SMALL_CHIP_H / 2.),
    ))
    .with_child(kit.text(t::SMALL_CHIP, word, t::on_colour(colour)));
}

/// The ability as a small card of its own (SKILLS): the word ABILITY and the name in a chip like a type's, FireRed's line beneath it.
pub fn ability_card(p: &mut ChildSpawnerCommands, kit: &Kit, name: &str, line: &str) {
    p.spawn((
        Node { width: percent(100.), flex_direction: FlexDirection::Column, row_gap: px(t::ABILITY_GAP), padding: UiRect::all(px(t::ABILITY_PAD)), ..default() },
        BackgroundColor(t::PAPER_2),
        round(t::ABILITY_RADIUS),
    ))
    .with_children(|card| {
        card.spawn(Node { align_items: AlignItems::Center, column_gap: px(t::CHIP_GAP), ..default() }).with_children(|row| {
            row.spawn(kit.text(t::NUMBER, "ABILITY", t::INK_SOFT));
            row.spawn((
                Node { height: px(t::TYPE_CHIP_H), padding: UiRect::horizontal(px(t::TYPE_CHIP_PAD)), align_items: AlignItems::Center, ..default() },
                BackgroundColor(t::ABILITY_CHIP),
                round(t::TYPE_CHIP_H / 2.),
            ))
            .with_child(kit.text(t::TYPE_CHIP, name, t::on_colour(t::ABILITY_CHIP)));
        });
        card.spawn(kit.text(t::BODY_SMALL, line, t::INK_SOFT));
    });
}

/// A gender sign, drawn (U-4).
pub fn gender_chip(p: &mut ChildSpawnerCommands, kit: &Kit, g: Gender) {
    let (icon, colour) = match g {
        Gender::Male => (Icon::Male, t::MALE),
        Gender::Female => (Icon::Female, t::FEMALE),
    };
    p.spawn((
        Node { width: px(t::SMALL_CHIP_H), height: px(t::SMALL_CHIP_H), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
        BackgroundColor(colour),
        round(t::SMALL_CHIP_H / 2.),
    ))
    .with_child(icon_image(kit, icon, t::SMALL_CHIP_H - t::SMALL_CHIP_PAD, t::ON_ACCENT));
}

/// SH-6: the shiny mark beside a Pokemon's name: a small red disc with a white star, in the gender chip's size.
pub fn shiny_chip(p: &mut ChildSpawnerCommands, kit: &Kit) {
    p.spawn((
        Node { width: px(t::SMALL_CHIP_H), height: px(t::SMALL_CHIP_H), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
        BackgroundColor(t::NATURE_UP),
        round(t::SMALL_CHIP_H / 2.),
    ))
    .with_child(icon_image(kit, Icon::Star, t::SMALL_CHIP_H - t::SMALL_CHIP_PAD + 2., t::ON_ACCENT));
}

/// FV-11: the word of a form beside the name ("ALOLAN"), in the type chips' shape.
pub fn form_chip(p: &mut ChildSpawnerCommands, kit: &Kit, word: &str) {
    p.spawn((
        Node { height: px(t::TYPE_CHIP_H), padding: UiRect::horizontal(px(t::TYPE_CHIP_PAD)), align_items: AlignItems::Center, ..default() },
        BackgroundColor(t::INK_SOFT),
        round(t::TYPE_CHIP_H / 2.),
    ))
    .with_child(kit.text(t::TYPE_CHIP, word, t::on_colour(t::INK_SOFT)));
}

/// A type chip (FireRed's type index).
pub fn type_chip(p: &mut ChildSpawnerCommands, kit: &Kit, ty: usize) {
    let colour = t::TYPE_COLOURS[ty.min(18)];
    p.spawn((
        Node { height: px(t::TYPE_CHIP_H), padding: UiRect::horizontal(px(t::TYPE_CHIP_PAD)), align_items: AlignItems::Center, ..default() },
        BackgroundColor(colour),
        round(t::TYPE_CHIP_H / 2.),
    ))
    .with_child(kit.text(t::TYPE_CHIP, t::TYPE_NAMES[ty.min(18)], t::on_colour(colour)));
}

/// A party card: portrait disc, name, gender, status, level, HP bar and numbers.
pub fn card(p: &mut ChildSpawnerCommands, kit: &Kit, info: &CardInfo, state: CardState, accent: Accent) {
    // A teaching chooser's verdict (ABLE, NOT ABLE, LEARNED) takes the HP row's place; a Pokemon that cannot be taught is dimmed like a fainted one.
    let verdict = info.tag.and_then(|tag| match tag {
        "ABLE" => Some((tag, t::VERDICT_ABLE)),
        "LEARNED" => Some((tag, t::VERDICT_LEARNED)),
        "NOT ABLE" => Some((tag, t::FAINTED_INK)),
        _ => None,
    });
    let fainted = matches!(state, CardState::Fainted | CardState::FaintedSelected) || matches!(info.tag, Some("NOT ABLE" | "LEARNED"));
    let (bg, ink, disc_mid, disc_edge) =
        if fainted { (t::FAINTED, t::FAINTED_INK, t::FAINTED_DISC, t::FAINTED_DISC) } else { (t::PAPER, t::INK, t::DISC_MID, t::DISC_EDGE) };
    let mut e = p.spawn((
        Node {
            width: px(t::CARD_W),
            height: px(t::CARD_H),
            flex_shrink: 0.,
            align_items: AlignItems::Center,
            padding: UiRect::new(px(t::PAD_DISC), px(t::PAD_END), px(0.), px(0.)),
            column_gap: px(t::CARD_GAP),
            ..default()
        },
        BackgroundColor(bg),
        round(t::CARD_H / 2.),
        shadow(if state == CardState::PickedUp { t::SHADOW_PICKED } else { t::SHADOW_ON_GAME }),
    ));
    if state == CardState::PickedUp {
        // The card being moved: its own glow over the lifted shadow, not the selector's ring (the outline stays on the card under the cursor).
        e.insert((MoveHalo, with_halo(shadow(t::SHADOW_PICKED), 1.), Outline::new(px(t::OUTLINE_WIDTH), px(t::OUTLINE_OFFSET), t::MOVE_RING)));
    }
    if matches!(state, CardState::Selected | CardState::FaintedSelected) {
        // (the picked card has its own gold ring, below; the accent ring is the selector's alone)
        e.insert(Outline::new(px(t::OUTLINE_WIDTH), px(t::OUTLINE_OFFSET), accent.main()));
    }
    if state == CardState::PickedUp {
        e.insert(UiTransform { translation: Val2::px(0., -t::PICKED_LIFT), ..default() });
    }
    e.with_children(|c| {
        // The portrait disc, the model slightly overflowing it (a letter disc is plain).
        let mut disc = c.spawn((Node { width: px(t::CARD_DISC), height: px(t::CARD_DISC), flex_shrink: 0., ..default() }, round(t::CARD_DISC / 2.)));
        if state == CardState::PickedUp {
            disc.insert((MoveHalo, with_halo(BoxShadow(Vec::new()), 1.)));
        }
        if matches!(info.portrait, Some(Portrait::Letter(_))) {
            disc.insert(BackgroundColor(if fainted { t::FAINTED_DISC } else { t::LETTER_DISC }));
        } else {
            disc.insert(disc_light(disc_mid, disc_edge));
        }
        disc.with_children(|d| {
            if let Some(picture) = &info.portrait {
                picture_in(d, kit, picture, fainted, false);
            }
            // The held item's icon, small, where FireRed puts it: at the picture's lower right (an item's, or a MAIL's).
            let held = match info.held {
                firered_native_prototype::held_items::Mark::None => None,
                firered_native_prototype::held_items::Mark::Item => Some(Icon::Item),
                firered_native_prototype::held_items::Mark::Mail => Some(Icon::KeyItem),
            };
            if let Some(icon) = held {
                d.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        right: px(t::HELD_ICON_INSET),
                        bottom: px(t::HELD_ICON_INSET),
                        width: px(t::HELD_ICON),
                        height: px(t::HELD_ICON),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(t::PAPER),
                    round(t::HELD_ICON / 2.),
                ))
                .with_child((ImageNode::new(kit.icons.get(icon)), Node { width: px(t::HELD_ICON * 0.75), height: px(t::HELD_ICON * 0.75), ..default() }));
            }
        });
        c.spawn(Node { flex_grow: 1., flex_direction: FlexDirection::Column, row_gap: px(t::CARD_ROW_GAP), ..default() }).with_children(|b| {
            b.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|r| {
                r.spawn(Node { align_items: AlignItems::Center, column_gap: px(t::CHIP_GAP), ..default() }).with_children(|n| {
                    n.spawn(kit.text(t::CARD_NAME, info.name.clone(), ink));
                    if let Some(g) = info.gender {
                        gender_chip(n, kit, g);
                    }
                    if let Some(s) = info.status {
                        status_badge(n, kit.fonts, s, t::CARD_BADGE_H);
                    }
                    // An egg's card has no HP row: its tag stays here.
                    if let (Some(tag), true) = (info.tag, is_egg_card(info)) {
                        small_chip(n, kit, tag, accent.main());
                    }
                });
                if !is_egg_card(info) {
                    r.spawn(Node { align_items: AlignItems::Baseline, column_gap: px(t::LEVEL_GAP), ..default() }).with_children(|l| {
                        l.spawn(kit.text(t::LEVEL_LABEL, "Lv", if fainted { ink } else { t::INK_SOFT }));
                        l.spawn(kit.text(t::LEVEL, info.level.to_string(), ink));
                    });
                }
            });
            if let (Some((word, colour)), false) = (verdict, is_egg_card(info)) {
                b.spawn(Node { align_items: AlignItems::Center, ..default() }).with_child(kit.text(t::VERDICT, word, colour));
            } else if !is_egg_card(info) {
                b.spawn(Node { align_items: AlignItems::Center, column_gap: px(t::CHIP_GAP), ..default() }).with_children(|r| {
                    // The tag (FIRST, FOLLOWING, ABLE) stands before the bar, which gives it the room: the name row carries the name, the sign,
                    // the status and the level, and has none to spare.
                    if let Some(tag) = info.tag {
                        small_chip(r, kit, tag, accent.main());
                    }
                    hp_bar(r, info.hp, info.max_hp, None);
                    r.spawn(Node { width: px(t::HP_NUMBERS_W), justify_content: JustifyContent::End, ..default() })
                        .with_child(kit.text(t::NUMBER, format!("{}/{}", info.hp, info.max_hp), ink));
                });
            }
        });
    });
}

// ---- Buttons, rows, tabs ------------------------------------------------------------------------------

/// A start-menu entry: icon disc and label; selected = accent gradient, grown, moved towards the centre,
/// with the pointer on its left.
pub fn menu_button(p: &mut ChildSpawnerCommands, kit: &Kit, label: &str, icon: Icon, icon_accent: Accent, selected: bool, accent: Accent) {
    menu_button_with(p, kit, label, icon, icon_accent, selected, accent, ());
}
/// `menu_button` with more components on its root (a mouse target, BL-3014 H-14).
pub fn menu_button_with(p: &mut ChildSpawnerCommands, kit: &Kit, label: &str, icon: Icon, icon_accent: Accent, selected: bool, accent: Accent, extra: impl Bundle) {
    let mut e = p.spawn((
        Node {
            width: px(t::MENU_W),
            height: px(t::MENU_H),
            flex_shrink: 0.,
            align_items: AlignItems::Center,
            padding: UiRect::new(px(t::PAD_MENU), px(t::PAD_END), px(0.), px(0.)),
            column_gap: px(t::MENU_GAP),
            ..default()
        },
        round(t::MENU_H / 2.),
    ));
    e.insert(extra);
    if selected {
        e.insert((
            kit.fill(accent),
            BoxShadow(vec![ShadowStyle { color: accent.glow(), x_offset: px(0.), y_offset: px(t::GLOW.0), spread_radius: px(0.), blur_radius: px(t::GLOW.1) }]),
            UiTransform { translation: Val2::px(-t::SELECTED_SHIFT, 0.), scale: Vec2::splat(t::SELECTED_SCALE), ..default() },
        ));
    } else {
        e.insert((BackgroundColor(t::PAPER), shadow(t::SHADOW_ON_GAME)));
    }
    e.with_children(|b| {
        if selected {
            b.spawn((
                ImageNode::new(kit.icons.get(Icon::Pointer)),
                Node { position_type: PositionType::Absolute, left: px(-t::POINTER_LEFT), width: px(t::POINTER), height: px(t::POINTER), ..default() },
            ));
        }
        b.spawn((
            Node { width: px(t::MENU_ICON), height: px(t::MENU_ICON), flex_shrink: 0., align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
            BackgroundColor(if selected { t::ON_ACCENT } else { t::tint(icon_accent) }),
            round(t::MENU_ICON / 2.),
        ))
        .with_child(icon_image(kit, icon, t::MENU_ICON_ART, t::UNTINTED));
        b.spawn(kit.text(t::MENU_ENTRY, label, if selected { kit.on_fill(accent) } else { t::INK }));
    });
}

/// The box that holds a set of choices, laid out as the set's shape says (the same value that moves the highlight,
/// list_move.rs): a row side by side, a column one under the other, a grid in its columns.
pub fn choice_node(shape: Shape) -> Node {
    match shape {
        Shape::Row => Node { column_gap: px(t::GAP_PANEL_BUTTONS), ..default() },
        Shape::Column => Node { flex_direction: FlexDirection::Column, row_gap: px(t::GAP_PANEL_BUTTONS), ..default() },
        Shape::Grid(columns) => Node {
            display: Display::Grid,
            grid_template_columns: RepeatedGridTrack::flex(columns.max(1) as u16, 1.),
            column_gap: px(t::GAP_PANEL_BUTTONS),
            row_gap: px(t::GAP_PANEL_BUTTONS),
            ..default()
        },
    }
}

/// A button inside a panel (SUMMARY, SWITCH, Yes, No).
pub fn panel_button(p: &mut ChildSpawnerCommands, kit: &Kit, label: &str, selected: bool, accent: Accent) {
    panel_button_with(p, kit, label, selected, accent, ());
}
/// `panel_button` with more components on its root (a mouse target, BL-3014 H-14).
pub fn panel_button_with(p: &mut ChildSpawnerCommands, kit: &Kit, label: &str, selected: bool, accent: Accent, extra: impl Bundle) {
    let mut e = p.spawn((
        Node { flex_grow: 1., height: px(t::PANEL_BUTTON_H), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
        round(t::PANEL_BUTTON_H / 2.),
    ));
    e.insert(extra);
    if selected {
        e.insert((kit.fill(accent), BoxShadow(vec![ShadowStyle { color: accent.glow(), x_offset: px(0.), y_offset: px(t::GLOW_SMALL.0), spread_radius: px(0.), blur_radius: px(t::GLOW_SMALL.1) }])));
    } else {
        e.insert(BackgroundColor(t::PAPER_2));
    }
    e.with_child(kit.text(t::PANEL_BUTTON, label, if selected { kit.on_fill(accent) } else { t::INK }));
}

/// A list row (Bag, Pokédex, Options): icon disc, name, count on the right.
pub fn list_row(p: &mut ChildSpawnerCommands, kit: &Kit, icon: Icon, name: &str, count: &str, selected: bool, accent: Accent, width: f32) {
    list_row_with(p, kit, icon, name, count, selected, accent, width, ());
}
/// `list_row` with more components on its root (a mouse target, BL-3014 H-14).
pub fn list_row_with(p: &mut ChildSpawnerCommands, kit: &Kit, icon: Icon, name: &str, count: &str, selected: bool, accent: Accent, width: f32, extra: impl Bundle) {
    list_row_core(p, kit, icon, None, None, name, count, selected, accent, width, extra, false);
}
/// `list_row` with a Pokemon's party icon (its `<kind>_icon.png`, 0.21.0) in the disc in place of `icon`; None draws `icon`, today's look.
pub fn list_row_mon(p: &mut ChildSpawnerCommands, kit: &Kit, icon: Icon, mon: Option<Handle<Image>>, name: &str, count: &str, selected: bool, accent: Accent, width: f32) {
    list_row_core(p, kit, icon, mon, None, name, count, selected, accent, width, (), false);
}
/// `list_row` with an item's own picture (Let's Go's, FireRed's: item_picture.rs) in the disc in place of `icon`; None draws `icon`.
pub fn list_row_item(p: &mut ChildSpawnerCommands, kit: &Kit, icon: Icon, picture: Option<Handle<Image>>, name: &str, count: &str, selected: bool, accent: Accent, width: f32) {
    list_row_core(p, kit, icon, None, picture, name, count, selected, accent, width, (), false);
}
/// `list_row_item` with more components on its root (the shop's mouse target).
pub fn list_row_item_with(p: &mut ChildSpawnerCommands, kit: &Kit, icon: Icon, picture: Option<Handle<Image>>, name: &str, count: &str, selected: bool, accent: Accent, width: f32, extra: impl Bundle) {
    list_row_core(p, kit, icon, None, picture, name, count, selected, accent, width, extra, false);
}
/// `list_row` with a small dot before the value: the value differs from the one it is measured against (OPTION's rules,
/// against the shown preset, BL-3218).
pub fn list_row_marked(p: &mut ChildSpawnerCommands, kit: &Kit, icon: Icon, name: &str, count: &str, selected: bool, accent: Accent, width: f32, marked: bool) {
    list_row_core(p, kit, icon, None, None, name, count, selected, accent, width, (), marked);
}
fn list_row_core(p: &mut ChildSpawnerCommands, kit: &Kit, icon: Icon, mon: Option<Handle<Image>>, item: Option<Handle<Image>>, name: &str, count: &str, selected: bool, accent: Accent, width: f32, extra: impl Bundle, marked: bool) {
    let mut e = p.spawn((
        Node {
            width: px(width),
            height: px(t::ROW_H),
            flex_shrink: 0.,
            align_items: AlignItems::Center,
            padding: UiRect::new(px(t::PAD_DISC), px(t::PAD_END), px(0.), px(0.)),
            column_gap: px(t::CARD_GAP),
            ..default()
        },
        round(t::ROW_H / 2.),
    ));
    e.insert(extra);
    if selected {
        e.insert((kit.fill(accent), BoxShadow(vec![ShadowStyle { color: accent.glow(), x_offset: px(0.), y_offset: px(t::GLOW_SMALL.0), spread_radius: px(0.), blur_radius: px(t::GLOW_SMALL.1) }])));
    }
    let ink = if selected { kit.on_fill(accent) } else { t::INK };
    e.with_children(|r| {
        r.spawn((
            Node { width: px(t::ROW_ICON), height: px(t::ROW_ICON), flex_shrink: 0., align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
            BackgroundColor(if selected { t::ON_ACCENT } else { t::PAPER_2 }),
            round(t::ROW_ICON / 2.),
        ))
        .with_children(|disc| match (mon, item) {
            (Some(img), _) => {
                disc.spawn((mon_icon_image(img, t::UNTINTED), Node { width: px(t::ROW_MON_ICON), height: px(t::ROW_MON_ICON), ..default() }));
            }
            (None, Some(img)) => {
                disc.spawn((ImageNode::new(img), Node { width: px(t::ROW_ICON_ART), height: px(t::ROW_ICON_ART), ..default() }));
            }
            (None, None) => {
                disc.spawn(icon_image(kit, icon, t::ROW_ICON_ART, t::UNTINTED));
            }
        });
        r.spawn((Node { flex_grow: 1., ..default() }, kit.text(t::ROW_NAME, name, ink)));
        if marked {
            r.spawn((
                Node { width: px(t::ROW_MARK), height: px(t::ROW_MARK), flex_shrink: 0., ..default() },
                BackgroundColor(if selected { t::ON_ACCENT } else { t::FLAME }),
                round(t::ROW_MARK / 2.),
            ));
        }
        r.spawn(kit.text(t::ROW_COUNT, count, if selected { ink } else { t::INK_SOFT }));
    });
}

/// A device glyph: round for A B X Y, a pill for LB RB and keyboard keys.
pub fn glyph(p: &mut ChildSpawnerCommands, kit: &Kit, label: &str) {
    glyph_look(p, kit, label, None);
}

/// A glyph in the prompt bar's light (None) or on an accent's fill: the cue (`wait_cue`) stands on a light box and on a dark one.
fn glyph_look(p: &mut ChildSpawnerCommands, kit: &Kit, label: &str, accent: Option<Accent>) {
    let round_glyph = label.chars().count() == 1;
    let mut g = p.spawn((
        Node {
            min_width: px(t::GLYPH),
            height: px(t::GLYPH),
            padding: UiRect::horizontal(px(if round_glyph { 0. } else { t::GLYPH_PAD })),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        round(t::GLYPH / 2.),
    ));
    match accent {
        None => g.insert(BackgroundColor(t::ON_ACCENT)),
        Some(a) => g.insert(kit.fill(a)),
    };
    let ink = accent.map_or(t::INK, |a| kit.on_fill(a));
    g.with_child(kit.text(if round_glyph { t::GLYPH_TEXT } else { t::GLYPH_WIDE_TEXT }, label, ink));
}

/// Marks a button cue (`wait_cue`) so `bob_wait_cues` moves it.
#[derive(Component)]
pub struct WaitCue;

/// The button a waiting line asks for, in the corner of its box, as Let's Go's message window shows its cursor
/// (BL-3226): the prompt bar's own glyph for `label` (on the flame fill, which stands on the paper box and the dark one
/// alike), at the cursor's share of the box, bobbing (`bob_wait_cues`). One part
/// for every box where a line waits for the button: the battle's and the field's text panel, `text_box`, `question_box`.
/// The box must be a container (every node is one); the cue takes no room in its layout.
pub fn wait_cue(p: &mut ChildSpawnerCommands, kit: &Kit, label: &str) {
    p.spawn((
        WaitCue,
        UiTransform::default(),
        Node {
            position_type: PositionType::Absolute,
            right: px(t::CUE_RIGHT),
            bottom: px(t::CUE_BOTTOM),
            height: px(t::CUE_H),
            align_items: AlignItems::Center,
            ..default()
        },
    ))
    .with_children(|c| glyph_look(c, kit, label, Some(Accent::Flame)));
}

/// The cue's bob: a transform only (the box's layout never moves), `CUE_BOB` pixels over `CUE_BOB_SECS`.
pub fn bob_wait_cues(time: Res<Time<Real>>, mut cues: Query<&mut UiTransform, With<WaitCue>>) {
    let y = bob_offset(time.elapsed_secs());
    for mut tf in &mut cues {
        let want = Val2::px(0., y);
        if tf.translation != want {
            tf.translation = want;
        }
    }
}

/// The cue's offset (pixels, down is positive) at `secs`: an even swing of `CUE_BOB` pixels in all.
pub fn bob_offset(secs: f32) -> f32 {
    t::CUE_BOB / 2. * (secs / t::CUE_BOB_SECS * std::f32::consts::TAU).sin()
}

/// Tabs in a header: LB, the pills, RB. Selected: paper with ink; the others the accent's deep shade.
pub fn tabs(p: &mut ChildSpawnerCommands, kit: &Kit, accent: Accent, labels: &[&str], selected: usize, lb: &str, rb: &str) {
    p.spawn(Node { align_items: AlignItems::Center, column_gap: px(t::TAB_GAP), ..default() }).with_children(|r| {
        glyph(r, kit, lb);
        for (i, l) in labels.iter().enumerate() {
            let on = i == selected;
            let (bg, ink) = match (on, kit.mock) {
                (true, _) => (t::PAPER, t::INK),
                (false, true) => (t::PILL, t::ON_ACCENT),
                (false, false) => (accent.fill().0, accent.text()),
            };
            r.spawn((
                Node { height: px(t::TAB_H), padding: UiRect::horizontal(px(t::TAB_PAD)), align_items: AlignItems::Center, ..default() },
                BackgroundColor(bg),
                round(t::TAB_H / 2.),
            ))
            .with_child(kit.text(t::TAB, *l, ink));
        }
        glyph(r, kit, rb);
    });
}

// ---- Chips, panels, header ----------------------------------------------------------------------------

/// A top chip: place and time, or money.
pub fn info_chip(p: &mut ChildSpawnerCommands, kit: &Kit, icon: Icon, main: &str, small: Option<&str>) {
    info_chip_marked(p, kit, icon, main, small, None);
}

/// The same chip with a small mark after its text (the field's place chip: a sun or a moon, TD-14).
pub fn info_chip_marked(p: &mut ChildSpawnerCommands, kit: &Kit, icon: Icon, main: &str, small: Option<&str>, mark: Option<Icon>) {
    p.spawn((
        Node {
            height: px(t::CHIP_H),
            padding: UiRect::new(px(t::CHIP_PAD.0), px(t::CHIP_PAD.1), px(0.), px(0.)),
            align_items: AlignItems::Center,
            column_gap: px(t::CHIP_INNER_GAP),
            ..default()
        },
        BackgroundColor(t::PAPER_SOFT),
        round(t::CHIP_H / 2.),
        shadow(t::SHADOW_CHIP),
    ))
    .with_children(|c| {
        c.spawn(icon_image(kit, icon, t::CHIP_ICON, t::UNTINTED));
        c.spawn(kit.text(t::CHIP, main, t::INK));
        if let Some(s) = small {
            c.spawn(kit.text(t::BODY_SMALL, s, t::INK_SOFT));
        }
        if let Some(mark) = mark {
            c.spawn(icon_image(kit, mark, t::CHIP_ICON, t::UNTINTED));
        }
    });
}

/// A panel on a light screen; `build` fills it.
pub fn panel(p: &mut ChildSpawnerCommands, node: Node, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn((node, BackgroundColor(t::PAPER), round(t::PANEL_RADIUS), shadow(t::SHADOW_ON_PAPER))).with_children(build);
}

/// A full screen's header band: accent gradient, icon disc, title, and a right-hand area.
pub fn header(p: &mut ChildSpawnerCommands, kit: &Kit, accent: Accent, icon: Icon, title: &str, right: impl FnOnce(&mut ChildSpawnerCommands)) {
    let stops = if kit.mock {
        let (dark, main, light) = accent.ramp();
        vec![ColorStop::new(dark, percent(0.)), ColorStop::new(main, percent(45.)), ColorStop::new(light, percent(100.))]
    } else {
        let (deep, main) = accent.fill();
        vec![ColorStop::new(deep, percent(0.)), ColorStop::new(main, percent(100.))]
    };
    p.spawn((
        Node {
            width: percent(100.),
            height: px(t::HEADER_H),
            flex_shrink: 0.,
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(px(t::MARGIN)),
            column_gap: px(t::HEADER_GAP),
            ..default()
        },
        BackgroundGradient::from(LinearGradient::new(t::SELECT_ANGLE.to_radians(), stops)),
    ))
    .with_children(|h| {
        h.spawn((
            Node { width: px(t::HEADER_ICON), height: px(t::HEADER_ICON), flex_shrink: 0., align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
            BackgroundColor(t::ON_ACCENT),
            round(t::HEADER_ICON / 2.),
        ))
        .with_child(icon_image(kit, icon, t::HEADER_ICON_ART, t::UNTINTED));
        h.spawn(kit.text(t::TITLE, title, kit.on_fill(accent)));
        h.spawn(Node { flex_grow: 1., justify_content: JustifyContent::End, align_items: AlignItems::Center, column_gap: px(t::TAB_GAP), ..default() })
            .with_children(right);
    });
}

/// The big disc at another size: the same disc drawn at its own size and scaled about its centre inside a box of the size asked, so the
/// layout takes the smaller size.
pub fn big_disc_sized(p: &mut ChildSpawnerCommands, kit: &Kit, picture: Option<Portrait>, size: f32) {
    if (size - t::BIG_DISC).abs() < 0.5 {
        return big_disc(p, kit, picture);
    }
    let k = size / t::BIG_DISC;
    let off = (size - t::BIG_DISC) / 2.;
    p.spawn(Node { width: px(size), height: px(size), flex_shrink: 0., ..default() }).with_children(|b| {
        b.spawn((
            Node { position_type: PositionType::Absolute, left: px(off), top: px(off), width: px(t::BIG_DISC), height: px(t::BIG_DISC), ..default() },
            UiTransform { scale: Vec2::splat(k), ..default() },
        ))
        .with_children(|inner| big_disc(inner, kit, picture));
    });
}

/// Whether the big disc draws a ground shadow under its picture: for a Pokemon (a model, FireRed's battle picture) and the bare disc, not for an item.
pub fn grounded(picture: Option<&Portrait>) -> bool {
    !matches!(picture, Some(Portrait::Item(_)))
}

/// The big disc with its radial light, ground shadow and the model (`model`: drawn larger than the disc,
/// standing out of it) or an item (centred, smaller) on it.
pub fn big_disc(p: &mut ChildSpawnerCommands, kit: &Kit, picture: Option<Portrait>) {
    let letter = matches!(picture, Some(Portrait::Letter(_)));
    let mut disc = p.spawn((Node { width: px(t::BIG_DISC), height: px(t::BIG_DISC), flex_shrink: 0., ..default() }, round(t::BIG_DISC / 2.)));
    if letter {
        disc.insert(BackgroundColor(t::LETTER_DISC));
    } else {
        disc.insert(disc_light(t::BIG_DISC_MID, t::BIG_DISC_EDGE));
    }
    disc.with_children(|d| {
            if letter {
                if let Some(picture) = &picture {
                    picture_in(d, kit, picture, false, true);
                }
                return;
            }
            // The ground shadow is a Pokemon's (it stands on it). An item's picture (the BAG, the shops, a held item) has none: the dark bar
            // under it looked like a stray line (the owner's find, 0.17.3).
            if grounded(picture.as_ref()) {
                d.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(t::GROUND_INSET),
                        right: px(t::GROUND_INSET),
                        bottom: px(t::GROUND_BOTTOM),
                        height: px(t::GROUND_H),
                        ..default()
                    },
                    BackgroundColor(t::GROUND_SHADOW),
                    round(t::GROUND_H / 2.),
                    BoxShadow(vec![ShadowStyle { color: t::GROUND_SHADOW, x_offset: px(0.), y_offset: px(0.), spread_radius: px(0.), blur_radius: px(t::GROUND_BLUR) }]),
                ));
            }
            if let Some(picture) = &picture {
                picture_in(d, kit, picture, false, true);
            }
        });
}

/// A Pokemon's (or an item's) picture inside its disc: a card's (`big` false) or the big disc.
fn picture_in(d: &mut ChildSpawnerCommands, kit: &Kit, picture: &Portrait, fainted: bool, big: bool) {
    let disc = if big { t::BIG_DISC } else { t::CARD_DISC };
    // Centred, raised by half the ground shadow in the big disc so it stands on it.
    let centred = |size: f32| ((disc - size) / 2., (disc - size) / 2. - if big { t::GROUND_H / 2. } else { 0. }, size);
    let (img, (left, top, size)) = match picture {
        Portrait::Model(img) if big => (img, (t::BIG_PICTURE_OFFSET.0, t::BIG_PICTURE_OFFSET.1, t::BIG_PICTURE)),
        Portrait::Model(img) => (img, (t::PORTRAIT_OFFSET.0, t::PORTRAIT_OFFSET.1, t::PORTRAIT)),
        Portrait::Battle(img) => (img, centred(if big { t::BATTLE_BIG } else { t::BATTLE_CARD })),
        // An item has no shadow under it: it is in the disc's middle.
        Portrait::Item(img) => (img, ((disc - t::BIG_ITEM) / 2., (disc - t::BIG_ITEM) / 2., t::BIG_ITEM)),
        Portrait::Icon(img) => {
            // FireRed's 32 by 32 frame in the middle of the disc, at its size.
            let (left, top, size) = centred(if big { t::BIG_MON_ICON } else { t::CARD_MON_ICON });
            d.spawn((mon_icon_image(img.clone(), if fainted { t::FAINTED_PORTRAIT } else { t::UNTINTED }), Node { position_type: PositionType::Absolute, left: px(left), top: px(top), width: px(size), height: px(size), ..default() }));
            return;
        }
        Portrait::Letter(ch) => {
            d.spawn(Node { width: percent(100.), height: percent(100.), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() })
                .with_child(kit.text(if big { t::LETTER_BIG } else { t::LETTER_CARD }, ch.to_string(), t::LETTER_INK));
            return;
        }
    };
    let tint = if fainted { t::FAINTED_PORTRAIT } else { t::UNTINTED };
    d.spawn((
        ImageNode::new(img.clone()).with_color(tint),
        Node { position_type: PositionType::Absolute, left: px(left), top: px(top), width: px(size), height: px(size), ..default() },
    ));
}

/// A box slot (BL-3011): a disc with the Pokémon's picture, or a faint ring when empty; the cursor's slot
/// in the accent, a held one lifted with a glow.
pub fn box_slot(p: &mut ChildSpawnerCommands, kit: &Kit, picture: Option<Portrait>, selected: bool, held: bool, accent: Accent) {
    box_slot_tinted(p, kit, picture, selected, held, accent, t::UNTINTED);
}

/// `box_slot` with its picture multiplied by `tint` (the Trainer Card's photo, whose print has a colour cast).
pub fn box_slot_tinted(p: &mut ChildSpawnerCommands, kit: &Kit, picture: Option<Portrait>, selected: bool, held: bool, accent: Accent, tint: Color) {
    let mut e = p.spawn((
        Node {
            width: px(t::BOX_SLOT),
            height: px(t::BOX_SLOT),
            flex_shrink: 0.,
            border: UiRect::all(px(t::BOX_RING)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        round(t::BOX_SLOT / 2.),
        BorderColor::all(if selected { accent.main() } else if picture.is_some() { t::CLEAR } else { t::TRACK }),
    ));
    if picture.is_some() {
        e.insert(disc_light(t::DISC_MID, t::DISC_EDGE));
    }
    if held {
        e.insert(BoxShadow(vec![ShadowStyle { color: accent.glow(), x_offset: px(0.), y_offset: px(t::GLOW_SMALL.0), spread_radius: px(0.), blur_radius: px(t::GLOW_SMALL.1) }]));
    }
    e.with_children(|d| match picture {
        Some(Portrait::Letter(ch)) => {
            d.spawn(kit.text(t::LETTER_CARD, ch.to_string(), t::LETTER_INK));
        }
        Some(Portrait::Icon(img)) => {
            d.spawn((mon_icon_image(img, tint), Node { width: px(t::ROW_MON_ICON), height: px(t::ROW_MON_ICON), ..default() }));
        }
        Some(Portrait::Battle(img) | Portrait::Model(img) | Portrait::Item(img)) => {
            d.spawn((ImageNode::new(img).with_color(tint), Node { width: px(t::BOX_SLOT_PICTURE), height: px(t::BOX_SLOT_PICTURE), ..default() }));
        }
        None => {}
    });
}

/// The help line above the prompt bar. A text box is never drawn empty (BL-3245): with nothing to say there is no line.
/// The text box at the bottom of a screen (the smoke checks it covers no panel).
#[derive(Component)]
pub struct HelpBox;

pub fn help_line(p: &mut ChildSpawnerCommands, kit: &Kit, text: &str) {
    if text.trim().is_empty() {
        return;
    }
    p.spawn((
        HelpBox,
        Node {
            position_type: PositionType::Absolute,
            left: px(t::MARGIN),
            right: px(t::MARGIN),
            bottom: px(t::HELP_BOTTOM),
            height: px(t::HELP_H),
            padding: UiRect::horizontal(px(t::HELP_PAD)),
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(t::PAPER_SOFT),
        round(t::HELP_H / 2.),
        shadow(t::SHADOW_CHIP),
    ))
    .with_child(kit.text(t::BODY, text, t::INK));
}

/// The prompt bar: glyph and action pairs, right-aligned (the device in use, D-47).
pub fn prompt_bar(p: &mut ChildSpawnerCommands, kit: &Kit, items: &[(&str, &str)]) {
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0.),
            right: px(0.),
            bottom: px(0.),
            height: px(t::PROMPT_H),
            padding: UiRect::horizontal(px(t::MARGIN)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::End,
            column_gap: px(t::PROMPT_GAP),
            ..default()
        },
        BackgroundColor(t::BAR),
    ))
    .with_children(|b| {
        for (g, action) in items {
            b.spawn(Node { align_items: AlignItems::Center, column_gap: px(t::PROMPT_INNER_GAP), ..default() }).with_children(|i| {
                glyph(i, kit, g);
                i.spawn(kit.text(t::PROMPT, *action, t::ON_ACCENT));
            });
        }
    });
}

/// The game's name and version as the build carries them, for the left end of the prompt bar.
pub fn version_line() -> String {
    format!("FireRed Reforged 3D {}", env!("CARGO_PKG_VERSION"))
}

/// The version at the left end of the prompt bar, small and quiet (owner, 2026-11-29: "Add current version
/// somewhere relevant like in pause screen or inside options menu"). Drawn on the start menu and on OPTION.
#[derive(Component)]
pub struct VersionMark;
pub fn version_mark(p: &mut ChildSpawnerCommands, kit: &Kit) {
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(t::MARGIN),
            bottom: px(0.),
            height: px(t::PROMPT_H),
            align_items: AlignItems::Center,
            ..default()
        },
        VersionMark,
    ))
    .with_child(kit.text(t::BODY_SMALL, version_line(), t::BATTLE_INK_SOFT));
}

/// A question with Yes and No, or a "how many" stepper (Toss), in a centred panel.
/// A dialog's YES (true) or NO button, for the mouse (the screens that read it answer on a click).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogAnswer(pub bool);

pub fn dialog(p: &mut ChildSpawnerCommands, kit: &Kit, question: &str, yes_selected: bool, stepper: Option<u16>, accent: Accent) {
    panel(
        p,
        Node { width: px(t::DIALOG_W), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() },
        |d| {
            d.spawn(kit.text(t::BODY, question, t::INK));
            if let Some(n) = stepper {
                let step = |s: &mut ChildSpawnerCommands, label: &str| {
                    s.spawn((
                        Node { width: px(t::PANEL_BUTTON_H), height: px(t::PANEL_BUTTON_H), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
                        BackgroundColor(t::PAPER_2),
                        round(t::PANEL_BUTTON_H / 2.),
                    ))
                    .with_child(kit.text(t::DETAIL_NUMBER, label, t::INK));
                };
                d.spawn(Node { align_items: AlignItems::Center, justify_content: JustifyContent::Center, column_gap: px(t::STEPPER_GAP), ..default() }).with_children(|s| {
                    step(s, "−");
                    s.spawn((
                        Node { min_width: px(t::STEPPER_W), height: px(t::PANEL_BUTTON_H), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
                        BackgroundColor(t::PAPER_2),
                        round(t::PANEL_BUTTON_H / 2.),
                    ))
                    .with_child(kit.text(t::DETAIL_NUMBER, format!("× {n}"), t::INK));
                    step(s, "+");
                });
            }
            d.spawn(choice_node(YES_NO)).with_children(|r| {
                panel_button_with(r, kit, if stepper.is_some() { "TOSS" } else { "YES" }, yes_selected, accent, (Button, DialogAnswer(true)));
                panel_button_with(r, kit, if stepper.is_some() { "CANCEL" } else { "NO" }, !yes_selected, accent, (Button, DialogAnswer(false)));
            });
        },
    );
}

// ---- The lists a script asks (choice_list.rs, LP-3) -----------------------------------------------------

/// What a script's list shows: its rows as (left, right) texts, the columns, the window of rows shown, the row under the
/// cursor and whether arrows show that the list goes on above and below.
pub struct ListView<'a> {
    pub rows: &'a [(String, String)],
    pub columns: usize,
    pub first: usize,
    pub shown: usize,
    pub cursor: usize,
    pub arrows: (bool, bool),
}

/// One row of a script's list: its left text and, when it has one, its right text on the right edge (a price, the coins);
/// the row under the cursor in the accent with the pointer, as the shop's BUY list shows its row.
fn choice_row(p: &mut ChildSpawnerCommands, kit: &Kit, left: &str, right: &str, selected: bool, accent: Accent, extra: impl Bundle) {
    let mut e = p.spawn((
        Node {
            height: px(t::CHOICE_ROW_H),
            padding: UiRect::new(px(t::CHOICE_ROW_PAD_L), px(t::CHOICE_ROW_PAD_R), px(0.), px(0.)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            column_gap: px(t::CHOICE_TEXT_GAP),
            ..default()
        },
        round(t::CHOICE_ROW_H / 2.),
    ));
    e.insert(extra);
    if selected {
        e.insert((kit.fill(accent), BoxShadow(vec![ShadowStyle { color: accent.glow(), x_offset: px(0.), y_offset: px(t::GLOW_SMALL.0), spread_radius: px(0.), blur_radius: px(t::GLOW_SMALL.1) }])));
    }
    let ink = if selected { kit.on_fill(accent) } else { t::INK };
    e.with_children(|r| {
        if selected {
            r.spawn((
                ImageNode::new(kit.icons.get(Icon::Pointer)),
                Node { position_type: PositionType::Absolute, left: px(t::CHOICE_POINTER_LEFT), width: px(t::CHOICE_POINTER), height: px(t::CHOICE_POINTER), ..default() },
            ));
        }
        r.spawn(kit.text(t::ROW_NAME, left, ink));
        if !right.is_empty() {
            r.spawn(kit.text(t::ROW_COUNT, right, if selected { ink } else { t::INK_SOFT }));
        }
    });
}

/// A scroll arrow: a small accent disc on the panel's edge with the pointer turned up or down (field_specials.c 1485-1505).
pub fn choice_arrow(p: &mut ChildSpawnerCommands, kit: &Kit, accent: Accent, up: bool) {
    let edge = if up { Node { top: px(-t::CHOICE_ARROW_OUT), ..default() } } else { Node { bottom: px(-t::CHOICE_ARROW_OUT), ..default() } };
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: percent(50.),
            margin: UiRect::left(px(-t::CHOICE_ARROW / 2.)),
            width: px(t::CHOICE_ARROW),
            height: px(t::CHOICE_ARROW),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            top: edge.top,
            bottom: edge.bottom,
            ..default()
        },
        BackgroundColor(accent.main()),
        round(t::CHOICE_ARROW / 2.),
    ))
    .with_children(|d| {
        d.spawn((
            ImageNode::new(kit.icons.get(Icon::Pointer)),
            Node { width: px(t::CHOICE_ARROW_ART), height: px(t::CHOICE_ARROW_ART), ..default() },
            UiTransform { rotation: bevy::math::Rot2::degrees(if up { -90. } else { 90. }), ..default() },
        ));
    });
}

/// A script's list: the game's own panel with its rows in columns, the window of rows shown and the arrows (LP-3, LP-5).
/// `place` is where the panel stands, `extra` goes on the panel and `hit(i)` on row `i` (the mouse's targets).
pub fn choice_panel<H: Bundle>(p: &mut ChildSpawnerCommands, kit: &Kit, view: &ListView, accent: Accent, place: (Val, Val), extra: impl Bundle, hit: impl Fn(usize) -> H) {
    let end = (view.first + view.shown).min(view.rows.len());
    let mut e = p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: place.0,
            top: place.1,
            display: Display::Grid,
            grid_template_columns: RepeatedGridTrack::flex(view.columns.max(1) as u16, 1.),
            padding: UiRect::all(px(t::CHOICE_PAD)),
            row_gap: px(t::CHOICE_ROW_GAP),
            column_gap: px(t::CHOICE_COLUMN_GAP),
            ..default()
        },
        BackgroundColor(t::PAPER),
        round(t::PANEL_RADIUS),
        shadow(t::SHADOW_ON_GAME),
    ));
    e.insert(extra);
    e.with_children(|c| {
        for i in view.first..end {
            let (left, right) = &view.rows[i];
            choice_row(c, kit, left, right, i == view.cursor, accent, hit(i));
        }
        if view.arrows.0 {
            choice_arrow(c, kit, accent, true);
        }
        if view.arrows.1 {
            choice_arrow(c, kit, accent, false);
        }
    });
}

/// The dialogue text box with the speaker's name as a chip: the one part for every box that speaks FireRed's lines
/// (Y-16, Y-17). Its type is `DIALOGUE` and its height two lines of it with the padding, whatever the text.
/// `cue`: the button's label while the line waits for it (`wait_cue`), None while it does not.
pub fn text_box(p: &mut ChildSpawnerCommands, kit: &Kit, speaker: Option<&str>, text: &str, width: f32, cue: Option<&str>) {
    panel(
        p,
        Node { width: px(width), min_height: px(t::TEXT_BOX_H), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::CARD_ROW_GAP), ..default() },
        |b| {
            if let Some(s) = speaker {
                b.spawn((
                    Node { align_self: AlignSelf::Start, height: px(t::SPEAKER_H), padding: UiRect::horizontal(px(t::TAB_PAD)), align_items: AlignItems::Center, ..default() },
                    kit.fill(Accent::Flame),
                    round(t::SPEAKER_H / 2.),
                ))
                .with_child(kit.text(t::PANEL_BUTTON, s, kit.on_fill(Accent::Flame)));
            }
            b.spawn((Text::new(text), kit.fonts.font(t::DIALOGUE).with_line_height(bevy::text::LineHeight::RelativeToFont(t::DIALOGUE_LINE)), TextColor(t::INK)));
            if let Some(label) = cue {
                wait_cue(b, kit, label);
            }
        },
    );
}

/// A question panel's text (the shop's, the BAG's): its own part and size, beside buttons; not FireRed's dialogue box.
/// `cue` as in `text_box`: given where the line waits for the button and not for a choice.
pub fn question_box(p: &mut ChildSpawnerCommands, kit: &Kit, text: &str, width: f32, cue: Option<&str>) {
    panel(
        p,
        Node { width: px(width), min_height: px(t::QUESTION_BOX_H), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::CARD_ROW_GAP), ..default() },
        |b| {
            b.spawn(kit.text(t::BODY, text, t::INK));
            if let Some(label) = cue {
                wait_cue(b, kit, label);
            }
        },
    );
}

/// The name entry (FireRed's naming screen, name_entry.rs): the name so far in slots up to its limit, then
/// the page's keys as rows of panel keys, with FireRed's PAGE, BACK and OK down the right; the highlighted
/// key in the accent. The page's name is on the PAGE key.
/// `picture`: the Pokémon being named, at the start of the name row as in FireRed (BL-3025).
pub fn text_entry(p: &mut ChildSpawnerCommands, kit: &Kit, entry: &super::name_entry::Entry, accent: Accent, picture: Option<Portrait>) {
    use super::name_entry::{Button, PAGES, PAGE_NAMES};
    let highlighted = entry.highlighted();
    let key = |r: &mut ChildSpawnerCommands, label: &str, width: f32, on: bool| {
        r.spawn((
            Node { width: px(width), height: px(t::KEY_H), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
            round(t::KEY_H / 2.),
        ))
        .insert(if on { BackgroundColor(t::CLEAR) } else { BackgroundColor(t::PAPER_2) })
        .insert_if(kit.fill(accent), || on)
        .with_child(kit.text(t::PANEL_BUTTON, label, if on { kit.on_fill(accent) } else { t::INK }));
    };
    p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::KEY_GAP), ..default() }).with_children(|b| {
        // The name so far, one slot per character up to the limit; the next slot underlined in the accent.
        b.spawn(Node { column_gap: px(t::KEY_GAP), justify_content: JustifyContent::Center, align_items: AlignItems::End, ..default() }).with_children(|n| {
            if let Some(picture) = picture {
                box_slot(n, kit, Some(picture), false, false, accent);
            }
            for i in 0..entry.max {
                let c = entry.text.get(i).map_or(String::new(), |c| c.to_string());
                n.spawn((
                    Node { width: px(t::NAME_SLOT_W), height: px(t::NAME_SLOT_H), justify_content: JustifyContent::Center, border: UiRect::bottom(px(t::NAME_SLOT_LINE)), ..default() },
                    BorderColor::all(if i == entry.text.len() { accent.main() } else { t::TRACK }),
                ))
                .with_child(kit.text(t::DETAIL_NUMBER, c, t::INK));
            }
        });
        for (row, keys) in PAGES[entry.page].iter().enumerate() {
            b.spawn(Node { column_gap: px(t::KEY_GAP), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                for (col, ch) in keys.chars().enumerate() {
                    let on = highlighted == Ok(ch) && entry.row == row && entry.col == col;
                    key(r, &ch.to_string(), t::KEY_W, on);
                }
                // The buttons' column, past the longest row.
                let longest = PAGES[entry.page].iter().map(|k| k.chars().count()).max().unwrap_or(0);
                for _ in keys.chars().count()..longest {
                    r.spawn(Node { width: px(t::KEY_W), ..default() });
                }
                let (label, button) = match row {
                    0 => (PAGE_NAMES[(entry.page + 1) % PAGES.len()], Button::Page),
                    1 => ("BACK", Button::Back),
                    2 => ("OK", Button::Ok),
                    _ => ("", Button::Ok),
                };
                if row < 3 {
                    key(r, label, t::KEY_BUTTON_W, highlighted == Err(button));
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::world::CommandQueue;

    /// The card being moved wears its own halo (on the card and its disc), the others none; the pulse never turns it off.
    #[test]
    fn the_picked_up_card_carries_the_move_halo() {
        let (fonts, icons) = (Fonts { bold: Handle::default(), medium: Handle::default() }, crate::ui_icons::Icons::default());
        let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
        let info = CardInfo { name: "SKY".into(), level: 5, hp: 10, max_hp: 20, gender: None, status: None, portrait: Some(Portrait::Letter('S')), tag: None, held: firered_native_prototype::held_items::Mark::None };
        for (state, halos) in [(CardState::PickedUp, 2), (CardState::Selected, 0), (CardState::Normal, 0)] {
            let mut world = World::new();
            world.commands().spawn(Node::default()).with_children(|b| card(b, &kit, &info, state, Accent::Flame));
            world.flush();
            assert_eq!(world.query_filtered::<&BoxShadow, With<MoveHalo>>().iter(&world).count(), halos, "{state:?}");
            let rings: Vec<Color> = world.query_filtered::<&Outline, With<MoveHalo>>().iter(&world).map(|r| r.color).collect();
            assert_eq!(rings, if halos > 0 { vec![t::MOVE_RING] } else { vec![] }, "{state:?}: a solid gold ring on the picked card only");
        }
        assert!((0..32).all(|i| halo_alpha(i as f32 * 0.1) >= t::MOVE_HALO_ALPHA.0 - 0.001));
    }

    /// Every status1 the game can hold, through the one labeller the cards and the battle boxes both use, drawn by the one
    /// badge part: each status gets its own fill, bad poison is the PSN badge (FireRed shows no other), and every badge
    /// is the same size whatever its word (a status coming or going moves nothing beside it).
    #[test]
    fn every_status_is_one_badge_of_one_size_in_its_own_colour() {
        // (the bar beside it, at FireRed's two thresholds: yellow from half down, red from a fifth down)
        for (hp, want) in [(100u16, t::HP_OK), (51, t::HP_OK), (50, t::HP_MID), (21, t::HP_MID), (20, t::HP_LOW), (1, t::HP_LOW)] {
            assert_eq!(hp_colours(hp, 100).1, want, "{hp} of 100");
        }
        let fonts = Fonts { bold: Handle::default(), medium: Handle::default() };
        let mut seen = Vec::new();
        for (status, want) in [(0u32, None), (3, Some("SLP")), (1 << 3, Some("PSN")), (1 << 7, Some("PSN")), (1 << 4, Some("BRN")), (1 << 5, Some("FRZ")), (1 << 6, Some("PAR"))] {
            let word = firered_native_prototype::battle::status_label_of(status);
            assert_eq!(word, want, "status {status:#x}");
            let Some(word) = word else { continue };
            let mut world = World::new();
            let mut queue = CommandQueue::default();
            Commands::new(&mut queue, &world).spawn_empty().with_children(|c| status_badge(c, &fonts, word, t::CARD_BADGE_H));
            queue.apply(&mut world);
            let mut nodes = world.query::<(&Node, &BackgroundColor)>();
            let (node, fill) = nodes.iter(&world).next().expect("a badge");
            assert_eq!(node.width, px(t::CARD_BADGE_H * t::BADGE_ASPECT));
            assert_eq!(node.height, px(t::CARD_BADGE_H));
            if !seen.contains(&fill.0) {
                seen.push(fill.0);
            }
        }
        assert_eq!(seen.len(), 5, "SLP, PSN, BRN, FRZ and PAR each have their own fill");
        assert_ne!(status_colours("FNT").0, status_colours("PSN").0);
    }
}
