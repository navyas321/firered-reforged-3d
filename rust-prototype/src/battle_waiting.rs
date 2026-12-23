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

pub fn parse(_text: &str) -> Vec<Clip> {
    Vec::new()
}

/// Which clip plays and how far it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Waiting {
    pub now: Option<usize>,
    pub t: f32,
}

impl Waiting {
    pub fn pose(&mut self, _clips: &[Clip], _dt: f32) -> Option<Pose> {
        None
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
        let start = w.pose(&clips, 0.).unwrap();
        assert_eq!(start, Pose { eye: [0., 1., 9.], forward: [0., 0., -1.], fov: 0.4 });
        let half = w.pose(&clips, 0.25).unwrap();
        assert!((half.eye[0] - 1.).abs() < 1e-5 && (half.fov - 0.5).abs() < 1e-5, "{half:?}");
    }

    #[test]
    fn a_clip_is_followed_by_the_next_that_may_follow_it() {
        let clips = made_up();
        let mut w = Waiting::default();
        // Two frames at two a second: a second a clip. 101 may not follow the default, so 102 does.
        assert_eq!(w.pose(&clips, 0.).unwrap().eye[0], 0.);
        assert_eq!(w.pose(&clips, 1.).unwrap().eye[0], 20.);
        // Then in turn, by name: after 102 the default, after it 102 again.
        assert_eq!(w.pose(&clips, 1.).unwrap().eye[0], 0.);
    }

    #[test]
    fn no_table_no_clip() {
        assert_eq!(Waiting::default().pose(&parse(""), 0.), None);
        assert_eq!(Waiting::default().pose(&parse(r#"{"clips":[{"name":"w_f_1","fps":0,"avoid":[],"fov":0.4,"position":[],"rotation":[]}]}"#), 0.), None);
    }
}
