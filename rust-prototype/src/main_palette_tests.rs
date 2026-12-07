//! `mod palette_tests` of `main.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::{palette as p, ui_tokens as t};
use bevy::color::ColorToPacked;
use bevy::prelude::Color;

/// Setup draws with palette.rs; the game with ui_tokens.rs. They must be the same look (SL-9).
#[test]
fn setup_s_palette_is_the_game_s_look() {
    let same = |a: [u8; 4], b: Color| {
        let c = b.to_srgba().to_u8_array();
        assert_eq!(a, c, "palette {a:?} vs token {c:?}");
    };
    same(p::INK, t::INK);
    same(p::INK_SOFT, t::INK_SOFT);
    same(p::PAPER, t::PAPER);
    same(p::PAPER_2, t::PAPER_2);
    same(p::SCREEN_TOP, t::SCREEN_TOP);
    same(p::SCREEN_BOTTOM, t::SCREEN_BOTTOM);
    same(p::FLAME, t::FLAME);
    same(p::FLAME_2, t::FLAME_2);
    same(p::FLAME_DARK, t::FLAME_DARK);
    same(p::SLATE, t::SLATE);
    same(p::LEAF, t::LEAF);
    same(p::REFUSE, t::HP_LOW);
    same(p::TRACK, t::TRACK);
    same(p::BAR, t::BAR);
    same(p::SHADOW_WARM, t::SHADOW_WARM);
    assert_eq!(p::PANEL_RADIUS, t::PANEL_RADIUS);
}
