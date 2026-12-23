//! Let's Go's waiting cameras: the clips the battle plays between moves.

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub struct Clip {
    pub name: String,
    pub fps: f32,
    pub avoid: Vec<String>,
    pub fov: Lens,
    pub position: Vec<[f32; 3]>,
    pub rotation: Vec<[f32; 4]>,
}

/// One lens (radians) for the clip, or one a frame.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(untagged)]
pub enum Lens {
    One(f32),
    Each(Vec<f32>),
}

impl Default for Lens {
    fn default() -> Self {
        Lens::One(0.)
    }
}

/// Where the camera stands, which way it looks (a unit vector) and its lens (radians), in metres from the arena's middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub eye: [f32; 3],
    pub forward: [f32; 3],
    pub fov: f32,
}

/// The clips of `battle/waiting.json` that can be played, by name; none for a text that is not the table.
pub fn parse(text: &str) -> Vec<Clip> {
    #[derive(serde::Deserialize)]
    struct Table {
        clips: Vec<Clip>,
    }
    let mut clips = serde_json::from_str::<Table>(text).map(|t| t.clips).unwrap_or_default();
    clips.retain(|c| c.fps > 0. && !c.position.is_empty() && c.position.len() == c.rotation.len() && !matches!(&c.fov, Lens::Each(f) if f.is_empty()));
    clips.sort_by(|a, b| a.name.cmp(&b.name));
    clips
}

/// The clip that starts a battle.
const FIRST: &str = "w_f_default";

/// The clip after `now`, of those that may be played (`ok`): the next in turn, by name, that `now` lets follow it; else the next that
/// may be played at all (itself, when it is the only one).
fn after(clips: &[Clip], ok: &[bool], now: usize) -> usize {
    let n = clips.len();
    let turn = || (1..=n).map(|k| (now + k) % n).filter(|&i| ok.get(i) == Some(&true));
    turn().find(|&i| i != now && !clips[now].avoid.contains(&clips[i].name)).or_else(|| turn().next()).unwrap_or(now)
}

/// `v` turned by the quaternion `q` (x, y, z, w).
fn turned(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let u = [q[0], q[1], q[2]];
    let t = cross(u, v).map(|x| 2. * x);
    let w = cross(u, t);
    std::array::from_fn(|i| v[i] + q[3] * t[i] + w[i])
}

/// The lens the battle is seen through: the waiting clip's own, giving way to the game's by how far the camera has gone to another view
/// (`away`, 0 to 1).
pub fn lens(clip: Option<f32>, own: f32, away: f32) -> f32 {
    let away = away.clamp(0., 1.);
    clip.map_or(own, |f| f * (1. - away) + own * away)
}

/// What of the picture the battlers must stay in: its shape (width over height), the top of the text box and the two columns of cards
/// (left edge, right edge, bottom edge), all as shares of the picture.
#[derive(Clone, Copy, Debug)]
pub struct Safe {
    pub aspect: f32,
    pub bottom: f32,
    pub cards: [(f32, f32, f32); 2],
}

/// Whether `clip`, from its first frame to its last, keeps every battler (its feet's place, from the arena's middle, and its height) in the
/// picture, above the text box and out from under the cards.
pub fn keeps(clip: &Clip, battlers: &[([f32; 3], f32)], safe: Safe) -> bool {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    (0..clip.position.len()).all(|i| {
        let (eye, q) = (clip.position[i], clip.rotation[i]);
        let fov = match &clip.fov {
            Lens::One(f) => *f,
            Lens::Each(f) => f[i.min(f.len() - 1)],
        };
        let (ahead, right, up) = (turned(q, [0., 0., -1.]), turned(q, [1., 0., 0.]), turned(q, [0., 1., 0.]));
        let half = (fov / 2.).tan();
        let seen = |p: [f32; 3]| {
            let rel = std::array::from_fn(|a| p[a] - eye[a]);
            let z = dot(rel, ahead);
            (z > 0.3).then(|| (0.5 + dot(rel, right) / z / half / safe.aspect / 2., 0.5 - dot(rel, up) / z / half / 2.))
        };
        // The middle of its body is what must be clear (a near Pokemon's feet may run under the text box's edge, as in Let's Go);
        // its head stays in the picture.
        battlers.iter().all(|&(feet, height)| {
            let (Some(middle), Some(head)) = (seen([feet[0], feet[1] + height / 2., feet[2]]), seen([feet[0], feet[1] + height, feet[2]])) else { return false };
            (0. ..=1.).contains(&middle.0) && middle.1 <= safe.bottom && head.1 >= 0. && !safe.cards.iter().any(|&(l, r, b)| (l..=r).contains(&middle.0) && middle.1 < b)
        })
    })
}

/// Which clip plays and how far it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Waiting {
    pub now: Option<usize>,
    pub t: f32,
}

impl Waiting {
    /// `dt` seconds on, where the camera is, of the clips that may be played (`ok`, by `keeps`); None without a table or with none that may.
    pub fn pose(&mut self, clips: &[Clip], ok: &[bool], dt: f32) -> Option<Pose> {
        let may = |i: usize| i < clips.len() && ok.get(i) == Some(&true);
        let first = || clips.iter().position(|c| c.name == FIRST).filter(|&i| may(i)).or_else(|| (0..clips.len()).find(|&i| may(i)));
        let mut now = match self.now {
            Some(i) if may(i) => i,
            _ => {
                self.t = 0.;
                first()?
            }
        };
        self.now = Some(now);
        self.t += dt.max(0.);
        let long = |c: &Clip| c.position.len() as f32 / c.fps;
        // (One clip a call at the most: a long pause is not played through.)
        if self.t >= long(&clips[now]) {
            self.t = (self.t - long(&clips[now])).min(dt.max(0.)).min(0.1);
            now = after(clips, ok, now);
            self.now = Some(now);
        }
        let clip = &clips[now];
        let at = self.t * clip.fps;
        let (i, k) = (at.floor() as usize, at.fract());
        let last = clip.position.len() - 1;
        let (i, j) = (i.min(last), (i + 1).min(last));
        let mix = |a: f32, b: f32| a + (b - a) * k;
        let fov = match &clip.fov {
            Lens::One(f) => *f,
            Lens::Each(f) => mix(f[i.min(f.len() - 1)], f[j.min(f.len() - 1)]),
        };
        Some(Pose { eye: std::array::from_fn(|a| mix(clip.position[i][a], clip.position[j][a])), forward: turned(clip.rotation[i], [0., 0., -1.]), fov })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made_up() -> Vec<Clip> {
        let clip = |name: &str, avoid: &[&str], x: f32| {
            format!(
                r#"{{"name":"{name}","fps":2,"avoid":{avoid:?},"fov":[0.4,0.6],"position":[[{x},1,9],[{},1,9]],"rotation":[[0,0,0,1],[0,0,0,1]]}}"#,
                x + 2.
            )
        };
        let clips = [clip("w_f_default", &["w_f_default", "w_f_101"], 0.), clip("w_f_101", &["w_f_101"], 10.), clip("w_f_102", &["w_f_102"], 20.)];
        parse(&format!(r#"{{"format":1,"clips":[{}]}}"#, clips.join(",")))
    }

    #[test]
    fn the_default_clip_comes_first_and_slides_while_its_lens_opens() {
        let clips = made_up();
        let mut w = Waiting::default();
        let start = w.pose(&clips, &[true; 3], 0.).unwrap();
        assert_eq!(start, Pose { eye: [0., 1., 9.], forward: [0., 0., -1.], fov: 0.4 });
        let half = w.pose(&clips, &[true; 3], 0.25).unwrap();
        assert!((half.eye[0] - 1.).abs() < 1e-5 && (half.fov - 0.5).abs() < 1e-5, "{half:?}");
    }

    #[test]
    fn a_clip_is_followed_by_the_next_that_may_follow_it() {
        let clips = made_up();
        let mut w = Waiting::default();
        // Two frames at two a second: a second a clip. 101 may not follow the default, so 102 does.
        assert_eq!(w.pose(&clips, &[true; 3], 0.).unwrap().eye[0], 0.);
        assert_eq!(w.pose(&clips, &[true; 3], 1.).unwrap().eye[0], 20.);
        // Then in turn, by name: after 102 the default, after it 102 again.
        assert_eq!(w.pose(&clips, &[true; 3], 1.).unwrap().eye[0], 0.);
    }

    #[test]
    fn the_clips_lens_gives_way_to_the_games_own_as_the_view_leaves_it() {
        assert_eq!(lens(None, 0.7, 0.), 0.7);
        assert_eq!([lens(Some(0.3), 0.7, 0.), lens(Some(0.3), 0.7, 0.5), lens(Some(0.3), 0.7, 1.), lens(Some(0.3), 0.7, 2.)], [0.3, 0.5, 0.7, 0.7]);
    }

    #[test]
    fn a_clip_is_played_only_if_it_keeps_every_battler_in_view_for_its_whole_slide() {
        let safe = Safe { aspect: 16. / 9., bottom: 0.74, cards: [(0., 0.3, 0.2), (0.7, 1., 0.2)] };
        // The camera stands at (0, 1, 9) looking straight ahead, a lens of 0.6 radians: at the middle plane the picture is 5.6 m high.
        let still = |x: f32, y: f32| Clip { name: "w".into(), fps: 1., avoid: vec![], fov: Lens::One(0.6), position: vec![[0., y, 9.], [x, y, 9.]], rotation: vec![[0., 0., 0., 1.]; 2] };
        let both = [([0., 0., 1.6], 0.9), ([0., 0., -2.2], 0.9)];
        assert!(keeps(&still(0., 1.), &both, safe));
        assert!(!keeps(&still(20., 1.), &both, safe), "it slides off them");
        assert!(!keeps(&still(0., 3.), &both, safe), "the camera so high that the near one is behind the text box");
        assert!(!keeps(&still(0., 1.), &[([-3.5, 1.5, 0.], 0.9)], safe), "one under the left column of cards");
        assert!(!keeps(&still(0., 1.), &[([0., 0., 20.], 0.9)], safe), "one behind the camera");
    }

    #[test]
    fn only_the_clips_that_keep_them_are_played_and_none_leaves_the_games_own_view() {
        let clips = made_up();
        // By name: 101, 102, the default. Without the default the battle starts on the first that may be played.
        let mut w = Waiting::default();
        assert_eq!(w.pose(&clips, &[false, true, false], 0.).unwrap().eye[0], 20.);
        assert_eq!(w.pose(&clips, &[false, true, false], 1.).unwrap().eye[0], 20., "the only one is played again");
        // Two that may not follow each other still take turns when there is no third.
        let mut w = Waiting::default();
        assert_eq!(w.pose(&clips, &[true, false, true], 0.).unwrap().eye[0], 0.);
        assert_eq!(w.pose(&clips, &[true, false, true], 1.).unwrap().eye[0], 10.);
        assert_eq!(Waiting::default().pose(&clips, &[false; 3], 0.), None);
    }

    #[test]
    fn no_table_no_clip() {
        assert_eq!(Waiting::default().pose(&parse(""), &[], 0.), None);
        assert_eq!(Waiting::default().pose(&parse(r#"{"clips":[{"name":"w_f_1","fps":0,"avoid":[],"fov":0.4,"position":[],"rotation":[]}]}"#), &[], 0.), None);
    }
}
