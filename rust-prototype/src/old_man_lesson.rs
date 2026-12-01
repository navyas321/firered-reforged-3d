//! The old man's lesson in Viridian City (BL-3248; a fault of the releases before 0.10.5: the special's arm was empty, so the player
//! got the TEACHY TV and no lesson).
//!
//! FireRed (ViridianCity_EventScript_DoTutorialBattle, scripts.inc 218-233): "Well, now, I've had my coffee ..." and the offer,
//! `special StartOldManTutorialBattle`, `waitstate`, then "There! Now tell me, that was educational, was it not?", the scene
//! flag, the TEACHY TV. The special (battle_setup.c 301-308) makes a male WEEDLE at level 5 in the enemy party and starts
//! BATTLE_TYPE_OLD_MAN_TUTORIAL (the slice transition); the old man takes the player's place through the Oak and old man
//! controller (battle_controller_oak_old_man.c), which plays him by a script of its own:
//! - Wild WEEDLE appeared! (sText_WildPkmnAppearedPause: a pause of 127 frames, no button); the player's Pokemon is never sent
//!   out ("Go!" is skipped, the controller's print for string 1 does nothing for the lesson) and no box of the player's is shown;
//! - "What will the\nold man do?" with the action menu, which the controller plays by itself (SimulateInputChooseAction): 64
//!   frames, the cursor to BAG, 64 frames more, then the bag opens (InitOldManBag puts a POTION and a POKe BALL into a backed-up
//!   bag, plays a simulated pick of the ball, and gives the bag back: RestorePlayerBag);
//! - "The old man used\nPOKe BALL!", the ball thrown with the trainer's own throw (his pic at x 28), three shakes and the click
//!   (Cmd_handleballthrow: BALL_3_SHAKES_SUCCESS, always), "Gotcha!\nWEEDLE was caught!" with a pause of 127 frames, the outcome
//!   B_OUTCOME_CAUGHT; then the field and the script go on.
//! Nothing of the player's is touched: no experience, no Pokedex flag (the lesson's kinds are never set seen), the party and the
//! bag stay as they were (the bag is backed up), and the caught WEEDLE is never kept (the outcome is not read by the script).
//! There is no player input in it but the pages FireRed lets him pass (none: the lesson's lines pause by themselves).
//!
//! Here it is a REAL battle through the game's own battle path: the same stage, camera, director and ball, with the old man
//! standing where RED stands (his Let's Go model by the people table's graphic OLD_MAN_1, never RED's), a wild WEEDLE, and his
//! actions taken by this script in FireRed's order. The command bar is not drawn: FireRed does draw its menu (the old man
//! choosing by himself), which this game shows as the line "What will the old man do?" for the same time with no bar and no
//! cursor. The same controller also plays Oak in the first rival battle (BATTLE_TYPE_FIRST_BATTLE): the game already has its
//! lines (the director's first-battle opening, `say_oak` in the engine's first-battle rules and the field's
//! `say_battle_end`); this module serves the old man's scripted side only.
use super::battle_director::{Beat, Fx, View};
use super::battle_screen::Screen;
use bevy::prelude::*;
use firered_native_prototype::sound::CryMode;

/// The kind FireRed makes (battle_setup.c 303), and its level.
pub(super) const WILD: &str = "WEEDLE";
pub(super) const LEVEL: u8 = 5;
/// ITEM_POKE_BALL: the ball the old man throws (item_menu.c Task_Bag_OldManTutorial: gSpecialVar_ItemId = ITEM_POKE_BALL).
pub(super) const BALL: u16 = 4;
/// The picture of the old man (people-models.json draws his model by this graphic, as every person).
pub(super) const MAN: &str = "OBJ_EVENT_GFX_OLD_MAN_1";
/// sText_WildPkmnAppearedPause's pause, and the controller's simulated menu (64 frames, then 64 more): in frames of 60 a second.
const APPEARED_FRAMES: f32 = 127.;
const MENU_FRAMES: f32 = 128.;

/// The lesson on the battle screen: the old man's model key (None when there is none: nobody stands there), and whether he has
/// thrown his ball.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Lesson {
    pub man: Option<&'static str>,
    thrown: bool,
}

/// The lesson's opening in FireRed's order: the start as a wild battle's, the WEEDLE's cry, "Wild WEEDLE appeared!" (it passes by
/// itself), then "What will the old man do?" while the old man's menu plays itself; the throw is queued by `drive` once the
/// buttons would be up.
pub(super) fn beats(foe: &str) -> Vec<Beat> {
    vec![
        Beat::Fx(Fx::Rings),
        Beat::Fx(Fx::Smear),
        Beat::Fx(Fx::White),
        Beat::View(View::Main),
        Beat::Fx(Fx::WhiteFade),
        Beat::Cry(1, CryMode::Normal),
        Beat::Message(format!("Wild {} appeared!", foe.to_uppercase()), APPEARED_FRAMES / 60.),
        Beat::Message("What will the\nold man do?".into(), MENU_FRAMES / 60.),
        Beat::Choose,
    ]
}

/// `special StartOldManTutorialBattle`: the battle is set up with a stand-in for the player's side (the engine needs a Pokemon
/// there; it is never on the stage, never shown, and never written back) and the wild WEEDLE. Nothing of the session changes:
/// the WEEDLE is made with an RNG of its own, no Pokedex flag is set, the party and the bag are only read.
pub(super) fn start(screen: &mut Screen, session: &super::persistence::Session) -> Result<(), String> {
    screen.follow_rules(session.state.rules().split);
    if !screen.data.species.iter().any(|s| s.name.eq_ignore_ascii_case(WILD)) {
        return Err(format!("Battle species {WILD} is not ported"));
    }
    let id = session.data.id(&format!("SPECIES_{WILD}"))?;
    let mut rng = firered_native_prototype::core::Rng { state: 0x0005_EED5, calls: 0 };
    let wild = firered_native_prototype::core::Pokemon::create(&session.data, &mut rng, id, LEVEL, 32, None, firered_native_prototype::core::OtId::Player, 0)?;
    let stand_in = session.state.party.first().unwrap_or(&wild);
    let player = firered_native_prototype::battle::Mon::from_pokemon(&screen.data, &session.data, stand_in)?;
    let foe = firered_native_prototype::battle::Mon::from_pokemon(&screen.data, &session.data, &wild)?;
    screen.battle = firered_native_prototype::battle::Battle::wild(&screen.data, player, foe, 255, 1);
    screen.battle.begin()?;
    screen.opening = Vec::new();
    screen.trainer_graphics = None;
    screen.active = true;
    screen.integrated = true;
    screen.team = None;
    screen.switch_to = None;
    screen.learn.clear();
    screen.evolve_after.clear();
    screen.demo = Some(Lesson { man: super::models::npc_key(MAN), thrown: false });
    Ok(())
}

/// The old man's actions, by the script: when the lesson's menu has played (the buttons would be up), he uses the ball.
pub(super) fn drive(mut screen: ResMut<Screen>, director: Res<super::battle_director::Director>, session: Res<super::persistence::Session>) {
    if !screen.active || !screen.demo.as_ref().is_some_and(|l| !l.thrown) || !director.player.choosing() {
        return;
    }
    let name = super::bag_screen::item_name(&session.data, BALL);
    if let Err(e) = screen.battle.old_man_throw(BALL, &name) {
        screen.error = e;
    }
    if let Some(lesson) = screen.demo.as_mut() {
        lesson.thrown = true;
    }
}
