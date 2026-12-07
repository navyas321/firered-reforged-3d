//! `mod font_safe_tests` of `main.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
/// The string literals on one line of Rust, comments and char literals left out.
fn literals(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let (mut out, mut cur, mut in_str, mut esc, mut i) = (Vec::new(), String::new(), false, false, 0);
    while i < chars.len() {
        let c = chars[i];
        if in_str {
            if esc {
                esc = false;
                cur.push(c);
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
                out.push(std::mem::take(&mut cur));
            } else {
                cur.push(c);
            }
        } else if c == '/' && chars.get(i + 1) == Some(&'/') {
            break;
        } else if c == '\'' && chars.get(i + 1) == Some(&'\\') {
            i += 3;
        } else if c == '\'' && chars.get(i + 2) == Some(&'\'') {
            i += 2;
        } else if c == '"' {
            in_str = true;
        }
        i += 1;
    }
    out
}

/// Whatever font_safe leaves of a text the game can show must have a glyph in the UI font, Poppins
/// (BL-2961 U-3; before it, D-43's ASCII-only font). Checks the strings in the game's code, every string in every data file (map
/// names, people's lines, kinds, moves, items) and every original field text decoded as the field
/// shows it. (It would have caught the yen sign's box.) Not covered: names the player types, which
/// the game has no way to enter yet.
#[test]
fn every_character_the_game_shows_has_a_glyph() {
    let mut bad: std::collections::BTreeMap<char, String> = Default::default();
    let bold = ttf_parser::Face::parse(super::ui_tokens::POPPINS_BOLD, 0).unwrap();
    let medium = ttf_parser::Face::parse(super::ui_tokens::POPPINS_MEDIUM, 0).unwrap();
    // The sign is a glyph of the signs fonts (money_sign.rs), in both weights.
    let signs_bold = ttf_parser::Face::parse(super::money_sign::SIGNS_BOLD, 0).unwrap();
    let signs_medium = ttf_parser::Face::parse(super::money_sign::SIGNS_MEDIUM, 0).unwrap();
    for sign in [firered_native_prototype::POKE_DOLLAR, firered_native_prototype::MALE_SIGN, firered_native_prototype::FEMALE_SIGN] {
        assert!(signs_bold.glyph_index(sign).is_some() && signs_medium.glyph_index(sign).is_some(), "{sign:?}");
    }
    let mut check = |text: &str, from: &str| {
        let lacks = |c: &char| ![firered_native_prototype::POKE_DOLLAR, firered_native_prototype::MALE_SIGN, firered_native_prototype::FEMALE_SIGN].contains(c) && !c.is_control() && (bold.glyph_index(*c).is_none() || medium.glyph_index(*c).is_none());
        for c in super::font_safe(text).chars().filter(lacks) {
            bad.entry(c).or_insert_with(|| format!("{from}: {text}"));
        }
    };
    for entry in std::fs::read_dir("src").unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "rs") {
            for line in std::fs::read_to_string(&path).unwrap().lines() {
                for s in literals(line) {
                    check(&s, &path.display().to_string());
                }
            }
        }
    }
    // The decompilation keeps unused Japanese debug messages; the English game never shows them.
    let japanese = |c: char| matches!(c, '\u{3000}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}');
    // Every string in every data file the game reads: map names in the text box, people's and signs'
    // lines, kinds, moves, items. Anything read from them could be shown.
    let mut files = 0;
    for entry in std::fs::read_dir("data").unwrap() {
        let path = entry.unwrap().path();
        if !path.extension().is_some_and(|e| e == "json") {
            continue;
        }
        files += 1;
        let from = path.display().to_string();
        let mut stack: Vec<serde_json::Value> =
            vec![serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()];
        while let Some(v) = stack.pop() {
            match v {
                serde_json::Value::String(s) if !s.chars().any(japanese) => check(&s, &from),
                serde_json::Value::Array(a) => stack.extend(a),
                serde_json::Value::Object(o) => {
                    for (k, x) in o {
                        if !k.chars().any(japanese) {
                            check(&k, &from);
                        }
                        stack.push(x);
                    }
                }
                _ => {}
            }
        }
    }
    assert!(files >= 10, "only {files} data files found");
    // Map names, as the text box shows them.
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    for m in &world.maps {
        check(&m.name, &format!("world.json {} name", m.id));
    }
    // Original field texts, decoded as the field shows them.
    let field = firered_native_prototype::field::Data::source();
    let mut shown = 0;
    for (address, raw) in &field.texts {
        if raw.chars().any(japanese) {
            continue;
        }
        if let Ok(pages) = super::field_screen::decode_pages(raw, &[], &["RED".to_string(), "BLUE".to_string()]) {
            shown += 1;
            for page in pages {
                check(&page, &format!("field text {address}"));
            }
        }
    }
    assert!(shown > 1000, "only {shown} field texts decoded");
    assert!(bad.is_empty(), "characters the UI font lacks: {bad:#?}");
}

#[test]
fn the_ui_font_writes_pokemon_with_its_accent() {
    // The stopgap is gone (BL-2961): é, the ellipsis and curly quotes are written as they are.
    assert_eq!(super::font_safe("Here, take some POKé BALLS."), "Here, take some POKé BALLS.");
    assert_eq!(super::font_safe("POKéMON and Pokémon…"), "POKéMON and Pokémon…");
    assert_eq!(super::font_safe("“Hi” ‘there’"), "“Hi” ‘there’");
    assert_eq!(super::font_safe("It cost 500! NIDORAN\u{2640} and NIDORAN\u{2642}"), "It cost 500! NIDORAN\u{E002} and NIDORAN\u{E001}");
}
