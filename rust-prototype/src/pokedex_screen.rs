//! The POKéDEX (menu look step L6, BL-2981; designs BL-2961 section 5, BL-2871 5.4): the start menu's first
//! entry once the player has the Pokédex (FLAG_SYS_POKEDEX_GET). A green header with FireRed's SEEN and OWN
//! totals; the Kanto list in order (the National list once it is enabled): number, name, a mark for caught
//! and one for seen, "-----" for a kind not seen yet; a panel for the highlighted kind with its picture,
//! FireRed's category, height and weight (FireRed USA's feet and pounds) and, once caught, FireRed's
//! entry text. Up and down move (held: they repeat, the list end to end in under 6 s); left and right
//! jump a page. LB / RB (Q / E) change the tab (D-97): the list, and FOUND HERE, the wild kinds of the
//! map the player stands on that they have met there, with their levels (BL-2910; M-9: never the ones not
//! met yet). B closes it and the menu comes back. The picture is FireRed's battle picture or the letter
//! disc for now; the 3D model on the big disc comes with the menu's polish pass (provisional, P-9).
use super::persistence;
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, Kit, Portrait};
use super::ui_tokens::{self as t, Accent, Fonts};
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;
use firered_native_prototype::core::{Data, State};
use firered_native_prototype::encounter::{WildGroup, whats_here};

/// FLAG_SYS_POKEDEX_GET (set when Oak gives the Pokédex; the quick start sets it).
pub(super) const POKEDEX_FLAG: u16 = 0x829;
/// Rows shown at once, and one page for left / right.
pub(super) const ROWS: usize = 8;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shown {
    pub seen: u16,
    pub owned: u16,
    /// The rows on screen: number, name ("-----" unseen), caught, seen.
    pub rows: Vec<(u16, String, bool, bool)>,
    pub cursor_number: u16,
    /// The panel: name, category line, height, weight, entry text (empty until caught).
    pub panel: Vec<String>,
    pub prompts: Vec<(String, String)>,
    /// 0 the list, 1 FOUND HERE.
    pub tab: usize,
    /// FV-8: the form shown of the kind highlighted (0 the Kanto form), and how many forms of it are known (1 when the page has none to switch to).
    pub form: u8,
    pub forms: usize,
    /// FOUND HERE: the place, then each kind met there: name, levels, caught. `None`: no wild Pokémon here.
    pub place: String,
    pub here: Option<Vec<(String, String, bool)>>,
    /// RM-8: where the player's roamer is now, when the kind highlighted is the roamer and it has been seen: FireRed's area page marks the
    /// map section of its current place (wild_pokemon_area.c, GetRoamerLocationMapSectionId). The line, "AREA  ROUTE 5".
    pub area: Option<String>,
    /// The AREA tab: the highlighted kind's name and its page (the markers of FireRed's area map, the islands unlocked), or the named error that
    /// stopped it; `None` on the other tabs.
    pub area_page: Option<(String, Result<firered_native_prototype::pokedex_area::AreaPage, String>)>,
}

/// RM-8: the area line for the roamer's map, by the map's name ("Route 21 North" is FireRed's map section ROUTE 21).
pub(super) fn area_line(map_name: &str) -> String {
    let name = map_name.to_uppercase();
    format!("AREA  {}", name.trim_end_matches(" NORTH").trim_end_matches(" SOUTH"))
}

/// The tabs, in order. AREA is FireRed's own page of the kind highlighted: where on the Town Map it lives.
pub(super) const TABS: [&str; 3] = ["LIST", "FOUND HERE", "AREA"];

/// The tab Q or E goes to from `tab`, and the one its prompt names: the next tab, passing over AREA while the kind highlighted has not been
/// seen (FireRed opens a kind's page, and so its AREA page, only for a kind seen: pokedex_screen.c 1621).
pub(super) fn next_tab(tab: usize, highlighted_seen: bool) -> usize {
    let next = (tab + 1) % TABS.len();
    if next == 2 && !highlighted_seen { (next + 1) % TABS.len() } else { next }
}

#[derive(Resource, Default)]
pub(super) struct PokedexScreen {
    pub open: bool,
    pub just_closed: bool,
    pub cursor: usize,
    pub tab: usize,
    /// FV-8: the form shown of the highlighted kind (X, or Y on a controller, switches it); back to the Kanto form when the cursor moves.
    pub form: u8,
    /// The highlighted kind's model key while it is caught (dex_model.rs draws it live).
    pub model_key: Option<String>,
    pub root: Option<Entity>,
    drawn: Option<String>,
    pub shown: Shown,
    /// The AREA page the screen has put up: the kind's number, and whether its map picture is up (false: the page says what stopped it).
    /// None on the other tabs. The sign a picture of the page waits for.
    pub area_drawn: Option<(u16, bool)>,
}

impl PokedexScreen {
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_closed
    }
}

/// The list's kinds by Pokédex number, 1 to 151 (or 386 with the National Pokédex).
pub(super) fn dex_list(data: &Data, national: bool) -> Vec<(u16, u16)> {
    let last = if national { 386 } else { 151 };
    let mut by_number: Vec<(u16, u16)> = data.species.iter().filter(|(_, s)| s.dex >= 1 && s.dex <= last).map(|(id, s)| (s.dex, *id)).collect();
    by_number.sort();
    by_number.dedup_by_key(|(n, _)| *n);
    by_number
}

/// FireRed (USA)'s height and weight lines from the data's decimetres and hectograms (pokedex.c
/// PrintMonHeight / PrintMonWeight): feet and inches, pounds to one decimal.
pub(super) fn height_weight(data: &Data, species: u16) -> (String, String) {
    height_weight_of(data, species, 0)
}
/// `height_weight` for a kind's form.
pub(super) fn height_weight_of(data: &Data, species: u16, form: u8) -> (String, String) {
    if let Some(mega) = mega_look(form) {
        return height_weight_dm_hg((mega.height_m * 10.0).round() as u32, mega.weight_hg() as u32);
    }
    let Some(s) = data.kind_row(species, form) else { return ("?'??\"".into(), "????.? lbs.".into()) };
    height_weight_dm_hg(u32::from(s.height_dm), u32::from(s.weight_hg))
}

/// SZ-3: `height_weight_of` for one Pokemon, its height and weight scaled by its height scalar (size.rs `scaled`: 0.80 to 1.20 times).
pub(super) fn height_weight_sized(data: &Data, species: u16, form: u8, size: u8) -> (String, String) {
    let Some(s) = data.kind_row(species, form) else { return height_weight_of(data, species, form) };
    height_weight_dm_hg(firered_native_prototype::size::scaled(u32::from(s.height_dm), size), firered_native_prototype::size::scaled(u32::from(s.weight_hg), size))
}

/// The look codes from here up are Mega Evolutions: `MEGA_LOOK` + the form's place in the table (MG-14); below it the regional forms (FV-8).
pub(super) const MEGA_LOOK: u8 = 100;

/// The Mega form a look code stands for, when it is one.
pub(super) fn mega_look(code: u8) -> Option<&'static firered_native_prototype::mega::Form> {
    code.checked_sub(MEGA_LOOK).and_then(|i| firered_native_prototype::mega::forms().get(usize::from(i)))
}

/// Height (decimetres) and weight (hectograms) as the page writes them.
fn height_weight_dm_hg(dm: u32, hg: u32) -> (String, String) {
    // pokedex.c: inches = height * 10000 / 254 and pounds = weight * 100000 / 4536, rounded at the last digit.
    let round = |v: u32| if v % 10 >= 5 { v / 10 + 1 } else { v / 10 };
    let inches = round(dm * 10000 / 254);
    let tenths = round(hg * 100000 / 4536);
    (format!("{}'{:02}\"", inches / 12, inches % 12), format!("{}.{} lbs.", tenths / 10, tenths % 10))
}

/// FOUND HERE's rows for a map's land table: the kinds met there, most common first, with their levels.
/// `None` when the map has no wild Pokémon on land.
pub(super) fn found_here(data: &Data, st: &State, map: &str, land: Option<&WildGroup>) -> Option<Vec<(String, String, bool)>> {
    found_here_with(data, st, map, land, &[])
}

/// FOUND HERE with the map's Hoenn visitors (PX-14, SV-11): `visitors` are the names `visitors::listed` gives, which is none while the gate is
/// shut (FireRed original, or Hoenn not linked), so no early hint; a visitor is listed once met here, like any kind, after the land table's kinds, at
/// the levels of the whole table.
pub(super) fn found_here_with(data: &Data, st: &State, map: &str, land: Option<&WildGroup>, visitors: &[&str]) -> Option<Vec<(String, String, bool)>> {
    let land = land?;
    let (lo, hi) = land.slots.iter().fold((u8::MAX, 0u8), |(lo, hi), s| (lo.min(s.min_level.min(s.max_level)), hi.max(s.min_level.max(s.max_level))));
    let levels_of = |lo: u8, hi: u8| if lo == hi { format!("Lv. {lo}") } else { format!("Lv. {lo}-{hi}") };
    // PX-1: under both versions' Pokemon the table's LeafGreen kinds stand here too (listed once met, like any kind), at the levels of the whole table.
    let mut shared: Vec<&str> = if st.rules().beyond_kanto() {
        land.slots.iter().filter_map(|s| s.lg.as_ref()).map(|l| l.species.as_str()).filter(|n| !land.slots.iter().any(|s| s.species.eq_ignore_ascii_case(n))).collect()
    } else {
        Vec::new()
    };
    shared.sort_unstable();
    shared.dedup();
    let extra: Vec<(String, String, bool)> = visitors
        .iter()
        .chain(shared.iter())
        .filter(|name| !land.slots.iter().any(|s| s.species.eq_ignore_ascii_case(name)))
        .filter_map(|name| {
            let id = data.id(&format!("SPECIES_{}", name.to_ascii_uppercase())).ok()?;
            st.met_here(map, id).then(|| (super::team_screen::species_name(data, id), levels_of(lo, hi), st.pokedex.caught(id)))
        })
        .collect();
    let rows = whats_here(land)
        .into_iter()
        .filter_map(|h| {
            let id = data.id(&format!("SPECIES_{}", h.species.to_ascii_uppercase())).ok()?;
            st.met_here(map, id).then(|| {
                let levels = if h.min_level == h.max_level { format!("Lv. {}", h.min_level) } else { format!("Lv. {}-{}", h.min_level, h.max_level) };
                (super::team_screen::species_name(data, id), levels, st.pokedex.caught(id))
            })
        })
        .chain(extra)
        .collect();
    Some(rows)
}

/// Opens or closes on its keys; up / down with repeat; left / right a page; LB / RB the tab.
pub(super) fn controls(mut dex: ResMut<PokedexScreen>, keys: Res<ButtonInput<KeyCode>>, session: Res<persistence::Session>, repeat: Res<super::menu_repeat::MenuRepeat>, mut hand: ResMut<super::hand_back::HandBack>) {
    dex.just_closed = false;
    if !dex.open || hand.keys_used() {
        return;
    }
    let list = dex_list(&session.data, session.state.national_pokedex_enabled());
    let len = list.len().max(1);
    let seen = |i: usize| list.get(i).is_some_and(|(_, id)| session.state.pokedex.seen(*id) || session.state.pokedex.caught(*id));
    if [KeyCode::ShiftLeft, KeyCode::Backspace, KeyCode::Escape].iter().any(|k| keys.just_pressed(*k)) {
        dex.open = false;
        dex.just_closed = true;
        hand.by_key();
        return;
    }
    // A held key repeats by the one rule for every list (menu_repeat.rs, BL-3025 point 8).
    let up = keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::KeyW);
    let down = keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::KeyS);
    let mut steps = if up { -1i32 } else if down { 1 } else { 0 };
    let fresh = !repeat.repeated;
    if keys.just_pressed(KeyCode::KeyQ) || keys.just_pressed(KeyCode::KeyE) {
        dex.tab = next_tab(dex.tab, seen(dex.cursor));
        return;
    }
    // FOUND HERE is the place the player stands in; the list and AREA move over the kinds.
    if dex.tab == 1 {
        return;
    }
    // DexScreen_TryScrollMonsVertical (pokedex_screen.c 2034-2100): Up or Down goes to the next kind seen that way, past the ones not seen,
    // and stays at either end of the list.
    if dex.tab == 2 {
        if steps != 0 {
            let mut i = dex.cursor as i32 + steps.signum();
            while i >= 0 && (i as usize) < list.len() && !seen(i as usize) {
                i += steps.signum();
            }
            if i >= 0 && (i as usize) < list.len() {
                dex.cursor = i as usize;
                dex.form = 0;
            }
        }
        return;
    }
    // FV-8: X (Y on a controller) shows the kind's next form it has seen; the Kanto form comes round again.
    if keys.just_pressed(KeyCode::KeyX) {
        let list = dex_list(&session.data, session.state.national_pokedex_enabled());
        if let Some((_, id)) = list.get(dex.cursor.min(list.len().saturating_sub(1))) {
            let shown = forms_shown(&session, *id);
            let at = shown.iter().position(|f| *f == dex.form).unwrap_or(0);
            dex.form = shown[(at + 1) % shown.len()];
        }
        return;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::KeyA) {
        steps -= ROWS as i32;
    }
    if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::KeyD) {
        steps += ROWS as i32;
    }
    if steps != 0 {
        // A single fresh step wraps; a held key or a page stops at either end.
        let next = dex.cursor as i32 + steps;
        dex.cursor = if fresh && steps.abs() == 1 { next.rem_euclid(len as i32) as usize } else { next.clamp(0, len as i32 - 1) as usize };
        dex.form = 0;
    }
}

/// FV-8: the forms of `species` the page can show: the Kanto form, then each other form seen (a form shows only when the
/// REGIONAL FORMS rule is on or it has been seen: the ones seen stay, FV-6f).
pub(super) fn forms_shown(session: &persistence::Session, species: u16) -> Vec<u8> {
    let mut forms = vec![0];
    forms.extend(session.state.pokedex.forms_seen(species).into_iter().filter(|f| session.data.forms.has(species, *f)));
    // MG-14: a Mega Evolution seen is a look of its kind's page too, after the regional forms, in the table's order.
    let kind = super::models::species_key(&session.data, species);
    for (i, f) in firered_native_prototype::mega::forms().iter().enumerate() {
        if f.kind_key == kind && session.state.pokedex.has_look(&f.key) {
            forms.push(MEGA_LOOK + i as u8);
        }
    }
    forms
}

/// The model key of a kind's look: a Mega's own (its kind's while that model is missing), else the regional form's.
pub(super) fn form_model_key(data: &Data, species: u16, form: u8) -> String {
    match mega_look(form) {
        Some(f) => super::models::drawn_key(&f.key, &super::models::species_key(data, species)),
        None => super::models::species_form_key(data, species, form),
    }
}

/// What the screen shows now.
pub(super) fn shown(dex: &PokedexScreen, session: &persistence::Session, pad_ui: bool, pad: &super::gamepad::Pad, (place, map, land, visitors): (&str, &str, Option<&WildGroup>, &[&str])) -> Shown {
    let data = &session.data;
    let st = &session.state;
    let national = st.national_pokedex_enabled();
    let list = dex_list(data, national);
    let cursor = dex.cursor.min(list.len().saturating_sub(1));
    let first = cursor.saturating_sub(ROWS / 2).min(list.len().saturating_sub(ROWS));
    let name = |id: u16| super::team_screen::species_name(data, id);
    let rows = list
        .iter()
        .skip(first)
        .take(ROWS)
        .map(|(n, id)| {
            let (seen, caught) = (st.pokedex.seen(*id), st.pokedex.caught(*id));
            (*n, if seen || caught { name(*id) } else { "-----".into() }, caught, seen || caught)
        })
        .collect();
    let (number, id) = list.get(cursor).copied().unwrap_or((0, 0));
    let (seen, caught) = (st.pokedex.seen(id), st.pokedex.caught(id));
    let known = forms_shown(session, id);
    let form = if known.contains(&dex.form) { dex.form } else { 0 };
    let panel = if seen || caught {
        let (h, w) = height_weight_of(data, id, form);
        let category = data.text.dex_categories.get(&number.to_string()).cloned().unwrap_or_default();
        // A Mega Evolution's page: its own name and types (MG-14) where the kind's category stands.
        let (title, line) = match mega_look(form) {
            Some(f) => {
                let types: Vec<&str> = if f.types[0] == f.types[1] { vec![firered_native_prototype::move_looks::type_name_of(f.types[0])] } else { vec![firered_native_prototype::move_looks::type_name_of(f.types[0]), firered_native_prototype::move_looks::type_name_of(f.types[1])] };
                (f.shown_name(&name(id)), format!("TYPE {}", types.join(" / ")))
            }
            // UNOWN's page shows the letter of the first one seen (the Pokedex keeps its personality, as FireRed does).
            None if firered_native_prototype::fr_forms::unown::is_unown(data, id) => {
                let letter = firered_native_prototype::fr_forms::unown::letter(st.pokedex.unown_personality);
                (format!("{} {}", name(id), firered_native_prototype::fr_forms::unown::chip(letter)), format!("{category} POKéMON"))
            }
            None => (firered_native_prototype::forms::full_name(&name(id), form), format!("{category} POKéMON")),
        };
        vec![
            title,
            line,
            format!("HT {h}"),
            format!("WT {w}"),
            if caught { data.text.dex_descriptions.get(&number.to_string()).cloned().unwrap_or_default() } else { String::new() },
        ]
    } else {
        vec!["-----".into()]
    };
    let p = |g: &str, a: &str| (g.to_string(), a.to_string());
    let tab_keys = if pad_ui { format!("{} / {}", pad.name(Gb::LeftTrigger), pad.name(Gb::RightTrigger)) } else { "Q / E".into() };
    let mut prompts = Vec::new();
    if dex.tab == 0 {
        prompts.push(p(if pad_ui { pad.name(Gb::DPadLeft) } else { "Left / Right" }, "PAGE"));
    }
    if dex.tab == 0 && known.len() > 1 {
        prompts.push(p(if pad_ui { pad.name(Gb::North) } else { "X" }, "FORM"));
    }
    // The prompt names the tab the key goes to: never AREA for a kind not seen (next_tab).
    prompts.push(p(&tab_keys, TABS[next_tab(dex.tab, seen || caught)]));
    prompts.push(p(if pad_ui { pad.name(Gb::East) } else { super::prompt_keys::BACK }, "BACK"));
    Shown {
        seen: st.pokedex.count(false, national),
        owned: st.pokedex.count(true, national),
        rows,
        cursor_number: number,
        panel,
        prompts,
        tab: dex.tab,
        form,
        forms: known.len(),
        place: place.to_string(),
        here: found_here_with(data, st, map, land, visitors),
        area: None,
        area_page: None,
    }
}

/// The AREA tab, as FireRed draws it (DexScreen_DrawMonAreaPage): the kind's name, the Pokedex's own area map (Kanto's, and the Sevii islands the
/// player has unlocked) with a red marker on every area the kind is wild in, or the ellipse "AREA UNKNOWN" for none. The pictures are the ones
/// Setup made from the ROM; an install that has not run Setup since the recipe row `pokedex-area-page` was added has the game's own start-up line
/// (`imports::still_missing`), and this page says the same plainly instead of drawing a made-up map.
/// True when the map picture was put up.
fn area_tab(root: &mut ChildSpawnerCommands, kit: &Kit, images: &mut Assets<Image>, title: &str, page: &Result<firered_native_prototype::pokedex_area::AreaPage, String>) -> bool {
    use firered_native_prototype::pokedex_area as pa;
    const SCALE: f32 = 3.;
    // The page says plainly what stopped it: no pictures (Setup not run since the recipe row), or the named error of the kind's areas.
    let mut stopped = |line: String, why: String| {
        root.spawn(Node { flex_grow: 1., flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(t::GAP_DEX_ROWS), padding: UiRect::top(px(t::SCREEN_TOP_GAP)), ..default() })
            .with_children(|col| {
                col.spawn(kit.text(t::DETAIL_NAME, title.to_string(), t::INK));
                col.spawn(kit.text(t::CHIP, line, t::INK));
            });
        eprintln!("[pokedex] {why}");
    };
    let page = match page {
        Ok(page) => page,
        Err(e) => {
            stopped(format!("The AREA page stopped: {e}"), format!("the AREA page stopped: {e}"));
            return false;
        }
    };
    let picture = match area_pictures() {
        Ok(pictures) => pa::compose(pictures, page),
        Err(why) => {
            stopped("The AREA map is not in this install yet: run Setup again to add it.".to_string(), format!("the AREA page has no pictures: {why}"));
            return false;
        }
    };
    let handle = images.add(Image::new(
        bevy::render::render_resource::Extent3d { width: picture.w as u32, height: picture.h as u32, depth_or_array_layers: 1 },
        bevy::render::render_resource::TextureDimension::D2,
        picture.rgba,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::default(),
    ));
    root.spawn(Node {
        flex_grow: 1.,
        padding: UiRect::new(px(t::MARGIN), px(t::MARGIN), px(t::SCREEN_TOP_GAP), px(t::SCREEN_BOTTOM_GAP)),
        flex_direction: FlexDirection::Column,
        row_gap: px(t::GAP_DEX_ROWS),
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|col| {
        col.spawn(kit.text(t::DETAIL_NAME, title.to_string(), t::INK));
        let (w, h, pad) = (pa::AREA_W as f32, pa::AREA_H as f32, pa::AREA_PAD as f32);
        let mut map = col.spawn((
            ImageNode::new(handle),
            // kantoMapVoff is inside the picture (pa::compose): the area's top row stands where the screen's would, the pad above it.
            Node { width: px(w * SCALE), height: px((h + 2. * pad) * SCALE), margin: UiRect::top(px(-pad * SCALE)), ..default() },
        ));
        if page.unknown() {
            // DexScreen_DrawMonAreaPage prints gText_AreaUnknown on the ellipse, centred in the Kanto window (96 - width) / 2, at y 29.
            map.with_children(|image| {
                image
                    .spawn(Node {
                        position_type: PositionType::Absolute,
                        left: px((pa::KANTO_AT.0 + pa::UNKNOWN_AT.0) as f32 * SCALE),
                        top: px((pa::KANTO_AT.1 + pa::UNKNOWN_AT.1 + pa::AREA_PAD as i32 + page.kanto_voff() * 8) as f32 * SCALE),
                        width: px(88. * SCALE),
                        height: px(16. * SCALE),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|ellipse| {
                        ellipse.spawn(kit.text(t::CHIP, "AREA UNKNOWN".to_string(), t::INK));
                    });
            });
        }
    });
    true
}

/// The pictures of the area map, read from the player's file (Setup's import_battle_art.py pokedex_area_art); the reason when one is not there
/// or not a picture (the install has not run the recipe row `pokedex-area-page`'s Setup).
/// Read and decoded once, the first time the page is drawn (the screen redraws on every cursor move); a page whose pictures are not there reads
/// them again next time, so a Setup run later in the session is seen. The pictures themselves never change.
fn area_pictures() -> Result<&'static firered_native_prototype::pokedex_area::Pictures, String> {
    static PICTURES: std::sync::OnceLock<firered_native_prototype::pokedex_area::Pictures> = std::sync::OnceLock::new();
    if let Some(done) = PICTURES.get() {
        return Ok(done);
    }
    let read = read_area_pictures()?;
    Ok(PICTURES.get_or_init(|| read))
}

fn read_area_pictures() -> Result<firered_native_prototype::pokedex_area::Pictures, String> {
    use firered_native_prototype::pokedex_area::{Picture, Pictures};
    let load = |name: &str| -> Result<Picture, String> {
        let path = super::models::asset_root().join("battle").join(name);
        let bytes = std::fs::read(&path).map_err(|e| format!("{name} is not in the player's file ({e})"))?;
        let image = Image::from_buffer(
            &bytes,
            bevy::image::ImageType::Extension("png"),
            bevy::image::CompressedImageFormats::NONE,
            true,
            bevy::image::ImageSampler::nearest(),
            bevy::asset::RenderAssetUsages::default(),
        )
        .map_err(|e| format!("{name} is not a picture ({e})"))?;
        let rgba = image.try_into_dynamic().map_err(|e| format!("{name} cannot be read ({e})"))?.to_rgba8();
        Ok(Picture { w: rgba.width() as usize, h: rgba.height() as usize, rgba: rgba.into_raw() })
    };
    let mut maps = vec![load("pokedex_area_kanto.png")?];
    for i in 1..=7 {
        maps.push(load(&format!("pokedex_area_island_{i}.png"))?);
    }
    // The two colours: the markers' red, then the backdrop (pokedex_area_colours.png is one pixel each).
    let colours = load("pokedex_area_colours.png")?;
    if (colours.w, colours.h) != (2, 1) {
        return Err(format!("pokedex_area_colours.png is {} by {}, not 2 by 1", colours.w, colours.h));
    }
    let rgb = |i: usize| [colours.rgba[i * 4], colours.rgba[i * 4 + 1], colours.rgba[i * 4 + 2]];
    Ok(Pictures { maps, markers: load("pokedex_area_markers.png")?, unknown: load("pokedex_area_unknown.png")?, red: rgb(0), backdrop: rgb(1) })
}

/// Draws the screen while it is open.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut c: Commands,
    mut dex: ResMut<PokedexScreen>,
    session: Res<persistence::Session>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    pad: Res<super::gamepad::Pad>,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    (s, field, portraits, live): (Res<super::Simulation>, Res<super::field_screen::Field>, Res<super::portraits::Portraits>, Res<super::dex_model::DexModel>),
) {
    let dex = &mut *dex;
    if !dex.open {
        if let Some(root) = dex.root.take() {
            c.entity(root).despawn();
        }
        dex.drawn = None;
        dex.area_drawn = None;
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let map = s.game.map.clone();
    let place = super::start_menu::place(&s);
    let variant = firered_native_prototype::encounter::altering_variant(&session.state);
    let land = field.encounter_data.encounters.get(&firered_native_prototype::fishing::table_key(&s.world, &map)).map(|m| m.chosen(variant)).and_then(|m| m.land.as_ref());
    // PX-14: a visitor is listed only once its gate is open (Modern, Hoenn linked): no early hint.
    let visitors = firered_native_prototype::visitors::listed(&session.state, &firered_native_prototype::fishing::table_key(&s.world, &map));
    let mut shown = shown(dex, &session, pad.shows_pad(), &pad, (&place, &map, land, &visitors));
    // The highlighted kind, when caught: its live model (BL-3025 point 5) once it is framed.
    let highlighted = dex_list(&session.data, session.state.national_pokedex_enabled()).iter().find(|(n, _)| *n == shown.cursor_number).map(|(_, id)| *id);
    // RM-8: the roamer's area, for the kind that roams and has been seen.
    shown.area = highlighted
        .filter(|id| session.state.pokedex.seen(*id) || session.state.pokedex.caught(*id))
        .and_then(|id| {
            let name = session.data.species_id_name(id);
            session.state.roamers.area_of(&name).or_else(|| session.state.lati.area_of(&name))
        })
        .map(|at| area_line(&s.world.maps.iter().find(|m| m.id == at).map_or_else(|| at.to_string(), |m| m.name.clone())));
    // The AREA tab: where the highlighted kind lives (FireRed shows it for a kind seen or caught; the others read AREA UNKNOWN).
    if shown.tab == 2 {
        let known = highlighted.filter(|id| session.state.pokedex.seen(*id) || session.state.pokedex.caught(*id));
        // The AREA tab is reached only for a kind seen (next_tab, and Up or Down on it go to kinds seen): an unseen kind here is a named
        // error, never a page FireRed does not have.
        let page = known.ok_or_else(|| format!("the AREA page of No. {:03}, a kind not seen: FireRed opens it only for a kind seen (pokedex_screen.c 1621)", shown.cursor_number)).and_then(|id| {
            let name = session.data.species_id_name(id);
            let st = &session.state;
            // GetStarterSpecies: the roamer that counts is the one paired with the starter.
            let starter = st.events.var_get(firered_native_prototype::starter::VAR_STARTER_MON).map_err(|e| format!("VAR_STARTER_MON is not read: {e}"))?;
            let paired = firered_native_prototype::roamer::species_for_starter(starter);
            let roamer = st.roamers.area_of(paired).map(|map| (paired, map));
            let know = firered_native_prototype::pokedex_area::Know { unlocked: firered_native_prototype::pokedex_area::unlocked_islands(|f| st.events.flag_get(f)), variant, both: st.rules().beyond_kanto(), roamer };
            firered_native_prototype::pokedex_area::page(&s.world, &field.encounter_data, &name, know)
        });
        let title = highlighted.map_or_else(String::new, |id| format!("No. {:03}  {}", shown.cursor_number, if known.is_some() { super::team_screen::species_name(&session.data, id) } else { "-----".into() }));
        shown.area_page = Some((title, page));
    }
    dex.model_key = highlighted.filter(|id| session.state.pokedex.caught(*id)).map(|id| form_model_key(&session.data, id, shown.form));
    let model = dex.model_key.as_deref().and_then(|k| live.picture(k));
    let state = format!("{shown:?} {} {}", portraits.done, model.is_some());
    if dex.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = dex.root.take() {
        c.entity(root).despawn();
    }
    dex.drawn = Some(state);
    let mut area_drawn = None;
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let accent = Accent::Leaf;
    let data = &session.data;
    let list = dex_list(data, session.state.national_pokedex_enabled());
    let highlighted = list.iter().find(|(n, _)| *n == shown.cursor_number).map(|(_, id)| *id);
    let picture = model.or_else(|| highlighted.filter(|_| shown.panel.len() > 1).map(|id| portraits.of_kind(&server, &form_model_key(data, id, shown.form))));
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            parts::screen_backdrop(root);
            parts::header(root, &kit, accent, Icon::Pokedex, "POKéDEX", |r| {
                let (l, rr) = if pad.shows_pad() { (pad.name(Gb::LeftTrigger), pad.name(Gb::RightTrigger)) } else { ("Q", "E") };
                parts::tabs(r, &kit, accent, &TABS, shown.tab, l, rr);
                r.spawn(kit.text(t::CHIP, format!("SEEN {}   OWN {}", shown.seen, shown.owned), accent.text()));
            });
            if let (2, Some((title, page))) = (shown.tab, &shown.area_page) {
                area_drawn = Some((shown.cursor_number, area_tab(root, &kit, &mut images, title, page)));
                parts::help_line(root, &kit, "Where the POKéMON lives. A red mark is a place it is wild in.");
                let pr: Vec<(&str, &str)> = shown.prompts.iter().map(|(g, a)| (g.as_str(), a.as_str())).collect();
                parts::prompt_bar(root, &kit, &pr);
                return;
            }
            if shown.tab == 1 {
                root.spawn(Node {
                    flex_grow: 1.,
                    padding: UiRect::new(px(t::MARGIN), px(t::MARGIN), px(t::SCREEN_TOP_GAP), px(t::SCREEN_BOTTOM_GAP)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(t::GAP_DEX_ROWS),
                    ..default()
                })
                .with_children(|col| {
                    col.spawn(kit.text(t::DETAIL_NAME, shown.place.clone(), t::INK));
                    match &shown.here {
                        None => {
                            col.spawn(kit.text(t::BODY, "No wild POKéMON live here.", t::INK));
                        }
                        Some(rows) if rows.is_empty() => {
                            col.spawn(kit.text(t::BODY, "No wild POKéMON met here yet.", t::INK));
                        }
                        Some(rows) => {
                            for (name, levels, caught) in rows {
                                let icon = if *caught { Icon::Ball } else { Icon::Pokedex };
                                parts::list_row(col, &kit, icon, name, levels, false, accent, t::CARD_W);
                            }
                        }
                    }
                });
                parts::help_line(root, &kit, "The wild POKéMON you have met where you are standing.");
                let pr: Vec<(&str, &str)> = shown.prompts.iter().map(|(g, a)| (g.as_str(), a.as_str())).collect();
                parts::prompt_bar(root, &kit, &pr);
                return;
            }
            root.spawn(Node {
                flex_grow: 1.,
                padding: UiRect::new(px(t::MARGIN), px(t::MARGIN), px(t::SCREEN_TOP_GAP), px(t::SCREEN_BOTTOM_GAP)),
                column_gap: px(t::SCREEN_COLUMN_GAP),
                ..default()
            })
            .with_children(|body| {
                body.spawn(Node { width: px(t::CARD_W), flex_shrink: 0., flex_direction: FlexDirection::Column, row_gap: px(t::GAP_DEX_ROWS), ..default() }).with_children(|col| {
                    for (n, name, caught, seen) in &shown.rows {
                        let icon = if *caught { Icon::Ball } else { Icon::Pokedex };
                        let mark = if *caught { "OWN" } else if *seen { "SEEN" } else { "" };
                        // 0.21.0 (ICON-1-386): a seen or owned kind shows its party icon when the file is there, else today's disc.
                        let mon = (*caught || *seen)
                            .then(|| list.iter().find(|(m, _)| m == n).map(|(_, id)| super::portraits::icon_path(&super::models::species_key(data, *id))))
                            .flatten()
                            .filter(|file| super::models::asset_root().join(file).is_file())
                            .map(|file| server.load(file));
                        parts::list_row_mon(col, &kit, icon, mon, &format!("{n:03}  {name}"), mark, *n == shown.cursor_number, accent, t::CARD_W);
                    }
                });
                parts::panel(
                    body,
                    Node { flex_grow: 1., padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() },
                    |p| {
                        p.spawn(Node { column_gap: px(t::PANEL_ROW_GAP), align_items: AlignItems::Center, ..default() }).with_children(|top| {
                            parts::big_disc(top, &kit, Some(picture.clone().unwrap_or(Portrait::Letter('?'))));
                            top.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::CARD_ROW_GAP), flex_grow: 1., ..default() }).with_children(|n| {
                                n.spawn(kit.text(t::DETAIL_NUMBER, format!("No. {:03}", shown.cursor_number), t::INK_SOFT));
                                n.spawn(kit.text(t::DETAIL_NAME, shown.panel[0].clone(), t::INK));
                                for line in shown.panel.iter().skip(1).take(3) {
                                    n.spawn(kit.text(t::ROW_NAME, line.clone(), t::INK));
                                }
                            });
                        });
                        if let Some(entry) = shown.panel.get(4).filter(|e| !e.is_empty()) {
                            p.spawn(kit.text(t::BODY, entry.clone(), t::INK));
                        }
                        if let Some(area) = &shown.area {
                            p.spawn(kit.text(t::BODY, area.clone(), t::INK));
                        }
                    },
                );
            });
            parts::help_line(root, &kit, "A device that records POKéMON secrets upon meeting or catching them.");
            let pr: Vec<(&str, &str)> = shown.prompts.iter().map(|(g, a)| (g.as_str(), a.as_str())).collect();
            parts::prompt_bar(root, &kit, &pr);
        })
        .id();
    dex.area_drawn = area_drawn;
    dex.root = Some(root);
    dex.shown = shown;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// MG-14, FV-8: a Mega Evolution seen is a look on its kind's page (never a number of its own), after the regional forms, in the
    /// table's order, with its own height and weight written as the page writes them; a save from before it loads unchanged.
    #[test]
    fn a_seen_mega_is_a_look_on_its_kinds_page_and_an_old_save_loads_unchanged() {
        let data = Data::source();
        let mut st = State::new(&data, 1, 1);
        st.pokedex.see_look("charizard_mega_y");
        st.pokedex.see_look("charizard_mega_x");
        st.pokedex.see_look("charizard_mega_x");
        assert_eq!(st.pokedex.looks.len(), 2, "seen once");
        let codes: Vec<u8> = firered_native_prototype::mega::forms().iter().enumerate().filter(|(_, f)| f.kind_key == "charizard" && st.pokedex.has_look(&f.key)).map(|(i, _)| MEGA_LOOK + i as u8).collect();
        let keys: Vec<&str> = codes.iter().map(|c| mega_look(*c).unwrap().key.as_str()).collect();
        assert_eq!(keys, ["charizard_mega_x", "charizard_mega_y"], "in the table's order");
        assert!(mega_look(0).is_none() && mega_look(1).is_none());
        // Charizard X is 1.7 m and 110.5 kg: 5'07" and 243.6 lbs.
        let (h, w) = height_weight_of(&data, data.ids["SPECIES_CHARIZARD"], codes[0]);
        assert_eq!((h.as_str(), w.as_str()), ("5'07\"", "243.6 lbs."));
        let mut json = serde_json::to_value(&st.pokedex).unwrap();
        json.as_object_mut().unwrap().remove("looks");
        let old: firered_native_prototype::core::Pokedex = serde_json::from_value(json).unwrap();
        assert!(old.looks.is_empty() && old.seen(1) == st.pokedex.seen(1));
    }

    /// The tab key's prompt names the tab the key goes to: from FOUND HERE, AREA for a kind seen and LIST for one not seen (next_tab, the
    /// rule the key itself follows), on a real save's POKeDEX through the screen's own `shown`.
    #[test]
    fn the_tab_prompt_names_area_only_for_a_kind_seen() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let mut session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let pad = super::super::gamepad::Pad::default();
        let pidgey = session.data.ids["SPECIES_PIDGEY"];
        let at = dex_list(&session.data, false).iter().position(|(_, id)| *id == pidgey).expect("PIDGEY in the Kanto list");
        let dex = PokedexScreen { tab: 1, cursor: at, ..Default::default() };
        let tab_prompt = |session: &persistence::Session| shown(&dex, session, false, &pad, ("", "route1", None, &[])).prompts.iter().find(|(keys, _)| keys == "Q / E").map(|(_, tab)| tab.clone());
        assert!(!session.state.pokedex.seen(pidgey));
        assert_eq!(tab_prompt(&session).as_deref(), Some("LIST"), "not seen: E passes over AREA, and the prompt says so");
        session.state.pokedex.set_seen(pidgey, 0).unwrap();
        assert_eq!(tab_prompt(&session).as_deref(), Some("AREA"), "seen: E goes to AREA");
        assert_eq!((next_tab(1, false), next_tab(1, true), next_tab(2, true), next_tab(0, false)), (0, 2, 0, 1));
    }

    #[test]
    fn the_kanto_list_and_firered_s_units() {
        let data = Data::source();
        let list = dex_list(&data, false);
        assert_eq!(list.len(), 151);
        assert_eq!(list[0].0, 1);
        assert_eq!(dex_list(&data, true).len(), 386);
        // Bulbasaur: 0.7 m and 6.9 kg are 2'04" and 15.2 lbs. in FireRed (USA).
        let (h, w) = height_weight(&data, data.ids["SPECIES_BULBASAUR"]);
        assert_eq!((h.as_str(), w.as_str()), ("2'04\"", "15.2 lbs."));
    }

    /// RM-8: the roamer's area line is the map section's name, the same for a route's two halves.
    #[test]
    fn the_roamers_area_is_the_map_sections_name() {
        assert_eq!(area_line("Route 5"), "AREA  ROUTE 5");
        assert_eq!(area_line("Route 21 North"), "AREA  ROUTE 21");
        assert_eq!(area_line("Route 21 South"), "AREA  ROUTE 21");
    }

    #[test]
    fn found_here_lists_only_the_kinds_met_there() {
        let data = Data::source();
        let mut st = State::new(&data, 1, 1);
        let enc = firered_native_prototype::encounter::Data::source();
        let land = enc.encounters["route1"].land.as_ref();
        assert_eq!(found_here(&data, &st, "route1", land), Some(vec![]));
        assert_eq!(found_here(&data, &st, "route1", None), None);
        let pidgey = data.ids["SPECIES_PIDGEY"];
        st.meet_here("route1", pidgey);
        st.meet_here("route1", pidgey);
        // Met on another map: not listed on Route 1.
        st.meet_here("route2", data.ids["SPECIES_RATTATA"]);
        assert_eq!(st.met_here["route1"], [pidgey]);
        assert_eq!(found_here(&data, &st, "route1", land), Some(vec![("PIDGEY".into(), "Lv. 2-5".into(), false)]));
    }

    /// PX-14: FOUND HERE names a Hoenn visitor only once the gate is open (Modern, Hoenn linked) and the kind was met there; under FireRed original, or
    /// before the link, the same met kind is not listed (no early hint).
    #[test]
    fn found_here_lists_a_visitor_only_after_its_gate() {
        use firered_native_prototype::core::Rules;
        let data = Data::source();
        let enc = firered_native_prototype::encounter::Data::source();
        let land = enc.encounters["six_island_ruin_valley"].land.as_ref();
        let baltoy = data.ids["SPECIES_BALTOY"];
        let rows = |rules: Rules, linked: bool| {
            let mut st = State::new(&data, 1, 1);
            st.rules = Some(rules);
            if linked {
                st.events.flag_set(firered_native_prototype::vs_seeker::FLAG_SYS_CAN_LINK_WITH_RS);
            }
            st.meet_here("ruin_valley", baltoy);
            let names = firered_native_prototype::visitors::listed(&st, "six_island_ruin_valley");
            found_here_with(&data, &st, "ruin_valley", land, &names).unwrap().into_iter().map(|r| r.0).collect::<Vec<_>>()
        };
        assert_eq!(rows(Rules::modern(), true), ["BALTOY".to_string()]);
        assert!(rows(Rules::modern(), false).is_empty(), "Hoenn is not linked");
        assert!(rows(Rules::firered(), true).is_empty(), "FireRed original has no visitors");
    }
}

