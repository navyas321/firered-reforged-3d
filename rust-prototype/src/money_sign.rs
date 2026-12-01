//! The Poke Dollar sign (BL-3245, the owner: "make it the actual poke dollar symbol everywhere in all ui").
//!
//! ONE way to write money: `firered_native_prototype::money(n)` gives FireRed's own money character with the grouped number
//! ("¥1,240"), and FireRed's own texts carry the same character (gText_PokedollarVar1 and the lines of the field and the
//! battle). Every text that reaches a screen goes through `display` (main.rs `font_safe`), which writes the sign as `SIGN`:
//! a capital P of the text's own font, in its own colour, weight and size and on its own baseline, followed by a no-break
//! space. The UI font (Poppins) has no Poke Dollar, and a font is not added: this module draws what a P lacks, FireRed's
//! two bars through its stem, as two thin rectangles of the text's colour over the P. It finds each P from the glyphs the
//! text layout made (`TextLayoutInfo`), so the sign sits in a running line of the field's or the battle's box as well as in a
//! pill, wherever the text wraps, at every size, and nothing here knows which screen a text is on.
use bevy::prelude::*;
use bevy::text::TextLayoutInfo;
use bevy::ui::widget::TextUiReader;
use bevy::ui::{ComputedNode, UiGlobalTransform, UiSystems};

/// The sign inside a shown text: the P that the bars are drawn over, and the space that follows it (the one place the
/// pattern is written; `find` looks for it in every text).
pub const SIGN: &str = "P\u{00A0}";

/// The text a player reads for `text`: FireRed's money character becomes the sign.
pub fn display(text: &str) -> String {
    text.replace(firered_native_prototype::POKE_DOLLAR, SIGN)
}

/// Where a sign's P stands in its text, in the text's physical pixels from its top left corner, and its colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Sign {
    pub centre: Vec2,
    pub size: Vec2,
    pub colour: Color,
}

/// One glyph of a laid-out text: its hard line, its byte in that line, its place, its size, the span it is in.
pub struct Glyph {
    pub line: usize,
    pub byte: usize,
    pub centre: Vec2,
    pub size: Vec2,
    pub span: usize,
}

/// The signs in a text: every glyph that is the P of a `SIGN`, with the colour of its span. `lines` is the whole text
/// (the spans one after the other); a hard line is what lies between line feeds.
pub fn signs_in(text: &str, colours: &[Color], glyphs: &[Glyph]) -> Vec<Sign> {
    let lines: Vec<&str> = text.split('\n').collect();
    glyphs
        .iter()
        .filter(|g| lines.get(g.line).and_then(|l| l.get(g.byte..)).is_some_and(|rest| rest.starts_with(SIGN)))
        .map(|g| Sign { centre: g.centre, size: g.size, colour: colours.get(g.span).copied().unwrap_or(Color::WHITE) })
        .collect()
}

/// The two bars of the sign over its P, as (left, top, width, height) in the same pixels as the P's box. FireRed's sign is
/// a P with a double bar: both bars cross the stem, reach a little to its left, and end inside the bowl.
pub fn bars(sign: &Sign) -> [Vec4; 2] {
    let (w, h) = (sign.size.x, sign.size.y);
    let left = sign.centre.x - w / 2.;
    let top = sign.centre.y - h / 2.;
    let thick = (h * 0.085).round().max(1.);
    let x = (left - w * 0.14).round();
    let width = (w * 0.98).round();
    [0.34, 0.52].map(|at| Vec4::new(x, (top + h * at - thick / 2.).round(), width, thick))
}

/// A text's signs and the rectangles drawn for them (two each), which are children of the text's parent.
#[derive(Component)]
pub struct Signs {
    pub list: Vec<Sign>,
    pub bars: Vec<Entity>,
}

/// A rectangle of a sign, for the text it belongs to.
#[derive(Component)]
pub struct Bar(pub Entity);

/// Looks for signs in every text whose layout just changed and makes or removes the rectangles drawn for them.
pub fn find(
    mut commands: Commands,
    mut reader: TextUiReader,
    changed: Query<(Entity, &TextLayoutInfo, Option<&Signs>, Option<&ChildOf>), (With<Text>, Changed<TextLayoutInfo>)>,
) {
    for (e, info, had, parent) in &changed {
        let mut text = String::new();
        let mut colours = Vec::new();
        let mut i = 0;
        while let Some(t) = reader.get_text(e, i).map(str::to_owned) {
            text.push_str(&t);
            colours.push(reader.get_color(e, i).unwrap_or(Color::WHITE));
            i += 1;
        }
        let glyphs: Vec<Glyph> = if text.contains(SIGN) {
            info.glyphs.iter().map(|g| Glyph { line: g.line_index, byte: g.byte_index, centre: g.position, size: g.size, span: g.span_index }).collect()
        } else {
            vec![]
        };
        let list = signs_in(&text, &colours, &glyphs);
        let Some(parent) = parent.map(|p| p.parent()) else { continue };
        let mut bars = had.map(|s| s.bars.clone()).unwrap_or_default();
        let want = list.len() * 2;
        while bars.len() > want {
            if let Some(b) = bars.pop() {
                commands.entity(b).despawn();
            }
        }
        while bars.len() < want {
            let b = commands
                .spawn((Node { position_type: PositionType::Absolute, ..default() }, BackgroundColor(Color::WHITE), Bar(e)))
                .id();
            commands.entity(parent).add_child(b);
            bars.push(b);
        }
        if list.is_empty() {
            commands.entity(e).remove::<Signs>();
        } else {
            commands.entity(e).insert(Signs { list, bars });
        }
    }
}

/// Puts the rectangles where their text's signs are, every frame (the text may move in its parent without its layout changing).
pub fn place(
    texts: Query<(&Signs, &ComputedNode, &UiGlobalTransform, &InheritedVisibility, &ChildOf)>,
    parents: Query<(&ComputedNode, &UiGlobalTransform)>,
    mut bars: Query<(&mut Node, &mut BackgroundColor, &mut Visibility), With<Bar>>,
) {
    for (signs, node, at, visible, parent) in &texts {
        let Ok((parent_node, parent_at)) = parents.get(parent.parent()) else { continue };
        // The text's top left corner in its parent's, in physical pixels.
        let origin = (at.translation - node.size() / 2.) - (parent_at.translation - parent_node.size() / 2.);
        let to_logical = node.inverse_scale_factor();
        for (sign, pair) in signs.list.iter().zip(signs.bars.chunks(2)) {
            for (rect, bar) in bars_of(sign).into_iter().zip(pair) {
                let Ok((mut n, mut colour, mut shown)) = bars.get_mut(*bar) else { continue };
                let (left, top) = ((origin.x + rect.x) * to_logical, (origin.y + rect.y) * to_logical);
                let (width, height) = (rect.z * to_logical, rect.w * to_logical);
                n.left = px(left);
                n.top = px(top);
                n.width = px(width);
                n.height = px(height);
                if colour.0 != sign.colour {
                    colour.0 = sign.colour;
                }
                let want = if visible.get() { Visibility::Inherited } else { Visibility::Hidden };
                if *shown != want {
                    *shown = want;
                }
            }
        }
    }
}

fn bars_of(sign: &Sign) -> [Vec4; 2] {
    bars(sign)
}

/// Removes the rectangles of a text that is gone or no longer has a sign.
pub fn sweep(mut commands: Commands, bars: Query<(Entity, &Bar)>, texts: Query<&Signs>) {
    for (e, Bar(owner)) in &bars {
        if !texts.get(*owner).is_ok_and(|s| s.bars.contains(&e)) {
            commands.entity(e).despawn();
        }
    }
}

pub struct MoneySignPlugin;

impl Plugin for MoneySignPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, (find, place, sweep).chain().after(UiSystems::PostLayout));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyph(line: usize, byte: usize, x: f32) -> Glyph {
        Glyph { line, byte, centre: Vec2::new(x, 20.), size: Vec2::new(12., 16.), span: 0 }
    }

    /// FireRed's money character becomes the sign and leaves no other money mark; the sign is found in the laid-out
    /// glyphs of a running line, on its second hard line and after a span's start, by the P and the space after it.
    #[test]
    fn the_sign_is_found_in_a_running_line_and_a_word_with_a_p_is_not() {
        let shown = display("RED got ¥1,240\nfor winning! POKé BALL");
        assert!(!shown.contains(['¥', '$']) && shown.contains(SIGN), "{shown:?}");
        // Line 0 "RED got P\u{a0}1,240": the P is the byte 8; line 1 has a P at byte 0 ("POKé" would not be, no space after).
        let glyphs = [glyph(0, 8, 90.), glyph(1, 14, 30.)];
        let signs = signs_in(&shown, &[Color::BLACK], &glyphs);
        assert_eq!(signs.len(), 1);
        assert_eq!((signs[0].centre.x, signs[0].colour), (90., Color::BLACK));
        // A text with no sign has none.
        assert!(signs_in("POKé BALL", &[], &[glyph(0, 0, 5.)]).is_empty());
    }

    /// The two bars lie across the P's stem and inside its height, one above the other, and keep to the P's width.
    #[test]
    fn the_two_bars_cross_the_stem_inside_the_p() {
        for (w, h) in [(7., 11.), (12., 16.), (20., 28.)] {
            let sign = Sign { centre: Vec2::new(50., 40.), size: Vec2::new(w, h), colour: Color::BLACK };
            let [a, b] = bars(&sign);
            let (left, top) = (50. - w / 2., 40. - h / 2.);
            assert!(a.x <= left && a.x + a.z >= left + 1., "reaches across the stem: {a:?}");
            assert!(a.y >= top && b.y + b.w <= top + h && a.y + a.w <= b.y, "inside the height, one above the other: {a:?} {b:?}");
            assert!(a.w >= 1. && a.z <= w + 1., "{a:?}");
        }
    }
}
