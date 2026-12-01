//! The scale of a stage that shows people and Pokémon together (0.10.1, Y-13 to Y-15): Oak's welcome today; the same
//! rule for any later stage of the kind.
//!
//! One scale for the whole stage, set by the person: the tallest person shown stands as tall as the stage allows, and
//! every other figure is drawn at that same scale by its model's own height (the sizes the models have in the field),
//! so NIDORAN F stands small at OAK's side. All figures stand on one ground line. With no person on the stage there is
//! no scale: `scale` says None and the Pokémon is drawn filling its frame, as the choosing scene does.
use super::portraits::{SIZE, VIEW};
use bevy::math::{Vec2, Vec3};

/// A person's height (metres) when his model is not installed: the stage's scale still comes from him, so the
/// Pokémon beside him keeps the size it would have.
pub const PERSON_STAND_IN_M: f32 = 1.7;
/// NIDORAN F's height (metres) when its model is not installed: FireRed's Pokédex says 0.4 m.
pub const NIDORAN_F_STAND_IN_M: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Person,
    Pokemon,
}

/// A figure on the stage: what it is and its model's height in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure {
    pub kind: Kind,
    pub height_m: f32,
}

/// The stage's scale in pixels per metre: the tallest person fills `stage_h`. None when no person stands on the stage.
pub fn scale(figures: &[Figure], stage_h: f32) -> Option<f32> {
    let tallest = figures.iter().filter(|f| f.kind == Kind::Person).map(|f| f.height_m).fold(0., f32::max);
    (tallest > 0.).then(|| stage_h / tallest)
}

/// A figure's height on the stage in pixels.
pub fn height_px(figure: &Figure, k: f32) -> f32 {
    figure.height_m * k
}

/// How a drawn portrait sits against its model: the metres its square view spans, where the model's origin (its feet)
/// stands in the picture (pixels of the `SIZE` square), and the box of drawn pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pic {
    pub span_m: f32,
    pub foot: Vec2,
    pub drawn: [u32; 4],
}

impl Pic {
    /// The model's height in metres as drawn (the drawn box's height against the view's span): the figure's own size,
    /// as its picture shows it, whatever a table says of it.
    pub fn height_m(&self) -> f32 {
        (self.drawn[3] - self.drawn[1]) as f32 / SIZE as f32 * self.span_m
    }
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

/// A picture's square on the stage, in pixels from the stage's left and top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub left: f32,
    pub top: f32,
    pub side: f32,
}

/// The square that draws `pic` at `k` pixels per metre with its feet at (`foot_x`, `ground_y`).
pub fn place(pic: &Pic, k: f32, foot_x: f32, ground_y: f32) -> Placed {
    let side = pic.span_m * k;
    let s = side / SIZE as f32;
    Placed { left: foot_x - pic.foot.x * s, top: ground_y - pic.foot.y * s, side }
}

/// How far the drawn model reaches left and right of its feet, in pixels, at `k`.
pub fn reach(pic: &Pic, k: f32) -> (f32, f32) {
    let s = pic.span_m * k / SIZE as f32;
    ((pic.foot.x - pic.drawn[0] as f32).max(0.) * s, (pic.drawn[2] as f32 - pic.foot.x).max(0.) * s)
}

/// The portrait camera's direction, for callers that only hold a picture.
pub fn eye() -> Vec3 {
    VIEW.normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(h: f32) -> Figure {
        Figure { kind: Kind::Person, height_m: h }
    }
    fn mon(h: f32) -> Figure {
        Figure { kind: Kind::Pokemon, height_m: h }
    }

    #[test]
    fn the_tallest_person_sets_the_scale_and_fills_the_stage() {
        let k = scale(&[mon(0.4), person(1.7)], 400.).unwrap();
        assert!((height_px(&person(1.7), k) - 400.).abs() < 1e-3);
        let k2 = scale(&[person(1.7), person(1.9)], 400.).unwrap();
        assert!((height_px(&person(1.9), k2) - 400.).abs() < 1e-3);
    }

    #[test]
    fn a_pokemon_is_drawn_by_its_height_against_the_persons() {
        let k = scale(&[person(1.7), mon(0.4)], 425.).unwrap();
        assert!((height_px(&mon(0.4), k) - 100.).abs() < 1e-3);
        assert!(height_px(&mon(0.4), k) < height_px(&person(1.7), k) / 3.);
        assert!(height_px(&mon(0.4), k) > height_px(&mon(0.2), k));
        // A Pokémon taller than the person stands taller: the same rule, no clamping to a frame.
        assert!(height_px(&mon(2.0), k) > height_px(&person(1.7), k));
    }

    #[test]
    fn with_no_person_there_is_no_scale_and_the_pokemon_fills_its_frame() {
        assert_eq!(scale(&[mon(0.4)], 400.), None);
        assert_eq!(scale(&[], 400.), None);
    }

    #[test]
    fn a_missing_model_keeps_the_stand_in_at_its_figures_size() {
        let k = scale(&[person(PERSON_STAND_IN_M), mon(NIDORAN_F_STAND_IN_M)], 340.).unwrap();
        assert!((height_px(&mon(NIDORAN_F_STAND_IN_M), k) - 80.).abs() < 1e-3);
        // Installed or not, the same height gives the same size.
        assert_eq!(height_px(&mon(0.4), k), height_px(&mon(NIDORAN_F_STAND_IN_M), k));
    }

    #[test]
    fn every_figure_stands_on_one_ground_line() {
        let eye = eye();
        for (h, lift) in [(1.7_f32, 0.), (0.4, 0.), (0.9, 0.5)] {
            let at = Vec3::new(3000., 0., 3000.);
            let aim = at + Vec3::Y * (lift + h * 0.5) + Vec3::new(0.1, 0., -0.05);
            let span = h * 1.3;
            let pic = Pic { span_m: span, foot: foot_px(at, aim, span, eye), drawn: [100, 50, 400, 450] };
            for k in [150., 250.] {
                let p = place(&pic, k, 600., 500.);
                let s = p.side / SIZE as f32;
                assert!((p.top + pic.foot.y * s - 500.).abs() < 1e-3);
                assert!((p.left + pic.foot.x * s - 600.).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn the_feet_are_found_in_the_picture() {
        let eye = eye();
        let at = Vec3::new(3000., 0., 3000.);
        let f = foot_px(at, at, 2., eye);
        assert!((f - Vec2::splat(256.)).length() < 1e-3);
        // Aimed a metre above, the feet are about a metre of the view below the middle.
        let f = foot_px(at, at + Vec3::Y, 2., eye);
        let px_per_m = 512. / 2.;
        assert!(f.y > 256. + 0.9 * px_per_m && f.y < 256. + px_per_m);
        assert!((f.x - 256.).abs() < 0.2 * px_per_m);
    }

    #[test]
    fn a_picture_is_the_same_scale_whatever_its_view() {
        // A view twice as wide is drawn twice as large a square: one pixel per metre scale for every picture.
        let a = Pic { span_m: 2.0, foot: Vec2::new(256., 400.), drawn: [100, 56, 400, 400] };
        let b = Pic { span_m: 1.0, foot: Vec2::new(256., 400.), drawn: [100, 56, 400, 400] };
        let (pa, pb) = (place(&a, 200., 0., 0.), place(&b, 200., 0., 0.));
        assert!((pa.side / pb.side - 2.).abs() < 1e-4);
    }

    #[test]
    fn a_drawn_picture_tells_its_models_height() {
        let pic = Pic { span_m: 2., foot: Vec2::new(256., 400.), drawn: [100, 56, 400, 456] };
        assert!((pic.height_m() - 1.5625).abs() < 1e-4);
    }

    #[test]
    fn the_reach_is_the_models_width_each_side_of_its_feet() {
        let pic = Pic { span_m: 2., foot: Vec2::new(250., 400.), drawn: [100, 56, 410, 400] };
        let (l, r) = reach(&pic, 256.);
        // 2 m x 256 px/m = 512 px side: one pixel per picture pixel.
        assert!((l - 150.).abs() < 1e-3 && (r - 160.).abs() < 1e-3);
    }
}
