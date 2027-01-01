//! Who of the map's own people stand round a battle in an arena, and where (D-1768, D-1780). No invented fillers: the people shown
//! on the map near RED, behind the foe where the battle's first frame sees them, left and right and their order across the picture
//! as on the map. Pure rule; the caller leaves out the foe and anyone hidden.

use bevy::math::{Quat, Vec3};

/// How near RED (cells) a person has to stand on the map, and how many are taken, the nearest first. One number for every kind of
/// place: a person 16 cells off is still seen from the field's camera.
const REACH: f32 = 16.;
const MOST: usize = 8;
/// The ring's two depths from the arena's middle (metres): the nearer half on the map on the inner one.
const INNER: f32 = 6.5;
const OUTER: f32 = 8.;
/// How much of the picture's half width an onlooker's place may use: a tenth of the width stays spare each side.
const SEEN: f32 = 0.8;
/// Between two of them, and from every battler (metres).
const APART: f32 = 1.2;
const FROM_BATTLERS: f32 = 2.;

/// The largest part of the picture of any move's own shot that one who only watches may take (a figure of ours, D-1931): the people
/// yield to the camera, never the camera to them.
pub(super) const ONLOOKER_SHARE: f32 = 0.08;
/// How far past its depth a place may be moved out (metres), a metre at a time, before the one it was for is left out.
const FURTHER: u8 = 6;

/// One person of the ring: which of `people`, the place and the way it faces (models face +Z).
#[derive(Clone, Copy, Debug)]
pub(super) struct Onlooker {
    pub who: usize,
    pub at: Vec3,
    pub facing: Quat,
}

/// The battle's home view and the stage it sees, in the stage's frame: the middle of the arena, the camera and what it looks at, its
/// vertical lens (degrees), and everyone already on the stage.
pub(super) struct View<'a> {
    pub middle: Vec3,
    pub eye: Vec3,
    pub aim: Vec3,
    pub lens: f32,
    pub battlers: &'a [Vec3],
    /// The views the moves' own shots cut to in this battle (`battle_stage::shot_views`), .
    pub shots: &'a [(Vec3, Vec3)],
    /// The views the made moves' own cameras cut to (`made_play::made_cameras`): eye, what it looks at, the lens in degrees.
    pub made: &'a [(Vec3, Vec3, f32)],
    /// Each person's own half width and height, in the order of `people`.
    pub body: &'a [(f32, f32)],
}

/// The part of the picture from `eye` to `look` (16:9) that the box round a person standing at `feet` takes, 0 to 1.
fn share(eye: Vec3, look: Vec3, lens: f32, feet: Vec3, (radius, height): (f32, f32)) -> f32 {
    crate::battle_sight::share(crate::battle_sight::View { eye, look, lens }, feet, radius, height)
}

impl View<'_> {
    /// The place at `bearing` from the middle (0 the line behind the foe, -Z; positive to the right) and `radius`.
    fn place(&self, bearing: f32, radius: f32) -> Vec3 {
        self.middle + Vec3::new(bearing.sin(), 0., -bearing.cos()) * radius
    }

    /// Where a point falls across the first frame: -1 the left edge, 1 the right one (16:9).
    fn across(&self, at: Vec3) -> f32 {
        let ahead = (self.aim - self.eye).normalize();
        let right = ahead.cross(Vec3::Y).normalize();
        let v = at - self.eye;
        v.dot(right) / (v.dot(ahead) * (self.lens.to_radians() / 2.).tan() * 16. / 9.)
    }

    /// The bearings (left, right) between which a place at `radius` is in the frame with its spare.
    fn arc(&self, radius: f32) -> (f32, f32) {
        let edge = |side: f32| (0..180).map(|d| side * (d as f32).to_radians()).take_while(|&b| self.across(self.place(b, radius)).abs() <= SEEN).last().unwrap_or(0.);
        (edge(-1.), edge(1.))
    }
}

/// Who of `people` takes part: within reach of RED's cell, the nearest first, at most `MOST`; with each, how far (cells).
fn in_reach(people: &[(i32, i32)], red: (i32, i32)) -> Vec<(usize, f32)> {
    let far = |p: (i32, i32)| ((p.0 - red.0) as f32).hypot((p.1 - red.1) as f32);
    let mut near: Vec<(usize, f32)> = people.iter().enumerate().map(|(i, &p)| (i, far(p))).filter(|&(_, d)| d > 0. && d <= REACH).collect();
    near.sort_by(|a, b| a.1.total_cmp(&b.1));
    near.truncate(MOST);
    near
}

/// Who of the map's people `(local id, model, cell)` may stand round the battle: never the foe's own figure, however the battle was
/// started (BUG-5e1a7b4e: BLUE stood twice in his own battle, which a script starts with nobody talked to). `foe_people`: the objects
/// of the map that are the foe (the one talked to, those whose script names his trainer, and the one whose script starts the battle).
/// `foe_model`: the model the stage draws the foe with. Somebody there is only one of (`alone`: BLUE, a leader, GIOVANNI) is left out
/// wherever he is drawn; another person who merely shares the model stays.
pub(super) fn not_the_foe<'a>(mut people: Vec<(u16, &'a str, (i32, i32))>, foe_people: &[u16], foe_model: Option<&str>, alone: bool) -> Vec<(u16, &'a str, (i32, i32))> {
    people.retain(|(id, key, _)| !foe_people.contains(id) && !(alone && foe_model == Some(*key)));
    people
}

/// Whether a trainer's picture is of somebody there is only one of.
pub(super) fn one_of_a_kind(pic: &str) -> bool {
    ["TRAINER_PIC_LEADER_", "TRAINER_PIC_ELITE_FOUR_", "TRAINER_PIC_CHAMPION_", "TRAINER_PIC_RIVAL_"].iter().any(|p| pic.starts_with(p))
}

/// The bearing a person had from RED on the map, from the line towards the foe: `step` is the cell offset from RED, `toward` the way
/// that becomes the arena's forward. -180 to 180 degrees (in radians), positive to RED's right.
fn bearing_of(step: (i32, i32), toward: (i32, i32)) -> f32 {
    let (ox, oz) = (step.0 as f32, step.1 as f32);
    let (fx, fz) = (toward.0 as f32, toward.1 as f32);
    (ox * -fz + oz * fx).atan2(ox * fx + oz * fz)
}

/// `bearing` pressed into the arc: each side by its own factor, so that left stays left and the order stays.
fn folded(bearing: f32, arc: (f32, f32)) -> f32 {
    bearing / std::f32::consts::PI * if bearing < 0. { -arc.0 } else { arc.1 }
}

/// The ring of a battle. `people` and `red` are cells of the map (x east, y south), `toward` the cell step RED faces at the battle's
/// start or the way to the foe (only its direction counts).
pub(super) fn ring(people: &[(i32, i32)], red: (i32, i32), toward: (i32, i32), view: &View) -> Vec<Onlooker> {
    let near = in_reach(people, red);
    let inner = near.len().div_ceil(2);
    // (who, the bearing folded into its own depth's arc, the radius), left to right as on the map
    let mut row: Vec<(usize, f32, f32, f32)> = near.iter().enumerate().map(|(n, &(who, _))| {
        let radius = if n < inner { INNER } else { OUTER };
        let was = bearing_of((people[who].0 - red.0, people[who].1 - red.1), toward);
        (who, was, folded(was, view.arc(radius)), radius)
    }).collect();
    row.sort_by(|a, b| a.1.total_cmp(&b.1));
    let step = 0.5_f32.to_radians();
    let clear = |at: Vec3, who: usize| view.shots.iter().all(|s| share(s.0, s.1, view.lens, at, view.body[who]) <= ONLOOKER_SHARE)
        && view.made.iter().all(|s| share(s.0, s.1, s.2, at, view.body[who]) <= ONLOOKER_SHARE);
    // One too wide for every place does not stand by, and takes no place in the row: left in it, the others were laid about him.
    row.retain(|&(who, _, _, radius)| (-360_i16..=360).any(|k| (0..=FURTHER).any(|out| clear(view.place(f32::from(k) * step, radius + f32::from(out)), who))));
    let open = |at: Vec3, placed: &[(usize, Vec3, f32)]| placed.iter().all(|p| p.1.distance(at) >= APART) && view.battlers.iter().all(|b| (at.x - b.x).hypot(at.z - b.z) >= FROM_BATTLERS);
    let free = |at: Vec3, who: usize, placed: &[(usize, Vec3, f32)]| clear(at, who) && open(at, placed);
    // From the left, each at its bearing or the next free one to the right of the one before in the picture.
    let mut placed: Vec<(usize, Vec3, f32)> = Vec::new();
    for &(who, _, wanted, radius) in &row {
        let after = placed.last().map(|p| view.across(p.1));
        let mut b = wanted;
        while b < std::f32::consts::PI && !(after.is_none_or(|x| view.across(view.place(b, radius)) > x) && free(view.place(b, radius), who, &placed)) {
            b += step;
        }
        placed.push((who, view.place(b, radius), b));
    }
    // Where that ran out of the picture on the right, from the right: each back to the left of the one after it.
    if placed.iter().zip(&row).any(|(p, r)| p.2 > view.arc(r.3).1) {
        placed.clear();
        for &(who, _, wanted, radius) in row.iter().rev() {
            let before = placed.last().map(|p| view.across(p.1));
            let mut b = wanted.min(view.arc(radius).1);
            while b > -std::f32::consts::PI && !(before.is_none_or(|x| view.across(view.place(b, radius)) < x) && free(view.place(b, radius), who, &placed)) {
                b -= step;
            }
            placed.push((who, view.place(b, radius), b));
        }
    }
    // Where the whole arc held no place for one: further out at its bearing, else it does not stand by.
    let mut kept: Vec<(usize, Vec3, f32)> = Vec::new();
    for &(who, at, b) in &placed {
        let out = (at.x - view.middle.x).hypot(at.z - view.middle.z);
        if let Some(at) = (0..=FURTHER).map(|k| view.place(b, out + f32::from(k))).find(|&p| clear(p, who) && (p == at || open(p, &kept))) {
            kept.push((who, at, b));
        }
    }
    kept.into_iter().map(|(who, at, _)| Onlooker { who, at, facing: Quat::from_rotation_y((view.middle.x - at.x).atan2(view.middle.z - at.z)) }).collect()
}

/// How far each person's model reaches to each side of its feet and how high its top is, by its model key, as it was drawn
/// standing on the field (`models::person_boxes`); in the field's metres.
pub(super) static DRAWN: std::sync::Mutex<std::collections::BTreeMap<String, (f32, f32)>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// `ring`, laid once for what it is asked of: it is asked at every picture, and each place against every shot.
/// `made` is asked only when the ring is laid: it is laid anew for another `cast` (the Pokemon of both parties), and not for a move
/// learned on the way, so nobody moves in the middle of a battle.
pub(super) fn ring_held(people: &[(i32, i32)], red: (i32, i32), toward: (i32, i32), view: &View, cast: &[u32], made: impl FnOnce() -> Vec<(Vec3, Vec3, f32)>) -> Vec<Onlooker> {
    type Asked = (Vec<(i32, i32)>, (i32, i32), (i32, i32), Vec<(Vec3, Vec3)>, Vec<Vec3>, Vec<u32>, Vec<(f32, f32)>);
    thread_local! {
        static LAID: std::cell::RefCell<Option<(Asked, Vec<Onlooker>)>> = const { std::cell::RefCell::new(None) };
    }
    let asked: Asked = (people.to_vec(), red, toward, view.shots.to_vec(), view.battlers.to_vec(), cast.to_vec(), view.body.to_vec());
    LAID.with_borrow_mut(|laid| match laid {
        Some((of, ring)) if *of == asked => ring.clone(),
        _ => laid.insert((asked, ring(people, red, toward, &View { made: &made(), ..*view }))).1.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BUG-5e1a7c0a: a move's own camera stood behind the foe with a HIKER of the map before the lens. Those who watch yield to it as to
    /// our own shots (D-1931).
    #[test]
    fn one_who_stands_by_yields_to_a_made_moves_camera_too() {
        let people = [(0, -3)];
        let at = ring(&people, (0, 0), (0, -1), &view())[0].at;
        // a camera 2.5 m short of him on the line to the middle, at head height, its own narrow lens
        let toward = (MIDDLE - at).normalize();
        let eye = at + toward * 2.5 + Vec3::Y * 1.2;
        let made = [(eye, at + Vec3::Y * 0.8, 34.5)];
        assert!(share(eye, made[0].1, 34.5, at, (0.35, 1.7)) > ONLOOKER_SHARE);
        let moved = ring(&people, (0, 0), (0, -1), &View { made: &made, ..view() });
        assert!(moved.iter().all(|o| share(eye, made[0].1, 34.5, o.at, (0.35, 1.7)) <= ONLOOKER_SHARE && o.at.distance(at) > 0.1), "{moved:?}");
    }

    /// BUG-5e1a7c0a: the camera's give-way turns a move's shot about the one it is placed by, and a turned view had an onlooker's
    /// back in it that the shot as it stands never sees.
    #[test]
    fn a_place_a_give_way_turn_of_a_move_s_shot_would_fill_is_not_used() {
        let people = [(0, -3)];
        let at = ring(&people, (0, 0), (0, -1), &view())[0].at;
        // the turned view: 3.8 m short of him at head height, so that his back takes 0.12 of it
        let toward = Vec3::new(MIDDLE.x - at.x, 0., MIDDLE.z - at.z).normalize();
        let turned = (at + toward * 3.8 + Vec3::Y * 1.2, at + Vec3::Y * 0.8, 34.5);
        let takes = |v: (Vec3, Vec3, f32), feet: Vec3| share(v.0, v.1, v.2, feet, (0.35, 1.7));
        assert!((0.10..0.14).contains(&takes(turned, at)), "{}", takes(turned, at));
        // the shot as the file has it: that view turned back 40 degrees, which does not see him
        let seen = crate::battle_sight::View { eye: turned.0, look: turned.1, lens: turned.2 };
        let file = crate::battle_sight::turned(&[seen], MIDDLE, -40.)[0];
        let shot = (file.eye, file.look, file.lens);
        assert!(takes(shot, at) <= ONLOOKER_SHARE);
        let made = crate::made_play::give_way(shot, MIDDLE, 1.);
        let moved = ring(&people, (0, 0), (0, -1), &View { made: &made, ..view() });
        assert!(!moved.is_empty() && moved.iter().all(|o| takes(turned, o.at) <= ONLOOKER_SHARE), "{moved:?}");
    }

    #[test]
    fn the_foe_s_own_figure_never_stands_among_the_onlookers() {
        let (blue, young) = ("tr0023_00_green", "tr0001_00_youngster");
        let people = vec![(1, blue, (10, 8)), (2, young, (10, 9)), (3, blue, (13, 9)), (4, young, (15, 9)), (5, "tr0072_00_lass", (8, 9))];
        let ids = |foe: &[u16], model: &str, alone: bool| not_the_foe(people.clone(), foe, Some(model), alone).iter().map(|p| p.0).collect::<Vec<_>>();
        // BLUE: a script's battle with nobody selected, and one begun by talking: no figure of him anywhere
        assert_eq!(ids(&[], blue, true), [2, 4, 5]);
        assert_eq!(ids(&[1], blue, true), [2, 4, 5]);
        // a YOUNGSTER, by talking or by his trainer id: the second YOUNGSTER 5 cells off watches
        assert_eq!(ids(&[2], young, false), [1, 3, 4, 5]);
        // a double battle's both, by their trainer id
        assert_eq!(ids(&[2, 5], young, false), [1, 3, 4]);
        assert_eq!(not_the_foe(people.clone(), &[], None, false).len(), 5, "a wild battle: everyone");
        assert!(one_of_a_kind("TRAINER_PIC_CHAMPION_RIVAL") && one_of_a_kind("TRAINER_PIC_LEADER_GIOVANNI") && !one_of_a_kind("TRAINER_PIC_YOUNGSTER"));
        // the champion: the figure the field draws of him is the model the stage draws his trainer picture with
        use firered_native_prototype::people_models::{model_key, pic_key};
        assert_eq!((model_key("OBJ_EVENT_GFX_BLUE"), pic_key("TRAINER_PIC_CHAMPION_RIVAL")), (Some(blue), Some(blue)));
    }

    const MIDDLE: Vec3 = Vec3::new(0., 0., -0.3);
    const BATTLERS: [Vec3; 4] = [Vec3::new(0., 0., 1.6), Vec3::new(0., 0., -3.8), Vec3::new(-0.3, 0., 3.9), Vec3::new(0.3, 0., -6.1)];

    fn view() -> View<'static> {
        View { middle: MIDDLE, eye: Vec3::new(0.9, 1.5, 5.6), aim: Vec3::new(-0.1, 0.45, -1.0), lens: 42., battlers: &BATTLERS, shots: &[], made: &[], body: &[(0.35, 1.7); 16] }
    }

    /// BUG-5e1a7c58 (D-2316): the ring measured every person by one box, and a HIKER twice as wide passed the test and filled twice the share.
    #[test]
    fn each_onlooker_is_measured_by_its_own_reach_and_top() {
        let people = [(0, -3)];
        let at = ring(&people, (0, 0), (0, -1), &view())[0].at;
        // a shot past a small foe at the bearing the person was given
        let toward = (MIDDLE - at).normalize();
        let made = [(at + toward * 3.6 + Vec3::Y * 1.2, at + Vec3::Y * 0.6, 34.5)];
        let placed = |pair: (f32, f32)| ring(&people, (0, 0), (0, -1), &View { made: &made, body: &[pair], ..view() })[0].at;
        let (narrow, wide) = (placed((0.35, 1.6)), placed((0.6, 1.8)));
        for (pair, at) in [((0.35, 1.6), narrow), ((0.6, 1.8), wide)] {
            assert!(share(made[0].0, made[0].1, made[0].2, at, pair) <= ONLOOKER_SHARE, "{pair:?} {at}");
        }
        assert!(share(made[0].0, made[0].1, made[0].2, narrow, (0.6, 1.8)) > ONLOOKER_SHARE && wide.distance(narrow) > 0.1, "{narrow} {wide}");
    }

    #[test]
    fn a_person_too_wide_for_any_place_is_left_out_and_the_others_keep_their_order() {
        let people = [(-2, -3), (0, -4), (2, -3)];
        let whole = ring(&people, (0, 0), (0, -1), &view());
        let bodies = [(0.35, 1.7), (40., 1.7), (0.35, 1.7)];
        let shot = [(Vec3::new(0., 1.5, 5.), Vec3::new(0., 0.5, -4.), 34.5)];
        let got = ring(&people, (0, 0), (0, -1), &View { made: &shot, body: &bodies, ..view() });
        assert!(got.iter().all(|o| o.who != 1), "{got:?}");
        let order: Vec<usize> = got.iter().map(|o| o.who).collect();
        assert_eq!(order, whole.iter().map(|o| o.who).filter(|w| order.contains(w)).collect::<Vec<_>>());
    }

    /// BUG-5e1a7b8f: in GIGA IMPACT's own shot an onlooker's legs filled the picture.
    #[test]
    fn a_place_a_move_s_shot_would_fill_is_not_used_and_one_clear_of_every_shot_is_kept() {
        let people = [(3, 0)];
        let plain = ring(&people, (0, 0), (0, -1), &view());
        let at = plain[0].at;
        // A shot with him close beside its line, and one that looks away from him.
        let near = [(at + Vec3::new(1., 1.2, 1.5), at + Vec3::new(-0.8, 1., -3.))];
        let away = [(at + Vec3::new(0., 1.2, -2.), at + Vec3::new(0., 1., -6.))];
        assert!(share(near[0].0, near[0].1, 42., at, (0.35, 1.7)) > ONLOOKER_SHARE);
        let moved = ring(&people, (0, 0), (0, -1), &View { shots: &near, ..view() });
        assert_eq!(moved.len(), 1, "he still stands by");
        assert!(moved.iter().all(|o| share(near[0].0, near[0].1, 42., o.at, (0.35, 1.7)) <= ONLOOKER_SHARE && o.at.distance(at) > 0.1), "{moved:?}");
        assert_eq!(ring(&people, (0, 0), (0, -1), &View { shots: &away, ..view() })[0].at, at);
        // The shots of a SNORLAX-sized foe and a PIKACHU-sized Pokemon, over the arena page's battles: nobody fills any of them.
        let shots = crate::battle_stage::shot_views(crate::battle_stage::Layout::SINGLE, [&[0.5], &[2.1]]);
        assert!(!shots.is_empty());
        // The camera eases from the home view to a cut and back: the quarters of each way are asked too, the cut last.
        let layout = crate::battle_stage::Layout::SINGLE;
        assert!(shots.len() % 4 == 0 && shots.chunks(4).all(|way| way[1].0.distance(layout.eye().lerp(way[3].0, 0.5)) < 1e-4 && way[1].1.distance(layout.aim().lerp(way[3].1, 0.5)) < 1e-4));
        for (toward, people) in BATTLES {
            for o in ring(people, (0, 0), toward, &View { shots: &shots, ..view() }) {
                assert!(shots.iter().all(|s| share(s.0, s.1, 42., o.at, (0.35, 1.7)) <= ONLOOKER_SHARE), "{:?}", o.at);
            }
        }
    }

    /// The ten battles of the arena page on the made maps: RED's way to the foe, and the people within reach as steps from him.
    const BATTLES: [((i32, i32), &[(i32, i32)]); 10] = [
        ((0, -1), &[]),
        ((1, 0), &[(3, 0), (-7, 2), (9, 7), (10, -8)]),
        ((-1, 0), &[(-4, -4), (-4, 4), (-1, 8), (-1, -8), (-9, -6), (-1, -14)]),
        ((-1, 0), &[(3, 8), (10, 0)]),
        ((0, -1), &[(-7, 2), (-10, -12)]),
        ((0, -1), &[(-1, -3), (-7, 0), (-11, 0), (-2, 15)]),
        ((0, -1), &[(1, 8), (2, 14), (5, 14)]),
        ((0, -1), &[(-1, 10), (12, -2), (8, 10), (15, 4)]),
        ((0, -1), &[(10, 10)]),
        ((0, 1), &[(2, -1), (-3, 0), (-1, 4), (1, 6)]),
    ];

    #[test]
    fn over_the_page_s_ten_battles_every_ring_is_seen_in_its_order_and_clear() {
        let view = view();
        let mut sizes = [0; 3];
        for (battle, (toward, people)) in BATTLES.iter().enumerate() {
            let got = ring(people, (0, 0), *toward, &view);
            sizes[got.len().min(2)] += 1;
            assert_eq!(got.len(), people.len().min(MOST), "battle {battle}: somebody was left out");
            for (n, o) in got.iter().enumerate() {
                let out = (o.at.x - MIDDLE.x).hypot(o.at.z - MIDDLE.z);
                assert!((out - INNER).abs() < 0.01 || (out - OUTER).abs() < 0.01, "battle {battle}: {out} m out");
                assert!(view.across(o.at).abs() <= 1., "battle {battle}: out of the first frame at {:?}", o.at);
                assert!(BATTLERS.iter().all(|b| o.at.distance(*b) >= FROM_BATTLERS), "battle {battle}: on a battler");
                assert!((o.facing * Vec3::Z).dot((MIDDLE - o.at).normalize()) > 0.99);
                for p in &got[n + 1..] {
                    assert!(o.at.distance(p.at) >= APART, "battle {battle}: two too near");
                    let was = |who: usize| bearing_of(people[who], *toward);
                    assert!(was(o.who) == was(p.who) || (was(o.who) < was(p.who)) == (view.across(o.at) < view.across(p.at)), "battle {battle}: the order across the picture broke");
                }
            }
        }
        assert_eq!(sizes, [1, 1, 8], "rings with nobody, one, two or more");
    }

    #[test]
    fn only_those_within_reach_take_part_the_nearest_first() {
        let people = [(10, 26), (10, 10), (10, 27), (11, 10)];
        assert_eq!(in_reach(&people, (10, 10)), [(3, 1.), (0, 16.)], "RED's own cell and the seventeenth are not in");
        assert_eq!(in_reach(&[(11, 10); 12], (10, 10)).len(), MOST);
    }

    #[test]
    fn a_bearing_is_told_from_the_line_to_the_foe_and_folded_side_by_side() {
        assert_eq!(bearing_of((0, -1), (0, -1)), 0., "straight ahead of him");
        assert!((bearing_of((8, 0), (0, -1)) - std::f32::consts::FRAC_PI_2).abs() < 0.001, "on his right");
        assert!((bearing_of((0, 8), (1, 0)) - std::f32::consts::FRAC_PI_2).abs() < 0.001, "whichever way he faced");
        assert_eq!(folded(std::f32::consts::PI, (-1., 0.8)), 0.8);
        assert_eq!(folded(-std::f32::consts::FRAC_PI_2, (-1., 0.8)), -0.5);
    }

    #[test]
    fn the_arc_is_what_the_first_frame_sees_behind_the_foe() {
        let view = view();
        let (left, right) = view.arc(7.);
        assert!(left < -0.7 && right > 0.5 && -left > right, "the view looks left of straight ahead: {left} {right}");
    }

    #[test]
    fn nobody_near_means_nobody() {
        assert!(ring(&[(30, 30)], (10, 10), (0, -1), &view()).is_empty());
        assert!(ring(&[], (10, 10), (0, -1), &view()).is_empty());
    }
}
