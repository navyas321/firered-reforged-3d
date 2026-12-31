//! The scenes of Navel Rock and Birth Island (0.24.0): the shaking of the screen (field_specials.c ShakeScreen), the wing beats of HO-OH
//! (LoopWingFlapSound), DEOXYS's triangle of stones (field_specials.c DoDeoxysTriangleInteraction, MoveDeoxysObject,
//! IncrementBirthIslandRockStepCount) and the rock's bursting (field_effect.c FldEff_DestroyDeoxysRock). Each is a task FireRed runs a
//! frame at a time; here each is a small state the field ticks sixty times a second (TICK_HZ) and reads, so the rules are one place for the
//! field and the tests. The scripts around them are FireRed's own.

/// VAR_DEOXYS_INTERACTION_STEP_COUNTER and VAR_DEOXYS_INTERACTION_NUM (include/constants/vars.h): the steps taken since the triangle was
/// last touched, and how many of the puzzle's ten touches are done.
pub const VAR_STEP_COUNTER: u16 = 0x4026;
pub const VAR_NUM: u16 = 0x403E;
/// FLAG_SYS_DEOXYS_AWAKENED (flags.h: SYS_FLAGS + 0x48).
pub const FLAG_DEOXYS_AWAKENED: u16 = 0x848;
/// LOCALID_BIRTH_ISLAND_EXTERIOR_ROCK and LOCALID_BIRTH_ISLAND_DEOXYS: the triangle of stones and DEOXYS, objects of Birth Island's outside.
pub const LOCALID_ROCK: u16 = 1;
pub const LOCALID_DEOXYS: u16 = 2;
/// Where the triangle stands at each of the puzzle's eleven stages (sDeoxysCoords): the first is where it starts and where a mistake sends it.
pub const COORDS: [(u16, u16); 11] = [(15, 12), (11, 14), (15, 8), (19, 14), (12, 11), (18, 11), (15, 14), (11, 14), (19, 14), (15, 15), (15, 10)];
/// The colours of the triangle's stones at each stage of the puzzle (graphics/field_specials/deoxys_rock_0.pal to 10.pal, colours 1 to 3:
/// the dark side, the middle and the light one), which SetDeoxysTrianglePalette loads by the touches done: grey at the start, going to red
/// as DEOXYS wakes.
pub const PALETTE: [[[u8; 3]; 3]; 11] = [
    [[32, 32, 32], [82, 82, 82], [139, 139, 139]],
    [[41, 32, 32], [82, 82, 82], [139, 139, 139]],
    [[49, 32, 32], [90, 82, 82], [148, 148, 139]],
    [[65, 32, 32], [115, 82, 82], [156, 148, 139]],
    [[74, 32, 32], [123, 82, 82], [164, 156, 139]],
    [[98, 32, 32], [139, 82, 82], [172, 156, 139]],
    [[98, 32, 32], [148, 82, 82], [180, 164, 139]],
    [[106, 32, 32], [156, 82, 82], [189, 164, 139]],
    [[123, 32, 32], [172, 82, 82], [197, 172, 148]],
    [[131, 32, 32], [180, 82, 82], [205, 172, 148]],
    [[205, 32, 32], [255, 82, 82], [255, 205, 156]],
];

/// How many steps may be taken between a touch and the next, by the touch that was made (sDeoxysStepCaps).
pub const STEP_CAPS: [u16; 10] = [4, 8, 8, 8, 4, 4, 4, 6, 3, 3];
/// The frames the triangle takes to go back to its start (a mistake: 60) and to go on to the next place (5): gFieldEffectArguments[5].
pub const RESET_FRAMES: u32 = 60;
pub const MOVE_FRAMES: u32 = 5;

/// What one touch of the triangle comes to (Task_DoDeoxysTriangleInteraction): the answer the script switches on (0 a mistake, the triangle
/// goes back to its start; 1 the right touch, it moves on; 2 the last touch, DEOXYS wakes; 3 DEOXYS is awake already), the touches done
/// after it, whether DEOXYS is awake after it and the stage the triangle moves to (an index of COORDS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Touch {
    pub result: u16,
    pub num: u16,
    pub awakened: bool,
    pub moves_to: Option<usize>,
}

/// One touch of the triangle: `num` touches are done, `steps` were taken since the last, and DEOXYS is `awakened` or not. A touch made after
/// more steps than the last touch's cap allows is a mistake and undoes them all; the tenth right touch wakes DEOXYS.
pub fn touch(awakened: bool, num: u16, steps: u16) -> Touch {
    if awakened {
        return Touch { result: 3, num, awakened, moves_to: None };
    }
    if num != 0 && STEP_CAPS.get(usize::from(num) - 1).map_or(false, |cap| *cap < steps) {
        return Touch { result: 0, num: 0, awakened, moves_to: Some(0) };
    }
    if num == 10 {
        return Touch { result: 2, num, awakened: true, moves_to: None };
    }
    Touch { result: 1, num: num + 1, awakened, moves_to: Some(usize::from(num) + 1) }
}

/// IncrementBirthIslandRockStepCount: one more step on Birth Island's outside; after 99 the count starts again.
pub fn count_step(count: u16) -> u16 {
    if count + 1 > 99 {
        0
    } else {
        count + 1
    }
}

/// ShakeScreen's task (Task_ShakeScreen): every `duration` frames the camera is panned to the other side, `times` times, then it is
/// still. The pan is in GBA pixels (16 to a tile): `x` and `y` are the 0x8005 and 0x8004 the script set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenShake {
    x: i32,
    y: i32,
    timer: u32,
    remaining: u32,
    duration: u32,
    pan: (i32, i32),
}

impl ScreenShake {
    pub fn new(y: u16, x: u16, times: u16, duration: u16) -> Self {
        Self { x: i32::from(x as i16), y: i32::from(y as i16), timer: 0, remaining: u32::from(times), duration: u32::from(duration).max(1), pan: (0, 0) }
    }
    /// One frame on; false once the last shake is over.
    pub fn tick(&mut self) -> bool {
        if self.remaining == 0 {
            return false;
        }
        self.timer += 1;
        if self.timer % self.duration == 0 {
            self.timer = 0;
            self.remaining -= 1;
            self.x = -self.x;
            self.y = -self.y;
            self.pan = if self.remaining == 0 { (0, 0) } else { (self.x, self.y) };
        }
        self.remaining > 0
    }
    /// How far the camera is panned now, in GBA pixels.
    pub fn pan(&self) -> (i32, i32) {
        self.pan
    }
}

/// LoopWingFlapSound's task (Task_WingFlapSound): the wing beat sounds once at once and then each `every` frames, `flaps` beats in all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WingFlaps {
    done: u16,
    timer: u16,
    flaps: u16,
    every: u16,
}

impl WingFlaps {
    pub fn new(flaps: u16, every: u16) -> Self {
        Self { done: 0, timer: 0, flaps, every }
    }
    /// One frame on: whether a beat sounds now, and whether the task is over.
    pub fn tick(&mut self) -> (bool, bool) {
        self.timer += 1;
        let beat = self.timer == self.every;
        if beat {
            self.done += 1;
            self.timer = 0;
        }
        (beat, self.done + 1 >= self.flaps)
    }
}

/// The frame the rock bursts at (DestroyDeoxysRockEffect_RockFragments: `++tTimer > 120` after the one frame that starts the shaking).
pub const BURST_FRAME: u32 = 122;
/// The frames the shaking dies away over after the burst: its height of 4 pixels falls by one each 21 frames (Task_DeoxysRockCameraShake).
const DIE_AWAY: u32 = 4 * 21;

/// What FldEff_DestroyDeoxysRock does at one frame of it (Task_DestroyDeoxysRock, 1 the first): the thunder at its start, the camera
/// shaking up and down (`shake_y`, GBA pixels) with a height of 4 that dies away after the burst, and at the burst the rock hidden, the
/// white flash and the second thunder; `done` once the shaking has died away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Burst {
    pub shake_y: i32,
    pub thunder2: bool,
    pub thunder: bool,
    pub hide_rock: bool,
    pub done: bool,
}

pub fn burst(frame: u32) -> Burst {
    let after = frame.saturating_sub(BURST_FRAME);
    let height = if frame < BURST_FRAME { 4 } else { 4i32 - (after / 21) as i32 };
    // The camera is panned the other way each third frame (data[0] counts 0, 1, 2).
    let shake_y = if (frame / 3) % 2 == 1 { -height } else { height };
    Burst { shake_y: shake_y.max(-4).min(4) * i32::from(height > 0), thunder2: frame == 1, thunder: frame == BURST_FRAME, hide_rock: frame >= BURST_FRAME, done: frame >= BURST_FRAME + DIE_AWAY }
}

/// The scenes under way, ticked by the field a frame at a time (field_screen.rs) and read by the camera and the scripts' waits.
#[derive(Clone, Debug, Default)]
pub struct Stage {
    pub shake: Option<ScreenShake>,
    pub flaps: Option<WingFlaps>,
    /// FLDEFF_DESTROY_DEOXYS_ROCK: the frame of the rock's bursting.
    pub burst: Option<u32>,
    /// The triangle on its way (FLDEFF_MOVE_DEOXYS_ROCK).
    pub rock: Option<RockMove>,
}

/// The triangle's journey (Task_MoveDeoxysRock_Step: it slides from its place to the next over `total` frames).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RockMove {
    pub left: u32,
    pub total: u32,
    /// The place it leaves and the stage of COORDS it goes to.
    pub from: (u16, u16),
    pub stage: usize,
}

impl RockMove {
    /// How far along the slide is, 0 to 1.
    pub fn progress(&self) -> f32 {
        1. - self.left as f32 / self.total.max(1) as f32
    }
    /// How far the stone has slid from the place it left, in cells, towards the one it goes to.
    pub fn offset(&self) -> (f32, f32) {
        let (x, y) = COORDS[self.stage];
        let t = self.progress();
        ((f32::from(x) - f32::from(self.from.0)) * t, (f32::from(y) - f32::from(self.from.1)) * t)
    }
}

/// What a frame of the stage asks the field to do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Beat {
    pub flap: bool,
    pub thunder2: bool,
    pub thunder: bool,
    pub hide_rock: bool,
    /// The burst is over: the rock is taken away.
    pub burst_done: bool,
    /// The triangle has arrived at this stage of COORDS.
    pub arrived: Option<usize>,
}

impl Stage {
    /// A frame: the shaking, the wing beats, the burst and the triangle's journey go one frame on.
    pub fn tick(&mut self) -> Beat {
        let mut beat = Beat::default();
        if let Some(shake) = self.shake.as_mut() {
            if !shake.tick() {
                self.shake = None;
            }
        }
        if let Some(flaps) = self.flaps.as_mut() {
            let (flap, over) = flaps.tick();
            beat.flap = flap;
            if over {
                self.flaps = None;
            }
        }
        if let Some(frame) = self.burst.as_mut() {
            *frame += 1;
            let now = burst(*frame);
            beat.thunder2 = now.thunder2;
            beat.thunder = now.thunder;
            beat.hide_rock = now.hide_rock;
            if now.done {
                beat.burst_done = true;
                self.burst = None;
            }
        }
        if let Some(rock) = self.rock.as_mut() {
            rock.left = rock.left.saturating_sub(1);
            if rock.left == 0 {
                beat.arrived = Some(rock.stage);
                self.rock = None;
            }
        }
        beat
    }
    /// How far the camera is panned now (GBA pixels, x to the right and y down): the shaking's and the burst's together.
    pub fn pan(&self) -> (i32, i32) {
        let (x, y) = self.shake.map_or((0, 0), |s| s.pan());
        (x, y + self.burst.map_or(0, |f| burst(f).shake_y))
    }
    /// Whether a script's `waitstate` must hold: the triangle is still on its way.
    pub fn busy(&self) -> bool {
        self.rock.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ten touches in turn, each within its cap, wake DEOXYS on the tenth; the triangle goes through every place of the table.
    #[test]
    fn ten_touches_within_their_caps_wake_deoxys() {
        let (mut num, mut places) = (0, vec![]);
        for _ in 0..10 {
            let t = touch(false, num, if num == 0 { 50 } else { STEP_CAPS[usize::from(num) - 1] });
            assert_eq!(t.result, 1);
            num = t.num;
            places.extend(t.moves_to.map(|i| COORDS[i]));
        }
        assert_eq!(places, COORDS[1..].to_vec());
        let last = touch(false, num, STEP_CAPS[9]);
        assert_eq!((last.result, last.awakened, last.moves_to), (2, true, None));
        assert_eq!(touch(true, 10, 0).result, 3, "awake already");
    }

    /// One step over a touch's cap is a mistake: the triangle goes back to its start and the count with it. The first touch has no cap.
    #[test]
    fn one_step_too_many_sends_the_triangle_home() {
        for (num, cap) in STEP_CAPS.iter().enumerate() {
            let t = touch(false, num as u16 + 1, cap + 1);
            assert_eq!((t.result, t.num, t.moves_to), (0, 0, Some(0)), "touch {}", num + 1);
            assert_eq!(touch(false, num as u16 + 1, *cap).result, if num == 9 { 2 } else { 1 });
        }
        assert_eq!(touch(false, 0, 99).result, 1);
        assert_eq!((count_step(98), count_step(99)), (99, 0));
    }

    /// ShakeScreen: the camera is panned to one side, then the other, once each `duration` frames, and stands still after the last.
    #[test]
    fn the_screen_shakes_the_times_it_is_told_and_is_still() {
        let mut shake = ScreenShake::new(0, 3, 4, 2);
        let mut pans = vec![];
        let mut frames = 0;
        while shake.tick() {
            frames += 1;
            pans.push(shake.pan().0);
        }
        assert_eq!((frames + 1, shake.pan()), (8, (0, 0)));
        assert_eq!(pans, [0, -3, -3, 3, 3, -3, -3]);
    }

    /// LoopWingFlapSound: a beat at once (the special's own), then one each `every` frames, three beats in all for 3 and 35.
    #[test]
    fn the_wings_beat_the_times_they_are_told() {
        let mut flaps = WingFlaps::new(3, 35);
        let mut beats = vec![];
        for frame in 1..=200 {
            let (beat, over) = flaps.tick();
            if beat {
                beats.push(frame);
            }
            if over {
                break;
            }
        }
        assert_eq!(beats, [35, 70], "the first beat is the special's, at once");
    }

    /// The rock's bursting: thunder at the start, the burst after 121 frames of shaking, then the shaking dies away and the rock is taken away.
    #[test]
    fn the_rock_bursts_after_its_shaking_and_the_shaking_dies_away() {
        let mut stage = Stage { burst: Some(0), ..Default::default() };
        let (mut thunder2, mut thunder, mut hidden_at, mut done_at) = (0, 0, 0, 0);
        for frame in 1..=400 {
            let beat = stage.tick();
            thunder2 += u32::from(beat.thunder2);
            thunder += u32::from(beat.thunder);
            if beat.hide_rock && hidden_at == 0 {
                hidden_at = frame;
            }
            if beat.burst_done {
                done_at = frame;
                break;
            }
            assert!(stage.pan().1.abs() <= 4);
        }
        assert_eq!((thunder2, thunder, hidden_at, done_at), (1, 1, BURST_FRAME, BURST_FRAME + DIE_AWAY));
        assert_eq!(stage.pan(), (0, 0));
    }

    /// The triangle's journey: the script's `waitstate` holds the frames of it and the stage arrives at its end.
    #[test]
    fn the_triangle_arrives_after_its_frames() {
        let mut stage = Stage { rock: Some(RockMove { left: MOVE_FRAMES, total: MOVE_FRAMES, from: COORDS[2], stage: 3 }), ..Default::default() };
        // Two frames of five on, it has slid two fifths of the way from (15, 8) to (19, 14).
        stage.tick();
        stage.tick();
        let (x, y) = stage.rock.unwrap().offset();
        assert!((x - 4. * 0.4).abs() < 1e-5 && (y - 6. * 0.4).abs() < 1e-5, "{x} {y}");
        stage = Stage { rock: Some(RockMove { left: MOVE_FRAMES, total: MOVE_FRAMES, from: COORDS[2], stage: 3 }), ..Default::default() };
        let mut frames = 0;
        loop {
            assert!(stage.busy());
            frames += 1;
            if let Some(at) = stage.tick().arrived {
                assert_eq!((frames, at), (MOVE_FRAMES, 3));
                break;
            }
        }
        assert!(!stage.busy());
    }

    use crate::core::{Data as CoreData, Rules, State};
    use crate::field::{Data as Scripts, Host, Step, Vm};

    /// FireRed's own flags of the three legends (flags.h): fought (caught, or lost to), flown away (beaten), and the flag that hides what the
    /// player finds on the map (LUGIA, HO-OH; for DEOXYS the triangle of stones, FLAG_HIDE_BIRTH_ISLAND_METEORITE).
    struct Legend {
        label: &'static str,
        map_script: &'static str,
        species: &'static str,
        level: u8,
        fought: u16,
        flew_away: u16,
        hidden: u16,
    }
    const LUGIA: Legend = Legend { label: "NavelRock_Base_EventScript_Lugia", map_script: "NavelRock_Base_OnTransition", species: "SPECIES_LUGIA", level: 70, fought: 0x2F2, flew_away: 0x2F5, hidden: 0x9B };
    const HO_OH: Legend = Legend { label: "NavelRock_Summit_EventScript_HoOh", map_script: "NavelRock_Summit_OnTransition", species: "SPECIES_HO_OH", level: 70, fought: 0x2F3, flew_away: 0x2F6, hidden: 0x9C };
    const DEOXYS: Legend = Legend { label: "BirthIsland_Exterior_EventScript_Deoxys", map_script: "BirthIsland_Exterior_OnTransition", species: "SPECIES_DEOXYS", level: 30, fought: 0x2E4, flew_away: 0x2F7, hidden: 0x9A };
    /// gBattleOutcome (battle.h): B_OUTCOME_WON, B_OUTCOME_RAN, B_OUTCOME_CAUGHT.
    const WON: u16 = 1;
    const RAN: u16 = 4;
    const CAUGHT: u16 = 7;

    /// Runs a script of the field to its end: the battle it starts (`StartLegendaryBattle`) is the one the script made with `seteventmon`
    /// and ends with `outcome`; the answers of the specials the field gives are the ones it needs here.
    fn run(core: &CoreData, field: &Scripts, state: &mut State, label: &str, outcome: u16) -> (Option<(u16, u8, u16)>, Vec<String>) {
        let mut vm = Vm::start(field, label).unwrap();
        let (mut battle, mut specials) = (None, vec![]);
        for _ in 0..4096 {
            match vm.run(field, core, state, 64).unwrap() {
                Step::End => return (battle, specials),
                Step::Host(Host::Special { name, destination }) => {
                    match name.as_str() {
                        "StartLegendaryBattle" => battle = vm.wild,
                        "GetBattleOutcome" => {
                            state.events.var_set(destination.unwrap_or(0x800d), outcome).unwrap();
                        }
                        _ => {}
                    }
                    specials.push(name);
                }
                _ => {}
            }
        }
        panic!("{label} did not end");
    }

    /// The legends of Navel Rock and Birth Island fight as FireRed has them (HO-OH and LUGIA at 70, DEOXYS at 30, each through
    /// StartLegendaryBattle), and a legend that is caught or beaten is gone for good (D-134): the map's own OnTransition script leaves it
    /// hidden, while one the player ran from is there again.
    #[test]
    fn a_legend_caught_or_beaten_is_gone_and_one_run_from_is_not() {
        let (core, field) = (CoreData::source(), Scripts::source());
        for legend in [LUGIA, HO_OH, DEOXYS] {
            for (outcome, gone) in [(WON, true), (CAUGHT, true), (RAN, false)] {
                let mut state = State::new(&core, 42, 1234);
                state.rules = Some(Rules::modern());
                let (battle, specials) = run(&core, &field, &mut state, legend.label, outcome);
                assert_eq!(battle, Some((core.ids[legend.species], legend.level, 0)), "{}", legend.label);
                assert!(specials.contains(&"StartLegendaryBattle".to_string()), "{}", legend.label);
                assert!(!state.events.flag_get(0x807), "{}: FLAG_SYS_SPECIAL_WILD_BATTLE is cleared after the battle", legend.label);
                // The next time the map is loaded: its OnTransition script shows the legend again unless it is gone for good.
                state.events.flag_set(legend.hidden);
                run(&core, &field, &mut state, legend.map_script, 0);
                assert_eq!(state.events.flag_get(legend.hidden), gone, "{} outcome {outcome}", legend.label);
                assert_eq!((state.events.flag_get(legend.flew_away), state.events.flag_get(legend.fought)), (outcome == WON, outcome == CAUGHT), "{} outcome {outcome}", legend.label);
            }
        }
    }
    /// POKEDEX-every-kind-in-one-game.md section 5 (0.24.0): the legends of the later games. Each is an own person (own-scenes.json) whose script
    /// is FireRed's own legendary pattern: the cry, the Pokemon `seteventmon` names at the level of the later games' own encounters (Emerald:
    /// the three golems 40, GROUDON and KYOGRE 70; the Colosseum bonus disc's JIRACHI 5), StartLegendaryBattle (the blur and MUS_VS_LEGEND),
    /// and the flag of its own set when it is beaten or caught (D-134); one that was run from is there the next time.
    const LATER: [(&str, &str, u8, u16, u16, &str, (i32, i32)); 9] = [
        ("SPECIES_REGIROCK", "LEGEND_REGIROCK", 40, 0x0C6, 230, "tanoby_ruins_monean_chamber", (11, 8)),
        ("SPECIES_REGICE", "LEGEND_REGICE", 40, 0x0C7, 231, "tanoby_ruins_weepth_chamber", (11, 8)),
        ("SPECIES_REGISTEEL", "LEGEND_REGISTEEL", 40, 0x0C9, 232, "tanoby_ruins_viapois_chamber", (11, 8)),
        ("SPECIES_GROUDON", "LEGEND_GROUDON", 45, 0x0CA, 233, "mt_ember_ruby_path_b5f", (7, 4)),
        ("SPECIES_KYOGRE", "LEGEND_KYOGRE", 45, 0x0CB, 234, "dotted_hole_sapphire_room", (7, 4)),
        ("SPECIES_JIRACHI", "LEGEND_JIRACHI", 5, 0x0CC, 235, "mt_moon_b2f", (17, 4)),
        ("SPECIES_RAYQUAZA", "LEGEND_RAYQUAZA", 70, 0x0CD, 236, "trainer_tower_roof", (14, 6)),
        ("SPECIES_MEW", "LEGEND_MEW", 30, 0x0CE, 237, "pokemon_mansion_b1f", (24, 25)),
        ("SPECIES_CELEBI", "LEGEND_CELEBI", 30, 0x0CF, 238, "berry_forest", (7, 6)),
    ];

    #[test]
    fn the_legends_of_the_later_games_fight_by_firereds_rule_and_are_gone_for_good() {
        let (core, field) = (CoreData::source(), Scripts::source());
        for (species, id, level, flag, local, map, at) in LATER {
            let person = crate::own_scenes::file().people.iter().find(|p| p.id == id).unwrap_or_else(|| panic!("{id} is not placed"));
            assert_eq!((person.map.as_str(), (person.at.0, person.at.1), person.local_id), (map, at, local), "{id}");
            for (outcome, gone) in [(WON, true), (CAUGHT, true), (RAN, false)] {
                let mut state = State::new(&core, 42, 1234);
                state.rules = Some(Rules::modern());
                let (battle, specials) = run(&core, &field, &mut state, &person.script, outcome);
                assert_eq!(battle, Some((core.ids[species], level, 0)), "{id}");
                assert!(specials.contains(&"StartLegendaryBattle".to_string()), "{id}");
                assert_eq!(state.events.flag_get(flag), gone, "{id}: outcome {outcome}");
                assert!(!state.events.flag_get(0x807), "{id}: an own script leaves FireRed's flags alone");
                assert!(specials.contains(&"GetBattleOutcome".to_string()), "{id}");
            }
        }
    }

    /// MEW behind the truck's switch (the owner's R15: what this game adds still works): the basement is drawn from FireRed's own cells, and
    /// MEW's is reached on them from the stairs, with the Mansion's gates as a save that never touched a statue has them.
    #[test]
    fn mew_is_reached_from_the_basements_stairs() {
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let map = world.map("pokemon_mansion_b1f");
        let mew = crate::own_scenes::file().people.iter().find(|p| p.id == "LEGEND_MEW").unwrap();
        let stairs = map.warps.iter().find(|w| w.map == "pokemon_mansion_1f").expect("the stairs up").at;
        let (mut seen, mut next) = (std::collections::HashSet::from([(stairs.0, stairs.1)]), vec![stairs]);
        while let Some(from) = next.pop() {
            for way in [crate::NORTH, crate::SOUTH, crate::EAST, crate::WEST] {
                let c = from.offset(way);
                if map.terrain_walkable(c) && seen.insert((c.0, c.1)) {
                    next.push(c);
                }
            }
        }
        assert!(seen.contains(&(mew.at.0, mew.at.1)), "MEW's cell {:?}", mew.at);
        assert!(seen.contains(&(mew.at.0, mew.at.1 + 1)), "and the cell it is talked to from");
    }

    /// Where the first six are, and when: only under Modern (and Custom), Hoenn linked (FLAG_SYS_CAN_LINK_WITH_RS), the three golems also with the Tanoby
    /// Key solved (FLAG_SYS_UNLOCKED_TANOBY_RUINS), and never once gone for good.
    #[test]
    fn the_legends_of_the_later_games_are_there_only_when_the_design_says() {
        let core = CoreData::source();
        for (_, id, _, flag, _, map, _) in &LATER[..6] {
            let (id, flag, map) = (*id, *flag, *map);
            let person = crate::own_scenes::file().people.iter().find(|p| p.id == id).unwrap();
            let conditions = crate::own_scenes::conditions(person).unwrap();
            let tanoby = map.starts_with("tanoby");
            let present = |rules: Rules, linked: bool, unlocked: bool, gone: bool| {
                let mut state = State::new(&core, 7, 8);
                state.rules = Some(rules);
                for (on, flag) in [(linked, 0x844), (unlocked, 0x849), (gone, flag)] {
                    if on {
                        state.events.flag_set(flag);
                    }
                }
                conditions.iter().all(|c| c.holds(&state))
            };
            assert!(present(Rules::modern(), true, true, false), "{id}: Modern, linked");
            assert_eq!(present(Rules::modern(), true, false, false), !tanoby, "{id}: the Tanoby Key is the three golems' own gate");
            assert!(!present(Rules::modern(), false, true, false), "{id}: Hoenn is not linked");
            assert!(!present(Rules::firered(), true, true, false), "{id}: FireRed original has only FireRed's own");
            assert!(!present(Rules::modern(), true, true, true), "{id}: gone for good");
        }
    }

    /// The last three of the design's section 5: RAYQUAZA on the Trainer Tower's roof once GROUDON and KYOGRE are both met (their own flags), MEW
    /// in the Pokemon Mansion's last diary room once MEWTWO is caught or beaten (FLAG_FOUGHT_MEWTWO), CELEBI in the Berry Forest's deepest clearing
    /// with the National POKeDEX; each Modern and Custom only.
    #[test]
    fn rayquaza_mew_and_celebi_are_there_when_section_5_says() {
        let core = CoreData::source();
        let state_with = |rules: Rules, flags: &[u16], national: bool| {
            let mut state = State::new(&core, 7, 8);
            state.rules = Some(rules);
            for f in flags {
                state.events.flag_set(*f);
            }
            if national {
                state.pokedex.national_enabled = true;
                state.events.var_set(0x404e, 0x6258).unwrap();
                state.events.flag_set(0x840);
            }
            state
        };
        let holds = |id: &str, state: &State| {
            let person = crate::own_scenes::file().people.iter().find(|p| p.id == id).unwrap();
            crate::own_scenes::conditions(person).unwrap().iter().all(|c| c.holds(state))
        };
        let (groudon, kyogre, rayquaza, mew, celebi) = (0x0CA, 0x0CB, 0x0CD, 0x0CE, 0x0CF);
        assert!(holds("LEGEND_RAYQUAZA", &state_with(Rules::modern(), &[groudon, kyogre], false)));
        assert!(!holds("LEGEND_RAYQUAZA", &state_with(Rules::modern(), &[groudon], false)) && !holds("LEGEND_RAYQUAZA", &state_with(Rules::modern(), &[kyogre], false)));
        assert!(!holds("LEGEND_RAYQUAZA", &state_with(Rules::firered(), &[groudon, kyogre], false)));
        assert!(!holds("LEGEND_RAYQUAZA", &state_with(Rules::modern(), &[groudon, kyogre, rayquaza], false)), "gone for good");
        // D-570(1): MEW waits once the secret switch under the Mew truck was pressed (FLAG_GAME_MEW_SWITCH), no longer after MEWTWO.
        let switch = 0x0E8;
        assert!(holds("LEGEND_MEW", &state_with(Rules::modern(), &[switch], false)));
        assert!(!holds("LEGEND_MEW", &state_with(Rules::modern(), &[], false)) && !holds("LEGEND_MEW", &state_with(Rules::firered(), &[switch], false)));
        assert!(!holds("LEGEND_MEW", &state_with(Rules::modern(), &[0x2BC], false)), "MEWTWO alone no longer brings it");
        assert!(!holds("LEGEND_MEW", &state_with(Rules::modern(), &[switch, mew], false)), "gone for good");
        assert!(holds("LEGEND_CELEBI", &state_with(Rules::modern(), &[], true)));
        assert!(!holds("LEGEND_CELEBI", &state_with(Rules::modern(), &[], false)) && !holds("LEGEND_CELEBI", &state_with(Rules::firered(), &[], true)));
        assert!(!holds("LEGEND_CELEBI", &state_with(Rules::modern(), &[celebi], true)), "gone for good");
    }

}
