//! Who a battle's picture must show, asked one way of every view (BUG-5e1a7bb6), and Let's Go's home view, which passes it by
//! the way it is built. Plain numbers, metres, y up.

use crate::battle_waiting::Safe;

type V = [f32; 3];

/// One drawn body: its feet, how far it reaches sideways and how high it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub feet: V,
    pub reach: f32,
    pub top: f32,
}

/// A view: the eye, the way it looks (a unit vector) and its lens top to bottom (radians).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub eye: V,
    pub forward: V,
    pub fov: f32,
}

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn times(a: V, k: f32) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V) -> V {
    let n = dot(a, a).sqrt();
    if n < 1e-9 { [0.; 3] } else { times(a, 1. / n) }
}

impl View {
    /// The view's right hand, level.
    fn right(&self) -> V {
        unit(cross(self.forward, [0., 1., 0.]))
    }
    /// Where `p` falls in the picture, as shares from its top left; none behind the eye.
    pub fn on_screen(&self, p: V, aspect: f32) -> Option<(f32, f32)> {
        let right = self.right();
        let up = cross(right, self.forward);
        let rel = sub(p, self.eye);
        let z = dot(rel, self.forward);
        let half = (self.fov / 2.).tan();
        (z > 0.05).then(|| (0.5 + dot(rel, right) / z / half / aspect / 2., 0.5 - dot(rel, up) / z / half / 2.))
    }
}

impl Body {
    fn at(&self, share: f32) -> V {
        [self.feet[0], self.feet[1] + self.top * share, self.feet[2]]
    }
    /// Does the line from `a` to `b` pass through it?
    pub fn crosses(&self, a: V, b: V) -> bool {
        let (d, from) = (sub(b, a), sub(a, self.feet));
        let (flat, out) = (d[0] * d[0] + d[2] * d[2], from[0] * d[0] + from[2] * d[2]);
        let beyond = from[0] * from[0] + from[2] * from[2] - self.reach * self.reach;
        let (mut low, mut high) = if flat < 1e-9 {
            if beyond > 0. {
                return false;
            }
            (0., 1.)
        } else {
            let under = out * out - flat * beyond;
            if under < 0. {
                return false;
            }
            ((-out - under.sqrt()) / flat, (-out + under.sqrt()) / flat)
        };
        (low, high) = (low.max(0.), high.min(1.));
        if low > high {
            return false;
        }
        let (y0, y1) = (from[1] + d[1] * low, from[1] + d[1] * high);
        y0.max(y1) >= 0. && y0.min(y1) <= self.top
    }
    /// The box it takes in the picture: left, top, right, bottom. None where any of it is behind the eye.
    pub fn frame(&self, view: View, aspect: f32) -> Option<[f32; 4]> {
        let side = times(view.right(), self.reach);
        let mut out = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in [sub(self.at(0.), side), add(self.at(0.), side), sub(self.at(1.), side), add(self.at(1.), side)] {
            let (x, y) = view.on_screen(p, aspect)?;
            out = [out[0].min(x), out[1].min(y), out[2].max(x), out[3].max(y)];
        }
        Some(out)
    }
}

/// The lowest a card reaches over the columns of the picture from `left` to `right` (0 where none hangs over them).
fn cards_over(safe: Safe, left: f32, right: f32) -> f32 {
    safe.cards.iter().filter(|&&(l, r, _)| left < r && l < right).fold(0., |low, c| low.max(c.2))
}

fn free(view: View, to: V, others: &[Body]) -> bool {
    !others.iter().any(|o| o.crosses(view.eye, to))
}

/// SEEN: its whole body between the picture's left, right and top edges, over the text box and under the cards, and no line from
/// the eye to its feet, middle, head or either side meets another body. `others` never holds the body asked about.
pub fn seen(view: View, body: Body, others: &[Body], safe: Safe) -> bool {
    let Some([left, top, right, bottom]) = body.frame(view, safe.aspect) else { return false };
    let side = times(view.right(), body.reach * 0.9);
    let lines = [body.at(0.05), body.at(0.5), body.at(0.95), sub(body.at(0.5), side), add(body.at(0.5), side)];
    left >= 0. && right <= 1. && bottom <= safe.bottom && top >= cards_over(safe, left, right) && lines.iter().all(|&p| free(view, p, others))
}

/// KEPT: its head and its middle are in the picture over the text box, the middle between 0.2 and 0.8 across, and no line to
/// either meets another body; an edge may cut the rest.
pub fn kept(view: View, body: Body, others: &[Body], safe: Safe) -> bool {
    let (head, middle) = (body.at(0.95), body.at(0.5));
    let (Some(h), Some(m)) = (view.on_screen(head, safe.aspect), view.on_screen(middle, safe.aspect)) else { return false };
    (0.2..=0.8).contains(&m.0) && (0. ..=1.).contains(&h.0) && h.1 >= 0. && m.1 <= safe.bottom && free(view, head, others) && free(view, middle, others)
}

/// Wholly out of the picture (what a person is where he is not SEEN).
pub fn out(view: View, body: Body, aspect: f32) -> bool {
    // (any part behind the eye: the parts ahead of it are asked one by one)
    let side = times(view.right(), body.reach);
    let points = [0., 0.25, 0.5, 0.75, 1.].into_iter().flat_map(|s| [sub(body.at(s), side), body.at(s), add(body.at(s), side)]);
    !points.into_iter().filter_map(|p| view.on_screen(p, aspect)).any(|(x, y)| (0. ..=1.).contains(&x) && (0. ..=1.).contains(&y))
}

/// Let's Go's lens of a still view told from a Pokemon (radians: 0.524 in its own files).
pub const HOME_FOV: f32 = 0.524;
/// How far Let's Go's home looks up.
const LOOKS_UP: f32 = 2.;
/// Where across the picture the far one's middle stands.
const FAR_ACROSS: f32 = 0.72;
/// The open picture between the two bodies, at least.
pub const OPEN_GROUND: f32 = 0.1;

/// The two spots of the row, who stands on them, and who else is drawn (RED first).
#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    pub near_spot: V,
    pub far_spot: V,
    pub near: Option<Body>,
    pub far: Option<Body>,
    pub red: Option<Body>,
    pub others: &'a [Body],
}

/// The eye `back` metres level from the near spot, `off` degrees off the row on the player's right, looking so that the far one
/// stands at `across`, and as far up as the near one's middle and the far one's feet still clear the text box (one body alone: its
/// feet, as the picture must show it whole).
fn from(row: &Row, off: f32, back: f32, height: f32, across: f32, safe: Safe) -> View {
    let along = unit([row.near_spot[0] - row.far_spot[0], 0., row.near_spot[2] - row.far_spot[2]]);
    // (the player's right, facing the foe)
    let right = [along[2], 0., -along[0]];
    let (s, c) = off.to_radians().sin_cos();
    let way = add(times(along, c), times(right, s));
    let floor = row.near_spot[1];
    let eye = [row.near_spot[0] + way[0] * back, floor + height, row.near_spot[2] + way[2] * back];
    let half = (HOME_FOV / 2.).tan();
    let aimed = row.far.or(row.near);
    let spot = aimed.map_or(row.far_spot, |b| b.feet);
    // Turned about y until `spot` stands `across` the picture: the heading to it, less the angle that share of the width takes.
    let heading = (spot[0] - eye[0]).atan2(eye[2] - spot[2]);
    let yaw = heading - ((across - 0.5) * 2. * half * safe.aspect).atan();
    // The tilt: how far under the eye's own height each thing that must clear the box lies, against the box's own line.
    let under = |p: V| (eye[1] - p[1]).atan2(((p[0] - eye[0]).powi(2) + (p[2] - eye[2]).powi(2)).sqrt());
    let line = ((safe.bottom - 0.5 - 0.005) * 2. * half).atan();
    let near = row.near.map(|b| under(if row.far.is_some() { b.at(0.5) } else { b.feet }));
    let low = near.into_iter().chain(row.far.map(|b| under(b.feet))).fold(f32::MIN, f32::max);
    let pitch = LOOKS_UP.to_radians().min(line - low.max(0.));
    let (sp, cp) = pitch.sin_cos();
    View { eye, forward: [yaw.sin() * cp, sp, -yaw.cos() * cp], fov: HOME_FOV }
}

/// Does `view` hold what the home view must: the far one SEEN, the near one KEPT and no wider than half, open ground between
/// them, RED whole or out, the eye a hand clear of every body?
pub fn holds_home(row: &Row, view: View, safe: Safe) -> bool {
    let drawn: Vec<Body> = row.near.into_iter().chain(row.far).chain(row.red).chain(row.others.iter().copied()).collect();
    let but = |b: Body| -> Vec<Body> { drawn.iter().copied().filter(|o| *o != b).collect() };
    let clear = drawn.iter().all(|b| {
        let d = ((view.eye[0] - b.feet[0]).powi(2) + (view.eye[2] - b.feet[2]).powi(2)).sqrt();
        d >= b.reach + 0.2 || view.eye[1] > b.feet[1] + b.top + 0.2
    });
    let red = row.red.is_none_or(|r| out(view, r, safe.aspect) || r.frame(view, safe.aspect).is_some_and(|[l, t, r, b]| l >= 0. && t >= 0. && r <= 1. && b <= 1.));
    let pair = match (row.near, row.far) {
        (Some(n), Some(f)) => {
            let (Some(a), Some(b)) = (n.frame(view, safe.aspect), f.frame(view, safe.aspect)) else { return false };
            seen(view, f, &but(f), safe) && kept(view, n, &but(n), safe) && a[2] - a[0] <= 0.5 && b[0] - a[2] >= OPEN_GROUND
        }
        (Some(n), None) => seen(view, n, &but(n), safe),
        (None, Some(f)) => seen(view, f, &but(f), safe),
        (None, None) => true,
    };
    clear && red && pair
}

/// Let's Go's home view of `row`, turned `turn` degrees farther off the row (0 as it stands): three-quarter behind the near one
/// on the player's right, stepped back along its own line while the picture's conditions fail, turned out where a third body
/// stands across. None when no place of its reach holds them.
pub fn home_turned(row: &Row, turn: f32, safe: Safe) -> Option<View> {
    let h = row.near.map_or(0., |b| b.top);
    let off = if h >= 1.6 { 50. } else { 40. } + turn;
    let back = (1.4 + 2. * h).max(2.4);
    let height = (0.4 * h).max(0.5);
    let across = if row.far.is_some() { FAR_ACROSS } else { 0.5 };
    let mut reach = back;
    for _ in 0..24 {
        // (the far one a little farther in, where the edge or the near one asks it)
        for across in [across, across - 0.06, across + 0.06] {
            let view = from(row, off, reach, height, across, safe);
            if holds_home(row, view, safe) {
                return Some(view);
            }
        }
        reach *= 1.07;
    }
    None
}

/// The home view: `home_turned`, turned out 5 degrees at a time where the unturned line has no place; where none has any, the
/// eye's first place as it stands.
pub fn home(row: &Row, safe: Safe) -> View {
    (0..=8).find_map(|n| home_turned(row, n as f32 * 5., safe)).unwrap_or_else(|| {
        let h = row.near.map_or(0., |b| b.top);
        from(row, if h >= 1.6 { 50. } else { 40. }, (1.4 + 2. * h).max(2.4), (0.4 * h).max(0.5), FAR_ACROSS, safe)
    })
}

/// How far the slow turn may go from home: the last 5 degree step every place up to which still holds the picture.
pub fn most_turn(row: &Row, safe: Safe) -> f32 {
    (1..=6).map(|n| n as f32 * 5.).take_while(|t| home_turned(row, *t, safe).is_some()).last().unwrap_or(0.)
}

/// What a view that is not home must show to be shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Must {
    /// Each of the subjects SEEN (a send-out's thrower, a legendary's arrival).
    Whole,
    /// One of them KEPT (a waiting view of the one it is told from, a move's own shot).
    One,
}

/// Whether a waiting view may be shown, the wild one `far` and the own one `near` standing or not.
pub fn waiting_may_show(view: View, opening: bool, near: Option<Body>, far: Option<Body>, red: Option<Body>, by: &[Body], safe: Safe) -> bool {
    // (RED stands before a Pokemon as much as anyone does: one behind him is not in the picture)
    let by: Vec<Body> = by.iter().copied().chain(red).collect();
    let by = by.as_slice();
    // (in the opening, before the own one is out, the one who stands is the moment: whole, or home is shown)
    if opening && near.is_none() {
        return may_show(view, Must::Whole, &far.into_iter().collect::<Vec<_>>(), by, safe);
    }
    let stand: Vec<Body> = near.into_iter().chain(far).collect();
    may_show(view, Must::One, &stand, by, safe)
}

/// Whether `view`, with its own lens, shows its moment: a view that fails is not shown, home is.
pub fn may_show(view: View, must: Must, subjects: &[Body], others: &[Body], safe: Safe) -> bool {
    let but = |s: Body| -> Vec<Body> { others.iter().copied().filter(|o| *o != s).collect() };
    match must {
        Must::Whole => subjects.iter().all(|s| seen(view, *s, &but(*s), safe)),
        Must::One => subjects.is_empty() || subjects.iter().any(|s| kept(view, *s, &but(*s), safe)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEAR: V = [0., 0., 1.6];
    const FAR: V = [0., 0., -3.8];
    /// (own, foe), metres: a small own Pokemon before a big foe, and the reverse; two of each; a VENUSAUR before a KADABRA.
    const PAIRS: [[f32; 2]; 5] = [[0.3, 2.0], [2.0, 0.3], [0.3, 0.3], [2.0, 2.0], [2.4, 1.3]];

    fn safe() -> Safe {
        Safe { aspect: 16. / 9., bottom: 0.649, cards: [(0.0, 0.3, 0.17), (0.7, 1.0, 0.17)] }
    }
    fn body(at: V, h: f32) -> Body {
        Body { feet: at, reach: (0.4 * h).clamp(0.15, 1.2), top: h }
    }
    fn red() -> Body {
        Body { feet: [-0.3, 0., 3.9], reach: 0.35, top: 1.6 }
    }
    fn row(p: [f32; 2], others: &[Body]) -> Row<'_> {
        Row { near_spot: NEAR, far_spot: FAR, near: Some(body(NEAR, p[0])), far: Some(body(FAR, p[1])), red: Some(red()), others }
    }

    /// BUG-5e1a7b81, every height: where a tall foe's head would stand under its card the opening clip is refused (battle_waiting.rs)
    /// and the battle opens on home. Home holds the whole of it, under the card's lower edge and clear of the text box, to 3.7 m.
    #[test]
    fn home_holds_the_whole_head_of_every_foe_the_opening_clip_is_refused_for() {
        for own in [0.3, 1.0, 2.0] {
            for tenths in 21..=37 {
                let far = tenths as f32 / 10.;
                let view = home(&row([own, far], &[]), safe());
                assert!(seen(view, body(FAR, far), &[body(NEAR, own), red()], safe()), "a foe of {far} m before an own of {own} m: {view:?}");
            }
        }
    }

    #[test]
    fn home_shows_the_far_one_whole_and_unhidden() {
        for p in PAIRS {
            let view = home(&row(p, &[]), safe());
            assert!(seen(view, body(FAR, p[1]), &[body(NEAR, p[0]), red()], safe()), "the foe is not seen from home, sizes {p:?}: {view:?}");
        }
    }

    #[test]
    fn home_leaves_open_ground_and_keeps_the_near_one() {
        for p in PAIRS {
            let view = home(&row(p, &[]), safe());
            let (n, f) = (body(NEAR, p[0]), body(FAR, p[1]));
            assert!(kept(view, n, &[f, red()], safe()), "the own one is not kept, sizes {p:?}");
            let (a, b) = (n.frame(view, safe().aspect).unwrap(), f.frame(view, safe().aspect).unwrap());
            assert!(a[2] - a[0] <= 0.5, "the own one takes {} of the width, sizes {p:?}", a[2] - a[0]);
            assert!(b[0] - a[2] >= OPEN_GROUND, "open ground {} between them, sizes {p:?}", b[0] - a[2]);
        }
    }

    /// D-2020's T5: a soft mark on the foe's front has air behind it from the home view: the line from the eye through it meets
    /// the foe's body over a metre behind the mark or not at all.
    /// A big one before a small foe only: home looks past the user's side, some 25 degrees off the row as the foe sees it, so a body as wide
    /// as its front mark is far out (a small user's home, or a big foe) stands right behind that mark; no home view can give those air.
    #[test]
    fn a_soft_mark_on_the_foes_front_has_air_behind_it() {
        for p in [[2.0, 0.3]] {
            let view = home(&row(p, &[]), safe());
            let foe = body(FAR, p[1]);
            // (Let's Go's point 5: the front of the face, past the body, toward the other)
            let mark = [FAR[0], FAR[1] + p[1] * 0.8, FAR[2] + foe.reach + 0.2];
            let through: V = add(mark, times(unit(sub(mark, view.eye)), 1.));
            assert!(!foe.crosses(mark, through), "the mark lies on the foe's body, sizes {p:?}");
        }
    }

    #[test]
    fn red_is_whole_or_out_in_home() {
        for p in PAIRS {
            let view = home(&row(p, &[]), safe());
            let whole = red().frame(view, safe().aspect).is_some_and(|[l, t, r, b]| l >= 0. && t >= 0. && r <= 1. && b <= 1.);
            assert!(whole || out(view, red(), safe().aspect), "RED is cut, sizes {p:?}");
        }
    }

    #[test]
    fn with_one_side_gone_home_shows_the_other_whole() {
        for p in PAIRS {
            let both = row(p, &[]);
            for one in [Row { far: None, ..both }, Row { near: None, ..both }] {
                let view = home(&one, safe());
                let stands = one.near.or(one.far).unwrap();
                assert!(seen(view, stands, &[red()], safe()), "the one that stands is not seen, sizes {p:?}");
            }
        }
    }

    /// BUG-5e1a7c3b: a body alone, tilted by its middle, asked the eye to step back 17 to 23 times, 11 to 34 metres.
    #[test]
    fn a_lone_body_s_view_is_told_from_its_feet() {
        for tenths in 3..=37 {
            let h = tenths as f32 / 10.;
            let own = body(NEAR, h);
            let alone = Row { far: None, ..row([h, h], &[]) };
            let view = home(&alone, safe());
            let off = ((view.eye[0] - NEAR[0]).powi(2) + (view.eye[2] - NEAR[2]).powi(2)).sqrt();
            let first = (1.4 + 2. * h).max(2.4);
            assert!(off <= first * 1.07_f32.powi(4) + 0.01, "{h} m: {off} m off, first {first}");
            assert!(seen(view, own, &[red()], safe()), "{h} m: not seen {view:?}");
        }
    }

    #[test]
    fn every_place_of_the_slow_turn_has_the_far_one_seen() {
        for p in PAIRS {
            let row = row(p, &[]);
            for n in 0..=(most_turn(&row, safe()) / 5.) as usize {
                let view = home_turned(&row, n as f32 * 5., safe()).expect("a place of the turn");
                assert!(seen(view, body(FAR, p[1]), &[body(NEAR, p[0]), red()], safe()), "turned {n} steps, sizes {p:?}");
            }
        }
    }

    /// The judge's indoor THUNDERBOLT film (BUG-5e1a7bb6): while a line waited for the button the view turned to bare floor with RED's feet at
    /// the top edge. A wait's view keeps a Pokemon, in a room as out of doors: that one is not shown.
    #[test]
    fn a_wait_s_view_of_bare_floor_with_red_s_feet_at_the_top_is_refused() {
        for p in PAIRS {
            let (n, f) = (body(NEAR, p[0]), body(FAR, p[1]));
            // (over RED's feet, looking down and away from the two: nothing but the floor)
            let view = View { eye: [-0.3, 2.0, 5.0], forward: unit([0., -0.9, -0.4]), fov: 0.8 };
            assert!(view.on_screen(red().feet, safe().aspect).is_some_and(|(x, y)| (0. ..=1.).contains(&x) && y < 0.5), "RED's feet in the top half, sizes {p:?}");
            assert!(!may_show(view, Must::One, &[n, f], &[red()], safe()), "a view of the floor is shown, sizes {p:?}");
        }
    }

    #[test]
    fn until_the_own_one_is_out_a_battle_s_opening_shows_the_one_standing_whole() {
        // BUG-5e1a7bb6: from the field's first picture to the button the wild one whole. A waiting view that only keeps it (its
        // feet under the text box) is one for later, between the moves of two who stand.
        for p in PAIRS {
            let foe = body(FAR, p[1]);
            let home = home(&Row { near: None, ..row(p, &[]) }, safe());
            let cut = (1..60).map(|n| View { forward: unit([home.forward[0], home.forward[1] + n as f32 * 0.005, home.forward[2]]), ..home })
                .find(|v| !seen(*v, foe, &[], safe()) && kept(*v, foe, &[], safe()))
                .unwrap_or_else(|| panic!("no view cuts it, sizes {p:?}"));
            assert!(!waiting_may_show(cut, true, None, Some(foe), None, &[], safe()), "the opening shows it cut, sizes {p:?}");
            assert!(waiting_may_show(home, true, None, Some(foe), None, &[], safe()), "home is refused, sizes {p:?}");
            assert!(waiting_may_show(cut, false, None, Some(foe), None, &[], safe()), "between moves the one kept is enough, sizes {p:?}");
        }
    }

    #[test]
    fn a_waiting_view_whose_only_pokemon_stands_behind_red_is_not_shown() {
        // BUG-5e1a7bb6 (program 95): as the move buttons came up RED alone stood in the picture for four seconds; the wild RATTATA was
        // counted as held though RED stood between it and the eye.
        let foe = body(FAR, 0.3);
        let red = Body { feet: [FAR[0], 0., FAR[2] + 2.], reach: 0.35, top: 1.6 };
        let view = View { eye: [FAR[0], 0.4, FAR[2] + 6.], forward: [0., 0., -1.], fov: HOME_FOV };
        assert!(waiting_may_show(view, false, None, Some(foe), None, &[], safe()), "the foe is held with no one before it");
        assert!(!waiting_may_show(view, false, None, Some(foe), Some(red), &[], safe()), "RED stands before the only Pokemon in it");
    }

    #[test]
    fn every_view_asks_the_one_function() {
        for p in PAIRS {
            let view = home(&row(p, &[]), safe());
            let subject = body(FAR, p[1]);
            let across = body([(view.eye[0] + FAR[0]) / 2., 0., (view.eye[2] + FAR[2]) / 2.], 2.5);
            for must in [Must::Whole, Must::One] {
                assert!(may_show(view, must, &[subject], &[], safe()), "{must:?}, sizes {p:?}");
                assert!(!may_show(view, must, &[subject], &[across], safe()), "{must:?} through one who stands there, sizes {p:?}");
            }
        }
    }

    #[test]
    fn a_view_is_asked_with_the_lens_it_is_drawn_with() {
        // A subject near the edge: inside at 42 degrees, out at 30.
        let at = |fov: f32| View { eye: [0., 1., 6.], forward: [0., 0., -1.], fov };
        let aside = Body { feet: [4.0, 0., -3.8], reach: 0.3, top: 0.8 };
        assert!(may_show(at(0.733), Must::One, &[aside], &[], safe()));
        assert!(!may_show(at(HOME_FOV), Must::One, &[aside], &[], safe()));
    }

    #[test]
    fn a_third_body_across_turns_the_eye() {
        for p in PAIRS {
            let plain = home(&row(p, &[]), safe());
            // one who stands by, halfway from the eye to the foe's middle
            let mid = [(plain.eye[0] + FAR[0]) / 2., 0., (plain.eye[2] + FAR[2]) / 2.];
            let boy = [body(mid, 1.6)];
            let view = home(&row(p, &boy), safe());
            assert!(seen(view, body(FAR, p[1]), &[body(NEAR, p[0]), red(), boy[0]], safe()), "the foe is behind the one who stands by, sizes {p:?}");
        }
    }
}
