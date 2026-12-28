//! What a battle view must hold, whatever its design (the judge's verdict on the three films, BUG-5e1a7bb6): each asked of the
//! views the game gives today, on made-up sizes, a small own Pokemon before a big foe and the reverse.
use super::*;

/// (own, foe), metres.
const PAIRS: [[f32; 2]; 2] = [[0.3, 2.0], [2.0, 0.3]];

fn layout() -> Layout {
    Layout::SINGLE
}

fn body(b: usize, h: f32) -> Body {
    Body::new(layout().battler(b), h, None)
}

fn red() -> Body {
    Body::new(layout().person(0), red_height(), Some(PERSON_RADIUS))
}

/// Is all of it on the screen, above the text box?
fn whole(eye: Vec3, look: Vec3, b: Body) -> bool {
    let (Some((top, bottom)), Some((x0, x1))) = (screen_span(eye, look, b.feet, b.height), screen_across_reach(eye, look, b.feet, b.height, b.radius)) else {
        return false;
    };
    top >= 0. && bottom <= safe_bottom() && x0 >= 0. && x1 <= 1.
}

/// Does any of it show at all?
fn shows(eye: Vec3, look: Vec3, b: Body) -> bool {
    let (Some((top, bottom)), Some((x0, x1))) = (screen_span(eye, look, b.feet, b.height), screen_across_reach(eye, look, b.feet, b.height, b.radius)) else {
        return false;
    };
    bottom > 0. && top < safe_bottom() && x1 > 0. && x0 < 1.
}

/// The wide view, at every other degree of its arc.
fn wide_views(heights: [f32; 2]) -> Vec<(Vec3, Vec3)> {
    let subjects: Vec<(Vec3, f32)> = (0..2).map(|b| (layout().battler(b), heights[b])).collect();
    let table = arc_table(layout(), &subjects, &[red()], None);
    (0..=(table.far / 2.) as usize).map(|n| arc_view(&table, layout(), n as f32 * 2., 0., &subjects)).collect()
}

/// The waiting clips the game takes: a sweep of made-up cameras behind the player's side, those `fitted` lets play, as it plays them.
fn waiting_views(heights: [f32; 2]) -> Vec<(Vec3, Vec3)> {
    let mut clips = Vec::new();
    for from in [Vec3::new(0.9, 1.5, 5.6), Vec3::new(-2.5, 1.2, 4.5), Vec3::new(3.0, 2.0, 3.0)] {
        for yaw in -24..=24 {
            for pitch in -6..=6 {
                let way = Quat::from_rotation_y((yaw as f32 * 2.).to_radians()) * (Vec3::new(-0.1, 0.45, -1.0) - from).normalize();
                let way = (way + Vec3::Y * pitch as f32 * 0.04).normalize();
                let q = Transform::from_translation(from).looking_to(way, Vec3::Y).rotation;
                clips.push(battle_waiting::Clip {
                    name: "made-up".to_string(),
                    fps: 30.,
                    fov: battle_waiting::Lens::One(FOV_Y_DEGREES.to_radians()),
                    position: vec![from.to_array()],
                    rotation: vec![[q.x, q.y, q.z, q.w]],
                    ..default()
                });
            }
        }
    }
    let at = |p: Vec3| (p - STAGE).to_array();
    let mut all: Vec<battle_waiting::Battler> = (0..2)
        .map(|b| battle_waiting::Battler { at: at(layout().battler(b)), yaw: if b == 0 { std::f32::consts::PI } else { 0. }, height: heights[b], own: b == 0, trainer: false })
        .collect();
    all.push(battle_waiting::Battler { at: at(layout().person(0)), yaw: std::f32::consts::PI, height: red_height(), own: true, trainer: true });
    let (w, h) = window_size();
    let safe = battle_waiting::Safe { aspect: w / h, bottom: safe_bottom(), cards: card_columns_for(w, h).columns };
    let (played, ok) = battle_waiting::fitted(&clips, &all, safe, &[]);
    let views: Vec<(Vec3, Vec3)> = played.iter().zip(ok).filter(|(_, ok)| *ok).map(|(c, _)| {
        let p = battle_waiting::at(c, 0.);
        let eye = STAGE + Vec3::from(p.eye);
        (eye, eye + Vec3::from(p.forward) * 8.)
    }).collect();
    assert!(!views.is_empty(), "no made-up clip is played: the sweep tests nothing");
    views
}

/// The views a move's line may be seen from: each class's path eased from the wide view, and the big moves' cuts.
fn move_views(heights: [f32; 2]) -> Vec<(Vec3, Vec3)> {
    use battle_camera::Class;
    let wide = wide_views(heights);
    let mut views = Vec::new();
    for main in [wide[0], wide[wide.len() - 1]] {
        for user in 0..2 {
            let tgt = user ^ 1;
            let (hu, ht) = (heights[user], heights[tgt]);
            let side = close_view(layout().battler(user), layout().battler(tgt), hu);
            let others = [body(tgt, ht), red()];
            let mut to = vec![
                side,
                front_view(layout().battler(user), layout().battler(tgt), hu),
                front_view(layout().battler(tgt), layout().battler(user), ht),
            ];
            for class in [Class::Field, Class::SelfView, Class::Contact, Class::Stream, Class::Travel, Class::Target] {
                for lunge in [0., 1.5] {
                    let keys = path_keys(class, layout(), &heights, PathWho { user, target: tgt, lunge }, main, side, &others, None);
                    to.extend([0., 0.5, 1.].map(|w| (keys[0].0.lerp(keys[1].0, w), keys[0].1.lerp(keys[1].1, w))));
                }
            }
            for pose in to {
                views.extend((0..=10).map(|k| swung_v(main.0, main.1, pose.0, pose.1, k as f32 / 10., layout().aim())));
            }
        }
    }
    views
}

fn count(views: &[(Vec3, Vec3)], bad: impl Fn(Vec3, Vec3) -> bool) -> String {
    let n = views.iter().filter(|v| bad(v.0, v.1)).count();
    if n == 0 { String::new() } else { format!("{n} of {} views", views.len()) }
}

#[test]
fn must_hold_1_the_wild_one_is_whole_for_the_whole_appeared_line() {
    for heights in PAIRS {
        let foe = body(1, heights[1]);
        let mut views = wide_views(heights);
        views.extend(waiting_views(heights));
        // A legendary's arrival is Let's Go's own track, taken as it comes and moved back only for the head: one that looks past him.
        let from = Vec3::new(0.9, 1.5, 5.6);
        let q = Transform::from_translation(from).looking_to(Vec3::new(1., -0.1, -1.).normalize(), Vec3::Y).rotation;
        let track = battle_waiting::Clip { name: "legend".to_string(), fps: 30., fov: battle_waiting::Lens::One(FOV_Y_DEGREES.to_radians()), position: vec![from.to_array()], rotation: vec![[q.x, q.y, q.z, q.w]], ..default() };
        let p = battle_waiting::holds_head(battle_waiting::at(&track, 0.), (foe.feet - STAGE).to_array(), foe.height);
        let eye = STAGE + Vec3::from(p.eye);
        views.push((eye, eye + Vec3::from(p.forward) * 8.));
        assert_eq!(count(&views, |e, l| !whole(e, l, foe)), "", "the foe is not whole, sizes {heights:?}");
    }
}

#[test]
fn must_hold_2_the_owner_of_a_falling_bar_is_seen() {
    for heights in PAIRS {
        let views = wide_views(heights);
        for owner in 0..2 {
            let (mine, other) = (body(owner, heights[owner]), body(owner ^ 1, heights[owner ^ 1]));
            let hidden = |e: Vec3, l: Vec3| !whole(e, l, mine) || [0.15, 0.5, 0.95].iter().any(|k| other.blocks(e, mine.feet + Vec3::Y * mine.height * k));
            assert_eq!(count(&views, hidden), "", "battler {owner} is out of the picture or behind the other, sizes {heights:?}");
        }
    }
}

#[test]
fn must_hold_3_both_are_whole_at_the_menu_wait() {
    for heights in PAIRS {
        let mut views = wide_views(heights);
        views.extend(waiting_views(heights));
        assert_eq!(count(&views, |e, l| (0..2).any(|b| !whole(e, l, body(b, heights[b])))), "", "one is cut, sizes {heights:?}");
    }
}

#[test]
fn must_hold_4_no_moment_of_a_move_s_line_shows_neither() {
    for heights in PAIRS {
        let views = move_views(heights);
        assert_eq!(count(&views, |e, l| (0..2).all(|b| !shows(e, l, body(b, heights[b])))), "", "bare lawn, sizes {heights:?}");
    }
}

#[test]
fn must_hold_5_red_is_never_cut_at_the_neck_in_the_entry() {
    for heights in PAIRS {
        let mut views = wide_views(heights);
        views.extend(waiting_views(heights));
        let headless = |e: Vec3, l: Vec3| {
            let r = red();
            shows(e, l, r) && !screen_span(e, l, r.feet, r.height).is_some_and(|(top, _)| top >= 0.)
        };
        assert_eq!(count(&views, headless), "", "RED without his head, sizes {heights:?}");
    }
}

#[test]
fn must_hold_6_the_eye_is_in_no_body() {
    for heights in PAIRS {
        let drawn: Vec<Drawn> = (0..2).map(|b| (body(b, heights[b]))).chain([red()]).map(|b| Drawn { feet: b.feet, reach: b.radius, top: b.height, stands_by: false }).collect();
        let mons: Vec<(Vec3, f32)> = (0..2).map(|b| (layout().battler(b), heights[b])).collect();
        let mut views = move_views(heights);
        // (and a view asked for from inside each body, looking at the other)
        views.extend(drawn.iter().map(|d| (d.feet + Vec3::Y * d.top * 0.5, layout().aim())));
        let inside = |e: Vec3, l: Vec3| {
            let (e, _) = kept_of(e, l, &drawn, &mons, None);
            drawn.iter().any(|d| d.holds(e))
        };
        assert_eq!(count(&views, inside), "", "the eye stands in a body, sizes {heights:?}");
    }
}
