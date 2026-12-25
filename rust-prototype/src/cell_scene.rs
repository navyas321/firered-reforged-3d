//! BILL's cell separator as Let's Go plays it (bin/demo ev0330_masaki), as pure rules over `letsgo_effects/cell/cell.json`
//! (tools/letsgo/import_letsgo_trade.py `cell_manifest`): the camera at a frame, the effects standing then, the motions begun
//! and the sound cues passed. FireRed's lines and flags are not here: the field keeps them. CLEFAIRY stands where Let's Go
//! has its NIDORINO; only the motion is taken.
use serde::Deserialize;

/// A lens number: one for the whole clip, or one a frame.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum PerFrame {
    One(f32),
    Each(Vec<f32>),
}

impl PerFrame {
    pub fn at(&self, frame: usize) -> f32 {
        match self {
            PerFrame::One(v) => *v,
            PerFrame::Each(all) => all.get(frame).or(all.last()).copied().unwrap_or(0.),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Camera {
    pub position: Vec<[f32; 3]>,
    pub rotation: Vec<[f32; 4]>,
    pub fov: PerFrame,
    pub near: PerFrame,
    pub far: PerFrame,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Effect {
    pub name: String,
    pub start: u32,
    pub end: u32,
    pub at: [f32; 3],
    pub scale: [f32; 3],
    /// The frames it has already run when it starts (the slide's and the fade's smoke).
    #[serde(default)]
    pub ahead: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Clip {
    pub name: String,
    pub start: u32,
    pub track: u32,
}

/// What the stage's motion carries off (the made room's cup, lamp, shelf and sofa set, the added wall parts): the nodes and, from
/// each key's frame on, how far off their places they stand, metres.
#[derive(Clone, Debug, Deserialize)]
pub struct Moved {
    pub nodes: Vec<String>,
    pub keys: Vec<[f32; 4]>,
}

/// Let's Go's own turns of the face shot, from the frame `first` on, kept beside the ones turned onto RED.
#[derive(Clone, Debug, Deserialize)]
pub struct OwnCamera {
    pub first: u32,
    pub rotation: Vec<[f32; 4]>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Cell {
    pub frames: u32,
    pub camera: Camera,
    pub effects: Vec<Effect>,
    pub clips: Vec<Clip>,
    pub cues: Vec<(u32, String)>,
    /// Each cue's waves as Setup made them from Let's Go's banks, paths under the scene's folder.
    #[serde(default)]
    pub waves: std::collections::HashMap<String, Vec<String>>,
    /// A motion whose model is walked about by a path read from Let's Go's (FireRed's CLEFAIRY where NIDORINO is moved): a
    /// place in the room, the way faced and whether it goes along, one a frame from the motion's start.
    #[serde(default)]
    pub paths: std::collections::HashMap<String, Vec<[f32; 5]>>,
    /// Each effect's particle file as the moves' maker reads one: its emitters.
    #[serde(default)]
    pub files: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    pub moved: Vec<Moved>,
    #[serde(default)]
    pub camera_own: Option<OwnCamera>,
    /// Let's Go, Eevee's camera for the whole scene.
    #[serde(default)]
    pub camera_eevee: Option<Camera>,
    /// Who walks behind RED: it is drawn in the scene and heard, and the scene is that game's.
    #[serde(skip)]
    pub partner: Partner,
    /// What the made room's own zero lies off Let's Go's, x and z: its zone's `origin` turned round (`world_zone::origin`).
    #[serde(skip)]
    pub room: [f32; 2],
}

/// The partner of one of the two Let's Go games, when it walks behind RED.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Partner {
    #[default]
    None,
    Pikachu,
    Eevee,
}

/// The camera at one moment: its place in the game, its turn, its lens (radians) and how near and far it sees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub pos: [f32; 3],
    pub turn: [f32; 4],
    pub fov: f32,
    pub near: f32,
    pub far: f32,
}

/// A camera that goes farther than this between two frames has cut to another shot (within a shot it goes 3 cm at most).
const CUT: f32 = 1.5;

impl Cell {
    pub fn parse(text: &str) -> Result<Cell, String> {
        let cell: Cell = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let c = &cell.camera;
        if c.position.is_empty() || c.position.len() != c.rotation.len() {
            return Err("the camera has no whole track".into());
        }
        Ok(cell)
    }

    /// Where a point of Let's Go's room stands in the game: in the made room, which lies `room` off Let's Go's own.
    pub fn stand(&self, at: [f32; 3]) -> [f32; 3] {
        crate::world_zone::placed([at[0] + self.room[0], at[1], at[2] + self.room[1]])
    }

    /// How far off its place each moved thing stands at `frame`.
    pub fn moved_at(&self, frame: u32) -> impl Iterator<Item = (&[String], [f32; 3])> {
        self.moved.iter().map(move |m| {
            let key = m.keys.iter().rev().find(|k| k[0] <= frame as f32);
            (m.nodes.as_slice(), key.map_or([0.; 3], |k| [k[1], k[2], k[3]]))
        })
    }

    /// The camera at `frame`, the frames between two kept between; the room's metres laid where the game stands them.
    pub fn shot(&self, frame: f32) -> Shot {
        let c = self.camera_eevee.as_ref().filter(|_| self.partner == Partner::Eevee).unwrap_or(&self.camera);
        let last = c.position.len() - 1;
        let f = frame.clamp(0., last as f32);
        let (i, mut k) = (f as usize, f.fract());
        let j = (i + 1).min(last);
        // A cut is between two frames: nothing is read between two shots (the lens stood out in the room for one frame).
        if (0..3).map(|n| (c.position[j][n] - c.position[i][n]).powi(2)).sum::<f32>() > CUT * CUT {
            k = 0.;
        }
        let pos = std::array::from_fn(|a| c.position[i][a] + (c.position[j][a] - c.position[i][a]) * k);
        // With PIKACHU in the picture the face shot is Let's Go's own.
        let turn = |f: usize| {
            let own = self.camera_own.as_ref().filter(|_| self.partner == Partner::Pikachu);
            own.and_then(|o| f.checked_sub(o.first as usize).and_then(|n| o.rotation.get(n))).copied().unwrap_or(c.rotation[f])
        };
        let (a, b) = (turn(i), turn(j));
        let way = if a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() < 0. { -1. } else { 1. };
        let mixed: [f32; 4] = std::array::from_fn(|n| a[n] + (b[n] * way - a[n]) * k);
        let long = mixed.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        Shot { pos: self.stand(pos), turn: mixed.map(|v| v / long), fov: c.fov.at(i), near: c.near.at(i), far: c.far.at(i) }
    }

    /// The scene's particle files as a made move, so the moves' own drawer draws them (`Made::sprites`): each effect a
    /// particle step over its frames, placed where the sequence puts it, from a Pokemon point that is the room's corner
    /// (`anchor`).
    pub fn particles(&self) -> Result<crate::made_move::Made, String> {
        let mut steps = Vec::new();
        for (handle, e) in self.effects.iter().enumerate().filter(|(_, e)| self.files.contains_key(&e.name)) {
            let cm = e.at.map(|v| v * 100.);
            // It starts as far into its life as its record says, and is seen from its own start on.
            let born = e.start.saturating_sub(e.ahead);
            // An effect's end stops its emitters; the cards in the air live out their own lives (the smoke BILL walks out of).
            steps.push(serde_json::json!({"at": born, "from": e.start, "to": self.frames, "do": "particle", "handle": handle, "file": e.name}));
            steps.push(serde_json::json!({"at": e.end.max(e.start + 1), "to": e.end.max(e.start + 1), "do": "particle_stop", "handle": handle}));
            steps.push(serde_json::json!({"at": born, "to": born, "do": "particle_place", "handle": handle, "who": 0, "node": 0, "pos": cm}));
            steps.push(serde_json::json!({"at": born, "to": born, "do": "particle_scale", "handle": handle, "scale": e.scale}));
        }
        let made = serde_json::json!({"format": 1, "move": {"rate": 60, "end": self.frames, "steps": steps}, "files": self.files});
        crate::made_move::Made::parse(&made.to_string())
    }

    /// Where the room stands, as the drawer asks a Pokemon for its point.
    pub fn anchor(&self) -> impl Fn(usize, u32) -> crate::made_move::Anchor + use<> {
        let pos = self.stand([0.; 3]);
        move |_who, _node| crate::made_move::Anchor { pos, yaw: 0. }
    }

    /// The effects standing at `frame`, with their places in the game.
    pub fn effects_at(&self, frame: u32) -> impl Iterator<Item = (&Effect, [f32; 3])> {
        self.effects.iter().filter(move |e| e.start <= frame && frame < e.end).map(move |e| (e, self.stand(e.at)))
    }

    /// The motions each track was last asked for at `frame` (the ones asked for together all play: one track carries four).
    pub fn clips_at(&self, frame: u32) -> Vec<&Clip> {
        let mut out: Vec<&Clip> = Vec::new();
        for clip in self.clips.iter().filter(|c| c.start <= frame) {
            out.retain(|c| c.track != clip.track || c.start == clip.start);
            out.push(clip);
        }
        out
    }

    /// Where the path of the motion `clip` has its model `frame` frames after its start: the place in the game, the way faced
    /// (radians about the upright) and whether it walks. None past the path's end, or for a motion with no path.
    pub fn stands(&self, clip: &str, frame: u32) -> Option<([f32; 3], f32, bool)> {
        let [x, y, z, yaw, walking] = *self.paths.get(clip)?.get(frame as usize)?;
        Some((self.stand([x, y, z]), yaw, walking > 0.5))
    }

    /// The waves of the cues passed going from frame `from` (None: the scene's start, frame 0's cues with it) to frame `to`.
    pub fn waves_in(&self, from: Option<u32>, to: u32) -> impl Iterator<Item = &str> {
        // The two partners' own cries: each only when it is in the picture.
        self.cues.iter().filter(move |(at, _)| from.is_none_or(|f| *at > f) && *at <= to)
            .filter(move |(_, name)| (self.partner == Partner::Eevee || !name.contains("_evee_")) && (self.partner == Partner::Pikachu || !name.contains("_pk_")))
            .flat_map(|(_, name)| self.waves.get(name).into_iter().flatten().map(String::as_str))
    }

    /// The cues passed going from frame `from` to frame `to` (the one at `to` counted, the one at `from` not).
    pub fn cues_in(&self, from: u32, to: u32) -> impl Iterator<Item = &str> {
        self.cues.iter().filter(move |(at, _)| *at > from && *at <= to).map(|(_, name)| name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell() -> Cell {
        Cell::parse(
            r#"{"frames":1353,"camera":{"position":[[4.5,0.6,4.9],[5.5,0.6,4.9]],"rotation":[[0,0,0,1],[0,0,0,-1]],"fov":0.5,"near":[0.1,0.2],"far":100.0},
              "effects":[{"name":"ev0330_PClight.ptcl","start":0,"end":135,"at":[2.95,1.065,5.3],"scale":[2,2,2]},
                         {"name":"ev0330_blur.ptcl","start":714,"end":834,"at":[0,-0.2,2],"scale":[1,1,1]}],
              "clips":[{"name":"a.gfbanmcfg","start":0,"track":5},{"name":"b.gfbanmcfg","start":834,"track":5}],
              "cues":[[85,"Play_01"],[98,"Play_02"]]}"#,
        )
        .expect("reads")
    }

    /// A cut is between two frames: read half way between them, the lens stood out in the room for one frame.
    #[test]
    fn no_frame_is_drawn_between_two_shots() {
        let c = Cell::parse(r#"{"frames":4,"camera":{"position":[[1,1,1],[1.02,1,1],[7,1,9],[7,1,9]],"rotation":[[0,0,0,1],[0,0,0,1],[0,1,0,0],[0,1,0,0]],"fov":[0.5,0.5,0.7,0.7],"near":1,"far":9},"effects":[],"clips":[],"cues":[]}"#).expect("reads");
        // Within a shot: between the two frames.
        assert!((c.shot(0.5).pos[0] - c.stand([1.01, 1., 1.])[0]).abs() < 1e-5);
        // Across the cut: the shot's last frame, whole, until the next frame.
        let cut = c.shot(1.6);
        assert_eq!((cut.pos, cut.turn, cut.fov), (c.stand([1.02, 1., 1.]), [0., 0., 0., 1.], 0.5));
        assert_eq!(c.shot(2.).pos, c.stand([7., 1., 9.]));
    }

    #[test]
    fn the_camera_lies_between_its_frames_where_the_room_stands() {
        let shot = cell().shot(0.5);
        assert_eq!(shot.pos, crate::world_zone::placed([5.0, 0.6, 4.9]));
        assert_eq!((shot.turn, shot.fov, shot.near), ([0., 0., 0., 1.], 0.5, 0.1));
    }

    /// The made cottage's zone has `origin` [-1, -1]: its room lies a metre further in x and z than Let's Go's own, and the whole scene played
    /// that metre off it (BILL's scene: RED inside a machine, the smoke inside the machines).
    #[test]
    fn the_scene_stands_in_the_made_room_not_a_metre_off_it() {
        let mut c = cell();
        c.room = [1., 1.];
        c.paths.insert("b.gfbanmcfg".into(), vec![[8.0, 0.36, 4.3, -0.3, 0.0]]);
        assert_eq!(c.shot(0.).pos, crate::world_zone::placed([5.5, 0.6, 5.9]));
        assert_eq!(c.effects_at(0).next().map(|(_, at)| at), Some(crate::world_zone::placed([3.95, 1.065, 6.3])));
        assert_eq!(c.stands("b.gfbanmcfg", 0).map(|s| s.0), Some(crate::world_zone::placed([9.0, 0.36, 5.3])));
    }

    #[test]
    fn an_effect_stands_from_its_start_to_before_its_end_at_its_place() {
        let c = cell();
        assert_eq!(c.effects_at(134).map(|(e, _)| e.name.as_str()).collect::<Vec<_>>(), ["ev0330_PClight.ptcl"]);
        assert_eq!(c.effects_at(135).count(), 0);
        assert_eq!(c.effects_at(0).next().map(|(_, at)| at), Some(crate::world_zone::placed([2.95, 1.065, 5.3])));
    }

    #[test]
    fn motions_asked_for_together_on_one_track_all_play() {
        let mut c = cell();
        let start = c.clips[0].start;
        c.clips.insert(1, Clip { name: "with_a.gfbanmcfg".into(), start, track: c.clips[0].track });
        assert_eq!(c.clips_at(start).iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["a.gfbanmcfg", "with_a.gfbanmcfg"]);
    }

    #[test]
    fn a_cues_waves_sound_once_from_the_first_frame_on() {
        let mut c = cell();
        c.waves.insert("Play_01".into(), vec!["made/sounds/lg-7.wav".into()]);
        c.cues.insert(0, (0, "Play_01".into()));
        assert_eq!(c.waves_in(None, 0).collect::<Vec<_>>(), ["made/sounds/lg-7.wav"]);
        assert_eq!(c.waves_in(Some(0), 84).count(), 0);
        assert_eq!(c.waves_in(Some(84), 85).count(), 1);
    }

    #[test]
    fn a_path_places_its_model_from_its_start_until_it_ends() {
        let mut c = cell();
        c.paths.insert("b.gfbanmcfg".into(), vec![[8.0, 0.36, 4.3, -0.3, 0.0], [8.0, 0.0, 4.9, -0.3, 1.0]]);
        assert_eq!(c.stands("b.gfbanmcfg", 0), Some((crate::world_zone::placed([8.0, 0.36, 4.3]), -0.3, false)));
        assert_eq!(c.stands("b.gfbanmcfg", 1).map(|s| s.2), Some(true));
        assert_eq!(c.stands("b.gfbanmcfg", 2), None);
        assert_eq!(c.stands("a.gfbanmcfg", 0), None);
    }

    #[test]
    fn a_track_plays_the_motion_last_asked_for_and_a_cue_sounds_once() {
        let c = cell();
        assert_eq!(c.clips_at(833)[0].name, "a.gfbanmcfg");
        assert_eq!(c.clips_at(834)[0].name, "b.gfbanmcfg");
        assert_eq!(c.cues_in(84, 85).collect::<Vec<_>>(), ["Play_01"]);
        assert_eq!(c.cues_in(85, 97).count(), 0);
    }

    #[test]
    fn an_effects_particles_are_drawn_at_its_place_in_the_room() {
        let mut c = cell();
        c.files = serde_json::from_str(r#"{"ev0330_PClight.ptcl":[{"delay":0,"duration":10,"count":1,"every":5,"life":20,"size":[10,10,10],"colour":[[0,1,1,1]]}]}"#).expect("files");
        let made = c.particles().expect("a made move");
        let drawn = made.sprites(2., c.anchor());
        let at = crate::world_zone::placed([2.95, 1.065, 5.3]);
        assert!(!drawn.is_empty() && drawn.iter().all(|s| (0..3).all(|a| (s.pos[a] - at[a]).abs() < 0.05)), "{:?}", drawn.first().map(|s| s.pos));
        assert!(made.sprites(400., c.anchor()).is_empty());
    }

    #[test]
    fn what_the_stage_carries_off_is_off_for_its_frames_only() {
        let mut c = cell();
        c.moved = serde_json::from_str(r#"[{"nodes":["cup01_01"],"keys":[[0,8,0,0],[136,0,0,0]]},{"nodes":["sofa_set_book"],"keys":[[0,0,0,0],[538,0,0,5.28],[600,0,0,0]]}]"#).expect("moved");
        let at = |f: u32| c.moved_at(f).map(|(n, by)| (n[0].clone(), by)).collect::<Vec<_>>();
        assert_eq!(at(60), [("cup01_01".to_string(), [8., 0., 0.]), ("sofa_set_book".to_string(), [0., 0., 0.])]);
        assert_eq!(at(136)[0].1, [0., 0., 0.]);
        assert_eq!(at(570)[1].1, [0., 0., 5.28]);
        assert_eq!(at(600)[1].1, [0., 0., 0.]);
    }

    /// Let's Go's smoke cards live 600 frames into BILL's shot; the effect that made them ends at 1054.
    #[test]
    fn smoke_in_the_air_outlives_its_effect() {
        let mut c = cell();
        c.effects[0].start = 834;
        c.effects[0].end = 1054;
        c.files = serde_json::from_str(r#"{"ev0330_PClight.ptcl":[{"delay":0,"duration":10,"count":1,"every":5,"life":600,"size":[10,10,10],"colour":[[0,1,1,1]]}]}"#).expect("files");
        c.frames = 1400;
        let made = c.particles().expect("a made move");
        assert!(!made.sprites(1060., c.anchor()).is_empty(), "the cards born before the end are still there");
        assert!(made.sprites(1500., c.anchor()).is_empty());
    }

    /// The slide's smoke has already run 280 frames when the sequence starts it: started new, every card of it lay behind RED.
    #[test]
    fn an_effect_starts_as_far_into_its_life_as_its_record_says() {
        let mut c = cell();
        c.effects[0].start = 834;
        c.effects[0].end = 1054;
        c.files = serde_json::from_str(r#"{"ev0330_PClight.ptcl":[{"delay":0,"duration":400,"count":1,"every":100,"life":600,"size":[10,10,10],"colour":[[0,1,1,1]]}]}"#).expect("files");
        c.frames = 1400;
        let cards = |c: &Cell, frame: f32| c.particles().expect("a made move").sprites(frame, c.anchor()).len();
        assert_eq!(cards(&c, 834.), 1);
        c.effects[0].ahead = 280;
        // Born at 554, 654 and 754, and none seen before the effect's own start.
        assert_eq!((cards(&c, 833.), cards(&c, 834.)), (0, 3));
    }

    #[test]
    fn each_partners_cries_are_heard_only_with_it_beside_red() {
        let mut c = cell();
        for (name, wave) in [("Play_vo_bl_pk_demo_007", "pika"), ("Play_vo_bl_evee_demo_006", "eevee"), ("Play_01", "machine")] {
            c.waves.insert(name.into(), vec![wave.into()]);
            c.cues.push((0, name.into()));
        }
        assert_eq!(c.waves_in(None, 0).collect::<Vec<_>>(), ["machine"]);
        c.partner = Partner::Pikachu;
        assert_eq!(c.waves_in(None, 0).collect::<Vec<_>>(), ["pika", "machine"]);
        c.partner = Partner::Eevee;
        assert_eq!(c.waves_in(None, 0).collect::<Vec<_>>(), ["eevee", "machine"]);
    }

    #[test]
    fn with_pikachu_the_face_shot_is_lets_gos_own() {
        let mut c = cell();
        let first = 0;
        c.camera_own = Some(OwnCamera { first, rotation: vec![[0., 1., 0., 0.]] });
        let turned = c.shot(0.).turn;
        assert_ne!(turned, [0., 1., 0., 0.]);
        c.partner = Partner::Pikachu;
        assert_eq!(c.shot(0.).turn, [0., 1., 0., 0.]);
    }

    /// Let's Go, Eevee has its own camera for the whole scene.
    #[test]
    fn with_eevee_the_camera_is_lets_go_eevees() {
        let mut c = cell();
        let mut own = c.camera.clone();
        own.position = vec![[9., 1., 9.]; 2];
        c.camera_eevee = Some(own);
        assert_ne!(c.shot(0.).pos, c.stand([9., 1., 9.]));
        c.partner = Partner::Eevee;
        assert_eq!(c.shot(0.).pos, c.stand([9., 1., 9.]));
    }

    #[test]
    fn a_camera_with_no_track_is_refused() {
        assert!(Cell::parse(r#"{"frames":1,"camera":{"position":[],"rotation":[],"fov":1,"near":1,"far":1},"effects":[],"clips":[],"cues":[]}"#).is_err());
    }
}
