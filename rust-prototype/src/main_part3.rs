//! A part of `main.rs` moved out of it whole (tools/split_hot_files.py): nothing here changed but visibility.
use super::*;

pub(crate) fn advance(
    mut s: ResMut<Simulation>,
    p: Res<Preferences>,
    time: Res<Time>,
    replay: Res<smoke::Replay>,
    battle: Res<battle_screen::Screen>,
    scenery: Res<models::Scenery>,
    team: Res<team_screen::Team>,
) {
    s.ticks = 0;
    if p.menu || battle.active || team.open {
        return;
    }
    let free_mode = p.free_move && p.third_person;
    if free_mode != s.free_active && !s.game.busy() {
        s.free = firered_native_prototype::free::Controller::new(&s.game);
        s.free_active = free_mode;
        s.free_prev = None;
    }
    s.accumulator += if replay.enabled {
        1. / TICK_HZ
    } else {
        time.delta_secs_f64().min(0.25) * f64::from(p.game_speed)
    };
    while s.accumulator >= 1. / TICK_HZ {
        s.accumulator -= 1. / TICK_HZ;
        s.ticks += 1;
        let before = s.game.map.clone();
        let controls = s.controls;
        let vector = s.free_vector;
        let active = s.free_active;
        s.free_prev = Some([s.free.position[0], s.free.position[1], s.free.height]);
        let Simulation {
            game, world, free, ..
        } = &mut *s;
        if active {
            free.tick(game, world, vector, controls.run, controls.interact);
        } else {
            game.tick(world, controls);
        }
        s.controls.interact = false;
        if s.game.map != before {
            s.dirty = true;
            s.free_prev = None; // a warp is drawn as a cut, not a slide
            // A door or stair (not a walk across a map's edge) ends in the one move function (BL-2935).
            let seam = s.world.map(&before).connections.iter().any(|c| c.map == s.game.map);
            if !seam {
                let (map, cell, facing) = (s.game.map.clone(), s.game.position, s.game.facing);
                s.place(&map, cell, Some(facing));
                s.went_through = true;
                // A way through ends this frame's steps: the keys held at the door move nobody on the new map before its
                // entry scripts have been looked at (the fade is only a picture over the game), so a scene's walk starts
                // on the cell the player came in on (BL-3197).
                s.accumulator = 0.;
                break;
            }
        }
        // The move invariant (BL-2935), checked in every test run's build: free movement never leaves the
        // player's tile behind (the whiteout fault left it on the old map, where every step was blocked).
        if s.free_active {
            let (f, g) = (s.free.position, s.game.position);
            debug_assert!(
                // The tile follows the position a step behind at a tile's edge (1.51 seen on Route 1), so
                // two tiles: the fault this catches left free movement many tiles away or on another map.
                (f[0] - g.0 as f32).abs() <= 2.0 && (f[1] - g.1 as f32).abs() <= 2.0,
                "BL-2935 move invariant: free movement at {f:?}, the player's tile {g:?} on {}",
                s.game.map
            );
        }
    }
    // The game advances in 59.7 Hz ticks, but the screen refreshes at 60-240 Hz. Drawing the last
    // tick's position showed the player standing still for 1-3 frames and then jumping, against a
    // camera that eases every frame: seen as doubled edges (BL-2867). Draw between the last two
    // ticks instead, by how far the clock is into the next one. Scripted replays keep exact ticks.
    let between = (!replay.enabled && s.blend).then(|| (s.accumulator * TICK_HZ).clamp(0., 1.) as f32);
    if s.free_active {
        let now = [s.free.position[0], s.free.position[1], s.free.height];
        let [x, z, height] = match (between, s.free_prev) {
            // A jump of more than a few steps in one tick is a reset, not movement: no slide.
            (Some(a), Some(prev)) if (now[0] - prev[0]).hypot(now[1] - prev[1]) < 1.0 => {
                [0, 1, 2].map(|i| prev[i] + (now[i] - prev[i]) * a)
            }
            _ => now,
        };
        s.displayed = Vec3::new(x, drawn_y(Some(&*scenery), p.letsgo_scenery, &s.game.map, x, z, height), z);
        s.moving = s.free.moving;
        return;
    }
    s.moving = s.game.busy();
    s.displayed = cell_position(s.game.position);
    s.displayed.y = drawn_y(Some(&*scenery), p.letsgo_scenery, &s.game.map, s.displayed.x, s.displayed.z, 0.);
    if let Some(m) = &s.game.motion {
        if m.target_map == s.game.map {
            let t = match between {
                Some(a) => ((m.ticks as f32 + a) / m.duration as f32).min(1.),
                None => m.progress(),
            };
            let mut displayed = if p.smooth {
                cell_position(m.from).lerp(cell_position(m.to), t)
            } else {
                cell_position(m.to)
            };
            displayed.y = drawn_y(Some(&*scenery), p.letsgo_scenery, &s.game.map, displayed.x, displayed.z, firered_native_prototype::jump_rise(m.jump, t));
            s.displayed = displayed;
        }
    }
}
/// Current value of the setting a settings-menu key toggles.
pub(crate) fn setting_on(p: &Preferences, key: KeyCode) -> bool {
    match key {
        KeyCode::Digit1 => p.orbit,
        KeyCode::Digit2 => p.smooth,
        KeyCode::Digit3 => p.third_person,
        KeyCode::Digit4 => p.diagonal,
        KeyCode::Digit5 => p.free_move,
        KeyCode::Digit6 => p.source_art,
        KeyCode::Digit7 => p.music,
        KeyCode::Digit9 => p.native_state,
        KeyCode::Digit0 => p.field_scripts,
        KeyCode::KeyJ => p.roaming,
        KeyCode::KeyO => p.battle_set,
        KeyCode::KeyV => p.red_model,
        KeyCode::KeyM => p.own.scenes,
        KeyCode::KeyA => p.character_animation,
        KeyCode::KeyT => p.trainer_models,
        KeyCode::KeyP => p.pokemon_models,
        KeyCode::KeyL => p.letsgo_scenery,
        KeyCode::KeyK => p.effects,
        KeyCode::KeyY => p.quick_start,
        KeyCode::KeyG => p.battle_3d,
        KeyCode::KeyH => p.letsgo_shading,
        KeyCode::KeyF => p.fullscreen,
        KeyCode::F20 => p.gpu_preprocessing,
        KeyCode::F34 => p.dense_particles,
        _ => false,
    }
}
/// One more line for the text box (no empty first line when the box holds only this one).
pub(crate) fn add_line(body: &mut String, line: &str) {
    if !body.is_empty() {
        body.push('\n');
    }
    body.push_str(line);
}
/// Where the field's text panel stands, as (left, left margin, width): FireRed's dialogue box (cut to its type,
/// centred) for a line of FireRed's, the wide panel for the game's own longer lines.
pub(crate) fn text_panel_place(box_of_a_line: bool) -> (Val, Val, Val) {
    if box_of_a_line {
        (Val::Percent(50.), Val::Px(-ui_tokens::TEXT_BOX_W / 2.), Val::Px(ui_tokens::TEXT_BOX_W))
    } else {
        (Val::Percent(4.), Val::Px(0.), Val::Percent(92.))
    }
}

pub(crate) fn hud(
    mut s: ResMut<Simulation>,
    p: Res<Preferences>,
    session: Res<persistence::Session>,
    mut hud_text: Single<(&mut Text, &mut TextFont), With<Hud>>,
    fonts: Option<Res<ui_tokens::Fonts>>,
    pad: Res<gamepad::Pad>,
    (field, mut shown, team, menu): (Res<field_screen::Field>, ResMut<TextBoxShown>, Res<team_screen::Team>, Res<start_menu::StartMenu>),
    mut spans: Query<(&HudLine, &mut TextSpan, &mut TextColor)>,
    (mut chip, mut speaker, mut panel): (
        Query<&mut Node, (With<SpeakerChip>, Without<TextPanel>)>,
        Query<&mut Text, (With<SpeakerText>, Without<Hud>)>,
        Query<&mut Node, (With<TextPanel>, Without<SpeakerChip>)>,
    ),
) {
    // The text box shows only while there is something to read (D-102); the field's place, keys and hint
    // are field_hud's. The start menu and the POKéMON screen cover it (BL-2977, BL-2978).
    // Every text shown in FireRed's dialogue box goes through the one paging, whatever made it (Y-17): two lines at a time.
    if let Some((_, pages, _)) = &s.game.dialogue {
        let scrolled = firered_native_prototype::intro::scroll_all(pages);
        if scrolled != *pages {
            if let Some((_, pages, _)) = s.game.dialogue.as_mut() {
                *pages = scrolled;
            }
        }
    }
    let show = text_box_needed(&p, &s, &session, &field) && !menu.open && !team.open && !p.menu && !p.title;
    if shown.0 != show {
        shown.0 = show;
    }
    // While a controller is the last input used, prompts name its buttons.
    let pad_ui = pad.shows_pad();
    let mut body = if p.menu {
        // OPTION draws its own screen (option_screen); the text box is hidden.
        String::new()
    } else if slice_start::needs_starter(&p, &session) && s.game.dialogue.is_none() {
        format!(
            "{}\n{}\nThen explore Pallet Town and Route 1: tall grass has wild Pokemon. {}: OPTION",
            s.world.map(&s.game.map).name,
            if pad_ui {
                gamepad::starter_choices(&pad)
            } else {
                "Choose your partner:   1  Bulbasaur     2  Charmander     3  Squirtle".into()
            },
            if pad_ui { pad.name(bevy::input::gamepad::GamepadButton::Start) } else { "Tab" }
        )
    } else if let Some((_, lines, i)) = &s.game.dialogue {
        // The answers and Continue are in the prompt bar under the box (field_hud::reading).
        field_hud::reading(&lines[*i], pad_ui, &pad, field.choice()).0
    } else {
        String::new()
    };
    // The page's speaker (field_hud::speaker_split): "NAME: ..." gives the chip and loses the prefix; BLUE and RED show the save's names.
    let split = s.game.dialogue.as_ref().filter(|_| !p.menu).map(|(name, lines, i)| field_hud::speaker_split(name, &lines[*i], session.state.player_name(), session.state.rival_name()));
    if let Some((_, rest)) = &split {
        body = field_hud::reading(rest, pad_ui, &pad, field.choice()).0;
    }
    let said = body.len();
    if p.speed_hint.left > 0. && !p.menu {
        let l3 = if pad_ui { pad.name(bevy::input::gamepad::GamepadButton::LeftThumb) } else { "L3" };
        add_line(&mut body, &format!("Game speed {}x. Hold {l3}, or press Z, to change it.", p.game_speed));
    }
    if let Some((line, _)) = &session.notice {
        add_line(&mut body, line);
    }
    if !session.error.is_empty() {
        add_line(&mut body, &session.error);
    }
    // The panel is FireRed's dialogue box, cut to its type and centred, while one of FireRed's lines is said and
    // nothing else is in it. The game's own lines (the first Pokemon's choice, the speed hint, a notice, an error)
    // are longer than any line FireRed's box shows: they keep the wide panel (BL-3214).
    let box_of_a_line = s.game.dialogue.is_some() && !p.menu && body.len() == said;
    let (left, margin, width) = text_panel_place(box_of_a_line);
    for mut node in &mut panel {
        if node.left != left || node.margin.left != margin || node.width != width {
            node.left = left;
            node.margin.left = margin;
            node.width = width;
        }
    }
    // FireRed's lines are set in the dialogue type (Y-17); the hints and notices keep the small one.
    let (text, font) = &mut *hud_text;
    if let (Some(fonts), true) = (&fonts, s.game.dialogue.is_some() && !p.menu) {
        let want = fonts.font(ui_tokens::DIALOGUE).with_line_height(bevy::text::LineHeight::RelativeToFont(ui_tokens::DIALOGUE_LINE));
        if font.font_size != want.font_size || font.font != want.font {
            **font = want;
        }
    } else if font.font_size != 19. || font.font != Handle::default() {
        **font = TextFont { font_size: 19., ..default() };
    }
    if text.0 != body {
        text.0 = body;
    }
    // The speaker's chip, while someone speaks.
    let name = split.as_ref().map_or("", |(chip, _)| chip.as_str());
    for mut t in &mut speaker {
        if t.0 != name {
            t.0 = name.to_string();
        }
    }
    let display = if name.is_empty() { Display::None } else { Display::Flex };
    for mut n in &mut chip {
        if n.display != display {
            n.display = display;
        }
    }
    // The Team screen's slots and PC line follow, each in its own colour.
    let lines: Vec<(String, bool)> = Vec::new();
    for (line, mut span, mut color) in &mut spans {
        let (want, grey) = lines.get(line.0).map_or((String::new(), false), |(t, g)| (font_safe(&format!("\n{t}")), *g));
        if span.0 != want {
            span.0 = want;
        }
        let c = if grey { HUD_GREY } else { HUD_TEXT };
        if color.0 != c {
            color.0 = c;
        }
    }
}
/// The button's cue in the text panel's corner while a line waits for it (BL-3226): a battle line the director holds for the
/// button, or a field line of a person (no list under it; the prompt bar says Continue). One part draws it
/// (`ui_parts::wait_cue`, as for every box where a line waits); it is drawn again only when what it shows changes.
pub(crate) fn panel_cue(
    mut c: Commands,
    panel: Single<Entity, With<TextPanel>>,
    (s, p, pad, field, battle, director, shown): (
        Res<Simulation>,
        Res<Preferences>,
        Res<gamepad::Pad>,
        Res<field_screen::Field>,
        Res<battle_screen::Screen>,
        Res<battle_director::Director>,
        Res<TextBoxShown>,
    ),
    (fonts, icons): (Option<Res<ui_tokens::Fonts>>, Option<Res<ui_icons::Icons>>),
    log_box: Query<Entity, With<battle_screen::LogBox>>,
    cues: Query<(Entity, &ChildOf), With<ui_parts::WaitCue>>,
    mut drawn: Local<Option<(String, Entity)>>,
) {
    // The battle's own text box while a battle shows (the field's panel is hidden then), else the field's panel.
    let target = if battle.active { log_box.single().ok() } else { Some(*panel) };
    let pad_ui = pad.shows_pad();
    let want = if battle.active {
        (battle.integrated && director.waiting_for_button()).then(|| field_hud::confirm_key(pad_ui, &pad))
    } else if shown.0 && !p.menu && !p.title {
        s.game.dialogue.as_ref().filter(|_| field.choice().is_none() && field.waits_for_button()).map(|_| field_hud::confirm_key(pad_ui, &pad))
    } else {
        None
    };
    let want = want.zip(target);
    if *drawn == want {
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    for (cue, parent) in &cues {
        if parent.parent() == *panel || log_box.get(parent.parent()).is_ok() {
            c.entity(cue).despawn();
        }
    }
    if let Some((label, to)) = &want {
        let kit = ui_parts::Kit { fonts: &fonts, icons: &icons, mock: false };
        c.entity(*to).with_children(|b| ui_parts::wait_cue(b, &kit, label));
    }
    *drawn = want;
}
/// Shows the speed badge in the top-right corner while the field runs faster than 1x (D-24).
pub(crate) fn speed_badge(
    p: Res<Preferences>,
    battle: Res<battle_screen::Screen>,
    mut badge: Single<&mut Visibility, With<SpeedBadge>>,
    mut text: Single<&mut Text, With<SpeedBadgeText>>,
) {
    let want = if p.game_speed > 1 && !battle.active { Visibility::Inherited } else { Visibility::Hidden };
    if **badge != want {
        **badge = want;
    }
    let label = format!("{}x", p.game_speed);
    if text.0 != label {
        text.0 = label;
    }
}
/// The bundled UI font has no accented glyphs; show "Pokemon" instead of a missing box.
pub(crate) fn font_safe_spans(mut q: Query<&mut TextSpan, Changed<TextSpan>>) {
    for mut t in &mut q {
        if t.0.contains(['\u{2640}', '\u{2642}']) {
            let fixed = font_safe(&t.0);
            if fixed != t.0 {
                t.0 = fixed;
            }
        }
    }
}
pub(crate) fn font_safe_text(mut q: Query<&mut Text, Changed<Text>>) {
    for mut t in &mut q {
        if t.0.contains(['\u{2640}', '\u{2642}']) {
            let fixed = font_safe(&t.0);
            if fixed != t.0 {
                t.0 = fixed;
            }
        }
    }
}
/// The text with the characters the UI font (Poppins, BL-2961 U-3) lacks replaced. Poppins writes é,
/// the ellipsis and curly quotes, so "POKéMON" is written as FireRed writes it; only the gender signs
/// have no glyph there and become the signs fonts' own male and female signs.
pub(crate) fn font_safe(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            // No glyph in Poppins: the signs fonts draw them as FireRed does (make_signs_font.py).
            '\u{2640}' => out.push(firered_native_prototype::FEMALE_SIGN),
            '\u{2642}' => out.push(firered_native_prototype::MALE_SIGN),
            _ => out.push(c),
        }
    }
    out
}
/// `--no-hud` (screenshots, store art): hide every UI panel (text box, battle panels) so only the
/// 3D scene shows. The scene itself is a full-window UI image, so that one root stays visible.
/// Only for that one run; normal play always shows the text box.
pub(crate) fn screenshot_without_ui(mut roots: Query<(&mut Visibility, Has<ImageNode>), (With<Node>, Without<ChildOf>)>) {
    for (mut visibility, is_scene) in &mut roots {
        let want = if is_scene { Visibility::Inherited } else { Visibility::Hidden };
        if *visibility != want {
            *visibility = want;
        }
    }
}
/// The most frames a second a test run draws (`--max-fps`), or no limit.
#[derive(Resource)]
pub(crate) struct MaxFps(pub(crate) Option<f64>);

/// Holds the frame back until its share of the second has passed.
pub(crate) fn max_fps(cap: Res<MaxFps>, mut last: Local<Option<std::time::Instant>>) {
    if let (Some(fps), Some(at)) = (cap.0, *last) {
        let want = std::time::Duration::from_secs_f64(1. / fps);
        // The time left is worked out once per turn: reading the clock twice let it pass the limit between
        // the two readings.
        while let Some(left) = want.checked_sub(at.elapsed()).filter(|d| !d.is_zero()) {
            // Sleep for most of it, then turn in place: a sleep alone overshoots by up to a millisecond.
            if left > std::time::Duration::from_micros(1500) {
                std::thread::sleep(left - std::time::Duration::from_micros(1000));
            } else {
                std::hint::spin_loop();
            }
        }
    }
    *last = Some(std::time::Instant::now());
}

pub(crate) fn capture_frame(mut c: ResMut<Capture>, mut commands: Commands, mut exit: MessageWriter<AppExit>, time: Res<Time<Real>>, shots: Res<world_shots::WorldShots>, walk: Res<walk_check::Walk>) {
    // With --shots the capture folder takes a sheet of pictures (world_shots), with --walk the walk's log, not the one picture.
    if c.path.is_none() || shots.active() || walk.active() {
        return;
    }
    c.frame += 1;
    let due = match c.after {
        Some(secs) => time.elapsed_secs() >= secs && c.frame >= 160,
        None => c.frame == 160,
    };
    if due && c.shot_frame.is_none() {
        c.shot_frame = Some(c.frame);
        let path = c.path.clone().unwrap();
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    }
    // Leave enough frames for GPU readback and PNG writing.
    if c.shot_frame.is_some_and(|f| c.frame == f + 40) {
        exit.write(AppExit::Success);
    }
}

/// GetCurrentRegionMapSectionId: the map section the player stands in, kept where the core rules read it (the place a Pokemon is met,
/// and the extra friendship when it grows fond there).
pub(crate) fn keep_region_section(s: Res<Simulation>) {
    firered_native_prototype::core::set_region_section(firered_native_prototype::town_map::section_of(&s.world, &s.game.map));
}
