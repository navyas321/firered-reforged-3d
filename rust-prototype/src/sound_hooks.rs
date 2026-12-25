//! The one table that maps the game's sound hooks to FireRed's own names (W-3, Z-2): the menus' cursor, confirm, back
//! and refusal, the battle's beats, the services and the world. A hook is the place in the game that asks for a
//! sound (`menu.cursor`, `hit.super`); the table says which of FireRed's sounds it is. A test fails for a hook whose
//! name FireRed does not have, and the importer renders every entry of the song table that is not music, so a hook
//! that names an effect or a fanfare always has its file.
//!
//! FireRed's own choices, read from its code and not guessed: every menu sound is `SE_SELECT` (the cursor, A and B alike:
//! `PlaySE(SE_SELECT)` in 32 places of the menu code, 67 in the battle's), a refusal is `SE_FAILURE`, and a text box
//! advancing on A or B plays `SE_SELECT` too (text.c 560-563, 578-581; the earlier ruling that it plays none was a wrong reading).
use crate::sound::{Sounds, song_number};

/// What a hook plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// An effect by FireRed's name.
    Effect(&'static str),
    /// A fanfare by FireRed's name: the music is held and the script waits its length.
    Fanfare(&'static str),
}

/// Every hook, with FireRed's sound for it.
pub const HOOKS: &[(&str, Sound)] = &[
    // Menus (SE_SELECT in menu.c, list_menu.c, start_menu.c, item_menu.c, party_menu.c, option_menu.c, title_screen.c ...).
    ("menu.cursor", Sound::Effect("SE_SELECT")),
    ("menu.confirm", Sound::Effect("SE_SELECT")),
    ("menu.back", Sound::Effect("SE_SELECT")),
    ("menu.refuse", Sound::Effect("SE_FAILURE")),
    ("menu.open", Sound::Effect("SE_WIN_OPEN")),
    // The BAG's own cursor and pocket (item_menu.c 681, 1134, 1141): not the common SE_SELECT.
    ("bag.cursor", Sound::Effect("SE_BAG_CURSOR")),
    ("bag.pocket", Sound::Effect("SE_BAG_POCKET")),
    ("item.use", Sound::Effect("SE_USE_ITEM")),
    // The battle's turn (Cmd_effectivenesssound: battle_script_commands.c 1894 to 1921).
    ("hit.normal", Sound::Effect("SE_EFFECTIVE")),
    ("hit.super", Sound::Effect("SE_SUPER_EFFECTIVE")),
    ("hit.weak", Sound::Effect("SE_NOT_EFFECTIVE")),
    ("hp.low", Sound::Effect("SE_LOW_HEALTH")),
    ("faint", Sound::Effect("SE_FAINT")),
    ("flee", Sound::Effect("SE_FLEE")),
    ("exp", Sound::Effect("SE_EXP")),
    // The full bar at a level gained (Special_LevelUp: playsewithpan SE_EXP_MAX, 0).
    ("level.full", Sound::Effect("SE_EXP_MAX")),
    ("stat.up", Sound::Effect("SE_M_STAT_INCREASE")),
    ("stat.down", Sound::Effect("SE_M_STAT_DECREASE")),
    ("shiny", Sound::Effect("SE_SHINY")),
    // The ball (pokeball.c, battle_anim_throw.c).
    ("ball.throw", Sound::Effect("SE_BALL_THROW")),
    ("ball.open", Sound::Effect("SE_BALL_OPEN")),
    ("ball.bounce.1", Sound::Effect("SE_BALL_BOUNCE_1")),
    ("ball.bounce.2", Sound::Effect("SE_BALL_BOUNCE_2")),
    ("ball.bounce.3", Sound::Effect("SE_BALL_BOUNCE_3")),
    ("ball.bounce.4", Sound::Effect("SE_BALL_BOUNCE_4")),
    ("ball.click", Sound::Effect("SE_BALL_CLICK")),
    // The catch's fanfare, 55 frames after the click (SpriteCB_ThrowBall_DoClick, frame 95: m4aMPlayAllStop, then
    // PlaySE(MUS_CAUGHT_INTRO)): FireRed plays it as an effect over silence, so it is one here; the battle's song is
    // stopped by the music (music.rs), not held as under a fanfare.
    ("catch.fanfare", Sound::Effect("MUS_CAUGHT_INTRO")),
    // The ball pulls the Pokemon in (battle_anim_special.c SpriteCB_ThrowBall_ShrinkMon, frame 11) and each shake
    // (SpriteCB_ThrowBall_InitShake / DoShake).
    ("ball.absorb", Sound::Effect("SE_BALL_TRADE")),
    ("ball.rock", Sound::Effect("SE_BALL")),
    // The Pokemon Tower's GHOST (battle_anim_scripts.s): the SILPH SCOPE's unveiling (General_SilphScoped: SE_M_TELEPORT as it starts,
    // SE_M_MINIMIZE 48 frames in) and the ball it dodges (BallThrowGhostDodged: SE_M_TAKE_DOWN).
    ("ghost.teleport", Sound::Effect("SE_M_TELEPORT")),
    ("ghost.minimize", Sound::Effect("SE_M_MINIMIZE")),
    ("ghost.dodge", Sound::Effect("SE_M_TAKE_DOWN")),
    // The recall is the ball's opening burst (Special_SwitchOutPlayerMon: AnimTask_SwitchOutBallEffect ->
    // AnimateBallOpenParticles -> LoadBallParticleGfx: PlaySE(SE_BALL_OPEN)).
    ("recall", Sound::Effect("SE_BALL_OPEN")),
    // The status conditions' own animations (battle_anim_scripts.s Status_Sleep, Status_Poison, Status_Burn,
    // Status_Freeze; Status_Paralysis has none).
    ("status.sleep", Sound::Effect("SE_M_SNORE")),
    ("status.poison", Sound::Effect("SE_M_TOXIC")),
    ("status.burn", Sound::Effect("SE_M_FLAME_WHEEL")),
    ("status.freeze", Sound::Effect("SE_M_ICY_WIND")),
    ("status.freeze.hail", Sound::Effect("SE_M_HAIL")),
    // status2's (Status_Infatuation; Status_Curse and Status_Nightmare).
    ("status.infatuation", Sound::Effect("SE_M_CHARM")),
    ("status.curse", Sound::Effect("SE_M_NIGHTMARE")),
    // Growth and the story's fanfares (sFanfares).
    ("level.up", Sound::Fanfare("MUS_LEVEL_UP")),
    ("evolved", Sound::Fanfare("MUS_EVOLVED")),
    ("item.received", Sound::Fanfare("MUS_OBTAIN_ITEM")),
    ("item.key", Sound::Fanfare("MUS_OBTAIN_KEY_ITEM")),
    ("item.tm", Sound::Fanfare("MUS_OBTAIN_TMHM")),
    ("badge", Sound::Fanfare("MUS_OBTAIN_BADGE")),
    ("heal", Sound::Fanfare("MUS_HEAL")),
    ("move.forgotten", Sound::Fanfare("MUS_MOVE_DELETED")),
    // Services and the world.
    ("pc.login", Sound::Effect("SE_PC_LOGIN")),
    ("pc.on", Sound::Effect("SE_PC_ON")),
    ("pc.off", Sound::Effect("SE_PC_OFF")),
    // start_menu.c 821 and 841: the line "saved the game" and a save that failed.
    ("save", Sound::Effect("SE_SAVE")),
    ("save.fail", Sound::Effect("SE_BOO")),
    ("shop", Sound::Effect("SE_SHOP")),
    // hall_of_fame.c 466 and 573: the record is saved ("save" above), and the applause when the screen is left.
    ("applause", Sound::Effect("SE_APPLAUSE")),
    ("door", Sound::Effect("SE_DOOR")),
    // DoWarp (field_fadetransition.c 541) and Task_StairWarp (818): a mat, a cave's mouth, a ladder and a stairs.
    ("exit", Sound::Effect("SE_EXIT")),
    ("bump", Sound::Effect("SE_WALL_HIT")),
    ("ledge", Sound::Effect("SE_LEDGE")),
    // field_effect_helpers.c FldEff_Splash and the feet in flowing water: PlaySE(SE_PUDDLE) (`splashes`).
    ("puddle", Sound::Effect("SE_PUDDLE")),
    // fldeff_poison.c FldEffPoison_Start: PlaySE(SE_FIELD_POISON) each time a step's poison acts.
    ("field.poison", Sound::Effect("SE_FIELD_POISON")),
    // The ESCAPE ROPE's and DIG's effect (field_effect.c Task_EscapeRopeWarpOut 2113: PlaySE(SE_WARP_IN) at the 20th frame of the
    // spin; Task_EscapeRopeWarpIn 2276: PlaySE(SE_WARP_OUT) as he arrives; WarpInObjectEventDownwards 2230: PlaySE(SE_CLICK)
    // as he lands). The three are song table entries the sound importer renders like every effect.
    // FLY's take-off (field_effect.c 3284: PlaySE(SE_M_FLY) as the bird swoops down), the BICYCLE got on from its item (item_use.c 279), and the Icefall Cave's ice (field_tasks.c 224, 240).
    ("fly.out", Sound::Effect("SE_M_FLY")),
    ("bike.bell", Sound::Effect("SE_BIKE_BELL")),
    ("ice.crack", Sound::Effect("SE_ICE_CRACK")),
    // The town map's cursor (region_map.c PlaySEForSelectedMapsec 1168, 3934) and the level-up window coming in (battle_controller_player.c 1228).
    ("map.open", Sound::Effect("SE_CARD_OPEN")),
    ("map.open_gate", Sound::Effect("SE_ROTATING_GATE")),
    ("map.close", Sound::Effect("SE_CARD_FLIPPING")),
    ("map.turn", Sound::Effect("SE_BAG_CURSOR")),
    ("map.page", Sound::Effect("SE_M_SWIFT")),
    ("map.press", Sound::Effect("SE_M_HYPER_BEAM2")),
    ("map.place", Sound::Effect("SE_DEX_SCROLL")),
    ("map.fly_place", Sound::Effect("SE_DEX_PAGE")),
    ("map.button", Sound::Effect("SE_M_SPIT_UP")),
    ("level.box", Sound::Effect("SE_RS_SHOP")),
    ("ice.break", Sound::Effect("SE_ICE_BREAK")),
    ("escape.spin", Sound::Effect("SE_WARP_IN")),
    ("escape.arrive", Sound::Effect("SE_WARP_OUT")),
    // The teleport and the hole (field_fadetransition.c Task_TeleportWarp: PlaySE(SE_WARP_IN); FieldCB_TeleportWarpIn: PlaySE(SE_WARP_OUT);
    // field_effect.c FallWarpEffect_3: PlaySE(SE_FALL); FallWarpEffect_4 on the ground: PlaySE(SE_M_STRENGTH)).
    ("warp.out", Sound::Effect("SE_WARP_IN")),
    ("warp.in", Sound::Effect("SE_WARP_OUT")),
    ("fall", Sound::Effect("SE_FALL")),
    ("fall.land", Sound::Effect("SE_M_STRENGTH")),
    ("escape.land", Sound::Effect("SE_CLICK")),
    // item_use.c FieldUseFunc_Repel 554: PlaySE(SE_REPEL) as a REPEL is used.
    ("item.repel", Sound::Effect("SE_REPEL")),
    // item_use.c Task_PlayPokeFlute 389: PlayFanfareByFanfareNum(FANFARE_POKE_FLUTE) once the flute has awakened someone, in the BAG
    // and in the battle's BattleScript_PokeFluteWakeUp (`fanfare MUS_POKE_FLUTE`).
    ("item.flute", Sound::Fanfare("MUS_POKE_FLUTE")),
    // itemfinder.c Task_ItemfinderResponseSoundsAndAnims: PlaySE(SE_ITEMFINDER) at every ding.
    ("item.itemfinder", Sound::Effect("SE_ITEMFINDER")),
    // vs_seeker.c Task_VsSeeker_2: PlaySE(SE_CONTEST_MONS_TURN) twice during the use; GetVsSeekerResponseInArea: PlaySE(SE_PIN) when a trainer wants a rematch.
    ("seeker.beep", Sound::Effect("SE_CONTEST_MONS_TURN")),
    ("seeker.pin", Sound::Effect("SE_PIN")),
    // battle_transition.c Mugshot_StartOpponentSlide: PlaySE(SE_MUGSHOT) as an Elite Four member's or the Champion's picture slides in.
    ("mugshot", Sound::Effect("SE_MUGSHOT")),
    // trainer_card.c: the card opens (541-543, 583, 642: SE_CARD_OPEN), a press turns it (564, 604: SE_CARD_FLIP) and the turn itself (1787: SE_CARD_FLIPPING).
    ("card.open", Sound::Effect("SE_CARD_OPEN")),
    ("card.flip", Sound::Effect("SE_CARD_FLIP")),
    ("card.flipping", Sound::Effect("SE_CARD_FLIPPING")),
    // battle_interface.c CreatePartyStatusSummarySprites 1247 (the tray starts), SpriteCB_PartySummaryBall_OnBattleStart 1430 (an empty ball arrives), 1432 (a ball arrives).
    ("tray.enter", Sound::Effect("SE_BALL_TRAY_ENTER")),
    ("tray.ball", Sound::Effect("SE_BALL_TRAY_BALL")),
    ("tray.empty", Sound::Effect("SE_BALL_TRAY_EXIT")),
];

/// The hook of a fanfare by FireRed's name (a battle script's `fanfare`), if the table has one.
pub fn fanfare_hook(song: &str) -> Option<&'static str> {
    HOOKS.iter().find(|(_, s)| matches!(s, Sound::Fanfare(n) if *n == song)).map(|(h, _)| *h)
}

pub fn lookup(hook: &str) -> Option<Sound> {
    HOOKS.iter().find(|(h, _)| *h == hook).map(|(_, s)| *s)
}

impl Sounds {
    /// Plays what a hook is in FireRed; a hook the table does not have is ignored (a test finds those).
    /// A hook's effect at a pan (a battle sound on its side: PlaySE12WithPanning); a fanfare has no pan.
    pub fn hook_at(&mut self, hook: &str, pan: i32) {
        match lookup(hook) {
            Some(Sound::Effect(name)) => {
                if let Some(n) = song_number(name) {
                    self.effect_number_at(n, pan);
                }
            }
            _ => self.hook(hook),
        }
    }
    pub fn hook(&mut self, hook: &str) {
        match lookup(hook) {
            Some(Sound::Effect(name)) => self.effect(name),
            Some(Sound::Fanfare(name)) => {
                if let Some(n) = song_number(name) {
                    self.fanfare(n);
                }
            }
            None => {}
        }
    }
}

/// FireRed splashes on a step whose two cells are both a puddle or both shallow flowing water (event_object_movement.c
/// GetGroundEffectFlags_Puddle, _ShallowFlowingWater); `from` and `to` are the cells' metatile behaviors.
pub fn splashes(from: u16, to: u16) -> bool {
    const MB_PUDDLE: u16 = 0x16;
    const MB_SHALLOW_WATER: u16 = 0x17;
    from == to && matches!(to, MB_PUDDLE | MB_SHALLOW_WATER)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::{FANFARES, song_name};

    #[test]
    fn a_step_splashes_only_from_water_underfoot_into_the_same() {
        assert!(splashes(0x16, 0x16) && splashes(0x17, 0x17), "a puddle and shallow flowing water");
        assert!(!splashes(0, 0x16) && !splashes(0x16, 0) && !splashes(0x16, 0x17) && !splashes(2, 2), "stepping in, out, or on grass");
        assert_eq!(lookup("puddle"), Some(Sound::Effect("SE_PUDDLE")));
    }

    /// Every hook names a sound FireRed has, in the song table's effects and fanfares (never a song), and a fanfare hook
    /// names one of the 14 FireRed waits for.
    #[test]
    fn every_hook_is_a_sound_firered_has() {
        let mut seen = std::collections::HashSet::new();
        for (hook, sound) in HOOKS {
            assert!(seen.insert(*hook), "{hook} twice");
            match sound {
                Sound::Effect(name) => {
                    let n = song_number(name).unwrap_or_else(|| panic!("{hook}: FireRed has no {name}"));
                    // One of FireRed's songs is played as an effect: the catch's fanfare (PlaySE(MUS_CAUGHT_INTRO),
                    // battle_anim_special.c 1200 and pokeball.c 900). It is not on the music player, so Setup
                    // records it with the effects.
                    assert!(name.starts_with("SE_") || *name == "MUS_CAUGHT_INTRO", "{hook}: {name} is not an effect");
                    assert_eq!(song_name(n), Some(*name));
                }
                Sound::Fanfare(name) => assert!(FANFARES.iter().any(|(f, _)| f == name), "{hook}: {name} is not one of FireRed's 14 fanfares"),
            }
        }
        assert!(lookup("menu.cursor").is_some() && lookup("hit.super").is_some() && lookup("no.such").is_none());
    }

    /// The hooks that are reached by FireRed's own name and not by the hook's: a script's or a battle line's `playse`/`fanfare`
    /// (`fanfare_hook` finds the fanfare's hook from its name; a line's `{PLAY_SE SE_FLEE}` names the effect). Each says how.
    const REACHED_BY_NAME: &[(&str, &str)] = &[
        ("flee", "a battle line's {PLAY_SE SE_FLEE} (battle_director.rs)"),
        ("item.received", "`fanfare_hook` from a script's fanfare MUS_OBTAIN_ITEM"),
        ("item.key", "`fanfare_hook` from a script's fanfare MUS_OBTAIN_KEY_ITEM"),
        ("item.tm", "`fanfare_hook` from a script's fanfare MUS_OBTAIN_TMHM"),
        ("move.forgotten", "`fanfare_hook` from a script's fanfare MUS_MOVE_DELETED"),
        ("pc.login", "the PC scripts' own playse SE_PC_LOGIN"),
        ("pc.on", "the PC scripts' own playse SE_PC_ON"),
    ];

    /// Hooks whose caller is another card's work, still to come (each named, and each must go off this list when its caller lands: the test fails
    /// on one that is asked for by name).
    const WAITING_FOR_ITS_CALLER: &[(&str, &str)] = &[];

    /// Every .rs file of the crate but this one, as text.
    fn other_sources() -> Vec<(String, String)> {
        fn walk(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") && p.file_name().is_some_and(|n| n != "sound_hooks.rs") {
                    out.push((p.display().to_string(), std::fs::read_to_string(&p).unwrap_or_default()));
                }
            }
        }
        let mut out = Vec::new();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut out);
        out
    }

    /// AUDIO-CENSUS rule 3: a hook that nothing asks for is a sound FireRed plays at a moment the game never makes it (`ledge` and
    /// `bump` sat in this table with no caller, so jumping a ledge and walking into a wall were silent). Every hook is asked for by
    /// its name somewhere in the game, or is on the list of those reached by FireRed's own name, and that list holds no hook that is
    /// also asked for by name (it would go stale).
    #[test]
    fn a_hook_nothing_asks_for_fails() {
        let sources = other_sources();
        assert!(sources.len() > 50, "the test read the game's sources");
        let asked = |hook: &str| sources.iter().any(|(_, t)| t.contains(&format!("\"{hook}\"")));
        let unasked: Vec<&str> = HOOKS.iter().map(|(h, _)| *h).filter(|h| !asked(h) && !REACHED_BY_NAME.iter().chain(WAITING_FOR_ITS_CALLER).any(|(r, _)| r == h)).collect();
        assert!(unasked.is_empty(), "hooks nothing asks for: {unasked:?}");
        for (hook, how) in REACHED_BY_NAME.iter().chain(WAITING_FOR_ITS_CALLER) {
            assert!(lookup(hook).is_some(), "{hook} ({how}) is not in the table");
            assert!(!asked(hook), "{hook} is asked for by name now: take it off the list ({how})");
        }
    }

    #[test]
    fn a_hook_asks_for_firered_s_sound_by_number() {
        use crate::sound::Request;
        let mut s = Sounds::new(None);
        s.hook("hit.super");
        s.hook("level.up");
        s.hook("no.such.hook");
        assert_eq!(s.requests(), [Request::Effect(song_number("SE_SUPER_EFFECTIVE").unwrap()), Request::Fanfare(song_number("MUS_LEVEL_UP").unwrap())]);
        assert!(s.fanfare_waiting());
    }
}
