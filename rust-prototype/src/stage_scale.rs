//! The scale and the placing of a stage that shows people and Pokémon together (0.10.1, Y-13 to Y-15): Oak's welcome
//! today; the same code for any later stage of the kind.
//!
//! One scale for the whole stage, set by the person: the tallest person shown stands as tall as the stage allows, and
//! every other figure is drawn at that same scale by its model's own height in the world (the bounds of the model as
//! it stands, one source for people and Pokémon; Y-13a), so NIDORAN F stands small at OAK's side. All figures stand on
//! one ground line. The picture of a model only says where the model stands inside it. When the window leaves the
//! stage too little room, every figure is scaled down together to fit; with no room at all none is drawn (Y-13b).
//! With no person on the stage there is no scale: the Pokémon is drawn filling its frame, as the choosing scene does.
use super::portraits::{SIZE, VIEW};
use bevy::math::{Vec2, Vec3};

/// A person's height (metres) when his model cannot be drawn: the stage's scale still comes from him, so the Pokémon
/// beside him keeps the size it would have.
pub const PERSON_STAND_IN_M: f32 = 1.7;
/// NIDORAN F's height (metres) when its model cannot be drawn: FireRed's Pokédex says 0.4 m.
pub const NIDORAN_F_STAND_IN_M: f32 = 0.4;
/// Pixels between the figures' drawn edges.
pub const FIGURE_GAP: f32 = 24.;
/// Pixels between the ground line and the bottom margin it stands above.
pub const GROUND_GAP: f32 = 18.;
/// How far a person reaches each side of his feet, as a share of his height, when no picture shows it.
const PERSON_REACH: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Person,
    Pokemon,
}

/// How a drawn portrait sits against its model: the metres its square view spans, where the model's origin (its feet)
/// stands in the picture (pixels of the `SIZE` square), the box of drawn pixels (for how far the model reaches
/// sideways), and the model's own height in metres (the bounds of the model as it stands).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pic {
    pub span_m: f32,
    pub foot: Vec2,
    pub drawn: [u32; 4],
    pub model_h: f32,
}

/// One figure of the stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub kind: Kind,
    /// The model's own height in metres, or the stand-in's.
    pub height_m: f32,
    /// How its model's picture sits (None: a stand-in, or nothing).
    pub pic: Option<Pic>,
    /// Something is drawn for it (a person with no picture takes his place in the scale but shows nothing).
    pub shown: bool,
}

impl Slot {
    /// A figure: its model's own height when its picture says one (a model of no height, or a height that is not a
    /// number, counts as a model that is not there: Y-13c), else the stand-in's.
    pub fn of(kind: Kind, pic: Option<Pic>, stand_in_m: f32, shown: bool) -> Slot {
        let pic = pic.filter(|p| p.model_h.is_finite() && p.model_h > 0. && p.span_m.is_finite() && p.span_m > 0.);
        Slot { kind, height_m: pic.map_or(stand_in_m, |p| p.model_h), pic, shown }
    }
}

/// The room a stage has: figures stand between `top` and the ground line, from `left` to `right` (pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub ground: f32,
}

impl Area {
    /// The stage of a screen `width` x `height`: under `top`, its ground line `GROUND_GAP` above the `bottom` margin
    /// (the text box and what stands under it).
    pub fn of_screen(width: f32, height: f32, top: f32, bottom: f32) -> Area {
        Area { left: 0., right: width, top, ground: height - bottom - GROUND_GAP }
    }
}

/// A picture's square on the stage, in pixels from the screen's left and top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub left: f32,
    pub top: f32,
    pub side: f32,
}

/// Where a figure stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    pub foot_x: f32,
    /// How tall it stands, in pixels.
    pub height_px: f32,
    /// Its model's picture, placed (None for a stand-in).
    pub square: Option<Placed>,
    pub shown: bool,
}

/// A stage laid out: the scale (pixels per metre), where each figure stands (in the slots' order), the ground line,
/// and the span of the one ground shadow line under the figures drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub k: f32,
    pub ground: f32,
    pub standing: Vec<Standing>,
    pub shadow: Option<(f32, f32)>,
}

/// Where a model's origin falls in the picture of an orthographic view aimed at `aim`, `span` metres across, seen
/// along `eye_dir` (from the model toward the camera).
pub fn foot_px(origin: Vec3, aim: Vec3, span: f32, eye_dir: Vec3) -> Vec2 {
    let forward = -eye_dir;
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward).normalize();
    let per_px = span / SIZE as f32;
    let d = origin - aim;
    Vec2::new(SIZE as f32 / 2. + d.dot(right) / per_px, SIZE as f32 / 2. - d.dot(up) / per_px)
}

/// The portrait camera's direction, for callers that only hold a picture.
pub fn eye() -> Vec3 {
    VIEW.normalize()
}

/// The square that draws `pic` at `k` pixels per metre with its feet at (`foot_x`, `ground_y`).
pub fn place(pic: &Pic, k: f32, foot_x: f32, ground_y: f32) -> Placed {
    let side = pic.span_m * k;
    let s = side / SIZE as f32;
    Placed { left: foot_x - pic.foot.x * s, top: ground_y - pic.foot.y * s, side }
}

/// How far the drawn model reaches left and right of its feet, in metres, a picture of `span_m` metres across.
fn reach_m(slot: &Slot) -> (f32, f32) {
    match slot.pic {
        Some(p) => {
            let m = p.span_m / SIZE as f32;
            ((p.foot.x - p.drawn[0] as f32).max(0.) * m, (p.drawn[2] as f32 - p.foot.x).max(0.) * m)
        }
        None if slot.kind == Kind::Person => (slot.height_m * PERSON_REACH, slot.height_m * PERSON_REACH),
        None => (slot.height_m / 2., slot.height_m / 2.),
    }
}

/// The stage's layout, or None: no person on it (Y-15: the Pokémon alone fills its frame), or no room (Y-13b).
/// The first person stands in the middle of the area; the other figures stand to his left, in order, a gap between
/// their drawn edges (FireRed puts NIDORAN F to OAK's left). The scale is set by the tallest person so he fills the
/// area's height; it is made smaller until every figure is as high as the area allows and the figures fit its width.
pub fn layout(area: Area, slots: &[Slot]) -> Option<Layout> {
    let (h, w) = (area.ground - area.top, area.right - area.left);
    if !(h > 0. && w > 0. && h.is_finite() && w.is_finite()) {
        return None;
    }
    let first = slots.iter().position(|s| s.kind == Kind::Person)?;
    let tallest_person = slots.iter().filter(|s| s.kind == Kind::Person).map(|s| s.height_m).fold(0., f32::max);
    let tallest = slots.iter().map(|s| s.height_m).fold(0., f32::max);
    if !(tallest_person > 0.) {
        return None;
    }
    let person_x = area.left + w / 2.;
    let (pl, pr) = reach_m(&slots[first]);
    let others: Vec<usize> = (0..slots.len()).filter(|i| *i != first).collect();
    let left_m = pl + others.iter().map(|i| { let (l, r) = reach_m(&slots[*i]); l + r }).sum::<f32>();
    let gaps = FIGURE_GAP * others.len() as f32;
    let mut k = (h / tallest_person).min(h / tallest);
    if left_m > 0. {
        k = k.min((w / 2. - gaps) / left_m);
    }
    if pr > 0. {
        k = k.min(w / 2. / pr);
    }
    if !(k > 0. && k.is_finite()) {
        return None;
    }
    let mut standing = vec![Standing { foot_x: person_x, height_px: 0., square: None, shown: false }; slots.len()];
    let mut edge = person_x - pl * k - if others.is_empty() { 0. } else { FIGURE_GAP };
    standing[first].foot_x = person_x;
    for i in others {
        let (l, r) = reach_m(&slots[i]);
        standing[i].foot_x = edge - r * k;
        edge = standing[i].foot_x - l * k - FIGURE_GAP;
    }
    let mut shadow: Option<(f32, f32)> = None;
    for (st, s) in standing.iter_mut().zip(slots) {
        let (l, r) = reach_m(s);
        st.height_px = s.height_m * k;
        st.square = s.pic.map(|p| place(&p, k, st.foot_x, area.ground));
        st.shown = s.shown;
        if s.shown {
            let (a, b) = (st.foot_x - l * k, st.foot_x + r * k);
            shadow = Some(shadow.map_or((a, b), |(x, y)| (x.min(a), y.max(b))));
        }
    }
    Some(Layout { k, ground: area.ground, standing, shadow })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pic(model_h: f32, span: f32) -> Pic {
        // Feet two thirds down, the model drawn well inside its square, its drawn box NOT its height.
        Pic { span_m: span, foot: Vec2::new(256., 400.), drawn: [180, 100, 330, 410], model_h }
    }
    fn person(h: f32) -> Slot {
        Slot::of(Kind::Person, Some(pic(h, h * 1.3)), PERSON_STAND_IN_M, true)
    }
    fn mon(h: f32) -> Slot {
        Slot::of(Kind::Pokemon, Some(pic(h, h * 1.3)), NIDORAN_F_STAND_IN_M, true)
    }
    fn screen(w: f32, h: f32) -> Area {
        Area::of_screen(w, h, 84., 190.)
    }
    fn within(area: Area, l: &Layout, slots: &[Slot]) {
        for (st, s) in l.standing.iter().zip(slots) {
            let (rl, rr) = reach_m(s);
            assert!(st.height_px > 0. && st.height_px.is_finite());
            assert!(st.height_px <= area.ground - area.top + 0.01, "{st:?} in {area:?}");
            assert!(st.foot_x - rl * l.k >= area.left - 0.01 && st.foot_x + rr * l.k <= area.right + 0.01, "{st:?} in {area:?}");
        }
        if let Some((a, b)) = l.shadow {
            assert!(a >= area.left - 0.01 && b <= area.right + 0.01 && a < b);
        }
    }

    #[test]
    fn the_person_fills_the_stage_and_the_pokemon_stands_by_the_model_heights() {
        let area = screen(1280., 720.);
        let slots = [person(1.7), mon(0.4)];
        let l = layout(area, &slots).unwrap();
        assert!((l.standing[0].height_px - (area.ground - area.top)).abs() < 0.01);
        // NIDORAN F against OAK: the ratio of their models' heights, whatever the window.
        assert!((l.standing[1].height_px / l.standing[0].height_px - 0.4 / 1.7).abs() < 1e-4);
        let small = layout(screen(960., 540.), &slots).unwrap();
        assert!((small.standing[1].height_px / small.standing[0].height_px - 0.4 / 1.7).abs() < 1e-4);
        // She stands at his left, on his ground line.
        assert!(l.standing[1].foot_x < l.standing[0].foot_x);
    }

    #[test]
    fn a_figures_size_is_its_models_height_not_the_pictures_drawn_box() {
        let area = screen(1280., 720.);
        // The same model drawn in a tight view and in a loose one, with different drawn boxes: the same size on the stage.
        let tight = Pic { span_m: 2.0, foot: Vec2::new(256., 440.), drawn: [100, 20, 410, 450], model_h: 1.7 };
        let loose = Pic { span_m: 3.4, foot: Vec2::new(256., 300.), drawn: [200, 150, 310, 310], model_h: 1.7 };
        let a = layout(area, &[Slot::of(Kind::Person, Some(tight), 1.7, true)]).unwrap();
        let b = layout(area, &[Slot::of(Kind::Person, Some(loose), 1.7, true)]).unwrap();
        assert!((a.standing[0].height_px - b.standing[0].height_px).abs() < 0.01);
        // A model's own height decides, not the drawn box: a taller model of the same picture stands taller.
        let c = layout(area, &[person(1.7), Slot::of(Kind::Pokemon, Some(Pic { model_h: 0.8, ..tight }), 0.4, true)]).unwrap();
        let d = layout(area, &[person(1.7), Slot::of(Kind::Pokemon, Some(Pic { model_h: 0.4, ..tight }), 0.4, true)]).unwrap();
        assert!((c.standing[1].height_px / d.standing[1].height_px - 2.).abs() < 1e-4);
    }

    #[test]
    fn every_figure_stands_on_one_ground_line() {
        let area = screen(1280., 720.);
        let slots = [person(1.7), mon(0.4)];
        let l = layout(area, &slots).unwrap();
        for (st, s) in l.standing.iter().zip(&slots) {
            let (p, sq) = (s.pic.unwrap(), st.square.unwrap());
            // The model's feet in its placed picture are on the ground line, and under the figure's own x.
            let feet_y = sq.top + p.foot.y * sq.side / SIZE as f32;
            let feet_x = sq.left + p.foot.x * sq.side / SIZE as f32;
            assert!((feet_y - area.ground).abs() < 0.01 && (feet_x - st.foot_x).abs() < 0.01);
        }
    }

    #[test]
    fn the_feet_are_found_in_the_picture() {
        let eye = eye();
        let at = Vec3::new(3000., 0., 3000.);
        assert!((foot_px(at, at, 2., eye) - Vec2::splat(256.)).length() < 1e-3);
        let f = foot_px(at, at + Vec3::Y, 2., eye);
        assert!(f.y > 256. + 0.9 * 256. && f.y < 256. + 256. && (f.x - 256.).abs() < 0.2 * 256.);
    }

    #[test]
    fn with_no_person_there_is_no_scale_and_the_pokemon_fills_its_frame() {
        assert_eq!(layout(screen(1280., 720.), &[mon(0.4)]), None);
        assert_eq!(layout(screen(1280., 720.), &[]), None);
    }

    #[test]
    fn a_figure_without_a_model_keeps_the_stand_in_at_its_figures_size() {
        let area = screen(1280., 720.);
        // Her model is missing (or her picture could not be made): she stands at the stand-in's height beside him.
        let slots = [person(1.7), Slot::of(Kind::Pokemon, None, NIDORAN_F_STAND_IN_M, true)];
        let l = layout(area, &slots).unwrap();
        assert!(l.standing[1].square.is_none());
        assert!((l.standing[1].height_px / l.standing[0].height_px - 0.4 / 1.7).abs() < 1e-4);
        // His model is missing: the scale still comes from his stand-in, nothing of him is drawn.
        let slots = [Slot::of(Kind::Person, None, PERSON_STAND_IN_M, false), mon(0.4)];
        let l = layout(area, &slots).unwrap();
        assert!((l.standing[0].height_px - (area.ground - area.top)).abs() < 0.01);
        assert!(!l.standing[0].shown && l.standing[1].shown);
        let (a, b) = l.shadow.unwrap();
        assert!(b - a < l.standing[1].height_px * 2.5);
    }

    #[test]
    fn a_model_of_no_height_counts_as_a_model_that_is_not_there() {
        for bad in [0., -1., f32::NAN, f32::INFINITY * 0.] {
            let s = Slot::of(Kind::Person, Some(pic(bad, 2.)), PERSON_STAND_IN_M, true);
            assert_eq!(s.height_m, PERSON_STAND_IN_M);
            assert!(s.pic.is_none());
            let l = layout(screen(1280., 720.), &[s, mon(0.4)]).unwrap();
            assert!(l.k > 0.);
        }
    }

    #[test]
    fn no_room_draws_nothing_and_a_little_room_scales_everything_down_together() {
        let slots = [person(1.7), mon(0.4)];
        // No height, no width, a negative height: nothing is drawn, never a size of zero or less.
        assert_eq!(layout(Area::of_screen(1280., 200., 84., 190.), &slots), None);
        assert_eq!(layout(Area::of_screen(1280., 100., 84., 190.), &slots), None);
        assert_eq!(layout(Area::of_screen(0., 720., 84., 190.), &slots), None);
        assert_eq!(layout(Area::of_screen(40., 720., 84., 190.), &slots), None);
        // Every window size from tiny to huge, wide to tall: any layout drawn is inside the stage, scaled together.
        for w in (0..=40).map(|i| i as f32 * 60.) {
            for h in (0..=30).map(|i| i as f32 * 50.) {
                let area = screen(w, h);
                if let Some(l) = layout(area, &slots) {
                    assert!(l.k > 0. && l.k.is_finite(), "{w} x {h}");
                    within(area, &l, &slots);
                    assert!((l.standing[1].height_px / l.standing[0].height_px - 0.4 / 1.7).abs() < 1e-3, "{w} x {h}");
                }
            }
        }
        // A tall narrow window: the width, not the height, sets the scale, and she is still on the screen.
        let narrow = screen(300., 1200.);
        let l = layout(narrow, &slots).unwrap();
        assert!(l.standing[0].height_px < narrow.ground - narrow.top - 100.);
        within(narrow, &l, &slots);
    }

    #[test]
    fn a_pokemon_taller_than_the_person_still_fits_the_stage() {
        let area = screen(1280., 720.);
        let slots = [person(1.7), mon(3.4)];
        let l = layout(area, &slots).unwrap();
        within(area, &l, &slots);
        assert!((l.standing[1].height_px - (area.ground - area.top)).abs() < 0.01);
        assert!((l.standing[0].height_px * 2. - l.standing[1].height_px).abs() < 0.01);
    }
}
